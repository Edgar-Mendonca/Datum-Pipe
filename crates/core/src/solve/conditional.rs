//! The conditional supports: one-way rests and gaps, friction, soil springs and slip joints,
//! solved by iteration on the one factorisation (moved out of the solver in 0.8.9, unchanged).

use super::*;
/// Which global axis a direction is along, if any.
pub(super) fn axis_of(d: V) -> Option<usize> {
    (0..3).find(|&i| (d[i].abs() - 1.0).abs() < 1e-12)
}

/// A one-way or gapped restraint direction.
pub(super) struct Cond {
    pub(super) support: u32,
    pub(super) node: u32,
    pub(super) pt: usize,
    pub(super) dir: V,
    /// 0 = rigid.
    pub(super) k: f64,
    pub(super) gap: f64,
    pub(super) one_way: bool,
    pub(super) u0: [f64; N_OPE],
}

/// A soil spring at a buried point (0.5.4): along `dir`, elastic with stiffness k up to the ultimate
/// load fu, then yielding at fu; the plus and minus sides may differ (uplift and bearing).
pub(super) struct SoilSp {
    pub(super) element: u32,
    pub(super) pt: usize,
    pub(super) dir: V,
    pub(super) k: [f64; 2],
    pub(super) fu: [f64; 2],
}

impl SoilSp {
    /// The state for a movement v along dir: ±1 elastic on that side, ±2 yielded.
    pub(super) fn classify(&self, v: f64) -> i8 {
        let (side, s) = if v >= 0.0 { (0, 1) } else { (1, -1) };
        if self.k[side] * v.abs() > self.fu[side] * (1.0 + 1e-9) { 2 * s } else { s }
    }
    /// The force on the pipe along dir in a state, at movement v.
    pub(super) fn force(&self, state: i8, v: f64) -> f64 {
        match state {
            2 => -self.fu[0],
            -2 => self.fu[1],
            1 => -self.k[0] * v,
            _ => -self.k[1] * v,
        }
    }
}

/// A support with friction: its own directions (the load that presses it) and the directions across
/// them, along which the pipe can stick or slide.
pub(super) struct Fric {
    pub(super) support: u32,
    pub(super) node: u32,
    pub(super) pt: usize,
    pub(super) across: Vec<V>,
    pub(super) mu: f64,
}

/// Unit directions across the given ones (the plane across one direction, the line across two).
pub(super) fn across(normals: &[V]) -> Vec<V> {
    match normals {
        [n] => {
            let e = (0..3).min_by(|&a, &b| n[a].abs().total_cmp(&n[b].abs())).map(|i| { let mut v = [0.0; 3]; v[i] = 1.0; v }).unwrap_or([1.0, 0.0, 0.0]);
            let b1 = unit(sub(e, scale(*n, dot(e, *n))));
            vec![b1, unit(cross(*n, b1))]
        }
        [a, b] => vec![unit(cross(*a, *b))],
        _ => vec![],
    }
}

/// The friction state of one support while a case settles.
#[derive(Clone, Copy)]
pub(super) enum FState {
    Stick,
    /// Sliding, with the force on the pipe.
    Slide(V),
}

/// Solves the n × n system (n ≤ 3) m x = b by elimination with partial pivoting.
pub(super) fn solve_small(m: &[[f64; 3]; 3], b: &[f64], n: usize) -> Vec<f64> {
    let mut a = [[0.0; 4]; 3];
    for i in 0..n {
        for j in 0..n {
            a[i][j] = m[i][j];
        }
        a[i][3] = b[i];
    }
    for col in 0..n {
        let piv = (col..n).max_by(|&x, &y| a[x][col].abs().total_cmp(&a[y][col].abs())).unwrap_or(col);
        a.swap(col, piv);
        let d = if a[col][col].abs() < 1e-300 { 1e-300 } else { a[col][col] };
        for r in 0..n {
            if r != col {
                let f = a[r][col] / d;
                for k in col..4 {
                    a[r][k] -= f * a[col][k];
                }
            }
        }
    }
    (0..n).map(|i| a[i][3] / if a[i][i].abs() < 1e-300 { 1e-300 } else { a[i][i] }).collect()
}

/// The sliding friction force at one contact, in the coordinates of its directions across (one to
/// three): with the pipe's movement there `v0` without this contact's friction and its flexibility
/// `c` there (m/N), find F with |F| = `limit` against the movement v = v0 + c F. None: it sticks
/// (the force that would hold it, c⁻¹ v0, is within the limit). With one direction it is direct;
/// with more, the size s of the movement solves |(I + limit c / s)⁻¹ v0| = s, found by bisection
/// (the left side minus s falls from positive to −|v0| on (0, |v0|]).
pub(super) fn slide_force(v0: &[f64], c: &[[f64; 3]; 3], limit: f64) -> Option<Vec<f64>> {
    let n = v0.len();
    let len = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    match n {
        0 => None,
        1 => (v0[0].abs() > limit * c[0][0]).then(|| vec![-limit * v0[0].signum()]),
        _ => {
            if len(&solve_small(c, v0, n)) <= limit {
                return None;
            }
            let v_of = |s: f64| {
                let mut m = [[0.0; 3]; 3];
                for i in 0..n {
                    for j in 0..n {
                        m[i][j] = limit * c[i][j] / s + if i == j { 1.0 } else { 0.0 };
                    }
                }
                solve_small(&m, v0, n)
            };
            let (mut lo, mut hi) = (0.0, len(v0));
            for _ in 0..200 {
                let mid = 0.5 * (lo + hi);
                if len(&v_of(mid)) > mid { lo = mid } else { hi = mid }
            }
            let v = v_of(hi);
            let l = len(&v).max(1e-300);
            Some(v.iter().map(|x| -limit * x / l).collect())
        }
    }
}

/// The supports with friction at one point, settled as one contact (0.7.19): a rest and a guide at
/// a node share the direction along the pipe, and deciding each one's sticking on its own made them
/// hand it to each other on every solve, never settling. `across`: the directions friction can act
/// in, the span of every member's own (orthonormal).
pub(super) struct FricGroup {
    pub(super) pt: usize,
    pub(super) members: Vec<usize>,
    pub(super) across: Vec<V>,
}

pub(super) fn fric_groups(frics: &[Fric]) -> Vec<FricGroup> {
    let mut out: Vec<FricGroup> = vec![];
    for (j, fr) in frics.iter().enumerate() {
        let k = match out.iter().position(|c| c.pt == fr.pt) {
            Some(k) => k,
            None => {
                out.push(FricGroup { pt: fr.pt, members: vec![], across: vec![] });
                out.len() - 1
            }
        };
        let c = &mut out[k];
        c.members.push(j);
        for &b in &fr.across {
            let r = c.across.iter().fold(b, |acc, e| sub(acc, scale(*e, dot(acc, *e))));
            if norm(r) > 1e-6 && c.across.len() < 3 {
                c.across.push(unit(r));
            }
        }
    }
    out
}

/// The linear supports, for the load that presses a support with friction.
pub(super) struct Linear<'a> {
    pub(super) owners: &'a HashMap<usize, Vec<u32>>,
    pub(super) springs: &'a [Spring],
}

/// Up to this many supports with friction, sliding forces use the exact flexibility from the start.
pub(super) const EXACT_FRICS: usize = 64;
/// With more, the estimated flexibility gets this many solves before the exact one takes over.
pub(super) const FAST_ITER: u32 = 40;

/// The most solves of one case while one-way and gapped supports and friction settle.
pub(super) const MAX_ITER: u32 = 200;

/// The pressure a case puts on a segment whose pressures in cases 1–9 (and the hydrotest) are `pp`:
/// a sum case's own, a range's none (it cancels), a combination's its parts' with their factors by
/// its rule (0.7.25).
pub(super) fn combo_pressure(m: &Model, c: &LoadCase, pp: &[f64; N_OPE + 1], depth: u32) -> f64 {
    if depth > 32 {
        return 0.0;
    }
    match &c.recipe {
        Recipe::Sum { p, .. } if (1..=HYDRO_P).contains(p) => pp[*p as usize - 1],
        Recipe::Sum { .. } | Recipe::Range { .. } => 0.0,
        Recipe::Combo { rule, parts } => {
            let v: Vec<f64> = parts.iter().filter_map(|x| m.cases.iter().find(|y| y.id == x.case).map(|y| x.factor * combo_pressure(m, y, pp, depth + 1))).collect();
            if v.is_empty() { 0.0 } else { rule.apply(&v) }
        }
    }
}

/// Your own factors (0.7.28) in place of the calculated ones, each where it is given (not 0).
pub(super) fn over_sif(o: Option<&crate::model::SifOver>, s: Sif) -> Sif {
    match o {
        None => s,
        Some(o) => Sif { ii: if o.ii > 0.0 { o.ii } else { s.ii }, io: if o.io > 0.0 { o.io } else { s.io }, k: if o.k > 0.0 { o.k } else { s.k }, h: s.h },
    }
}

/// Forces and moments (global) into the axes of a direction t (x along t), and back (0.7.26).
pub(super) fn to_axes(t: V, v: &[f64; 6]) -> [f64; 6] {
    let (x, y, z) = axes(t);
    let (f, m) = ([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
    [dot(f, x), dot(f, y), dot(f, z), dot(m, x), dot(m, y), dot(m, z)]
}
pub(super) fn from_axes(t: V, l: &[f64; 6]) -> [f64; 6] {
    let (x, y, z) = axes(t);
    let f = add(add(scale(x, l[0]), scale(y, l[1])), scale(z, l[2]));
    let m = add(add(scale(x, l[3]), scale(y, l[4])), scale(z, l[5]));
    [f[0], f[1], f[2], m[0], m[1], m[2]]
}

/// The fixed points inside a straight pipe where its forces are found (0.7.25): every eighth.
pub(super) const NI: usize = 7;

/// The light stiffness an open support keeps when nothing else holds the piping in its direction
/// (1 N/mm): only used when the case could not be solved without it.
pub(super) const K_OPEN: f64 = 1e3;

/// A slip joint with packing friction (0.8.4): its ends' points, its axis, the friction (N), the
/// stiffness that holds its sleeve while it sticks (the pipe's EA over the joint's length, times the
/// rigid factor), and the joint body's own growth in the case being solved (its thermal strain,
/// pressure elongation and cold spring times its length), which a stuck sleeve still lets it grow.
#[derive(Clone, Copy)]
pub(super) struct Slip {
    pub(super) seg: usize,
    pub(super) a: usize,
    pub(super) b: usize,
    pub(super) t: V,
    pub(super) ff: f64,
    pub(super) ks: f64,
    pub(super) free: f64,
}

impl Slip {
    /// The sleeve's own sliding (+ opening) along its axis: the ends' movement less the body's growth.
    pub(super) fn slid(&self, u: &[f64]) -> f64 {
        (0..3).map(|d| (u[6 * self.b + d] - u[6 * self.a + d]) * self.t[d]).sum::<f64>() - self.free
    }
}

/// One case solved with its one-way and gapped supports.
pub(super) struct CondSolve {
    pub(super) u: Vec<f64>,
    pub(super) ku: Vec<f64>,
    pub(super) f: Vec<f64>,
    /// −1 touching on the minus side (pushing the pipe along +dir), +1 on the plus side, 0 open.
    pub(super) state: Vec<i8>,
    /// The stiffness each support was given as a spring (0: held exactly, or open), and its share
    /// of a reaction held exactly with others.
    pub(super) spring_k: Vec<f64>,
    pub(super) share: Vec<f64>,
    pub(super) iterations: u32,
    pub(super) stats: Stats,
    pub(super) settled: bool,
    pub(super) soft: bool,
    /// Per support with friction: the force on the pipe, the support's load, and its state.
    pub(super) friction: Vec<(V, f64, &'static str)>,
    /// Per soil spring: the force on the pipe and whether it has yielded; and its state (±1 elastic
    /// on that side, ±2 yielded), for the dynamics in the operating state.
    pub(super) soil: Vec<(V, bool)>,
    pub(super) sstate: Vec<i8>,
    /// Per slip joint (0.8.4): its packing's force on the pipe (+ resisting its opening) and
    /// whether it sticks or slides.
    pub(super) slip: Vec<(f64, &'static str)>,
}

/// A slip joint's state while a case settles: sticking (its sleeve held where it was installed), or
/// sliding with the packing's force (+ resisting its opening).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum SlipState {
    Stick,
    Slide(f64),
}

/// Solve one case with its one-way and gapped supports and its friction: start touching (a one-way
/// rest without a gap) or open (a gap) and sticking, solve, and change every support whose state
/// is wrong (and every sliding force that moved), until none changes. If the open supports leave the
/// piping free to move, they keep a light stiffness (K_OPEN).
#[allow(clippy::too_many_arguments)]
pub(super) fn solve_conditional(sys: &System, held: &[bool], f: &[f64], fixed: &[f64], conds: &[Cond], frics: &[Fric], soils: &[SoilSp], slips: &[Slip], lin: &Linear, dcase: u8, locked: Option<&[i8]>) -> Result<CondSolve, String> {
    // Locked (0.7.8): the states another case left, kept; a closed gap holds the pipe where it is.
    let mut state: Vec<i8> = match locked {
        Some(st) => st.to_vec(),
        None => conds.iter().map(|c| if c.gap == 0.0 { -1 } else { 0 }).collect(),
    };
    // Soil springs start elastic on their minus side (the pipe's weight presses down on the soil).
    let mut sstate: Vec<i8> = vec![-1; soils.len()];
    let cts = fric_groups(frics);
    let mut fstate: Vec<FState> = vec![FState::Stick; cts.len()];
    // One-way and gapped supports that chatter (0.7.19): when the states come back to ones already
    // tried, change only the most wrong support at a time (the most pulled-on first).
    let mut seen: Vec<Vec<i8>> = vec![state.clone()];
    // The last change of each contact's sliding force: a change that reverses the last one is
    // halved, so sliding supports that pull on each other settle instead of swinging (0.7.19).
    let mut last_df: Vec<V> = vec![[0.0; 3]; cts.len()];
    // The same for contacts at different points that take turns sticking and sliding: once the
    // pattern repeats, only the most overloaded contact changes in a solve.
    let mut seen_f: Vec<Vec<bool>> = vec![vec![false; cts.len()]];
    let mut fric_one = false;
    // A contact that keeps flipping on its own sits at its limit with no slip: after a few flips it
    // stays sliding with the force at the limit (slip on the point of starting), never more than it
    // had (a limit raised by other supports' friction must not feed itself).
    let mut nflips: Vec<u32> = vec![0; cts.len()];
    let mut one_at_a_time = false;
    // Slip joints (0.8.4) start sticking; when their patterns repeat, one changes at a time.
    let mut jstate: Vec<SlipState> = vec![SlipState::Stick; slips.len()];
    let mut seen_j: Vec<Vec<bool>> = vec![vec![false; slips.len()]];
    let mut slip_one = false;
    let u0 = |c: &Cond| if dcase > 0 { c.u0[dcase as usize - 1] } else { 0.0 };
    let gap_of = |c: &Cond| if locked.is_some() { 0.0 } else { c.gap };
    let fscale = f.iter().map(|v| v.abs()).fold(0.0, f64::max).max(1.0);
    let (mut iter, mut soft) = (0, false);
    // A sliding force is found from the support's flexibility. Exactly (one extra solve per sliding
    // direction) with few supports; with many, estimated from the stiffness at its own node, which
    // costs nothing and settles to the same answer (the flexibility only speeds the settling), and
    // exactly again if that has not settled within FAST_ITER solves.
    let mut exact = cts.len() <= EXACT_FRICS;
    let disp = |u: &[f64], pt: usize| [u[6 * pt], u[6 * pt + 1], u[6 * pt + 2]];
    loop {
        iter += 1;
        let (mut s2, mut h2, mut x2, mut f2) = (System { n: sys.n, k: sys.k.clone(), f: vec![] }, held.to_vec(), fixed.to_vec(), f.to_vec());
        let mut spring_k = vec![0.0; conds.len()];
        for (i, c) in conds.iter().enumerate() {
            if state[i] == 0 && !soft {
                continue;
            }
            let target = state[i] as f64 * gap_of(c) + u0(c);
            match (axis_of(c.dir), c.k == 0.0, state[i]) {
                (Some(ax), true, s) if s != 0 && !held[6 * c.pt + ax] => {
                    let dof = 6 * c.pt + ax;
                    h2[dof] = true;
                    x2[dof] = target * c.dir[ax];
                }
                (_, _, s) => {
                    let kk = if s == 0 { K_OPEN } else if c.k == 0.0 { RIGID } else { c.k };
                    spring_k[i] = kk;
                    for a in 0..3 {
                        for b in 0..3 {
                            s2.add(6 * c.pt + a, 6 * c.pt + b, kk * c.dir[a] * c.dir[b]);
                        }
                        f2[6 * c.pt + a] += kk * target * c.dir[a];
                    }
                }
            }
        }
        // Soil: elastic springs, or the ultimate load where it has yielded.
        for (i, sp) in soils.iter().enumerate() {
            let s = sstate[i];
            let kk = if s.abs() == 1 { sp.k[if s > 0 { 0 } else { 1 }] } else if soft { K_OPEN } else { 0.0 };
            for a in 0..3 {
                for b in 0..3 {
                    if kk > 0.0 {
                        s2.add(6 * sp.pt + a, 6 * sp.pt + b, kk * sp.dir[a] * sp.dir[b]);
                    }
                }
                if s.abs() == 2 {
                    f2[6 * sp.pt + a] += sp.force(s, 0.0) * sp.dir[a];
                }
            }
        }
        // Slip joints: a sticking one holds its two ends together along its axis (a stiff link
        // between them); a sliding one pushes them apart or together with its packing's force.
        for (j, sl) in slips.iter().enumerate() {
            match jstate[j] {
                SlipState::Stick => {
                    for a in 0..3 {
                        for b in 0..3 {
                            let kv = sl.ks * sl.t[a] * sl.t[b];
                            s2.add(6 * sl.a + a, 6 * sl.a + b, kv);
                            s2.add(6 * sl.b + a, 6 * sl.b + b, kv);
                            s2.add(6 * sl.a + a, 6 * sl.b + b, -kv);
                            s2.add(6 * sl.b + a, 6 * sl.a + b, -kv);
                        }
                        // The link's own length grows with the joint's body.
                        f2[6 * sl.a + a] -= sl.ks * sl.free * sl.t[a];
                        f2[6 * sl.b + a] += sl.ks * sl.free * sl.t[a];
                    }
                }
                SlipState::Slide(fj) => {
                    for d in 0..3 {
                        f2[6 * sl.a + d] += fj * sl.t[d];
                        f2[6 * sl.b + d] -= fj * sl.t[d];
                    }
                }
            }
        }
        // Touching supports held exactly on the same unknown share its reaction equally (found by
        // the 0.2.0 review: each reported all of it).
        let mut share = vec![1.0; conds.len()];
        {
            let exact = |i: usize| -> Option<usize> { let c = &conds[i]; (state[i] != 0 && spring_k[i] == 0.0 && c.k == 0.0).then_some(())?; let ax = axis_of(c.dir)?; (!held[6 * c.pt + ax]).then_some(6 * c.pt + ax) };
            for i in 0..conds.len() {
                if let Some(dof) = exact(i) {
                    let n = (0..conds.len()).filter(|&j| exact(j) == Some(dof)).count();
                    share[i] = 1.0 / n as f64;
                }
            }
        }
        // Friction: a sticking support holds the pipe across its direction where nothing else does
        // (exactly along a global axis, else a stiff spring); a sliding one pushes with its force.
        // `live[j]`: the directions it acts in, and whether each is held exactly.
        let mut live: Vec<Vec<(V, bool)>> = vec![vec![]; cts.len()];
        for (j, fr) in cts.iter().enumerate() {
            for &b in &fr.across {
                match axis_of(b) {
                    Some(ax) if h2[6 * fr.pt + ax] => {}
                    Some(_) => live[j].push((b, true)),
                    None => live[j].push((b, false)),
                }
            }
            match fstate[j] {
                FState::Stick => {
                    for &(b, exact) in &live[j] {
                        if exact {
                            h2[6 * fr.pt + axis_of(b).unwrap()] = true;
                        } else {
                            for a in 0..3 {
                                for c in 0..3 {
                                    s2.add(6 * fr.pt + a, 6 * fr.pt + c, RIGID * b[a] * b[c]);
                                }
                            }
                        }
                    }
                }
                FState::Slide(force) => {
                    for a in 0..3 {
                        f2[6 * fr.pt + a] += force[a];
                    }
                    if soft {
                        for &(b, _) in &live[j] {
                            for a in 0..3 {
                                for c in 0..3 {
                                    s2.add(6 * fr.pt + a, 6 * fr.pt + c, K_OPEN * b[a] * b[c]);
                                }
                            }
                        }
                    }
                }
            }
        }
        if !exact && iter > FAST_ITER {
            exact = true;
        }
        // With the case, a unit load along each direction a sliding support acts in: its flexibility.
        let mut cases = vec![(f2.clone(), x2)];
        for (j, fr) in cts.iter().enumerate() {
            if let (true, FState::Slide(..)) = (exact, fstate[j]) {
                for &(b, _) in &live[j] {
                    let mut e = vec![0.0; sys.n];
                    for a in 0..3 {
                        e[6 * fr.pt + a] = b[a];
                    }
                    cases.push((e, vec![0.0; sys.n]));
                }
            }
        }
        let (sol, stats) = match s2.solve_many(&h2, &cases) {
            Ok(x) => x,
            Err(e) if !soft && e.contains("without resistance") && (state.contains(&0) || fstate.iter().any(|f| matches!(f, FState::Slide(_))) || sstate.iter().any(|s| s.abs() == 2)) => {
                soft = true;
                iter -= 1;
                continue;
            }
            Err(e) => return Err(e),
        };
        let mut cols = sol.into_iter();
        let u = cols.next().unwrap_or_default();
        let ku = s2.mul(&u);
        let used = state.clone();
        let mut changed = false;
        // Soil: the force each spring put on the pipe in this solve, and its state for the next.
        let sstate_used = sstate.clone();
        let mut sout = Vec::with_capacity(soils.len());
        for (i, sp) in soils.iter().enumerate() {
            let v = dot(sp.dir, disp(&u, sp.pt));
            let s = sstate[i];
            let fv = sp.force(s, v) - if soft && s.abs() == 2 { K_OPEN * v } else { 0.0 };
            sout.push((scale(sp.dir, fv), s.abs() == 2));
            let next = sp.classify(v);
            if next != s {
                sstate[i] = next;
                changed = true;
            }
        }
        // The changes this solve calls for, each with how wrong the support is (a support pulled on
        // ranks above one the pipe moved into).
        let mut moves: Vec<(usize, i8, f64)> = vec![];
        for (i, c) in conds.iter().enumerate() {
            let v = dot(c.dir, disp(&u, c.pt)) - u0(c);
            let r = conds_reaction(c, state[i], spring_k[i], share[i], &u, &ku, &f2, u0(c), gap_of(c));
            let next = if locked.is_some() { state[i] } else { match state[i] {
                0 if v < -c.gap - 1e-9 => -1,
                0 if v > c.gap + 1e-9 && !c.one_way => 1,
                -1 if r < -1e-9 * fscale => 0,
                1 if r > 1e-9 * fscale => 0,
                s => s,
            } };
            if next != state[i] {
                let how = if state[i] != 0 { 1.0 + r.abs() / fscale } else { (v.abs() - c.gap).abs() / (v.abs() + c.gap + 1e-12) };
                moves.push((i, next, how));
            }
        }
        if one_at_a_time && moves.len() > 1 {
            let best = moves.iter().cloned().fold(moves[0], |a, b| if b.2 > a.2 { b } else { a });
            moves = vec![best];
        }
        for &(i, next, _) in &moves {
            state[i] = next;
            changed = true;
        }
        if !moves.is_empty() {
            if seen.contains(&state) {
                one_at_a_time = true;
            }
            seen.push(state.clone());
        }
        // Friction: the load pressing each support, the force it needs to stick, and its slide. Sliding
        // forces are updated one support after another (Gauss–Seidel): `ug` follows each change
        // through the supports' flexibility, so supports at one node do not overshoot each other.
        let mut ug = u.clone();
        let mut kblock: HashMap<usize, [[f64; 3]; 3]> = HashMap::new();
        if !exact {
            let pts: std::collections::HashSet<usize> = frics.iter().map(|f| f.pt).collect();
            for &(i, j, v) in &s2.k {
                if i / 6 == j / 6 && i % 6 < 3 && j % 6 < 3 && pts.contains(&(i / 6)) {
                    kblock.entry(i / 6).or_insert([[0.0; 3]; 3])[i % 6][j % 6] += v;
                }
            }
        }
        let mut fout = vec![([0.0; 3], 0.0, "free"); frics.len()];
        // Contacts that changed between sticking and sliding: (contact, state before, how overloaded).
        let mut flips: Vec<(usize, FState, f64)> = vec![];
        for (j, fr) in cts.iter().enumerate() {
            // The load pressing each member (rounding noise counts as none), and the contact's limit:
            // the sum of each member's μ times its load.
            let mut presses = Vec::with_capacity(fr.members.len());
            for &mi in &fr.members {
                let fm = &frics[mi];
                let mut press = [0.0; 3];
                for (&dof, owners) in lin.owners {
                    if dof / 6 == fm.pt && dof % 6 < 3 && owners.contains(&fm.support) {
                        press[dof % 6] += (ku[dof] - f2[dof]) / owners.len() as f64;
                    }
                }
                for sp in lin.springs.iter().filter(|s| s.support == fm.support && !s.rot) {
                    let su0 = if dcase > 0 { sp.u0[dcase as usize - 1] } else { 0.0 };
                    press = add(press, scale(sp.dir, -sp.k * (dot(sp.dir, disp(&u, sp.pt)) - su0)));
                }
                for (i, c) in conds.iter().enumerate().filter(|(_, c)| c.support == fm.support) {
                    press = add(press, scale(c.dir, conds_reaction(c, used[i], spring_k[i], share[i], &u, &ku, &f2, u0(c), gap_of(c))));
                }
                let pn = norm(press);
                presses.push(if pn < 1e-9 * fscale { 0.0 } else { pn });
            }
            let limits: Vec<f64> = fr.members.iter().zip(&presses).map(|(&mi, p)| frics[mi].mu * p).collect();
            let limit: f64 = limits.iter().sum();
            // Settled to 1e-6 of the limit, or to rounding of the case's loads (0.7.19: an absolute
            // 1e-9 N never settled for loads of hundreds of newtons).
            let tol = 1e-6 * limit + 1e-9 * fscale;
            let (force, label) = match fstate[j] {
                FState::Stick => {
                    let mut need = [0.0; 3];
                    for &(b, exact) in &live[j] {
                        let r = if exact { let ax = axis_of(b).unwrap(); (ku[6 * fr.pt + ax] - f2[6 * fr.pt + ax]) * b[ax] } else { -RIGID * dot(b, disp(&u, fr.pt)) };
                        need = add(need, scale(b, r));
                    }
                    if norm(need) > limit + tol {
                        let d = unit(need);
                        flips.push((j, fstate[j], norm(need) / limit.max(1e-300)));
                        fstate[j] = FState::Slide(scale(d, limit));
                        changed = true;
                    }
                    (need, if live[j].is_empty() { "free" } else { "sticking" })
                }
                FState::Slide(force) => {
                    // The movement without this support's own friction, and its flexibility there.
                    let dirs: Vec<V> = live[j].iter().map(|x| x.0).collect();
                    let flex: Vec<Vec<f64>> = if exact { (0..dirs.len()).map(|_| cols.next().unwrap_or_default()).collect() } else { vec![] };
                    let mut c = [[0.0; 3]; 3];
                    if exact {
                        for (a, ba) in dirs.iter().enumerate() {
                            for (b, col) in flex.iter().enumerate() {
                                c[a][b] = if col.is_empty() { 0.0 } else { dot(*ba, disp(col, fr.pt)) };
                            }
                        }
                    } else {
                        // The node's own stiffness across the support, inverted.
                        let kb = kblock.get(&fr.pt).copied().unwrap_or([[0.0; 3]; 3]);
                        let kk = |a: V, b: V| (0..3).map(|i| (0..3).map(|j| a[i] * kb[i][j] * b[j]).sum::<f64>()).sum::<f64>();
                        // The node's stiffness across the contact, inverted column by column.
                        let nd = dirs.len();
                        let mut km = [[0.0; 3]; 3];
                        for a in 0..nd {
                            for b in 0..nd {
                                km[a][b] = kk(dirs[a], dirs[b]);
                            }
                        }
                        for col in 0..nd {
                            let mut e = vec![0.0; nd];
                            e[col] = 1.0;
                            let x = solve_small(&km, &e, nd);
                            for row in 0..nd {
                                c[row][col] = x[row];
                            }
                        }
                    }
                    let fc: Vec<f64> = dirs.iter().map(|b| dot(*b, force)).collect();
                    let v0: Vec<f64> = dirs.iter().enumerate().map(|(a, b)| dot(*b, disp(&ug, fr.pt)) - (0..dirs.len()).map(|k| c[a][k] * fc[k]).sum::<f64>()).collect();
                    let fnew = slide_force(&v0, &c, limit);
                    let pinned = nflips[j] >= 6 && limit > 0.0;
                    if fnew.is_none() && !pinned {
                        flips.push((j, fstate[j], 0.0));
                        fstate[j] = FState::Stick;
                        changed = true;
                    }
                    let mut fnew = fnew.unwrap_or_else(|| if pinned { let at = scale(unit(force), limit.min(norm(force))); dirs.iter().map(|b| dot(*b, at)).collect() } else { vec![0.0; dirs.len()] });
                    if matches!(fstate[j], FState::Slide(_)) {
                        let to = dirs.iter().zip(&fnew).fold([0.0; 3], |acc, (b, x)| add(acc, scale(*b, *x)));
                        let mut d = sub(to, force);
                        if dot(d, last_df[j]) < 0.0 {
                            d = scale(d, 0.5);
                            fnew = dirs.iter().map(|b| dot(*b, add(force, d))).collect();
                        }
                        last_df[j] = d;
                    }
                    for (b, col) in flex.iter().enumerate() {
                        if !col.is_empty() {
                            let df = fnew[b] - fc[b];
                            for (x, y) in ug.iter_mut().zip(col) {
                                *x += df * y;
                            }
                        }
                    }
                    if matches!(fstate[j], FState::Slide(_)) {
                        let next = dirs.iter().zip(&fnew).fold([0.0; 3], |acc, (b, x)| add(acc, scale(*b, *x)));
                        if norm(sub(next, force)) > tol {
                            changed = true;
                        }
                        fstate[j] = FState::Slide(next);
                    }
                    // With the light stiffness, its small force is part of the support's load too.
                    let light = if soft { live[j].iter().fold([0.0; 3], |acc, (b, _)| add(acc, scale(*b, -K_OPEN * dot(*b, disp(&u, fr.pt))))) } else { [0.0; 3] };
                    (add(force, light), if limit == 0.0 { "free" } else { "sliding" })
                }
            };
            for (k, &mi) in fr.members.iter().enumerate() {
                let part = if limit > 0.0 { limits[k] / limit } else { 1.0 / fr.members.len() as f64 };
                fout[mi] = (scale(force, part), presses[k], label);
            }
        }
        if !flips.is_empty() {
            if fric_one && flips.len() > 1 {
                let keep = flips.iter().enumerate().fold(0, |a, (i, f)| if f.2 > flips[a].2 { i } else { a });
                for (i, &(j, before, _)) in flips.iter().enumerate() {
                    if i != keep {
                        fstate[j] = before;
                    }
                }
            }
            for &(j, before, _) in &flips {
                if std::mem::discriminant(&before) != std::mem::discriminant(&fstate[j]) {
                    nflips[j] += 1;
                }
            }
            let pattern: Vec<bool> = fstate.iter().map(|f| matches!(f, FState::Slide(_))).collect();
            if seen_f.contains(&pattern) {
                fric_one = true;
            }
            seen_f.push(pattern);
        }
        // Slip joints: a sticking one slides once the force its sleeve holds is over its friction
        // (then the friction opposes that movement); a sliding one sticks once, with its friction
        // acting, it would move the other way (the push on it is less than the friction).
        let mut jout = Vec::with_capacity(slips.len());
        let mut jflips: Vec<(usize, SlipState, f64)> = vec![];
        for (j, sl) in slips.iter().enumerate() {
            let du = sl.slid(&u);
            match jstate[j] {
                SlipState::Stick => {
                    let held_f = sl.ks * du;
                    jout.push((held_f, "sticking"));
                    if held_f.abs() > sl.ff + 1e-9 * fscale.max(sl.ff) {
                        jflips.push((j, SlipState::Slide(du.signum() * sl.ff), held_f.abs() / sl.ff));
                    }
                }
                SlipState::Slide(fj) => {
                    jout.push((fj, "sliding"));
                    if du * fj <= 0.0 {
                        jflips.push((j, SlipState::Stick, du.abs() * sl.ks / sl.ff));
                    }
                }
            }
        }
        if slip_one && jflips.len() > 1 {
            let best = jflips.iter().cloned().fold(jflips[0], |a, b| if b.2 > a.2 { b } else { a });
            jflips = vec![best];
        }
        for &(j, next, _) in &jflips {
            jstate[j] = next;
            changed = true;
        }
        if !jflips.is_empty() {
            let pattern: Vec<bool> = jstate.iter().map(|x| matches!(x, SlipState::Slide(_))).collect();
            if seen_j.contains(&pattern) {
                slip_one = true;
            }
            seen_j.push(pattern);
        }
        if !changed || iter >= MAX_ITER {
            // The states this solve used, so the loads always match it (also when it did not settle).
            return Ok(CondSolve { u, ku, f: f2, state: used, spring_k, share, iterations: iter, stats, settled: !changed, soft, friction: fout, soil: sout, sstate: sstate_used, slip: jout });
        }
    }
}

/// The force a support puts on the pipe along its direction: held exactly (K u − f at its unknown),
/// as a spring (−k (u − target)), or nothing when open.
/// `gap`: the support's gap, or 0 in a case with locked states (a closed gap holds the pipe where it is).
#[allow(clippy::too_many_arguments)]
pub(super) fn conds_reaction(c: &Cond, state: i8, spring_k: f64, share: f64, u: &[f64], ku: &[f64], f: &[f64], u0: f64, gap: f64) -> f64 {
    if spring_k > 0.0 {
        let v = dot(c.dir, [u[6 * c.pt], u[6 * c.pt + 1], u[6 * c.pt + 2]]);
        return -spring_k * (v - (state as f64 * gap + u0));
    }
    if state == 0 {
        return 0.0;
    }
    let ax = axis_of(c.dir).unwrap_or(0);
    let dof = 6 * c.pt + ax;
    (ku[dof] - f[dof]) * c.dir[ax] * share
}

pub(super) struct Spring {
    pub(super) support: u32,
    pub(super) pt: usize,
    pub(super) dir: V,
    pub(super) rot: bool,
    pub(super) k: f64,
    /// Imposed displacement along the direction, cases 1–9.
    pub(super) u0: [f64; N_OPE],
}
