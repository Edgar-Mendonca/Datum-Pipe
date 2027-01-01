//! Pressure checks beyond the minimum wall (0.8.8): pipe under external pressure (vacuum, and a
//! jacket's pressure on its core), the pressure test, and thick-wall pipe.
//!
//! - **External pressure.** The elastic collapse of a perfect tube between stiffeners by the von
//!   Mises equation (Kennedy and Venard, ORNL-TM-166 (1962), eq. 1), minimised over the number of
//!   lobes n ≥ 2, or the long-tube limit p∞ = 2E/(1 − ν²)(t/Dm)³ with no stiffeners; the collapse
//!   with yield and initial ovality by the equations of DNV-ST-F101 (eq. 5.13–5.16 form), the
//!   smallest positive root of (pc − pel)(pc² − pp²) = pc pel pp f0 D/t, as a screening divided by
//!   the design factor of the settings; and the external pressure design of ASME B31.3 para.
//!   304.1.3, which calculates using the equations of ASME VIII-1 UG-28(c), only with the chart
//!   factors A and B the user gives from their code edition (no chart data is in the app).
//! - **The pressure test.** ASME B31.3 para. 345: the minimum hydrostatic pressure 1.5 P ST/S
//!   (ST/S between 1 and 6.5),
//!   the limits of 345.2.1(a) (hoop yield at the bore by Lamé, the longitudinal stress of the
//!   test case, 1.5 × a component rating) for information and a flag, and the pneumatic range
//!   1.1 P to the lesser of 1.33 P and 0.9 × those limits. The test is calculation, never a field
//!   procedure.
//! - **Thick wall.** Lamé's thick cylinder at any radius (radial, hoop, axial for closed or open
//!   ends or plane strain, von Mises, Tresca); the high pressure wall of ASME B31.3 Chapter IX
//!   (K304.1.2 eq. 34a and its inverse).
//!
//! Pressures are differential or gauge (Pa), lengths m, stresses Pa, as everywhere in the engine.

use crate::geom::Geom;
use crate::library::interp;
use crate::model::{CaseKind, Comp, Model, N_OPE};
use crate::solve::CaseResult;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

// ---------------------------------------------------------------- Lamé

/// What holds a thick cylinder's ends: closed (the pressure's thrust on the end faces, σz = A),
/// open (no axial stress) or plane strain (no axial strain, σz = 2 ν A).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    Closed,
    Open,
    PlaneStrain,
}

/// Lamé's stresses at a radius (Pa, tension positive), and the von Mises and Tresca equivalents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Lame {
    pub r: f64,
    pub radial: f64,
    pub hoop: f64,
    pub axial: f64,
    pub vm: f64,
    pub tresca: f64,
}

/// Lamé's thick cylinder of bore radius `a` and outside radius `b` with pressures `pi` inside and
/// `po` outside, at radius `r`: A = (pi a² − po b²)/(b² − a²), B = a² b² (pi − po)/(b² − a²),
/// σr = A − B/r², σθ = A + B/r², σz by `ends` (ν for plane strain).
pub fn lame(a: f64, b: f64, pi: f64, po: f64, ends: Ends, nu: f64, r: f64) -> Lame {
    let d = b * b - a * a;
    let aa = (pi * a * a - po * b * b) / d;
    let bb = a * a * b * b * (pi - po) / d;
    let (radial, hoop) = (aa - bb / (r * r), aa + bb / (r * r));
    let axial = match ends {
        Ends::Closed => aa,
        Ends::Open => 0.0,
        Ends::PlaneStrain => 2.0 * nu * aa,
    };
    let vm = (((radial - hoop).powi(2) + (hoop - axial).powi(2) + (axial - radial).powi(2)) / 2.0).sqrt();
    let tresca = radial.max(hoop).max(axial) - radial.min(hoop).min(axial);
    Lame { r, radial, hoop, axial, vm, tresca }
}

/// Lamé at the bore and the outside.
pub fn lame_both(a: f64, b: f64, pi: f64, po: f64, ends: Ends, nu: f64) -> [Lame; 2] {
    [lame(a, b, pi, po, ends, nu, a), lame(a, b, pi, po, ends, nu, b)]
}

// ---------------------------------------------------------------- Chapter IX

/// The pressure design thickness of ASME B31.3 Chapter IX, K304.1.2 eq. 34a:
/// t = (D − 2 co)/2 (1 − e^(−k P/S)), D the outside diameter, co the outside allowance, S the
/// allowable the user gives for high pressure service, k the equation factor of the code edition
/// (1.155 or 1, `Settings::k9`).
pub fn chapter9_thickness(d: f64, co: f64, p: f64, s: f64, k: f64) -> f64 {
    if p <= 0.0 { 0.0 } else { (d - 2.0 * co) / 2.0 * (1.0 - (-k * p / s).exp()) }
}

/// Its inverse (eq. 35a): the pressure a wall T carries, P = (S/k) ln((D − 2 co)/(D − 2 (T − ci))).
pub fn chapter9_pressure(d: f64, co: f64, ci: f64, t: f64, s: f64, k: f64) -> f64 {
    let inner = d - 2.0 * (t - ci);
    if inner <= 0.0 || d - 2.0 * co <= 0.0 { f64::INFINITY } else { s / k * ((d - 2.0 * co) / inner).ln() }
}

// ---------------------------------------------------------------- external pressure

/// The long tube's elastic collapse (Bresse, Bryan): p∞ = 2E/(1 − ν²)(t/Dm)³, Dm = Do − t.
pub fn long_tube(e: f64, nu: f64, t: f64, dm: f64) -> f64 {
    2.0 * e / (1.0 - nu * nu) * (t / dm).powi(3)
}

/// The von Mises pressure of n lobes on a tube of mean radius `a` between stiffeners `l` apart
/// (Kennedy and Venard, eq. 1): q = 1 + n² L²/(π² a²),
/// p = E t/((1 − ν²) a) [(1 − ν²)/((n² − 1) q²) + t²/(12 a²)(n² − 1 + (2n² − 1 − ν)/q)].
pub fn lobe_pressure(e: f64, nu: f64, t: f64, a: f64, l: f64, n: u32) -> f64 {
    let n2 = (n * n) as f64;
    let q = 1.0 + n2 * l * l / (PI * PI * a * a);
    e * t / ((1.0 - nu * nu) * a) * ((1.0 - nu * nu) / ((n2 - 1.0) * q * q) + t * t / (12.0 * a * a) * (n2 - 1.0 + (2.0 * n2 - 1.0 - nu) / q))
}

/// The elastic collapse pressure between stiffeners `l` apart (0 = none: the long tube, n = 2):
/// the smallest lobe pressure over n ≥ 2. The search goes on until the smallest is inside the
/// range searched and the three terms after it rise, so it never stops at its own edge.
pub fn finite_collapse(e: f64, nu: f64, t: f64, dm: f64, l: f64) -> (f64, u32) {
    if !(l > 0.0) {
        return (long_tube(e, nu, t, dm), 2);
    }
    let a = dm / 2.0;
    let (mut best, mut bn) = (f64::INFINITY, 2);
    let mut rising = 0;
    let mut last = f64::INFINITY;
    for n in 2..10_000u32 {
        let p = lobe_pressure(e, nu, t, a, l, n);
        if p < best {
            (best, bn) = (p, n);
        }
        rising = if p > last { rising + 1 } else { 0 };
        last = p;
        if n > bn && rising >= 3 {
            break;
        }
    }
    (best, bn)
}

/// The collapse with yield and ovality by the equations of DNV-ST-F101: pel = 2E/(1 − ν²)(t/D)³,
/// pp = 2 αf fy t/D, and pc the smallest positive root of (pc − pel)(pc² − pp²) = pc pel pp f0 D/t,
/// found by bisection inside (0, min(pel, pp)), where the cubic changes sign (zero ovality gives
/// min(pel, pp)). Returns (pel, pp, pc).
pub fn dnv_collapse(e: f64, nu: f64, t: f64, d: f64, fy: f64, af: f64, f0: f64) -> (f64, f64, f64) {
    let pel = 2.0 * e / (1.0 - nu * nu) * (t / d).powi(3);
    let pp = 2.0 * af * fy * t / d;
    let hi0 = pel.min(pp);
    if !(f0 > 0.0) {
        return (pel, pp, hi0);
    }
    let f = |p: f64| (p - pel) * (p * p - pp * pp) - p * pel * pp * f0 * d / t;
    let (mut lo, mut hi) = (0.0, hi0);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 { lo = mid } else { hi = mid }
        if hi - lo <= 1e-15 * hi0 {
            break;
        }
    }
    (pel, pp, 0.5 * (lo + hi))
}

/// The chart factors of ASME VIII-1 UG-28 the user gives for a pipe from their code edition: A
/// (geometry), B (material, Pa), the modulus E for the branch left of the material curve (Pa; 0 =
/// the material's at the temperature), whether A lies left of the curve, and where they came from.
/// A and B both 0: not given, so the code check is not made.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ug28 {
    pub a: f64,
    pub b: f64,
    pub e: f64,
    pub left: bool,
    pub source: String,
}

impl Ug28 {
    pub fn given(&self) -> bool {
        self.b > 0.0 || self.a > 0.0
    }
}

/// The allowable external pressure of UG-28(c) for x = Do/t, from the chart factors: x ≥ 10,
/// pa = 4B/(3x), or 2AE/(3x) left of the material curve (or with A and no B); x < 10,
/// pa1 = (2.167/x − 0.0833) B, pa2 = (2S/x)(1 − 1/x) and the smaller, S the lesser of twice the
/// allowable and 0.9 × the yield. Returns (pa, which branch) or why it cannot be made.
pub fn ug28(x: f64, a: f64, b: f64, e: f64, left: bool, s: Option<f64>) -> Result<(f64, &'static str), String> {
    let left = left || (b <= 0.0 && a > 0.0);
    if x >= 10.0 {
        if left {
            if !(a > 0.0 && e > 0.0) {
                return Err("not checked: give the factor A (left of the material curve)".into());
            }
            return Ok((2.0 * a * e / (3.0 * x), "2AE/(3 Do/t)"));
        }
        if !(b > 0.0) {
            return Err("not checked: give the chart factor B".into());
        }
        return Ok((4.0 * b / (3.0 * x), "4B/(3 Do/t)"));
    }
    if left {
        return Err("not checked: Do/t below 10 left of the material curve is not automated; see your code edition".into());
    }
    if !(b > 0.0) {
        return Err("not checked: give the chart factor B".into());
    }
    let Some(s) = s else { return Err("not checked: Do/t below 10 needs the allowable and the yield at temperature".into()) };
    let pa1 = (2.167 / x - 0.0833) * b;
    let pa2 = 2.0 * s / x * (1.0 - 1.0 / x);
    Ok(if pa1 <= pa2 { (pa1, "(2.167/(Do/t) − 0.0833) B") } else { (pa2, "2S/(Do/t) (1 − t/Do)") })
}

/// One external pressure check: an element (its pipe, the core or the jacket) in one case.
#[derive(Clone, Debug, Serialize)]
pub struct ExtRow {
    pub element: u32,
    /// The operating case (1–9), or 0 for the jacket's pressure test on an empty core.
    pub case: u8,
    /// "pipe", "core", "jacket", or a reducer's end.
    pub at: &'static str,
    /// The differential pressure outside less inside (Pa), the temperature (K).
    pub dp: f64,
    pub temp: f64,
    pub od: f64,
    /// The minimum wall: nominal × (1 − mill) − corrosion.
    pub t: f64,
    pub dt: f64,
    /// The stiffener spacing (m; 0 = none, a long tube).
    pub l: f64,
    pub e: f64,
    pub nu: f64,
    /// The long tube's elastic collapse, and the finite tube's with its lobes.
    pub p_long: f64,
    pub p_cr: f64,
    pub n: u32,
    /// The collapse with yield and ovality (None without a yield).
    pub fy: Option<f64>,
    pub ovality: f64,
    pub alpha_f: f64,
    pub pel: f64,
    pub pp: Option<f64>,
    pub pc: Option<f64>,
    /// The screening: pc over the design factor.
    pub screen_allow: Option<f64>,
    pub screen_ratio: Option<f64>,
    pub screen_pass: Option<bool>,
    /// The code check by the user's chart factors (None: not checked, `code_why` says why).
    pub code_allow: Option<f64>,
    pub code_ratio: Option<f64>,
    pub code_pass: Option<bool>,
    pub code_branch: &'static str,
    pub code_s: Option<f64>,
    pub code_why: String,
    /// False if a check failed; true only when every check that applies ran and passed (the
    /// screening and, under the process and power piping codes, the code check); None otherwise.
    /// Under the European code the screening is the check.
    pub pass: Option<bool>,
}

/// One line condition's pressure test (ASME B31.3 para. 345).
#[derive(Clone, Debug, Serialize)]
pub struct TestRow {
    pub cond: u32,
    pub name: String,
    /// "hydrostatic" or "pneumatic".
    pub kind: &'static str,
    /// The test pressure given (at the line's highest point, gauge), the test temperature.
    pub given: f64,
    pub test_t: f64,
    /// The design pressure, case, temperature, element and allowables that set the minimum.
    pub design_p: f64,
    pub design_case: u8,
    pub design_t: f64,
    pub element: u32,
    pub s: f64,
    pub st: f64,
    /// The minimum: 1.5 P ST/S (hydrostatic), 1.1 P (pneumatic).
    pub required: f64,
    /// The limits of 345.2.1(a), each referred to the highest point (the static head below it
    /// taken off): the hoop yield at the bore, the longitudinal yield in the test case, 1.5 × a
    /// flange's rating; each None when it could not be checked.
    pub hoop_cap: Option<f64>,
    pub hoop_at: String,
    pub long_cap: Option<f64>,
    pub long_at: String,
    pub rating_cap: Option<f64>,
    pub rating_at: String,
    /// The lowest limit that was checked, and the upper end of the range (pneumatic:
    /// min(1.33 P, 0.9 × the limit)); None when no limit was checked.
    pub limit: Option<f64>,
    pub upper: Option<f64>,
    /// The highest point's elevation (m) and the largest static head below it (Pa, water).
    pub top: f64,
    pub head: f64,
    /// Lamé at the bore and outside where the hoop limit governs, at the given pressure plus the
    /// head there (closed ends).
    pub lame: Option<[Lame; 2]>,
    pub flags: Vec<String>,
    /// The limits that apply and could not be checked: the row is then incomplete (pass None).
    pub not_checked: Vec<String>,
    /// What does not apply to this line, for information (0.8.9).
    pub info: Vec<String>,
    /// False if a flag was raised; None (incomplete) if a limit that applies was not checked;
    /// true only when every limit that applies was checked and none was exceeded.
    pub pass: Option<bool>,
}

/// The pressure checks of an analysis.
#[derive(Clone, Debug, Default, Serialize)]
pub struct PressureResults {
    pub external: Vec<ExtRow>,
    pub tests: Vec<TestRow>,
    /// What was not checked, in words, for the report.
    pub notes: Vec<String>,
}

/// The kind of pressure test.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestKind {
    #[default]
    Hydrostatic,
    Pneumatic,
}

/// The minimum hydrostatic test pressure, 1.5 P ST/S, with ST/S taken between 1 and 6.5
/// (para. 345.4.2(b)).
pub fn hydro_min(p: f64, st: f64, s: f64) -> f64 {
    1.5 * p * (st / s).clamp(1.0, 6.5)
}

/// The test pressure at which the bore's hoop stress (Lamé) reaches the yield `sy`:
/// p = Sy (b² − a²)/(b² + a²).
pub fn hoop_cap(sy: f64, a: f64, b: f64) -> f64 {
    sy * (b * b - a * a) / (b * b + a * a)
}

/// The test pressure at which the longitudinal stress p Ai/Am + σo (σo from the weight and forces)
/// reaches the yield: (Sy − σo) Am/Ai.
pub fn long_cap(sy: f64, other: f64, am: f64, ai: f64) -> f64 {
    (sy - other) * am / ai
}

/// The pneumatic test's range: 1.1 P and the lesser of 1.33 P and 0.9 × the limit (None: no limit
/// was checked, so 1.33 P alone).
pub fn pneumatic(p: f64, limit: Option<f64>) -> (f64, f64) {
    (1.1 * p, limit.map_or(1.33 * p, |l| (1.33 * p).min(0.9 * l)))
}

/// The minimum wall: the nominal less the mill tolerance and the corrosion.
pub fn min_wall(p: &crate::model::Pipe) -> f64 {
    p.wall * (1.0 - p.mill) - p.corrosion
}

/// A table read at `t`, or None past its last row (or empty).
fn at_t(tab: &[[f64; 2]], t: f64) -> Option<f64> {
    let last = tab.last()?;
    (t <= last[0] + 1e-6).then(|| interp(tab, t))
}

fn c_of(k: f64) -> String {
    format!("{:.0} °C", k - crate::model::K0)
}

/// The external pressure of one place, checked.
#[allow(clippy::too_many_arguments)]
fn ext_row(m: &Model, element: u32, case: u8, at: &'static str, dp: f64, temp: f64, pipe: &crate::model::Pipe, mat: &crate::model::Material) -> ExtRow {
    let t = min_wall(pipe);
    let od = pipe.od;
    let dm = od - t;
    let e = interp(&mat.e, temp);
    let nu = mat.nu;
    let l = pipe.stiffener;
    let p_long = long_tube(e, nu, t, dm);
    let (p_cr, n) = finite_collapse(e, nu, t, dm, l);
    let fy = at_t(&mat.sy, temp);
    let pel = 2.0 * e / (1.0 - nu * nu) * (t / od).powi(3);
    let (pp, pc) = match fy {
        Some(fy) => {
            let (_, pp, pc) = dnv_collapse(e, nu, t, od, fy, pipe.alpha_f, pipe.ovality);
            (Some(pp), Some(pc))
        }
        None => (None, None),
    };
    let fs = m.settings.ext_factor;
    let screen_allow = pc.map(|pc| pc / fs);
    let screen_ratio = screen_allow.map(|a| dp / a);
    let screen_pass = screen_ratio.map(|r| r <= 1.0 + 1e-12);
    let x = od / t;
    let ug = &pipe.ug28;
    let (mut code_allow, mut code_branch, mut code_s, mut code_why) = (None, "", None, String::new());
    if m.settings.code == crate::code::PipingCode::European {
        // The European standard has external pressure rules of its own, not implemented here.
        code_why = "not checked: the European piping standard's own external pressure rules are not implemented; the collapse screening is the check here".into();
    } else if ug.given() {
        let s = match (at_t(&mat.allow, temp), fy) {
            (Some(sa), Some(fy)) => Some((2.0 * sa).min(0.9 * fy)),
            _ => None,
        };
        let ee = if ug.e > 0.0 { ug.e } else { e };
        match ug28(x, ug.a, ug.b, ee, ug.left, s) {
            Ok((pa, br)) => {
                code_allow = Some(pa);
                code_branch = br;
                if x < 10.0 {
                    code_s = s;
                }
            }
            Err(w) => code_why = w,
        }
    } else {
        code_why = "not checked: give the chart factors from your code edition".into();
    }
    let code_ratio = code_allow.map(|a| dp / a);
    let code_pass = code_ratio.map(|r| r <= 1.0 + 1e-12);
    // 0.8.9: under the process and power piping codes the code check applies, so a row whose code
    // check did not run is incomplete (None) even when the screening passed; a failure of either
    // still fails it. Under the European code no UG-28 check is made: the screening is the check.
    let pass = if m.settings.code == crate::code::PipingCode::European {
        screen_pass
    } else {
        match (screen_pass, code_pass) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        }
    };
    ExtRow { element, case, at, dp, temp, od, t, dt: x, l, e, nu, p_long, p_cr, n, fy, ovality: pipe.ovality, alpha_f: pipe.alpha_f, pel, pp, pc, screen_allow, screen_ratio, screen_pass, code_allow, code_ratio, code_pass, code_branch, code_s, code_why, pass }
}

/// Every element's external pressure in every operating case used: vacuum (a gauge pressure below
/// 0 with the atmosphere outside), and a jacketed element's core under its jacket's pressure
/// (jacket less core, case by case), the jacket itself under vacuum, and the core empty during the
/// jacket's pressure test.
pub fn external(m: &Model) -> Vec<ExtRow> {
    let used = crate::cases::used(m);
    let mut out = vec![];
    for e in &m.elements {
        if matches!(e.comp, Comp::Rigid { .. } | Comp::Bellows(_)) {
            continue;
        }
        let (Some(pipe), Some(mat), Some(cond)) = (m.pipe(e.pipe), m.material(e.material), m.cond(e.cond)) else { continue };
        let jk = if e.jacket != 0 { m.jackets.iter().find(|j| j.id == e.jacket) } else { None };
        let jac = jk.and_then(|j| Some((m.pipe(j.pipe)?, m.material(j.material)?, m.cond(j.cond)?)));
        let mut pipes: Vec<(&crate::model::Pipe, &'static str)> = vec![(pipe, if jac.is_some() { "core" } else { "pipe" })];
        if let Comp::Reducer { to } = &e.comp {
            if let Some(q) = m.pipe(*to) {
                let (big, small) = if q.od < pipe.od { ("large end", "small end") } else { ("small end", "large end") };
                pipes = vec![(pipe, big), (q, small)];
            }
        }
        for c in 0..N_OPE {
            if !used[c] {
                continue;
            }
            let outside = jac.map_or(0.0, |(_, _, jc)| jc.p[c]);
            let dp = outside - cond.p[c];
            if dp > 0.0 {
                for &(q, at) in &pipes {
                    out.push(ext_row(m, e.id, c as u8 + 1, at, dp, cond.t[c], q, mat));
                }
            }
            if let Some((jp, jm, jc)) = jac {
                if jc.p[c] < 0.0 {
                    out.push(ext_row(m, e.id, c as u8 + 1, "jacket", -jc.p[c], jc.t[c], jp, jm));
                }
            }
        }
        if let Some((_, _, jc)) = jac {
            if jc.hydro > 0.0 {
                let tt = test_temperature(m);
                for &(q, at) in &pipes {
                    out.push(ext_row(m, e.id, 0, at, jc.hydro, tt, q, mat));
                }
            }
        }
    }
    out
}

/// The test temperature: the settings' own, or the installed temperature.
pub fn test_temperature(m: &Model) -> f64 {
    if m.settings.test_t > 0.0 { m.settings.test_t } else { m.settings.ambient }
}

/// The pressure test of every line condition with a test pressure, from the analysis geometry and
/// (for the longitudinal limit) the hydrotest case's forces.
pub fn tests(m: &Model, g: &Geom, cases: &[CaseResult]) -> Vec<TestRow> {
    // The test's equations are the process piping code's (para. 345).
    if m.settings.code != crate::code::PipingCode::Process {
        return vec![];
    }
    let tt = test_temperature(m);
    let pneu = m.settings.test == TestKind::Pneumatic;
    let used = crate::cases::used(m);
    let rho_g = if pneu { 0.0 } else { crate::solve::WATER * m.settings.g };
    // The test cases whose forces give the longitudinal stress (sum cases of the hydrotest kind).
    let hyd: Vec<&CaseResult> = cases.iter().filter(|c| c.kind == CaseKind::Hyd && !c.spectrum && !c.combined && m.cases.iter().any(|x| x.id == c.id && matches!(x.recipe, crate::model::Recipe::Sum { p: crate::model::HYDRO_P, .. }))).collect();
    let label = |pt: usize| g.points.get(pt).map_or(String::new(), |p| p.label.clone());
    let el_name = |id: u32| m.elements.iter().find(|e| e.id == id).map_or(format!("element {id}"), |e| format!("{}–{}", e.from, e.to));
    let mut out = vec![];
    for cond in m.conds.iter().filter(|c| c.hydro > 0.0) {
        let segs: Vec<usize> = g.segs.iter().enumerate().filter(|(_, s)| s.cond == cond.id).map(|(i, _)| i).collect();
        if segs.is_empty() {
            continue;
        }
        let pts: Vec<usize> = segs.iter().flat_map(|&i| [g.segs[i].a, g.segs[i].b]).collect();
        let top = pts.iter().map(|&p| g.points[p].p[1]).fold(f64::NEG_INFINITY, f64::max);
        let head_at = |pt: usize| rho_g * (top - g.points[pt].p[1]);
        let head = pts.iter().map(|&p| head_at(p)).fold(0.0, f64::max);
        let mut flags = vec![];
        let mut not_checked = vec![];
        // The minimum: the largest over the cases and materials of the line.
        let mut best: Option<(f64, f64, u8, f64, u32, f64, f64)> = None; // (required, P, case, T, element, S, ST)
        let mut design_p = 0.0f64;
        let mut seen = std::collections::HashSet::new();
        for &i in &segs {
            let s = &g.segs[i];
            let Some(mat) = m.material(s.material) else { continue };
            if !seen.insert(mat.id) {
                continue;
            }
            for c in 0..N_OPE {
                let p = cond.p[c];
                if !used[c] || p <= 0.0 {
                    continue;
                }
                design_p = design_p.max(p);
                let (Some(sd), Some(st)) = (at_t(&mat.allow, cond.t[c].max(m.settings.ambient)), at_t(&mat.allow, tt)) else {
                    not_checked.push(format!("The minimum test pressure for {} in case {}: its allowable stresses do not reach {} or {}.", mat.name, c + 1, c_of(cond.t[c]), c_of(tt)));
                    continue;
                };
                let req = if pneu { 1.1 * p } else { hydro_min(p, st, sd) };
                if best.is_none_or(|b| req > b.0) {
                    best = Some((req, p, c as u8 + 1, cond.t[c], s.element, sd, st));
                }
            }
        }
        let (required, dp_, dcase, dt_, del, s_, st_) = best.unwrap_or((0.0, design_p, 0, 0.0, 0, 0.0, 0.0));
        if best.is_none() {
            not_checked.push("The minimum test pressure: no case of this line has an internal design pressure.".into());
        }
        // The hoop limit at every point (Lamé at the bore at the minimum wall, the yield at the
        // test temperature), referred to the top.
        let mut hoop: Option<(f64, usize, u32, f64, f64)> = None; // (cap at top, point, element, a, b)
        let mut no_yield = std::collections::BTreeSet::new();
        for &i in &segs {
            let s = &g.segs[i];
            if s.rigid.is_some() || s.bellows.is_some() {
                continue;
            }
            let Some(mat) = m.material(s.material) else { continue };
            let Some(sy) = at_t(&mat.sy, tt) else {
                no_yield.insert(mat.name.clone());
                continue;
            };
            for (end, pid) in [(s.a, s.pipe), (s.b, s.pipe_b)] {
                let Some(q) = m.pipe(pid) else { continue };
                let b = q.od / 2.0;
                let a = b - min_wall(q);
                let cap = hoop_cap(sy, a, b) - head_at(end);
                if hoop.is_none_or(|h| cap < h.0) {
                    hoop = Some((cap, end, s.element, a, b));
                }
            }
        }
        for n in &no_yield {
            not_checked.push(format!("The yield limits for {n}: it has no yield strength at {} (Materials).", c_of(tt)));
        }
        // The longitudinal limit at every point of the test case.
        let mut long: Option<(f64, usize, u32)> = None;
        if hyd.is_empty() {
            not_checked.push("The longitudinal yield limit: the hydrotest case was not analysed (turn on the hydrotest case in Analysis settings).".into());
        } else if hyd.iter().any(|c| c.status == "not settled") {
            not_checked.push("The longitudinal yield limit: the hydrotest case did not settle.".into());
        } else {
            for c in &hyd {
                for &i in &segs {
                    let s = &g.segs[i];
                    if s.rigid.is_some() || s.bellows.is_some() {
                        continue;
                    }
                    let Some(mat) = m.material(s.material) else { continue };
                    let Some(sy) = at_t(&mat.sy, tt) else { continue };
                    let core = if s.jacket { m.elements.iter().find(|e| e.id == s.element).and_then(|e| m.pipe(e.pipe)).map_or(0.0, |p| p.od) } else { 0.0 };
                    for (k, (pt, pid)) in [(s.a, s.pipe), (s.b, s.pipe_b)].into_iter().enumerate() {
                        let Some(q) = m.pipe(pid) else { continue };
                        let Some(f) = c.forces.get(i).map(|f| f[k]) else { continue };
                        let t = min_wall(q);
                        let di = q.od - 2.0 * t;
                        let am = PI / 4.0 * (q.od * q.od - di * di);
                        let ai = PI / 4.0 * (di * di - core * core);
                        if ai <= 0.0 {
                            continue;
                        }
                        let other = f[0].abs() / am + f[4].hypot(f[5]) / crate::code::z(q.od, t);
                        let cap = long_cap(sy, other, am, ai) - head_at(pt);
                        if long.is_none_or(|l| cap < l.0) {
                            long = Some((cap, pt, s.element));
                        }
                    }
                }
            }
        }
        // 1.5 × the rating of a flange on the line (the rating as entered, taken at the test
        // temperature). It applies only where the line has rated components: flange checks
        // (Loads › Flanges) or flanges and valves on its elements.
        let mut info = vec![];
        let on_line = |id: u32| m.elements.iter().any(|e| e.id == id && e.cond == cond.id);
        let rated = m.flanges.iter().any(|f| on_line(f.element))
            || m.elements.iter().any(|e| e.cond == cond.id && matches!(e.comp, Comp::Rigid { rigid: crate::model::RigidKind::Flange | crate::model::RigidKind::Slipon | crate::model::RigidKind::Valve, .. }));
        let mut rating: Option<(f64, u32)> = None;
        for fl in m.flanges.iter().filter(|f| f.rating > 0.0) {
            let Some(e) = m.elements.iter().find(|e| e.id == fl.element && e.cond == cond.id) else { continue };
            let low = g.segs.iter().filter(|s| s.element == e.id && !s.jacket).flat_map(|s| [s.a, s.b]).map(head_at).fold(0.0, f64::max);
            let cap = 1.5 * fl.rating - low;
            if rating.is_none_or(|r| cap < r.0) {
                rating = Some((cap, e.id));
            }
        }
        if rating.is_none() && rated {
            not_checked.push("1.5 × a component's pressure rating: the line has flanges or valves, but no flange rating is given on it (Loads › Flanges).".into());
        } else if rating.is_none() {
            info.push("1.5 × a component's pressure rating: no rated components on this line.".into());
        }
        let caps: Vec<f64> = [hoop.map(|h| h.0), long.map(|l| l.0), rating.map(|r| r.0)].into_iter().flatten().collect();
        let limit = caps.iter().cloned().reduce(f64::min);
        let given = cond.hydro;
        let fmt = |p: f64| format!("{:.2} bar", p / 1e5);
        // With no positive design pressure there is no pneumatic range (0.8.9: not 0 bar).
        let upper = if pneu { best.map(|_| pneumatic(dp_, limit).1) } else { limit };
        if best.is_some() && given < required * (1.0 - 1e-9) {
            flags.push(format!("The test pressure {} is below the minimum {} ({}).", fmt(given), fmt(required), if pneu { "1.1 P" } else { "1.5 P ST/S" }));
        }
        if let Some(u) = upper {
            if given > u * (1.0 + 1e-9) {
                flags.push(format!("The test pressure {} is above {} {}: engineering review needed.", fmt(given), if pneu { "the pneumatic upper limit" } else { "the yield or rating limit" }, fmt(u)));
            }
            if best.is_some() && required > u * (1.0 + 1e-9) {
                flags.push(if pneu {
                    format!("Conflict: the lower limit {} is above the upper limit {}; no test pressure meets both.", fmt(required), fmt(u))
                } else {
                    format!("The minimum {} is above the limit {}: para. 345.2.1(a) allows a lower test pressure there, an engineering decision the app does not make.", fmt(required), fmt(u))
                });
            }
        }
        let lame = hoop.map(|h| lame_both(h.3, h.4, given + head_at(h.1), 0.0, Ends::Closed, 0.3));
        // 0.8.9: a flag fails the row; a limit that applies and was not checked leaves it
        // incomplete; only then is it a pass.
        let pass = if !flags.is_empty() {
            Some(false)
        } else if !not_checked.is_empty() {
            None
        } else {
            Some(true)
        };
        out.push(TestRow {
            cond: cond.id,
            name: cond.name.clone(),
            kind: if pneu { "pneumatic" } else { "hydrostatic" },
            given,
            test_t: tt,
            design_p: dp_,
            design_case: dcase,
            design_t: dt_,
            element: del,
            s: s_,
            st: st_,
            required,
            hoop_cap: hoop.map(|h| h.0),
            hoop_at: hoop.map_or(String::new(), |h| format!("{} at {}", el_name(h.2), label(h.1))),
            long_cap: long.map(|l| l.0),
            long_at: long.map_or(String::new(), |l| format!("{} at {}", el_name(l.2), label(l.1))),
            rating_cap: rating.map(|r| r.0),
            rating_at: rating.map_or(String::new(), |r| el_name(r.1)),
            limit,
            upper,
            top,
            head,
            lame,
            flags,
            not_checked,
            info,
            pass,
        });
    }
    out
}

/// The pressure checks of an analysis.
pub fn check(m: &Model, g: &Geom, cases: &[CaseResult]) -> PressureResults {
    let external = external(m);
    let tests = tests(m, g, cases);
    let mut notes = vec![];
    if m.settings.code != crate::code::PipingCode::Process && m.conds.iter().any(|c| c.hydro > 0.0) {
        notes.push("The pressure test is not checked: its equations here are the process piping code's (para. 345); check the test pressure against your own code.".into());
    }
    let nocode = external.iter().filter(|r| r.code_allow.is_none()).count();
    if nocode > 0 {
        notes.push(if m.settings.code == crate::code::PipingCode::European {
            format!("External pressure: the code check of {nocode} places is not made (the European piping standard's own rules are not implemented); the collapse screening is not a code allowable.")
        } else {
            format!("External pressure by para. 304.1.3 (UG-28(c)): {nocode} of {} checks not made without the chart factors A and B from your code edition (Pipes); the collapse screening is not a code allowable.", external.len())
        });
    }
    let noy = external.iter().filter(|r| r.pc.is_none()).count();
    if noy > 0 {
        notes.push(format!("External pressure collapse screening: {noy} checks not made without a yield strength (Materials)."));
    }
    if !external.is_empty() {
        notes.push("External pressure: stiffening rings, bends' ovality and local thinning, axial compression and bending with the pressure are not checked.".into());
    }
    for t in &tests {
        for n in &t.not_checked {
            notes.push(format!("{} pressure test: {n}", t.name));
        }
    }
    PressureResults { external, tests, notes }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        ((a - b) / b).abs() <= tol
    }

    #[test]
    fn finite_length_collapse_the_three_worked_fixtures() {
        // (OD, t, L mm, E MPa, fy MPa) → p∞, finite pcr, pel, pp, pc (ν 0.3, f0 1 %, αf 1).
        let rows = [
            (323.85, 9.525, 3000.0, 200000.0, 240.0, [12.23142, 12.59794, 11.18361, 14.11765, 8.005490]),
            (609.6, 9.525, 6000.0, 185000.0, 200.0, [1.626068, 1.721954, 1.551031, 6.250000, 1.329808]),
            (168.3, 7.11, 2000.0, 185000.0, 200.0, [34.89433, 35.29198, 30.65609, 16.89840, 13.67004]),
        ];
        for (od, t, l, e, fy, want) in rows {
            let (od, t, l, e, fy) = (od * 1e-3, t * 1e-3, l * 1e-3, e * 1e6, fy * 1e6);
            let dm = od - t;
            assert!(close(long_tube(e, 0.3, t, dm), want[0] * 1e6, 1e-6));
            let (pcr, n) = finite_collapse(e, 0.3, t, dm, l);
            assert!(close(pcr, want[1] * 1e6, 1e-6) && n == 2, "{pcr} {n}");
            let (pel, pp, pc) = dnv_collapse(e, 0.3, t, od, fy, 1.0, 0.01);
            assert!(close(pel, want[2] * 1e6, 1e-6) && close(pp, want[3] * 1e6, 1e-6) && close(pc, want[4] * 1e6, 1e-6), "{pel} {pp} {pc}");
        }
        // Thin and short: many lobes, and the search found a minimum with rising terms after it.
        let (p, n) = finite_collapse(200e9, 0.3, 0.0005, 0.3, 0.3);
        assert!(n > 4 && p < lobe_pressure(200e9, 0.3, 0.0005, 0.15, 0.3, n - 1) && p < lobe_pressure(200e9, 0.3, 0.0005, 0.15, 0.3, n + 1));
        // A very long span tends to the long tube.
        let (p, n) = finite_collapse(200e9, 0.3, 0.01, 0.3, 1e4);
        assert!(close(p, long_tube(200e9, 0.3, 0.01, 0.3), 1e-6) && n == 2);
    }

    #[test]
    fn the_published_collapse_example() {
        // D 323.8, t 11.1125 mm, E 207 GPa, ν 0.3, f0 0.008, fy (450 − 50) × 0.96 = 384 MPa, αf 0.93.
        let (pel, pp, pc) = dnv_collapse(207e9, 0.3, 0.011_112_5, 0.3238, 384e6, 0.93, 0.008);
        assert!(close(pel, 18.389238163e6, 1e-9) && close(pp, 24.512019765e6, 1e-9) && close(pc, 14.492625924e6, 1e-9), "{pel} {pp} {pc}");
        assert!(close(pc / (1.15 * 1.14), 11.054634572e6, 1e-9));
        // Zero ovality: the smaller of the two.
        assert_eq!(dnv_collapse(207e9, 0.3, 0.011_112_5, 0.3238, 384e6, 0.93, 0.0).2, pel.min(pp));
    }

    #[test]
    fn ug28_arithmetic() {
        // x = 34, A = 0.0002, B = 20 MPa, E = 200 GPa: 80/102 = 0.7843137 MPa by either branch.
        let (pa, _) = ug28(34.0, 0.0002, 20e6, 200e9, false, None).unwrap();
        assert!(close(pa, 80.0 / 102.0 * 1e6, 1e-12));
        let (pl, _) = ug28(34.0, 0.0002, 20e6, 200e9, true, None).unwrap();
        assert!(close(pl, 0.784_313_7e6, 1e-7));
        // A alone is the left branch.
        assert!(close(ug28(34.0, 0.0002, 0.0, 200e9, false, None).unwrap().0, pl, 1e-12));
        // Below 10: the smaller of pa1 and pa2, and S is needed.
        assert!(ug28(8.0, 0.0, 100e6, 0.0, false, None).is_err());
        let (pa, _) = ug28(8.0, 0.0, 100e6, 0.0, false, Some(200e6)).unwrap();
        let pa1: f64 = (2.167 / 8.0 - 0.0833) * 100e6;
        let pa2 = 2.0 * 200e6 / 8.0 * (1.0 - 1.0 / 8.0);
        assert_eq!(pa, pa1.min(pa2));
        assert!(ug28(34.0, 0.0, 0.0, 0.0, false, None).is_err());
    }

    #[test]
    fn hydrotest_published_example() {
        // OD 219.1, 8.18 × 0.875 = 7.1575 mm, P 400 psi, ST 20 ksi, S 18.9 ksi (exact in Pa).
        let psi = 6_894.757_293_168;
        let req = hydro_min(400.0 * psi, 20e3 * psi, 18.9e3 * psi);
        assert!(close(req, 4.377_623_678e6, 1e-8), "{req}");
        let b = 0.2191 / 2.0;
        let a = b - 0.008_18 * 0.875;
        let [bore, out] = lame_both(a, b, req, 0.0, Ends::Closed, 0.3);
        assert!(close(bore.hoop, 64.88737e6, 1e-6) && close(out.hoop, 60.50974e6, 1e-6) && close(bore.axial, 30.25487e6, 1e-6) && close(bore.radial, -4.377_624e6, 1e-6));
        assert!(close(bore.hoop / (35e3 * psi), 0.26889, 1e-4));
    }

    #[test]
    fn hydrotest_constructed_limits() {
        // OD 114.3, t 5: hoop cap 16.43404455, longitudinal cap 34.23918415 MPa (M/Z 9.6109).
        let (b, a) = (0.057_15, 0.052_15);
        assert!(close(hoop_cap(180e6, a, b), 16.434_044_55e6, 1e-9));
        let am = PI / 4.0 * (0.1143f64.powi(2) - 0.1043f64.powi(2));
        let ai = PI / 4.0 * 0.1043f64.powi(2);
        let z = crate::code::z(0.1143, 0.005);
        assert!(close(am, 1716.880385e-6, 1e-9) && close(ai, 8543.946067e-6, 1e-9) && close(z, 44955.41637e-9, 1e-9));
        let w = 9.81 * (7850.0 * am + 1000.0 * ai);
        let mz = w * 16.0 / 8.0 / z;
        assert!(close(w, 216.030_494_1, 1e-9) && close(mz, 9.6109e6, 1e-4));
        assert!(close(long_cap(180e6, mz, am, ai), 34.239_184_15e6, 1e-8));
        // Uncapped 1.5 × 12 × 150/100 = 27 = 1.5 × the rating of 18; pneumatic 13.2 to 14.79064010.
        assert!(close(hydro_min(12e6, 150e6, 100e6), 27e6, 1e-12));
        let (lo, hi) = pneumatic(12e6, Some(hoop_cap(180e6, a, b)));
        assert!(close(lo, 13.2e6, 1e-12) && close(hi, 14.790_640_10e6, 1e-9));
        assert!(close(pneumatic(12e6, None).1, 15.96e6, 1e-12));
    }

    #[test]
    fn lame_worked_examples() {
        let mpa = |l: Lame| [l.radial, l.hoop, l.axial, l.vm, l.tresca].map(|x| x / 1e6);
        let near = |got: [f64; 5], want: [f64; 5]| got.iter().zip(want).all(|(g, w)| (g - w).abs() <= 1e-6 * w.abs().max(1.0));
        // 12A: a 150, b² = 67500 mm², 10 MPa inside, closed ends.
        let b = 67500f64.sqrt() * 1e-3;
        let [i, o] = lame_both(0.15, b, 10e6, 0.0, Ends::Closed, 0.3);
        assert!(near(mpa(i), [-10.0, 20.0, 5.0, 25.98076, 30.0]) && near(mpa(o), [0.0, 10.0, 5.0, 8.660254, 10.0]), "{:?} {:?}", mpa(i), mpa(o));
        assert!(((b - 0.15) * 1e3 - 109.8076211).abs() < 1e-6);
        // 12B: 25/50 mm, 40 MPa, open ends; and closed.
        let [i, o] = lame_both(0.025, 0.05, 40e6, 0.0, Ends::Open, 0.3);
        assert!(near(mpa(i), [-40.0, 66.66667, 0.0, 93.33333, 106.6667]) && near(mpa(o), [0.0, 26.66667, 0.0, 26.66667, 26.66667]), "{:?} {:?}", mpa(i), mpa(o));
        let [i, o] = lame_both(0.025, 0.05, 40e6, 0.0, Ends::Closed, 0.3);
        assert!((i.axial / 1e6 - 13.33333).abs() < 1e-5 && (i.vm / 1e6 - 92.37604).abs() < 1e-5 && (o.vm / 1e6 - 23.09401).abs() < 1e-5);
        // 12C: 200/250 mm, 25 MPa inside, 12.4 outside: bore hoop 45, outside 32.4.
        let [i, o] = lame_both(0.2, 0.25, 25e6, 12.4e6, Ends::Closed, 0.3);
        assert!((i.hoop / 1e6 - 45.0).abs() < 1e-9 && (o.hoop / 1e6 - 32.4).abs() < 1e-9 && (i.axial / 1e6 - 10.0).abs() < 1e-9);
        assert!((i.vm / 1e6 - 60.62178).abs() < 1e-5 && (o.vm / 1e6 - 38.79794).abs() < 1e-5);
        // Plane strain: σz = 2 ν A.
        assert!((lame(0.2, 0.25, 25e6, 12.4e6, Ends::PlaneStrain, 0.3, 0.22).axial - 0.6 * 10e6).abs() < 1e-6);
    }

    #[test]
    fn lame_boundaries_and_the_thin_wall_limit() {
        // The radial stress is −p at each face exactly, whatever the pressures.
        for (pi, po) in [(10e6, 0.0), (3e6, 7e6), (0.0, 1e6)] {
            let [i, o] = lame_both(0.04, 0.06, pi, po, Ends::Closed, 0.3);
            assert!((i.radial + pi).abs() <= 1e-9 * pi.max(po) && (o.radial + po).abs() <= 1e-9 * pi.max(po));
        }
        // Equal pressures: hydrostatic compression, no von Mises stress (closed ends).
        let [i, _] = lame_both(0.04, 0.06, 5e6, 5e6, Ends::Closed, 0.3);
        assert!(i.vm.abs() < 1e-6 && (i.hoop + 5e6).abs() < 1e-6);
        // Thin wall: the bore's hoop stress tends to p Dm / 2t.
        for t in [1e-3, 1e-4, 1e-5] {
            let (b, p) = (0.5, 1e6);
            let a = b - t;
            let thin = p * (2.0 * b - t) / (2.0 * t);
            let rel = (lame(a, b, p, 0.0, Ends::Closed, 0.3, a).hoop - thin).abs() / thin;
            assert!(rel < t, "{t}: {rel}");
        }
    }

    #[test]
    fn chapter_nine_wall_and_its_inverse() {
        // k = 1: OD 100, P 50, S 100 MPa: t = 50 (1 − e^−0.5) = 19.67346701 mm; back to 50 MPa.
        let t = chapter9_thickness(0.1, 0.0, 50e6, 100e6, 1.0);
        assert!((t * 1e3 - 19.673_467_01).abs() < 1e-8, "{t}");
        assert!(close(chapter9_pressure(0.1, 0.0, 0.0, t, 100e6, 1.0), 50e6, 1e-12));
        // k = 1.155: t = 50 (1 − e^−0.5775) = 21.93500682 mm (e^−0.5775 = 0.5612998636 by hand);
        // the stress on that wall, k P / ln(D/(D − 2T)), gives back S = 100 MPa.
        let t = chapter9_thickness(0.1, 0.0, 50e6, 100e6, 1.155);
        assert!((t * 1e3 - 50.0 * (1.0 - 0.561_299_863_6)).abs() < 1e-8 && (t * 1e3 - 21.935_006_82).abs() < 1e-8, "{t}");
        assert!(close(chapter9_pressure(0.1, 0.0, 0.0, t, 100e6, 1.155), 50e6, 1e-12));
        assert!(close(1.155 * 50e6 / (0.1f64 / (0.1 - 2.0 * t)).ln(), 100e6, 1e-12));
        // The larger factor gives the thicker wall.
        assert!(t > chapter9_thickness(0.1, 0.0, 50e6, 100e6, 1.0));
        // With allowances: the inverse of the thickness plus them is the pressure again.
        let (co, ci) = (0.001, 0.002);
        for k in [1.0, 1.155] {
            let t = chapter9_thickness(0.1, co, 50e6, 100e6, k) + ci + co;
            assert!(close(chapter9_pressure(0.1, co, ci, t, 100e6, k), 50e6, 1e-12));
        }
    }

    /// A straight 6 m line of 6" Sch 40 between anchors, operating case 1 at (°C, Pa).
    fn line(tc: f64, p: f64) -> crate::doc::Doc {
        use crate::doc::{Item, Op};
        let mut d = crate::examples::table("Pressure", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
        let mut c = d.m.conds[0].clone();
        c.t[0] = crate::model::K0 + tc;
        c.p[0] = p;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        for n in [10, 30] {
            d.apply(Op::Add { item: Item::Support(crate::model::Support { node: n, ..Default::default() }), after: None }).unwrap();
        }
        d
    }

    #[test]
    fn vacuum_is_checked_and_the_code_check_waits_for_chart_factors() {
        let d = line(100.0, -101_325.0);
        let r = crate::solve::analyze(&d.m).unwrap();
        let x = &r.pressure.external;
        assert_eq!(x.len(), 2);
        assert!(x.iter().all(|x| x.dp == 101_325.0 && x.case == 1 && x.at == "pipe" && x.l == 0.0 && x.p_cr == x.p_long));
        // 6" Sch 40 at full vacuum: far from collapse, the screening passes; no chart factors, so
        // the code check is not made and says why.
        let a = &x[0];
        // 0.8.9: the code check applies and did not run, so the row is incomplete, not a pass.
        assert!(a.screen_pass == Some(true) && a.code_pass.is_none() && a.code_why.contains("chart factors") && a.pass.is_none());
        assert!(r.pressure.notes.iter().any(|n| n.contains("304.1.3")));
        // The minimum wall: nominal less mill and corrosion.
        let q = &d.m.pipes[0];
        assert!((a.t - (q.wall * 0.875 - q.corrosion)).abs() < 1e-15);
        // No yield: the collapse screening is not made either, and nothing passes.
        let mut m = d.m.clone();
        m.materials[0].sy.clear();
        let r = crate::solve::analyze(&m).unwrap();
        let a = &r.pressure.external[0];
        assert!(a.pc.is_none() && a.screen_pass.is_none() && a.pass.is_none() && a.p_cr > 0.0);
        // Chart factors given: the code check runs and decides with the screening.
        let mut m = d.m.clone();
        m.pipes[0].ug28 = Ug28 { a: 0.0, b: 1e6, ..Default::default() };
        let r = crate::solve::analyze(&m).unwrap();
        let a = &r.pressure.external[0];
        let x = q.od / a.t;
        assert!(close(a.code_allow.unwrap(), 4.0 * 1e6 / (3.0 * x), 1e-12) && a.code_pass == Some(false) && a.pass == Some(false));
        // Chart factors that pass, with the screening passing: only now is it a pass.
        m.pipes[0].ug28.b = 100e6;
        let r = crate::solve::analyze(&m).unwrap();
        let a = &r.pressure.external[0];
        assert!(a.code_pass == Some(true) && a.screen_pass == Some(true) && a.pass == Some(true));
        // Under the power piping code too, the code check applies: without it, incomplete.
        let mut m = d.m.clone();
        m.settings.code = crate::code::PipingCode::Power;
        let r = crate::solve::analyze(&m).unwrap();
        assert!(r.pressure.external.iter().all(|a| a.screen_pass == Some(true) && a.pass.is_none()));
    }

    #[test]
    fn a_jacketed_core_and_its_jacket() {
        // The jacketed example: case 2 has the jacket at 3.5 bar and the core at 0; case 1 the
        // core at 4 bar (higher, so no external pressure); the jacket's test at 5.3 bar on an
        // empty core.
        let m = crate::examples::get("jacketed").unwrap();
        let r = crate::solve::analyze(&m).unwrap();
        let x = &r.pressure.external;
        assert!(x.iter().filter(|x| x.case == 2).all(|x| x.at == "core" && (x.dp - 3.5e5).abs() < 1e-6));
        assert!(x.iter().any(|x| x.case == 2) && !x.iter().any(|x| x.case == 1));
        assert!(x.iter().filter(|x| x.case == 0).all(|x| (x.dp - 5.3e5).abs() < 1e-6) && x.iter().any(|x| x.case == 0));
        // A jacket under vacuum is checked on the jacket's own pipe.
        let mut m = m.clone();
        let jc = m.jackets[0].cond;
        m.conds.iter_mut().find(|c| c.id == jc).unwrap().p[0] = -0.5e5;
        let r = crate::solve::analyze(&m).unwrap();
        let j: Vec<_> = r.pressure.external.iter().filter(|x| x.at == "jacket").collect();
        let jp = m.pipe(m.jackets[0].pipe).unwrap();
        assert!(!j.is_empty() && j.iter().all(|x| x.dp == 0.5e5 && x.od == jp.od));
    }

    #[test]
    fn the_test_pressure_with_static_head() {
        use crate::doc::{Item, Op};
        // A riser: 10 m up from node 30. The given pressure is at the top; the bottom sees 10 m of
        // water more, so the hoop limit referred to the top is lower by ρ g h.
        let mut d = line(200.0, 20e5);
        d.apply(Op::Add { item: Item::Element(crate::model::Element { from: 30, to: 40, d: [0.0, 10.0, 0.0], pipe: d.m.pipes[0].id, material: d.m.materials[0].id, cond: d.m.conds[0].id, ..Default::default() }), after: None }).unwrap();
        let mut c = d.m.conds[0].clone();
        c.hydro = 35e5;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        let r = crate::solve::analyze(&d.m).unwrap();
        let t = &r.pressure.tests[0];
        let q = &d.m.pipes[0];
        let (b, a) = (q.od / 2.0, q.od / 2.0 - min_wall(q));
        let sy = interp(&d.m.materials[0].sy, d.m.settings.ambient);
        let head = 1000.0 * d.m.settings.g * 10.0;
        assert!(close(t.head, head, 1e-12) && close(t.top, 10.0, 1e-12));
        assert!(close(t.hoop_cap.unwrap(), hoop_cap(sy, a, b) - head, 1e-12), "{t:?}");
        // The minimum: 1.5 × 20 bar × ST/S (carbon steel, 21 and 200 °C).
        let mat = &d.m.materials[0];
        let want = hydro_min(20e5, interp(&mat.allow, d.m.settings.ambient), interp(&mat.allow, crate::model::K0 + 200.0));
        assert!(close(t.required, want, 1e-12) && t.design_case == 1 && t.kind == "hydrostatic");
        // No hydrotest case analysed: the longitudinal limit is not checked, and says so.
        assert!(t.long_cap.is_none() && t.not_checked.iter().any(|n| n.contains("hydrotest case")));
        // 35 bar against a minimum of about 30.3: no flag about the minimum.
        assert!(!t.flags.iter().any(|f| f.contains("below the minimum")), "{:?}", t.flags);
        // Below the minimum: flagged, and not a pass.
        let mut m = d.m.clone();
        m.conds[0].hydro = 25e5;
        let r = crate::solve::analyze(&m).unwrap();
        assert!(r.pressure.tests[0].flags.iter().any(|f| f.contains("below the minimum")) && r.pressure.tests[0].pass == Some(false));
        // No yield: the hoop limit is not checked.
        m.materials[0].sy.clear();
        let r = crate::solve::analyze(&m).unwrap();
        assert!(r.pressure.tests[0].hoop_cap.is_none() && r.pressure.tests[0].not_checked.iter().any(|n| n.contains("no yield strength")));
        // Pneumatic: no head, lower limit 1.1 P.
        let mut m = d.m.clone();
        m.settings.test = TestKind::Pneumatic;
        let r = crate::solve::analyze(&m).unwrap();
        let t = &r.pressure.tests[0];
        assert!(t.head == 0.0 && close(t.required, 22e5, 1e-12) && close(t.upper.unwrap(), (1.33 * 20e5f64).min(0.9 * t.limit.unwrap()), 1e-12));
    }

    #[test]
    fn st_over_s_is_capped_at_six_and_a_half() {
        // P 1 MPa, ST 200, S 20 MPa: ST/S = 10 is taken as 6.5, so 1.5 × 6.5 = 9.75 MPa.
        assert!(close(hydro_min(1e6, 200e6, 20e6), 9.75e6, 1e-12));
        // Below 1: taken as 1.
        assert!(close(hydro_min(1e6, 100e6, 200e6), 1.5e6, 1e-12));
        // In between, as it is.
        assert!(close(hydro_min(1e6, 130e6, 100e6), 1.95e6, 1e-12));
    }

    #[test]
    fn a_pneumatic_test_on_a_vacuum_line_has_no_range() {
        // A vacuum-only line tested pneumatically at 2 bar: no positive design pressure, so no
        // minimum and no upper end (not 0 bar), and no flag against 0 bar; the row is incomplete.
        let mut d = line(50.0, -0.5e5);
        d.m.conds[0].hydro = 2e5;
        d.m.settings.test = TestKind::Pneumatic;
        let r = crate::solve::analyze(&d.m).unwrap();
        let t = &r.pressure.tests[0];
        assert!(t.upper.is_none() && t.required == 0.0, "{t:?}");
        assert!(t.flags.is_empty(), "{:?}", t.flags);
        assert!(t.pass.is_none() && t.not_checked.iter().any(|n| n.contains("no case of this line has an internal design pressure")));
    }

    #[test]
    fn a_test_row_passes_only_when_every_limit_that_applies_was_checked() {
        // The L-bend: 16 bar test, the hydrotest case turned off, no flanges or valves. The
        // longitudinal limit needs the hydrotest case, so the row is incomplete; the rating limit
        // does not apply (no rated components), which is information, not a gap.
        let mut d = crate::doc::Doc::new(crate::examples::get("lbend").unwrap());
        let mut st = d.m.settings.clone();
        st.hydro = false;
        d.apply(crate::doc::Op::SetSettings { s: st, units: "SI".into() }).unwrap();
        let m = d.m.clone();
        assert!(!m.settings.hydro && !m.cases.iter().any(|c| c.name == "HYD") && m.flanges.is_empty());
        let r = crate::solve::analyze(&m).unwrap();
        let t = &r.pressure.tests[0];
        assert!(t.flags.is_empty() && t.pass.is_none(), "{t:?}");
        assert_eq!(t.not_checked.len(), 1, "{:?}", t.not_checked);
        assert!(t.not_checked[0].contains("hydrotest case"));
        assert!(t.info.iter().any(|n| n.contains("no rated components on this line")) && t.rating_cap.is_none());
        // The hydrotest case on, and the material has a yield: every limit that applies is checked.
        let mut m2 = m.clone();
        m2.settings.hydro = true;
        crate::cases::rebuild(&mut m2);
        let r = crate::solve::analyze(&m2).unwrap();
        let t = &r.pressure.tests[0];
        assert!(t.not_checked.is_empty() && t.flags.is_empty() && t.pass == Some(true) && t.long_cap.is_some(), "{t:?}");
        // No yield: the yield limits are not checked, so incomplete again.
        let mut m3 = m2.clone();
        m3.materials[0].sy.clear();
        let r = crate::solve::analyze(&m3).unwrap();
        assert!(r.pressure.tests[0].pass.is_none());
        // A flange check without a rating on the line: the rating limit applies and is not checked.
        let mut m4 = m2.clone();
        m4.flanges.push(crate::flange::Flange { element: m4.elements[0].id, gasket: 0.2, rating: 0.0 });
        let r = crate::solve::analyze(&m4).unwrap();
        let t = &r.pressure.tests[0];
        assert!(t.pass.is_none() && t.not_checked.iter().any(|n| n.contains("flanges or valves")) && t.info.is_empty());
        // With its rating: checked, and the row passes when 16 bar is within 1.5 × the rating.
        m4.flanges[0].rating = 50e5;
        let r = crate::solve::analyze(&m4).unwrap();
        let t = &r.pressure.tests[0];
        assert!(t.rating_cap.is_some() && t.pass == Some(true), "{t:?}");
        // A flagged row fails whatever was not checked.
        let mut m5 = m.clone();
        m5.conds[0].hydro = 1e5;
        let r = crate::solve::analyze(&m5).unwrap();
        assert!(r.pressure.tests[0].pass == Some(false));
    }

    #[test]
    fn a_thick_wall_reads_special_with_lame_stresses() {
        // 6" Sch 40 at 600 bar: P/(SE) far above 0.385 and t ≥ D/6: not a pass, special
        // consideration, with Lamé at the minimum wall.
        let d = line(21.0, 600e5);
        let r = crate::solve::analyze(&d.m).unwrap();
        let w = &r.walls[0];
        assert!(w.thick && !w.pass && w.special.contains("0.385"));
        let l = w.lame.unwrap();
        let q = &d.m.pipes[0];
        let (b, a) = (q.od / 2.0, q.od / 2.0 - min_wall(q));
        assert!(close(l[0].r, a, 1e-12) && close(l[1].r, b, 1e-12) && close(l[0].radial, -600e5, 1e-12) && l[1].radial.abs() < 1e-3);
        assert!(r.warnings.iter().any(|x| x.contains("special consideration")));
        // Chapter IX: eq. 34a, no special consideration.
        let mut m = d.m.clone();
        m.settings.chapter9 = true;
        let r = crate::solve::analyze(&m).unwrap();
        let w = &r.walls[0];
        assert!(w.chapter9 && !w.thick && w.lame.is_none() && close(w.t_design, chapter9_thickness(q.od, 0.0, 600e5, w.s, 1.155), 1e-12));
    }

    #[test]
    fn old_files_open_with_the_new_inputs_at_their_defaults() {
        let m = crate::examples::get("lbend").unwrap();
        let mut v = serde_json::to_value(&m).unwrap();
        for p in v["pipes"].as_array_mut().unwrap() {
            for k in ["stiffener", "ovality", "alpha_f", "ug28"] {
                p.as_object_mut().unwrap().remove(k);
            }
        }
        for x in v["materials"].as_array_mut().unwrap() {
            x.as_object_mut().unwrap().remove("sy");
            x.as_object_mut().unwrap().remove("sy_source");
        }
        for k in ["ext_factor", "test", "test_t", "chapter9", "k9"] {
            v["settings"].as_object_mut().unwrap().remove(k);
        }
        let (back, warn) = crate::model::from_json(&v.to_string()).unwrap();
        assert!(warn.is_empty(), "{warn:?}");
        let p = &back.pipes[0];
        assert!(p.stiffener == 0.0 && p.ovality == 0.005 && p.alpha_f == 1.0 && !p.ug28.given());
        assert!(back.materials[0].sy.is_empty());
        let s = &back.settings;
        assert!(s.ext_factor == 3.0 && s.test == TestKind::Hydrostatic && s.test_t == 0.0 && !s.chapter9 && s.k9 == 1.155);
    }

    #[test]
    fn other_codes_say_what_is_not_theirs() {
        // The power piping example has a test pressure: the test's equations are the process piping
        // code's, so it is not checked, and the notes say so.
        let m = crate::examples::get("power").unwrap();
        let r = crate::solve::analyze(&m).unwrap();
        assert!(r.pressure.tests.is_empty() && r.pressure.notes.iter().any(|n| n.contains("pressure test is not checked")));
        // The European standard: the screening runs, the code check is not made.
        let mut d = line(100.0, -101_325.0);
        d.m.settings.code = crate::code::PipingCode::European;
        let r = crate::solve::analyze(&d.m).unwrap();
        let x = &r.pressure.external[0];
        assert!(x.screen_pass.is_some() && x.code_allow.is_none() && x.code_why.contains("European"));
        // 0.8.9: there the screening is the check, and the row's verdict follows it.
        assert!(x.pass == x.screen_pass && x.pass == Some(true) && x.code_why.contains("screening is the check"));
        // Its walls: D/6 only (P/(SE) > 0.385 is the process piping code's).
        let mut d = line(21.0, 400e5);
        d.m.settings.code = crate::code::PipingCode::Power;
        let r = crate::solve::analyze(&d.m).unwrap();
        assert!(r.walls.iter().all(|w| w.special.is_empty() || w.special == "t ≥ D/6"));
    }
}
