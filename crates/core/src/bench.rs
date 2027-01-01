//! The verification benchmarks (brief §4): each is a model solved by the engine and compared with a
//! reference worked out independently: beam theory, the flexibility (elastic centre) method by hand
//! for heated L-bends, Z-bends and expansion loops, a bend's closed-form end rotation, and the
//! minimum wall equation (straight pipe and a bend's intrados), a tee branch's effective section
//! modulus, the axial force of pressure elongation between anchors, and a one-way rest and a gap
//! (the cantilever by beam theory, with the support touching or open), and friction at a rest
//! (sliding and sticking, by statics and Hooke's law), and wind, static seismic and the
//! occasional stress on a cantilever (beam theory), and a spring hanger sized by statics and free
//! thermal growth, a steam turbine's nozzle criteria with its nozzle loads by statics, a
//! flange's equivalent pressure, a relief valve's thrust at an open end, a cantilever from a
//! flexible nozzle (springs in series), an expansion joint's rates and pressure thrust, wind that changes with height in both
//! directions, a vertical vessel's shell and heads, a vessel nozzle's reinforcement, a horizontal vessel on two saddles, a vertical vessel on a skirt, a bolted cover, lifting lugs, a vessel nozzle under its piping's loads, a vessel under full vacuum, a pipe span's natural frequencies, a cantilever in a response spectrum, a heavy tip mass driven harmonically, load combinations by each rule, design support loads over the load cases, the sustained case with the operating support states, a thermowell's frequencies and stresses, up to nine operating cases, a spring hanger sized over two of them, metric sizes, jacketed pipe, and the spectrum's missing mass and own spectra by direction, and load patterns and contents per load case, the modes in an operating state, slip joints that stick or slide, a slider on friction between springs, a span with a mid-span spring, equilibrium far from the origin, and (0.8.8) pipe under external pressure (collapse between stiffeners, with yield and ovality, and by chart factors given), the pressure test's minimum and limits, Lamé's thick cylinder and the high pressure wall. `run()` gives the rows of Help › Verification; the test fails on any row
//! over its tolerance, so the report is always true for the version that runs it.

use crate::doc::{Item, Op};
use crate::examples::table;
use crate::model::{BendKind, Comp, Load, Model, Pipe, SupKind, Support, TeeKind, K0};
use crate::solve::{analyze, Results};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub bench: u32,
    pub name: String,
    pub quantity: String,
    /// The unit key the window shows it in.
    pub q: &'static str,
    pub reference: f64,
    pub result: f64,
    pub error: f64,
    pub tolerance: f64,
    pub source: String,
    pub pass: bool,
}

fn row(bench: u32, name: &str, quantity: &str, q: &'static str, reference: f64, result: f64, tol: f64, source: &str) -> Check {
    let error = if reference.abs() > 0.0 { ((result - reference) / reference).abs() } else { result.abs() };
    Check { bench, name: name.into(), quantity: quantity.into(), q, reference, result, error, tolerance: tol, source: source.into(), pass: error <= tol && result.is_finite() }
}

const TOL: f64 = 1e-6;

/// A 6" Sch 40 carbon steel pipe's properties as a hand calculation would take them.
struct Hand {
    e: f64,
    g: f64,
    a: f64,
    i: f64,
}
fn hand(m: &Model) -> Hand {
    let p = &m.pipes[0];
    let mat = &m.materials[0];
    let e = crate::library::interp(&mat.e, m.settings.ambient);
    let id = p.od - 2.0 * p.wall;
    let pi = std::f64::consts::PI;
    Hand { e, g: e / (2.0 * (1.0 + mat.nu)), a: pi / 4.0 * (p.od.powi(2) - id.powi(2)), i: pi / 64.0 * (p.od.powi(4) - id.powi(4)) }
}

fn add(m: &mut crate::doc::Doc, item: Item) {
    m.apply(Op::Add { item, after: None }).expect("benchmark edit");
}
fn anchor(d: &mut crate::doc::Doc, node: u32) {
    add(d, Item::Support(Support { node, kind: SupKind::Anchor, ..Default::default() }));
}
fn case<'a>(r: &'a Results, name: &str) -> &'a crate::solve::CaseResult {
    r.cases.iter().find(|c| c.name == name).expect("case")
}
fn disp(r: &Results, c: &str, node: u32) -> [f64; 6] {
    case(r, c).disp[r.geom.node_point[&node]]
}
fn reaction(r: &Results, c: &str, node: u32) -> [f64; 6] {
    case(r, c).reactions.iter().find(|x| x.node == node).map(|x| x.f).unwrap_or([0.0; 6])
}

/// The hand flexibility method for a plane frame of straight legs held at both ends (the
/// elastic centre method): with the start held, unit loads at the end give N, V and M along every
/// leg; the flexibility is ∫ (Ni Nj / EA + Vi Vj / κGA + Mi Mj / EI) ds (Simpson's rule, exact for
/// these polynomials), and the end's reaction to a free thermal growth δ is −F⁻¹ δ. Returns the
/// end's reaction (Fx, Fy, Mz) in the plane of the legs.
pub fn plane_frame(pts: &[[f64; 2]], h: (f64, f64, f64), strain: f64) -> [f64; 3] {
    let (ea, gas, ei) = h;
    let end = pts[pts.len() - 1];
    let mut f = [[0.0; 3]; 3];
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let l = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        let t = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
        let nrm = [-t[1], t[0]];
        for (s, wt) in [(0.0, 1.0 / 6.0), (0.5, 4.0 / 6.0), (1.0, 1.0 / 6.0)] {
            let p = [a[0] + (b[0] - a[0]) * s, a[1] + (b[1] - a[1]) * s];
            let r = [end[0] - p[0], end[1] - p[1]];
            // Unit loads at the end: Fx, Fy, Mz.
            let res = |k: usize| -> (f64, f64, f64) {
                let (fx, fy, mz) = [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)][k];
                (fx * t[0] + fy * t[1], fx * nrm[0] + fy * nrm[1], mz + r[0] * fy - r[1] * fx)
            };
            for i in 0..3 {
                for j in 0..3 {
                    let (ni, vi, mi) = res(i);
                    let (nj, vj, mj) = res(j);
                    f[i][j] += wt * l * (ni * nj / ea + vi * vj / gas + mi * mj / ei);
                }
            }
        }
    }
    let d = [strain * (end[0] - pts[0][0]), strain * (end[1] - pts[0][1]), 0.0];
    // Solve F R = −d (3×3, Cramer's rule).
    let det = |m: &[[f64; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let d0 = det(&f);
    let mut out = [0.0; 3];
    for k in 0..3 {
        let mut mk = f;
        for i in 0..3 {
            mk[i][k] = -d[i];
        }
        out[k] = det(&mk) / d0;
    }
    out
}

/// A model of straight legs in the XY plane, anchored at both ends, heated to `t_c` °C, without
/// weight: for the thermal benchmarks.
fn heated(name: &str, legs: &[(f64, f64)], t_c: f64) -> Model {
    let mut rows = vec![];
    for (k, (dx, dy)) in legs.iter().enumerate() {
        rows.push((10 * (k as u32 + 1), 10 * (k as u32 + 2), *dx, *dy, 0.0));
    }
    let mut d = table(name, &rows);
    let mut s = d.m.settings.clone();
    s.g = 0.0;
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
    let mut c = d.m.conds[0].clone();
    c.t[0] = K0 + t_c;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    anchor(&mut d, 10);
    anchor(&mut d, 10 * (legs.len() as u32 + 1));
    d.m
}

/// The thermal strain from 21 °C to 200 °C by hand: the mean coefficient at 200 °C in the carbon
/// steel table (12.3 µm/m·K) times 179 K.
const STRAIN_200: f64 = 12.3e-6 * 179.0;

/// A straight pipe for the pressure benchmarks (0.8.8): elements of `len` m along X from node 10,
/// held by anchors at both ends, of outside diameter `od` and wall `t` with no mill tolerance or
/// corrosion; its material's modulus `e` and yield `sy` at `tc` °C (one row each), and operating
/// case 1 at `tc` and gauge pressure `p`.
fn press_pipe(name: &str, lens: &[f64], od: f64, t: f64, e: f64, sy: f64, tc: f64, p: f64) -> crate::doc::Doc {
    let rows: Vec<(u32, u32, f64, f64, f64)> = lens.iter().enumerate().map(|(i, l)| (10 + 10 * i as u32, 20 + 10 * i as u32, *l, 0.0, 0.0)).collect();
    let mut d = table(name, &rows);
    let mut q = d.m.pipes[0].clone();
    (q.od, q.wall, q.mill, q.corrosion, q.nps, q.sched) = (od, t, 0.0, 0.0, String::new(), String::new());
    d.apply(Op::Set { item: Item::Pipe(q) }).unwrap();
    let mut mat = d.m.materials[0].clone();
    mat.e = vec![[K0 + tc, e]];
    mat.sy = vec![[K0 + tc, sy]];
    mat.nu = 0.3;
    d.apply(Op::Set { item: Item::Material(mat) }).unwrap();
    let mut c = d.m.conds[0].clone();
    c.t[0] = K0 + tc;
    c.p[0] = p;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    d
}

pub fn run() -> Vec<Check> {
    let mut out = vec![];
    // 1. Cantilever: 3 m of 6" Sch 40 in 5 elements, anchored at 10, 10 kN down at the tip.
    {
        let mut d = table("Cantilever", &[(10, 20, 0.6, 0.0, 0.0), (20, 30, 0.6, 0.0, 0.0), (30, 40, 0.6, 0.0, 0.0), (40, 50, 0.6, 0.0, 0.0), (50, 60, 0.6, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Load(Load { node: 60, f: [0.0, -10e3, 0.0], m: [0.0; 3], ..Default::default() }));
        let h = hand(&d.m);
        let (p, l) = (10e3, 3.0f64);
        let r = analyze(&d.m).unwrap();
        let want = p * l.powi(3) / (3.0 * h.e * h.i) + p * l / (crate::elements::KAPPA * h.g * h.a);
        out.push(row(1, "Cantilever with an end load", "Tip deflection", "disp", -want, disp(&r, "OPE1", 60)[1], TOL, "Beam theory: PL³/3EI + PL/κGA (shear, κ = 0.5)"));
        out.push(row(1, "Cantilever with an end load", "Root moment", "moment", p * l, reaction(&r, "OPE1", 10)[5], TOL, "Statics: P L"));
        out.push(row(1, "Cantilever with an end load", "Tip rotation", "rot", -p * l * l / (2.0 * h.e * h.i), disp(&r, "OPE1", 60)[5], TOL, "Beam theory: PL²/2EI"));
    }
    // 2. Own weight between two anchors: 6 m of 6" Sch 40 full of water, 10 elements.
    {
        let rows: Vec<(u32, u32, f64, f64, f64)> = (0..10).map(|k| (10 * (k + 1), 10 * (k + 2), 0.6, 0.0, 0.0)).collect();
        let mut d = table("Weight span", &rows);
        let mut p = d.m.pipes[0].clone();
        p.fluid_rho = 1000.0;
        d.apply(Op::Set { item: Item::Pipe(p.clone()) }).unwrap();
        anchor(&mut d, 10);
        anchor(&mut d, 110);
        let h = hand(&d.m);
        let pi = std::f64::consts::PI;
        let id = p.od - 2.0 * p.wall;
        let w = 9.806_65 * (d.m.materials[0].rho * pi / 4.0 * (p.od.powi(2) - id.powi(2)) + 1000.0 * pi / 4.0 * id * id);
        let l = 6.0f64;
        let r = analyze(&d.m).unwrap();
        let want = w * l.powi(4) / (384.0 * h.e * h.i) + w * l * l / (8.0 * crate::elements::KAPPA * h.g * h.a);
        out.push(row(2, "Pipe under its own weight between two anchors", "Mid-span deflection", "disp", -want, disp(&r, "SUS", 60)[1], TOL, "Beam theory: wL⁴/384EI + wL²/8κGA"));
        out.push(row(2, "Pipe under its own weight between two anchors", "End moment", "moment", w * l * l / 12.0, reaction(&r, "SUS", 10)[5], TOL, "Beam theory: wL²/12"));
        out.push(row(2, "Pipe under its own weight between two anchors", "End reaction", "force", w * l / 2.0, reaction(&r, "SUS", 10)[1], TOL, "Statics: wL/2"));
    }
    // 3. L-bend between anchors, heated to 200 °C: legs 4 m along X and 3 m along Y.
    {
        let m = heated("L-bend", &[(4.0, 0.0), (0.0, 3.0)], 200.0);
        let h = hand(&m);
        let want = plane_frame(&[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0]], (h.e * h.a, crate::elements::KAPPA * h.g * h.a, h.e * h.i), STRAIN_200);
        let r = analyze(&m).unwrap();
        let rb = reaction(&r, "OPE1", 30);
        let src = "Flexibility (elastic centre) method by hand";
        out.push(row(3, "L-bend between two anchors, heated", "End force along X", "force", want[0], rb[0], TOL, src));
        out.push(row(3, "L-bend between two anchors, heated", "End force along Y", "force", want[1], rb[1], TOL, src));
        out.push(row(3, "L-bend between two anchors, heated", "End moment", "moment", want[2], rb[5], TOL, src));
    }
    // 4. Z-bend: 3 m along X, 4 m along Y, 3 m along X, heated to 200 °C.
    {
        let m = heated("Z-bend", &[(3.0, 0.0), (0.0, 4.0), (3.0, 0.0)], 200.0);
        let h = hand(&m);
        let want = plane_frame(&[[0.0, 0.0], [3.0, 0.0], [3.0, 4.0], [6.0, 4.0]], (h.e * h.a, crate::elements::KAPPA * h.g * h.a, h.e * h.i), STRAIN_200);
        let r = analyze(&m).unwrap();
        let rb = reaction(&r, "OPE1", 40);
        let src = "Flexibility (elastic centre) method by hand";
        out.push(row(4, "Z-bend between two anchors, heated", "End force along X", "force", want[0], rb[0], TOL, src));
        out.push(row(4, "Z-bend between two anchors, heated", "End force along Y", "force", want[1], rb[1], TOL, src));
        out.push(row(4, "Z-bend between two anchors, heated", "End moment", "moment", want[2], rb[5], TOL, src));
    }
    // 5. A 6" long-radius elbow, anchored at one end, a moment in its plane at the other:
    //    θ = k M (π/2) R / EI with k = 1.65 / h, h = T R / r².
    {
        let rb = 1.5 * 6.0 * 0.0254;
        let mut d = table("Elbow", &[(10, 20, rb, 0.0, 0.0), (20, 30, 0.0, rb, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let mut e = d.m.elements[0].clone();
        e.comp = Comp::Bend { bend: BendKind::Long, r: 0.0 };
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Load(Load { node: 30, f: [0.0; 3], m: [0.0, 0.0, 1000.0], ..Default::default() }));
        let h = hand(&d.m);
        let p = &d.m.pipes[0];
        let rm = (p.od - p.wall) / 2.0;
        let hh = p.wall * rb / (rm * rm);
        let k = 1.65 / hh;
        let want = k * 1000.0 * std::f64::consts::FRAC_PI_2 * rb / (h.e * h.i);
        let r = analyze(&d.m).unwrap();
        out.push(row(5, "A bend's flexibility (6\" long-radius elbow)", "End rotation under an in-plane moment", "rot", want, disp(&r, "OPE1", 30)[5], TOL, "k = 1.65/h, h = T·R/r²; θ = k M R (π/2) / EI"));
        out.push(row(5, "A bend's flexibility (6\" long-radius elbow)", "Flexibility factor k", "ratio", 6.590, k, 1e-3, "h = 0.2504 by hand"));
    }
    // 6. Minimum wall and hoop stress: 6" Sch 40, P = 10 MPa, S = 138 MPa, E = W = 1, Y = 0.4.
    {
        let w = crate::code::wall(0, 1, 10e6, K0 + 21.0, 138e6, 0.168_275, 0.007_112, 0.0015, 0.125, 1.0, 1.0, 0.4);
        // By hand: t = 10 × 168.275 / (2 (138 + 0.4 × 10)) = 5.925176 mm; + 1.5 mm corrosion =
        // 7.425176 mm; / 0.875 = 8.485915 mm nominal needed.
        let src = "Pressure design thickness equation (para. 304.1.2) by hand";
        out.push(row(6, "Minimum wall for internal pressure", "Pressure design thickness", "len", 0.005_925_176, w.t_design, 1e-6, src));
        out.push(row(6, "Minimum wall for internal pressure", "Nominal wall needed (corrosion, 12.5 % mill)", "len", 0.008_485_915, w.t_nominal_needed, 1e-6, src));
        // Hoop stress on the wall left: 7.112 × 0.875 − 1.5 = 4.723 mm: 10 (168.275 − 0.8 × 4.723) / (2 × 4.723) = 174.144 MPa.
        out.push(row(6, "Minimum wall for internal pressure", "Hoop stress on the remaining wall", "stress", 174.144_188e6, w.hoop, 1e-6, src));
    }
    // 7. Expansion loop: 10 m along X, 4 m up, 3 m along X, 4 m down, 10 m along X, anchored at both
    //    ends and heated to 200 °C.
    {
        let m = heated("Expansion loop", &[(10.0, 0.0), (0.0, 4.0), (3.0, 0.0), (0.0, -4.0), (10.0, 0.0)], 200.0);
        let h = hand(&m);
        let want = plane_frame(&[[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [13.0, 4.0], [13.0, 0.0], [23.0, 0.0]], (h.e * h.a, crate::elements::KAPPA * h.g * h.a, h.e * h.i), STRAIN_200);
        let r = analyze(&m).unwrap();
        let ra = reaction(&r, "OPE1", 60);
        let src = "Expansion loop by the elastic centre method";
        out.push(row(7, "Expansion loop between two anchors, heated", "Anchor force along the line", "force", want[0], ra[0], TOL, src));
        out.push(row(7, "Expansion loop between two anchors, heated", "Anchor moment", "moment", want[2], ra[5], TOL, src));
    }
    // 9. A bend's minimum wall at its intrados: 6" Sch 40 long-radius elbow (R = 228.6 mm),
    //    P = 10 MPa, S = 138 MPa, E = W = 1, Y = 0.4, no corrosion.
    {
        // By hand: 4R/D = 914.4 / 168.275 = 5.433962; I = 4.433962 / 3.433962 = 1.291209;
        // t = 10 × 168.275 / (2 (138 / 1.291209 + 4)) = 7.588391 mm.
        let i = crate::code::bend_factor(0.2286, 0.168_275).0;
        let w = crate::code::wall_at(0, 1, 10e6, K0 + 21.0, 138e6, 0.168_275, 0.007_112, 0.0, 0.125, 1.0, 1.0, 0.4, i, "bend");
        let src = "Bend factor from the membrane equilibrium of a torus, by hand";
        out.push(row(9, "Minimum wall of a bend at its intrados", "Bend factor I at the intrados", "ratio", 1.291_208_791, i, 1e-9, src));
        out.push(row(9, "Minimum wall of a bend at its intrados", "Pressure design thickness", "len", 0.007_588_391, w.t_design, 1e-6, src));
    }
    // 10. Pressure elongation: 6 m of 6" Sch 40 between two anchors at 10 MPa, no weight, no heat.
    //     The anchors hold the free growth back: N = E A ε, ε = (σL − ν σh) / E.
    {
        let rows: Vec<(u32, u32, f64, f64, f64)> = (0..6).map(|k| (10 * (k + 1), 10 * (k + 2), 1.0, 0.0, 0.0)).collect();
        let mut d = table("Pressure elongation", &rows);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        s.pressure_elongation = true;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let mut c = d.m.conds[0].clone();
        c.p[0] = 10e6;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        anchor(&mut d, 10);
        anchor(&mut d, 70);
        let h = hand(&d.m);
        let p = &d.m.pipes[0];
        let di = p.od - 2.0 * p.wall;
        let (sl, sh) = (10e6 * di * di / (p.od * p.od - di * di), 10e6 * (p.od - p.wall) / (2.0 * p.wall));
        let want = h.e * h.a * (sl - d.m.materials[0].nu * sh) / h.e;
        let r = analyze(&d.m).unwrap();
        out.push(row(10, "Pressure elongation between two anchors", "Anchor force along the line", "force", -want, reaction(&r, "OPE1", 70)[0], TOL, "Hooke's law: N = E A (σL − ν σh) / E"));
    }
    // 11. A tee branch's effective section modulus: 6" Sch 40 run 10–20–30 along X with a welding
    //     tee at 20, a 2" Sch 40 branch 20–40 of 2 m along Z, 1 kN up at its end, no weight.
    {
        let mut d = table("Tee branch", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let o = d.apply(Op::Add { item: Item::Pipe(Pipe::std(0, "2", "40")), after: None }).unwrap();
        let e = crate::model::Element { from: 20, to: 40, d: [0.0, 0.0, 2.0], pipe: o[0], material: d.m.materials[0].id, cond: d.m.conds[0].id, ..Default::default() };
        add(&mut d, Item::Element(e));
        let mut e = d.m.elements[0].clone();
        e.comp = Comp::Tee { tee: TeeKind::Welding, pad: 0.0 };
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        anchor(&mut d, 10);
        anchor(&mut d, 30);
        add(&mut d, Item::Load(Load { node: 40, f: [0.0, 1e3, 0.0], m: [0.0; 3], ..Default::default() }));
        // By hand: h = 3.1 T / r = 0.273601, io = 0.9 / h^⅔ = 2.135488, ii = 0.75 io + 0.25 =
        // 1.851616; Ts = min(7.112, 1.851616 × 3.9116) = 7.112 mm; Ze = π (28.2067 mm)² × 7.112 mm =
        // 1.777650e-5 m³; the out-of-plane moment 2 kN·m with Io = 0.75 io = 1.601616:
        // SL = 1.601616 × 2000 / 1.777650e-5 = 180.1948 MPa.
        let r = analyze(&d.m).unwrap();
        let pt = r.geom.node_point[&20];
        let br = d.m.elements.iter().find(|e| e.to == 40).unwrap().id;
        let sl = case(&r, "SUS").stresses.iter().find(|x| x.point == pt && r.geom.segs[x.seg].element == br).map_or(f64::NAN, |x| x.stress);
        out.push(row(11, "A tee branch's effective section modulus", "Sustained stress in the branch at the tee", "stress", 180.194_774_5e6, sl, 1e-6, "Ze = π r₂² Ts with Markl's tee factors, by hand"));
        // 0.7.28: the same tee with your own factors ii = 2, io = 3 (a test's, say): Ts = min(7.112,
        // 2 × 3.9116) = 7.112 mm, so Ze is unchanged, and Io = 0.75 × 3 = 2.25:
        // SL = 2.25 × 2000 / 1.777650e-5 = 180.1948 MPa × 2.25 / 1.601616.
        let mut e = d.m.elements[0].clone();
        e.sif = Some(crate::model::SifOver { ii: 2.0, io: 3.0, k: 0.0, source: "a test".into() });
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        let r = analyze(&d.m).unwrap();
        let sl = case(&r, "SUS").stresses.iter().find(|x| x.point == pt && r.geom.segs[x.seg].element == br).map_or(f64::NAN, |x| x.stress);
        out.push(row(11, "A tee with your own SIFs", "Sustained stress in the branch at the tee", "stress", 180.194_774_5e6 * 2.25 / (0.75 * 2.135_488_3), sl, 1e-6, "Your io = 3 in place of the calculated one, by hand"));
    }
    // 52 (0.7.30). One 12 m span of 8" Sch 40 between two anchors: its
    //     masses lumped at its ends are held, so the analysis divides it for the dynamics, and its
    //     first mode is that of a beam fixed at both ends, f = 22.373/(2π) √(EI/(m L⁴)) (Euler–
    //     Bernoulli), within 2 %: the masses are lumped at the pieces' points and the beam has shear.
    {
        let mut d = table("A span divided for the dynamics", &[(10, 20, 12.0, 0.0, 0.0)]);
        let o = d.apply(Op::Add { item: Item::Pipe(Pipe::std(0, "8", "40")), after: None }).unwrap();
        let mut e = d.m.elements[0].clone();
        e.pipe = o[0];
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        anchor(&mut d, 10);
        anchor(&mut d, 20);
        let mut s = d.m.settings.clone();
        s.modes = 3;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let r = analyze(&d.m).unwrap();
        let p = d.m.pipe(o[0]).unwrap();
        let sec = crate::elements::Section::new(p.od, p.wall);
        // m: the analysis's own mass along the span; with k pieces, (k − 1)/k of it can move.
        let k = r.divided.first().map_or(1, |x| x.1) as f64;
        let ml = r.mass[1] * k / (k - 1.0).max(1.0) / 12.0;
        let e = crate::library::interp(&d.m.materials[0].e, d.m.settings.ambient);
        let exact = 22.373 / (2.0 * std::f64::consts::PI) * (e * sec.i / (ml * 12f64.powi(4))).sqrt();
        out.push(row(52, "A span between anchors, divided for the dynamics", "First natural frequency", "freq", exact, r.modes.first().map_or(f64::NAN, |x| x.freq), 0.02, "Beam fixed at both ends: 22.373/(2π) √(EI/(m L⁴))"));
    }
    // 53 (0.8.1). Water and steam: the computer-program verification values IAPWS publishes with
    //     IF97 (R7-97(2012)) and the 2008 viscosity (R12-08, industrial form), each a state the
    //     formulation's authors calculated; the coefficients are theirs too, so these check the
    //     implementation, not the formulation.
    {
        const SRC: &str = "IAPWS R7-97(2012) verification table";
        const VSRC: &str = "IAPWS R12-08 Table 4";
        // Tolerances from the printed digits: 9 figures (1e-8); the viscosity to 1e-6 µPa·s (5e-8 at
        // 14.5 µPa·s); a density back from a 9-figure pressure near the critical point, where
        // ∂ρ/∂p is large, to 1e-7.
        // region 1: 300 K, 3 MPa (IAPWS R7-97(2012) Table 5)
        { let x = crate::fluid::region1(3e6, 300.0);
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 3 MPa", "Specific volume", "spvol", 0.100215168E-02, 1.0 / x.rho, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 3 MPa", "Specific enthalpy", "enthalpy", 0.115331273E+03 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 3 MPa", "Specific entropy", "sheat", 0.392294792e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 3 MPa", "Isobaric heat capacity", "sheat", 0.417301218E+01 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 3 MPa", "Speed of sound", "speed", 0.150773921E+04, x.w, 1e-8, SRC)); }
        // region 1: 300 K, 80 MPa (IAPWS R7-97(2012) Table 5)
        { let x = crate::fluid::region1(80e6, 300.0);
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 80 MPa", "Specific volume", "spvol", 0.971180894E-03, 1.0 / x.rho, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 80 MPa", "Specific enthalpy", "enthalpy", 0.184142828E+03 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 80 MPa", "Specific entropy", "sheat", 0.368563852e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 80 MPa", "Isobaric heat capacity", "sheat", 0.401008987E+01 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 300 K, 80 MPa", "Speed of sound", "speed", 0.163469054E+04, x.w, 1e-8, SRC)); }
        // region 1: 500 K, 3 MPa (IAPWS R7-97(2012) Table 5)
        { let x = crate::fluid::region1(3e6, 500.0);
          out.push(row(53, "IAPWS-IF97 region 1 at 500 K, 3 MPa", "Specific volume", "spvol", 0.120241800E-02, 1.0 / x.rho, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 500 K, 3 MPa", "Specific enthalpy", "enthalpy", 0.975542239E+03 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 500 K, 3 MPa", "Specific entropy", "sheat", 0.258041912E+01 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 500 K, 3 MPa", "Isobaric heat capacity", "sheat", 0.465580682E+01 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 1 at 500 K, 3 MPa", "Speed of sound", "speed", 0.124071337E+04, x.w, 1e-8, SRC)); }
        // region 2: 300 K, 0.0035 MPa (IAPWS R7-97(2012) Table 15)
        { let x = crate::fluid::region2(0.0035e6, 300.0);
          out.push(row(53, "IAPWS-IF97 region 2 at 300 K, 0.0035 MPa", "Specific volume", "spvol", 0.394913866E+02, 1.0 / x.rho, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 300 K, 0.0035 MPa", "Specific enthalpy", "enthalpy", 0.254991145E+04 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 300 K, 0.0035 MPa", "Specific entropy", "sheat", 0.852238967E+01 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 300 K, 0.0035 MPa", "Isobaric heat capacity", "sheat", 0.191300162E+01 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 300 K, 0.0035 MPa", "Speed of sound", "speed", 0.427920172E+03, x.w, 1e-8, SRC)); }
        // region 2: 700 K, 0.0035 MPa (IAPWS R7-97(2012) Table 15)
        { let x = crate::fluid::region2(0.0035e6, 700.0);
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 0.0035 MPa", "Specific volume", "spvol", 0.923015898E+02, 1.0 / x.rho, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 0.0035 MPa", "Specific enthalpy", "enthalpy", 0.333568375E+04 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 0.0035 MPa", "Specific entropy", "sheat", 0.101749996E+02 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 0.0035 MPa", "Isobaric heat capacity", "sheat", 0.208141274E+01 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 0.0035 MPa", "Speed of sound", "speed", 0.644289068E+03, x.w, 1e-8, SRC)); }
        // region 2: 700 K, 30 MPa (IAPWS R7-97(2012) Table 15)
        { let x = crate::fluid::region2(30e6, 700.0);
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 30 MPa", "Specific volume", "spvol", 0.542946619E-02, 1.0 / x.rho, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 30 MPa", "Specific enthalpy", "enthalpy", 0.263149474E+04 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 30 MPa", "Specific entropy", "sheat", 0.517540298E+01 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 30 MPa", "Isobaric heat capacity", "sheat", 0.103505092E+02 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 2 at 700 K, 30 MPa", "Speed of sound", "speed", 0.480386523E+03, x.w, 1e-8, SRC)); }
        // region 5: 1500 K, 0.5 MPa (IAPWS R7-97(2012) Table 42)
        { let x = crate::fluid::region5(0.5e6, 1500.0);
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 0.5 MPa", "Specific volume", "spvol", 0.138455090E+01, 1.0 / x.rho, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 0.5 MPa", "Specific enthalpy", "enthalpy", 0.521976855E+04 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 0.5 MPa", "Specific entropy", "sheat", 0.965408875E+01 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 0.5 MPa", "Isobaric heat capacity", "sheat", 0.261609445E+01 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 0.5 MPa", "Speed of sound", "speed", 0.917068690E+03, x.w, 1e-8, SRC)); }
        // region 5: 1500 K, 30 MPa (IAPWS R7-97(2012) Table 42)
        { let x = crate::fluid::region5(30e6, 1500.0);
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 30 MPa", "Specific volume", "spvol", 0.230761299E-01, 1.0 / x.rho, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 30 MPa", "Specific enthalpy", "enthalpy", 0.516723514E+04 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 30 MPa", "Specific entropy", "sheat", 0.772970133E+01 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 30 MPa", "Isobaric heat capacity", "sheat", 0.272724317E+01 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 1500 K, 30 MPa", "Speed of sound", "speed", 0.928548002E+03, x.w, 1e-8, SRC)); }
        // region 5: 2000 K, 30 MPa (IAPWS R7-97(2012) Table 42)
        { let x = crate::fluid::region5(30e6, 2000.0);
          out.push(row(53, "IAPWS-IF97 region 5 at 2000 K, 30 MPa", "Specific volume", "spvol", 0.311385219E-01, 1.0 / x.rho, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 2000 K, 30 MPa", "Specific enthalpy", "enthalpy", 0.657122604E+04 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 2000 K, 30 MPa", "Specific entropy", "sheat", 0.853640523E+01 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 2000 K, 30 MPa", "Isobaric heat capacity", "sheat", 0.288569882E+01 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 5 at 2000 K, 30 MPa", "Speed of sound", "speed", 0.106736948E+04, x.w, 1e-8, SRC)); }
        // region 3: 650 K, 500 kg/m³ (Table 33); and its density back from that pressure
        { let x = crate::fluid::region3(500.0, 650.0);
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 500 kg/m³", "Pressure", "press", 0.255837018E+02 * 1e6, x.p, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 500 kg/m³", "Specific enthalpy", "enthalpy", 0.186343019E+04 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 500 kg/m³", "Specific entropy", "sheat", 0.405427273E+01 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 500 kg/m³", "Isobaric heat capacity", "sheat", 0.138935717E+02 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 500 kg/m³", "Speed of sound", "speed", 0.502005554E+03, x.w, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 25.5837 MPa", "Density from pressure and temperature", "density", 500.0, crate::fluid::rho3(0.255837018E+02 * 1e6, 650.0, true).unwrap_or(f64::NAN), 1e-7, SRC)); }
        // region 3: 650 K, 200 kg/m³ (Table 33); and its density back from that pressure
        { let x = crate::fluid::region3(200.0, 650.0);
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 200 kg/m³", "Pressure", "press", 0.222930643E+02 * 1e6, x.p, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 200 kg/m³", "Specific enthalpy", "enthalpy", 0.237512401E+04 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 200 kg/m³", "Specific entropy", "sheat", 0.485438792E+01 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 200 kg/m³", "Isobaric heat capacity", "sheat", 0.446579342E+02 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 200 kg/m³", "Speed of sound", "speed", 0.383444594E+03, x.w, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 650 K, 22.2931 MPa", "Density from pressure and temperature", "density", 200.0, crate::fluid::rho3(0.222930643E+02 * 1e6, 650.0, true).unwrap_or(f64::NAN), 1e-7, SRC)); }
        // region 3: 750 K, 500 kg/m³ (Table 33); and its density back from that pressure
        { let x = crate::fluid::region3(500.0, 750.0);
          out.push(row(53, "IAPWS-IF97 region 3 at 750 K, 500 kg/m³", "Pressure", "press", 0.783095639E+02 * 1e6, x.p, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 750 K, 500 kg/m³", "Specific enthalpy", "enthalpy", 0.225868845E+04 * 1e3, x.h, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 750 K, 500 kg/m³", "Specific entropy", "sheat", 0.446971906E+01 * 1e3, x.s, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 750 K, 500 kg/m³", "Isobaric heat capacity", "sheat", 0.634165359E+01 * 1e3, x.cp, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 750 K, 500 kg/m³", "Speed of sound", "speed", 0.760696041E+03, x.w, 1e-8, SRC));
          out.push(row(53, "IAPWS-IF97 region 3 at 750 K, 78.3096 MPa", "Density from pressure and temperature", "density", 500.0, crate::fluid::rho3(0.783095639E+02 * 1e6, 750.0, true).unwrap_or(f64::NAN), 1e-7, SRC)); }
        out.push(row(53, "IAPWS-IF97 saturation at 300 K", "Saturation pressure", "press", 0.353658941E-02 * 1e6, crate::fluid::psat(300.0), 1e-8, SRC));
        out.push(row(53, "IAPWS-IF97 saturation at 500 K", "Saturation pressure", "press", 0.263889776E+01 * 1e6, crate::fluid::psat(500.0), 1e-8, SRC));
        out.push(row(53, "IAPWS-IF97 saturation at 600 K", "Saturation pressure", "press", 0.123443146E+02 * 1e6, crate::fluid::psat(600.0), 1e-8, SRC));
        out.push(row(53, "IAPWS-IF97 saturation at 0.1 MPa", "Saturation temperature", "temp", 0.372755919E+03, crate::fluid::tsat(0.1e6), 1e-8, SRC));
        out.push(row(53, "IAPWS-IF97 saturation at 1 MPa", "Saturation temperature", "temp", 0.453035632E+03, crate::fluid::tsat(1e6), 1e-8, SRC));
        out.push(row(53, "IAPWS-IF97 saturation at 10 MPa", "Saturation temperature", "temp", 0.584149488E+03, crate::fluid::tsat(10e6), 1e-8, SRC));
        out.push(row(53, "IAPWS 2008 viscosity at 298.15 K, 998 kg/m³", "Dynamic viscosity", "visc", 889.735100e-6, crate::fluid::viscosity(298.15, 998.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 298.15 K, 1200 kg/m³", "Dynamic viscosity", "visc", 1437.649467e-6, crate::fluid::viscosity(298.15, 1200.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 373.15 K, 1000 kg/m³", "Dynamic viscosity", "visc", 307.883622e-6, crate::fluid::viscosity(373.15, 1000.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 433.15 K, 1 kg/m³", "Dynamic viscosity", "visc", 14.538324e-6, crate::fluid::viscosity(433.15, 1.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 433.15 K, 1000 kg/m³", "Dynamic viscosity", "visc", 217.685358e-6, crate::fluid::viscosity(433.15, 1000.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 873.15 K, 1 kg/m³", "Dynamic viscosity", "visc", 32.619287e-6, crate::fluid::viscosity(873.15, 1.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 873.15 K, 100 kg/m³", "Dynamic viscosity", "visc", 35.802262e-6, crate::fluid::viscosity(873.15, 100.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 873.15 K, 600 kg/m³", "Dynamic viscosity", "visc", 77.430195e-6, crate::fluid::viscosity(873.15, 600.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 1173.15 K, 1 kg/m³", "Dynamic viscosity", "visc", 44.217245e-6, crate::fluid::viscosity(1173.15, 1.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 1173.15 K, 100 kg/m³", "Dynamic viscosity", "visc", 47.640433e-6, crate::fluid::viscosity(1173.15, 100.0), 5e-8, VSRC));
        out.push(row(53, "IAPWS 2008 viscosity at 1173.15 K, 400 kg/m³", "Dynamic viscosity", "visc", 64.154608e-6, crate::fluid::viscosity(1173.15, 400.0), 5e-8, VSRC));
    }
    // 12. A one-way rest under a cantilever's tip: 3 m of 6" Sch 40 anchored at 10, the rest at 60,
    //     10 kN at the tip. Pushed up, the pipe lifts off and the tip moves as a free cantilever;
    //     pushed down, the rest carries the whole load and the tip stays put.
    {
        let tip = |p: f64| {
            let mut d = table("One-way rest", &[(10, 20, 0.6, 0.0, 0.0), (20, 30, 0.6, 0.0, 0.0), (30, 40, 0.6, 0.0, 0.0), (40, 50, 0.6, 0.0, 0.0), (50, 60, 0.6, 0.0, 0.0)]);
            let mut s = d.m.settings.clone();
            s.g = 0.0;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            anchor(&mut d, 10);
            add(&mut d, Item::Support(Support { node: 60, kind: SupKind::Rest, one_way: true, ..Default::default() }));
            add(&mut d, Item::Load(Load { node: 60, f: [0.0, p, 0.0], m: [0.0; 3], ..Default::default() }));
            let h = hand(&d.m);
            (analyze(&d.m).unwrap(), h)
        };
        let (r, h) = tip(10e3);
        let free = 10e3 * 27.0 / (3.0 * h.e * h.i) + 10e3 * 3.0 / (crate::elements::KAPPA * h.g * h.a);
        let name = "A one-way rest under a cantilever's tip";
        out.push(row(12, name, "Pushed up: tip lifts as a free cantilever", "disp", free, disp(&r, "OPE1", 60)[1], TOL, "Beam theory: PL³/3EI + PL/κGA, rest open"));
        out.push(row(12, name, "Pushed up: rest load", "force", 0.0, reaction(&r, "OPE1", 60)[1], 1e-9, "The rest cannot pull"));
        let (r, _) = tip(-10e3);
        out.push(row(12, name, "Pushed down: rest load", "force", 10e3, reaction(&r, "OPE1", 60)[1], TOL, "Statics: the rest carries P"));
    }
    // 13. A gap closing: the same cantilever with a Z restraint at the tip that has a 5 mm gap on each
    //     side, and 10 kN along Z. The free tip would move P c (c = L³/3EI + L/κGA, about 38 mm), so
    //     the gap closes: the tip stops at 5 mm and the restraint takes P − g / c.
    {
        let mut d = table("Gap", &[(10, 20, 0.6, 0.0, 0.0), (20, 30, 0.6, 0.0, 0.0), (30, 40, 0.6, 0.0, 0.0), (40, 50, 0.6, 0.0, 0.0), (50, 60, 0.6, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Support(Support { node: 60, kind: SupKind::Restraint { dir: [0.0, 0.0, 1.0] }, gap: 0.005, ..Default::default() }));
        add(&mut d, Item::Load(Load { node: 60, f: [0.0, 0.0, 10e3], m: [0.0; 3], ..Default::default() }));
        let h = hand(&d.m);
        let c = 27.0 / (3.0 * h.e * h.i) + 3.0 / (crate::elements::KAPPA * h.g * h.a);
        let r = analyze(&d.m).unwrap();
        let name = "A gap closing at a cantilever's tip";
        out.push(row(13, name, "Tip movement (the gap)", "disp", 0.005, disp(&r, "OPE1", 60)[2], TOL, "The gap: 5 mm"));
        out.push(row(13, name, "Restraint load", "force", -(10e3 - 0.005 / c), reaction(&r, "OPE1", 60)[2], TOL, "Beam theory: P − g / c, c = L³/3EI + L/κGA"));
    }
    // 14. Friction at a rest: 6 m of 6" Sch 40 along X, anchored at 10, a one-way rest with μ = 0.3
    //     at 20 carrying a load P straight down, heated to 200 °C, no weight. The rest carries P, so
    //     friction can hold at most μ P. With P = 10 kN the pipe slides: the rest pushes back μ P and
    //     the end moves ε L − μ P L / EA. With P = 10 MN the pipe sticks: it does not move, and the
    //     rest holds back E A ε (less than μ P).
    {
        let build = |p: f64| {
            let mut d = table("Friction", &[(10, 20, 6.0, 0.0, 0.0)]);
            let mut s = d.m.settings.clone();
            s.g = 0.0;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            let mut c = d.m.conds[0].clone();
            c.t[0] = K0 + 200.0;
            d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
            anchor(&mut d, 10);
            add(&mut d, Item::Support(Support { node: 20, kind: SupKind::Rest, one_way: true, mu: 0.3, ..Default::default() }));
            add(&mut d, Item::Load(Load { node: 20, f: [0.0, -p, 0.0], m: [0.0; 3], ..Default::default() }));
            let h = hand(&d.m);
            (analyze(&d.m).unwrap(), h)
        };
        let name = "Friction at a rest, heated";
        let (r, h) = build(10e3);
        out.push(row(14, name, "Sliding: friction force (μ P)", "force", -0.3 * 10e3, reaction(&r, "OPE1", 20)[0], TOL, "Coulomb friction: μ N, N = P by statics"));
        out.push(row(14, name, "Sliding: end movement", "disp", STRAIN_200 * 6.0 - 0.3 * 10e3 * 6.0 / (h.e * h.a), disp(&r, "OPE1", 20)[0], TOL, "Hooke's law: ε L − μ P L / EA"));
        let (r, h) = build(10e6);
        out.push(row(14, name, "Sticking: friction force (E A ε < μ P)", "force", -h.e * h.a * STRAIN_200, reaction(&r, "OPE1", 20)[0], TOL, "Hooke's law: E A ε"));
        out.push(row(14, name, "Sticking: end movement", "disp", 0.0, disp(&r, "OPE1", 20)[0], 1e-12, "The rest holds the pipe"));
    }
    // 15–17. Occasional loads on a cantilever: 3 m of 6" Sch 40 along X in 5 elements, anchored at 10.
    {
        let cant = |wind: f64, seis: [f64; 3], g: f64| {
            let mut d = table("Occasional", &[(10, 20, 0.6, 0.0, 0.0), (20, 30, 0.6, 0.0, 0.0), (30, 40, 0.6, 0.0, 0.0), (40, 50, 0.6, 0.0, 0.0), (50, 60, 0.6, 0.0, 0.0)]);
            let mut s = d.m.settings.clone();
            s.g = g;
            s.wind_q = wind;
            s.wind_cd = 0.7;
            s.wind_dir = [0.0, 0.0, 1.0];
            s.seis = seis;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            anchor(&mut d, 10);
            let h = hand(&d.m);
            (analyze(&d.m).unwrap(), h, d.m)
        };
        // 15. Wind of 1 kPa along Z with Cd = 0.7: q = 1000 × 0.7 × 0.168275 = 117.79 N/m across the pipe.
        let (r, h, m) = cant(1000.0, [0.0; 3], 0.0);
        let q = 1000.0 * 0.7 * m.pipes[0].od;
        let name = "Wind on a cantilever";
        out.push(row(15, name, "Tip deflection (OCC WIN)", "disp", q * 81.0 / (8.0 * h.e * h.i) + q * 9.0 / (2.0 * crate::elements::KAPPA * h.g * h.a), disp(&r, "OCC WIN", 60)[2], TOL, "Beam theory: qL⁴/8EI + qL²/2κGA, q = p Cd D"));
        out.push(row(15, name, "Root moment (OCC WIN)", "moment", q * 9.0 / 2.0, reaction(&r, "OCC WIN", 10)[4], TOL, "Statics: qL²/2"));
        // 16. Static seismic of 0.3 g along Z: q = 0.3 w, w the pipe's weight per metre.
        let (r, h, m) = cant(0.0, [0.0, 0.0, 0.3], 9.806_65);
        let w = m.materials[0].rho * h.a * 9.806_65;
        let name = "Static seismic on a cantilever";
        out.push(row(16, name, "Root force (OCC SEIS)", "force", -0.3 * w * 3.0, reaction(&r, "OCC SEIS", 10)[2], TOL, "Statics: 0.3 w L"));
        out.push(row(16, name, "Root moment (OCC SEIS)", "moment", 0.3 * w * 9.0 / 2.0, reaction(&r, "OCC SEIS", 10)[4], TOL, "Statics: 0.3 w L²/2"));
        // 17. The occasional stress at the root: the sustained w L²/2Z plus the seismic 0.3 w L²/2Z
        //     (straight pipe, no pressure: i = 1).
        let z = crate::code::z(m.pipes[0].od, m.pipes[0].wall);
        let pt = r.geom.node_point[&10];
        let s = case(&r, "OCC SEIS").stresses.iter().find(|x| x.point == pt).map_or(f64::NAN, |x| x.stress);
        out.push(row(17, "Occasional stress at the root of the cantilever", "Sustained plus seismic stress", "stress", 1.3 * w * 9.0 / (2.0 * z), s, TOL, "Para. 302.3.6: SL + S_occ, beam theory M/Z"));
    }
    // 18. A spring hanger: anchored at 10, a 4 m riser to 20, 6 m along X to 30 with a hanger at 30
    //     carrying 20 kN (no weight), heated to 200 °C. Held rigidly, the hanger carries the load:
    //     H = 20 kN. Carrying H, the line is free to grow from its one anchor: 30 rises with the
    //     riser, Δ = 4 m × ε. The generic table's first fit: A-10 and A-11 fail (range, variation),
    //     B-10 (12 820–23 070 N over 50 mm: k = 205 000 N/m) fits, so C = H + k Δ. In operation the
    //     spring carries C − k Δ = H again.
    {
        let mut d = table("Hanger", &[(10, 20, 0.0, 4.0, 0.0), (20, 30, 6.0, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let mut c = d.m.conds[0].clone();
        c.t[0] = K0 + 200.0;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Support(Support { node: 30, kind: SupKind::Hanger { k: 0.0, cold: 0.0 }, ..Default::default() }));
        add(&mut d, Item::Load(Load { node: 30, f: [0.0, -20e3, 0.0], m: [0.0; 3], ..Default::default() }));
        let r = analyze(&d.m).unwrap();
        let h = &r.hangers[0];
        let (k, travel) = (205_000.0, 4.0 * STRAIN_200);
        let name = "A spring hanger on a heated riser and run";
        out.push(row(18, name, "Hot load H", "force", 20e3, h.hot, TOL, "Statics: the load at the held hanger"));
        out.push(row(18, name, "Travel Δ", "disp", travel, h.travel, TOL, "Free thermal growth of the 4 m riser"));
        out.push(row(18, name, "Spring rate chosen (B-10)", "tstiff", k, h.k, 0.0, "The table's first size that fits"));
        out.push(row(18, name, "Cold load C = H + k Δ", "force", 20e3 + k * travel, h.cold, TOL, "Hooke's law"));
        out.push(row(18, name, "Hanger load in operation (OPE1)", "force", 20e3, reaction(&r, "OPE1", 30)[1], TOL, "C − k Δ = H"));
    }
    // 19. A steam turbine with two 6" nozzles: the exhaust at node 10 (the origin) with 2 m of pipe
    //     along X carrying 1000 lb down at its end, and an inlet at node 30, 5 m along X, with 1 m of
    //     pipe along Z carrying 500 lb along X; no weight. By statics the exhaust carries F = 1000 lb
    //     and M = 2 m × 1000 lb, the inlet 500 lb and 1 m × 500 lb; resolved at the exhaust the inlet's
    //     force passes through it (it lies along the line between them), so Fc = (500, −1000, 0) lb and
    //     Mc = (0, 1 m × 500 lb, −2 m × 1000 lb). Dc = √(6² + 6²) = 8.485 in (under 9).
    {
        use crate::equip::{EquipKind, Equipment, FT_LBF, LBF};
        let mut d = table("Turbine", &[(10, 20, 2.0, 0.0, 0.0), (30, 40, 0.0, 0.0, 1.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        d.apply(Op::SetStart { num: 30, p: [5.0, 0.0, 0.0] }).unwrap();
        anchor(&mut d, 10);
        anchor(&mut d, 30);
        let z1 = d.apply(Op::Add { item: Item::Nozzle(crate::model::Nozzle { node: 10, name: "Exhaust".into(), ..Default::default() }), after: None }).unwrap()[0];
        let z2 = d.apply(Op::Add { item: Item::Nozzle(crate::model::Nozzle { node: 30, name: "Inlet".into(), ..Default::default() }), after: None }).unwrap()[0];
        add(&mut d, Item::Load(Load { node: 20, f: [0.0, -1000.0 * LBF, 0.0], m: [0.0; 3], ..Default::default() }));
        add(&mut d, Item::Load(Load { node: 40, f: [500.0 * LBF, 0.0, 0.0], m: [0.0; 3], ..Default::default() }));
        d.apply(Op::SetEquipment { list: vec![Equipment { name: "T-301".into(), kind: EquipKind::Turbine, nozzles: vec![z1, z2], reference: z1, ..Default::default() }] }).unwrap();
        let r = analyze(&d.m).unwrap();
        let eq = &case(&r, "OPE1").equipment[0];
        let row_of = |w: &str| eq.rows.iter().find(|x| x.what.starts_with(w)).map_or(f64::NAN, |x| x.value);
        let m1 = 2.0 * 1000.0 * LBF / FT_LBF;
        let mc = ((500.0 * LBF).powi(2) + (2.0 * 1000.0 * LBF).powi(2)).sqrt() / FT_LBF;
        let fc = (500.0f64 * 500.0 + 1000.0 * 1000.0).sqrt();
        let name = "A steam turbine's nozzle criteria";
        let src = "Statics, and the turbine criteria as published equations";
        out.push(row(19, name, "Exhaust: 3F + M (lb, ft·lb)", "ratio", 3.0 * 1000.0 + m1, row_of("Exhaust"), TOL, src));
        out.push(row(19, name, "All nozzles at the exhaust: 2Fc + Mc", "ratio", 2.0 * fc + mc, row_of("All nozzles at"), TOL, src));
        out.push(row(19, name, "All nozzles: Fy (lb)", "ratio", 1000.0, row_of("All nozzles: Fy"), TOL, src));
        let allow = eq.rows.iter().find(|x| x.what.starts_with("All nozzles at")).map_or(f64::NAN, |x| x.allow);
        out.push(row(19, name, "Combined allowable 250·Dc", "ratio", 250.0 * 72.0f64.sqrt(), allow, TOL, "Dc = √(6² + 6²) in"));
    }
    // 20. A flange pair's leakage check: anchored at 10, 1 m of 6" Sch 40 to 20, a flange pair 20–21
    //     of 0.2 m, then 2 m to 30 carrying 5 kN down and 8 kN pulling along X; 10 bar; no weight. By
    //     statics the flange at 20 carries M = 5 kN × 2.2 m and F = 8 kN, so with G = 0.2 m
    //     P_eq = 16 M / (π G³) + 4 F / (π G²), and the ratio to a 50 bar rating is (10 bar + P_eq) / 50 bar.
    {
        let mut d = table("Flange", &[(10, 20, 1.0, 0.0, 0.0), (20, 21, 0.2, 0.0, 0.0), (21, 30, 2.0, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let mut c = d.m.conds[0].clone();
        c.p[0] = 1e6;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        let mut e = d.m.elements[1].clone();
        e.comp = Comp::Rigid { rigid: crate::model::RigidKind::Flange, mass: 0.0 };
        let fid = e.id;
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Load(Load { node: 30, f: [8e3, -5e3, 0.0], m: [0.0; 3], ..Default::default() }));
        d.apply(Op::SetFlanges { list: vec![crate::flange::Flange { element: fid, gasket: 0.2, rating: 5e6 }] }).unwrap();
        let r = analyze(&d.m).unwrap();
        let fc = &case(&r, "OPE1").flanges[0];
        let pi = std::f64::consts::PI;
        let peq = 16.0 * 5e3 * 2.2 / (pi * 0.008) + 4.0 * 8e3 / (pi * 0.04);
        let name = "A flange pair's leakage (equivalent pressure)";
        let src = "Statics, and P_eq = 16M/πG³ + 4F/πG² (Kellogg, 1956)";
        out.push(row(20, name, "Equivalent pressure", "stress", peq, fc.equivalent, TOL, src));
        out.push(row(20, name, "Ratio to the rating", "ratio", (1e6 + peq) / 5e6, fc.ratio, TOL, src));
    }
    // 21. A relief valve's thrust: anchored at 10, 2 m of 6" Sch 40 along X to 20, then 1 m up to
    //     the open end 30; no weight. 10 kg/s of steam (k 1.3, M 18.015 kg/kmol) at 200 °C leaves
    //     upwards through the pipe's bore A. At sound speed V = √(2kRT/((k+1)M)) and the exit pressure
    //     P = (ṁ/A)√(2RT/(k(k+1)M)), so F = 2 × (ṁ V + (P − 101 325 Pa) A) with a dynamic load
    //     factor of 2 (the exit is choked: P is above the surroundings), pushing down at 30; by statics the anchor carries F and the moment F × 2 m.
    {
        let mut d = table("Relief", &[(10, 20, 2.0, 0.0, 0.0), (20, 30, 0.0, 1.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        let rv = crate::relief::Relief { name: "PSV-1".into(), node: 30, flow: 10.0, ..Default::default() };
        d.apply(Op::SetReliefs { list: vec![rv] }).unwrap();
        let r = analyze(&d.m).unwrap();
        let p = &d.m.pipes[0];
        let a = std::f64::consts::PI / 4.0 * (p.od - 2.0 * p.wall).powi(2);
        let (rr, t, k, mw) = (8_314.462_618, K0 + 200.0, 1.3, 18.015);
        let v = (2.0 * k * rr * t / ((k + 1.0) * mw)).sqrt();
        let pe = 10.0 / a * (2.0 * rr * t / (k * (k + 1.0) * mw)).sqrt();
        let f = 2.0 * (10.0 * v + (pe - 101_325.0) * a);
        let occ = case(&r, "OCC RV");
        let re = occ.reactions.iter().find(|x| x.node == 10).map_or([f64::NAN; 6], |x| x.f);
        let name = "A relief valve's thrust at an open end";
        let src = "Momentum and pressure thrust at a sonic exit (ideal gas), and statics";
        out.push(row(21, name, "Thrust with the load factor", "force", f, r.reliefs[0].thrust, TOL, src));
        out.push(row(21, name, "Anchor force (up)", "force", f, re[1], TOL, src));
        out.push(row(21, name, "Anchor moment", "moment", 2.0 * f, re[5].abs(), TOL, src));
    }
    // 22. A cantilever from a flexible nozzle: 2 m of 6" Sch 40 along X from a nozzle on a vertical
    //     vessel (anchored at 10), 10 kN down at 20, no weight. The moment P L turns the nozzle by
    //     P L / kθ (longitudinal bending), the shear moves it by P / ks, so the tip goes down by
    //     P L² / kθ + P / ks more than on a rigid anchor; the anchor's moment is P L by statics.
    {
        let (p, l, kt, ks) = (10e3, 2.0, 1e6, 1e7);
        let run = |flex: bool| {
            let mut d = table("Nozzle", &[(10, 20, l, 0.0, 0.0)]);
            let mut s = d.m.settings.clone();
            s.g = 0.0;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            anchor(&mut d, 10);
            let stiff = if flex { [0.0, ks, 0.0, kt, 0.0] } else { [0.0; 5] };
            add(&mut d, Item::Nozzle(crate::model::Nozzle { node: 10, name: "N1".into(), axis: [1.0, 0.0, 0.0], stiff, ..Default::default() }));
            add(&mut d, Item::Load(Load { node: 20, f: [0.0, -p, 0.0], m: [0.0; 3], ..Default::default() }));
            analyze(&d.m).unwrap()
        };
        let (rf, rr) = (run(true), run(false));
        let name = "A cantilever from a flexible nozzle";
        let src = "Beam theory with springs in series: P L²/kθ + P/ks, and statics";
        out.push(row(22, name, "Extra tip deflection", "disp", p * l * l / kt + p / ks, disp(&rr, "OPE1", 20)[1] - disp(&rf, "OPE1", 20)[1], TOL, src));
        out.push(row(22, name, "Nozzle rotation", "rot", p * l / kt, -disp(&rf, "OPE1", 10)[5], TOL, src));
        out.push(row(22, name, "Anchor moment", "moment", p * l, reaction(&rf, "OPE1", 10)[5], TOL, src));
        // 0.8.2: a spring (1e6 N/m along Y) at the nozzle's node too. The nozzle's load is the
        // wall's (the anchor's) share only: by statics its shear is P less the spring's load.
        let mut d = table("Nozzle", &[(10, 20, l, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Support(Support { node: 10, kind: SupKind::Spring { dir: [0.0, 1.0, 0.0], k: 1e6 }, ..Default::default() }));
        add(&mut d, Item::Nozzle(crate::model::Nozzle { node: 10, name: "N1".into(), axis: [1.0, 0.0, 0.0], stiff: [0.0, ks, 0.0, kt, 0.0], ..Default::default() }));
        add(&mut d, Item::Load(Load { node: 20, f: [0.0, -p, 0.0], m: [0.0; 3], ..Default::default() }));
        let rs = analyze(&d.m).unwrap();
        let spring = -1e6 * disp(&rs, "OPE1", 10)[1];
        let shear = case(&rs, "OPE1").nozzles.first().map_or(f64::NAN, |z| z.shear);
        out.push(row(22, name, "Nozzle shear with a spring at its node (P less the spring's load)", "force", p - spring, shear, TOL, "Statics: the spring carries the pipe, not the nozzle"));
    }
    // 23. An expansion joint 0.3 m long with the maker's rates ka 200 N/mm, k_lat 1000 N/mm,
    //     kθ 30 kN·m/rad. (a) Between two anchors, the far one moved 5 mm sideways: F = k_lat δ.
    //     (b) A cantilever joint with 100 N·m at its end turns by M / kθ. (c) 3 m of 6" Sch 40 each
    //     side between anchors at 10 bar, effective area 0.03 m², no weight: the thrust P A pushes
    //     the ends apart, the pipe (k1 = EA / 3 m) and the joint share it, so each anchor carries
    //     P A k1 / (k1 + 2 ka).
    {
        let bel = crate::model::Bellows { axial: 2e5, lateral: 1e6, angular: 3e4, torsion: 0.0, area: 0.03, tied: false, mass: 0.0, ..Default::default() };
        let setup = |rows: &[(u32, u32, f64, f64, f64)], at: u32| {
            let mut d = table("Bellows", rows);
            let mut s = d.m.settings.clone();
            s.g = 0.0;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            let mut e = d.m.elements.iter().find(|e| e.to == at).unwrap().clone();
            e.comp = Comp::Bellows(bel);
            d.apply(Op::Set { item: Item::Element(e) }).unwrap();
            d
        };
        let name = "An expansion joint's spring rates and pressure thrust";
        let src = "The maker's rates by definition, and statics with springs in series";
        let mut d = setup(&[(10, 20, 0.3, 0.0, 0.0)], 20);
        anchor(&mut d, 10);
        add(&mut d, Item::Support(Support { node: 20, kind: SupKind::Anchor, disp: { let mut d = [[0.0; 6]; crate::model::N_OPE]; d[0] = [0.0, 0.005, 0.0, 0.0, 0.0, 0.0]; d }, ..Default::default() }));
        let r = analyze(&d.m).unwrap();
        out.push(row(23, name, "Lateral force for a 5 mm offset", "force", 1e6 * 0.005, reaction(&r, "OPE1", 20)[1], TOL, src));
        let mut d = setup(&[(10, 20, 0.3, 0.0, 0.0)], 20);
        anchor(&mut d, 10);
        add(&mut d, Item::Load(Load { node: 20, f: [0.0; 3], m: [0.0, 0.0, 100.0], ..Default::default() }));
        let r = analyze(&d.m).unwrap();
        out.push(row(23, name, "Rotation under 100 N·m", "rot", 100.0 / 3e4, disp(&r, "OPE1", 20)[5], TOL, src));
        let mut d = setup(&[(10, 20, 3.0, 0.0, 0.0), (20, 21, 0.3, 0.0, 0.0), (21, 30, 3.0, 0.0, 0.0)], 21);
        let mut c = d.m.conds[0].clone();
        c.p[0] = 1e6;
        c.t = [d.m.settings.ambient; crate::model::N_OPE];
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        anchor(&mut d, 10);
        anchor(&mut d, 30);
        let r = analyze(&d.m).unwrap();
        let p = &d.m.pipes[0];
        let e = crate::library::interp(&d.m.materials[0].e, d.m.settings.ambient);
        let k1 = e * std::f64::consts::PI / 4.0 * (p.od.powi(2) - (p.od - 2.0 * p.wall).powi(2)) / 3.0;
        let pa = 1e6 * 0.03;
        out.push(row(23, name, "Anchor force from the pressure thrust", "force", pa * k1 / (k1 + 2.0 * 2e5), -reaction(&r, "SUS", 30)[0], TOL, src));
    }
    // 24. Wind that changes with height: a 10 m vertical cantilever of 6" Sch 40 in 1 m elements,
    //     anchored at the ground, wind along X from a profile rising from 0 at 0 m to 1 kPa at 10 m,
    //     Cd 0.7, no weight. The base shear is the area under the profile, 0.7 D × 5000 N/m, and the
    //     base moment its moment about the base, 0.7 D × 100 Pa/m × 10³/3 m³ (0.7.25: the reference
    //     was the sum of each element's average load times its mid-height, the same approximation
    //     the solver then made, 0.25 % low with ten elements and a quarter low with one). The same
    //     with the 10 m in one element. In both directions, the reversed case gives the same shear
    //     the other way.
    {
        let rows: Vec<(u32, u32, f64, f64, f64)> = (0..10).map(|i| (10 * (i + 1), 10 * (i + 2), 0.0, 1.0, 0.0)).collect();
        let mut d = table("Wind profile", &rows);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        s.wind_profile = vec![[0.0, 0.0], [10.0, 1000.0]];
        s.wind_cd = 0.7;
        s.wind_dir = [1.0, 0.0, 0.0];
        s.occ_both = true;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        let r = analyze(&d.m).unwrap();
        let cd_d = 0.7 * d.m.pipes[0].od;
        let shear = cd_d * 1000.0 * 10.0 / 2.0;
        let moment = cd_d * 100.0 * 1000.0 / 3.0;
        let name = "Wind that changes with height, both ways";
        let src = "Statics: the area under the profile and its moment about the base";
        out.push(row(24, name, "Base shear (OCC WIN)", "force", shear, -reaction(&r, "OCC WIN", 10)[0], TOL, src));
        out.push(row(24, name, "Base moment (OCC WIN)", "moment", moment, reaction(&r, "OCC WIN", 10)[5], TOL, src));
        out.push(row(24, name, "Base shear the other way (OCC −WIN)", "force", -shear, -reaction(&r, "OCC −WIN", 10)[0], TOL, src));
        let mut one = table("Wind profile, one element", &[(10, 20, 0.0, 10.0, 0.0)]);
        let st = d.m.settings.clone();
        one.apply(Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        anchor(&mut one, 10);
        let r1 = analyze(&one.m).unwrap();
        out.push(row(24, name, "Base moment with the 10 m in one element (OCC WIN)", "moment", moment, reaction(&r1, "OCC WIN", 10)[5], TOL, src));
    }
    // 25. The vessel example V-101 by hand: 1.8 m inside diameter, 16 bar, S 138 MPa, 3 mm corrosion.
    //     The shell (E 0.85) at the bottom tangent line carries 16 bar plus 850 kg/m³ × g × 1.8 m:
    //     t = P R / (S E − 0.6 P) with R = 903 mm; the bottom head (E 1) at its pole, 0.45 m lower:
    //     t = P D / (2 S E − 0.2 P) with D = 1806 mm. The MAWP at the top is the shell's
    //     S E t / (R + 0.6 t) with t = 13 mm, less its static head; the test pressure 1.3 × MAWP.
    {
        let m = crate::examples::get("separator").unwrap();
        let r = crate::vessel::check(&m.vessels[0]).unwrap();
        let g = 9.806_65;
        let (s, se) = (138e6, 138e6 * 0.85);
        let p_sh = 16e5 + 850.0 * g * 1.8;
        let t_sh = p_sh * 0.903 / (se - 0.6 * p_sh);
        let p_hd = 16e5 + 850.0 * g * 2.25;
        let t_hd = p_hd * 1.806 / (2.0 * s - 0.2 * p_hd);
        let mawp = se * 0.013 / (0.903 + 0.6 * 0.013) - 850.0 * g * 1.8;
        let name = "A vertical vessel's shell and heads (V-101)";
        let src = "Thin-shell membrane equations with the liquid's static head";
        out.push(row(25, name, "Shell thickness for pressure", "len", t_sh, r.parts[1].t_req, TOL, src));
        out.push(row(25, name, "Bottom head thickness for pressure", "len", t_hd, r.parts[0].t_req, TOL, src));
        out.push(row(25, name, "MAWP at the top (shell governs)", "press", mawp, r.mawp, TOL, src));
        out.push(row(25, name, "Hydrotest pressure", "press", 1.3 * mawp, r.test, TOL, src));
        let vol = std::f64::consts::PI * 0.9f64.powi(2) * 6.0 + 2.0 * std::f64::consts::PI * 1.8f64.powi(3) / 24.0;
        out.push(row(25, name, "Volume", "ratio", vol, r.volume, 2e-3, "π R² L + 2 × π D³ / 24"));
    }
    // 26. V-101's 8" Sch 80 inlet with a 380 × 16 mm pad, by area replacement: d = OD − 2 t + 2 c,
    //     tr the shell's need with E = 1 at its pressure, A = d tr; available A1 = max(d, 2 (t + tn))
    //     (t − tr), A2 = 5 (tn − trn) min(t, tn), A41 = A42 = 10² mm², A5 = (Dp − d − 2 tn) te; the
    //     neck's minimum max(trn + c, min(tr + c, 0.875 t_std + c)). tn = 0.875 × 12.7 − 3 mm.
    {
        let m = crate::examples::get("separator").unwrap();
        let r = crate::vessel::check(&m.vessels[0]).unwrap();
        let z = &r.nozzles[0];
        let g = 9.806_65;
        let p = 16e5 + 850.0 * g * 1.8;
        let (od, tw): (f64, f64) = (8.625 * 0.0254, 0.500 * 0.0254);
        let d = od - 2.0 * tw + 0.006;
        let tr = p * (0.9 + 0.003) / (138e6 - 0.6 * p);
        let (t, tn): (f64, f64) = (0.013, 0.875 * tw - 0.003);
        let trn = p * d / 2.0 / (138e6 - 0.6 * p);
        let avail = d.max(2.0 * (t + tn)) * (t - tr) + 5.0 * (tn - trn) * t.min(tn) + 2.0 * 0.01f64.powi(2) + (0.38 - d - 2.0 * tn) * 0.016;
        let std = 0.875 * 0.322 * 0.0254;
        let name = "A vessel nozzle's reinforcement (V-101, N1)";
        let src = "Area replacement within the reinforcement limits";
        out.push(row(26, name, "Area required d tr", "area", d * tr, z.a_req, TOL, src));
        out.push(row(26, name, "Area available", "area", avail, z.a_avail, TOL, src));
        out.push(row(26, name, "Neck's minimum thickness", "len", (trn + 0.003).max((tr + 0.003).min(std + 0.003)), z.t_neck_req, TOL, src));
    }
    // 27. D-201 on two 120° saddles by Zick's method, with the published table constants for 120°
    //     (K3 0.880, K6 0.0528, a quarter of it for A/R ≤ 0.5): Q the half weight full of water;
    //     mid-span moment M2 = Q L/4 [(1 + 2 (R² − H²)/L²)/(1 + 4H/3L) − 4A/L]; shear K3 Q/(R t);
    //     horn −Q/(4 t (b + 1.56 √(R t))) − 12 K6 Q R/(L t²) (here L = 9 m < 8R = 9.64 m).
    {
        let m = crate::examples::get("drum").unwrap();
        let r = crate::vessel::check(&m.vessels[0]).unwrap();
        let sd = r.saddles.as_ref().unwrap();
        let q = r.test_weight.max(r.operating) * 9.806_65 / 2.0;
        let t: f64 = 0.014 - 0.003;
        let rm = (2.4 + t) / 2.0 + 0.003;
        let (l, h, a) = (9.0, 0.6, 0.6);
        let m2 = q * l / 4.0 * ((1.0 + 2.0 * (rm * rm - h * h) / (l * l)) / (1.0 + 4.0 * h / (3.0 * l)) - 4.0 * a / l);
        assert!(l < 8.0 * rm);
        let horn = -q / (4.0 * t * (0.3 + 1.56 * (rm * t).sqrt())) - 12.0 * (0.0528 / 4.0) * q * rm / (l * t * t);
        let find = |w: &str| sd.rows.iter().find(|x| x.what.starts_with(w)).map_or(f64::NAN, |x| x.stress);
        let name = "A horizontal vessel on two saddles (D-201)";
        let src = "Zick's method (1951), the 120° table constants";
        out.push(row(27, name, "Mid-span moment M2", "moment", m2, sd.m2, TOL, "Statics of the vessel as a beam on two saddles"));
        out.push(row(27, name, "Tangential shear (stiffened by the head)", "stress", 0.880 * q / (rm * t), find("Tangential shear in the shell"), 2e-3, src));
        out.push(row(27, name, "Circumferential stress at the horn", "stress", horn, find("Circumferential at the saddle horn"), 2e-3, src));
    }
    // 28. V-101 on its skirt: 1 kPa wind × Cd 0.7 × 1.2 on the projected outline (the skirt and the
    //     shell at their outside diameter 1832 mm over 2.5 m + 6 m, the top head π a h / 2 + 2 t h,
    //     the bottom head inside the skirt); 0.15 g on the operating weight and the skirt's metal;
    //     the anchor bolts 4 M / (N BC) − W / N on their root area; the base ring l √(3 σ / S).
    {
        let m = crate::examples::get("separator").unwrap();
        let r = crate::vessel::check_in(&m.vessels[0], &m.settings).unwrap();
        let su = r.support.as_ref().unwrap();
        let g = 9.806_65;
        let pi = std::f64::consts::PI;
        let od = 1.8 + 2.0 * 0.016;
        let area = od * (2.5 + 6.0) + pi * 0.9 * 0.45 / 2.0 + 2.0 * 0.016 * 0.45;
        let skirt = pi * (od - 0.012) * 0.012 * 2.5 * 7850.0;
        let mo = su.moment_wind.max(su.moment_seis);
        let bolt = (4.0 * mo / (12.0 * 2.05) - r.empty * g / 12.0) / (pi / 4.0 * 0.0262f64.powi(2));
        let ring = (2.25 - od) / 2.0 * (3.0 * su.bearing / 138e6).sqrt();
        let name = "A vertical vessel on a skirt (V-101)";
        out.push(row(28, name, "Wind base shear", "force", 1000.0 * 0.7 * 1.2 * area, su.shear_wind, 1e-3, "Drag on the projected outline"));
        out.push(row(28, name, "Seismic base shear", "force", 0.15 * g * (r.operating + skirt), su.shear_seis, 1e-3, "Newton's second law: c m g"));
        out.push(row(28, name, "Anchor bolt stress", "stress", bolt, su.bolt_stress, TOL, "Statics: 4M/(N BC) − W/N over the root area"));
        out.push(row(28, name, "Base ring thickness", "len", ring, su.ring_t_req, TOL, "A cantilever strip: l √(3 σ / S)"));
    }
    // 29. V-101's manway cover, a bolted blind flange at 16 bar: gasket 584/540 mm, m 2, y 11 MPa,
    //     24 bolts of 599 mm² root area, bolt circle 686 mm, S 138 MPa (flange), 172 MPa (bolts).
    //     b = 2.52 √11 mm, G = 584 − 2b; Wm1 = π/4 G² P + 2b π G m P, Wm2 = π b G y; the cover's
    //     thickness in operation G √(0.3 P/S + 1.9 Wm1 hG/(S G³)) and at seating with
    //     W = (Am + Ab) Sa / 2 and no pressure.
    {
        let m = crate::examples::get("separator").unwrap();
        let r = crate::vessel::check_in(&m.vessels[0], &m.settings).unwrap();
        let f = &r.flanges[0];
        let pi = std::f64::consts::PI;
        let b = 2.52e-3 * 11f64.sqrt();
        let g = 0.584 - 2.0 * b;
        let p = 16e5;
        let wm1 = pi / 4.0 * g * g * p + 2.0 * b * pi * g * 2.0 * p;
        let wm2 = pi * b * g * 11e6;
        let am = (wm1 / 172e6).max(wm2 / 172e6);
        let w = (am + 24.0 * 599e-6) * 172e6 / 2.0;
        let hg = (0.686 - g) / 2.0;
        let name = "A bolted cover (V-101, M1)";
        let src = "The bolted flange method: gasket loads, bolt loads, a flat cover in bending";
        out.push(row(29, name, "Bolt load in operation Wm1", "force", wm1, f.wm1, TOL, src));
        out.push(row(29, name, "Cover thickness, operating", "len", g * (0.3 * p / 138e6 + 1.9 * wm1 * hg / (138e6 * g.powi(3))).sqrt(), f.op, TOL, src));
        out.push(row(29, name, "Cover thickness, gasket seating", "len", g * (1.9 * w * hg / (138e6 * g.powi(3))).sqrt(), f.seat, TOL, src));
    }
    // 30. V-101's two lifting lugs: the empty weight × 1.5 over 2 lugs at 30° from vertical,
    //     F = 1.5 W / 2 / cos 30°; across the hole F / ((2 r − d) t); at the base
    //     F cos φ / (w t) + 6 F sin φ h / (t w²) (30 × 250 mm lug, hole 120 mm up, r 75, d 55 mm).
    {
        let m = crate::examples::get("separator").unwrap();
        let r = crate::vessel::check_in(&m.vessels[0], &m.settings).unwrap();
        let f = 1.5 * r.empty * 9.806_65 / 2.0 / 30f64.to_radians().cos();
        let (fv, fh) = (f * 30f64.to_radians().cos(), f * 30f64.to_radians().sin());
        let find = |w: &str| r.lifting.iter().find(|x| x.what.starts_with(w)).map_or(f64::NAN, |x| x.value);
        let name = "A vessel's lifting lugs (V-101)";
        let src = "Statics of a plate lug";
        out.push(row(30, name, "Tension across the hole", "stress", f / ((0.15 - 0.055) * 0.03), find("Lug: tension"), TOL, src));
        out.push(row(30, name, "Tension and bending at the base", "stress", fv / (0.25 * 0.03) + 6.0 * fh * 0.12 / (0.03 * 0.0625), find("Lug: tension and bending"), TOL, src));
    }
    // 31. V-101's inlet line on N1: the piping analysis gives N1's loads in its own axes; the neck
    //     (8" Sch 80 at 87.5 % less 3 mm) carries P d/(4 tn) + |Fa|/A + √(Mb² + Mc²)/Z, combined
    //     with torsion Mt/(2Z) by the maximum shear stress, against 1.5 S.
    {
        let m = crate::examples::get("separator").unwrap();
        let r = analyze(&m).unwrap();
        let l = r.vessel_links.iter().find(|x| x.case == "OPE1").expect("N1 in OPE1");
        let pi = std::f64::consts::PI;
        let (od, t) = (8.625 * 0.0254, 0.5 * 0.0254);
        let tn = 0.875 * t - 0.003;
        let d = od - 2.0 * t + 0.006;
        let dm = d + tn;
        let (a, z) = (pi * dm * tn, pi * dm * dm * tn / 4.0);
        let q = l.local;
        let sl = 16e5 * d / (4.0 * tn) + q[0].abs() / a + (q[4] * q[4] + q[5] * q[5]).sqrt() / z;
        let st = q[3].abs() / (2.0 * z);
        out.push(row(31, "A vessel nozzle under its piping's loads (V-101, N1)", "Neck stress in OPE1", "stress", (sl * sl + 4.0 * st * st).sqrt(), l.stress, TOL, "Beam theory on the neck: pressure, axial force, bending and torsion"));
    }
    // 32. D-201 at full vacuum (1 bar outside) with rings every 3 m: the shell (2428 mm outside, 11 mm
    //     corroded) collapses elastically at 2.42 E (t/D)^2.5 / ((1 − ν²)^0.75 (L/D − 0.45 √(t/D))),
    //     the allowable a third of it; a ring needs I = 3 pe R³ Ls / (3 E).
    {
        let m = crate::examples::get("drum").unwrap();
        let r = crate::vessel::check(&m.vessels[0]).unwrap();
        let (e, d, t, l) = (195e9, 2.428, 0.011, 3.0);
        let td: f64 = t / d;
        let pc = 2.42 * e * td.powf(2.5) / (0.91f64.powf(0.75) * (l / d - 0.45 * td.sqrt()));
        let name = "A horizontal vessel under full vacuum (D-201)";
        let src = "Elastic collapse of a ring-stiffened tube (von Mises, short tube) and ring buckling 3EI/(R³ Ls)";
        out.push(row(32, name, "Allowable external pressure, shell", "press", pc / 3.0, r.external[1].allow, TOL, src));
        out.push(row(32, name, "Ring's moment of inertia needed", "ratio", 3.0 * 1e5 * (d / 2.0).powi(3) * 3.0 / (3.0 * e), r.rings.as_ref().unwrap().value, TOL, src));
    }
    // 33. Natural frequencies: 6" Sch 40 steel pipe, empty: a 3 m cantilever in 20
    //     elements and a 10 m fixed-fixed span in 40 (slender, so shear flexibility stays small). Beam theory: f1 = (λ² / 2π) √(E I / (m L⁴)),
    //     λ = 1.87510 (cantilever), 4.73004 (fixed-fixed), m the steel's mass per metre. The lumped
    //     masses and the pipe's shear flexibility keep the model within a few tenths of a per cent.
    {
        let build = |rows: usize, len: f64, fixed_far: bool| {
            let dl = len / rows as f64;
            let r: Vec<(u32, u32, f64, f64, f64)> = (0..rows as u32).map(|i| (10 * (i + 1), 10 * (i + 2), dl, 0.0, 0.0)).collect();
            let mut d = table("Modes", &r);
            let mut s = d.m.settings.clone();
            s.modes = 3;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            anchor(&mut d, 10);
            if fixed_far {
                anchor(&mut d, 10 * (rows as u32 + 1));
            }
            let h = hand(&d.m);
            let p = &d.m.pipes[0];
            let mass = d.m.materials[0].rho * std::f64::consts::PI / 4.0 * (p.od.powi(2) - (p.od - 2.0 * p.wall).powi(2));
            (analyze(&d.m).unwrap(), h, mass)
        };
        let f1 = |lam: f64, h: &Hand, m: f64, l: f64| lam * lam / (2.0 * std::f64::consts::PI) * (h.e * h.i / (m * l.powi(4))).sqrt();
        let name = "Natural frequencies of a pipe span";
        let src = "Beam theory: f1 = (λ²/2π) √(EI / m L⁴)";
        let (r, h, mass) = build(20, 3.0, false);
        out.push(row(33, name, "Cantilever, first frequency (Hz)", "ratio", f1(1.875_104, &h, mass, 3.0), r.modes[0].freq, 1e-2, src));
        let (r, h, mass) = build(40, 10.0, true);
        out.push(row(33, name, "Fixed-fixed span, first frequency (Hz)", "ratio", f1(4.730_041, &h, mass, 10.0), r.modes[0].freq, 1e-2, src));
    }
    // 34. Response spectrum on a cantilever: the 3 m 6" Sch 40 cantilever in 20 elements, held across
    //     at its tip in Z so its first mode bends in Y, one mode, a flat spectrum of 0.5 g in Y. The
    //     first mode of a uniform cantilever carries 0.6131 of its mass, so the base shear is
    //     0.6131 m L Sa.
    {
        let rows: Vec<(u32, u32, f64, f64, f64)> = (0..20u32).map(|i| (10 * (i + 1), 10 * (i + 2), 0.15, 0.0, 0.0)).collect();
        let mut d = table("Spectrum", &rows);
        let mut s = d.m.settings.clone();
        s.modes = 1;
        s.spectrum = vec![[0.1, 0.5], [100.0, 0.5]];
        s.rs_dir = [0.0, 1.0, 0.0];
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Support(Support { node: 210, kind: SupKind::Restraint { dir: [0.0, 0.0, 1.0] }, ..Default::default() }));
        let r = analyze(&d.m).unwrap();
        let p = &d.m.pipes[0];
        let m_len = d.m.materials[0].rho * std::f64::consts::PI / 4.0 * (p.od.powi(2) - (p.od - 2.0 * p.wall).powi(2));
        let spec = r.cases.iter().find(|c| c.name == "OCC SPEC").unwrap();
        let fy = spec.reactions.iter().find(|x| x.node == 10).map_or(f64::NAN, |x| x.f[1]);
        out.push(row(34, "A cantilever in a response spectrum", "Base shear, one mode (flat 0.5 g)", "force", 0.6131 * m_len * 3.0 * 0.5 * 9.806_65, fy, 1e-2, "The first mode of a uniform cantilever carries 0.6131 of its mass: V = 0.6131 m L Sa"));
    }
    // 35. Harmonic response of a heavy tip mass: a 3 m 6" Sch 40 cantilever in 30 elements carrying
    //     10 t on a 20 mm rigid end, driven by 1 kN sideways at its tip at half its natural frequency,
    //     5 % damping. As one degree of freedom: k from the pipe's bending and shear with the 20 mm
    //     arm, ω = √(k / M_eff) with the mass's two halves and 0.2357 of the pipe's,
    //     amplitude (F/k) / √((1 − r²)² + (2ζr)²), r = 0.5.
    {
        let mut rows: Vec<(u32, u32, f64, f64, f64)> = (0..30u32).map(|i| (10 * (i + 1), 10 * (i + 2), 0.1, 0.0, 0.0)).collect();
        rows.push((310, 320, 0.02, 0.0, 0.0));
        let mut d = table("Harmonic", &rows);
        let mut e = d.m.elements.iter().find(|e| e.to == 320).unwrap().clone();
        e.comp = Comp::Rigid { rigid: crate::model::RigidKind::Rigid, mass: 10_000.0 };
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        anchor(&mut d, 10);
        let h = hand(&d.m);
        let p = &d.m.pipes[0];
        let m_len = d.m.materials[0].rho * std::f64::consts::PI / 4.0 * (p.od.powi(2) - (p.od - 2.0 * p.wall).powi(2));
        let l: f64 = 3.0;
        // The force 20 mm beyond the pipe's end on the rigid arm: the pipe's end deflection and turn
        // under F and F a, carried out to the load; the 10 t is lumped half at each end of the arm.
        let (a, ei) = (0.02, h.e * h.i);
        let d30 = l.powi(3) / (3.0 * ei) + l / (crate::elements::KAPPA * h.g * h.a) + a * l * l / (2.0 * ei);
        let t30 = l * l / (2.0 * ei) + a * l / ei;
        let d32 = d30 + t30 * a;
        let k = 1.0 / d32;
        let m_eff = 5000.0 * (d30 / d32).powi(2) + 5000.0 + 0.2357 * m_len * l * (d30 / d32).powi(2);
        let w = (k / m_eff).sqrt();
        let f_drive = 0.5 * w / (2.0 * std::f64::consts::PI);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        s.modes = 6;
        s.damping = 0.05;
        s.harmonic = Some(crate::model::Harmonic { node: 320, f: [0.0, 1000.0, 0.0], m: [0.0; 3], freq: f_drive });
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let r = analyze(&d.m).unwrap();
        let hc = r.cases.iter().find(|c| c.name == "HARM").unwrap();
        let tip = hc.disp[r.geom.node_point[&320]][1];
        let amp = 1000.0 / k / ((1.0f64 - 0.25).powi(2) + (2.0 * 0.05 * 0.5f64).powi(2)).sqrt();
        out.push(row(35, "A heavy tip mass driven at half its natural frequency", "Tip amplitude", "disp", amp, tip, 1e-2, "One degree of freedom: (F/k) / √((1 − r²)² + (2ζr)²)"));
    }
    // 36. Cold spring: 6 m of 6" Sch 40 between two anchors, made 3 mm short and heated to 200 °C.
    //     Installed, the anchors pull it in by the cut: F = EA c / L in tension. Hot, the growth less
    //     the cut is held: F = EA (ε L − c) / L in compression.
    {
        let mut m = heated("Cold spring", &[(6.0, 0.0)], 200.0);
        m.elements[0].cold = 0.003;
        crate::cases::rebuild(&mut m);
        let h = hand(&m);
        let r = analyze(&m).unwrap();
        let name = "A straight pipe between anchors made 3 mm short";
        out.push(row(36, name, "Installed axial force (COLD)", "force", -h.e * h.a * 0.003 / 6.0, reaction(&r, "COLD", 10)[0], TOL, "Hooke's law: EA c / L"));
        out.push(row(36, name, "Hot axial force (OPE1)", "force", h.e * h.a * (STRAIN_200 * 6.0 - 0.003) / 6.0, reaction(&r, "OPE1", 10)[0], TOL, "Hooke's law: EA (ε L − c) / L"));
    }
    // 37. Power piping code: a 6" Sch 40 cantilever 3 m along X with a 1 m arm along Z, 10 kN down
    //     at the arm's end, 2 MPa inside, no corrosion allowance. At the root the moment is
    //     r × F = (P, 0, −3P): torsion P·1 m and bending 3P·1 m, so SL = P Do / 4t + √10 P / Z.
    {
        let rows: Vec<(u32, u32, f64, f64, f64)> = (0..5u32).map(|k| (10 * (k + 1), 10 * (k + 2), 0.6, 0.0, 0.0)).chain([(60, 70, 0.0, 0.0, 1.0)]).collect();
        let mut d = table("Power piping", &rows);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        s.code = crate::code::PipingCode::Power;
        s.occ_k = 1.2;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let mut p = d.m.pipes[0].clone();
        p.corrosion = 0.0;
        d.apply(Op::Set { item: Item::Pipe(p.clone()) }).unwrap();
        let mut c = d.m.conds[0].clone();
        c.p[0] = 2e6;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Load(Load { node: 70, f: [0.0, -10e3, 0.0], m: [0.0; 3], ..Default::default() }));
        let r = analyze(&d.m).unwrap();
        let pt = r.geom.node_point[&10];
        let sl = case(&r, "SUS").stresses.iter().filter(|x| x.point == pt).map(|x| x.stress).fold(0.0, f64::max);
        let want = 2e6 * p.od / (4.0 * p.wall) + 10e3 * 10f64.sqrt() / crate::code::z(p.od, p.wall);
        out.push(row(37, "Power piping code: sustained stress with torsion", "Sustained stress at the root", "stress", want, sl, TOL, "P Do / 4t + 0.75 i M / Z with M = √(Mb² + Mt²), 0.75 i held at 1"));
    }
    // 38. European piping standard: a heated L-bend at 10 MPa. The wall equation e = p Do / (2 f z + p),
    //     and with the alternative allowable the range limit at each point is fa + fh − σ1.
    {
        let mut m = heated("European", &[(4.0, 0.0), (0.0, 3.0)], 200.0);
        m.settings.code = crate::code::PipingCode::European;
        m.settings.liberal = true;
        m.settings.g = 9.806_65;
        m.conds[0].p[0] = 10e6;
        let r = analyze(&m).unwrap();
        let (p, mat) = (&m.pipes[0], &m.materials[0]);
        let f = crate::library::interp(&mat.allow, m.conds[0].t[0]);
        let fc = crate::library::interp(&mat.allow, m.settings.ambient);
        let w = r.walls.iter().find(|w| w.case == 1 && w.at == "pipe").unwrap();
        let name = "European piping standard: wall and range allowable";
        out.push(row(38, name, "Design thickness", "len", 10e6 * p.od / (2.0 * f * mat.quality * mat.weld + 10e6), w.t_design, TOL, "e = p Do / (2 f z + p)"));
        let pt = r.geom.node_point[&10];
        let s1 = case(&r, "SUS").stresses.iter().filter(|x| x.point == pt).map(|x| x.stress).fold(0.0, f64::max);
        let a = case(&r, "EXP1").stresses.iter().filter(|x| x.point == pt).map(|x| x.allow).fold(f64::INFINITY, f64::min);
        out.push(row(38, name, "Range allowable at the anchor, fa + fh − σ1", "stress", 1.25 * fc + 0.25 * f + f - s1, a, TOL, "σ1 + σ3 ≤ fh + fa, fa = U (1.25 fc + 0.25 fh), U = 1 to 7000 cycles"));
    }
    // 39. Buried pipe. (a) Sideways: 40 m of 6" Sch 40 in 0.25 m elements in soil with an elastic
    //     sideways stiffness k = 1 MN/m², 10 kN across at its free end, anchored 40 m away: Hetényi's
    //     beam on an elastic foundation, y0 = 2 P β / k, β = (k / 4EI)^¼. (b) Along: 100 m in 1 m
    //     elements heated to 200 °C, free at one end, anchored at the other, the soil's friction
    //     20 kN/m reached at 0.1 mm: the end moves F² / (2 EA f), F = EA ε (fully held beyond F / f).
    {
        let buried = |n: usize, dx: f64, ult: [f64; 4], y: [f64; 4]| {
            let rows: Vec<(u32, u32, f64, f64, f64)> = (0..n as u32).map(|k| (10 * (k + 1), 10 * (k + 2), dx, 0.0, 0.0)).collect();
            let mut d = table("Buried", &rows);
            let mut s = d.m.settings.clone();
            s.g = 0.0;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            let soil = crate::soil::Soil { id: 1, ult, y_axial: y[0], y_lateral: y[1], y_up: y[2], y_down: y[3], ..Default::default() };
            d.apply(Op::SetSoils { list: vec![soil] }).unwrap();
            for e in d.m.elements.clone() {
                d.apply(Op::Set { item: Item::Element(crate::model::Element { soil: 1, ..e }) }).unwrap();
            }
            anchor(&mut d, 10 * (n as u32 + 1));
            d
        };
        let mut d = buried(160, 0.25, [1e9, 4e4, 1e9, 1e9], [0.01, 0.04, 0.01, 0.01]);
        add(&mut d, Item::Load(Load { node: 10, f: [0.0, 0.0, 10e3], m: [0.0; 3], ..Default::default() }));
        let h = hand(&d.m);
        let r = analyze(&d.m).unwrap();
        let k = 4e4 / 0.04;
        let beta = (k / (4.0 * h.e * h.i)).powf(0.25);
        let name = "Buried pipe: beam on an elastic foundation, and soil friction";
        out.push(row(39, name, "Sideways movement at the loaded end", "disp", 2.0 * 10e3 * beta / k, disp(&r, "OPE1", 10)[2], 2e-2, "Hetényi: y0 = 2 P β / k (an Euler beam; shear and the springs at the nodes give the rest)"));
        let mut d = buried(100, 1.0, [2e4, 1e9, 1e9, 1e9], [1e-4, 0.01, 0.01, 0.01]);
        let mut c = d.m.conds[0].clone();
        c.t[0] = K0 + 200.0;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        let h = hand(&d.m);
        let r = analyze(&d.m).unwrap();
        let f = h.e * h.a * STRAIN_200;
        out.push(row(39, name, "Free end movement of a long heated pipe", "disp", -f * f / (2.0 * h.e * h.a * 2e4), disp(&r, "OPE1", 10)[0], 2e-2, "Statics with friction f per length: δ = F² / (2 EA f), F = EA ε"));
    }
    // 40. V-101 by the European vessel rules: the shell e = P Di / (2 f z − P) with Di = 1806 mm
    //     (corroded) at the bottom tangent line; MAWP at the top 2 f z e / (Di + e) with e = 13 mm,
    //     less the static head; the test pressure the larger of 1.25 Pd × ratio and 1.43 Pd.
    {
        let m = crate::examples::get("separator").unwrap();
        let mut v = m.vessels[0].clone();
        v.rules = crate::vessel::Rules::European;
        let r = crate::vessel::check(&v).unwrap();
        let g = 9.806_65;
        let fz = 138e6 * 0.85;
        let p_sh = 16e5 + 850.0 * g * 1.8;
        let mawp = 2.0 * fz * 0.013 / (1.806 + 0.013) - 850.0 * g * 1.8;
        let name = "A vertical vessel's shell by the European rules (V-101)";
        let src = "e = P Di / (2 f z − P); Pmax = 2 f z e / (Di + e)";
        out.push(row(40, name, "Shell thickness for pressure", "len", p_sh * 1.806 / (2.0 * fz - p_sh), r.parts[1].t_req, TOL, src));
        out.push(row(40, name, "MAWP at the top (shell governs)", "press", mawp, r.mawp, TOL, src));
        out.push(row(40, name, "Hydrostatic test pressure", "press", (1.25 * mawp).max(1.43 * mawp), r.test, TOL, "max(1.25 Pd f20/fd, 1.43 Pd)"));
    }
    // 41. Load combinations (0.7.6) on the Z-bend: each rule worked out by hand from the results of
    // the cases it combines, value by value; OPE1 − SUS as an expansion combination gives EXP1's
    // stresses exactly; 1.0 SUS checked as sustained gives SUS's; an algebraic combination balances.
    {
        use crate::model::{CaseKind, ComboPart, ComboRule, LoadCase, Recipe};
        let mut m = crate::examples::get("zbend").expect("zbend");
        let id = |m: &Model, n: &str| m.cases.iter().find(|c| c.name == n).expect("case").id;
        let (ope, sus, exp) = (id(&m, "OPE1"), id(&m, "SUS"), id(&m, "EXP1"));
        let mut next = m.next.max(m.max_id() + 1);
        for (name, kind, rule, parts) in [
            ("C-EXP", CaseKind::Exp, ComboRule::Algebraic, vec![(ope, 1.0), (sus, -1.0)]),
            ("C-SUS", CaseKind::Sus, ComboRule::Algebraic, vec![(sus, 1.0)]),
            ("C-2SUS", CaseKind::Ope, ComboRule::Algebraic, vec![(sus, 2.0)]),
            ("C-SCALAR", CaseKind::Ope, ComboRule::Scalar, vec![(sus, 1.0), (ope, -1.0)]),
            ("C-SRSS", CaseKind::Ope, ComboRule::Srss, vec![(ope, 1.0), (exp, 1.0)]),
            ("C-MAX", CaseKind::Ope, ComboRule::Max, vec![(sus, 1.0), (ope, -1.0)]),
            ("C-SIGNMAX", CaseKind::Ope, ComboRule::Signmax, vec![(sus, 1.0), (ope, 1.0), (exp, -2.0)]),
            ("C-SIGNMIN", CaseKind::Ope, ComboRule::Signmin, vec![(sus, 1.0), (ope, 1.0), (exp, -2.0)]),
            ("C-SRSS1", CaseKind::Exp, ComboRule::Srss, vec![(exp, 1.0)]),
            ("C-SCALAR1", CaseKind::Exp, ComboRule::Scalar, vec![(exp, 1.0)]),
        ] {
            m.cases.push(LoadCase { id: next, name: name.into(), kind, recipe: Recipe::Combo { rule, parts: parts.into_iter().map(|(case, factor)| ComboPart { case, factor }).collect() }, states: 0 });
            next += 1;
        }
        m.next = next;
        assert!(m.check().is_ok(), "{:?}", m.check());
        let r = analyze(&m).expect("combinations");
        let name = "Load combinations on the Z-bend";
        let worst = |c: &str| case(&r, c).stresses.iter().map(|s| s.stress).fold(0.0, f64::max);
        out.push(row(41, name, "OPE1 − SUS as an expansion range: worst stress", "stress", worst("EXP1"), worst("C-EXP"), 1e-9, "The range EXP1 = OPE1 − SUS, by its own recipe"));
        out.push(row(41, name, "1.0 × SUS checked as sustained: worst stress", "stress", worst("SUS"), worst("C-SUS"), 1e-9, "The sustained case SUS"));
        out.push(row(41, name, "2.0 × SUS: anchor A-10's vertical load", "force", 2.0 * reaction(&r, "SUS", 10)[1], reaction(&r, "C-2SUS", 10)[1], 1e-9, "2 × SUS's"));
        let (a, b, e) = (disp(&r, "SUS", 20), disp(&r, "OPE1", 20), disp(&r, "EXP1", 20));
        out.push(row(41, name, "Scalar sum of SUS and −OPE1: node 20's movement Y", "disp", a[1].abs() + b[1].abs(), disp(&r, "C-SCALAR", 20)[1], 1e-9, "The sizes added (with signs they cancel)"));
        out.push(row(41, name, "Square root of the sum of the squares of OPE1 and EXP1: node 20's movement X", "disp", (b[0] * b[0] + e[0] * e[0]).sqrt(), disp(&r, "C-SRSS", 20)[0], 1e-9, "√(OPE1² + EXP1²)"));
        let big = |x: f64, y: f64| if x.abs() >= y.abs() { x } else { y };
        out.push(row(41, name, "Largest in size, with its sign, of SUS and −OPE1: node 20's movement X", "disp", big(a[0], -b[0]), disp(&r, "C-MAX", 20)[0], 1e-9, "SUS or −OPE1, the larger in size"));
        out.push(row(41, name, "Largest value of SUS, OPE1 and −2 EXP1: node 20's movement X", "disp", a[0].max(b[0]).max(-2.0 * e[0]), disp(&r, "C-SIGNMAX", 20)[0], 1e-9, "max(SUS, OPE1, −2 EXP1)"));
        out.push(row(41, name, "Smallest value of SUS, OPE1 and −2 EXP1: node 20's movement X", "disp", a[0].min(b[0]).min(-2.0 * e[0]), disp(&r, "C-SIGNMIN", 20)[0], 1e-9, "min(SUS, OPE1, −2 EXP1)"));
        out.push(row(41, name, "An algebraic combination balances", "ratio", 0.0, case(&r, "C-2SUS").imbalance, 1e-9, "Statics: Σ reactions + Σ loads = 0"));
        // 0.7.19: a rule that drops signs combines the pipe's forces in its own axes, so one case alone
        // gives that case's stresses at every point, whichever way the pipe runs.
        let apart = |c: &str| case(&r, "EXP1").stresses.iter().zip(&case(&r, c).stresses).map(|(a, b)| (a.stress - b.stress).abs() / a.stress.max(1.0)).fold(0.0, f64::max);
        out.push(row(41, name, "SRSS of EXP1 alone: largest difference from EXP1's stress at any point", "ratio", 0.0, apart("C-SRSS1"), 1e-9, "√(EXP1²) = |EXP1|, in the pipe's own axes"));
        out.push(row(41, name, "Scalar sum of EXP1 alone: largest difference from EXP1's stress at any point", "ratio", 0.0, apart("C-SCALAR1"), 1e-9, "|EXP1|, in the pipe's own axes"));
    }
    // 42. Design support loads (0.7.7) on the steam line: each support's largest and smallest
    // loads are those of its load cases, listed here by hand (the operating cases with and without
    // the occasional loads, SUS, the hydrotest HYD (0.8.9: the example now has it) and the
    // combination SUS+WIN; not the ranges EXP1 and OCC …, nor the spectrum and harmonic cases), with
    // the case each comes from.
    {
        let m = crate::examples::get("steam").expect("steam");
        let r = analyze(&m).expect("steam");
        let name = "Design support loads on the steam line";
        let loads = ["OPE1", "SUS", "OPE1+WIN", "OPE1−WIN", "OPE1+SEIS", "OPE1−SEIS", "HYD", "SUS+WIN"];
        let names: Vec<&str> = r.design_cases.iter().map(|id| r.cases.iter().find(|c| c.id == *id).expect("case").name.as_str()).collect();
        out.push(row(42, name, "The load cases taken (the eight listed)", "ratio", 1.0, if names == loads { 1.0 } else { 0.0 }, 0.0, "OPE1, SUS, OPE1±WIN, OPE1±SEIS, HYD, SUS+WIN"));
        for (node, k, what, top) in [(20u32, 1usize, "Rest S-20: largest FY", true), (20, 1, "Rest S-20: smallest FY", false), (70, 0, "Anchor T-301 inlet: largest FX", true), (70, 0, "Anchor T-301 inlet: smallest FX", false), (70, 4, "Anchor T-301 inlet: smallest MY", false)] {
            let sup = m.supports.iter().find(|x| x.node == node && matches!(x.kind, SupKind::Rest | SupKind::Anchor)).expect("support").id;
            let sg = if top { 1.0 } else { -1.0 };
            let (mut best, mut at) = (f64::NEG_INFINITY, "");
            for c in loads {
                let f = sg * case(&r, c).reactions.iter().find(|x| x.support == sup).expect("reaction").f[k];
                if f > best {
                    (best, at) = (f, c);
                }
            }
            let d = r.design.iter().find(|x| x.support == sup).expect("design");
            let src = format!("{} over the eight cases: {at}", if top { "max" } else { "min" });
            let (val, cid) = if top { (d.max[k], d.max_case[k]) } else { (d.min[k], d.min_case[k]) };
            out.push(row(42, name, what, if k < 3 { "force" } else { "moment" }, sg * best, val, 1e-12, &src));
            let got = r.cases.iter().find(|c| c.id == cid).map_or("", |c| c.name.as_str());
            out.push(row(42, name, &format!("{what}: its case"), "ratio", 1.0, if got == at { 1.0 } else { 0.0 }, 0.0, &src));
        }
    }
    // 43. The sustained case with the operating support states (0.7.8): a riser 3 m up to a bend and
    // 8 m along to an anchor, a one-way rest at the middle of the run; at 250 °C the riser's growth
    // lifts the run off the rest. SUS-OPE1 (the rest as OPE1 left it, lifted off) must be the same
    // as the sustained case of the model without that rest, solved on its own.
    {
        let build = |rest: bool, sus_ope: bool| {
            let mut d = table("Lift-off", &[(10, 20, 0.0, 3.0, 0.0), (20, 25, 4.0, 0.0, 0.0), (25, 30, 4.0, 0.0, 0.0)]);
            let mut e = d.m.elements.iter().find(|e| e.to == 20).expect("bend").clone();
            e.comp = Comp::Bend { bend: BendKind::Long, r: 0.0 };
            d.apply(Op::Set { item: Item::Element(e) }).expect("bend");
            let mut c = d.m.conds[0].clone();
            c.t = [K0 + 21.0; crate::model::N_OPE];
            c.t[0] = K0 + 250.0;
            d.apply(Op::Set { item: Item::Cond(c) }).expect("hot");
            anchor(&mut d, 10);
            anchor(&mut d, 30);
            if rest {
                add(&mut d, Item::Support(Support { node: 25, kind: SupKind::Rest, one_way: true, ..Default::default() }));
            }
            let mut st = d.m.settings.clone();
            st.sus_ope = sus_ope;
            d.apply(Op::SetSettings { s: st, units: "SI".into() }).expect("settings");
            analyze(&d.m).expect("lift-off")
        };
        let (r, bare) = (build(true, true), build(false, false));
        let name = "The sustained case with the operating support states";
        let state = |c: &str| case(&r, c).contacts.first().map_or("", |x| x.state);
        out.push(row(43, name, "OPE1: the rest has lifted off", "ratio", 1.0, if state("OPE1") == "lifted off" { 1.0 } else { 0.0 }, 0.0, "The riser's growth lifts the run"));
        out.push(row(43, name, "SUS: the rest carries the pipe", "ratio", 1.0, if state("SUS") == "touching" { 1.0 } else { 0.0 }, 0.0, "Cold, it touches"));
        out.push(row(43, name, "SUS-OPE1: the rest stays off, carrying nothing", "force", 0.0, reaction(&r, "SUS-OPE1", 25)[1], 1e-9, "As OPE1 left it"));
        out.push(row(43, name, "SUS-OPE1: anchor 10's vertical load", "force", reaction(&bare, "SUS", 10)[1], reaction(&r, "SUS-OPE1", 10)[1], 1e-9, "The sustained case without the rest"));
        out.push(row(43, name, "SUS-OPE1: anchor 30's vertical load", "force", reaction(&bare, "SUS", 30)[1], reaction(&r, "SUS-OPE1", 30)[1], 1e-9, "The sustained case without the rest"));
        let worst = |r: &Results, c: &str| case(r, c).stresses.iter().map(|s| s.stress).fold(0.0, f64::max);
        out.push(row(43, name, "SUS-OPE1: worst sustained stress", "stress", worst(&bare, "SUS"), worst(&r, "SUS-OPE1"), 1e-9, "The sustained case without the rest"));
        out.push(row(43, name, "SUS-OPE1 balances", "ratio", 0.0, case(&r, "SUS-OPE1").imbalance, 1e-9, "Statics: Σ reactions + Σ loads = 0"));
    }
    // 44. Thermowells (0.7.9), against beam theory and the Strouhal relation: a straight hollow
    // well's natural frequency (the clamped-free beam, λ = 1.8751); with a sensor at the tip
    // (1 + cos λ cosh λ + μ λ (cos λ sinh λ − sin λ cosh λ) = 0, μ = M / m L); on a flexible
    // mounting (a rotational spring k at the root: the 3 × 3 determinant of the free end's
    // conditions and EI w″(0) = k w′(0)); wetted (the frequency falls by √(m / (m + Ca ρ π D²/4)));
    // the shedding frequency St V / B; the steady drag stress at the root (straight with a shielded
    // length s: M = q Cd D (L² − s²) / 2; tapered: M = q Cd (A L²/2 + (B − A) L²/3)); the cyclic lift
    // stress with its dynamic factor; and Lamé's hoop stress 2 P D² / (D² − d²).
    {
        use crate::thermowell::{check, natural_frequency_eb as natural_frequency, Thermowell, WellShape};
        let pi = std::f64::consts::PI;
        let name = "Thermowell: frequencies and stresses";
        let base = Thermowell { name: "TW".into(), shape: WellShape::Straight, length: 0.2, root: 0.025, tip: 0.025, bore: 0.0066, shield: 0.0, e: 186e9, rho_m: 8000.0, rho_f: 0.0, velocity: 10.0, visc: 1e-3, sensor: 0.0, mount_k: 0.0, ..Default::default() };
        let (l, d, bo) = (0.2f64, 0.025f64, 0.0066f64);
        let i = pi / 64.0 * (d.powi(4) - bo.powi(4));
        let mpl = 8000.0 * pi / 4.0 * (d * d - bo * bo);
        let f_of = |lam: f64| lam * lam / (2.0 * pi * l * l) * (186e9 * i / mpl).sqrt();
        // The first root of g on (0.05, 1.876] by bisection after a scan for the sign change.
        let root = |g: &dyn Fn(f64) -> f64| -> f64 {
            let (mut a, mut b) = (0.05, 0.05);
            while b < 1.876 && g(a).signum() == g(b + 0.01).signum() {
                b += 0.01;
                a = b;
            }
            let (mut lo, mut hi) = (a, b + 0.01);
            for _ in 0..200 {
                let mid = 0.5 * (lo + hi);
                if g(lo).signum() == g(mid).signum() { lo = mid } else { hi = mid }
            }
            0.5 * (lo + hi)
        };
        out.push(row(44, name, "Straight well, rigid mounting: natural frequency (simple bending)", "freq", f_of(1.875_104_068_711_96), natural_frequency(&base, 0.0), 1e-6, "Clamped-free beam: f = λ² / (2π L²) √(EI / m), λ = 1.8751"));
        let mu = 0.15 / (mpl * l);
        let lam = root(&|x: f64| 1.0 + x.cos() * x.cosh() + mu * x * (x.cos() * x.sinh() - x.sin() * x.cosh()));
        out.push(row(44, name, "With a 0.15 kg sensor at the tip", "freq", f_of(lam), natural_frequency(&Thermowell { sensor: 0.15, ..base.clone() }, 0.0), 1e-6, "1 + cos λ cosh λ + μ λ (cos λ sinh λ − sin λ cosh λ) = 0"));
        let kap = 2.0;
        let k = kap * 186e9 * i / l;
        let det = |x: f64| {
            let r = [[-2.0 * x / kap, -1.0, -1.0], [-x.cos() - x.cosh(), -x.sin(), x.sinh()], [x.sin() - x.sinh(), -x.cos(), x.cosh()]];
            r[0][0] * (r[1][1] * r[2][2] - r[1][2] * r[2][1]) - r[0][1] * (r[1][0] * r[2][2] - r[1][2] * r[2][0]) + r[0][2] * (r[1][0] * r[2][1] - r[1][1] * r[2][0])
        };
        out.push(row(44, name, "On a flexible mounting (k = 2 EI / L)", "freq", f_of(root(&det)), natural_frequency(&Thermowell { mount_k: k, ..base.clone() }, 0.0), 1e-6, "The free end's conditions with EI w″(0) = k w′(0): a 3 × 3 determinant"));
        let ma = 1000.0 * pi * d * d / 4.0;
        out.push(row(44, name, "Wetted by water (Ca 1)", "freq", f_of(1.875_104_068_711_96) * (mpl / (mpl + ma)).sqrt(), natural_frequency(&base, 1000.0), 1e-6, "f √(m / (m + Ca ρ π D²/4))"));
        let wet = Thermowell { rho_f: 1000.0, shield: 0.05, ..base.clone() };
        let c = check(&wet);
        out.push(row(44, name, "Vortex shedding frequency, 10 m/s on 25 mm", "freq", 0.22 * 10.0 / d, c.fs, 1e-12, "f_s = St V / B, St 0.22"));
        let q = 0.5 * 1000.0 * 100.0;
        let m_root = q * 1.4 * d * (l * l - 0.05 * 0.05) / 2.0;
        out.push(row(44, name, "Steady drag stress at the root, 50 mm shielded", "stress", m_root * d / 2.0 / i, c.steady_root, 1e-6, "M = q Cd D (L² − s²) / 2; σ = M c / I"));
        let r = c.fs / c.fn_;
        let f_amp = 1.0 / (1.0 - r * r).abs();
        out.push(row(44, name, "Cyclic lift stress with its dynamic factor", "stress", q * 1.0 * d * (l * l - 0.05 * 0.05) / 2.0 * d / 2.0 / i * f_amp, c.cyclic_lift, 1e-6, "Cl in place of Cd, times 1 / |1 − r²|"));
        let tap = Thermowell { shape: WellShape::Tapered, root: 0.032, tip: 0.022, rho_f: 1000.0, ..base.clone() };
        let ir = pi / 64.0 * (0.032f64.powi(4) - bo.powi(4));
        let mt = q * 1.4 * (0.032 * l * l / 2.0 + (0.022 - 0.032) * l * l / 3.0);
        out.push(row(44, name, "Tapered well: steady drag stress at the root", "stress", mt * 0.032 / 2.0 / ir, check(&tap).steady_root, 1e-6, "M = q Cd (A L²/2 + (B − A) L²/3)"));
        let p = 20e5;
        out.push(row(44, name, "Hoop stress from 20 bar outside", "stress", 2.0 * p * d * d / (d * d - bo * bo), check(&Thermowell { pressure: p, ..base.clone() }).hoop, 1e-12, "Lamé at the bore: 2 P D² / (D² − d²)"));
    }
    // 45. Up to nine operating cases (0.7.10): the L-bend of benchmark 3 with case 1 at 80 °C, case 4
    // at −20 °C, case 5 at 120 °C and case 9 at 200 °C. Each operating case's end force is the hand
    // flexibility method's for its own strain (the material's mean coefficient from 21 °C); with
    // four cases in use the cases are each one's range and the one between the hottest (9) and the
    // coldest (4), whose end force is the hand method's for the difference of their strains.
    {
        let mut m = heated("Nine cases", &[(4.0, 0.0), (0.0, 3.0)], 80.0);
        for (k, t) in [(3usize, -20.0), (4, 120.0), (8, 200.0)] {
            m.conds[0].t[k] = K0 + t;
        }
        crate::cases::rebuild(&mut m);
        let h = hand(&m);
        let r = analyze(&m).expect("nine cases");
        let name = "Up to nine operating cases on the L-bend";
        let frame = |st: f64| plane_frame(&[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0]], (h.e * h.a, crate::elements::KAPPA * h.g * h.a, h.e * h.i), st);
        let st = |t: f64| crate::solve::strain(&m.materials[0].alpha, K0 + t, m.settings.ambient);
        let src = "Flexibility (elastic centre) method by hand";
        out.push(row(45, name, "OPE9 at 200 °C: end force along X", "force", frame(STRAIN_200)[0], reaction(&r, "OPE9", 30)[0], TOL, src));
        out.push(row(45, name, "OPE5 at 120 °C: end force along X", "force", frame(st(120.0))[0], reaction(&r, "OPE5", 30)[0], TOL, src));
        out.push(row(45, name, "OPE4 at −20 °C: end moment", "moment", frame(st(-20.0))[2], reaction(&r, "OPE4", 30)[5], TOL, src));
        out.push(row(45, name, "EXP4–9, from the coldest to the hottest: end force along X", "force", frame(st(-20.0) - STRAIN_200)[0], reaction(&r, "EXP4–9", 30)[0], TOL, "The hand method for the difference of the two strains"));
        let exps: Vec<&str> = r.cases.iter().filter(|c| c.kind == crate::model::CaseKind::Exp).map(|c| c.name.as_str()).collect();
        // 0.7.25: every pair of operating cases (with four or more only the hottest and the coldest
        // were taken).
        let want = ["EXP1", "EXP4", "EXP5", "EXP9", "EXP1–4", "EXP1–5", "EXP1–9", "EXP4–5", "EXP4–9", "EXP5–9"];
        out.push(row(45, name, "The ranges: each case's own, and every pair of cases (10)", "ratio", 1.0, if exps == want { 1.0 } else { 0.0 }, 0.0, "Each case's own range, and the range between every two operating cases"));
    }
    // 46. A spring hanger over two operating cases (0.7.11): benchmark 18's riser and run with case
    // 2 at 100 °C. Its travel is the riser's free growth at 100 °C; the spring chosen must fit both
    // cases; in case 2 the spring, set to C = H + k Δ₁, pushes the line by k (Δ₁ − Δ₂) against the
    // frame's flexibility f at 30 (the run's bending 6³/3EI, the riser's turn 6²·4/EI, its shortening
    // 4/EA and the run's shear 6/κGA), so it carries L₂ = H + k (Δ₁ − Δ₂) / (1 + k f).
    {
        let mut d = table("Hanger, two cases", &[(10, 20, 0.0, 4.0, 0.0), (20, 30, 6.0, 0.0, 0.0)]);
        let mut st = d.m.settings.clone();
        st.g = 0.0;
        d.apply(Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        let mut c = d.m.conds[0].clone();
        c.t[0] = K0 + 200.0;
        c.t[1] = K0 + 100.0;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Support(Support { node: 30, kind: SupKind::Hanger { k: 0.0, cold: 0.0 }, ..Default::default() }));
        add(&mut d, Item::Load(Load { node: 30, f: [0.0, -20e3, 0.0], m: [0.0; 3], ..Default::default() }));
        let r = analyze(&d.m).unwrap();
        let h = &r.hangers[0];
        let hd = hand(&d.m);
        let e100 = crate::solve::strain(&d.m.materials[0].alpha, K0 + 100.0, d.m.settings.ambient);
        let (d1, d2) = (4.0 * STRAIN_200, 4.0 * e100);
        let f = 6.0f64.powi(3) / (3.0 * hd.e * hd.i) + 36.0 * 4.0 / (hd.e * hd.i) + 4.0 / (hd.e * hd.a) + 6.0 / (crate::elements::KAPPA * hd.g * hd.a);
        let name = "A spring hanger over two operating cases";
        out.push(row(46, name, "Travel in case 2 (100 °C)", "disp", d2, h.cases.get(1).map_or(f64::NAN, |x| x.travel), TOL, "Free thermal growth of the 4 m riser"));
        out.push(row(46, name, "Spring rate chosen, fitting both cases (B-10)", "tstiff", 205_000.0, h.k, 0.0, "The table's first size that fits every case"));
        let l2 = 20e3 + h.k * (d1 - d2) / (1.0 + h.k * f);
        out.push(row(46, name, "Hanger load in case 2 (OPE2)", "force", l2, reaction(&r, "OPE2", 30)[1], 1e-6, "H + k (Δ₁ − Δ₂) / (1 + k f)"));
        out.push(row(46, name, "Hanger load in case 1 (OPE1)", "force", 20e3, reaction(&r, "OPE1", 30)[1], TOL, "C − k Δ₁ = H"));
        out.push(row(46, name, "The governing case for the load variation", "ratio", 1.0, h.governs as f64, 0.0, "The larger travel: case 1"));
        // With 5 mm of cold spring in the riser the installed state is the riser pulled in: the travel
        // is measured from there, so it is the same free growth (from the unloaded shape it would be
        // 5 mm less).
        let mut e = d.m.elements.iter().find(|e| e.to == 20).expect("riser").clone();
        e.cold = 0.005;
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        let rc = analyze(&d.m).unwrap();
        out.push(row(46, name, "With a 5 mm cold spring in the riser: travel in case 1", "disp", d1, rc.hangers[0].travel, TOL, "From the installed state (the cold spring pulled in): the free growth"));
    }
    // 47. Metric sizes (0.7.12): a 3 m cantilever of DN 65 Sch 40 (76.1 mm outside, the 2-1/2"
    // schedule's 5.16 mm wall) with 2 kN at its tip, by beam theory on that section; a DN 150
    // long-radius bend's radius 1.5 × 6" = 228.6 mm (as the metric 3D elbow); and the .pcf export's
    // bore, the DN.
    {
        let mut d = table("DN 65", &[(10, 20, 1.0, 0.0, 0.0), (20, 30, 1.0, 0.0, 0.0), (30, 40, 1.0, 0.0, 0.0)]);
        let mut st = d.m.settings.clone();
        st.g = 0.0;
        d.apply(Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        let p = Pipe::std(d.m.pipes[0].id, "DN65", "40");
        d.apply(Op::Set { item: Item::Pipe(p) }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Load(Load { node: 40, f: [0.0, -2e3, 0.0], m: [0.0; 3], ..Default::default() }));
        let h = hand(&d.m);
        let r = analyze(&d.m).unwrap();
        let (od, t) = (0.0761f64, 0.203 * 0.0254);
        let pi = std::f64::consts::PI;
        let (i, a) = (pi / 64.0 * (od.powi(4) - (od - 2.0 * t).powi(4)), pi / 4.0 * (od * od - (od - 2.0 * t).powi(2)));
        let name = "Metric sizes: DN 65 and DN 150";
        out.push(row(47, name, "DN 65 Sch 40 cantilever: tip deflection under 2 kN", "disp", -(2e3 * 27.0 / (3.0 * h.e * i) + 2e3 * 3.0 / (crate::elements::KAPPA * h.g * a)), disp(&r, "OPE1", 40)[1], TOL, "Beam theory on 76.1 × 5.16 mm: PL³/3EI + PL/κGA"));
        let mut d2 = table("DN 150 bend", &[(10, 20, 2.0, 0.0, 0.0), (20, 30, 0.0, 0.0, 2.0)]);
        let p = Pipe::std(d2.m.pipes[0].id, "DN150", "40");
        d2.apply(Op::Set { item: Item::Pipe(p) }).unwrap();
        let mut e = d2.m.elements.iter().find(|e| e.to == 20).expect("bend").clone();
        e.comp = Comp::Bend { bend: BendKind::Long, r: 0.0 };
        d2.apply(Op::Set { item: Item::Element(e) }).unwrap();
        let rb = crate::geom::Geom::build(&d2.m).ok().and_then(|g| g.segs.iter().find_map(|s| match s.shape { crate::geom::Shape::Arc { r, .. } => Some(r), _ => None })).unwrap_or(f64::NAN);
        out.push(row(47, name, "DN 150 long-radius bend: radius", "len", 1.5 * 6.0 * 0.0254, rb, 1e-12, "1.5 × the inch size of DN 150 (6\")"));
        let pcf = crate::export::pcf(&d2.m).unwrap_or_default();
        out.push(row(47, name, "The .pcf file gives DN 150's bore as 150", "ratio", 1.0, if pcf.lines().any(|l| l.trim().starts_with("END-POINT") && l.trim().ends_with(" 150")) { 1.0 } else { 0.0 }, 0.0, "The DN is the bore of a metric line"));
    }
    // 48. Jacketed pipe (0.7.13): a 6 m cantilever of 4" Sch 40 (product 900 kg/m³, 150 °C,
    // 10 bar) in a 6" Sch 40 jacket (condensate 1000 kg/m³ in the annulus, 180 °C, 8 bar, 50 mm of
    // insulation at 130 kg/m³), both carbon steel. The two are joined at every node, so they grow
    // together by the stiffness-weighted strain ε = (Ac εc + Aj εj) / (Ac + Aj) (the same E), the
    // core pulled by Ac E (ε − εc) and the jacket pushed back as hard; the anchor carries the weight
    // of both pipes, the product in the core's bore, the condensate in the annulus and the
    // jacket's insulation; without weight the sustained stress is pressure alone: the core's
    // P di² / (Do² − di²), the jacket's on its annulus P (di² − dc²) / (Do² − di²).
    {
        let mut d = table("Jacketed", &[(10, 20, 2.0, 0.0, 0.0), (20, 30, 2.0, 0.0, 0.0), (30, 40, 2.0, 0.0, 0.0)]);
        let mut core = Pipe::std(d.m.pipes[0].id, "4", "40");
        core.fluid_rho = 900.0;
        d.apply(Op::Set { item: Item::Pipe(core.clone()) }).unwrap();
        let mut jp = Pipe::std(0, "6", "40");
        jp.fluid_rho = 1000.0;
        jp.ins_t = 0.05;
        jp.ins_rho = 130.0;
        add(&mut d, Item::Pipe(jp.clone()));
        let jp_id = d.m.pipes.last().unwrap().id;
        let amb = d.m.settings.ambient;
        let mut cc = d.m.conds[0].clone();
        cc.t = [amb; crate::model::N_OPE];
        cc.p = [0.0; crate::model::N_OPE];
        cc.t[0] = K0 + 150.0;
        cc.p[0] = 10e5;
        d.apply(Op::Set { item: Item::Cond(cc.clone()) }).unwrap();
        let mut jc = cc.clone();
        jc.id = 0;
        jc.name = "Steam jacket".into();
        jc.t[0] = K0 + 180.0;
        jc.p[0] = 8e5;
        add(&mut d, Item::Cond(jc.clone()));
        let jc_id = d.m.conds.last().unwrap().id;
        let mat = d.m.materials[0].id;
        d.apply(Op::SetJackets { list: vec![crate::model::Jacket { id: 1, name: "6\" jacket".into(), pipe: jp_id, material: mat, cond: jc_id }] }).unwrap();
        for e in d.m.elements.clone() {
            d.apply(Op::Set { item: Item::Element(crate::model::Element { jacket: 1, ..e }) }).unwrap();
        }
        anchor(&mut d, 10);
        let r = analyze(&d.m).unwrap();
        let m = &d.m;
        let pi = std::f64::consts::PI;
        let ring = |od: f64, t: f64| pi / 4.0 * (od * od - (od - 2.0 * t).powi(2));
        let (ac, aj) = (ring(core.od, core.wall), ring(jp.od, jp.wall));
        let alpha = &m.materials[0].alpha;
        let (ec, ej) = (crate::solve::strain(alpha, cc.t[0], amb), crate::solve::strain(alpha, jc.t[0], amb));
        let eps = (ac * ec + aj * ej) / (ac + aj);
        let e_mod = crate::library::interp(&m.materials[0].e, amb);
        let name = "Jacketed pipe: 4\" core in a 6\" jacket";
        out.push(row(48, name, "Free end's growth, operating", "disp", 6.0 * eps, disp(&r, "OPE1", 40)[0], TOL, "Core and jacket joined: 6 m × (Ac εc + Aj εj) / (Ac + Aj)"));
        let g = &r.geom;
        let seg = |jacket: bool| g.segs.iter().position(|s| s.jacket == jacket && s.b == g.node_point[&40]).expect("end segment");
        let f_core = case(&r, "OPE1").forces[seg(false)][1][0];
        out.push(row(48, name, "Axial force in the core, operating", "force", (ac * e_mod * (eps - ec)).abs(), f_core.abs(), TOL, "Ac E (ε − εc): the hotter jacket stretches the core"));
        let f_jacket = case(&r, "OPE1").forces[seg(true)][1][0];
        out.push(row(48, name, "Axial force in the jacket, operating", "force", (aj * e_mod * (eps - ej)).abs(), f_jacket.abs(), TOL, "Aj E (ε − εj), equal and opposite to the core's"));
        let rho_s = m.materials[0].rho;
        let (dic, dij) = (core.od - 2.0 * core.wall, jp.od - 2.0 * jp.wall);
        let d_ins = jp.od + 2.0 * jp.ins_t;
        let w = 9.806_65 * (rho_s * (ac + aj) + 900.0 * pi / 4.0 * dic * dic + 1000.0 * pi / 4.0 * (dij * dij - core.od * core.od) + 130.0 * pi / 4.0 * (d_ins * d_ins - jp.od * jp.od));
        out.push(row(48, name, "Anchor's vertical load, sustained", "force", 6.0 * w, reaction(&r, "SUS", 10)[1], TOL, "Both pipes, product in the core, condensate in the annulus, the jacket's insulation"));
        // Without weight, so pressure alone acts (with weight the two pass a moment between them at
        // the shared end: their weights are not in proportion to their stiffness).
        let mut st = d.m.settings.clone();
        st.g = 0.0;
        d.apply(Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        let r = analyze(&d.m).unwrap();
        let g = &r.geom;
        let at = |jacket: bool| case(&r, "SUS").stresses.iter().find(|x| x.point == g.node_point[&40] && g.segs[x.seg].jacket == jacket).map_or(f64::NAN, |x| x.stress);
        out.push(row(48, name, "Core's sustained stress, without weight", "stress", 10e5 * dic * dic / (core.od * core.od - dic * dic), at(false), TOL, "P di² / (Do² − di²)"));
        out.push(row(48, name, "Jacket's sustained stress, without weight", "stress", 8e5 * (dij * dij - core.od * core.od) / (jp.od * jp.od - dij * dij), at(true), TOL, "P (di² − dc²) / (Do² − di²): the pressure on the annulus"));
    }
    // 49. Missing mass and a spectrum for each direction (0.7.14): benchmark 34's cantilever (3 m
    // of 6" Sch 40 in 20 elements of h = 0.15 m, held across at its tip in Z), one mode, a common
    // flat spectrum of 0.2 g used in X and an own flat 0.5 g in Y. In Y the mode takes 0.6131 of
    // the mass m L and the missing mass the rest of the mass free to move, m (L − h/2) − 0.6131 m L,
    // at the rigid 0.5 g: V = 0.5 g √((0.6131 m L)² + (m (L − h/2) − 0.6131 m L)²). Along the pipe
    // the mode takes nothing, so the whole free mass m (L − h/2) at 0.2 g goes into the anchor;
    // without the correction the anchor gets none of it, and Y gives benchmark 34's 0.6131 m L at
    // its own 0.5 g, not the common 0.2 g.
    {
        let rows: Vec<(u32, u32, f64, f64, f64)> = (0..20u32).map(|i| (10 * (i + 1), 10 * (i + 2), 0.15, 0.0, 0.0)).collect();
        let mut d = table("Missing mass", &rows);
        let mut s = d.m.settings.clone();
        s.modes = 1;
        s.spectrum = vec![[0.1, 0.2], [100.0, 0.2]];
        s.dir_spectra[1] = vec![[0.1, 0.5], [100.0, 0.5]];
        s.rs_dir = [1.0, 1.0, 0.0];
        s.missing_mass = true;
        d.apply(Op::SetSettings { s: s.clone(), units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        add(&mut d, Item::Support(Support { node: 210, kind: SupKind::Restraint { dir: [0.0, 0.0, 1.0] }, ..Default::default() }));
        let r = analyze(&d.m).unwrap();
        let p = &d.m.pipes[0];
        let m_len = d.m.materials[0].rho * std::f64::consts::PI / 4.0 * (p.od.powi(2) - (p.od - 2.0 * p.wall).powi(2));
        let g0 = 9.806_65;
        let base = |r: &Results, k: usize| r.cases.iter().find(|c| c.name == "OCC SPEC").and_then(|c| c.reactions.iter().find(|x| x.node == 10)).map_or(f64::NAN, |x| x.f[k]);
        let name = "Response spectrum: missing mass, a spectrum per direction";
        let (m1, mf) = (0.6131 * m_len * 3.0, m_len * (3.0 - 0.075));
        out.push(row(49, name, "Base shear in Y with the missing mass (own 0.5 g)", "force", 0.5 * g0 * (m1 * m1 + (mf - m1).powi(2)).sqrt(), base(&r, 1), 1e-2, "The mode's 0.6131 m L and the rest of the free mass at the rigid acceleration, by SRSS"));
        out.push(row(49, name, "Anchor's axial load: the missing mass along the pipe (common 0.2 g)", "force", 0.2 * g0 * mf, base(&r, 0), TOL, "No mode along the pipe: the whole free mass m (L − h/2) at 0.2 g"));
        s.missing_mass = false;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let r = analyze(&d.m).unwrap();
        out.push(row(49, name, "Without the correction: base shear in Y (own 0.5 g)", "force", 0.5 * g0 * m1, base(&r, 1), 1e-2, "Benchmark 34 at the direction's own spectrum: 0.6131 m L Sa"));
        out.push(row(49, name, "Without the correction: anchor's axial load", "force", 0.0, base(&r, 0), 1e-9, "The mode leaves the mass along the pipe out"));
    }
    // 50. Hinged, gimbal and slip joints (0.7.16), no weight. A joint 0.4 m long held at one end
    //     (6" Sch 40), its angular rate kθ 30 kN·m/rad at the middle. (a) A hinged joint (pin up)
    //     under 1 kN·m about its pin turns by M / kθ; (b) about the other axis across it, it does not
    //     turn; (c) 1 kN across the pipe and the pin at the free end turns the pin by F (L/2) / kθ and
    //     moves the end by F (L/2)² / kθ. (d) A gimbal joint turns by M / kθ about either axis
    //     across it. (e) Between two anchors with 3 m of pipe each side at 10 bar, the hinges carry
    //     the pressure thrust: the anchors carry none. (f) A slip joint of effective area 0.03 m²
    //     there, sliding freely (its axial flexibility c_j = 0.3 / (10⁻⁶ EA) + 0.3 / (1000 EA)), lets
    //     the thrust P A reach the anchors less the little the joint takes: P A c_j / (c_j + 2 L / EA). (g) 6 m each side at 100 °C with no pressure: the pipe grows 12.3 m × the strain ε
    //     (the joint too), the slip joint closes and its packing's 5 kN friction resists it, with an
    //     axial rate of 10 kN/m: F = (12.3 ε + Ff c_j) / (12 / EA + c_j), c_j = 1 / ka + 0.3 / (1000
    //     EA); (h) the friction it reports, −Ff (resisting its closing); (i) its closing, −(12 ε −
    //     12 F / EA).
    {
        let name = "Hinged, gimbal and slip joints";
        let src = "The joint's rates at its pin or sleeve, statics, and springs in series";
        let joint = |kind: crate::model::JointKind, area: f64, axial: f64, friction: f64| Comp::Bellows(crate::model::Bellows { axial, lateral: 0.0, angular: 3e4, torsion: 0.0, area, tied: false, mass: 0.0, joint: kind, pin: [0.0; 3], friction });
        let setup = |rows: &[(u32, u32, f64, f64, f64)], at: u32, c: Comp| {
            let mut d = table("Joints", rows);
            let mut s = d.m.settings.clone();
            s.g = 0.0;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            let mut e = d.m.elements.iter().find(|e| e.to == at).unwrap().clone();
            e.comp = c;
            d.apply(Op::Set { item: Item::Element(e) }).unwrap();
            d
        };
        use crate::model::JointKind::{Gimbal, Hinged, Slip};
        let tip = |c: Comp, f: [f64; 3], mo: [f64; 3]| {
            let mut d = setup(&[(10, 20, 0.4, 0.0, 0.0)], 20, c);
            anchor(&mut d, 10);
            add(&mut d, Item::Load(Load { node: 20, f, m: mo, ..Default::default() }));
            analyze(&d.m).unwrap()
        };
        let r = tip(joint(Hinged, 0.0, 0.0, 0.0), [0.0; 3], [0.0, 1000.0, 0.0]);
        out.push(row(50, name, "Hinged: rotation about its pin under 1 kN·m", "rot", 1000.0 / 3e4, disp(&r, "OPE1", 20)[4], 1e-4, src));
        let r = tip(joint(Hinged, 0.0, 0.0, 0.0), [0.0; 3], [0.0, 0.0, 1000.0]);
        out.push(row(50, name, "Hinged: rotation across its pin under 1 kN·m (none)", "rot", 0.0, disp(&r, "OPE1", 20)[5], 1e-6, src));
        let r = tip(joint(Hinged, 0.0, 0.0, 0.0), [0.0, 0.0, 1000.0], [0.0; 3]);
        out.push(row(50, name, "Hinged: end movement under 1 kN at the free end", "len", 1000.0 * 0.2 * 0.2 / 3e4, disp(&r, "OPE1", 20)[2], 1e-4, src));
        let r = tip(joint(Gimbal, 0.0, 0.0, 0.0), [0.0; 3], [0.0, 0.0, 1000.0]);
        out.push(row(50, name, "Gimbal: rotation about Z under 1 kN·m", "rot", 1000.0 / 3e4, disp(&r, "OPE1", 20)[5], 1e-4, src));
        let r = tip(joint(Gimbal, 0.0, 0.0, 0.0), [0.0; 3], [0.0, 1000.0, 0.0]);
        out.push(row(50, name, "Gimbal: rotation about Y under 1 kN·m", "rot", 1000.0 / 3e4, disp(&r, "OPE1", 20)[4], 1e-4, src));
        let between = |c: Comp, len: f64, p: f64, t: f64| {
            let mut d = setup(&[(10, 20, len, 0.0, 0.0), (20, 21, 0.3, 0.0, 0.0), (21, 30, len, 0.0, 0.0)], 21, c);
            let mut cd = d.m.conds[0].clone();
            cd.p = [0.0; crate::model::N_OPE];
            cd.p[0] = p;
            cd.t = [d.m.settings.ambient; crate::model::N_OPE];
            if t > 0.0 {
                cd.t[0] = t;
            }
            d.apply(Op::Set { item: Item::Cond(cd) }).unwrap();
            anchor(&mut d, 10);
            anchor(&mut d, 30);
            let r = analyze(&d.m).unwrap();
            (d, r)
        };
        let (_, r) = between(joint(Hinged, 0.03, 0.0, 0.0), 3.0, 1e6, 0.0);
        out.push(row(50, name, "Hinged: anchor force from the pressure (the hinges carry it)", "force", 0.0, reaction(&r, "SUS", 30)[0], 1e-6, src));
        let (d, r) = between(joint(Slip, 0.03, 0.0, 0.0), 3.0, 1e6, 0.0);
        let pp = &d.m.pipes[0];
        let e = crate::library::interp(&d.m.materials[0].e, d.m.settings.ambient);
        let ea = e * std::f64::consts::PI / 4.0 * (pp.od.powi(2) - (pp.od - 2.0 * pp.wall).powi(2));
        let cj = 0.3 / (ea * 1e-6) + 0.3 / (ea * 1000.0);
        out.push(row(50, name, "Slip: anchor force from the pressure thrust", "force", 1e6 * 0.03 * cj / (cj + 6.0 / ea), -reaction(&r, "SUS", 30)[0], 1e-6, src));
        let t100 = K0 + 100.0;
        let (d, r) = between(joint(Slip, 0.0, 1e4, 5000.0), 6.0, 0.0, t100);
        let eps = crate::solve::strain(&d.m.materials[0].alpha, t100, d.m.settings.ambient);
        let cj = 1.0 / 1e4 + 0.3 / (1000.0 * ea);
        let f = (12.3 * eps + 5000.0 * cj) / (12.0 / ea + cj);
        out.push(row(50, name, "Slip: anchor force, 100 °C with 5 kN friction", "force", f, -reaction(&r, "OPE1", 30)[0], 1e-6, src));
        let jm = r.cases.iter().find(|c| c.name == "OPE1").and_then(|c| c.joints.first().cloned());
        out.push(row(50, name, "Slip: its friction, resisting its closing", "force", -5000.0, jm.as_ref().map_or(f64::NAN, |j| j.friction), 1e-9, src));
        out.push(row(50, name, "Slip: its closing", "len", -(12.0 * eps - 12.0 * f / ea), jm.as_ref().map_or(f64::NAN, |j| j.axial), 1e-6, src));
    }
    // 51. Thermowells, the full check (0.7.17). The Timoshenko beam (shear and rotary inertia)
    // against the beam's own differential equations integrated along the well (Runge–Kutta, the
    // free end's conditions by a shooting search): a short straight well and a tapered one. Then two
    // worked examples with their published answers: a tapered well in steam (the ASME PTC 19.3 TW
    // example problem) and a stepped well in hot water on a threaded mounting. The standard fits
    // the natural frequency with a correlation; the beam model finds it, so those rows have a few
    // per cent of tolerance, as do the cyclic stress and the in-line resonance velocity built on it
    // (the standard's velocity is an approximation of the root the engine solves for).
    {
        use crate::thermowell::{check, natural_frequency, shear_coef, FreqRule, Mount, Thermowell, WellShape};
        let pi = std::f64::consts::PI;
        let name = "Thermowell: shear, mounting and worked examples";
        // The Timoshenko equations: w' = ψ − V/(κGA), ψ' = M/EI, M' = V − ρI ω² ψ, V' = m ω² w;
        // clamped at the root, M = V = 0 at the tip.
        let shoot = |w: &Thermowell| -> f64 {
            let g = w.e / 2.6;
            let det = |om: f64| -> f64 {
                let n = 4000;
                let h = w.length / n as f64;
                let rhs = |x: f64, y: [f64; 4]| -> [f64; 4] {
                    let d = w.d_at(x);
                    let (a, i) = (pi / 4.0 * (d * d - w.bore * w.bore), pi / 64.0 * (d.powi(4) - w.bore.powi(4)));
                    [y[1] - y[3] / (shear_coef(d, w.bore) * g * a), y[2] / (w.e * i), y[3] - w.rho_m * i * om * om * y[1], w.rho_m * a * om * om * y[0]]
                };
                let run = |y0: [f64; 4]| {
                    let mut y = y0;
                    for k in 0..n {
                        let x = k as f64 * h;
                        let add = |y: [f64; 4], k: [f64; 4], f: f64| [y[0] + f * k[0], y[1] + f * k[1], y[2] + f * k[2], y[3] + f * k[3]];
                        let k1 = rhs(x, y);
                        let k2 = rhs(x + h / 2.0, add(y, k1, h / 2.0));
                        let k3 = rhs(x + h / 2.0, add(y, k2, h / 2.0));
                        let k4 = rhs(x + h, add(y, k3, h));
                        for j in 0..4 {
                            y[j] += h / 6.0 * (k1[j] + 2.0 * k2[j] + 2.0 * k3[j] + k4[j]);
                        }
                    }
                    y
                };
                let (a, b) = (run([0.0, 0.0, 1.0, 0.0]), run([0.0, 0.0, 0.0, 1.0]));
                a[2] * b[3] - a[3] * b[2]
            };
            let (mut lo, mut hi) = (1.0, 1.0);
            let f0 = det(lo);
            while det(hi).signum() == f0.signum() {
                lo = hi;
                hi *= 1.05;
            }
            for _ in 0..100 {
                let mid = 0.5 * (lo + hi);
                if det(mid).signum() == f0.signum() { lo = mid } else { hi = mid }
            }
            0.5 * (lo + hi) / (2.0 * pi)
        };
        let short = Thermowell { shape: WellShape::Straight, length: 0.08, root: 0.025, tip: 0.025, bore: 0.0066, rho_f: 0.0, ..Default::default() };
        out.push(row(51, name, "Short straight well (L/D 3.2): natural frequency with shear", "freq", shoot(&short), natural_frequency(&short, 0.0), 1e-5, "Timoshenko beam, integrated along the well"));
        let tap = Thermowell { shape: WellShape::Tapered, length: 0.1, root: 0.038, tip: 0.025, bore: 0.0066, rho_f: 0.0, ..Default::default() };
        out.push(row(51, name, "Short tapered well: natural frequency with shear", "freq", shoot(&tap), natural_frequency(&tap, 0.0), 5e-4, "Timoshenko beam, integrated along the well"));
        let (psi, inch) = (6894.757293168, 0.0254);
        let src = "ASME PTC 19.3 TW example problem (tapered well in steam)";
        let steam = Thermowell { name: "Steam".into(), shape: WellShape::Tapered, length: 4.06 * inch, root: 1.5 * inch, tip: 1.0 * inch, bore: 0.26 * inch, tip_t: 0.188 * inch, e: 27.5e6 * psi, e_ref: 29.3e6 * psi, allow: 19.8e3 * psi, fatigue: 3.0e3 * psi, rho_m: 0.284 * 27679.9047102, rho_s: 169.0 * 16.01846337396, mount: Mount::Welded, velocity: 295.0 * 0.3048, rho_f: 0.499 * 16.01846337396, visc: 0.0171e-3, pressure: 235.0 * psi, st_auto: true, rule: FreqRule::Ptc, ..Default::default() };
        let c = check(&steam);
        out.push(row(51, name, "Steam: Reynolds number", "ratio", 1.068e6, c.reynolds, 1e-3, src));
        out.push(row(51, name, "Steam: shedding frequency f_s", "freq", 778.8, c.fs, 1e-3, src));
        out.push(row(51, name, "Steam: natural frequency (before the mounting)", "freq", 2809.0, c.fn_beam, 0.03, src));
        out.push(row(51, name, "Steam: mounting factor H_c (welded)", "ratio", 0.7746, c.hc, 1e-3, src));
        out.push(row(51, name, "Steam: natural frequency f_nc", "freq", 2176.0, c.fn_, 0.03, src));
        out.push(row(51, name, "Steam: frequency ratio", "ratio", 0.358, c.ratio, 0.03, src));
        out.push(row(51, name, "Steam: cyclic stress", "stress", 348.9 * psi, c.cyclic, 0.03, src));
        out.push(row(51, name, "Steam: fatigue limit F_T F_E S_f", "stress", 2816.0 * psi, c.fatigue_allow, 1e-3, src));
        out.push(row(51, name, "Steam: steady von Mises stress", "stress", 191.0 * psi, c.vm, 5e-3, src));
        out.push(row(51, name, "Steam: steady limit 1.5 S", "stress", 29700.0 * psi, c.vm_allow, 1e-9, src));
        out.push(row(51, name, "Steam: pressure rating", "press", 9389.0 * psi, c.p_rating, 1e-3, src));
        let src = "A stepped well in hot water, threaded (worked reference case)";
        let water = Thermowell { name: "Water".into(), shape: WellShape::Stepped, length: 0.19, root: 0.0222, tip: 0.0127, bore: 0.0066, step: 0.19 - 0.0635, tip_t: 0.0048, fillet_step: 0.0032, e: 191e9, e_ref: 195e9, allow: 122e6, fatigue: 37.2e6, rho_m: 8000.0, rho_s: 2700.0, mount: Mount::Threaded, velocity: 10.0, rho_f: 968.8, visc: 0.3334e-3, pressure: 0.4e6, st_auto: true, rule: FreqRule::Ptc, ..Default::default() };
        let c = check(&water);
        let q = 0.5 * 968.8 * 100.0;
        out.push(row(51, name, "Water: Strouhal number from the Reynolds number", "ratio", 0.2040, c.st, 1e-3, src));
        out.push(row(51, name, "Water: shedding frequency f_s", "freq", 160.6, c.fs, 1e-3, src));
        out.push(row(51, name, "Water: natural frequency (before the mounting)", "freq", 609.1, c.fn_beam, 0.02, src));
        out.push(row(51, name, "Water: mounting factor H_c (threaded)", "ratio", 0.8948, c.hc, 1e-3, src));
        out.push(row(51, name, "Water: Scruton number", "ratio", 0.02974, c.scruton, 1e-3, src));
        out.push(row(51, name, "Water: in-line resonance velocity", "speed", 16.01, c.v_ir, 0.03, src));
        out.push(row(51, name, "Water: steady stress at the root over Cd q (G)", "ratio", 286.4, c.steady_root / (1.4 * q), 1e-3, src));
        out.push(row(51, name, "Water: steady stress at the step over Cd q (G)", "ratio", 137.3, c.steady_step / (1.4 * q), 1e-3, src));
    }
    // 54. Load patterns and contents per case (0.8.3): 6 m of 6" Sch 40 between anchors with oil
    // (800 kg/m³) inside and 5 kN down at mid-span in load pattern 1.
    {
        let mut d = table("Patterns", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
        anchor(&mut d, 10);
        anchor(&mut d, 30);
        let mut p = d.m.pipes[0].clone();
        p.fluid_rho = 800.0;
        d.apply(Op::Set { item: Item::Pipe(p.clone()) }).unwrap();
        add(&mut d, Item::Load(Load { node: 20, f: [0.0, -5000.0, 0.0], pattern: 1, ..Default::default() }));
        use crate::model::{CaseKind, Contents, LoadCase, Recipe};
        let sum = |name: &str, kind: CaseKind, w: bool, fill: Contents, pats: Vec<u8>| LoadCase { id: 0, name: name.into(), kind, recipe: Recipe::Sum { w, fill, pats, t: 0, d: 0, p: 1, wind: false, seis: false, relief: false, neg: false, cs: false }, states: 0 };
        let mut cs = d.m.cases.clone();
        cs.push(sum("W+F1", CaseKind::Ope, true, Contents::Operating, vec![1]));
        cs.push(sum("F1", CaseKind::Ope, false, Contents::Operating, vec![1]));
        cs.push(sum("SUS EMPTY", CaseKind::Sus, true, Contents::Empty, vec![]));
        cs.push(sum("SUS FLOODED", CaseKind::Sus, true, Contents::Water, vec![]));
        d.apply(Op::SetCases { cases: cs }).unwrap();
        let r = analyze(&d.m).unwrap();
        let fy = |c: &str| reaction(&r, c, 10)[1] + reaction(&r, c, 30)[1];
        let bore = std::f64::consts::PI / 4.0 * (p.od - 2.0 * p.wall).powi(2) * 6.0 * 9.806_65;
        let name = "Load patterns and contents per case";
        out.push(row(54, name, "W + F1 minus SUS, both anchors", "force", 5000.0, fy("W+F1") - fy("SUS"), TOL, "Statics: the pattern's load P"));
        out.push(row(54, name, "F1 alone: each anchor", "force", 2500.0, reaction(&r, "F1", 10)[1], TOL, "Statics: P/2 by symmetry"));
        out.push(row(54, name, "F1 alone: end moment", "moment", 5000.0 * 6.0 / 8.0, reaction(&r, "F1", 10)[5].abs(), TOL, "Beam theory: P L/8"));
        out.push(row(54, name, "SUS minus SUS empty, both anchors", "force", 800.0 * bore, fy("SUS") - fy("SUS EMPTY"), TOL, "The contents' weight ρ (π/4) dᵢ² L g"));
        out.push(row(54, name, "Flooded minus SUS, both anchors", "force", 200.0 * bore, fy("SUS FLOODED") - fy("SUS"), TOL, "Water less the contents: (1000 − ρ) (π/4) dᵢ² L g"));
    }
    // 55 (0.8.4). The modes in an operating state. A 6 m cantilever of 6" Sch 40 in 24 elements
    //     (anchored at 10, held across in Z at its tip), with a one-way rest under the tip. With a
    //     50 mm gap the weight (a 31 mm sag) leaves the rest open in OPE1: in that state the modes
    //     are the free cantilever's, λ = 1.875104 (cos λ cosh λ = −1), and exactly those of the model
    //     without the rest. With no gap the rest touches in OPE1, and installed it is taken as
    //     touching with the gap too: the propped cantilever's, λ = 3.926602 (tan λ = tanh λ).
    //     f = λ²/(2π L²) √(EI/m), Euler–Bernoulli by hand; within 1 % (lumped masses, shear).
    {
        let name = "Modes in the operating state: a cantilever with a rest at its tip";
        let src = "Euler–Bernoulli cantilever, free or propped at its tip, by hand";
        let (n, len) = (24u32, 6.0);
        let build = |rest: Option<f64>, state: u8| {
            let rows: Vec<(u32, u32, f64, f64, f64)> = (0..n).map(|i| (10 + 10 * i, 20 + 10 * i, len / n as f64, 0.0, 0.0)).collect();
            let tip = 10 + 10 * n;
            let mut d = table("Modal state", &rows);
            anchor(&mut d, 10);
            add(&mut d, Item::Support(Support { node: tip, kind: SupKind::Restraint { dir: [0.0, 0.0, 1.0] }, ..Default::default() }));
            if let Some(gap) = rest {
                add(&mut d, Item::Support(Support { node: tip, kind: SupKind::Rest, one_way: true, gap, ..Default::default() }));
            }
            let mut s = d.m.settings.clone();
            s.modes = 3;
            s.modal_state = state;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            let r = analyze(&d.m).unwrap();
            let h = hand(&d.m);
            // m: the analysis's own mass along the span; the anchor holds half of the first piece.
            let k = r.divided.first().map_or(1, |x| x.1) as f64;
            let ml = r.mass[1] / (len * (1.0 - 0.5 / (n as f64 * k)));
            let f = |lam: f64| lam * lam / (2.0 * std::f64::consts::PI * len * len) * (h.e * h.i / ml).sqrt();
            (r.modes.first().map_or(f64::NAN, |x| x.freq), f(1.875_104_068_712), f(3.926_602_312_048), r.modal_open)
        };
        let (open, free, propped, nopen) = build(Some(0.05), 1);
        out.push(row(55, name, "Rest open in OPE1: first frequency", "freq", free, open, 0.01, src));
        out.push(row(55, name, "Rest open in OPE1: as without the rest", "freq", build(None, 1).0, open, 1e-9, "The open support adds nothing"));
        out.push(row(55, name, "Rest open in OPE1: supports open in the modes", "ratio", 1.0, nopen as f64, 0.0, "The weight's sag is less than the gap"));
        let (touch, _, _, _) = build(Some(0.0), 1);
        out.push(row(55, name, "Rest touching in OPE1: first frequency", "freq", propped, touch, 0.01, src));
        let (inst, _, _, _) = build(Some(0.05), 0);
        out.push(row(55, name, "Installed (all touching), gapped rest: first frequency", "freq", propped, inst, 0.01, src));
    }
    // 56 (0.8.4). A slip joint that sticks or slides. 6 m of 6" Sch 40 each side of a 0.3 m slip
    //     joint between two anchors, 100 °C, no weight. Stuck, the joint is held as stiff as its
    //     body (the link k_s = 1000 EA / 0.3 beside the joint's own flexibility c_el = 0.3/(10⁻⁶ EA)
    //     + 0.3/(1000 EA)): F = 12.3 ε / (12/EA + 1/(k_s + 1/c_el)), ≈ E A α ΔT × 12.3/12 (as one line
    //     whose joint body does not shorten); the sleeve holds
    //     all of it but the little the joint's own rate takes. With a packing friction of 1.2 F it
    //     sticks; with 0.8 F it slides, and the anchors carry F = (12.3 ε + Ff c_j)/(12/EA + c_j),
    //     c_j = c_el (springs in series), the joint closing by 12 ε − 12 F / EA.
    {
        let name = "A slip joint that sticks or slides";
        let src = "Hooke's law and statics, springs in series, by hand";
        let run = |ff: f64| {
            let mut d = table("Slip stick", &[(10, 20, 6.0, 0.0, 0.0), (20, 21, 0.3, 0.0, 0.0), (21, 30, 6.0, 0.0, 0.0)]);
            let mut s = d.m.settings.clone();
            s.g = 0.0;
            d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
            let mut e = d.m.elements.iter().find(|e| e.to == 21).unwrap().clone();
            e.comp = Comp::Bellows(crate::model::Bellows { axial: 0.0, lateral: 0.0, angular: 0.0, torsion: 0.0, area: 0.0, tied: false, mass: 0.0, joint: crate::model::JointKind::Slip, pin: [0.0; 3], friction: ff });
            d.apply(Op::Set { item: Item::Element(e) }).unwrap();
            let mut cd = d.m.conds[0].clone();
            cd.p = [0.0; crate::model::N_OPE];
            cd.t = [d.m.settings.ambient; crate::model::N_OPE];
            cd.t[0] = K0 + 100.0;
            d.apply(Op::Set { item: Item::Cond(cd) }).unwrap();
            anchor(&mut d, 10);
            anchor(&mut d, 30);
            let r = analyze(&d.m).unwrap();
            let jm = case(&r, "OPE1").joints.first().cloned();
            (d, r, jm)
        };
        let (d, _, _) = run(1.0);
        let h = hand(&d.m);
        let ea = h.e * h.a;
        let eps = crate::solve::strain(&d.m.materials[0].alpha, K0 + 100.0, d.m.settings.ambient);
        let c_el = 0.3 / (1e-6 * ea) + 0.3 / (1000.0 * ea);
        let ks = 1000.0 * ea / 0.3;
        let stuck = 12.3 * eps / (12.0 / ea + 1.0 / (ks + 1.0 / c_el));
        let (_, r, jm) = run(1.2 * stuck);
        out.push(row(56, name, "Friction 1.2 F: anchor force (it sticks)", "force", stuck, -reaction(&r, "OPE1", 30)[0], 1e-6, src));
        out.push(row(56, name, "Friction 1.2 F: as if it had no joint", "force", ea * eps * 12.3 / 12.0, -reaction(&r, "OPE1", 30)[0], 5e-5, "E A α ΔT × 12.3/12: held as one line (the joint's body does not shorten)"));
        out.push(row(56, name, "Friction 1.2 F: the force its sleeve holds", "force", -stuck * ks / (ks + 1.0 / c_el), jm.as_ref().map_or(f64::NAN, |j| j.friction), 1e-6, src));
        out.push(row(56, name, "Friction 1.2 F: sticking (1)", "ratio", 1.0, jm.as_ref().map_or(f64::NAN, |j| (j.state == "sticking") as u8 as f64), 0.0, "Stuck while the force is below the friction"));
        let ff = 0.8 * stuck;
        let (_, r, jm) = run(ff);
        let f = (12.3 * eps + ff * c_el) / (12.0 / ea + c_el);
        out.push(row(56, name, "Friction 0.8 F: anchor force (it slides)", "force", f, -reaction(&r, "OPE1", 30)[0], 1e-6, src));
        out.push(row(56, name, "Friction 0.8 F: its friction, resisting its closing", "force", -ff, jm.as_ref().map_or(f64::NAN, |j| j.friction), 1e-9, "Coulomb: the friction against the movement"));
        out.push(row(56, name, "Friction 0.8 F: its closing", "len", -(12.0 * eps - 12.0 * f / ea), jm.as_ref().map_or(f64::NAN, |j| j.axial), 1e-6, src));
        out.push(row(56, name, "Friction 0.8 F: sliding (1)", "ratio", 1.0, jm.as_ref().map_or(f64::NAN, |j| (j.state == "sliding") as u8 as f64), 0.0, "Slides once the force is above the friction"));
    }
    // 57 (0.8.4). A slider on Coulomb friction between springs. A slip joint 0.3 m long anchored at
    //     node 10: its sleeve is the slider, its axial rate k1 = 1000 N/m the spring to the ground,
    //     its packing friction 30 N; a spring k2 = 2000 N/m along X at node 20 whose far end is
    //     moved u (an imposed movement: 10 mm in case 2, 40 mm in case 1). The push on the slider
    //     is k2 u − (k1 + k2) x: at u = 10 mm it is 20 N, below the friction, so it sticks (x = 0,
    //     holding 20 N); at u = 40 mm it slides to x = (k2 u − Ff)/(k1 + k2) = 16.667 mm.
    {
        let name = "A slider on Coulomb friction between springs";
        let src = "Statics with Coulomb friction, quasi-static from rest, by hand";
        let mut d = table("Slider", &[(10, 20, 0.3, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let mut e = d.m.elements[0].clone();
        e.comp = Comp::Bellows(crate::model::Bellows { axial: 1000.0, lateral: 0.0, angular: 0.0, torsion: 0.0, area: 0.0, tied: false, mass: 0.0, joint: crate::model::JointKind::Slip, pin: [0.0; 3], friction: 30.0 });
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        anchor(&mut d, 10);
        let mut sp = Support { node: 20, kind: SupKind::Spring { dir: [1.0, 0.0, 0.0], k: 2000.0 }, ..Default::default() };
        sp.disp[0][0] = 0.04;
        sp.disp[1][0] = 0.01;
        add(&mut d, Item::Support(sp));
        let r = analyze(&d.m).unwrap();
        let jm = |c: &str| case(&r, c).joints.first().cloned();
        let x1 = disp(&r, "OPE1", 20)[0];
        out.push(row(57, name, "u = 40 mm: the slider's movement", "disp", (2000.0 * 0.04 - 30.0) / 3000.0, x1, 1e-8, src));
        out.push(row(57, name, "u = 40 mm: the friction, against it", "force", 30.0, jm("OPE1").map_or(f64::NAN, |j| j.friction), 1e-9, src));
        out.push(row(57, name, "u = 10 mm: the slider's movement (stuck)", "disp", 0.0, disp(&r, "OPE2", 20)[0], 1e-9, src));
        out.push(row(57, name, "u = 10 mm: the force its packing holds", "force", 20.0, jm("OPE2").map_or(f64::NAN, |j| j.friction), 1e-8, src));
    }
    // 58 (0.8.4). The dynamics itself: an 8 m simply supported span of 6" Sch 40 (held across and
    //     along at one end, across at the other, its turning about its axis held) with a spring K
    //     up and down at mid-span, K L³/EI = 4, and held sideways there. Its lowest mode is the
    //     symmetric one in Y, half-span z = βL/2 the first root above π/2 of
    //     4 EI (2z/L)³ cos z + K (sin z − cos z tanh z) = 0 (continuity and the spring's shear jump;
    //     z = 1.602063), f = (2z)²/(2π L²) √(EI/m) (Euler–Bernoulli, by hand); within 1 %.
    {
        let name = "A simply supported span with a spring at mid-span";
        let mut d = table("Mid-span spring", &[(10, 20, 4.0, 0.0, 0.0), (20, 30, 4.0, 0.0, 0.0)]);
        let h = hand(&d.m);
        let kk = 4.0 * h.e * h.i / 512.0;
        let r_dir = |dir: [f64; 3]| SupKind::Restraint { dir };
        for (node, kind) in [(10, r_dir([1.0, 0.0, 0.0])), (10, r_dir([0.0, 1.0, 0.0])), (10, r_dir([0.0, 0.0, 1.0])), (10, SupKind::Rotspring { dir: [1.0, 0.0, 0.0], k: 1e12 }), (30, r_dir([0.0, 1.0, 0.0])), (30, r_dir([0.0, 0.0, 1.0])), (20, SupKind::Spring { dir: [0.0, 1.0, 0.0], k: kk }), (20, r_dir([0.0, 0.0, 1.0]))] {
            add(&mut d, Item::Support(Support { node, kind, ..Default::default() }));
        }
        let mut s = d.m.settings.clone();
        s.modes = 6;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let r = analyze(&d.m).unwrap();
        let k = r.divided.first().map_or(1, |x| x.1) as f64;
        let ml = r.mass[1] / (8.0 * (1.0 - 0.5 / k));
        let g = |z: f64| 4.0 * h.e * h.i * (2.0 * z / 8.0).powi(3) * z.cos() + kk * (z.sin() - z.cos() * z.tanh());
        let (mut lo, mut hi) = (std::f64::consts::FRAC_PI_2, std::f64::consts::PI);
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if g(mid).signum() == g(lo).signum() { lo = mid } else { hi = mid }
        }
        let z = 0.5 * (lo + hi);
        let exact = (2.0 * z).powi(2) / (2.0 * std::f64::consts::PI * 64.0) * (h.e * h.i / ml).sqrt();
        out.push(row(58, name, "Its half-span root z (K L³/EI = 4)", "ratio", 1.602_062_610_143, z, 1e-9, "The characteristic equation solved by bisection"));
        out.push(row(58, name, "First natural frequency", "freq", exact, r.modes.first().map_or(f64::NAN, |x| x.freq), 0.01, "Euler–Bernoulli span with a mid-span spring, by hand"));
    }
    // 59 (0.8.4). The equilibrium check does not depend on where the model is: the pump example
    //     moved 1000 km east and north balances as closely, with the same support loads.
    {
        let name = "Equilibrium 1000 km from the origin";
        if let Some(m0) = crate::examples::get("pump") {
            let mut m1 = m0.clone();
            for n in &mut m1.nodes {
                n.x += 1e6;
                n.z -= 1e6;
            }
            m1.layout().unwrap();
            if let (Ok(r0), Ok(r1)) = (analyze(&m0), analyze(&m1)) {
                let worst = r1.cases.iter().map(|c| c.imbalance).fold(0.0, f64::max);
                out.push(row(59, name, "Largest imbalance in any load case", "ratio", 0.0, worst, 1e-9, "Statics: Σ reactions + Σ loads = 0, about the model's centre"));
                let big = r0.cases.iter().flat_map(|c| c.reactions.iter().map(|x| x.f.iter().map(|v| v.abs()).fold(0.0, f64::max))).fold(1.0, f64::max);
                let diff = r0.cases.iter().zip(&r1.cases).flat_map(|(a, b)| a.reactions.iter().zip(&b.reactions).map(|(x, y)| (0..6).map(|k| (x.f[k] - y.f[k]).abs()).fold(0.0, f64::max))).fold(0.0, f64::max);
                out.push(row(59, name, "Largest change of a support load, over the largest", "ratio", 0.0, diff / big, 1e-6, "The same model, moved"));
            }
        }
    }
    // 60 (0.8.8). External pressure: elastic collapse between stiffeners by the von Mises
    //     equation (minimised over the lobes), and with yield and 1 % ovality by the DNV-ST-F101
    //     equations, on three constructed fixtures (ν 0.3, αf 1, no allowance on the wall): 12"
    //     (323.85 × 9.525 mm) under full vacuum with stiffeners 3 m apart at 20 °C (E 200 GPa, fy
    //     240 MPa); 24" (609.6 × 9.525) under full vacuum, 6 m, 200 °C (185 GPa, 200 MPa); and a 6"
    //     core (168.3 × 7.11) in an 8" jacket at 8 bar with the core at 0, 2 m, 200 °C.
    {
        let src = "Kennedy and Venard, ORNL-TM-166 (1962), eq. 1, and the DNV-ST-F101 collapse equations, by hand";
        let fixtures = [
            ("12\" STD under full vacuum", 0.323_85, 0.009_525, 3.0, 200e9, 240e6, 20.0, [12.231_417_190, 12.597_943_525, 11.183_605_729, 14.117_647_059, 8.005_489_663]),
            ("24\" STD under full vacuum", 0.6096, 0.009_525, 6.0, 185e9, 200e6, 200.0, [1.626_067_926, 1.721_953_630, 1.551_030_756, 6.25, 1.329_808_307]),
            ("6\" core under its jacket's 8 bar", 0.1683, 0.007_11, 2.0, 185e9, 200e6, 200.0, [34.894_328_726, 35.291_976_395, 30.656_091_666, 16.898_395_722, 13.670_042_676]),
        ];
        for (k, (label, od, t, l, e, fy, tc, want)) in fixtures.into_iter().enumerate() {
            let name = format!("External pressure: {label}");
            let jacket = k == 2;
            let mut d = press_pipe(&name, &[3.0, 3.0], od, t, e, fy, tc, if jacket { 0.0 } else { -101_325.0 });
            let mut q = d.m.pipes[0].clone();
            (q.stiffener, q.ovality) = (l, 0.01);
            if k == 0 {
                // The chart factors of the UG-28 arithmetic (62): Do/t = 34.
                q.ug28 = crate::pressure::Ug28 { a: 0.0002, b: 20e6, e: 0.0, left: false, source: "constructed".into() };
            }
            d.apply(Op::Set { item: Item::Pipe(q) }).unwrap();
            if jacket {
                let jp = Pipe { id: 0, name: "8\" jacket".into(), od: 0.2191, wall: 0.008_18, ..Pipe::default() };
                add(&mut d, Item::Pipe(jp));
                let jp = d.m.pipes.last().unwrap().id;
                let mut c = d.m.conds[0].clone();
                (c.id, c.name, c.p[0]) = (0, "Jacket".into(), 0.8e6);
                add(&mut d, Item::Cond(c));
                let jc = d.m.conds.last().unwrap().id;
                let mat = d.m.materials[0].id;
                d.apply(Op::SetJackets { list: vec![crate::model::Jacket { id: 1, name: "Jacket".into(), pipe: jp, material: mat, cond: jc }] }).unwrap();
                for el in d.m.elements.clone() {
                    d.apply(Op::Set { item: Item::Element(crate::model::Element { jacket: 1, ..el }) }).unwrap();
                }
            }
            anchor(&mut d, 10);
            anchor(&mut d, 30);
            let r = analyze(&d.m).unwrap();
            let x = r.pressure.external.iter().find(|x| x.case == 1 && x.at != "jacket");
            let g = |f: &dyn Fn(&crate::pressure::ExtRow) -> f64| x.map_or(f64::NAN, f);
            out.push(row(60, &name, "Differential pressure", "press", if jacket { 0.8e6 } else { 101_325.0 }, g(&|x| x.dp), 1e-12, if jacket { "Jacket less core" } else { "Atmosphere outside, absolute zero inside" }));
            out.push(row(60, &name, "Long-tube elastic collapse p∞", "press", want[0] * 1e6, g(&|x| x.p_long), 1e-9, src));
            out.push(row(60, &name, "Finite-length elastic collapse", "press", want[1] * 1e6, g(&|x| x.p_cr), 1e-9, src));
            out.push(row(60, &name, "Lobes at the minimum", "ratio", 2.0, g(&|x| x.n as f64), 0.0, src));
            out.push(row(60, &name, "Elastic collapse pel (outside diameter)", "press", want[2] * 1e6, g(&|x| x.pel), 1e-9, src));
            out.push(row(60, &name, "Plastic collapse pp", "press", want[3] * 1e6, g(&|x| x.pp.unwrap_or(f64::NAN)), 1e-9, src));
            out.push(row(60, &name, "Collapse with ovality pc", "press", want[4] * 1e6, g(&|x| x.pc.unwrap_or(f64::NAN)), 1e-9, src));
            if k == 0 {
                // 62. The UG-28(c) arithmetic with chart factors given (constructed, not chart values).
                let name = "External pressure by UG-28(c) with given chart factors";
                let usrc = "ASME VIII-1 UG-28(c) arithmetic by hand: 4B/(3 Do/t) and 2AE/(3 Do/t), Do/t = 34, A 0.0002, B 20 MPa, E 200 GPa (constructed)";
                out.push(row(62, name, "Allowable external pressure 4B/(3x)", "press", 80.0 / 102.0 * 1e6, g(&|x| x.code_allow.unwrap_or(f64::NAN)), 1e-12, usrc));
                let mut d2 = d.clone();
                let mut q = d2.m.pipes[0].clone();
                (q.ug28.left, q.ug28.e) = (true, 200e9);
                d2.apply(Op::Set { item: Item::Pipe(q) }).unwrap();
                let r2 = analyze(&d2.m).unwrap();
                let pl = r2.pressure.external.iter().find(|x| x.case == 1).and_then(|x| x.code_allow).unwrap_or(f64::NAN);
                out.push(row(62, name, "Left of the material curve: 2AE/(3x)", "press", 0.784_313_7e6, pl, 1e-7, usrc));
                out.push(row(62, name, "Do/t", "ratio", 34.0, g(&|x| x.dt), 1e-12, "323.85 / 9.525"));
            }
        }
    }
    // 61 (0.8.8). The published collapse example of a submarine pipeline (a public worked example
    //     of the DNV-ST-F101 equations): D 323.8 mm, 12.7 mm nominal with 12.5 % mill tolerance
    //     (t 11.1125 mm, the corrosion not taken off in its new-condition case), E 207 GPa, ν 0.3,
    //     ovality 0.8 %, fy (450 − 50) × 0.96 = 384 MPa, αf 0.93; pa = pc/(γm γSC), 1.15 × 1.14 as
    //     the design factor.
    {
        let name = "Collapse of a pipeline: the published example";
        let src = "A published worked example of the DNV-ST-F101 collapse equations (2018), pp. 1–4";
        let mut d = press_pipe(name, &[3.0, 3.0], 0.3238, 0.0127, 207e9, 384e6, 150.0, -101_325.0);
        let mut q = d.m.pipes[0].clone();
        (q.mill, q.ovality, q.alpha_f) = (0.125, 0.008, 0.93);
        d.apply(Op::Set { item: Item::Pipe(q) }).unwrap();
        let mut st = d.m.settings.clone();
        st.ext_factor = 1.15 * 1.14;
        d.apply(Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        anchor(&mut d, 30);
        let r = analyze(&d.m).unwrap();
        let x = r.pressure.external.iter().find(|x| x.case == 1);
        let g = |f: &dyn Fn(&crate::pressure::ExtRow) -> Option<f64>| x.and_then(f).unwrap_or(f64::NAN);
        out.push(row(61, name, "D/t", "ratio", 29.138_357_705, g(&|x| Some(x.dt)), 1e-9, src));
        out.push(row(61, name, "Elastic collapse pel", "press", 18.389_238_163e6, g(&|x| Some(x.pel)), 1e-9, src));
        out.push(row(61, name, "Plastic collapse pp", "press", 24.512_019_765e6, g(&|x| x.pp), 1e-9, src));
        out.push(row(61, name, "Collapse pc", "press", 14.492_625_924e6, g(&|x| x.pc), 1e-9, src));
        out.push(row(61, name, "Allowable pc / (γm γSC)", "press", 11.054_634_572e6, g(&|x| x.screen_allow), 1e-9, src));
    }
    // 63 (0.8.8). The pressure test, a published example (a public article on the process piping
    //     code's leak test): 8" (219.1 mm) with 8.18 mm nominal and 12.5 % mill tolerance, no
    //     corrosion, 400 psi at 260 °C (500 °F), tested at 37.8 °C (100 °F), S 18.9 ksi hot and ST
    //     20 ksi at the test temperature: the minimum 1.5 P ST/S; Lamé at the minimum wall at that
    //     pressure (closed ends).
    {
        let name = "Hydrotest: a published example";
        let src = "A public article's worked example of para. 345.4.2, eq. 24; Lamé thick cylinder, by hand";
        let psi = 6_894.757_293_168;
        let req = 600.0 * 20.0 / 18.9 * psi;
        let (tt, td) = (37.777_777_777_8, 260.0);
        let mut d = press_pipe(name, &[3.0, 3.0], 0.2191, 0.008_18, 200e9, 35e3 * psi, tt, 400.0 * psi);
        let mut q = d.m.pipes[0].clone();
        q.mill = 0.125;
        d.apply(Op::Set { item: Item::Pipe(q) }).unwrap();
        let mut mat = d.m.materials[0].clone();
        mat.allow = vec![[K0 + tt, 20e3 * psi], [K0 + td, 18.9e3 * psi]];
        mat.e = vec![[K0 + tt, 200e9], [K0 + td, 190e9]];
        d.apply(Op::Set { item: Item::Material(mat) }).unwrap();
        let mut c = d.m.conds[0].clone();
        (c.t[0], c.hydro) = (K0 + td, req);
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        let mut st = d.m.settings.clone();
        (st.test_t, st.hydro) = (K0 + tt, true);
        d.apply(Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        anchor(&mut d, 30);
        let r = analyze(&d.m).unwrap();
        let x = r.pressure.tests.first();
        let l = |k: usize, f: &dyn Fn(&crate::pressure::Lame) -> f64| x.and_then(|x| x.lame).map_or(f64::NAN, |l| f(&l[k]));
        out.push(row(63, name, "Minimum hydrostatic test pressure", "press", 4.377_623_678e6, x.map_or(f64::NAN, |x| x.required), 1e-9, src));
        out.push(row(63, name, "Hoop stress at the bore", "stress", 64.887_37e6, l(0, &|l| l.hoop), 1e-6, src));
        out.push(row(63, name, "Hoop stress outside", "stress", 60.509_74e6, l(1, &|l| l.hoop), 1e-6, src));
        out.push(row(63, name, "Axial stress (closed ends)", "stress", 30.254_87e6, l(0, &|l| l.axial), 1e-6, src));
        out.push(row(63, name, "Radial stress at the bore", "stress", -4.377_624e6, l(0, &|l| l.radial), 1e-6, src));
        out.push(row(63, name, "Flags (none: the test pressure is the minimum)", "ratio", 0.0, x.map_or(f64::NAN, |x| x.flags.len() as f64), 0.0, "Within its limits"));
    }
    // 64 (0.8.8). The pressure test's limits, a constructed fixture: 4" (114.3 × 5 mm, no
    //     allowances) on a 4 m span, pinned at both ends, design 12 MPa at S 100 MPa, ST 150 MPa
    //     and yield 180 MPa at the test temperature, a flange rated 18 MPa, steel 7850 and water
    //     1000 kg/m³, g 9.81: the hoop limit at the bore, the longitudinal limit at mid-span from
    //     the test case's own moment (M/Z = 9.6109 MPa), 1.5 × the rating, and the pneumatic range.
    {
        let name = "Pressure test limits: a 4 m span";
        let src = "Lamé at the bore, (Sy − M/Z) Am/Ai with M = w L²/8, 1.5 × the rating, 1.1 P and min(1.33 P, 0.9 × the limit), by hand (constructed)";
        let mut d = press_pipe(name, &[2.0, 2.0], 0.1143, 0.005, 200e9, 180e6, 20.0, 12e6);
        let mut mat = d.m.materials[0].clone();
        (mat.allow, mat.e, mat.rho) = (vec![[K0 + 20.0, 150e6], [K0 + 200.0, 100e6]], vec![[K0 + 20.0, 200e9], [K0 + 200.0, 190e9]], 7850.0);
        d.apply(Op::Set { item: Item::Material(mat) }).unwrap();
        let mut c = d.m.conds[0].clone();
        (c.t[0], c.hydro) = (K0 + 200.0, 16e6);
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        let mut st = d.m.settings.clone();
        (st.test_t, st.hydro, st.g) = (K0 + 20.0, true, 9.81);
        d.apply(Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        let el = d.m.elements[0].id;
        d.apply(Op::SetFlanges { list: vec![crate::flange::Flange { element: el, gasket: 0.12, rating: 18e6 }] }).unwrap();
        for (node, dir) in [(10, [1.0, 0.0, 0.0]), (10, [0.0, 1.0, 0.0]), (10, [0.0, 0.0, 1.0]), (30, [0.0, 1.0, 0.0]), (30, [0.0, 0.0, 1.0])] {
            add(&mut d, Item::Support(Support { node, kind: SupKind::Restraint { dir }, ..Default::default() }));
        }
        add(&mut d, Item::Support(Support { node: 10, kind: SupKind::Rotspring { dir: [1.0, 0.0, 0.0], k: 1e9 }, ..Default::default() }));
        let r = analyze(&d.m).unwrap();
        let x = r.pressure.tests.first();
        let g = |f: &dyn Fn(&crate::pressure::TestRow) -> Option<f64>| x.and_then(f).unwrap_or(f64::NAN);
        out.push(row(64, name, "Minimum hydrostatic 1.5 P ST/S", "press", 27e6, g(&|x| Some(x.required)), 1e-12, src));
        out.push(row(64, name, "Hoop yield limit at the bore", "press", 16.434_044_55e6, g(&|x| x.hoop_cap), 1e-9, src));
        out.push(row(64, name, "Longitudinal yield limit at mid-span", "press", 34.239_184_15e6, g(&|x| x.long_cap), 1e-8, src));
        out.push(row(64, name, "1.5 × the flange rating", "press", 27e6, g(&|x| x.rating_cap), 1e-12, src));
        out.push(row(64, name, "The lowest limit", "press", 16.434_044_55e6, g(&|x| x.limit), 1e-9, src));
        let mut st = d.m.settings.clone();
        st.test = crate::pressure::TestKind::Pneumatic;
        d.apply(Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        let r = analyze(&d.m).unwrap();
        let x = r.pressure.tests.first();
        let g = |f: &dyn Fn(&crate::pressure::TestRow) -> Option<f64>| x.and_then(f).unwrap_or(f64::NAN);
        out.push(row(64, name, "Pneumatic lower limit 1.1 P", "press", 13.2e6, g(&|x| Some(x.required)), 1e-12, src));
        out.push(row(64, name, "Pneumatic upper limit", "press", 14.790_640_10e6, g(&|x| x.upper), 1e-9, src));
    }
    // 65–67 (0.8.8). Lamé's thick cylinder on three published examples: 12A, the bore 300 mm at
    //     10 MPa with a bore hoop stress of 20 MPa (b² = 67500 mm²); 12B, 50/100 mm at 40 MPa with
    //     open ends; 12C, 400/500 mm at 25 MPa inside and the 12.4 MPa outside that gives a bore
    //     hoop stress of 45 MPa. The equivalent stresses closed-ended, by hand.
    {
        use crate::pressure::{lame_both, Ends};
        let cases: [(u32, &str, &str, f64, f64, f64, f64, Ends, [[f64; 5]; 2]); 3] = [
            (65, "Thick cylinder: bore 300 mm at 10 MPa", "An open teaching text on thick cylinders, worked example 13.10; equivalents by hand", 0.15, 67500f64.sqrt() * 1e-3, 10e6, 0.0, Ends::Closed, [[-10.0, 20.0, 5.0, 25.980_762, 30.0], [0.0, 10.0, 5.0, 8.660_254, 10.0]]),
            (66, "Thick cylinder: 50/100 mm at 40 MPa, open ends", "Published university lecture notes on thick cylinders, example 1; equivalents by hand", 0.025, 0.05, 40e6, 0.0, Ends::Open, [[-40.0, 66.666_667, 0.0, 93.333_333, 106.666_667], [0.0, 26.666_667, 0.0, 26.666_667, 26.666_667]]),
            (67, "Thick cylinder: 400/500 mm at 25 MPa inside, 12.4 outside", "An open teaching text on thick cylinders, worked example 13.9; equivalents by hand", 0.2, 0.25, 25e6, 12.4e6, Ends::Closed, [[-25.0, 45.0, 10.0, 60.621_778, 70.0], [-12.4, 32.4, 10.0, 38.797_938, 44.8]]),
        ];
        for (b, name, src, a, bb, pi, po, ends, want) in cases {
            let got = lame_both(a, bb, pi, po, ends, 0.3);
            for (k, at) in ["bore", "outside"].iter().enumerate() {
                let l = got[k];
                for (j, (q, v)) in [("radial", l.radial), ("hoop", l.hoop), ("axial", l.axial), ("von Mises", l.vm), ("Tresca", l.tresca)].into_iter().enumerate() {
                    let w = want[k][j] * 1e6;
                    let rr = if w == 0.0 { row(b, name, &format!("{q} stress, {at}"), "stress", 0.0, v / 1e6, 1e-9, src) } else { row(b, name, &format!("{q} stress, {at}"), "stress", w, v, 1e-7, src) };
                    out.push(rr);
                }
            }
        }
        // 12B closed-ended: the axial stress and the equivalents change, the others do not.
        let [i, o] = lame_both(0.025, 0.05, 40e6, 0.0, Ends::Closed, 0.3);
        out.push(row(66, "Thick cylinder: 50/100 mm at 40 MPa, open ends", "Closed ends: axial stress", "stress", 40e6 / 3.0, i.axial, 1e-12, "A = pi a²/(b² − a²)"));
        out.push(row(66, "Thick cylinder: 50/100 mm at 40 MPa, open ends", "Closed ends: von Mises at the bore", "stress", 92.376_04e6, i.vm, 1e-6, "√3 |B| / a², by hand"));
        out.push(row(66, "Thick cylinder: 50/100 mm at 40 MPa, open ends", "Closed ends: von Mises outside", "stress", 23.094_01e6, o.vm, 1e-6, "√3 |B| / b², by hand"));
    }
    // 68 (0.8.8, 0.8.9). High pressure service (ASME B31.3 Chapter IX): OD 100 mm at 50 MPa with
    //     an allowable of 100 MPa (constructed): K304.1.2 eq. 34a, t = 50 (1 − e^(−k P/S)); k = 1,
    //     19.67346701 mm; k = 1.155, 50 (1 − e^−0.5775) = 21.93500682 mm; on each wall the inverse
    //     equation's stress, k P / ln(D/(D − 2T)), is the allowable again.
    for (k, t) in [(1.0, 0.019_673_467_01), (1.155, 0.021_935_006_818_840)] {
        let name = format!("High pressure service: wall by K304.1.2, k = {k}");
        let src = "ASME B31.3 K304.1.2 eq. 34a and its inverse, by hand (constructed)";
        let mut d = press_pipe(&name, &[3.0, 3.0], 0.1, t, 200e9, 300e6, 100.0, 50e6);
        let mut mat = d.m.materials[0].clone();
        mat.allow = vec![[K0 + 20.0, 100e6], [K0 + 200.0, 100e6]];
        d.apply(Op::Set { item: Item::Material(mat) }).unwrap();
        let mut st = d.m.settings.clone();
        st.chapter9 = true;
        st.k9 = k;
        d.apply(Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        anchor(&mut d, 10);
        anchor(&mut d, 30);
        let r = analyze(&d.m).unwrap();
        let w = r.walls.first();
        out.push(row(68, &name, "Pressure design thickness", "len", t, w.map_or(f64::NAN, |w| w.t_design), 1e-9, src));
        out.push(row(68, &name, "Stress by the inverse equation on that wall", "stress", 100e6, w.map_or(f64::NAN, |w| w.hoop), 1e-9, src));
        out.push(row(68, &name, "D/6 does not apply (special consideration not asked)", "ratio", 0.0, w.map_or(f64::NAN, |w| w.thick as u8 as f64), 0.0, "Chapter IX replaces para. 304.1.2"));
    }
    // 8. Equilibrium on every example: in every load case the reactions balance the loads.
    for e in crate::examples::list() {
        let Some(m) = crate::examples::get(e.id) else { continue };
        if m.elements.is_empty() {
            continue;
        }
        match analyze(&m) {
            Ok(r) => {
                let worst = r.cases.iter().map(|c| c.imbalance).fold(0.0, f64::max);
                out.push(row(8, &format!("Equilibrium: {}", e.name), "Largest imbalance in any load case", "ratio", 0.0, worst, 1e-9, "Statics: Σ reactions + Σ loads = 0"));
            }
            Err(x) => out.push(Check { bench: 8, name: format!("Equilibrium: {}", e.name), quantity: x, q: "ratio", reference: 0.0, result: f64::NAN, error: f64::NAN, tolerance: 1e-9, source: "Statics".into(), pass: false }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_benchmark_passes() {
        let rows = super::run();
        let bad: Vec<String> = rows.iter().filter(|r| !r.pass).map(|r| format!("{} {} {}: {:e} vs {:e} ({:e})", r.bench, r.name, r.quantity, r.result, r.reference, r.error)).collect();
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        // Every benchmark is there (0.7.22: only 1–40 were checked, so a later one could go missing).
        let last = rows.iter().map(|r| r.bench).max().unwrap_or(0);
        assert!(last >= 68, "the last benchmark is {last}");
        for b in 1..=last {
            assert!(rows.iter().any(|r| r.bench == b), "benchmark {b} is missing");
        }
    }
}
