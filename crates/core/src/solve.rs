//! The analysis: the element stiffnesses assembled (sparse), the supports, every load case solved
//! with one factorisation, the reactions, the forces in the pipe, the code stresses, the support and
//! nozzle loads, and the equilibrium check of every case.
//!
//! Supports along the global axes that are rigid hold their degree of freedom exactly (with its
//! imposed displacement as a prescribed value); skewed or flexible ones are springs (a skewed rigid
//! restraint is a spring of 1e12 N/m). Load cases are linear sums of basic loads (weight, thermal,
//! imposed displacements, wind, static seismic), and ranges are differences of two cases, so
//! everything is exact for linear supports.
//!
//! Wind on an element is q Cd D (w − (w·t) t) per metre: the design pressure q, the shape factor,
//! the outside diameter over insulation and cladding, and the part of the wind direction w across
//! the element's chord t. Static seismic is the operating weight per metre times the factors (g).
//!
//! One-way rests and supports with a gap are solved by iteration, case by case: each is either
//! touching (held at its gap, like a linear support) or open (no load), and the case is solved
//! again until no support changes state: a touching one must push the pipe, not pull it, and an
//! open one must not be passed by the pipe. Ranges stay differences of the two cases' results.
//!
//! Friction joins the same iteration: a support with friction first holds the pipe across its own
//! direction (sticking); when the force that needs is more than μ × the support's load it slides,
//! and pushes against the pipe's movement across it with exactly μ × that load.

use crate::code::{self, Loads, Sif};
use crate::elements::{Elem, Line, Props, Section};
use crate::geom::{Geom, Seg, Shape};
use crate::library::interp;
use crate::mat::*;
use crate::model::{CaseKind, ComboRule, Comp, Contents, JointKind, LoadCase, Model, Recipe, RigidKind, SupKind, HYDRO_P, N_OPE, N_PAT, RIGID};
use crate::sparse::{Stats, System};
use serde::Serialize;
use std::collections::HashMap;

/// The reference temperature of the mean expansion tables (21 °C).
pub const T_REF: f64 = 294.15;
pub const WATER: f64 = 1000.0;

/// A support's load on the pipe in one case (global axes: FX FY FZ MX MY MZ).
#[derive(Clone, Debug, Serialize)]
pub struct Reaction {
    pub support: u32,
    pub node: u32,
    pub f: [f64; 6],
}

/// A support's load in an operating case with the hot modulus (0.7.29): the installed state's load
/// plus the thermal part (operating less installed) times Em/Ea, the modulus at the case's
/// temperature over the installed one, of the pipe at the support (the code's reaction equation
/// with no cold spring factor: a cold spring is in the analysis itself).
#[derive(Clone, Debug, Serialize)]
pub struct HotLoad {
    pub support: u32,
    pub node: u32,
    /// The operating case.
    pub case: u32,
    pub ratio: f64,
    pub f: [f64; 6],
}

/// The loads a nozzle carries from the pipe, in the nozzle's axes: axial (along the nozzle) and
/// the two directions across it, and the resultants with their checks.
#[derive(Clone, Debug, Serialize)]
pub struct NozzleLoad {
    pub nozzle: u32,
    pub node: u32,
    /// Fa, Fb, Fc, Ma (torsion), Mb, Mc.
    pub local: [f64; 6],
    pub shear: f64,
    pub bending: f64,
    /// Ratios to the allowable axial force, shear, torsion and bending (0 where none is given).
    pub ratios: [f64; 4],
    pub pass: Option<bool>,
}

/// The state of a one-way or gapped support in one case.
#[derive(Clone, Debug, Serialize)]
pub struct Contact {
    pub support: u32,
    pub node: u32,
    pub dir: V,
    /// "touching", "open", or "lifted off" (a one-way rest that is open).
    pub state: &'static str,
    /// The pipe's movement along the support's direction, relative to the support (m).
    pub movement: f64,
    pub gap: f64,
}

/// The friction at a support in one case.
#[derive(Clone, Debug, Serialize)]
pub struct Friction {
    pub support: u32,
    pub node: u32,
    /// "sticking", "sliding" or "free" (no load on the support, or nothing to slide along).
    pub state: &'static str,
    /// The friction force on the pipe (global, N), the support's load across which it acts, and μ.
    pub force: V,
    pub normal: f64,
    pub mu: f64,
}

/// The code stress at one point of one case.
#[derive(Clone, Debug, Serialize)]
pub struct Stress {
    pub seg: usize,
    pub end: u8,
    pub point: usize,
    pub stress: f64,
    pub allow: f64,
    pub ratio: f64,
    pub pass: bool,
    pub ii: f64,
    pub io: f64,
    /// 0.7.25: where along the segment (m from its start): 0 or its length at an end (`end` 0 or 1);
    /// inside a straight pipe (`end` 2), the point whose stress is the highest and above both ends'.
    pub at: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct CaseResult {
    pub id: u32,
    pub name: String,
    pub kind: CaseKind,
    /// Displacements and rotations of every point (m, rad).
    pub disp: Vec<[f64; 6]>,
    /// The forces and moments in the pipe at each segment's start and end, in the segment's local
    /// axes (x along the pipe, y up, z across): Fx (axial), Fy, Fz, Mx (torsion), My, Mz.
    pub forces: Vec<[[f64; 6]; 2]>,
    pub reactions: Vec<Reaction>,
    pub nozzles: Vec<NozzleLoad>,
    /// The code stress at every segment end (sustained, expansion range, occasional cases).
    pub stresses: Vec<Stress>,
    /// Sum of the applied loads and of the reactions (forces, and moments about the model's centre,
    /// `Results::moment_centre`; about the origin before 0.8.4).
    pub applied: [f64; 6],
    pub reacted: [f64; 6],
    pub imbalance: f64,
    /// The worst stress ratio and where.
    pub worst: Option<usize>,
    /// One-way and gapped supports: their state, and the solves it took to settle them.
    pub contacts: Vec<Contact>,
    pub iterations: u32,
    /// Supports with friction: sticking or sliding, and the friction force.
    pub friction: Vec<Friction>,
    /// Rotating equipment checked against the published criteria (sum cases only).
    pub equipment: Vec<crate::equip::EquipCheck>,
    /// Flanged joints checked for leakage by the equivalent pressure (sum cases only).
    pub flanges: Vec<crate::flange::FlangeCheck>,
    /// The response spectrum's combined case (equilibrium does not apply to it).
    pub spectrum: bool,
    /// A combination by a rule that drops signs (0.7.6): its values are each one's own extreme, so
    /// equilibrium does not apply to it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub combined: bool,
    /// The soil's loads on buried pipe (0.5.4), point by point.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub soil: Vec<crate::soil::SoilLoad>,
    /// Every expansion joint's movement across it (0.7.16), for the maker's limits.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub joints: Vec<JointMove>,
    /// 0.7.24: "ok"; "stabilized" (open supports kept a light stiffness so the case could be
    /// solved); "not settled" (one-way supports and friction did not settle: the results are not
    /// valid and no check of the case is a pass). A range or combination takes its worst part's.
    pub status: &'static str,
    /// 0.7.24: points of this case whose code stress could not be checked (see `Results::unchecked`).
    pub unchecked: usize,
}

/// 0.7.24: elements whose code stresses were not checked, why, and in which cases.
#[derive(Clone, Debug, Serialize)]
pub struct Unchecked {
    pub element: u32,
    pub reason: String,
    pub cases: Vec<String>,
}

/// An expansion joint's movement in one case (0.7.16): the change of length across it (+ opening),
/// the parallel offset of its ends (the ends' mean rotation taken out) and the angle between its
/// ends (rad), and a slip joint's packing force on the pipe (N, + resisting its opening): its
/// friction while it slides, the force its sleeve holds while it sticks.
#[derive(Clone, Debug, Serialize)]
pub struct JointMove {
    pub element: u32,
    pub seg: usize,
    pub kind: crate::model::JointKind,
    pub axial: f64,
    pub lateral: f64,
    pub angle: f64,
    pub friction: f64,
    /// A slip joint's state in a load case (0.8.4): "sticking", "sliding" or "free" (no packing
    /// friction, or a case solved with another's support states); "" for other joints and in
    /// ranges and combinations.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub state: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct Results {
    /// The hash of the model these results were calculated from (`model::model_hash`), so a report
    /// shows whether its results and its model match.
    pub model_hash: String,
    /// 0.7.27: what the analysis was calculated with and where its data came from.
    pub basis: crate::basis::Basis,
    /// 0.7.29: the operating support loads with the hot modulus.
    pub hot: Vec<HotLoad>,
    /// 0.7.30: elements divided for the dynamics (element, pieces).
    pub divided: Vec<(u32, usize)>,
    /// 0.7.24: elements whose code stresses were not checked, and why.
    pub unchecked: Vec<Unchecked>,
    /// 0.7.26: the allowable range's factor f the checks used (the window shows this one).
    pub range_factor: f64,
    pub geom: Geom,
    pub cases: Vec<CaseResult>,
    pub walls: Vec<code::Wall>,
    /// Stress intensification at each segment end (for the tables).
    pub sifs: Vec<[Sif; 2]>,
    pub stats: Stats,
    pub warnings: Vec<String>,
    pub version: &'static str,
    /// The spring hangers as sized for this analysis.
    pub hangers: Vec<HangerDesign>,
    /// The relief valves' thrust (applied in the cases with relief).
    pub reliefs: Vec<crate::relief::ReliefResult>,
    /// Vessel nozzles linked to the piping's nozzle points: their necks under the piping loads.
    pub vessel_links: Vec<crate::vessel::LinkCheck>,
    /// Natural modes, lowest first (0.4.1).
    pub modes: Vec<Mode>,
    /// 0.8.4: the load case whose support states the modes were found in ("" = installed: every
    /// one-way rest and gap touching), and how many one-way or gapped supports were open in it.
    pub modal_case: String,
    pub modal_open: usize,
    /// 0.8.4: the point the equilibrium check takes the moments about (the middle of the model's
    /// extent), so where the model sits does not change it.
    pub moment_centre: [f64; 3],
    /// The mass that moves in each direction (kg), for the participation fractions.
    pub mass: [f64; 3],
    /// Each support's design loads over the load cases (0.7.7), and the cases they are taken from.
    pub design: Vec<DesignLoad>,
    pub design_cases: Vec<u32>,
    /// 0.8.6: the support schedule (the loads on the steel, and the governing cases as whole cases),
    /// over the design cases less the combinations that drop signs.
    pub schedule: Vec<crate::schedule::ScheduleRow>,
    pub schedule_cases: Vec<u32>,
    /// 0.8.6: each machine's checks over the load cases, with the governing case.
    pub machines: Vec<crate::schedule::MachineReport>,
    /// 0.8.8: external pressure and the pressure test.
    pub pressure: crate::pressure::PressureResults,
}

/// A support's design loads (0.7.7): of each force and moment (global axes, what the support puts
/// on the pipe, as in the support loads), the largest and the smallest over the load cases, with
/// the case each comes from; and the largest resultant force and moment, with theirs.
#[derive(Clone, Debug, Serialize)]
pub struct DesignLoad {
    pub support: u32,
    pub node: u32,
    pub max: [f64; 6],
    pub max_case: [u32; 6],
    pub min: [f64; 6],
    pub min_case: [u32; 6],
    pub force: f64,
    pub force_case: u32,
    pub moment: f64,
    pub moment_case: u32,
}

/// The cases a support is designed for: the loads (sums and combinations) of every kind but the
/// expansion range; not ranges (an occasional range is the occasional loads' own effect, not a load
/// the support carries), nor the spectrum's or the harmonic case (amplitudes without signs).
pub fn design_cases(m: &Model, cases: &[CaseResult]) -> Vec<u32> {
    cases.iter().filter(|c| c.kind != CaseKind::Exp && !c.spectrum && m.cases.iter().any(|x| x.id == c.id && matches!(x.recipe, Recipe::Sum { .. } | Recipe::Combo { .. }))).map(|c| c.id).collect()
}

/// Each support's design loads over the given cases.
pub fn design_loads(cases: &[CaseResult], ids: &[u32]) -> Vec<DesignLoad> {
    let used: Vec<&CaseResult> = ids.iter().filter_map(|id| cases.iter().find(|c| c.id == *id)).collect();
    let Some(first) = used.first() else { return vec![] };
    first.reactions.iter().map(|x0| {
        let mut d = DesignLoad { support: x0.support, node: x0.node, max: [f64::NEG_INFINITY; 6], max_case: [0; 6], min: [f64::INFINITY; 6], min_case: [0; 6], force: -1.0, force_case: 0, moment: -1.0, moment_case: 0 };
        for c in &used {
            let Some(r) = c.reactions.iter().find(|y| y.support == x0.support) else { continue };
            for k in 0..6 {
                if r.f[k] > d.max[k] {
                    (d.max[k], d.max_case[k]) = (r.f[k], c.id);
                }
                if r.f[k] < d.min[k] {
                    (d.min[k], d.min_case[k]) = (r.f[k], c.id);
                }
            }
            let (f, mm) = (norm([r.f[0], r.f[1], r.f[2]]), norm([r.f[3], r.f[4], r.f[5]]));
            if f > d.force {
                (d.force, d.force_case) = (f, c.id);
            }
            if mm > d.moment {
                (d.moment, d.moment_case) = (mm, c.id);
            }
        }
        d
    }).collect()
}

/// A natural mode: its frequency (Hz) and period (s), its shape at every point (mass-normalised:
/// φᵀ M φ = 1), the participation factor Γ = φᵀ M r in X, Y and Z, and the effective mass as a
/// fraction of the total in each direction (Γ² / Σ m).
#[derive(Clone, Debug, Serialize)]
pub struct Mode {
    pub n: usize,
    pub freq: f64,
    pub period: f64,
    pub shape: Vec<[f64; 6]>,
    pub participation: [f64; 3],
    pub mass_frac: [f64; 3],
}

/// One spring hanger's sizing: its hot load (the weight it carries with the pipe held level there),
/// its travel from cold to hot in operating case 1 (up positive, relative to its attachment if
/// that moves; from the installed state with the cold spring pulled in, when there is one), and
/// the spring chosen: its rate,
/// cold load C = H + k Δ and load variation |k Δ| / H. With no spring that fits, a constant-force
/// support carrying H. Since 0.7.11 the spring must fit every operating case: `cases` gives each
/// one's travel and the load the spring then carries, C − k Δⱼ.
#[derive(Clone, Debug, Serialize)]
pub struct HangerDesign {
    pub support: u32,
    pub node: u32,
    pub hot: f64,
    pub travel: f64,
    /// Each operating case used: its number, the travel, and the spring's load C − k Δ.
    pub cases: Vec<HangerCase>,
    /// The case with the largest load variation.
    pub governs: u8,
    /// The spring size's name, or "constant" when none fits.
    pub size: String,
    pub k: f64,
    pub cold: f64,
    pub variability: f64,
    pub range: [f64; 2],
}

#[derive(Clone, Debug, Serialize)]
pub struct HangerCase {
    pub case: u8,
    pub travel: f64,
    pub load: f64,
}

/// Choose a spring for hot load `hot` and the travels of the operating cases (up positive), the
/// first the design case (case 1): the first size in the table whose working range holds the hot
/// load, the cold load C = H + k Δ₁ and every case's load C − k Δⱼ, with every case's load
/// variation |k Δⱼ| / H within the limit. None: no size fits.
pub fn choose_spring(table: &[crate::model::SpringSize], hot: f64, travels: &[f64], limit: f64) -> Option<(usize, f64)> {
    if hot <= 0.0 || travels.is_empty() {
        return None;
    }
    table.iter().enumerate().find_map(|(i, s)| {
        let cold = hot + s.k * travels[0];
        let inside = |x: f64| x >= s.min - 1e-9 && x <= s.max + 1e-9;
        let fits = inside(hot) && inside(cold) && travels.iter().all(|t| inside(cold - s.k * t) && (s.k * t).abs() / hot <= limit + 1e-12);
        fits.then_some((i, cold))
    })
}

/// Analyse the model. With spring hangers, they are sized first: (1) weight alone with each hanger
/// held rigidly gives its hot load H; (2) every operating case used, with each hanger pushing up a
/// constant H, gives its travels Δⱼ (from the installed state, which has the cold spring pulled in
/// when there is one); (3) a spring is chosen from the table that fits them all (cold load
/// H + k Δ₁); then every case is solved with the chosen springs (rate k, preloaded with the cold
/// load).
pub fn analyze(m: &Model) -> Result<Results, String> {
    let mut r = analyze_model(m)?;
    r.model_hash = crate::model::model_hash(m);
    Ok(r)
}

fn analyze_model(m: &Model) -> Result<Results, String> {
    let hangers: Vec<u32> = m.supports.iter().filter(|s| matches!(s.kind, SupKind::Hanger { .. })).map(|s| s.id).collect();
    // The geometry first, so its errors are not reported as the hangers' (0.7.21).
    if !m.elements.is_empty() {
        Geom::build(m)?;
    }
    if hangers.is_empty() || m.elements.is_empty() {
        let mut r = solve_model(m)?;
        r.vessel_links = crate::vessel::link_checks(m, &r.cases);
        return Ok(r);
    }
    let run = |kind_of: &dyn Fn(u32) -> SupKind, recipe: Recipe| -> Result<Results, String> {
        let mut mm = m.clone();
        for s in &mut mm.supports {
            if hangers.contains(&s.id) {
                s.kind = kind_of(s.id);
            }
        }
        mm.cases = vec![LoadCase { id: mm.next, name: "DESIGN".into(), kind: CaseKind::Ope, recipe, states: 0 }];
        mm.next += 1;
        solve_model(&mm).map_err(|e| format!("Sizing the spring hangers: {e}"))
    };
    // 1. The hot loads: the operating weight with each hanger held rigidly (contents, no heat).
    let r1 = run(&|_| SupKind::Restraint { dir: [0.0, 1.0, 0.0] }, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: 0, d: 0, p: 0, wind: false, seis: false, relief: false, neg: false, cs: false })?;
    let hot: HashMap<u32, f64> = hangers.iter().map(|&id| (id, r1.cases[0].reactions.iter().find(|x| x.support == id).map_or(0.0, |x| x.f[1]))).collect();
    // 2. The travels: each operating case used, with each hanger carrying its hot load as a constant
    // force, from the installed state (W + P1 with the cold spring pulled in, when there is one; the
    // unloaded shape, where a hanger carrying its hot load stays put, when there is none).
    let cs = m.elements.iter().any(|e| e.cold > 0.0);
    let used: Vec<u8> = crate::cases::used(m).iter().enumerate().filter(|(_, u)| **u).map(|(i, _)| i as u8 + 1).collect();
    let constant = |id: u32| SupKind::Constant { load: hot[&id].max(0.0) };
    let mut ops = vec![];
    for &k in &used {
        ops.push((k, run(&constant, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: k, d: k, p: k, wind: false, seis: false, relief: false, neg: false, cs })?));
    }
    let base = if cs { Some(run(&constant, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: 0, d: 0, p: 1, wind: false, seis: false, relief: false, neg: false, cs: true })?) } else { None };
    let r2 = &ops[0].1;
    // 3. The springs.
    let mut warnings = vec![];
    let mut designs = vec![];
    let mut fm = m.clone();
    for s in &mut fm.supports {
        if !hangers.contains(&s.id) {
            continue;
        }
        let h = hot[&s.id];
        let pt = r2.geom.node_point[&s.node];
        // The travel against the hanger's own attachment, which may move in the case (found by the
        // 0.2.0 review: the pipe's absolute movement left the hot load off by k u0).
        let y0 = base.as_ref().map_or(0.0, |b| b.cases[0].disp[pt][1]);
        let travels: Vec<f64> = ops.iter().map(|(k, r)| r.cases[0].disp[pt][1] - y0 - s.disp[*k as usize - 1][1]).collect();
        let travel = travels[0];
        let d = match choose_spring(&m.settings.springs, h, &travels, m.settings.variability) {
            Some((i, cold)) => {
                let sz = &m.settings.springs[i];
                let cases: Vec<HangerCase> = ops.iter().zip(&travels).map(|((k, _), t)| HangerCase { case: *k, travel: *t, load: cold - sz.k * t }).collect();
                let gi = (0..travels.len()).max_by(|&a, &b| travels[a].abs().total_cmp(&travels[b].abs())).unwrap_or(0);
                HangerDesign { support: s.id, node: s.node, hot: h, travel, cases, governs: ops[gi].0, size: sz.name.clone(), k: sz.k, cold, variability: (sz.k * travels[gi]).abs() / h, range: [sz.min, sz.max] }
            }
            None => {
                warnings.push(if h <= 0.0 {
                    format!("The spring hanger at node {} carries no weight (hot load {:.0} N): it is left as a constant support of 0 N. Remove it, or move it where the pipe hangs.", s.node, h)
                } else {
                    format!("No spring in the table fits the hanger at node {} in every operating case (hot load {:.0} N, travels {} mm): it is a constant-force support carrying the hot load.", s.node, h, travels.iter().map(|t| format!("{:.1}", t * 1e3)).collect::<Vec<_>>().join(", "))
                });
                let cases: Vec<HangerCase> = ops.iter().zip(&travels).map(|((k, _), t)| HangerCase { case: *k, travel: *t, load: h.max(0.0) }).collect();
                HangerDesign { support: s.id, node: s.node, hot: h, travel, cases, governs: 1, size: "constant".into(), k: 0.0, cold: h.max(0.0), variability: 0.0, range: [0.0, 0.0] }
            }
        };
        s.kind = SupKind::Hanger { k: d.k, cold: d.cold };
        designs.push(d);
    }
    let mut res = solve_model(&fm)?;
    res.warnings.extend(warnings);
    res.hangers = designs;
    res.vessel_links = crate::vessel::link_checks(m, &res.cases);
    Ok(res)
}

/// Everything about one segment the solver needs.
struct Part {
    el: Elem,
    sec: (Section, Section),
    /// Weight per length with the contents (N/m, down), and as filled each way (0.8.3), in the
    /// order of `fill_ix`: with the contents, full of water, empty.
    w: f64,
    w_fill: [f64; 3],
    /// Thermal strain in cases 1–9.
    strain: [f64; N_OPE],
    /// Pressure elongation's strain at pressures 1–9 (0 when not chosen).
    pstrain: [f64; N_OPE],
    /// The cold spring's strain (negative: the pipe is made short), in the cases that pull it in.
    cs: f64,
    e_cold: f64,
    mat: u32,
    /// Corrosion allowance at the start and the end (a reducer's ends may differ).
    corrosion: [f64; 2],
    /// Pressures in cases 1–9 and the hydrotest (index HYDRO_P − 1).
    p: [f64; N_OPE + 1],
    t: [f64; N_OPE],
    sif: [Sif; 2],
    /// The plane normal for in-plane moments (bends and tees); none on straight pipe.
    plane: [Option<V>; 2],
    /// At a tee's branch: the effective section modulus on the nominal and the corroded walls.
    ze: [Option<(f64, f64)>; 2],
    /// An expansion joint's equivalent stiffness (EA, κGA, GJ, EI).
    over: Option<[f64; 4]>,
    /// A hinged, gimbal or slip joint's flexibility at its middle (0.7.16).
    joint: Option<crate::elements::Joint>,
    /// Mass per length (kg/m), for the natural frequencies.
    mass_len: f64,
    /// A jacket's core pipe's outside diameter (0 otherwise): the jacket's pressure acts on the
    /// annulus between them.
    core_od: f64,
}

/// The equivalent beam of an expansion joint of length `l` with the maker's spring rates: EA = ka l,
/// GJ = kt l, EI = kθ l (a pure moment turns it by M / kθ), and the shear flexibility that makes a
/// parallel offset (ends kept parallel) take F = k_lat δ: δ = F l³/(12 EI) + F l/(κGA). A rate of 0
/// is rigid (the pipe's own value times the rigid factor). When the lateral rate is higher than the
/// angular rate allows (k_lat > 12 kθ / l²) there is no shear flexibility left: the second value
/// says so.
pub fn bellows_beam(b: &crate::model::Bellows, l: f64, pipe: (f64, f64, f64, f64)) -> ([f64; 4], bool) {
    let rf = crate::elements::RIGID_FACTOR;
    let (ea0, gas0, gj0, ei0) = pipe;
    let ka = if b.tied || b.axial == 0.0 { ea0 * rf } else { b.axial * l };
    let gj = if b.torsion == 0.0 { gj0 * rf } else { b.torsion * l };
    let ei = if b.angular == 0.0 { ei0 * rf } else { b.angular * l };
    let (gas, capped) = if b.lateral == 0.0 {
        (gas0 * rf, false)
    } else {
        let rest = 1.0 / b.lateral - l.powi(3) / (12.0 * ei);
        if rest > 0.0 { (l / rest, false) } else { (gas0 * rf, true) }
    };
    ([ka, gas, gj, ei], capped)
}

/// The section at fraction s of a segment (a reducer's changes along it).
fn sec_at(m: &Model, pa: u32, pb: u32, s: f64) -> Section {
    let (a, b) = (m.pipe(pa), m.pipe(pb));
    let (oa, ta) = a.map_or((0.1683, 0.0071), |p| (p.od, p.wall));
    let (ob, tb) = b.map_or((oa, ta), |p| (p.od, p.wall));
    Section::new(oa + (ob - oa) * s, ta + (tb - ta) * s)
}

/// Weight per length of a pipe with its contents (or full of water), insulation and cladding.
pub fn weight(m: &Model, pipe: u32, rho_steel: f64, water: bool) -> f64 {
    weight_g(m, pipe, rho_steel, water, m.settings.g)
}

/// The same with gravity g: with g = 1 it is the mass per length (kg/m).
pub fn weight_g(m: &Model, pipe: u32, rho_steel: f64, water: bool, g: f64) -> f64 {
    weight_fill(m, pipe, rho_steel, if water { Contents::Water } else { Contents::Operating }, g)
}

/// The density of what fills a pipe whose contents are `rho` (0.8.3).
pub fn fill_rho(fill: Contents, rho: f64) -> f64 {
    match fill {
        Contents::Operating => rho,
        Contents::Water => WATER,
        Contents::Empty => 0.0,
    }
}

/// The index of a filling in `Part::w_fill` and the weight loads.
fn fill_ix(fill: Contents) -> usize {
    match fill {
        Contents::Operating => 0,
        Contents::Water => 1,
        Contents::Empty => 2,
    }
}
const FILLS: [Contents; 3] = [Contents::Operating, Contents::Water, Contents::Empty];

/// The weight per length filled as said, at gravity g (0.8.3).
pub fn weight_fill(m: &Model, pipe: u32, rho_steel: f64, fill: Contents, g: f64) -> f64 {
    let Some(p) = m.pipe(pipe) else { return 0.0 };
    let pi4 = std::f64::consts::PI / 4.0;
    let id = p.od - 2.0 * p.wall;
    let metal = pi4 * (p.od * p.od - id * id) * rho_steel;
    let fluid = pi4 * id * id * fill_rho(fill, p.fluid_rho);
    let d1 = p.od + 2.0 * p.ins_t;
    let d2 = d1 + 2.0 * p.clad_t;
    let ins = pi4 * (d1 * d1 - p.od * p.od) * p.ins_rho + pi4 * (d2 * d2 - d1 * d1) * p.clad_rho;
    (metal + fluid + ins) * g
}

/// The thermal strain of a material from the installed temperature to t: mean coefficients from
/// 21 °C, so ΔL/L = α(t)(t − 21 °C) − α(t₀)(t₀ − 21 °C).
pub fn strain(alpha: &[[f64; 2]], t: f64, t0: f64) -> f64 {
    interp(alpha, t) * (t - T_REF) - interp(alpha, t0) * (t0 - T_REF)
}

/// The axis of the pipe at a point, for guides and line stops: the run through it (two directions
/// that are opposite; at a tee the branch is left out), or the one segment at an end. At a corner
/// there is no single axis: the first segment's is used and the caller warns (found by review:
/// averaging every segment skewed a line stop at a tee).
fn pipe_dir(g: &Geom, pt: usize) -> (V, bool) {
    let dirs: Vec<V> = g.segs.iter().filter(|s| !s.jacket).filter_map(|s| if s.a == pt { Some(g.at(s, 0.0).1) } else if s.b == pt { Some(scale(g.at(s, 1.0).1, -1.0)) } else { None }).collect();
    for (i, a) in dirs.iter().enumerate() {
        for b in &dirs[i + 1..] {
            if dot(*a, *b) < -0.999 {
                return (unit(*a), true);
            }
        }
    }
    match dirs.len() {
        0 => ([1.0, 0.0, 0.0], false),
        1 => (unit(dirs[0]), true),
        _ => (unit(dirs[0]), false),
    }
}

/// The restraint directions of a support: (direction, rotational, stiffness (0 = rigid)).
fn restraints(kind: &SupKind, k: f64, t: V) -> Vec<(V, bool, f64)> {
    let ax = |i: usize| { let mut v = [0.0; 3]; v[i] = 1.0; v };
    match kind {
        // A flexible anchor's stiffness is for its three movements; it holds the rotations rigidly.
        SupKind::Anchor => (0..6).map(|i| (ax(i % 3), i >= 3, if i >= 3 { 0.0 } else { k })).collect(),
        SupKind::Rest => vec![([0.0, 1.0, 0.0], false, k)],
        SupKind::Guide => {
            let lat = cross([0.0, 1.0, 0.0], t);
            if norm(lat) < 0.1 { vec![(ax(0), false, k), (ax(2), false, k)] } else { vec![(unit(lat), false, k)] }
        }
        SupKind::Linestop => vec![(unit(t), false, k)],
        SupKind::Restraint { dir } => vec![(unit(*dir), false, k)],
        SupKind::Spring { dir, k } => vec![(unit(*dir), false, *k)],
        SupKind::Rotspring { dir, k } => vec![(unit(*dir), true, *k)],
        SupKind::Constant { .. } => vec![],
        SupKind::Hanger { k, .. } if *k > 0.0 => vec![([0.0, 1.0, 0.0], false, *k)],
        SupKind::Hanger { .. } => vec![],
    }
}

/// The six restraints of an anchor at a flexible nozzle with axis `a`: along the axis (axial
/// stiffness), across it in the circumferential direction c and the longitudinal direction l of
/// the vessel (shear), turning about the axis (torsion), about c (longitudinal bending: the moment
/// in the plane of the nozzle and the vessel's axis) and about l (circumferential bending).
/// A stiffness of 0 holds rigidly.
pub fn nozzle_restraints(z: &crate::model::Nozzle, a: V) -> Vec<(V, bool, f64)> {
    let a = unit(a);
    let v = if norm(z.vessel) > 1e-9 { unit(z.vessel) } else { [0.0, 1.0, 0.0] };
    let c0 = cross(a, v);
    // A nozzle along the vessel's axis (on a head) has no longitudinal plane: any perpendicular will do.
    let c = if norm(c0) > 1e-6 { unit(c0) } else { axes(a).2 };
    let l = cross(c, a);
    let k = z.stiff;
    vec![(a, false, k[0]), (c, false, k[1]), (l, false, k[1]), (a, true, k[2]), (c, true, k[3]), (l, true, k[4])]
}

/// The supports at a nozzle that are the equipment connection, and those at the same point that
/// are not (0.8.2). The nozzle's loads are the reactions of the connection only: the anchors at
/// the nozzle's point (the equipment holding the pipe; at a flexible nozzle, the nozzle's wall).
/// With no anchor there, the rigid restraints (rests, guides, line stops, one-direction
/// restraints) stand for the equipment. Springs, hangers, constant-force supports and rotational
/// springs carry the pipe, not the equipment: they are never counted. An empty connection means
/// the nozzle's loads are not checked.
pub(crate) fn nozzle_holders<'a>(m: &'a Model, g: &Geom, pt: usize) -> (Vec<&'a crate::model::Support>, Vec<&'a crate::model::Support>) {
    let at: Vec<&'a crate::model::Support> = m.supports.iter().filter(|sp| g.node_point.get(&sp.node) == Some(&pt)).collect();
    let rigid = |sp: &&crate::model::Support| matches!(sp.kind, SupKind::Rest | SupKind::Guide | SupKind::Linestop | SupKind::Restraint { .. });
    let anchors = at.iter().any(|sp| sp.kind == SupKind::Anchor);
    at.into_iter().partition(|sp| if anchors { sp.kind == SupKind::Anchor } else { rigid(sp) })
}

/// A support as it is named in messages: its tag, or its kind and id.
fn support_label(sp: &crate::model::Support) -> String {
    let kind = sp.kind.word();
    if sp.tag.trim().is_empty() { format!("the {kind} (support {})", sp.id) } else { format!("the {kind} {}", sp.tag.trim()) }
}

/// Turn the solver's "[dof n]" mark in a mechanism message into the node and the direction nothing
/// holds, so the person can go there.
fn locate_free(e: String, g: &Geom) -> String {
    let Some(i) = e.find(" [dof ") else { return e };
    let Some(j) = e[i..].find(']') else { return e };
    let Ok(dof) = e[i + 6..i + j].parse::<usize>() else { return e };
    let (pt, d) = (dof / 6, dof % 6);
    let Some(p) = g.points.get(pt) else { return e };
    let how = ["along X", "along Y (vertically)", "along Z", "turning about X", "turning about Y", "turning about Z"][d];
    let node = p.node.map_or(p.label.clone(), |n| n.to_string());
    let rest = e[i + j + 1..].trim_start_matches(':').trim();
    let head = &e[..i];
    format!("{head} at node {node}, {how}: nothing holds it there. {}{}", rest[..1].to_uppercase(), &rest[1..])
}

/// Which global axis a direction is along, if any.
fn axis_of(d: V) -> Option<usize> {
    (0..3).find(|&i| (d[i].abs() - 1.0).abs() < 1e-12)
}

/// A one-way or gapped restraint direction.
struct Cond {
    support: u32,
    node: u32,
    pt: usize,
    dir: V,
    /// 0 = rigid.
    k: f64,
    gap: f64,
    one_way: bool,
    u0: [f64; N_OPE],
}

/// A soil spring at a buried point (0.5.4): along `dir`, elastic with stiffness k up to the ultimate
/// load fu, then yielding at fu; the plus and minus sides may differ (uplift and bearing).
struct SoilSp {
    element: u32,
    pt: usize,
    dir: V,
    k: [f64; 2],
    fu: [f64; 2],
}

impl SoilSp {
    /// The state for a movement v along dir: ±1 elastic on that side, ±2 yielded.
    fn classify(&self, v: f64) -> i8 {
        let (side, s) = if v >= 0.0 { (0, 1) } else { (1, -1) };
        if self.k[side] * v.abs() > self.fu[side] * (1.0 + 1e-9) { 2 * s } else { s }
    }
    /// The force on the pipe along dir in a state, at movement v.
    fn force(&self, state: i8, v: f64) -> f64 {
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
struct Fric {
    support: u32,
    node: u32,
    pt: usize,
    across: Vec<V>,
    mu: f64,
}

/// Unit directions across the given ones (the plane across one direction, the line across two).
fn across(normals: &[V]) -> Vec<V> {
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
enum FState {
    Stick,
    /// Sliding, with the force on the pipe.
    Slide(V),
}

/// Solves the n × n system (n ≤ 3) m x = b by elimination with partial pivoting.
fn solve_small(m: &[[f64; 3]; 3], b: &[f64], n: usize) -> Vec<f64> {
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
fn slide_force(v0: &[f64], c: &[[f64; 3]; 3], limit: f64) -> Option<Vec<f64>> {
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
struct FricGroup {
    pt: usize,
    members: Vec<usize>,
    across: Vec<V>,
}

fn fric_groups(frics: &[Fric]) -> Vec<FricGroup> {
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
struct Linear<'a> {
    owners: &'a HashMap<usize, Vec<u32>>,
    springs: &'a [Spring],
}

/// Up to this many supports with friction, sliding forces use the exact flexibility from the start.
const EXACT_FRICS: usize = 64;
/// With more, the estimated flexibility gets this many solves before the exact one takes over.
const FAST_ITER: u32 = 40;

/// The most solves of one case while one-way and gapped supports and friction settle.
const MAX_ITER: u32 = 200;

/// The pressure a case puts on a segment whose pressures in cases 1–9 (and the hydrotest) are `pp`:
/// a sum case's own, a range's none (it cancels), a combination's its parts' with their factors by
/// its rule (0.7.25).
fn combo_pressure(m: &Model, c: &LoadCase, pp: &[f64; N_OPE + 1], depth: u32) -> f64 {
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
fn over_sif(o: Option<&crate::model::SifOver>, s: Sif) -> Sif {
    match o {
        None => s,
        Some(o) => Sif { ii: if o.ii > 0.0 { o.ii } else { s.ii }, io: if o.io > 0.0 { o.io } else { s.io }, k: if o.k > 0.0 { o.k } else { s.k }, h: s.h },
    }
}

/// Forces and moments (global) into the axes of a direction t (x along t), and back (0.7.26).
fn to_axes(t: V, v: &[f64; 6]) -> [f64; 6] {
    let (x, y, z) = axes(t);
    let (f, m) = ([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
    [dot(f, x), dot(f, y), dot(f, z), dot(m, x), dot(m, y), dot(m, z)]
}
fn from_axes(t: V, l: &[f64; 6]) -> [f64; 6] {
    let (x, y, z) = axes(t);
    let f = add(add(scale(x, l[0]), scale(y, l[1])), scale(z, l[2]));
    let m = add(add(scale(x, l[3]), scale(y, l[4])), scale(z, l[5]));
    [f[0], f[1], f[2], m[0], m[1], m[2]]
}

/// The fixed points inside a straight pipe where its forces are found (0.7.25): every eighth.
const NI: usize = 7;

/// The light stiffness an open support keeps when nothing else holds the piping in its direction
/// (1 N/mm): only used when the case could not be solved without it.
const K_OPEN: f64 = 1e3;

/// A slip joint with packing friction (0.8.4): its ends' points, its axis, the friction (N), the
/// stiffness that holds its sleeve while it sticks (the pipe's EA over the joint's length, times the
/// rigid factor), and the joint body's own growth in the case being solved (its thermal strain,
/// pressure elongation and cold spring times its length), which a stuck sleeve still lets it grow.
#[derive(Clone, Copy)]
struct Slip {
    seg: usize,
    a: usize,
    b: usize,
    t: V,
    ff: f64,
    ks: f64,
    free: f64,
}

impl Slip {
    /// The sleeve's own sliding (+ opening) along its axis: the ends' movement less the body's growth.
    fn slid(&self, u: &[f64]) -> f64 {
        (0..3).map(|d| (u[6 * self.b + d] - u[6 * self.a + d]) * self.t[d]).sum::<f64>() - self.free
    }
}

/// One case solved with its one-way and gapped supports.
struct CondSolve {
    u: Vec<f64>,
    ku: Vec<f64>,
    f: Vec<f64>,
    /// −1 touching on the minus side (pushing the pipe along +dir), +1 on the plus side, 0 open.
    state: Vec<i8>,
    /// The stiffness each support was given as a spring (0: held exactly, or open), and its share
    /// of a reaction held exactly with others.
    spring_k: Vec<f64>,
    share: Vec<f64>,
    iterations: u32,
    stats: Stats,
    settled: bool,
    soft: bool,
    /// Per support with friction: the force on the pipe, the support's load, and its state.
    friction: Vec<(V, f64, &'static str)>,
    /// Per soil spring: the force on the pipe and whether it has yielded; and its state (±1 elastic
    /// on that side, ±2 yielded), for the dynamics in the operating state.
    soil: Vec<(V, bool)>,
    sstate: Vec<i8>,
    /// Per slip joint (0.8.4): its packing's force on the pipe (+ resisting its opening) and
    /// whether it sticks or slides.
    slip: Vec<(f64, &'static str)>,
}

/// A slip joint's state while a case settles: sticking (its sleeve held where it was installed), or
/// sliding with the packing's force (+ resisting its opening).
#[derive(Clone, Copy, PartialEq)]
enum SlipState {
    Stick,
    Slide(f64),
}

/// Solve one case with its one-way and gapped supports and its friction: start touching (a one-way
/// rest without a gap) or open (a gap) and sticking, solve, and change every support whose state
/// is wrong (and every sliding force that moved), until none changes. If the open supports leave the
/// piping free to move, they keep a light stiffness (K_OPEN).
#[allow(clippy::too_many_arguments)]
fn solve_conditional(sys: &System, held: &[bool], f: &[f64], fixed: &[f64], conds: &[Cond], frics: &[Fric], soils: &[SoilSp], slips: &[Slip], lin: &Linear, dcase: u8, locked: Option<&[i8]>) -> Result<CondSolve, String> {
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
fn conds_reaction(c: &Cond, state: i8, spring_k: f64, share: f64, u: &[f64], ku: &[f64], f: &[f64], u0: f64, gap: f64) -> f64 {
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

struct Spring {
    support: u32,
    pt: usize,
    dir: V,
    rot: bool,
    k: f64,
    /// Imposed displacement along the direction, cases 1–9.
    u0: [f64; N_OPE],
}

/// Analyse the model as it is (hangers with their rate and cold load): every load case, with
/// stresses, support and nozzle loads.
fn solve_model(m: &Model) -> Result<Results, String> {
    let t0 = std::time::Instant::now();
    if m.elements.is_empty() {
        return Err("There is nothing to analyze yet: type the piping in the element table.".into());
    }
    let g = Geom::build(m)?;
    let mut warnings = g.warnings.clone();
    // 0.7.24: material properties used past the ends of their tables (the end value is held), and
    // vacuum, whose external pressure on the pipe is not checked.
    {
        let c_of = |k: f64| format!("{:.0} °C", k - 273.15);
        let mut said = std::collections::HashSet::new();
        for e in &m.elements {
            let (Some(mat), Some(cond)) = (m.material(e.material), m.cond(e.cond)) else { continue };
            let temps: Vec<f64> = std::iter::once(m.settings.ambient).chain(cond.t.iter().copied().filter(|t| *t > 0.0)).collect();
            for (what, t) in [("elastic modulus", &mat.e), ("expansion", &mat.alpha)] {
                if t.is_empty() {
                    continue;
                }
                let hi = t[t.len() - 1][0];
                // Below the table (a cold case) the first value is held, as the codes hold the
                // room-temperature allowable down to the material's lowest temperature; above it
                // the material is outside its data.
                if let Some(x) = temps.iter().find(|x| **x > hi + 1e-6) {
                    if said.insert((mat.id, what)) {
                        warnings.push(format!("{}: its {what} table ends at {}, but the model reaches {}: the last value is used there. Extend the table.", mat.name, c_of(hi), c_of(*x)));
                    }
                }
            }
            if cond.p.iter().any(|p| *p < 0.0) && said.insert((cond.id, "vacuum")) {
                warnings.push(format!("{}: a pressure below atmospheric (vacuum). The pipe under the outside pressure is in Results › Pressure (the code check only with the chart factors from your code edition); the pressure's part of the sustained stress is taken as 0.", cond.name));
            }
        }
    }
    // Each sum case's solve: "ok", "stabilized" or "not settled" (0.7.24).
    let mut solved_as: HashMap<u32, &'static str> = HashMap::new();
    let amb = m.settings.ambient;
    // ---------------------------------------------------------------- the parts
    let mut parts: Vec<Part> = vec![];
    for (si, s) in g.segs.iter().enumerate() {
        let mat = m.material(s.material).ok_or("A material is missing.")?;
        let cond = m.cond(s.cond).ok_or("Line conditions are missing.")?;
        let pipe = m.pipe(s.pipe).ok_or("A pipe is missing.")?;
        // Your own factors are for the pipe you gave them on, not its jacket (0.8.0).
        let own = if s.jacket { None } else { m.elements.iter().find(|e| e.id == s.element).and_then(|e| e.sif.as_ref()) };
        let e_cold = interp(&mat.e, amb);
        let gmod = e_cold / (2.0 * (1.0 + mat.nu));
        let (pa, pb) = (s.pipe, s.pipe_b);
        let pmax = cond.p.iter().cloned().fold(0.0, f64::max);
        // The flexibility uses the highest pressure (one stiffness for every case); the SIFs the lowest,
        // which is on the safe side for every case.
        let pmin = cond.p.iter().cloned().fold(f64::INFINITY, f64::min).max(0.0);
        let mut sif = [Sif::ONE; 2];
        let mut plane = [None; 2];
        let mut kflex = 1.0;
        let line = match s.shape {
            Shape::Straight => Line::Straight { a: g.points[s.a].p, b: g.points[s.b].p },
            Shape::Arc { centre, normal, r, angle } => {
                let ra = unit(sub(g.points[s.a].p, centre));
                let b = code::bend(pipe.wall, pipe.od, r, if m.settings.bend_pressure { pmax } else { 0.0 }, e_cold);
                let bi = code::bend(pipe.wall, pipe.od, r, if m.settings.bend_pressure { pmin } else { 0.0 }, e_cold);
                // 0.7.28: your own factors for the bend, where given.
                let b = over_sif(own, Sif { ii: bi.ii, io: bi.io, ..b });
                kflex = b.k;
                sif = [b, b];
                plane = [Some(normal), Some(normal)];
                Line::Arc { centre, ra, tan0: cross(normal, ra), r, angle }
            }
        };
        let rigid = s.rigid.is_some();
        let secf = |x: f64| sec_at(m, pa, pb, x);
        // Hinged, gimbal and slip joints (0.7.16): rigid along their length but for one point at the
        // middle, where the pin turns (by the angular rate) or the sleeve slides (by the axial rate).
        let joint = s.bellows.filter(|b| b.joint != JointKind::Bellows).map(|b| {
            let sec = secf(0.0);
            let l = line.length().max(1e-9);
            let t = unit(sub(line.end(), line.start()));
            let rf = crate::elements::RIGID_FACTOR;
            let rot = |k: f64| if k > 0.0 { 1.0 / k } else { l / (e_cold * sec.i * rf) };
            match b.joint {
                JointKind::Hinged => crate::elements::Joint { at: 0.5, axial: 0.0, rot: rot(b.angular), pin: b.pin_across(t) },
                JointKind::Gimbal => crate::elements::Joint { at: 0.5, axial: 0.0, rot: rot(b.angular), pin: None },
                // A slip joint with no axial rate slides freely: a millionth of the pipe's own axial stiffness.
                _ => crate::elements::Joint { at: 0.5, axial: if b.axial > 0.0 { 1.0 / b.axial } else { l / (e_cold * sec.a * 1e-6) }, rot: 0.0, pin: Some([0.0; 3]) },
            }
        });
        let over = s.bellows.map(|b| {
            let sec = secf(0.0);
            if b.joint != JointKind::Bellows {
                let rf = crate::elements::RIGID_FACTOR;
                return [e_cold * sec.a * rf, gmod * sec.a * crate::elements::KAPPA * rf, gmod * 2.0 * sec.i * rf, e_cold * sec.i * rf];
            }
            let (o, capped) = bellows_beam(&b, line.length().max(1e-9), (e_cold * sec.a, gmod * sec.a * crate::elements::KAPPA, gmod * 2.0 * sec.i, e_cold * sec.i));
            if capped {
                let el = m.elements.iter().find(|e| e.id == s.element);
                warnings.push(format!("The expansion joint {}: its lateral rate is higher than its angular rate and length allow (k_lat ≤ 12 kθ / L²), so it was taken as stiff across. Check the maker's data, or the element's length.", el.map_or(String::new(), |e| format!("{}–{}", e.from, e.to))));
            }
            o
        });
        let el = Elem::new(line, &Props { sec: &secf, e: e_cold, g: gmod, k: kflex, rigid, over, joint })?;
        // Weight: the pipe's own, or a rigid part's weight spread along it, plus the contents.
        // The weight per length (with contents, or with water) at gravity g: a rigid part's or an
        // expansion joint's weight spread along it in place of the pipe's metal; a reducer's the
        // average of its ends. With g = 1 it is the mass per length, for the natural frequencies.
        let reducer_to = match m.elements.iter().find(|e| e.id == s.element).map(|e| e.comp.clone()) { Some(Comp::Reducer { to }) => Some(to), _ => None };
        // Jacketed pipe (0.7.13): the core carries no insulation (the jacket does), and the jacket's
        // contents fill the annulus only, round the core.
        let elem = m.elements.iter().find(|e| e.id == s.element);
        let jacketed = elem.is_some_and(|e| e.jacket != 0);
        let core_od = if s.jacket { elem.and_then(|e| m.pipe(e.pipe)).map_or(0.0, |p| p.od) } else { 0.0 };
        let jacket_off = |fill: Contents, g: f64| -> f64 {
            let pi4 = std::f64::consts::PI / 4.0;
            if s.jacket {
                pi4 * core_od * core_od * fill_rho(fill, pipe.fluid_rho) * g
            } else if jacketed {
                let d1 = pipe.od + 2.0 * pipe.ins_t;
                let d2 = d1 + 2.0 * pipe.clad_t;
                (pi4 * (d1 * d1 - pipe.od * pipe.od) * pipe.ins_rho + pi4 * (d2 * d2 - d1 * d1) * pipe.clad_rho) * g
            } else {
                0.0
            }
        };
        let len = el.line.length().max(1e-9);
        // The weight per length filled one way (0.8.3: with the contents, full of water or empty).
        let wt = |g: f64, fill: Contents| -> f64 {
            let wg = |pipe: u32, rho: f64, fill: Contents| weight_fill(m, pipe, rho, fill, g);
            let mut w = wg(s.pipe, mat.rho, fill);
            let lumped = s.rigid.map(|r| r.1).or(s.bellows.map(|b| b.mass));
            if let Some(mass) = lumped {
                // A rigid part's or a joint's own weight in place of the pipe's metal.
                w += mass * g / len - (wg(s.pipe, mat.rho, Contents::Operating) - wg(s.pipe, 0.0, Contents::Operating));
            }
            if let Some(to) = reducer_to {
                w = (w + wg(to, mat.rho, fill)) / 2.0;
            }
            w - jacket_off(fill, g)
        };
        let mut w_fill = FILLS.map(|f| wt(m.settings.g, f));
        let mass_len = wt(1.0, Contents::Operating) + s.extra / 9.806_65;
        // Flanged joints carry their own SIF (weld neck 1.0, slip-on 1.2).
        if let Some((RigidKind::Slipon, _)) = s.rigid {
            sif = [Sif { ii: 1.2, io: 1.2, k: 1.0, h: 0.0 }; 2];
        }
        if reducer_to.is_some() {
            // The SIF from the cone angle and the small end.
            let (big, small) = (secf(0.0), secf(1.0));
            let (d_big, d_small) = (big.od.max(small.od), big.od.min(small.od));
            let len = el.line.length().max(1e-9);
            let alpha = ((d_big - d_small) / 2.0 / len).atan().to_degrees();
            let st = if small.od < big.od { small } else { big };
            sif = [code::reducer(alpha, st.od, st.wall); 2];
        }
        if reducer_to.is_some() || matches!(s.rigid, Some((RigidKind::Slipon, _))) || (rigid && own.is_some()) {
            sif = sif.map(|x| over_sif(own, x));
        }
        for x in &mut w_fill {
            *x += s.extra;
        }
        let w = w_fill[0];
        let strain3: [f64; N_OPE] = std::array::from_fn(|i| strain(&mat.alpha, cond.t[i], amb));
        // Pressure elongation of straight pipe (not bends, rigid parts or reducers), when chosen. It
        // follows a case's pressure, not its temperature (0.7.25: it was added to the thermal strain,
        // so a case with T1 and P2 took P1's growth, and a pressure-only case none).
        let is_reducer = s.pipe_b != s.pipe;
        let pstrain: [f64; N_OPE] = std::array::from_fn(|i| if m.settings.pressure_elongation && matches!(s.shape, Shape::Straight) && !rigid && !is_reducer && !s.jacket { code::pressure_strain(cond.p[i], pipe.od, pipe.wall, e_cold, mat.nu) } else { 0.0 });
        let _ = si;
        // The cold spring is pulled in over the element's straight pipe as it is drawn: next to a bend
        // that is shorter than node to node (0.7.19: it was spread over the whole length, so the pull-in
        // came out short by the part the bend takes).
        let cs = m.elements.iter().find(|e| e.id == s.element).filter(|e| e.cold > 0.0 && matches!(s.shape, Shape::Straight)).map_or(0.0, |e| {
            let run: f64 = g.segs.iter().filter(|x| x.element == e.id && matches!(x.shape, Shape::Straight)).map(|x| norm(sub(g.points[x.b].p, g.points[x.a].p))).sum();
            -e.cold / run.max(1e-9)
        });
        parts.push(Part { el, sec: (secf(0.0), secf(1.0)), w, w_fill, strain: strain3, pstrain, cs, e_cold, mat: mat.id, corrosion: [pipe.corrosion, m.pipe(s.pipe_b).map_or(pipe.corrosion, |q| q.corrosion)], p: std::array::from_fn(|i| if i < N_OPE { cond.p[i] } else { cond.hydro }), t: cond.t, sif, plane, ze: [None; 2], over, joint, mass_len, core_od });
    }
    // Tees: their SIF at every segment end on the tee's point.
    for t in &g.tees {
        let Some(p) = m.pipe(t.pipe) else { continue };
        // 0.7.28: your own factors for the tee, on the element that has it at its To node.
        let own = m.elements.iter().find(|e| e.to == t.node && matches!(e.comp, Comp::Tee { .. })).and_then(|e| e.sif.as_ref());
        let s = over_sif(own, code::tee(t.kind, p.wall, p.od, t.pad));
        let branch = t.branch.filter(|_| m.settings.branch_ze).and_then(|(el, bp)| Some((el, m.pipe(bp)?)));
        for (i, seg) in g.segs.iter().enumerate().filter(|(_, s)| !s.jacket) {
            for (end, pt) in [(0, seg.a), (1, seg.b)] {
                if pt == t.point {
                    let cur = parts[i].sif[end];
                    parts[i].sif[end] = Sif { ii: cur.ii.max(s.ii), io: cur.io.max(s.io), k: cur.k, h: s.h };
                    parts[i].plane[end] = Some(t.normal);
                    if let Some((_, b)) = branch.filter(|(el, _)| *el == seg.element) {
                        let nominal = code::branch_z(b.od, b.wall, p.wall, s.ii);
                        let corroded = code::branch_z(b.od, b.wall - b.corrosion, p.wall - p.corrosion, s.ii);
                        parts[i].ze[end] = Some((nominal, corroded));
                    }
                }
            }
        }
    }
    // 0.7.28: your own factors at the To node of plain pipe (a branch fitting or weld there), at
    // every segment end on that point, where higher than what is there.
    for e in m.elements.iter().filter(|e| matches!(e.comp, Comp::Pipe) && e.sif.is_some()) {
        let Some(&pt) = g.node_point.get(&e.to) else { continue };
        let o = e.sif.as_ref();
        for (i, seg) in g.segs.iter().enumerate().filter(|(_, s)| !s.jacket) {
            for (end, at) in [(0, seg.a), (1, seg.b)] {
                if at == pt {
                    let x = over_sif(o, Sif::ONE);
                    let cur = parts[i].sif[end];
                    parts[i].sif[end] = Sif { ii: cur.ii.max(x.ii), io: cur.io.max(x.io), ..cur };
                }
            }
        }
    }
    // ---------------------------------------------------------------- assembly
    let np = g.points.len();
    let n = 6 * np;
    let mut sys = System::new(n);
    for (s, p) in g.segs.iter().zip(&parts) {
        let k = p.el.stiffness();
        let dofs: Vec<usize> = (0..6).map(|i| 6 * s.a + i).chain((0..6).map(|i| 6 * s.b + i)).collect();
        for i in 0..12 {
            for j in 0..12 {
                sys.add(dofs[i], dofs[j], k[i][j]);
            }
        }
    }
    // Supports: held degrees of freedom, and springs.
    let mut held = vec![false; n];
    // Every support that holds a degree of freedom rigidly; two or more share its reaction equally
    // (the split between rigid supports in the same direction cannot be calculated).
    let mut hold_owner: HashMap<usize, Vec<u32>> = HashMap::new();
    let mut shared: Vec<u32> = vec![];
    let mut prescribed: Vec<Vec<f64>> = vec![vec![0.0; n]; N_OPE];
    let mut springs: Vec<Spring> = vec![];
    let mut conds: Vec<Cond> = vec![];
    let mut frics: Vec<Fric> = vec![];
    // Each nozzle's axis: given, or along the pipe from the nozzle into it.
    let nozzle_axes: Vec<(u32, usize, V)> = m.nozzles.iter().filter_map(|z| {
        let pt = *g.node_point.get(&z.node)?;
        let a = if norm(z.axis) > 1e-9 { unit(z.axis) } else {
            // Along the pipe, pointing from the nozzle into it.
            let s = g.segs.iter().find(|s| !s.jacket && (s.a == pt || s.b == pt))?;
            let (p, t) = g.at(s, if s.a == pt { 0.0 } else { 1.0 });
            let _ = p;
            if s.a == pt { t } else { scale(t, -1.0) }
        };
        Some((z.id, pt, a))
    }).collect();
    for sp in &m.supports {
        let Some(&pt) = g.node_point.get(&sp.node) else { continue };
        let (t, clear) = pipe_dir(&g, pt);
        // An anchor at a flexible nozzle holds along the nozzle's own axes, with the wall's stiffness.
        let flex = if sp.kind == SupKind::Anchor { m.nozzles.iter().find(|z| z.node == sp.node && z.flexible()) } else { None };
        let list = match flex.and_then(|z| nozzle_axes.iter().find(|x| x.0 == z.id).map(|x| (z, x.2))) {
            Some((z, a)) => nozzle_restraints(z, a),
            None => restraints(&sp.kind, sp.k, t),
        };
        if !clear && matches!(sp.kind, SupKind::Guide | SupKind::Linestop) {
            warnings.push(format!("The guide or line stop at node {} is at a corner, where the pipe has no single axis: it uses the first element's direction. Put it a little along the run, or use a restraint with its direction.", sp.node));
        }
        if sp.has_friction() {
            let normals: Vec<V> = restraints(&sp.kind, sp.k, t).into_iter().filter(|r| !r.1).map(|r| r.0).collect();
            frics.push(Fric { support: sp.id, node: sp.node, pt, across: across(&normals), mu: sp.mu });
        }
        for (dir, rot, k) in list {
            let u0: [f64; N_OPE] = std::array::from_fn(|c| { let d = &sp.disp[c]; dot(dir, if rot { [d[3], d[4], d[5]] } else { [d[0], d[1], d[2]] }) });
            if sp.conditional() && !rot {
                conds.push(Cond { support: sp.id, node: sp.node, pt, dir, k, gap: sp.gap, one_way: sp.one_way && sp.kind == SupKind::Rest, u0 });
                continue;
            }
            match (axis_of(dir), k == 0.0) {
                (Some(ax), true) => {
                    let dof = 6 * pt + ax + if rot { 3 } else { 0 };
                    held[dof] = true;
                    let owners = hold_owner.entry(dof).or_default();
                    if !owners.contains(&sp.id) {
                        owners.push(sp.id);
                    }
                    if owners.len() > 1 && !shared.contains(&sp.node) {
                        shared.push(sp.node);
                    }
                    // 0.7.25: two rigid supports holding one direction must not ask for different
                    // movements there (the last one in the table won, silently).
                    let first = owners.len() == 1;
                    for c in 0..N_OPE {
                        let want = u0[c] * dir[ax];
                        if !first && (prescribed[c][dof] - want).abs() > 1e-9 {
                            let what = if rot { "rotation" } else { "movement" };
                            return Err(format!("Two supports at node {} hold the same direction ({}) but ask for different imposed {what}s in operating case {}: {:.3} and {:.3} {}. Give them the same, or keep one.", sp.node, ["X", "Y", "Z"][ax], c + 1, prescribed[c][dof] * if rot { 180.0 / std::f64::consts::PI } else { 1000.0 }, want * if rot { 180.0 / std::f64::consts::PI } else { 1000.0 }, if rot { "°" } else { "mm" }));
                        }
                        prescribed[c][dof] = want;
                    }
                }
                _ => {
                    let kk = if k == 0.0 { RIGID } else { k };
                    let off = if rot { 3 } else { 0 };
                    for i in 0..3 {
                        for j in 0..3 {
                            sys.add(6 * pt + off + i, 6 * pt + off + j, kk * dir[i] * dir[j]);
                        }
                    }
                    springs.push(Spring { support: sp.id, pt, dir, rot, k: kk, u0 });
                }
            }
        }
    }
    // ---------------------------------------------------------------- basic loads
    // Weight (with the contents, or with water), the thermal loads of each case, and the spring
    // loads of the imposed displacements of each case.
    let mut w_rhs = [vec![0.0; n], vec![0.0; n], vec![0.0; n]];
    let mut rb_w: [Vec<[f64; 6]>; 3] = [vec![[0.0; 6]; parts.len()], vec![[0.0; 6]; parts.len()], vec![[0.0; 6]; parts.len()]];
    let props_of = |i: usize| (g.segs[i].pipe, g.segs[i].pipe_b, parts[i].sif[0].k, g.segs[i].rigid.is_some());
    let over_of = |i: usize| parts[i].over;
    for (i, s) in g.segs.iter().enumerate() {
        let (pa, pb, k, rigid) = props_of(i);
        let secf = |x: f64| sec_at(m, pa, pb, x);
        let mat = m.material(s.material).unwrap();
        let pr = Props { sec: &secf, e: parts[i].e_cold, g: parts[i].e_cold / (2.0 * (1.0 + mat.nu)), k: if matches!(s.shape, Shape::Arc { .. }) { k } else { 1.0 }, rigid, over: over_of(i), joint: parts[i].joint };
        for (wi, w) in parts[i].w_fill.into_iter().enumerate() {
            let (la, lb, rb) = parts[i].el.loads([0.0, -w, 0.0], 0.0, &pr);
            for d in 0..6 {
                w_rhs[wi][6 * s.a + d] += la[d];
                w_rhs[wi][6 * s.b + d] += lb[d];
            }
            rb_w[wi][i] = rb;
        }
    }
    // Occasional loads, uniform along each segment: wind (0) and static seismic (1).
    let wd = { let w = m.settings.wind_dir; unit([w[0], 0.0, w[2]]) };
    let mut q_occ: [Vec<V>; 2] = [vec![[0.0; 3]; parts.len()], vec![[0.0; 3]; parts.len()]];
    let mut occ_rhs = [vec![0.0; n], vec![0.0; n]];
    let mut rb_occ: [Vec<[f64; 6]>; 2] = [vec![[0.0; 6]; parts.len()], vec![[0.0; 6]; parts.len()]];
    // The wind's change along each straight segment (end minus start): 0 for seismic and on arcs.
    let mut dq_wind: Vec<V> = vec![[0.0; 3]; parts.len()];
    for (i, s) in g.segs.iter().enumerate() {
        let chord = unit(sub(parts[i].el.line.end(), parts[i].el.line.start()));
        let dia = m.pipe(s.pipe).map_or(0.0, |p| p.od + 2.0 * (p.ins_t + p.clad_t));
        // The design pressure along the segment (it changes with elevation with a profile): on a
        // straight segment as a load that changes linearly from end to end, with the profile's own
        // total and moment about the start (0.7.25: it was averaged into a uniform load, so a tall
        // vertical pipe's base moment came out a quarter low); on an arc its average.
        let len = parts[i].el.line.length();
        // Simpson's rule over 64 intervals: exact for a profile that is straight over the segment.
        let nsamp = 64;
        let (mut i0, mut i1) = (0.0, 0.0);
        for k in 0..=nsamp {
            let tau = len * k as f64 / nsamp as f64;
            let w = m.settings.wind_at(parts[i].el.line.at(tau).0[1]);
            let c = if k == 0 || k == nsamp { 1.0 } else if k % 2 == 1 { 4.0 } else { 2.0 };
            let h = len / nsamp as f64 / 3.0;
            i0 += c * h * w;
            i1 += c * h * w * tau;
        }
        let straight = matches!(s.shape, Shape::Straight) && len > 0.0;
        let (w0, w1) = if straight { let w1 = 6.0 * i1 / (len * len) - 2.0 * i0 / len; (2.0 * i0 / len - w1, w1) } else { (i0 / len.max(1e-12), i0 / len.max(1e-12)) };
        let qw = w0;
        // Buried pipe has no wind, nor has the core of jacketed pipe (its jacket takes it).
        let buried = m.elements.iter().any(|e| e.id == s.element && (e.soil != 0 || (e.jacket != 0 && !s.jacket)));
        let across = sub(wd, scale(chord, dot(wd, chord)));
        q_occ[0][i] = if buried { [0.0; 3] } else { scale(across, qw * m.settings.wind_cd * dia) };
        dq_wind[i] = if buried { [0.0; 3] } else { scale(across, (w1 - w0) * m.settings.wind_cd * dia) };
        q_occ[1][i] = scale(m.settings.seis, parts[i].w);
        let (pa, pb, k, rigid) = props_of(i);
        let secf = |x: f64| sec_at(m, pa, pb, x);
        let mat = m.material(s.material).unwrap();
        let pr = Props { sec: &secf, e: parts[i].e_cold, g: parts[i].e_cold / (2.0 * (1.0 + mat.nu)), k: if matches!(s.shape, Shape::Arc { .. }) { k } else { 1.0 }, rigid, over: over_of(i), joint: parts[i].joint };
        for o in 0..2 {
            let dq = if o == 0 { dq_wind[i] } else { [0.0; 3] };
            if norm(q_occ[o][i]) == 0.0 && norm(dq) == 0.0 {
                continue;
            }
            let (la, lb, rb) = parts[i].el.loads_varying(q_occ[o][i], dq, 0.0, &pr);
            for d in 0..6 {
                occ_rhs[o][6 * s.a + d] += la[d];
                occ_rhs[o][6 * s.b + d] += lb[d];
            }
            rb_occ[o][i] = rb;
        }
    }
    // The point loads of each load pattern (0.8.3): 0 acts with the weight, 1–9 where a case
    // includes them.
    let mut point_loads = vec![vec![0.0; n]; N_PAT as usize + 1];
    for l in &m.loads {
        if let (Some(&pt), Some(pl)) = (g.node_point.get(&l.node), point_loads.get_mut(l.pattern as usize)) {
            for d in 0..3 {
                pl[6 * pt + d] += l.f[d];
                pl[6 * pt + 3 + d] += l.m[d];
            }
        }
    }
    for k in 1..=N_PAT {
        let included = m.cases.iter().any(|c| matches!(&c.recipe, Recipe::Sum { pats, .. } if pats.contains(&k)));
        if !included && m.loads.iter().any(|l| l.pattern == k) {
            warnings.push(format!("The point loads of load pattern {} are in no load case: include the pattern in a case in Load Cases to apply them.", m.pattern_name(k)));
        }
    }
    // The patterns a case includes: 0 with the weight, and its own.
    let pats_of = |w: bool, pats: &[u8]| -> Vec<usize> { w.then_some(0).into_iter().chain(pats.iter().map(|&k| k as usize).filter(|&k| (1..=N_PAT as usize).contains(&k))).collect() };
    // Untied expansion joints and slip joints: the pressure on the effective area pushes the two ends
    // apart (pressure cases 1–9 and the hydrotest). Tie rods, hinges and gimbals carry it themselves.
    let mut thrust_rhs = vec![vec![0.0; n]; N_OPE + 1];
    for (i, s) in g.segs.iter().enumerate() {
        let Some(b) = s.bellows.filter(|b| !b.holds_thrust()) else { continue };
        let area = if b.area > 0.0 { b.area } else { m.pipe(s.pipe).map_or(0.0, |p| std::f64::consts::PI / 4.0 * p.od * p.od) };
        let t = unit(sub(parts[i].el.line.end(), parts[i].el.line.start()));
        for c in 0..N_OPE + 1 {
            let f = parts[i].p[c] * area;
            for d in 0..3 {
                thrust_rhs[c][6 * s.a + d] -= f * t[d];
                thrust_rhs[c][6 * s.b + d] += f * t[d];
            }
        }
    }
    // Relief valves: the thrust at the open end, pushing the pipe back against the discharge.
    let mut relief_loads = vec![0.0; n];
    let mut reliefs = vec![];
    for r in &m.reliefs {
        let Some(&pt) = g.node_point.get(&r.node) else { continue };
        let segs: Vec<&crate::geom::Seg> = g.segs.iter().filter(|s| !s.jacket && (s.a == pt || s.b == pt)).collect();
        let Some(s) = segs.first() else { continue };
        // Out of the pipe at the node: from its other end towards the node.
        let (_, t) = g.at(s, if s.a == pt { 0.0 } else { 1.0 });
        let out = if s.a == pt { scale(t, -1.0) } else { t };
        let dir = if norm(r.dir) > 1e-9 {
            unit(r.dir)
        } else if segs.len() == 1 {
            out
        } else {
            return Err(format!("The relief valve {} is at node {}, which is not an open end: give the direction it discharges in.", r.name, r.node));
        };
        let area = if r.area > 0.0 {
            r.area
        } else {
            let p = m.pipe(if s.a == pt { s.pipe } else { s.pipe_b }).ok_or("A relief valve's pipe is missing.")?;
            std::f64::consts::PI / 4.0 * (p.od - 2.0 * p.wall).powi(2)
        };
        let th = crate::relief::thrust(r, area);
        let force = scale(dir, -th.thrust);
        for d in 0..3 {
            relief_loads[6 * pt + d] += force[d];
        }
        reliefs.push(crate::relief::ReliefResult { name: r.name.clone(), node: r.node, area, velocity: th.velocity, pressure: th.pressure, choked: th.choked, stat: th.stat, thrust: th.thrust, dlf: r.dlf, force });
    }
    // Constant-force supports push up with their load whenever the weight acts.
    let mut const_loads = vec![0.0; n];
    for sp in &m.supports {
        if let (SupKind::Constant { load } | SupKind::Hanger { cold: load, .. }, Some(&pt)) = (&sp.kind, g.node_point.get(&sp.node)) {
            const_loads[6 * pt + 1] += load;
        }
    }
    let mut t_rhs = vec![vec![0.0; n]; N_OPE];
    let mut p_rhs = vec![vec![0.0; n]; N_OPE];
    for (i, s) in g.segs.iter().enumerate() {
        for c in 0..N_OPE {
            for (st, out) in [(parts[i].strain[c], &mut t_rhs[c]), (parts[i].pstrain[c], &mut p_rhs[c])] {
                if st == 0.0 {
                    continue;
                }
                // K [0; δ] with δ the free elongation: start −Hᵀ K δ, end K δ.
                let chord = sub(parts[i].el.line.end(), parts[i].el.line.start());
                let d = [chord[0] * st, chord[1] * st, chord[2] * st, 0.0, 0.0, 0.0];
                let kd = mv6(&parts[i].el.k, &d);
                let hkd = mv6(&parts[i].el.ht, &kd);
                for k in 0..6 {
                    out[6 * s.a + k] -= hkd[k];
                    out[6 * s.b + k] += kd[k];
                }
            }
        }
    }
    // The pressure elongation acts in the operating cases (a displacement load, like temperature),
    // not in a sustained, occasional or hydrotest check of primary stress.
    let p_grows = |c: &LoadCase| -> Option<usize> { match c.recipe { Recipe::Sum { p, .. } if c.kind == CaseKind::Ope && (1..=N_OPE as u8).contains(&p) => Some(p as usize - 1), _ => None } };
    // The cold spring: as a thermal strain, pulled in by the cases that have it.
    let mut cs_rhs = vec![0.0; n];
    for (i, s) in g.segs.iter().enumerate() {
        let st = parts[i].cs;
        if st == 0.0 {
            continue;
        }
        let chord = sub(parts[i].el.line.end(), parts[i].el.line.start());
        let d = [chord[0] * st, chord[1] * st, chord[2] * st, 0.0, 0.0, 0.0];
        let kd = mv6(&parts[i].el.k, &d);
        let hkd = mv6(&parts[i].el.ht, &kd);
        for k in 0..6 {
            cs_rhs[6 * s.a + k] -= hkd[k];
            cs_rhs[6 * s.b + k] += kd[k];
        }
    }
    let mut d_rhs = vec![vec![0.0; n]; N_OPE];
    for sp in &springs {
        let off = if sp.rot { 3 } else { 0 };
        for c in 0..N_OPE {
            for i in 0..3 {
                d_rhs[c][6 * sp.pt + off + i] += sp.k * sp.u0[c] * sp.dir[i];
            }
        }
    }
    // ---------------------------------------------------------------- buried pipe
    // Soil springs at both ends of every buried segment, each for half its length: along the pipe,
    // across it horizontally, and up/down (uplift and bearing); a vertical pipe has two across.
    let mut soils: Vec<SoilSp> = vec![];
    for (i, s) in g.segs.iter().enumerate() {
        let Some(soil) = m.elements.iter().find(|e| e.id == s.element).filter(|e| e.soil != 0 && (e.jacket == 0 || s.jacket)).and_then(|e| m.soils.iter().find(|x| x.id == e.soil)) else { continue };
        let Some(pipe) = m.pipe(s.pipe) else { continue };
        let d = pipe.od + 2.0 * (pipe.ins_t + pipe.clad_t);
        let (ult, y) = (soil.ultimate(d), soil.yields());
        let half = parts[i].el.line.length() / 2.0;
        let t = unit(sub(parts[i].el.line.end(), parts[i].el.line.start()));
        let mut dirs: Vec<(V, [f64; 2], [f64; 2])> = vec![(t, [ult[0]; 2], [y[0]; 2])];
        if t[1].abs() < 0.9 {
            let lat = unit(cross(t, [0.0, 1.0, 0.0]));
            dirs.push((lat, [ult[1]; 2], [y[1]; 2]));
            dirs.push((unit(cross(lat, t)), [ult[2], ult[3]], [y[2], y[3]]));
        } else {
            let a = unit(sub([1.0, 0.0, 0.0], scale(t, t[0])));
            dirs.push((a, [ult[1]; 2], [y[1]; 2]));
            dirs.push((unit(cross(t, a)), [ult[1]; 2], [y[1]; 2]));
        }
        for pt in [s.a, s.b] {
            for &(dir, fu, yy) in &dirs {
                // The up/down direction points up, so its plus side is uplift.
                let dir = if dir[1] < -1e-9 { scale(dir, -1.0) } else { dir };
                soils.push(SoilSp { element: s.element, pt, dir, k: [fu[0] / yy[0] * half, fu[1] / yy[1] * half], fu: [fu[0] * half, fu[1] * half] });
            }
        }
    }
    // ---------------------------------------------------------------- the load cases
    let sums: Vec<&LoadCase> = m.cases.iter().filter(|c| matches!(c.recipe, Recipe::Sum { .. })).collect();
    let mut rhs = vec![];
    for c in &sums {
        let Recipe::Sum { w, fill, ref pats, t, d, p, wind, seis, relief, neg, cs } = c.recipe else { unreachable!() };
        let sg = if neg { -1.0 } else { 1.0 };
        let mut f = vec![0.0; n];
        if (1..=HYDRO_P).contains(&p) {
            for i in 0..n {
                f[i] += thrust_rhs[p as usize - 1][i];
            }
        }
        if relief {
            for i in 0..n {
                f[i] += relief_loads[i];
            }
        }
        if w {
            for i in 0..n {
                f[i] += w_rhs[fill_ix(fill)][i] + const_loads[i];
            }
        }
        for k in pats_of(w, pats) {
            for i in 0..n {
                f[i] += point_loads[k][i];
            }
        }
        for (o, on) in [wind, seis].into_iter().enumerate() {
            if on {
                for i in 0..n {
                    f[i] += sg * occ_rhs[o][i];
                }
            }
        }
        if t > 0 {
            for i in 0..n {
                f[i] += t_rhs[t as usize - 1][i];
            }
        }
        if let Some(pi) = p_grows(c) {
            for i in 0..n {
                f[i] += p_rhs[pi][i];
            }
        }
        if cs {
            for i in 0..n {
                f[i] += cs_rhs[i];
            }
        }
        let fixed = if d > 0 {
            for i in 0..n {
                f[i] += d_rhs[d as usize - 1][i];
            }
            prescribed[d as usize - 1].clone()
        } else {
            vec![0.0; n]
        };
        rhs.push((f, fixed));
    }
    // Linear supports only: every case with one factorisation. With one-way or gapped supports,
    // each case is solved by iteration with its own support states.
    let dcases: Vec<u8> = sums.iter().map(|c| match c.recipe { Recipe::Sum { d, .. } => d, _ => 0 }).collect();
    // The cases solved with another case's support states (0.7.8): that case comes before them.
    // Slip joints' packing friction (0.8.4; a second solve with the friction always sliding before):
    // each joint sticks or slides in the contact iteration, case by case, like a support's friction.
    let slips: Vec<Slip> = g.segs.iter().enumerate().filter_map(|(i, s)| s.bellows.filter(|b| b.joint == JointKind::Slip && b.friction > 0.0).map(|b| {
        let (pa, pb) = (parts[i].el.line.start(), parts[i].el.line.end());
        let l = norm(sub(pb, pa)).max(1e-9);
        Slip { seg: i, a: s.a, b: s.b, t: unit(sub(pb, pa)), ff: b.friction, ks: parts[i].e_cold * parts[i].sec.0.a * crate::elements::RIGID_FACTOR / l, free: 0.0 }
    })).collect();
    let nonlin = !(conds.is_empty() && frics.is_empty() && soils.is_empty() && slips.is_empty());
    let locked_case: Vec<bool> = sums.iter().enumerate().map(|(k, c)| c.states != 0 && sums.iter().position(|x| x.id == c.states).is_some_and(|j| j < k) && nonlin).collect();
    let (sols, ku, rhs_f, states, springs_k, shares, iters, frout, soilout, soilst, slipout, stats) = if !nonlin {
        let (sols, stats) = sys.solve_many(&held, &rhs).map_err(|e| locate_free(e, &g))?;
        let ku: Vec<Vec<f64>> = sols.iter().map(|u| sys.mul(u)).collect();
        let n_c = sols.len();
        (sols, ku, rhs.iter().map(|r| r.0.clone()).collect::<Vec<_>>(), vec![vec![]; n_c], vec![vec![]; n_c], vec![vec![]; n_c], vec![1u32; n_c], vec![vec![]; n_c], vec![vec![]; n_c], vec![vec![]; n_c], vec![vec![]; n_c], stats)
    } else {
        let (mut sols, mut kus, mut fs, mut sts, mut sks, mut shs, mut its, mut frs, mut sos, mut sss, mut sls) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
        let lin = Linear { owners: &hold_owner, springs: &springs };
        let mut stats = Stats::default();
        for (k, (f, fixed)) in rhs.iter().enumerate() {
            // A case solved with another's support states (0.7.8): those states, and no friction
            // (at supports or in slip joints).
            let from = (sums[k].states != 0).then(|| sums.iter().position(|x| x.id == sums[k].states)).flatten().filter(|&j| j < k);
            let locked: Option<Vec<i8>> = from.map(|j| { let st: &Vec<i8> = &sts[j]; st.clone() });
            let no_fric: Vec<Fric> = vec![];
            // Each slip joint's own growth in this case.
            let Recipe::Sum { t, cs: cold, .. } = sums[k].recipe else { unreachable!() };
            let slips_k: Vec<Slip> = if locked.is_some() { vec![] } else {
                slips.iter().map(|sl| {
                    let st = if t > 0 { parts[sl.seg].strain[t as usize - 1] } else { 0.0 } + p_grows(sums[k]).map_or(0.0, |pi| parts[sl.seg].pstrain[pi]) + if cold { parts[sl.seg].cs } else { 0.0 };
                    Slip { free: st * parts[sl.seg].el.line.length(), ..*sl }
                }).collect()
            };
            let cs = solve_conditional(&sys, &held, f, fixed, &conds, if locked.is_some() { &no_fric } else { &frics }, &soils, &slips_k, &lin, dcases[k], locked.as_deref()).map_err(|e| {
                let e = locate_free(e, &g);
                if e.contains("without resistance") && !e.contains(" at node ") {
                    format!("In case {}, with the one-way rests that lift off, the gaps that stay open and the supports that slide, the piping can move without resistance. Add a support that holds it both ways, such as a guide or an anchor.", sums[k].name)
                } else {
                    e
                }
            })?;
            if cs.soft {
                warnings.push(format!("In case {}, nothing but open gaps or sliding friction holds the piping in some direction: those supports were given a light stiffness of 1 N/mm so the case could be solved. Their small loads are in the support loads.", sums[k].name));
            }
            if !cs.settled {
                warnings.push(format!("In case {} the one-way and gapped supports, friction and slip joints did not settle after {MAX_ITER} solves: its results are not valid, and none of its checks is a pass. Check for supports that fight each other.", sums[k].name));
            }
            solved_as.insert(sums[k].id, if !cs.settled { "not settled" } else if cs.soft { "stabilized" } else { "ok" });
            stats.equations = cs.stats.equations;
            stats.nonzeros = cs.stats.nonzeros;
            stats.residual = stats.residual.max(cs.stats.residual);
            sols.push(cs.u);
            kus.push(cs.ku);
            fs.push(cs.f);
            sts.push(cs.state);
            sks.push(cs.spring_k);
            shs.push(cs.share);
            its.push(cs.iterations);
            frs.push(cs.friction);
            sos.push(cs.soil);
            sss.push(cs.sstate);
            sls.push(cs.slip);
        }
        (sols, kus, fs, sts, sks, shs, its, frs, sos, sss, sls, stats)
    };
    // ---------------------------------------------------------------- natural modes
    // Lumped masses: each segment's mass split between its ends (translations only); one-way rests
    // and gaps taken as touching (installed) or as the chosen operating case left them (0.8.4),
    // friction left out (at supports and in slip joints); hangers and springs as they are.
    let modal_n = m.settings.modal_state;
    let modal_k: Option<usize> = (modal_n > 0).then(|| {
        let ok = |c: &&LoadCase| c.kind == CaseKind::Ope && c.states == 0 && matches!(c.recipe, Recipe::Sum { t, d, wind: false, seis: false, relief: false, neg: false, .. } if t == modal_n && d == modal_n);
        sums.iter().position(|c| ok(c) && c.name == format!("OPE{modal_n}")).or_else(|| sums.iter().position(ok))
    }).flatten();
    if m.settings.modes > 0 && modal_n > 0 && modal_k.is_none() {
        warnings.push(format!("The modes were asked for in operating case {modal_n}, but no load case is that operating case: they are for the installed state (every one-way rest and gap touching)."));
    }
    let modal_case = modal_k.map_or(String::new(), |k| sums[k].name.clone());
    // The supports open in that state: they add nothing to the dynamic stiffness.
    let modal_open: Vec<usize> = modal_k.map_or(vec![], |k| (0..conds.len()).filter(|&i| states[k].get(i) == Some(&0)).collect());
    let (mut modes, mut mass_tot) = (vec![], [0.0; 3]);
    let mut dyn_sys = System::new(n);
    // The lumped mass of every unknown (kept for the missing-mass correction).
    let mut mass = vec![0.0; n];
    // 0.7.30: spans too long for the dynamics get points of their own inside them, for the dynamics
    // only: `nd` unknowns in all (the first n are the model's), `held_d` held, each mode's whole
    // shape in `shapes`, and each divided segment's pieces and their points in `subs`.
    let mut nd = n;
    let mut held_d = held.clone();
    let mut shapes: Vec<Vec<f64>> = vec![];
    let mut subs: HashMap<usize, (Vec<usize>, Vec<Elem>)> = HashMap::new();
    let mut divided: Vec<(u32, usize)> = vec![];
    if m.settings.modes > 0 {
        for (i, s) in g.segs.iter().enumerate() {
            let half = parts[i].mass_len * parts[i].el.line.length() / 2.0;
            for pt in [s.a, s.b] {
                for d in 0..3 {
                    mass[6 * pt + d] += half;
                }
            }
        }
        dyn_sys.k = sys.k.clone();
        // Soil: its elastic stiffness (installed: the stiffer side for up and down; in an operating
        // state, the side the case pressed it to, also where it yielded, since a small movement
        // about a yielded state unloads elastically).
        for (j, sp) in soils.iter().enumerate() {
            let kk = match modal_k.and_then(|k| soilst[k].get(j).copied()) {
                Some(st) => sp.k[if st > 0 { 0 } else { 1 }],
                None => sp.k[0].max(sp.k[1]),
            };
            for i in 0..3 {
                for j in 0..3 {
                    dyn_sys.add(6 * sp.pt + i, 6 * sp.pt + j, kk * sp.dir[i] * sp.dir[j]);
                }
            }
        }
        for (i, cd) in conds.iter().enumerate() {
            if modal_open.contains(&i) {
                continue;
            }
            let kk = if cd.k == 0.0 { RIGID } else { cd.k };
            for i in 0..3 {
                for j in 0..3 {
                    dyn_sys.add(6 * cd.pt + i, 6 * cd.pt + j, kk * cd.dir[i] * cd.dir[j]);
                }
            }
        }
        for d in 0..3 {
            // Only the mass that can move in that direction (not at the points supports hold).
            mass_tot[d] = (0..np).filter(|p| !held[6 * p + d]).map(|p| mass[6 * p + d]).sum();
        }
        // The modes of the dynamic system as it stands (the model's points and any points added).
        let find = |sys_d: &System, held_d: &[bool], mass: &[f64], mass_tot: &[f64; 3]| -> Result<(Vec<Mode>, Vec<Vec<f64>>), String> {
            let found = sys_d.modes(held_d, mass, m.settings.modes as usize).map_err(|e| locate_free(e, &g))?;
            let npd = mass.len() / 6;
            let (mut out, mut sh) = (vec![], vec![]);
            for (k, (w2, phi)) in found.into_iter().enumerate() {
                let w = w2.max(0.0).sqrt();
                let freq = w / (2.0 * std::f64::consts::PI);
                let mut part = [0.0; 3];
                for d in 0..3 {
                    part[d] = (0..npd).map(|p| phi[6 * p + d] * mass[6 * p + d]).sum();
                }
                let frac = std::array::from_fn(|d| if mass_tot[d] > 0.0 { part[d] * part[d] / mass_tot[d] } else { 0.0 });
                out.push(Mode { n: k + 1, freq, period: if freq > 0.0 { 1.0 / freq } else { f64::INFINITY }, shape: (0..np).map(|p| std::array::from_fn(|d| phi[6 * p + d])).collect(), participation: part, mass_frac: frac });
                sh.push(phi);
            }
            Ok((out, sh))
        };
        (modes, shapes) = match find(&dyn_sys, &held_d, &mass, &mass_tot) {
            Ok(x) => x,
            // In an operating state the open supports can leave the piping free to move: they keep
            // the light stiffness (1 N/mm), as in a case solved that way.
            Err(e) if e.contains("without resistance") && !modal_open.is_empty() => {
                for &i in &modal_open {
                    let cd = &conds[i];
                    for a in 0..3 {
                        for b in 0..3 {
                            dyn_sys.add(6 * cd.pt + a, 6 * cd.pt + b, K_OPEN * cd.dir[a] * cd.dir[b]);
                        }
                    }
                }
                warnings.push(format!("In the support state of {modal_case}, the open supports leave the piping free to move in some direction: they were given a light stiffness of 1 N/mm for the modes, so the lowest modes may be that movement."));
                find(&dyn_sys, &held_d, &mass, &mass_tot)?
            }
            Err(e) => return Err(e),
        };
        // 0.7.26: the masses are lumped at the points, so a straight span between two points
        // cannot bend in a mode faster than its own lowest bending frequency (pinned at both ends,
        // π/2 √(EI/m)/L²). Where that is below the highest frequency the analysis needs, the span
        // is too coarse: its own bending is missing from the modes.
        let spec_top = if m.settings.spectrum.is_empty() { 0.0 } else { m.settings.spectrum.iter().map(|r| r[0]).fold(0.0, f64::max) };
        let harm = m.settings.harmonic.as_ref().map_or(0.0, |h| h.freq);
        // The frequencies that matter: the spectrum's up to 33 Hz (above it the missing-mass
        // correction takes the rigid response), the harmonic's, and at least the first mode's.
        let need = modes.first().map_or(0.0, |x| x.freq).max(spec_top.min(33.0)).max(harm);
        // 0.7.30: such spans are divided for the dynamics (into enough pieces that each piece's own
        // bending is above twice the frequency needed, at most 16), their masses spread over the
        // new points, and the modes found again. Straight pipe of one section only, not jacketed,
        // not rigid and not a joint; the static analysis is not changed.
        let own_f = |i: usize, l: f64| std::f64::consts::PI / 2.0 * (parts[i].e_cold * parts[i].sec.0.i / parts[i].mass_len).sqrt() / (l * l);
        let divisible = |i: usize, sg: &Seg| matches!(sg.shape, Shape::Straight) && sg.rigid.is_none() && sg.bellows.is_none() && !sg.jacket && sg.pipe == sg.pipe_b && parts[i].over.is_none() && parts[i].joint.is_none() && parts[i].mass_len > 0.0 && !g.segs.iter().any(|o| o.jacket && ((o.a == sg.a && o.b == sg.b) || (o.a == sg.b && o.b == sg.a)));
        // Every mode asked for counts too (up to the last one found); and when fewer were found than
        // asked (too few masses that can move, as one span between anchors), every span is divided.
        let short = modes.len() < m.settings.modes as usize;
        let need_div = need.max(modes.last().map_or(0.0, |x| x.freq));
        if need_div > 0.0 || short {
            let mut extra: Vec<[f64; 3]> = vec![];
            let mut plan: Vec<(usize, usize)> = vec![];
            for (i, sg) in g.segs.iter().enumerate() {
                let l = parts[i].el.line.length();
                if l > 0.0 && divisible(i, sg) && (short || own_f(i, l) < need_div) {
                    let k = if own_f(i, l) < need_div { (2.0 * need_div / own_f(i, l)).sqrt().ceil() as usize } else { 0 };
                    plan.push((i, k.max(if short { 4 } else { 2 }).min(16)));
                }
            }
            if !plan.is_empty() {
                let mut sys2 = System::new(n);
                sys2.k = dyn_sys.k.clone();
                let mut mass2 = mass.clone();
                let mut pieces: Vec<(usize, Vec<usize>, Vec<Elem>)> = vec![];
                for &(i, k) in &plan {
                    let sg = &g.segs[i];
                    let (pa, pb) = (g.points[sg.a].p, g.points[sg.b].p);
                    let l = parts[i].el.line.length();
                    let mut pts = vec![sg.a];
                    for j in 1..k {
                        pts.push(np + extra.len());
                        extra.push(add(pa, scale(sub(pb, pa), j as f64 / k as f64)));
                    }
                    pts.push(sg.b);
                    let sec = parts[i].sec.0;
                    let secf = move |_: f64| sec;
                    let nu = m.material(parts[i].mat).map_or(0.3, |x| x.nu);
                    let props = Props { sec: &secf, e: parts[i].e_cold, g: parts[i].e_cold / (2.0 * (1.0 + nu)), k: 1.0, rigid: false, over: None, joint: None };
                    let els: Vec<Elem> = (0..k).map(|j| {
                        let (a, b) = (if j == 0 { pa } else { extra[pts[j] - np] }, if j + 1 == k { pb } else { extra[pts[j + 1] - np] });
                        Elem::new(Line::Straight { a, b }, &props)
                    }).collect::<Result<_, _>>()?;
                    pieces.push((i, pts, els));
                    // Out with the whole span's stiffness and lumped mass, in with the pieces'.
                    let ks = parts[i].el.stiffness();
                    let dofs: Vec<usize> = (0..6).map(|d| 6 * sg.a + d).chain((0..6).map(|d| 6 * sg.b + d)).collect();
                    for r in 0..12 {
                        for c in 0..12 {
                            sys2.add(dofs[r], dofs[c], -ks[r][c]);
                        }
                    }
                    for d in 0..3 {
                        mass2[6 * sg.a + d] -= parts[i].mass_len * l / 2.0;
                        mass2[6 * sg.b + d] -= parts[i].mass_len * l / 2.0;
                    }
                    let _ = k;
                }
                nd = n + 6 * extra.len();
                let mut sys3 = System::new(nd);
                sys3.k = sys2.k;
                mass2.resize(nd, 0.0);
                for (i, pts, els) in &pieces {
                    let piece = parts[*i].mass_len * parts[*i].el.line.length() / els.len() as f64;
                    for (j, el) in els.iter().enumerate() {
                        let ks = el.stiffness();
                        let dofs: Vec<usize> = (0..6).map(|d| 6 * pts[j] + d).chain((0..6).map(|d| 6 * pts[j + 1] + d)).collect();
                        for r in 0..12 {
                            for c in 0..12 {
                                sys3.add(dofs[r], dofs[c], ks[r][c]);
                            }
                        }
                        for pt in [pts[j], pts[j + 1]] {
                            for d in 0..3 {
                                mass2[6 * pt + d] += piece / 2.0;
                            }
                        }
                    }
                }
                held_d.resize(nd, false);
                for d in 0..3 {
                    mass_tot[d] = (0..nd / 6).filter(|p| !held_d[6 * p + d]).map(|p| mass2[6 * p + d]).sum();
                }
                (modes, shapes) = find(&sys3, &held_d, &mass2, &mass_tot)?;
                dyn_sys = sys3;
                mass = mass2;
                for (i, pts, els) in pieces {
                    let el = g.segs[i].element;
                    if !divided.iter().any(|x| x.0 == el) {
                        divided.push((el, els.len()));
                    }
                    subs.insert(i, (pts, els));
                }
            }
        }
        if modes.len() < m.settings.modes as usize {
            warnings.push(format!("Only {} natural modes could be found: the model has that many masses that can move.", modes.len()));
        }
        let need = modes.first().map_or(0.0, |x| x.freq).max(spec_top.min(33.0)).max(harm);
        if need > 0.0 {
            let mut coarse: Vec<String> = vec![];
            for (i, sg) in g.segs.iter().enumerate() {
                let l = parts[i].el.line.length();
                if !matches!(sg.shape, Shape::Straight) || sg.rigid.is_some() || parts[i].mass_len <= 0.0 || l <= 0.0 {
                    continue;
                }
                // A divided span: its pieces.
                let l = subs.get(&i).map_or(l, |s| l / s.1.len() as f64);
                let own = own_f(i, l);
                if own < need {
                    let parts_n = ((need / own).sqrt()).ceil() as usize;
                    if let Some(e) = m.elements.iter().find(|e| e.id == sg.element) {
                        let s = format!("{}–{} (into {parts_n})", e.from, e.to);
                        if !coarse.contains(&s) {
                            coarse.push(s);
                        }
                    }
                }
            }
            if !coarse.is_empty() {
                let more = if coarse.len() > 6 { format!(" and {} more", coarse.len() - 6) } else { String::new() };
                warnings.push(format!("The dynamic analysis needs frequencies up to {need:.1} Hz, but some spans bend more slowly than that between their ends, where their masses are lumped, so their own modes are missing: divide {}{more} (Insert Node), or the modes, the spectrum and the harmonic response are not reliable there.", coarse.iter().take(6).cloned().collect::<Vec<_>>().join(", ")));
            }
        }
    }
    // A segment's end forces under a dynamic displacement shape, in each end's own axes: from its
    // first and last piece where it was divided for the dynamics (0.7.30), so the span's own
    // inertia is in them.
    let ends_of = |i: usize, disp: &[[f64; 6]]| -> [[f64; 6]; 2] {
        let s = &g.segs[i];
        let six = |el: &Elem, a: usize, b: usize, end: usize| {
            let pe = el.end_force(&disp[a], &disp[b], 0.0, &[0.0; 6]);
            let (ff, mm, t) = el.section(if end == 0 { 0.0 } else { el.line.length() }, &pe, [0.0; 3]);
            to_axes(t, &[ff[0], ff[1], ff[2], mm[0], mm[1], mm[2]])
        };
        match subs.get(&i) {
            Some((pts, els)) => {
                let k = els.len();
                [six(&els[0], pts[0], pts[1], 0), six(&els[k - 1], pts[k - 1], pts[k], 1)]
            }
            None => [six(&parts[i].el, s.a, s.b, 0), six(&parts[i].el, s.a, s.b, 1)],
        }
    };
    // ---------------------------------------------------------------- results per case
    // 0.8.4: the moments of the equilibrium check are taken about the middle of the model's extent
    // (they were about the origin, so a model far from it hid a real moment imbalance).
    let centre: V = {
        let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
        for p in &g.points {
            for d in 0..3 {
                lo[d] = lo[d].min(p.p[d]);
                hi[d] = hi[d].max(p.p[d]);
            }
        }
        if g.points.is_empty() { [0.0; 3] } else { std::array::from_fn(|d| 0.5 * (lo[d] + hi[d])) }
    };
    let at = |p: V| sub(p, centre);
    let mut by_id: HashMap<u32, CaseResult> = HashMap::new();
    let mut raw: HashMap<u32, Vec<[[f64; 6]; 2]>> = HashMap::new();
    // 0.7.25: the forces inside each straight pipe at fixed points (every eighth of its length), so a
    // span's own peak (a weight's at mid-span) is checked, not only its ends. Kept for the static
    // cases, their ranges and combinations; a spectrum or harmonic case is checked at the ends.
    let mut raw_mid: HashMap<u32, Vec<[[f64; 6]; NI]>> = HashMap::new();
    let inner = |i: usize| -> bool { let s = &g.segs[i]; matches!(s.shape, Shape::Straight) && s.rigid.is_none() && s.bellows.is_none() && s.pipe == s.pipe_b && parts[i].over.is_none() };
    let mut results: Vec<CaseResult> = vec![];
    for c in &m.cases {
        let r = match c.recipe {
            Recipe::Sum { w, fill, ref pats, t, wind, seis, relief, p: pcase, neg, cs, .. } => {
                let sg = if neg { -1.0 } else { 1.0 };
                let k = sums.iter().position(|x| x.id == c.id).unwrap();
                // The distributed load on each segment in this case, and its fixed-end part.
                let q_of = |i: usize| -> (V, V, [f64; 6]) {
                    let (mut q, mut rb) = if w { ([0.0, -parts[i].w_fill[fill_ix(fill)], 0.0], rb_w[fill_ix(fill)][i]) } else { ([0.0; 3], [0.0; 6]) };
                    let mut dq = [0.0; 3];
                    for (o, on) in [wind, seis].into_iter().enumerate() {
                        if on {
                            q = add(q, scale(q_occ[o][i], sg));
                            if o == 0 {
                                dq = scale(dq_wind[i], sg);
                            }
                            for d in 0..6 {
                                rb[d] += sg * rb_occ[o][i][d];
                            }
                        }
                    }
                    (q, dq, rb)
                };
                let (u, f) = (&sols[k], &rhs_f[k]);
                let disp: Vec<[f64; 6]> = (0..np).map(|p| std::array::from_fn(|d| u[6 * p + d])).collect();
                // Forces in the pipe: global resultants at each segment's ends.
                let mut glob = vec![[[0.0; 6]; 2]; parts.len()];
                let mut mid = vec![[[0.0; 6]; NI]; parts.len()];
                for (i, s) in g.segs.iter().enumerate() {
                    let (q, dq, rbq) = q_of(i);
                    let st = if t > 0 { parts[i].strain[t as usize - 1] } else { 0.0 } + p_grows(c).map_or(0.0, |pi| parts[i].pstrain[pi]) + if cs { parts[i].cs } else { 0.0 };
                    let pe = parts[i].el.end_force(&disp[s.a], &disp[s.b], st, &rbq);
                    let l = parts[i].el.line.length();
                    for (end, at) in [(0usize, 0.0), (1, l)] {
                        let (ff, mm, _) = parts[i].el.section_varying(at, &pe, q, dq);
                        glob[i][end] = [ff[0], ff[1], ff[2], mm[0], mm[1], mm[2]];
                    }
                    if inner(i) {
                        for (k, x) in mid[i].iter_mut().enumerate() {
                            let (ff, mm, _) = parts[i].el.section_varying(l * (k + 1) as f64 / (NI + 1) as f64, &pe, q, dq);
                            *x = [ff[0], ff[1], ff[2], mm[0], mm[1], mm[2]];
                        }
                    }
                }
                raw_mid.insert(c.id, mid);
                // Reactions: held degrees of freedom (K u − f), and springs (−k (u − u0)).
                let mut reac: HashMap<u32, [f64; 6]> = HashMap::new();
                for (&dof, owners) in &hold_owner {
                    let r = (ku[k][dof] - f[dof]) / owners.len() as f64;
                    for &sid in owners {
                        reac.entry(sid).or_insert([0.0; 6])[dof % 6] += r;
                    }
                }
                let dcase = match c.recipe { Recipe::Sum { d, .. } => d, _ => 0 };
                for sp in &springs {
                    let off = if sp.rot { 3 } else { 0 };
                    let ud = dot(sp.dir, [u[6 * sp.pt + off], u[6 * sp.pt + off + 1], u[6 * sp.pt + off + 2]]);
                    let u0 = if dcase > 0 { sp.u0[dcase as usize - 1] } else { 0.0 };
                    let force = -sp.k * (ud - u0);
                    let e = reac.entry(sp.support).or_insert([0.0; 6]);
                    for i in 0..3 {
                        e[off + i] += force * sp.dir[i];
                    }
                }
                // One-way and gapped supports: the force of each touching one, and every state.
                let mut contacts = vec![];
                for (i, cd) in conds.iter().enumerate() {
                    let s = states[k][i];
                    let u0 = if dcase > 0 { cd.u0[dcase as usize - 1] } else { 0.0 };
                    let sh = shares[k][i];
                    if sh < 1.0 && !shared.contains(&cd.node) {
                        shared.push(cd.node);
                    }
                    let r = conds_reaction(cd, s, springs_k[k][i], sh, u, &ku[k], f, u0, if locked_case[k] { 0.0 } else { cd.gap });
                    let e = reac.entry(cd.support).or_insert([0.0; 6]);
                    for d in 0..3 {
                        e[d] += r * cd.dir[d];
                    }
                    let mv = dot(cd.dir, [u[6 * cd.pt], u[6 * cd.pt + 1], u[6 * cd.pt + 2]]) - u0;
                    let state = match (s, cd.one_way) { (0, true) => "lifted off", (0, false) => "open", _ => "touching" };
                    contacts.push(Contact { support: cd.support, node: cd.node, dir: cd.dir, state, movement: mv, gap: cd.gap });
                }
                // Friction: its force is part of the support's load.
                let mut friction = vec![];
                for (j, fr) in frics.iter().enumerate() {
                    // A case with locked support states has no friction (0.7.8).
                    let Some(&(force, normal, state)) = frout[k].get(j) else { continue };
                    let e = reac.entry(fr.support).or_insert([0.0; 6]);
                    for d in 0..3 {
                        e[d] += force[d];
                    }
                    friction.push(Friction { support: fr.support, node: fr.node, state, force, normal, mu: fr.mu });
                }
                // Constant-force supports carry their load in every case with weight.
                for sp in &m.supports {
                    if let SupKind::Constant { load } | SupKind::Hanger { cold: load, .. } = sp.kind {
                        reac.entry(sp.id).or_insert([0.0; 6])[1] += if w { load } else { 0.0 };
                    }
                }
                let reactions: Vec<Reaction> = m.supports.iter().filter_map(|sp| reac.get(&sp.id).map(|f| Reaction { support: sp.id, node: sp.node, f: *f })).collect();
                // The applied loads, summed independently of the solver: weight along every
                // segment, point loads and constant supports.
                let mut applied = [0.0; 6];
                for (i, p) in parts.iter().enumerate() {
                    let (q, dq, _) = q_of(i);
                    let l = p.el.line.length();
                    let mut mq = cross(sub(p.el.line.pint(0.0, l), scale(centre, l)), q);
                    let mut fq = scale(q, l);
                    // A load changing along a straight pipe (wind with height): its own resultant,
                    // ∫ dq τ/L dτ = dq L/2, and moment ∫ (a + t τ) × dq τ/L dτ = (a L/2 + t L²/3) × dq.
                    if dq != [0.0; 3] {
                        let (a, t) = (at(p.el.line.start()), unit(sub(p.el.line.end(), p.el.line.start())));
                        if matches!(p.el.line, crate::elements::Line::Straight { .. }) {
                            fq = add(fq, scale(dq, l / 2.0));
                            mq = add(mq, cross(add(scale(a, l / 2.0), scale(t, l * l / 3.0)), dq));
                        } else {
                            fq = add(fq, scale(dq, l / 2.0));
                            mq = add(mq, cross(sub(p.el.line.pint(0.0, l), scale(centre, l)), scale(dq, 0.5)));
                        }
                    }
                    for d in 0..3 {
                        applied[d] += fq[d];
                        applied[3 + d] += mq[d];
                    }
                }
                for pl in pats_of(w, pats).into_iter().map(|k| &point_loads[k]) {
                    for pt in 0..np {
                        let f3 = [pl[6 * pt], pl[6 * pt + 1], pl[6 * pt + 2]];
                        let mo = cross(at(g.points[pt].p), f3);
                        for d in 0..3 {
                            applied[d] += f3[d];
                            applied[3 + d] += pl[6 * pt + 3 + d] + mo[d];
                        }
                    }
                }
                if (1..=HYDRO_P).contains(&pcase) {
                    for pt in 0..np {
                        let tr = &thrust_rhs[pcase as usize - 1];
                        let f3 = [tr[6 * pt], tr[6 * pt + 1], tr[6 * pt + 2]];
                        let mo = cross(at(g.points[pt].p), f3);
                        for d in 0..3 {
                            applied[d] += f3[d];
                            applied[3 + d] += mo[d];
                        }
                    }
                }
                if relief {
                    for pt in 0..np {
                        let f3 = [relief_loads[6 * pt], relief_loads[6 * pt + 1], relief_loads[6 * pt + 2]];
                        let mo = cross(at(g.points[pt].p), f3);
                        for d in 0..3 {
                            applied[d] += f3[d];
                            applied[3 + d] += mo[d];
                        }
                    }
                }
                // The soil's loads, gathered point by point (each element's own), part of the reactions.
                let mut soil: Vec<crate::soil::SoilLoad> = vec![];
                for (j, sp) in soils.iter().enumerate() {
                    let (fv, y) = soilout[k][j];
                    match soil.iter_mut().find(|x| x.point == sp.pt && x.element == sp.element) {
                        Some(x) => {
                            x.force = add(x.force, fv);
                            x.yielded |= y;
                        }
                        None => soil.push(crate::soil::SoilLoad { element: sp.element, node: g.points[sp.pt].node, point: sp.pt, force: fv, yielded: y }),
                    }
                }
                let reacted = add6(sum_reactions(&g, &reactions, centre), soil_sum(&g, &soil, centre));
                let (mut raw_glob, cr) = (glob.clone(), CaseResult { id: c.id, name: c.name.clone(), kind: c.kind, disp, forces: vec![], reactions, nozzles: vec![], stresses: vec![], applied, reacted, imbalance: 0.0, worst: None, contacts, iterations: iters[k], friction, equipment: vec![], flanges: vec![], spectrum: false, combined: false, soil, joints: vec![], status: "ok", unchecked: 0 });
                raw.insert(c.id, std::mem::take(&mut raw_glob));
                cr
            }
            Recipe::Range { a, b } => {
                let (ra, rb) = (by_id.get(&a).ok_or("A range uses a case that comes after it.")?, by_id.get(&b).ok_or("A range uses a case that comes after it.")?);
                let disp = ra.disp.iter().zip(&rb.disp).map(|(x, y)| std::array::from_fn(|d| x[d] - y[d])).collect();
                let (ga, gb) = (&raw[&a], &raw[&b]);
                let glob: Vec<[[f64; 6]; 2]> = ga.iter().zip(gb).map(|(x, y)| [0, 1].map(|e| std::array::from_fn(|d| x[e][d] - y[e][d]))).collect();
                if let (Some(ma), Some(mb)) = (raw_mid.get(&a), raw_mid.get(&b)) {
                    let m: Vec<[[f64; 6]; NI]> = ma.iter().zip(mb).map(|(x, y)| std::array::from_fn(|k| std::array::from_fn(|d| x[k][d] - y[k][d]))).collect();
                    raw_mid.insert(c.id, m);
                }
                let reactions: Vec<Reaction> = ra.reactions.iter().map(|x| {
                    let y = rb.reactions.iter().find(|y| y.support == x.support).map(|y| y.f).unwrap_or([0.0; 6]);
                    Reaction { support: x.support, node: x.node, f: std::array::from_fn(|d| x.f[d] - y[d]) }
                }).collect();
                let applied: [f64; 6] = std::array::from_fn(|d| ra.applied[d] - rb.applied[d]);
                let soil: Vec<crate::soil::SoilLoad> = ra.soil.iter().zip(&rb.soil).map(|(x, y)| crate::soil::SoilLoad { force: sub(x.force, y.force), yielded: x.yielded || y.yielded, ..x.clone() }).collect();
                let reacted = add6(sum_reactions(&g, &reactions, centre), soil_sum(&g, &soil, centre));
                raw.insert(c.id, glob);
                CaseResult { id: c.id, name: c.name.clone(), kind: c.kind, disp, forces: vec![], reactions, nozzles: vec![], stresses: vec![], applied, reacted, imbalance: 0.0, worst: None, contacts: vec![], iterations: 0, friction: vec![], equipment: vec![], flanges: vec![], spectrum: false, combined: false, soil, joints: vec![], status: "ok", unchecked: 0 }
            }
            Recipe::Combo { rule, parts: ref cparts } => {
                // Each value of the cases' results, times its factor, combined by the rule.
                let rs: Vec<(&CaseResult, &Vec<[[f64; 6]; 2]>, f64)> = cparts.iter().map(|p| Ok((by_id.get(&p.case).ok_or("A combination uses a case that comes after it.")?, &raw[&p.case], p.factor))).collect::<Result<_, String>>()?;
                let comb = |f: &dyn Fn(&CaseResult, &Vec<[[f64; 6]; 2]>) -> f64| -> f64 { let v: Vec<f64> = rs.iter().map(|(r, g, k)| k * f(r, g)).collect(); rule.apply(&v) };
                let disp: Vec<[f64; 6]> = (0..rs[0].0.disp.len()).map(|i| std::array::from_fn(|d| comb(&|r, _| r.disp[i][d]))).collect();
                // The pipe's forces and moments are combined in each segment end's own axes (along the
                // pipe and across it), then put back in global axes. A rule that drops signs (SRSS,
                // scalar, max) gave a different torsion and bending in global axes, depending on which way
                // the pipe ran (0.7.19: up to 16 % at bends and skewed pipe); the algebraic sum is the
                // same either way.
                let glob: Vec<[[f64; 6]; 2]> = (0..rs[0].1.len()).map(|i| [0, 1].map(|e| {
                    let (_, t) = parts[i].el.line.at(if e == 0 { 0.0 } else { parts[i].el.line.length() });
                    let (x, y, z) = axes(t);
                    let local = |v: &[f64; 6]| -> [f64; 6] {
                        let (f, mm) = ([v[0], v[1], v[2]], [v[3], v[4], v[5]]);
                        [dot(f, x), dot(f, y), dot(f, z), dot(mm, x), dot(mm, y), dot(mm, z)]
                    };
                    let l: [f64; 6] = std::array::from_fn(|d| comb(&|_, g| local(&g[i][e])[d]));
                    let f = add(add(scale(x, l[0]), scale(y, l[1])), scale(z, l[2]));
                    let mm = add(add(scale(x, l[3]), scale(y, l[4])), scale(z, l[5]));
                    [f[0], f[1], f[2], mm[0], mm[1], mm[2]]
                })).collect();
                // Inside a straight pipe the axes are those of its ends.
                let mids: Option<Vec<&Vec<[[f64; 6]; NI]>>> = cparts.iter().map(|p| raw_mid.get(&p.case)).collect();
                if let Some(ms) = mids {
                    let mv: Vec<[[f64; 6]; NI]> = (0..rs[0].1.len()).map(|i| std::array::from_fn(|k| {
                        let (_, t) = parts[i].el.line.at(0.0);
                        let (x, y, z) = axes(t);
                        let local = |v: &[f64; 6]| -> [f64; 6] { let (f, mm) = ([v[0], v[1], v[2]], [v[3], v[4], v[5]]); [dot(f, x), dot(f, y), dot(f, z), dot(mm, x), dot(mm, y), dot(mm, z)] };
                        let l: [f64; 6] = std::array::from_fn(|d| { let v: Vec<f64> = ms.iter().zip(&rs).map(|(m, (_, _, f))| f * local(&m[i][k])[d]).collect(); rule.apply(&v) });
                        let f = add(add(scale(x, l[0]), scale(y, l[1])), scale(z, l[2]));
                        let mm = add(add(scale(x, l[3]), scale(y, l[4])), scale(z, l[5]));
                        [f[0], f[1], f[2], mm[0], mm[1], mm[2]]
                    })).collect();
                    raw_mid.insert(c.id, mv);
                }
                let reactions: Vec<Reaction> = rs[0].0.reactions.iter().map(|x| Reaction { support: x.support, node: x.node, f: std::array::from_fn(|d| comb(&|r, _| r.reactions.iter().find(|y| y.support == x.support).map_or(0.0, |y| y.f[d]))) }).collect();
                let applied: [f64; 6] = std::array::from_fn(|d| comb(&|r, _| r.applied[d]));
                let soil: Vec<crate::soil::SoilLoad> = rs[0].0.soil.iter().enumerate().map(|(i, x)| crate::soil::SoilLoad { force: std::array::from_fn(|d| comb(&|r, _| r.soil.get(i).map_or(0.0, |y| y.force[d]))), yielded: rs.iter().any(|(r, _, _)| r.soil.get(i).is_some_and(|y| y.yielded)), ..x.clone() }).collect();
                let reacted = add6(sum_reactions(&g, &reactions, centre), soil_sum(&g, &soil, centre));
                raw.insert(c.id, glob);
                CaseResult { id: c.id, name: c.name.clone(), kind: c.kind, disp, forces: vec![], reactions, nozzles: vec![], stresses: vec![], applied, reacted, imbalance: 0.0, worst: None, contacts: vec![], iterations: 0, friction: vec![], equipment: vec![], flanges: vec![], spectrum: false, combined: rule != ComboRule::Algebraic, soil, joints: vec![], status: "ok", unchecked: 0 }
            }
        };
        by_id.insert(c.id, r.clone());
        results.push(r);
    }
    // ---------------------------------------------------------------- response spectrum
    // Each mode's response in each direction: displacements φ Γ Sa(f) / ω² (Sa from the
    // direction's own spectrum or the common one, times the direction's factor), its section forces
    // and support loads; the modes combined by CQC; with the missing-mass correction (0.7.14) the
    // mass the modes leave out, M r − Σ Γ M φ, shaken at the rigid acceleration and solved
    // statically, added by SRSS; the directions by SRSS, into the occasional case OCC SPEC.
    let mut cases: Vec<LoadCase> = m.cases.clone();
    let spec_of = |d: usize| -> &Vec<[f64; 2]> { if m.settings.dir_spectra[d].is_empty() { &m.settings.spectrum } else { &m.settings.dir_spectra[d] } };
    let any_dir = (0..3).any(|d| m.settings.rs_dir[d] != 0.0 && !spec_of(d).is_empty());
    let ope1 = m.cases.iter().find(|c| c.kind == CaseKind::Ope).map(|c| c.id);
    if let (false, true, Some(o1)) = (modes.is_empty(), any_dir, ope1) {
        let g0 = 9.806_65;
        let sa = |spec: &[[f64; 2]], f: f64| -> f64 {
            let a = if f <= spec[0][0] {
                spec[0][1]
            } else if f >= spec[spec.len() - 1][0] {
                spec[spec.len() - 1][1]
            } else {
                let i = spec.windows(2).position(|w| f <= w[1][0]).unwrap_or(0);
                let (p, q) = (spec[i], spec[i + 1]);
                p[1] + (q[1] - p[1]) * (f - p[0]) / (q[0] - p[0])
            };
            a * g0
        };
        let nm = modes.len();
        let om: Vec<f64> = modes.iter().map(|x| 2.0 * std::f64::consts::PI * x.freq).collect();
        let zeta = m.settings.damping;
        // CQC correlation of modes i and j (equal damping).
        let rho = |i: usize, j: usize| -> f64 {
            if i == j {
                return 1.0;
            }
            let r = om[j] / om[i].max(1e-12);
            8.0 * zeta * zeta * (1.0 + r) * r.powf(1.5) / ((1.0 - r * r).powi(2) + 4.0 * zeta * zeta * r * (1.0 + r).powi(2))
        };
        let sup_ids: Vec<u32> = m.supports.iter().map(|s| s.id).collect();
        // Supports at a nozzle: their loads are combined in the nozzle's axes (0.7.26).
        let nozzle_sup: HashMap<u32, V> = m.supports.iter().filter_map(|sp| { let pt = *g.node_point.get(&sp.node)?; nozzle_axes.iter().find(|x| x.1 == pt).map(|x| (sp.id, x.2)) }).collect();
        // One mode's response to a unit of displacement shape u: section forces and support loads.
        let respond = |u: &[f64]| -> (Vec<[[f64; 6]; 2]>, HashMap<u32, [f64; 6]>) {
            let disp: Vec<[f64; 6]> = (0..u.len() / 6).map(|p| std::array::from_fn(|d| u[6 * p + d])).collect();
            // 0.7.26: each mode's forces in the pipe's own axes at each end (and a support's load at
            // a nozzle in the nozzle's axes), so the combination keeps axial force, torsion and
            // bending apart; combined in global axes, unsigned values were turned into the pipe's
            // axes afterwards and could cancel.
            let glob: Vec<[[f64; 6]; 2]> = (0..parts.len()).map(|i| ends_of(i, &disp)).collect();
            let ku = dyn_sys.mul(u);
            let mut reac: HashMap<u32, [f64; 6]> = HashMap::new();
            for (&dof, owners) in &hold_owner {
                let r = ku[dof] / owners.len() as f64;
                for &sid in owners {
                    reac.entry(sid).or_insert([0.0; 6])[dof % 6] += r;
                }
            }
            for sp in &springs {
                let off = if sp.rot { 3 } else { 0 };
                let ud = dot(sp.dir, [u[6 * sp.pt + off], u[6 * sp.pt + off + 1], u[6 * sp.pt + off + 2]]);
                let e = reac.entry(sp.support).or_insert([0.0; 6]);
                for i in 0..3 {
                    e[off + i] += -sp.k * ud * sp.dir[i];
                }
            }
            for cd in &conds {
                let kk = if cd.k == 0.0 { RIGID } else { cd.k };
                let ud = dot(cd.dir, [u[6 * cd.pt], u[6 * cd.pt + 1], u[6 * cd.pt + 2]]);
                let e = reac.entry(cd.support).or_insert([0.0; 6]);
                for i in 0..3 {
                    e[i] += -kk * ud * cd.dir[i];
                }
            }
            for (sid, a) in &nozzle_sup {
                if let Some(r) = reac.get_mut(sid) {
                    *r = to_axes(*a, r);
                }
            }
            (glob, reac)
        };
        let ns = parts.len();
        let (mut d2, mut f2, mut r2) = (vec![[0.0f64; 6]; np], vec![[[0.0f64; 6]; 2]; ns], HashMap::<u32, [f64; 6]>::new());
        for d in 0..3 {
            let fac = m.settings.rs_dir[d];
            let spec = spec_of(d);
            if fac == 0.0 || spec.is_empty() {
                continue;
            }
            // The modal responses in this direction.
            let mut md: Vec<Vec<f64>> = vec![];
            let mut mg: Vec<Vec<[[f64; 6]; 2]>> = vec![];
            let mut mr: Vec<HashMap<u32, [f64; 6]>> = vec![];
            for (k, mo) in modes.iter().enumerate() {
                let amp = fac * mo.participation[d] * sa(spec, mo.freq) / (om[k] * om[k]).max(1e-12);
                let u: Vec<f64> = shapes[k].iter().map(|v| v * amp).collect();
                let (gl, re) = respond(&u);
                md.push(u);
                mg.push(gl);
                mr.push(re);
            }
            // CQC of every component, then added as squares across directions.
            let cqc = |vals: &dyn Fn(usize) -> f64| -> f64 {
                let v: Vec<f64> = (0..nm).map(vals).collect();
                let mut s = 0.0;
                for i in 0..nm {
                    for j in 0..nm {
                        s += rho(i, j) * v[i] * v[j];
                    }
                }
                s.max(0.0)
            };
            for p in 0..np {
                for c in 0..6 {
                    d2[p][c] += cqc(&|k| md[k][6 * p + c]);
                }
            }
            for i in 0..ns {
                for e in 0..2 {
                    for c in 0..6 {
                        f2[i][e][c] += cqc(&|k| mg[k][i][e][c]);
                    }
                }
            }
            for sid in &sup_ids {
                let e = r2.entry(*sid).or_insert([0.0; 6]);
                for c in 0..6 {
                    e[c] += cqc(&|k| mr[k].get(sid).map_or(0.0, |x| x[c]));
                }
            }
            // The missing mass: F = a0 (M r − Σ Γk M φk) on the unknowns free to move (the mass at
            // a held one goes straight into its support, as in the modes), a0 the rigid
            // acceleration (the spectrum's last row) times the factor; u = K⁻¹ F, static.
            if m.settings.missing_mass {
                let a0 = fac * sa(spec, f64::INFINITY);
                let mut f = vec![0.0; nd];
                for i in 0..nd {
                    if held_d[i] || i % 6 >= 3 {
                        continue;
                    }
                    let modal: f64 = modes.iter().zip(&shapes).map(|(mo, sh)| mo.participation[d] * sh[i]).sum();
                    f[i] = a0 * mass[i] * (if i % 6 == d { 1.0 } else { 0.0 } - modal);
                }
                if f.iter().any(|v| *v != 0.0) {
                    let (mut us, _) = dyn_sys.solve_many(&held_d, &[(f, vec![0.0; nd])]).map_err(|e| locate_free(e, &g))?;
                    let u = us.remove(0);
                    let (gl, re) = respond(&u);
                    for p in 0..np {
                        for c in 0..6 {
                            d2[p][c] += u[6 * p + c].powi(2);
                        }
                    }
                    for i in 0..ns {
                        for e in 0..2 {
                            for c in 0..6 {
                                f2[i][e][c] += gl[i][e][c].powi(2);
                            }
                        }
                    }
                    for sid in &sup_ids {
                        let e = r2.entry(*sid).or_insert([0.0; 6]);
                        for c in 0..6 {
                            e[c] += re.get(sid).map_or(0.0, |x| x[c]).powi(2);
                        }
                    }
                }
            }
        }
        let disp: Vec<[f64; 6]> = d2.iter().map(|x| x.map(f64::sqrt)).collect();
        // Back from each end's own axes (the checks turn them into those axes again).
        let glob: Vec<[[f64; 6]; 2]> = f2.iter().enumerate().map(|(i, x)| {
            let l = parts[i].el.line.length();
            [0, 1].map(|e| from_axes(parts[i].el.line.at(if e == 0 { 0.0 } else { l }).1, &x[e].map(f64::sqrt)))
        }).collect();
        let reactions: Vec<Reaction> = m.supports.iter().filter_map(|sp| r2.get(&sp.id).map(|f| {
            let v = f.map(f64::sqrt);
            Reaction { support: sp.id, node: sp.node, f: nozzle_sup.get(&sp.id).map_or(v, |a| from_axes(*a, &v)) }
        })).filter(|r| r.f.iter().any(|v| *v != 0.0)).collect();
        let spec_id = m.max_id() + 1_000_000;
        cases.push(LoadCase { id: spec_id, name: "OCC SPEC".into(), kind: CaseKind::Occ, recipe: Recipe::Range { a: o1, b: o1 }, states: 0 });
        raw.insert(spec_id, glob);
        results.push(CaseResult { id: spec_id, name: "OCC SPEC".into(), kind: CaseKind::Occ, disp, forces: vec![], reactions, nozzles: vec![], stresses: vec![], applied: [0.0; 6], reacted: [0.0; 6], imbalance: 0.0, worst: None, contacts: vec![], iterations: 0, friction: vec![], equipment: vec![], flanges: vec![], spectrum: true, combined: false, soil: vec![], joints: vec![], status: "ok", unchecked: 0 });
    }
    // ---------------------------------------------------------------- harmonic response
    // A force at frequency Ω by the modes, with the static part exact (the mode-acceleration form):
    // u = K⁻¹F + Σ φk (φkᵀF) [1/(ωk² − Ω² + 2iζωkΩ) − 1/ωk²]; the amplitudes |u|, and the section
    // forces and support loads of the real and imaginary parts, combined as amplitudes: case HARM.
    if let (Some(h), false, Some(o1)) = (&m.settings.harmonic, modes.is_empty(), ope1) {
        if let Some(&pt) = g.node_point.get(&h.node) {
            let mut f = vec![0.0; nd];
            for d in 0..3 {
                f[6 * pt + d] = h.f[d];
                f[6 * pt + 3 + d] = h.m[d];
            }
            let (us, _) = dyn_sys.solve_many(&held_d, &[(f.clone(), vec![0.0; nd])]).map_err(|e| locate_free(e, &g))?;
            let us = &us[0];
            let big_w = 2.0 * std::f64::consts::PI * h.freq;
            let zeta = m.settings.damping;
            let (mut re, mut im) = (us.clone(), vec![0.0; nd]);
            for (mo, sh) in modes.iter().zip(&shapes) {
                let wk = 2.0 * std::f64::consts::PI * mo.freq;
                if wk <= 0.0 {
                    continue;
                }
                let ck: f64 = (0..nd).map(|i| sh[i] * f[i]).sum();
                let (a, b) = (wk * wk - big_w * big_w, 2.0 * zeta * wk * big_w);
                let den = a * a + b * b;
                let (hr, hi) = (a / den - 1.0 / (wk * wk), -b / den);
                for i in 0..nd {
                    let phi = sh[i];
                    re[i] += phi * ck * hr;
                    im[i] += phi * ck * hi;
                }
            }
            let resp = |u: &[f64]| -> (Vec<[[f64; 6]; 2]>, Vec<f64>) {
                let disp: Vec<[f64; 6]> = (0..u.len() / 6).map(|p| std::array::from_fn(|d| u[6 * p + d])).collect();
                // In each end's own axes, so the amplitudes are of the axial force, torsion and
                // bending themselves (0.7.26).
                let glob = (0..parts.len()).map(|i| ends_of(i, &disp)).collect();
                (glob, dyn_sys.mul(u))
            };
            let (gr, kr) = resp(&re);
            let (gi, ki) = resp(&im);
            let amp = |a: f64, b: f64| a.hypot(b);
            let disp: Vec<[f64; 6]> = (0..np).map(|p| std::array::from_fn(|d| amp(re[6 * p + d], im[6 * p + d]))).collect();
            let glob: Vec<[[f64; 6]; 2]> = gr.iter().zip(&gi).enumerate().map(|(i, (a, b))| {
                let l = parts[i].el.line.length();
                [0, 1].map(|e| from_axes(parts[i].el.line.at(if e == 0 { 0.0 } else { l }).1, &std::array::from_fn(|c| amp(a[e][c], b[e][c]))))
            }).collect();
            // Support loads: K u − F at held unknowns (the load is at a free one), springs and contacts.
            let mut rr: HashMap<u32, [f64; 6]> = HashMap::new();
            let mut ri: HashMap<u32, [f64; 6]> = HashMap::new();
            for (&dof, owners) in &hold_owner {
                for &sid in owners {
                    rr.entry(sid).or_insert([0.0; 6])[dof % 6] += (kr[dof] - f[dof]) / owners.len() as f64;
                    ri.entry(sid).or_insert([0.0; 6])[dof % 6] += ki[dof] / owners.len() as f64;
                }
            }
            for (u, map) in [(&re, &mut rr), (&im, &mut ri)] {
                for sp in &springs {
                    let off = if sp.rot { 3 } else { 0 };
                    let ud = dot(sp.dir, [u[6 * sp.pt + off], u[6 * sp.pt + off + 1], u[6 * sp.pt + off + 2]]);
                    let e = map.entry(sp.support).or_insert([0.0; 6]);
                    for i in 0..3 {
                        e[off + i] += -sp.k * ud * sp.dir[i];
                    }
                }
                for cd in &conds {
                    let kk = if cd.k == 0.0 { RIGID } else { cd.k };
                    let ud = dot(cd.dir, [u[6 * cd.pt], u[6 * cd.pt + 1], u[6 * cd.pt + 2]]);
                    let e = map.entry(cd.support).or_insert([0.0; 6]);
                    for i in 0..3 {
                        e[i] += -kk * ud * cd.dir[i];
                    }
                }
            }
            // A support at a nozzle: its amplitudes in the nozzle's axes (0.7.26).
            let nz_axis = |sid: u32| m.supports.iter().find(|x| x.id == sid).and_then(|sp| g.node_point.get(&sp.node)).and_then(|pt| nozzle_axes.iter().find(|x| x.1 == *pt)).map(|x| x.2);
            let reactions: Vec<Reaction> = m.supports.iter().filter_map(|sp| {
                let (mut a, mut b) = (*rr.get(&sp.id)?, ri.get(&sp.id).copied().unwrap_or([0.0; 6]));
                let ax = nz_axis(sp.id);
                if let Some(t) = ax {
                    a = to_axes(t, &a);
                    b = to_axes(t, &b);
                }
                let v: [f64; 6] = std::array::from_fn(|c| amp(a[c], b[c]));
                Some(Reaction { support: sp.id, node: sp.node, f: ax.map_or(v, |t| from_axes(t, &v)) })
            }).collect();
            let hid = m.max_id() + 1_000_001;
            cases.push(LoadCase { id: hid, name: "HARM".into(), kind: CaseKind::Ope, recipe: Recipe::Range { a: o1, b: o1 }, states: 0 });
            raw.insert(hid, glob);
            results.push(CaseResult { id: hid, name: "HARM".into(), kind: CaseKind::Ope, disp, forces: vec![], reactions, nozzles: vec![], stresses: vec![], applied: [0.0; 6], reacted: [0.0; 6], imbalance: 0.0, worst: None, contacts: vec![], iterations: 0, friction: vec![], equipment: vec![], flanges: vec![], spectrum: true, combined: false, soil: vec![], joints: vec![], status: "ok", unchecked: 0 });
        } else {
            warnings.push(format!("The harmonic load's node {} is not on the piping.", h.node));
        }
    } else if m.settings.harmonic.is_some() && modes.is_empty() {
        warnings.push("The harmonic load needs natural modes: set the number of modes to find (Model › Dynamics).".into());
    }
    // ---------------------------------------------------------------- forces, stresses, nozzles
    let f_range = code::range_factor(m.settings.cycles);
    let used_ope = crate::cases::used(m);
    let temp_of = |c: &LoadCase| -> f64 {
        match c.recipe {
            Recipe::Sum { t, p, .. } => {
                let i = if t > 0 { t } else if (1..=N_OPE as u8).contains(&p) { p } else { 0 };
                if i > 0 { i as f64 } else { 0.0 }
            }
            Recipe::Range { .. } | Recipe::Combo { .. } => 0.0,
        }
    };
    // The sum cases a case is made of, through ranges and combinations (for its pressure and the
    // temperature its allowable is taken at).
    let leaves = |c: &LoadCase| -> Vec<&LoadCase> {
        let mut out = vec![];
        let mut todo = vec![c.id];
        let mut seen = std::collections::HashSet::new();
        while let Some(id) = todo.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some(x) = m.cases.iter().find(|x| x.id == id) else { continue };
            match &x.recipe {
                Recipe::Sum { .. } => out.push(x),
                Recipe::Range { a, b } => todo.extend([*a, *b]),
                Recipe::Combo { parts, .. } => todo.extend(parts.iter().map(|p| p.case)),
            }
        }
        out
    };
    // The largest sustained stress at each segment end (for the liberal allowable range).
    let mut sl_max: Vec<[f64; 2]> = vec![[0.0; 2]; parts.len()];
    let mut sl_mid: Vec<[f64; NI]> = vec![[0.0; NI]; parts.len()];
    // 0.7.24: each case's solve status; a range or combination takes its worst part's.
    let rank = |s: &str| match s { "not settled" => 2, "stabilized" => 1, _ => 0 };
    for (ci, c) in cases.iter().enumerate() {
        let worst = leaves(c).iter().filter_map(|x| solved_as.get(&x.id).copied()).max_by_key(|s| rank(s)).unwrap_or("ok");
        results[ci].status = worst;
    }
    // 0.7.24: the elements whose stresses could not be checked, keyed by element and reason.
    let mut skipped: Vec<(u32, String, Vec<String>)> = vec![];
    let mut skip = |el: u32, why: String, case: &str| {
        match skipped.iter_mut().find(|x| x.0 == el && x.1 == why) {
            Some(x) => if !x.2.iter().any(|c| c == case) { x.2.push(case.to_string()) },
            None => skipped.push((el, why, vec![case.to_string()])),
        }
    };
    let c_of = |k: f64| format!("{:.0} °C", k - 273.15);
    for pass in 0..2 {
        for (ci, c) in cases.iter().enumerate() {
            let glob = &raw[&c.id];
            let res = &mut results[ci];
            if pass == 0 {
                res.forces = glob.iter().enumerate().map(|(i, e)| [0, 1].map(|end| {
                    let (_, t) = parts[i].el.line.at(if end == 0 { 0.0 } else { parts[i].el.line.length() });
                    let (x, y, z) = axes(t);
                    let f = [e[end][0], e[end][1], e[end][2]];
                    let mm = [e[end][3], e[end][4], e[end][5]];
                    [dot(f, x), dot(f, y), dot(f, z), dot(mm, x), dot(mm, y), dot(mm, z)]
                })).collect();
            }
            // An occasional range (the occasional loads' own effect) adds to the sustained stress, so it
            // comes after the sustained cases; an occasional sum is checked as it is.
            let occ_range = c.kind == CaseKind::Occ && matches!(c.recipe, Recipe::Range { .. });
            let (want, is_sus) = match c.kind {
                CaseKind::Occ if occ_range => (pass == 1, true),
                CaseKind::Sus | CaseKind::Occ => (pass == 0, true),
                CaseKind::Exp => (pass == 1, false),
                _ => (false, false),
            };
            if !want {
                continue;
            }
            // Pressure and temperature index of the case: SUS uses its pressure case's temperature;
            // a range uses the hotter of its two cases.
            // A range takes Sh at the hotter of its two cases' metal temperatures (found by review: it took
            // the higher-numbered case).
            // A combination takes the highest pressure of the cases it is made of, and Sh at the
            // hottest of their temperatures.
            let mut pidxs: Vec<u8> = vec![];
            let (pidx, tids) = match &c.recipe {
                Recipe::Sum { p, .. } => (*p, vec![temp_of(c) as usize]),
                Recipe::Range { a, b } => {
                    let ca = m.cases.iter().find(|x| x.id == *a);
                    let cb = m.cases.iter().find(|x| x.id == *b);
                    (0, vec![ca.map_or(0, |x| temp_of(x) as usize), cb.map_or(0, |x| temp_of(x) as usize)])
                }
                Recipe::Combo { .. } => {
                    let ls = leaves(c);
                    pidxs = ls.iter().filter_map(|x| match x.recipe { Recipe::Sum { p, .. } if p > 0 => Some(p), _ => None }).collect();
                    (0, ls.iter().map(|x| temp_of(x) as usize).collect())
                }
            };
            let mut stresses = vec![];
            for (i, s) in g.segs.iter().enumerate() {
                let p = &parts[i];
                // An expansion joint is not pipe: the code stresses are checked on the pipe at its ends.
                if p.over.is_some() {
                    continue;
                }
                let mat = m.material(p.mat).unwrap();
                if mat.allow.is_empty() {
                    skip(s.element, format!("{} has no allowable stresses", mat.name), &c.name);
                    res.unchecked += 2;
                    continue;
                }
                let sc = interp(&mat.allow, m.settings.ambient);
                let hot = if tids.iter().any(|&t| t > 0) { tids.iter().map(|&t| if t > 0 { p.t[t - 1] } else { m.settings.ambient }).fold(m.settings.ambient, f64::max) } else { p.t.iter().cloned().fold(m.settings.ambient, f64::max) };
                // 0.7.25: a sustained case (weight and pressure Pn, no temperature) stands for every
                // operating case at that pressure: its Sh is at the hottest of them (it was case n's
                // alone, so a hotter case at the same pressure was never checked against its Sh).
                let hot = match (c.kind, &c.recipe) {
                    (CaseKind::Sus, Recipe::Sum { t: 0, p: pn, .. }) if (1..=N_OPE as u8).contains(pn) => {
                        let pv = p.p[*pn as usize - 1];
                        (0..N_OPE).filter(|&j| used_ope[j] && (p.p[j] - pv).abs() <= 1e-9 * pv.abs().max(1.0)).map(|j| p.t[j]).fold(p.t[*pn as usize - 1].max(m.settings.ambient), f64::max)
                    }
                    _ => hot,
                };
                // An allowable is never taken past the ends of its table (0.7.24: the end value was
                // held, so 600 °C took the 350 °C value).
                let hi = mat.allow[mat.allow.len() - 1][0];
                let outside = [m.settings.ambient, hot].into_iter().find(|t| *t > hi + 1e-6);
                if let Some(t) = outside {
                    skip(s.element, format!("the allowable stresses of {} end at {}, and this case is at {}", mat.name, c_of(hi), c_of(t)), &c.name);
                    res.unchecked += 2;
                    continue;
                }
                let sh = interp(&mat.allow, hot);
                // A combination's pressure is its parts' pressures, each times its factor, put
                // together by its rule (0.7.25: the highest of its cases', whatever the factors, so
                // 0.5 × SUS took the whole pressure); a range's pressure cancels.
                let pressure = if pidx >= 1 { p.p[pidx as usize - 1] } else if matches!(c.recipe, Recipe::Combo { .. }) { combo_pressure(m, c, &p.p, 0).abs() } else { pidxs.iter().map(|&k| p.p[k as usize - 1]).fold(0.0, f64::max) };
                for end in 0..2 {
                    let e = glob[i][end];
                    let (_, t) = p.el.line.at(if end == 0 { 0.0 } else { p.el.line.length() });
                    let f = [e[0], e[1], e[2]];
                    let mm = [e[3], e[4], e[5]];
                    let mt = dot(mm, t);
                    let mb = sub(mm, scale(t, mt));
                    let (mi, mo) = match p.plane[end] {
                        Some(nrm) => { let mi = dot(mb, nrm); (mi, norm(sub(mb, scale(nrm, mi)))) }
                        None => (norm(mb), 0.0),
                    };
                    let loads = Loads { fa: dot(f, t), mt, mi, mo };
                    let sec = if end == 0 { p.sec.0 } else { p.sec.1 };
                    let sif = p.sif[end];
                    // The code's sustained and range expressions.
                    // A jacket's pressure pushes on the annulus only (0.7.13): its longitudinal
                    // pressure stress is that of P (1 − dc²/di²) on the whole bore.
                    let annulus = if p.core_od > 0.0 { let di = sec.od - 2.0 * (sec.wall - p.corrosion[end]); (1.0 - (p.core_od / di).powi(2)).max(0.0) } else { 1.0 };
                    let sus = |pr: f64| { let pr = pr * annulus; match m.settings.code {
                        code::PipingCode::Process => code::sustained(loads, sif, pr, sec.od, sec.wall - p.corrosion[end], p.ze[end].map(|z| z.1)),
                        code::PipingCode::Power | code::PipingCode::European => code::sustained_power(loads, sif, pr, sec.od, sec.wall - p.corrosion[end], p.ze[end].map(|z| z.1)),
                    } };
                    let occ_allow = m.settings.occ_k * sh;
                    let (stress, allow) = if occ_range {
                        // The sustained stress plus the stress of the occasional loads (the same
                        // expression without pressure), against k Sh (k 1.33 in the process piping
                        // code, 1.15 or 1.2 in the power piping code: an input).
                        (sl_max[i][end] + sus(0.0), occ_allow)
                    } else if is_sus {
                        let sl = sus(pressure);
                        if c.kind == CaseKind::Sus {
                            sl_max[i][end] = sl_max[i][end].max(sl);
                        }
                        (sl, if c.kind == CaseKind::Occ { occ_allow } else { sh })
                    } else {
                        let se = match m.settings.code {
                            code::PipingCode::Process => code::expansion(loads, sif, sec.od, sec.wall, p.ze[end].map(|z| z.0)),
                            code::PipingCode::Power | code::PipingCode::European => code::expansion_power(loads, sif, sec.od, sec.wall, p.ze[end].map(|z| z.0)),
                        };
                        (se, m.settings.code.range_allow(f_range, sc, sh, m.settings.liberal.then_some(sl_max[i][end])))
                    };
                    let ratio = if allow > 0.0 { stress / allow } else { f64::INFINITY };
                    stresses.push(Stress { seg: i, end: end as u8, point: if end == 0 { s.a } else { s.b }, stress, allow, ratio, pass: ratio <= 1.0, ii: sif.ii, io: sif.io, at: if end == 0 { 0.0 } else { p.el.line.length() } });
                }
                // 0.7.25: inside a straight pipe, the sustained and occasional stresses at the fixed
                // points; the highest is reported when it is above both ends' (a span's own peak).
                // A thermal range has no load along the pipe, so its ends govern.
                if is_sus && inner(i) {
                    if let Some(mids) = raw_mid.get(&c.id) {
                        let sec = p.sec.0;
                        let tw = sec.wall - p.corrosion[0];
                        let (_, t) = p.el.line.at(0.0);
                        let annulus = if p.core_od > 0.0 { let di = sec.od - 2.0 * tw; (1.0 - (p.core_od / di).powi(2)).max(0.0) } else { 1.0 };
                        let ends_worst = stresses.iter().rev().take(2).filter(|x| x.seg == i).map(|x| x.ratio).fold(0.0, f64::max);
                        let mut best: Option<(usize, f64, f64)> = None;
                        for (k, e) in mids[i].iter().enumerate() {
                            let (f, mm) = ([e[0], e[1], e[2]], [e[3], e[4], e[5]]);
                            let mt = dot(mm, t);
                            let loads = Loads { fa: dot(f, t), mt, mi: norm(sub(mm, scale(t, mt))), mo: 0.0 };
                            let sus = |pr: f64| match m.settings.code {
                                code::PipingCode::Process => code::sustained(loads, Sif::ONE, pr * annulus, sec.od, tw, None),
                                code::PipingCode::Power | code::PipingCode::European => code::sustained_power(loads, Sif::ONE, pr * annulus, sec.od, tw, None),
                            };
                            let occ_allow = m.settings.occ_k * sh;
                            let (stress, allow) = if occ_range {
                                (sl_mid[i][k] + sus(0.0), occ_allow)
                            } else {
                                let sl = sus(pressure);
                                if c.kind == CaseKind::Sus {
                                    sl_mid[i][k] = sl_mid[i][k].max(sl);
                                }
                                (sl, if c.kind == CaseKind::Occ { occ_allow } else { sh })
                            };
                            let ratio = if allow > 0.0 { stress / allow } else { f64::INFINITY };
                            if best.is_none_or(|b| ratio > b.1) {
                                best = Some((k, ratio, stress));
                            }
                        }
                        if let Some((k, ratio, stress)) = best.filter(|b| b.1 > ends_worst * (1.0 + 1e-9)) {
                            let allow = stress / ratio;
                            let at = p.el.line.length() * (k + 1) as f64 / (NI + 1) as f64;
                            stresses.push(Stress { seg: i, end: 2, point: s.a, stress, allow, ratio, pass: ratio <= 1.0, ii: 1.0, io: 1.0, at });
                        }
                    }
                }
            }
            res.worst = stresses.iter().enumerate().max_by(|a, b| a.1.ratio.total_cmp(&b.1.ratio)).map(|x| x.0);
            res.stresses = stresses;
        }
    }
    // 0.7.24: say what the checks above could not cover.
    for &(zid, pt, _) in &nozzle_axes {
        let z = m.nozzles.iter().find(|z| z.id == zid).unwrap();
        let (held, other) = nozzle_holders(m, &g, pt);
        let names = |v: &[&crate::model::Support]| v.iter().map(|sp| support_label(sp)).collect::<Vec<_>>().join(", ");
        if held.is_empty() && z.allow.iter().any(|v| *v > 0.0) {
            let what = if other.is_empty() { "no anchor or support holds the pipe there".to_string() } else { format!("only {} {} there, which carry the pipe and are not the equipment", names(&other), if other.len() == 1 { "is" } else { "are" }) };
            warnings.push(format!("Nozzle {} at node {} has allowable loads, but {what}: its loads are not checked. Put an anchor (the equipment) at node {}.", z.name, z.node, z.node));
        } else if !held.is_empty() && !other.is_empty() {
            let one = other.len() == 1;
            warnings.push(format!("Nozzle {} at node {}: its loads are those of {} (the equipment connection). {} at the same node {} the pipe and {} not counted in the nozzle's loads.", z.name, z.node, names(&held), crate::model::cap(&names(&other)), if one { "carries" } else { "carry" }, if one { "is" } else { "are" }));
        }
    }
    // The size of the model's loads, so a case with almost no reactions (a free thermal growth) is
    // judged against the loads of the model and not against its own rounding noise.
    let wscale = parts.iter().map(|p| p.w.abs() * p.el.line.length()).sum::<f64>() + point_loads.iter().flatten().chain(&relief_loads).chain(thrust_rhs.iter().flatten()).map(|v| v.abs()).sum::<f64>();
    for res in &mut results {
        // Nozzle loads: what the pipe puts on the nozzle (the support reaction reversed).
        let mut at: Vec<crate::equip::NozzleAt> = vec![];
        for &(zid, pt, a) in &nozzle_axes {
            let z = m.nozzles.iter().find(|z| z.id == zid).unwrap();
            let mut r = [0.0; 6];
            // 0.8.2: only the supports that are the equipment connection (see nozzle_holders), not
            // every support at the point (a spring or guide there carries the pipe, not the nozzle).
            let (held, _) = nozzle_holders(m, &g, pt);
            for x in res.reactions.iter().filter(|x| held.iter().any(|sp| sp.id == x.support)) {
                for d in 0..6 {
                    r[d] -= x.f[d];
                }
            }
            at.push(crate::equip::NozzleAt { id: zid, name: z.name.clone(), node: z.node, axis: a, at: g.points[pt].p, size: crate::equip::size_at(m, z.node), f: [r[0], r[1], r[2]], m: [r[3], r[4], r[5]] });
            let (ax, b, cc) = axes(a);
            let f = [r[0], r[1], r[2]];
            let mm = [r[3], r[4], r[5]];
            let local = [dot(f, ax), dot(f, b), dot(f, cc), dot(mm, ax), dot(mm, b), dot(mm, cc)];
            let shear = local[1].hypot(local[2]);
            let bending = local[4].hypot(local[5]);
            let vals = [local[0].abs(), shear, local[3].abs(), bending];
            let ratios: [f64; 4] = std::array::from_fn(|i| if z.allow[i] > 0.0 { vals[i] / z.allow[i] } else { 0.0 });
            // A harmonic case's loads are amplitudes: reported, not judged against the static allowables.
            // 0.7.24: with nothing holding the pipe at the nozzle its loads are 0 by construction,
            // not a pass: it is not checked.
            let held_there = !held.is_empty();
            let checked = z.allow.iter().any(|v| *v > 0.0) && !(res.spectrum && res.kind == CaseKind::Ope) && held_there;
            res.nozzles.push(NozzleLoad { nozzle: zid, node: z.node, local, shear, bending, ratios, pass: checked.then(|| ratios.iter().all(|r| *r <= 1.0)) });
        }
        // A combined spectrum's values have no signs: equilibrium does not apply to it.
        res.imbalance = if res.spectrum || res.combined { 0.0 } else { imbalance(&g, res, wscale, centre) };
        // Rotating equipment: in the cases that are loads (not ranges between two cases).
        if m.cases.iter().any(|c| c.id == res.id && matches!(c.recipe, Recipe::Sum { .. })) {
            res.equipment = m.equipment.iter().map(|e| crate::equip::check(e, &at)).collect();
            // Flanges: the largest equivalent pressure over the joint's segment ends, with the case's
            // pressure. Not in a hydrotest, which is judged against a test rating, not the rating at
            // temperature entered here.
            let pidx = m.cases.iter().find(|c| c.id == res.id).map_or(0, |c| match c.recipe { Recipe::Sum { p, .. } => p, _ => 0 });
            let hydro = res.kind == CaseKind::Hyd || pidx == HYDRO_P;
            for fl in m.flanges.iter().filter(|_| !hydro) {
                let Some(e) = m.elements.iter().find(|e| e.id == fl.element) else { continue };
                if fl.gasket <= 0.0 {
                    continue;
                }
                let cond = m.cond(e.cond);
                let p = match (pidx, cond) { (1..=9, Some(c)) => c.p[pidx as usize - 1], (HYDRO_P, Some(c)) => c.hydro, _ => 0.0 };
                let mut best: Option<crate::flange::FlangeCheck> = None;
                for (i, s) in g.segs.iter().enumerate().filter(|(_, s)| s.element == fl.element) {
                    for end in 0..2 {
                        let f = res.forces[i][end];
                        let (fa, mb) = (f[0].abs(), f[4].hypot(f[5]));
                        let peq = crate::flange::equivalent(fa, mb, fl.gasket);
                        if best.as_ref().is_none_or(|b| peq > b.equivalent) {
                            let ratio = if fl.rating > 0.0 { (p + peq) / fl.rating } else { 0.0 };
                            let at = g.points[if end == 0 { s.a } else { s.b }].label.clone();
                            best = Some(crate::flange::FlangeCheck { element: fl.element, at, force: fa, moment: mb, pressure: p, equivalent: peq, rating: fl.rating, ratio, pass: ratio <= 1.0 + 1e-12 });
                        }
                    }
                }
                res.flanges.extend(best);
            }
        }
    }
    for z in &m.nozzles {
        if !m.supports.iter().any(|s| s.node == z.node) {
            warnings.push(format!("The nozzle {} at node {} has no support, so it carries no load: put an anchor there.", z.name, z.node));
        }
    }
    // ---------------------------------------------------------------- minimum wall
    let mut walls = vec![];
    // Straight pipe; a bend at its intrados (the bend factor I); a reducer at both ends, each with
    // its own pipe.
    // A jacket's own wall under its pressure too (0.7.13), as "jacket" and "jacket bend".
    let jackets: Vec<(&crate::model::Element, Option<&crate::model::Jacket>)> = m.elements.iter().flat_map(|e| std::iter::once((e, None)).chain(m.jackets.iter().find(|j| e.jacket != 0 && j.id == e.jacket).map(|j| (e, Some(j))))).collect();
    for (e, jk) in jackets {
        let (pipe, material, cond) = jk.map_or((e.pipe, e.material, e.cond), |j| (j.pipe, j.material, j.cond));
        let (Some(p), Some(mat), Some(cond)) = (m.pipe(pipe), m.material(material), m.cond(cond)) else { continue };
        if mat.allow.is_empty() {
            continue;
        }
        let mut checks: Vec<(&crate::model::Pipe, f64, &'static str)> = vec![];
        match &e.comp {
            Comp::Bend { bend, r } if jk.is_some() => {
                checks.push((p, 1.0, "jacket"));
                let rb = crate::geom::bend_radius(m, *bend, *r, e.pipe);
                checks.push((p, code::bend_factor(rb, p.od).0, "jacket bend"));
            }
            _ if jk.is_some() => checks.push((p, 1.0, "jacket")),
            Comp::Reducer { to } => {
                let q = m.pipe(*to).unwrap_or(p);
                let (big, small) = if q.od < p.od { ("large end", "small end") } else { ("small end", "large end") };
                checks.push((p, 1.0, big));
                checks.push((q, 1.0, small));
            }
            Comp::Bend { bend, r } => {
                checks.push((p, 1.0, "pipe"));
                let rb = crate::geom::bend_radius(m, *bend, *r, e.pipe);
                checks.push((p, code::bend_factor(rb, p.od).0, "bend"));
            }
            _ => checks.push((p, 1.0, "pipe")),
        }
        // Chapter IX is the process piping code's (0.8.9): ignored under another code.
        let k9 = m.settings.chapter9 && m.settings.code == code::PipingCode::Process;
        // The pressure outside the wall: a jacket's on its core (0.8.8, for Lamé's stresses).
        let po_of = |c: usize| if jk.is_none() && e.jacket != 0 { m.jackets.iter().find(|j| j.id == e.jacket).and_then(|j| m.cond(j.cond)).map_or(0.0, |jc| jc.p[c]) } else { 0.0 };
        for c in 0..N_OPE {
            if cond.p[c] > 0.0 {
                let s = interp(&mat.allow, cond.t[c].max(m.settings.ambient));
                for &(q, i, at) in &checks {
                    // Chapter IX's equation is for straight pipe: a bend's intrados is left out there.
                    if k9 && i != 1.0 {
                        if !warnings.iter().any(|x| x.contains("Chapter IX: the bends")) {
                            warnings.push("High pressure service (Chapter IX): the bends' intrados walls are not checked; the straight pipe of each bend is.".into());
                        }
                        continue;
                    }
                    let mut w = if k9 {
                        code::wall_chapter9(e.id, c as u8 + 1, cond.p[c], cond.t[c], s, q.od, q.wall, q.corrosion, q.mill, m.settings.k9, at)
                    } else {
                        let mut w = code::wall_at(e.id, c as u8 + 1, cond.p[c], cond.t[c], s, q.od, q.wall, q.corrosion, q.mill, mat.quality, mat.weld, m.settings.code.wall_y(mat.y), i, at);
                        // P/(SE) > 0.385 is the process piping code's limit; D/6 applies to all.
                        if m.settings.code != code::PipingCode::Process && w.special == "P/(SE) > 0.385" {
                            (w.thick, w.special, w.pass) = (false, "", w.ratio <= 1.0 + 1e-12);
                        } else if m.settings.code != code::PipingCode::Process && w.thick {
                            w.special = "t ≥ D/6";
                        }
                        w
                    };
                    if w.thick {
                        let b = q.od / 2.0;
                        let a = b - crate::pressure::min_wall(q);
                        w.po = po_of(c);
                        w.lame = Some(crate::pressure::lame_both(a, b, cond.p[c], w.po, crate::pressure::Ends::Closed, mat.nu));
                        if !warnings.iter().any(|x| x.contains(&format!("element {}–{} ", e.from, e.to))) {
                            warnings.push(format!("The wall of element {}–{} needs special consideration ({}, para. 304.1.2(b)): the thin-wall equation does not apply, so its wall check does not pass. Lamé's stresses at its bore and outside are in Results › Pressure; it needs a thick-wall design.", e.from, e.to, w.special));
                        }
                    }
                    walls.push(w);
                }
            }
        }
    }
    for n in &shared {
        warnings.push(format!("Two or more supports at node {n} hold the same direction rigidly: they share its load equally, since the split between rigid supports cannot be calculated. Keep one, or make one flexible."));
    }
    // Every expansion joint's movement in every case with a solution of its own (0.7.16).
    let jsegs: Vec<usize> = g.segs.iter().enumerate().filter(|(_, s)| s.bellows.is_some()).map(|(i, _)| i).collect();
    if !jsegs.is_empty() {
        for c in results.iter_mut().filter(|c| !c.spectrum && !c.combined) {
            let k = sums.iter().position(|x| x.id == c.id);
            c.joints = jsegs.iter().map(|&i| {
                let s = &g.segs[i];
                let (pa, pb) = (parts[i].el.line.start(), parts[i].el.line.end());
                let t = unit(sub(pb, pa));
                let (da, db) = (c.disp[s.a], c.disp[s.b]);
                let du = [db[0] - da[0], db[1] - da[1], db[2] - da[2]];
                let (ta, tb) = ([da[3], da[4], da[5]], [db[3], db[4], db[5]]);
                let mean = scale(add(ta, tb), 0.5);
                let rel = sub(du, cross(mean, sub(pb, pa)));
                let dth = sub(tb, ta);
                let j = slips.iter().position(|x| x.seg == i);
                let slip = match (k, j) { (Some(k), Some(j)) => slipout[k].get(j).copied().unwrap_or((0.0, "free")), (_, Some(_)) => (0.0, ""), _ => (0.0, if s.bellows.is_some_and(|b| b.joint == JointKind::Slip) && k.is_some() { "free" } else { "" }) };
                JointMove {
                    element: s.element,
                    seg: i,
                    kind: s.bellows.map(|b| b.joint).unwrap_or_default(),
                    axial: dot(t, du),
                    lateral: norm(sub(rel, scale(t, dot(rel, t)))),
                    angle: norm(sub(dth, scale(t, dot(dth, t)))),
                    friction: slip.0,
                    state: slip.1,
                }
            }).collect();
        }
    }
    // 0.7.29: the operating support loads with the hot modulus. The analysis uses the installed
    // modulus, so a thermal load is as stiff as the cold pipe; hot, the pipe is softer by Em/Ea.
    let mut hot = vec![];
    for (ci, c) in cases.iter().enumerate() {
        let Recipe::Sum { t: n, wind: false, seis: false, relief: false, neg: false, .. } = c.recipe else { continue };
        if c.kind != CaseKind::Ope || n == 0 || n as usize > N_OPE || results[ci].spectrum || results[ci].status == "not settled" {
            continue;
        }
        // The installed state its expansion range starts from (SUS, or COLD with a cold spring).
        // (0.8.0: an installed state, a sum with no temperature: not another operating case, which a
        // range between two operating cases listed first would have given.)
        let Some(bi) = cases.iter().find_map(|x| match x.recipe {
            Recipe::Range { a, b } if x.kind == CaseKind::Exp && a == c.id => cases.iter().position(|y| y.id == b && matches!(y.recipe, Recipe::Sum { t: 0, .. })),
            _ => None,
        }) else { continue };
        for r in &results[ci].reactions {
            let Some(&pt) = g.node_point.get(&r.node) else { continue };
            let ends: Vec<f64> = g.segs.iter().enumerate().filter(|(_, s)| (s.a == pt || s.b == pt) && !s.jacket).filter_map(|(i, _)| {
                let mat = m.material(parts[i].mat)?;
                (parts[i].e_cold > 0.0).then(|| interp(&mat.e, parts[i].t[n as usize - 1]) / parts[i].e_cold)
            }).collect();
            if ends.is_empty() {
                continue;
            }
            let ratio = ends.iter().sum::<f64>() / ends.len() as f64;
            let base = results[bi].reactions.iter().find(|x| x.support == r.support).map_or([0.0; 6], |x| x.f);
            hot.push(HotLoad { support: r.support, node: r.node, case: c.id, ratio, f: std::array::from_fn(|k| base[k] + (r.f[k] - base[k]) * ratio) });
        }
    }
    let mut stats = stats;
    stats.ms = t0.elapsed().as_secs_f64() * 1e3;
    let sifs = parts.iter().map(|p| p.sif).collect();
    let design_cases = design_cases(m, &results);
    let design = design_loads(&results, &design_cases);
    let schedule_cases = crate::schedule::schedule_cases(&results, &design_cases);
    let schedule = crate::schedule::support_schedule(m, &g, &results, &schedule_cases);
    let machines = crate::schedule::machines(m, &results);
    let unchecked: Vec<Unchecked> = skipped.into_iter().map(|(element, reason, cases)| Unchecked { element, reason, cases }).collect();
    if !unchecked.is_empty() {
        warnings.push(format!("The code stresses of {} {} were not checked (the stress summary lists them): their cases are incomplete, not passes.", unchecked.iter().map(|u| u.element).collect::<std::collections::HashSet<_>>().len(), if unchecked.len() == 1 { "element" } else { "elements" }));
    }
    let pressure = crate::pressure::check(m, &g, &results);
    Ok(Results { pressure, model_hash: String::new(), divided, hot, basis: crate::basis::basis(m), range_factor: f_range, unchecked, geom: g, cases: results, walls, sifs, stats, warnings, version: env!("CARGO_PKG_VERSION"), hangers: vec![], reliefs, vessel_links: vec![], modes, modal_case, modal_open: modal_open.len(), moment_centre: centre, mass: mass_tot, design, design_cases, schedule, schedule_cases, machines })
}

/// The soil's loads summed as forces and moments about the point `c`.
fn soil_sum(g: &Geom, soil: &[crate::soil::SoilLoad], c: V) -> [f64; 6] {
    let mut s = [0.0; 6];
    for x in soil {
        let mo = cross(sub(g.points[x.point].p, c), x.force);
        for d in 0..3 {
            s[d] += x.force[d];
            s[3 + d] += mo[d];
        }
    }
    s
}

fn add6(a: [f64; 6], b: [f64; 6]) -> [f64; 6] {
    std::array::from_fn(|i| a[i] + b[i])
}

/// The reactions' total force and moment about the point `c`.
fn sum_reactions(g: &Geom, r: &[Reaction], c: V) -> [f64; 6] {
    let mut s = [0.0; 6];
    for x in r {
        let Some(&pt) = g.node_point.get(&x.node) else { continue };
        let f = [x.f[0], x.f[1], x.f[2]];
        let mo = cross(sub(g.points[pt].p, c), f);
        for d in 0..3 {
            s[d] += f[d];
            s[3 + d] += x.f[3 + d] + mo[d];
        }
    }
    s
}

/// The equilibrium check: the largest imbalance of the forces, and of the moments about the
/// model's centre (against the forces times the model's size about it), relative to the size of the loads (or of the reactions when
/// nothing is applied, as in a thermal case), and never less than the model's weight or 1 N.
fn imbalance(g: &Geom, r: &CaseResult, wscale: f64, centre: V) -> f64 {
    let scale_f = r.applied[..3].iter().map(|v| v.abs()).sum::<f64>().max(r.reactions.iter().map(|x| x.f[..3].iter().map(|v| v.abs()).sum::<f64>()).sum::<f64>()).max(wscale).max(1.0);
    // The model's own size about its centre (0.8.4: the distance from the origin, at least 1 m).
    let reach = g.points.iter().map(|p| norm(sub(p.p, centre))).fold(0.0, f64::max);
    let reach = if reach > 0.0 { reach } else { 1.0 };
    let scale_m = (scale_f * reach).max(r.reactions.iter().map(|x| x.f[3..].iter().map(|v| v.abs()).sum::<f64>()).sum::<f64>());
    let df = (0..3).map(|d| (r.applied[d] + r.reacted[d]).abs()).fold(0.0, f64::max) / scale_f.max(1e-300);
    let dm = (3..6).map(|d| (r.applied[d] + r.reacted[d]).abs()).fold(0.0, f64::max) / scale_m.max(1e-300);
    df.max(dm)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_moment_imbalance_shows_however_far_the_model_is_from_the_origin() {
        // A couple missing from the balance (as a solver mistake would leave) of a thousandth of the
        // loads times a metre. About the origin it was judged against the loads times the distance
        // from the origin, so 1000 km away it was hidden; about the model's centre it shows the same
        // wherever the model is.
        let m0 = crate::examples::get("lbend").unwrap();
        let mut seen = vec![];
        for by in [0.0, 1e6] {
            let mut m = m0.clone();
            for n in &mut m.nodes {
                n.x += by;
                n.z += by;
            }
            m.layout().unwrap();
            let r = super::analyze(&m).unwrap();
            let mut c = r.cases.iter().find(|c| c.name == "SUS").unwrap().clone();
            assert!(super::imbalance(&r.geom, &c, 0.0, r.moment_centre) < 1e-9);
            let f: f64 = c.applied[..3].iter().map(|v| v.abs()).sum();
            c.applied[4] += 1e-3 * f;
            let x = super::imbalance(&r.geom, &c, 0.0, r.moment_centre);
            assert!(x > 1e-6, "{by}: {x:e}");
            seen.push(x);
        }
        assert!((seen[0] - seen[1]).abs() < 1e-9 * seen[0], "{seen:?}");
    }
}
