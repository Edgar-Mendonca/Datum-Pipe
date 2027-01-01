//! The code checks, calculated using the published equations of the process piping code
//! (ASME B31.3). Each function gives the equation as mathematics and points to where the code uses
//! it by number; no tables, figures or text of the code are reproduced. Allowable stresses come
//! from the user's material tables. Where each equation is published in the open engineering
//! literature is listed in Help › Sources (`ui/src/help.tsx`).
//!
//! Stress intensification and flexibility factors for bends and tees are expressions in the
//! flexibility characteristic h, from Markl's fatigue tests and the theory of curved tubes.

use serde::{Deserialize, Serialize};

/// The piping code whose equations the stresses are calculated with (0.5.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PipingCode {
    /// The process piping code (ASME B31.3).
    #[default]
    #[serde(rename = "b31.3")]
    Process,
    /// The power piping code (ASME B31.1).
    #[serde(rename = "b31.1")]
    Power,
    /// The European metallic industrial piping standard (EN 13480-3).
    #[serde(rename = "en13480")]
    European,
}

impl PipingCode {
    /// The factor on the hot allowable for occasional loads that the code's equations commonly use
    /// (an input in the settings: check it against your code edition).
    pub fn occ_factor(self) -> f64 {
        match self {
            PipingCode::Process => 1.33,
            PipingCode::Power | PipingCode::European => 1.2,
        }
    }

    /// The coefficient Y in the wall equation t = P D / (2 (S E W + P Y)): the European standard's
    /// e = p Do / (2 f z + p) is that equation with Y = 0.5; the ASME codes use the material's Y.
    pub fn wall_y(self, material_y: f64) -> f64 {
        match self {
            PipingCode::European => 0.5,
            _ => material_y,
        }
    }

    /// The allowable displacement stress range: the ASME codes' f (1.25 Sc + 0.25 Sh), or with the
    /// liberal allowance f [1.25 (Sc + Sh) − SL]; the European standard's fa = U (1.25 fc + 0.25 fh),
    /// or with its alternative σ1 + σ3 ≤ fh + fa, that is fa + (fh − σ1).
    pub fn range_allow(self, f: f64, sc: f64, sh: f64, liberal: Option<f64>) -> f64 {
        match (self, liberal) {
            (PipingCode::European, Some(sl)) => f * (1.25 * sc + 0.25 * sh) + (sh - sl).max(0.0),
            _ => allowable_range(f, sc, sh, liberal),
        }
    }
}

/// Section modulus and areas of a pipe of outside diameter `od` and wall `t` (m³, m²).
pub fn z(od: f64, t: f64) -> f64 {
    let id = (od - 2.0 * t).max(0.0);
    std::f64::consts::PI * (od.powi(4) - id.powi(4)) / (32.0 * od)
}
pub fn area(od: f64, t: f64) -> f64 {
    let id = (od - 2.0 * t).max(0.0);
    std::f64::consts::PI / 4.0 * (od * od - id * id)
}

/// Pressure design thickness of straight pipe under internal pressure (para. 304.1.2, eq. 3a):
/// t = P D / (2 (S E W + P Y)); for a bend (para. 304.2.1) S E W is divided by the bend factor I.
pub fn pressure_thickness(p: f64, d: f64, s: f64, e: f64, w: f64, y: f64) -> f64 {
    pressure_thickness_i(p, d, s, e, w, y, 1.0)
}
pub fn pressure_thickness_i(p: f64, d: f64, s: f64, e: f64, w: f64, y: f64, i: f64) -> f64 {
    if p <= 0.0 { 0.0 } else { p * d / (2.0 * (s * e * w / i + p * y)) }
}

/// The hoop stress the same equation gives for an available thickness t:
/// S = I P (D − 2 Y t) / (2 E W t) (I = 1 on straight pipe).
pub fn hoop_stress(p: f64, d: f64, t: f64, e: f64, w: f64, y: f64) -> f64 {
    hoop_stress_i(p, d, t, e, w, y, 1.0)
}
pub fn hoop_stress_i(p: f64, d: f64, t: f64, e: f64, w: f64, y: f64, i: f64) -> f64 {
    if t <= 0.0 { f64::INFINITY } else { i * p * (d - 2.0 * y * t) / (2.0 * e * w * t) }
}

/// The bend factor at the intrados and the extrados: I = (4R/D ∓ 1) / (4R/D ∓ 2). It is the ratio of
/// the hoop stress of a pressurised torus to that of a straight pipe, from the membrane
/// equilibrium of a torus, σ = (P r / 2t)(2R + r sin φ)/(R + r sin φ), at r = D/2, sin φ = ∓1.
/// A radius of D/2 or less (no room for the intrados) gives an infinite factor, so the check fails.
pub fn bend_factor(rb: f64, d: f64) -> (f64, f64) {
    let x = 4.0 * rb / d;
    if !(x > 2.0) {
        return (f64::INFINITY, 1.0);
    }
    ((x - 1.0) / (x - 2.0), (x + 1.0) / (x + 2.0))
}

/// The minimum wall check of one element in one operating case.
#[derive(Clone, Debug, Serialize)]
pub struct Wall {
    pub element: u32,
    pub case: u8,
    pub p: f64,
    pub t: f64,
    pub s: f64,
    /// Pressure design thickness, plus corrosion (tm), and the nominal wall that gives it after the
    /// mill under-tolerance.
    pub t_design: f64,
    pub t_min: f64,
    pub t_nominal_needed: f64,
    pub t_nominal: f64,
    pub hoop: f64,
    pub ratio: f64,
    pub pass: bool,
    /// Where on the element: "pipe", "bend" (at the intrados, with the factor `i`), or a
    /// reducer's "large end" and "small end"; and the pipe checked there.
    pub at: &'static str,
    pub i: f64,
    pub od: f64,
    /// Special consideration is needed (para. 304.1.2(b)): the pressure design thickness is D/6 or
    /// more, or P/(S E) is above 0.385. The thin-wall equation does not apply, so the row does not
    /// pass; `special` says which, and `lame` gives Lamé's stresses at the bore and the outside of
    /// the minimum wall (closed ends, with the outside pressure `po` where there is one).
    pub thick: bool,
    pub special: &'static str,
    pub lame: Option<[crate::pressure::Lame; 2]>,
    pub po: f64,
    /// High pressure service (Chapter IX, K304.1.2 eq. 34a, with the user's allowable).
    pub chapter9: bool,
}

/// One wall check. `i` is the bend factor (1 on straight pipe).
pub fn wall(element: u32, case: u8, p: f64, t_metal: f64, s: f64, od: f64, wall: f64, c: f64, mill: f64, e: f64, w: f64, y: f64) -> Wall {
    wall_at(element, case, p, t_metal, s, od, wall, c, mill, e, w, y, 1.0, "pipe")
}
pub fn wall_at(element: u32, case: u8, p: f64, t_metal: f64, s: f64, od: f64, wall: f64, c: f64, mill: f64, e: f64, w: f64, y: f64, i: f64, at: &'static str) -> Wall {
    let td = pressure_thickness_i(p, od, s, e, w, y, i);
    let tm = td + c;
    let need = tm / (1.0 - mill);
    let avail = wall * (1.0 - mill) - c;
    let hoop = if p > 0.0 { hoop_stress_i(p, od, avail, e, w, y, i) } else { 0.0 };
    let ratio = if wall > 0.0 { need / wall } else { f64::INFINITY };
    // 0.8.8: both triggers of para. 304.1.2(b).
    let (d6, p385) = (td >= od / 6.0, p / (s * e) > 0.385);
    let special = match (d6, p385) {
        (true, true) => "t ≥ D/6 and P/(SE) > 0.385",
        (true, false) => "t ≥ D/6",
        (false, true) => "P/(SE) > 0.385",
        _ => "",
    };
    let thick = d6 || p385;
    Wall { element, case, p, t: t_metal, s, t_design: td, t_min: tm, t_nominal_needed: need, t_nominal: wall, hoop, ratio, pass: ratio <= 1.0 + 1e-12 && !thick, at, i, od, thick, special, lame: None, po: 0.0, chapter9: false }
}

/// The wall check of high pressure service (ASME B31.3 Chapter IX, K304.1.2 eq. 34a with no outside
/// allowance): t = D/2 (1 − e^(−k P/S)), plus the corrosion, over (1 − mill), against the nominal;
/// the "hoop" is the stress the inverse equation gives on the wall that is left,
/// S* = k P / ln(D/(D − 2 T)). S is the user's allowable for high pressure service, k the equation
/// factor of the code edition (1.155 or 1); no D/6 limit.
#[allow(clippy::too_many_arguments)]
pub fn wall_chapter9(element: u32, case: u8, p: f64, t_metal: f64, s: f64, od: f64, wall: f64, c: f64, mill: f64, k: f64, at: &'static str) -> Wall {
    let td = crate::pressure::chapter9_thickness(od, 0.0, p, s, k);
    let tm = td + c;
    let need = tm / (1.0 - mill);
    let avail = wall * (1.0 - mill) - c;
    let hoop = if p > 0.0 && avail > 0.0 { k * p / (od / (od - 2.0 * avail)).ln() } else { 0.0 };
    let ratio = if wall > 0.0 { need / wall } else { f64::INFINITY };
    Wall { element, case, p, t: t_metal, s, t_design: td, t_min: tm, t_nominal_needed: need, t_nominal: wall, hoop, ratio, pass: ratio <= 1.0 + 1e-12, at, i: 1.0, od, thick: false, special: "", lame: None, po: 0.0, chapter9: true }
}

/// Stress intensification and flexibility at a point: in-plane and out-of-plane SIFs and the
/// flexibility factor (bends only).
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Sif {
    pub ii: f64,
    pub io: f64,
    pub k: f64,
    pub h: f64,
}

impl Sif {
    pub const ONE: Sif = Sif { ii: 1.0, io: 1.0, k: 1.0, h: 0.0 };
}

/// A bend (welding elbow or pipe bend): h = T R / r², k = 1.65 / h, ii = 0.9 / h^(2/3),
/// io = 0.75 / h^(2/3), each at least 1. With pressure P and modulus Ec, k is divided by
/// 1 + 6 (P/Ec)(r/T)^(7/3)(R/r)^(1/3) and the SIFs by 1 + 3.25 (P/Ec)(r/T)^(5/2)(R/r)^(2/3).
pub fn bend(t: f64, od: f64, rb: f64, p: f64, ec: f64) -> Sif {
    let r = (od - t) / 2.0;
    let h = t * rb / (r * r);
    let (mut k, mut ii, mut io) = (1.65 / h, 0.9 / h.powf(2.0 / 3.0), 0.75 / h.powf(2.0 / 3.0));
    if p > 0.0 && ec > 0.0 {
        k /= 1.0 + 6.0 * (p / ec) * (r / t).powf(7.0 / 3.0) * (rb / r).powf(1.0 / 3.0);
        let c = 1.0 + 3.25 * (p / ec) * (r / t).powf(2.5) * (rb / r).powf(2.0 / 3.0);
        ii /= c;
        io /= c;
    }
    Sif { ii: ii.max(1.0), io: io.max(1.0), k: k.max(1.0), h }
}

/// A welding tee (ASME B16.9): h = 3.1 T / r; a fabricated branch without a pad: h = T / r; with a
/// pad of thickness Tr: h = (T + Tr/2)^(5/2) / (T^(3/2) r). Then io = 0.9 / h^(2/3) and
/// ii = 0.75 io + 0.25, each at least 1.
pub fn tee(kind: crate::model::TeeKind, t: f64, od: f64, pad: f64) -> Sif {
    use crate::model::TeeKind::*;
    let r = (od - t) / 2.0;
    let h = match kind {
        Welding => 3.1 * t / r,
        Fabricated => t / r,
        Reinforced => (t + pad.min(1.5 * t) / 2.0).powf(2.5) / (t.powf(1.5) * r),
    };
    let io = 0.9 / h.powf(2.0 / 3.0);
    Sif { ii: (0.75 * io + 0.25).max(1.0), io: io.max(1.0), k: 1.0, h }
}

/// A concentric reducer: i = 0.5 + 0.01 α (D2 / t2)^(1/2), at most 2.0, with α the cone angle in
/// degrees and D2, t2 the small end's diameter and wall.
pub fn reducer(alpha_deg: f64, d2: f64, t2: f64) -> Sif {
    let i = (0.5 + 0.01 * alpha_deg * (d2 / t2).sqrt()).clamp(1.0, 2.0);
    Sif { ii: i, io: i, k: 1.0, h: 0.0 }
}

/// The effective section modulus of a tee's branch: Ze = π r₂² Ts, with r₂ the branch's mean
/// radius and Ts the lesser of the run's wall Th and ii × the branch's wall Tb.
pub fn branch_z(od_b: f64, t_b: f64, t_h: f64, ii: f64) -> f64 {
    let r2 = (od_b - t_b) / 2.0;
    std::f64::consts::PI * r2 * r2 * t_h.min(ii * t_b)
}

/// The axial strain of a closed straight pipe under internal pressure (Hooke's law with the
/// longitudinal stress P di²/(Do² − di²) and the hoop stress P (Do − t)/(2t)):
/// ε = (σL − ν σh) / E.
pub fn pressure_strain(p: f64, od: f64, t: f64, e: f64, nu: f64) -> f64 {
    if p <= 0.0 || t <= 0.0 || e <= 0.0 {
        return 0.0;
    }
    let di = od - 2.0 * t;
    let sl = p * di * di / (od * od - di * di);
    let sh = p * (od - t) / (2.0 * t);
    (sl - nu * sh) / e
}

/// The allowable stress range factor f = 6.0 N^(−0.2), at most 1.0 and at least 0.15 (eq. 1c).
pub fn range_factor(cycles: f64) -> f64 {
    (6.0 * cycles.max(1.0).powf(-0.2)).clamp(0.15, 1.0)
}

/// The allowable displacement stress range (eq. 1a): SA = f (1.25 Sc + 0.25 Sh); the liberal one
/// (eq. 1b): SA = f [1.25 (Sc + Sh) − SL].
pub fn allowable_range(f: f64, sc: f64, sh: f64, liberal: Option<f64>) -> f64 {
    match liberal {
        Some(sl) => (f * (1.25 * (sc + sh) - sl)).max(f * (1.25 * sc + 0.25 * sh)),
        None => f * (1.25 * sc + 0.25 * sh),
    }
}

/// The stress at a point from its section resultants: axial force Fa, torsion Mt, in-plane and
/// out-of-plane bending Mi and Mo.
#[derive(Clone, Copy, Debug, Default)]
pub struct Loads {
    pub fa: f64,
    pub mt: f64,
    pub mi: f64,
    pub mo: f64,
}

/// Sustained longitudinal stress (para. 320.2): SL = √((|Ia Fa/Ap| + Sb + Sp)² + (2 St)²), with
/// Sb = √((Ii Mi)² + (Io Mo)²) / Z, St = It Mt / (2 Z), Sp = P di² / (Do² − di²), the sustained
/// factors Ii = 0.75 ii and Io = 0.75 io (at least 1), Ia = It = 1, and Z, Ap and di for the wall
/// less the corrosion allowance. `ze` replaces Z at a tee's branch.
pub fn sustained(l: Loads, sif: Sif, p: f64, od: f64, t_corroded: f64, ze: Option<f64>) -> f64 {
    let (zz, ap) = (ze.unwrap_or_else(|| z(od, t_corroded)), area(od, t_corroded));
    let di = od - 2.0 * t_corroded;
    let (ii, io) = ((0.75 * sif.ii).max(1.0), (0.75 * sif.io).max(1.0));
    let sb = ((ii * l.mi).powi(2) + (io * l.mo).powi(2)).sqrt() / zz;
    let st = l.mt.abs() / (2.0 * zz);
    let sp = if p > 0.0 { p * di * di / (od * od - di * di) } else { 0.0 };
    ((l.fa.abs() / ap + sb + sp).powi(2) + (2.0 * st).powi(2)).sqrt()
}

/// Displacement stress range (para. 319.4.4): SE = √((|Sa| + Sb)² + (2 St)²), with Sa = Fa/Ap,
/// Sb = √((ii Mi)² + (io Mo)²) / Z and St = Mt / (2 Z), on the nominal wall (Ze at a tee's
/// branch).
pub fn expansion(l: Loads, sif: Sif, od: f64, t: f64, ze: Option<f64>) -> f64 {
    let (zz, ap) = (ze.unwrap_or_else(|| z(od, t)), area(od, t));
    let sb = ((sif.ii * l.mi).powi(2) + (sif.io * l.mo).powi(2)).sqrt() / zz;
    let st = l.mt.abs() / (2.0 * zz);
    ((l.fa.abs() / ap + sb).powi(2) + (2.0 * st).powi(2)).sqrt()
}

/// The resultant moment of the section with torsion, M = √(Mi² + Mo² + Mt²), as the power piping
/// code takes it.
fn resultant(l: Loads) -> f64 {
    (l.mi * l.mi + l.mo * l.mo + l.mt * l.mt).sqrt()
}

/// The single stress intensification factor of the power piping code at a point: its in-plane
/// value for bends, its out-of-plane value for branches (the larger of the two either way).
pub fn single_i(sif: Sif) -> f64 {
    sif.ii.max(sif.io)
}

/// Power piping code, sustained (and with occasional loads) longitudinal stress (eq. 15, 16 form):
/// SL = P Do / (4 tn) + 0.75 i M / Z, with 0.75 i at least 1 and M the resultant moment with
/// torsion; |Fa| / A is added (the equation's older form leaves axial force out: conservative).
/// tn, Z and A on the wall less the corrosion allowance; `ze` replaces Z at a tee's branch.
pub fn sustained_power(l: Loads, sif: Sif, p: f64, od: f64, t_corroded: f64, ze: Option<f64>) -> f64 {
    let zz = ze.unwrap_or_else(|| z(od, t_corroded));
    let sp = if p > 0.0 && t_corroded > 0.0 { p * od / (4.0 * t_corroded) } else { 0.0 };
    l.fa.abs() / area(od, t_corroded) + sp + (0.75 * single_i(sif)).max(1.0) * resultant(l) / zz
}

/// Power piping code, displacement stress range (eq. 17 form): SE = i Mc / Z, Mc the resultant
/// moment range with torsion, on the nominal wall.
pub fn expansion_power(l: Loads, sif: Sif, od: f64, t: f64, ze: Option<f64>) -> f64 {
    single_i(sif) * resultant(l) / ze.unwrap_or_else(|| z(od, t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equations_by_hand() {
        // 6" Sch 40 (168.3 × 7.11 mm), P = 10 MPa, S = 138 MPa, E = W = 1, Y = 0.4:
        // t = 10 × 168.275 / (2 × (138 + 4)) = 5.92518 mm.
        let t = pressure_thickness(10e6, 0.168_275, 138e6, 1.0, 1.0, 0.4);
        assert!((t - 0.005_925_176).abs() < 1e-9, "{t}");
        // The hoop stress at that thickness is S again.
        assert!((hoop_stress(10e6, 0.168_275, t, 1.0, 1.0, 0.4) - 138e6).abs() < 1.0);
        // A 6" long-radius elbow: T = 7.112, R = 228.6, r = 80.58 mm: h = 0.2504, k = 6.59,
        // ii = 2.266, io = 1.888.
        let b = bend(0.007_112, 0.168_275, 0.2286, 0.0, 0.0);
        assert!((b.h - 0.250_37).abs() < 1e-4 && (b.k - 6.590).abs() < 1e-2 && (b.ii - 2.2655).abs() < 1e-3 && (b.io - 1.8879).abs() < 1e-3, "{b:?}");
        // A welding tee on the same pipe: h = 3.1 × 7.112 / 80.58 = 0.2736; io = 2.135, ii = 1.852.
        let w = tee(crate::model::TeeKind::Welding, 0.007_112, 0.168_275, 0.0);
        assert!((w.h - 0.273_6).abs() < 1e-3 && (w.io - 2.1354).abs() < 1e-3 && (w.ii - 1.8516).abs() < 1e-3, "{w:?}");
        assert_eq!(range_factor(7000.0), 1.0);
        assert!((range_factor(100_000.0) - 6.0 * 1e5f64.powf(-0.2)).abs() < 1e-12);
        assert!((allowable_range(1.0, 138e6, 138e6, None) - 207e6).abs() < 1.0);
        // Pure bending on straight pipe: SE = M / Z.
        let zz = z(0.168_275, 0.007_112);
        let se = expansion(Loads { mi: 1000.0, ..Default::default() }, Sif::ONE, 0.168_275, 0.007_112, None);
        assert!((se - 1000.0 / zz).abs() < 1e-6);
        // Bend factor of a long-radius elbow (R = 1.5 D roughly): 4R/D = 6 gives 5/4 and 7/8.
        let (bi, bo) = bend_factor(1.5, 1.0);
        assert!((bi - 1.25).abs() < 1e-12 && (bo - 0.875).abs() < 1e-12);
        // At I = 1.25 the design thickness is the straight pipe's with S/1.25.
        let tb = pressure_thickness_i(10e6, 0.168_275, 138e6, 1.0, 1.0, 0.4, 1.25);
        assert!((tb - pressure_thickness(10e6, 0.168_275, 138e6 / 1.25, 1.0, 1.0, 0.4)).abs() < 1e-15);
        // D/6: a thick wall fails whatever its nominal.
        let w = wall(1, 1, 100e6, 300.0, 138e6, 0.1, 0.05, 0.0, 0.0, 1.0, 1.0, 0.4);
        assert!(w.thick && !w.pass && w.special.starts_with("t ≥ D/6"));
        // 0.8.8: P/(SE) above 0.385 needs special consideration too, with a wall under D/6 (Y 0.7;
        // with Y 0.4 the two limits meet).
        let w = wall(1, 1, 39e6, 300.0, 100e6, 0.1, 0.03, 0.0, 0.0, 1.0, 1.0, 0.7);
        assert!(w.thick && !w.pass && w.special == "P/(SE) > 0.385" && w.t_design < 0.1 / 6.0, "{w:?}");
        let w = wall(1, 1, 38e6, 300.0, 100e6, 0.1, 0.03, 0.0, 0.0, 1.0, 1.0, 0.7);
        assert!(!w.thick && w.special.is_empty());
        // Chapter IX: OD 100, P 50, S 100 MPa: k = 1, t = 19.67346701 mm; k = 1.155,
        // t = 21.93500682 mm; no D/6 limit; on exactly that wall the inverse equation gives S back.
        for (k, t) in [(1.0, 0.019_673_467_01), (1.155, 0.021_935_006_82)] {
            let w = wall_chapter9(1, 1, 50e6, 300.0, 100e6, 0.1, t, 0.0, 0.0, k, "pipe");
            assert!((w.t_design - t).abs() < 1e-11 && !w.thick && (w.ratio - 1.0).abs() < 1e-9 && (w.hoop - 100e6).abs() < 1.0, "{w:?}");
        }
        // Ze of a 4" branch (114.3 × 6.02) on a 6" run (7.11), ii = 2: Ts = min(7.11, 12.04) = 7.11.
        let ze = branch_z(0.1143, 0.006_02, 0.007_11, 2.0);
        assert!((ze - std::f64::consts::PI * ((0.1143 - 0.006_02) / 2.0f64).powi(2) * 0.007_11).abs() < 1e-15);
        // Pressure strain of 6" Sch 40 at 10 MPa, from its two stresses by hand.
        let (od, t, p) = (0.168_275, 0.007_112, 10e6);
        let di = od - 2.0 * t;
        let want = (p * di * di / (od * od - di * di) - 0.3 * p * (od - t) / (2.0 * t)) / 2.0e11;
        assert!((pressure_strain(p, od, t, 2.0e11, 0.3) - want).abs() < 1e-18);
    }

    #[test]
    fn power_piping_equations_by_hand() {
        // 6" Sch 40, 2 MPa, 10 kN·m bending and 4 kN·m torsion at a long-radius elbow (ii = 2.266):
        // SL = P Do / 4t + 0.75 × 2.266 × √(10² + 4²) kN·m / Z; SE = 2.266 × √116 kN·m / Z.
        let (od, t) = (0.168_275, 0.007_112);
        let b = bend(t, od, 0.2286, 0.0, 0.0);
        let l = Loads { fa: 0.0, mt: 4000.0, mi: 10_000.0, mo: 0.0 };
        let m = 116e6f64.sqrt();
        let zz = z(od, t);
        let sl = sustained_power(l, b, 2e6, od, t, None);
        assert!((sl - (2e6 * od / (4.0 * t) + 0.75 * b.ii * m / zz)).abs() < 1e-3, "{sl}");
        assert!((expansion_power(l, b, od, t, None) - b.ii * m / zz).abs() < 1e-3);
        // On straight pipe 0.75 i is held at 1.
        assert!((sustained_power(l, Sif::ONE, 0.0, od, t, None) - m / zz).abs() < 1e-3);
        // A welding tee: the single factor is the out-of-plane one.
        let w = tee(crate::model::TeeKind::Welding, t, od, 0.0);
        assert_eq!(single_i(w), w.io);
        // The European wall equation e = p Do / (2 f z + p) is Y = 0.5 in t = P D / 2(S E + P Y).
        let e = pressure_thickness(10e6, od, 138e6, 1.0, 1.0, PipingCode::European.wall_y(0.4));
        assert!((e - 10e6 * od / (2.0 * 138e6 + 10e6)).abs() < 1e-15);
        // Its alternative range: fa + fh − σ1, against the ASME liberal f [1.25 (Sc + Sh) − SL].
        let fa = PipingCode::European.range_allow(1.0, 138e6, 120e6, Some(50e6));
        assert!((fa - (1.25 * 138e6 + 0.25 * 120e6 + 70e6)).abs() < 1.0);
    }
}
