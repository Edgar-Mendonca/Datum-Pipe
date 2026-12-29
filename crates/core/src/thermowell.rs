//! Thermowells (0.7.9; the full check 0.7.17): the first module of the Instruments workspace. A wake
//! frequency and stress check that calculates using the equations of ASME PTC 19.3 TW where they are
//! published equations, and a beam model of the well where the standard would need its tables:
//!
//! - Vortices shed from the well at f_s = St V / B (B the tip diameter: the highest frequency
//!   along a tapered well). St is an input (0.22 for a cylinder) or, from 0.7.17, from the Reynolds
//!   number by the standard's correlation.
//! - The well's lowest natural frequency by a beam model of its real shape: straight, tapered or
//!   stepped, hollow; from 0.7.17 a Timoshenko beam (shear and rotary inertia: a short, thick well is
//!   less stiff than simple bending says). The fluid's added mass (Ca ρ π D²/4 per length on the
//!   wetted part), the sensor in the bore (its density over the bore's area), a mass at the tip, and
//!   the mounting: a rotational spring at the root, or the standard's mounting factor H_c for a
//!   threaded or a welded root (1 − 0.9 A/L; 1 − 0.61 (A/L) / (1 + 1.5 b/A)²).
//! - The frequency ratio f_s / f_n against your limit, or against the standard's acceptance rules:
//!   below 0.8 at a high Scruton number and a low Reynolds number; else below 0.4, or between 0.6
//!   and 0.8 too when the cyclic stress at the in-line resonance (2 f_s = f_n) is acceptable.
//! - Steady stress from drag, ½ ρ V² Cd D per length on the wetted part: the bending stress along
//!   the well, and at the root (and a step) with the pressure's stresses as a von Mises stress
//!   against 1.5 S.
//! - Cyclic stress from the lift (Cl, across the flow, at f_s) and the in-line drag fluctuation
//!   (Cd′, at 2 f_s), each amplified by the dynamic factor (1/|1 − r²|; 1/(2ζ) for r in 0.8–1.2),
//!   combined as √(Sd² + Sl²) and times the stress concentration K_t at the root (2.3 threaded;
//!   1.1 + 0.033 D/b with a fillet b, at most 2.2) and at a step, against the fatigue limit times
//!   E/E_ref and the environment factor F_E.
//! - External pressure: the shank's and the tip's ratings, and Lamé's hoop stress for information.
//! - The Scruton number π² ζ (ρ_m/ρ) (1 − (d/B)²) and the Reynolds number ρ V B / μ.
//! - Where the well lies outside the range of the standard's equations, a note (never a fail).

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WellShape {
    /// One diameter (the root's) all along.
    #[default]
    Straight,
    /// The diameter falls linearly from the root's to the tip's.
    Tapered,
    /// The root's diameter for `step` from the root, then the tip's.
    Stepped,
}

/// How the well is held at its root (0.7.17).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mount {
    /// A rotational spring of `mount_k` (0: rigid), in the beam model.
    #[default]
    Stiffness,
    /// Screwed in: H_c = 1 − 0.9 A/L; K_t = 2.3 at the root.
    Threaded,
    /// Welded or flanged: H_c = 1 − 0.61 (A/L) / (1 + 1.5 b/A)², b the root's fillet.
    Welded,
}

/// The frequency limit (0.7.17).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FreqRule {
    /// f_s / f_n at most `limit`.
    #[default]
    Limit,
    /// The acceptance rules of ASME PTC 19.3 TW.
    Ptc,
}

/// A thermowell: its shape and material, the flow it stands in, and the coefficients and limits
/// of the check (inputs, with typical values to check against your standard).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thermowell {
    pub name: String,
    /// The node of the piping it is in (0: on its own). Linked, it is checked at the line's
    /// pressure in every operating case the model uses, with the line's fluid density, for each
    /// element at the node (0.8.2), and is drawn on the pipe.
    pub node: u32,
    pub shape: WellShape,
    /// The unsupported length, from the support plane (the root) to the tip (m).
    pub length: f64,
    /// Outside diameters at the root (A) and the tip (B), and the bore (m).
    pub root: f64,
    pub tip: f64,
    pub bore: f64,
    /// A stepped well's root-diameter length from the root (m).
    pub step: f64,
    /// The length from the root that the flow does not reach (inside a nozzle or standoff) (m).
    pub shield: f64,
    /// The tip's thickness (m; 0: the tip's pressure rating is not checked).
    pub tip_t: f64,
    /// The fillet radii at the root (b) and at a step (b_s) (m; 0: none).
    pub fillet: f64,
    pub fillet_step: f64,
    /// Material: elastic modulus at temperature (Pa), density (kg/m³), the allowable stress S and
    /// the fatigue limit for the cyclic stress (Pa).
    pub e: f64,
    pub rho_m: f64,
    pub allow: f64,
    pub fatigue: f64,
    /// The modulus the fatigue limit was found at (Pa; 0: the same as `e`), and the environment
    /// factor on the fatigue limit.
    pub e_ref: f64,
    pub fe: f64,
    /// The sensor: a mass at the tip (kg), and its density over the bore (kg/m³; 0: none).
    pub sensor: f64,
    pub rho_s: f64,
    /// The mounting, and its rotational stiffness at the root for `Stiffness` (N·m/rad; 0: rigid).
    pub mount: Mount,
    pub mount_k: f64,
    /// The flow: velocity (m/s), density (kg/m³), viscosity (Pa·s), and the pressure outside (Pa).
    pub velocity: f64,
    pub rho_f: f64,
    pub visc: f64,
    pub pressure: f64,
    /// Strouhal number (used when `st_auto` is off: from the Reynolds number when on); drag, lift
    /// and in-line fluctuating drag coefficients; the added mass coefficient; the damping ratio;
    /// the rule for the frequency, and the limit on f_s / f_n for `FreqRule::Limit`.
    pub st: f64,
    pub st_auto: bool,
    pub cd: f64,
    pub cl: f64,
    pub cdi: f64,
    pub ca: f64,
    pub damping: f64,
    pub rule: FreqRule,
    pub limit: f64,
}

impl Default for Thermowell {
    fn default() -> Self {
        Thermowell {
            name: "TW-1".into(),
            node: 0,
            shape: WellShape::Tapered,
            length: 0.14,
            root: 0.032,
            tip: 0.022,
            bore: 0.0066,
            step: 0.0,
            shield: 0.0,
            tip_t: 0.0,
            fillet: 0.0,
            fillet_step: 0.0,
            e: 186e9,
            rho_m: 8000.0,
            allow: 138e6,
            fatigue: 48e6,
            e_ref: 0.0,
            fe: 1.0,
            sensor: 0.0,
            rho_s: 0.0,
            mount: Mount::Stiffness,
            mount_k: 0.0,
            velocity: 20.0,
            rho_f: 1000.0,
            visc: 1e-3,
            pressure: 10e5,
            st: 0.22,
            st_auto: false,
            cd: 1.4,
            cl: 1.0,
            cdi: 0.1,
            ca: 1.0,
            damping: 0.0005,
            rule: FreqRule::Limit,
            limit: 0.4,
        }
    }
}

/// The result of the check, with what each value was compared with.
#[derive(Clone, Debug, Serialize)]
pub struct ThermowellCheck {
    pub name: String,
    pub node: u32,
    /// The pressure and fluid density used (the line's when linked).
    pub pressure: f64,
    pub rho_f: f64,
    pub reynolds: f64,
    /// The Strouhal number used.
    pub st: f64,
    /// Vortex shedding frequency, the beam model's natural frequency, the mounting factor H_c (1 for
    /// a spring in the beam model), the natural frequency used (Hz), and their ratio.
    pub fs: f64,
    pub fn_beam: f64,
    pub hc: f64,
    pub fn_: f64,
    pub ratio: f64,
    /// The rule applied, its upper limit, and whether 0.4–0.6 is ruled out.
    pub rule: String,
    pub upper: f64,
    pub band: bool,
    pub freq_pass: bool,
    /// The largest steady bending stress, where (m from the root), and at the root (Pa).
    pub steady: f64,
    pub steady_at: f64,
    pub steady_root: f64,
    /// The steady bending stress just past a step (0: no step).
    pub steady_step: f64,
    /// The von Mises stress of the steady bending with the pressure, at the root or the step (the
    /// larger, `vm_at` from the root), against 1.5 S.
    pub vm: f64,
    pub vm_at: f64,
    pub vm_allow: f64,
    /// The cyclic stress amplitudes across the flow (at f_s) and in line (at 2 f_s), the largest
    /// along the well, and their dynamic factors.
    pub cyclic_lift: f64,
    pub cyclic_drag: f64,
    pub amp_lift: f64,
    pub amp_drag: f64,
    /// The stress concentrations at the root and the step (0: no step).
    pub kt_root: f64,
    pub kt_step: f64,
    /// The combined cyclic stress K_t √(Sd² + Sl²) at the root or the step (the larger), where, and
    /// the fatigue limit it is checked against (F_T F_E S_f).
    pub cyclic: f64,
    pub cyclic_at: f64,
    pub fatigue_allow: f64,
    /// The in-line resonance velocity (2 f_s = f_n) and the cyclic stress there.
    pub v_ir: f64,
    pub cyclic_ir: f64,
    /// The hoop stress from the outside pressure at the thinnest wall (Pa), for information.
    pub hoop: f64,
    /// The shank's and the tip's pressure ratings (0: not checked), and the lower (Pa).
    pub p_shank: f64,
    pub p_tip: f64,
    pub p_rating: f64,
    pub scruton: f64,
    pub allow: f64,
    pub fatigue: f64,
    /// 0.7.24: None when not every check could be made (see `missing`).
    pub pass: Option<bool>,
    /// What stopped a check being made.
    pub missing: Vec<String>,
    pub notes: Vec<String>,
    /// Where the well is outside the range of the standard's equations.
    pub scope: Vec<String>,
    /// The shedding frequency over velocity: (V, f_s), 0 to 1.5 V.
    pub sweep: Vec<[f64; 2]>,
    /// 0.8.2: linked to the piping, the operating case (1–9) and the element whose line
    /// conditions govern (0: on its own); the values above are that case's.
    pub case: u8,
    pub from: u32,
    pub to: u32,
    /// Linked, the check in every operating case used and for every element at the node.
    pub cases: Vec<WellCase>,
}

/// A linked thermowell's check in one operating case, with one element's line conditions.
#[derive(Clone, Debug, Serialize)]
pub struct WellCase {
    pub case: u8,
    pub from: u32,
    pub to: u32,
    /// The line conditions' name, and their temperature (K) and pressure (Pa) in this case.
    pub cond: String,
    pub t: f64,
    pub pressure: f64,
    pub rho_f: f64,
    /// The frequency ratio, the von Mises stress, the pressure rating.
    pub ratio: f64,
    pub vm: f64,
    pub p_rating: f64,
    /// The largest of the case's ratios to its limits (f_s/f_n to the rule's limit, the steady
    /// stress to 1.5 S, the cyclic stress to the fatigue limit, the pressure to the rating).
    pub util: f64,
    pub pass: Option<bool>,
}

impl Thermowell {
    /// The outside diameter at a distance x from the root.
    pub fn d_at(&self, x: f64) -> f64 {
        match self.shape {
            WellShape::Straight => self.root,
            WellShape::Tapered => self.root + (self.tip - self.root) * (x / self.length).clamp(0.0, 1.0),
            WellShape::Stepped => if x < self.step { self.root } else { self.tip },
        }
    }

    /// The data must make a well: what is wrong with it, if anything.
    pub fn check_data(&self) -> Result<(), String> {
        let fin = |v: f64| v.is_finite();
        let all = [self.length, self.root, self.tip, self.bore, self.step, self.shield, self.tip_t, self.fillet, self.fillet_step, self.e, self.rho_m, self.allow, self.fatigue, self.e_ref, self.fe, self.sensor, self.rho_s, self.mount_k, self.velocity, self.rho_f, self.visc, self.pressure, self.st, self.cd, self.cl, self.cdi, self.ca, self.damping, self.limit];
        if !all.iter().all(|v| fin(*v) && *v >= 0.0) {
            return Err(format!("The thermowell {} needs numbers of 0 or more.", self.name));
        }
        if !(self.length > 0.0 && self.root > 0.0 && self.tip > 0.0 && self.e > 0.0 && self.rho_m > 0.0 && self.st > 0.0 && self.limit > 0.0 && self.visc > 0.0 && self.fe > 0.0) {
            return Err(format!("The thermowell {} needs a length, its diameters, the material's modulus and density, a viscosity, a Strouhal number, a frequency limit and an environment factor above 0.", self.name));
        }
        // 0.7.22: no damping gave infinite stresses at resonance, and an unexplained fail.
        if self.damping <= 0.0 {
            return Err(format!("The thermowell {} needs a damping ratio above 0 (0.0005 is typical).", self.name));
        }
        if self.bore >= self.tip.min(self.root) {
            return Err(format!("The thermowell {}'s bore must be smaller than its outside diameters.", self.name));
        }
        if self.shield >= self.length || (self.shape == WellShape::Stepped && !(self.step > 0.0 && self.step < self.length)) {
            return Err(format!("The thermowell {}'s shielded length (and a stepped well's step) must be within its length.", self.name));
        }
        Ok(())
    }

    /// The mounting factor H_c on the beam model's frequency (1 for a spring, which is in the model).
    pub fn hc(&self) -> f64 {
        let al = self.root / self.length;
        match self.mount {
            Mount::Stiffness => 1.0,
            Mount::Threaded => 1.0 - 0.9 * al,
            Mount::Welded => 1.0 - 0.61 * al / (1.0 + 1.5 * self.fillet / self.root).powi(2),
        }
    }

    /// The stress concentration at the root (`at_step` false) or at the step.
    pub fn kt(&self, at_step: bool) -> f64 {
        if !at_step && self.mount == Mount::Threaded {
            return 2.3;
        }
        let (d, b) = if at_step { (self.tip, self.fillet_step) } else { (self.root, self.fillet) };
        if b > 0.0 && d / b < 33.0 { 1.1 + 0.033 * d / b } else { 2.2 }
    }
}

const PI: f64 = std::f64::consts::PI;

/// Poisson's ratio for the shear modulus G = E / (2 (1 + ν)).
const NU: f64 = 0.3;

/// The Strouhal number of a cylinder from the Reynolds number, by the correlation of ASME PTC 19.3
/// TW: 0.22 (1 − 22/Re) from 22 to 1300; 0.213 − 0.0248 R² + 0.0095 R³ (R = log₁₀(Re/1300)) to
/// 5 × 10⁵; 0.22 above. Outside 22 to 5 × 10⁷, 0.22 and false.
pub fn strouhal(re: f64) -> (f64, bool) {
    if !(re.is_finite() && re >= 22.0) {
        return (0.22, false);
    }
    if re < 1300.0 {
        (0.22 * (1.0 - 22.0 / re), true)
    } else if re < 5e5 {
        let r = (re / 1300.0).log10();
        (0.213 - 0.0248 * r * r + 0.0095 * r * r * r, true)
    } else {
        (0.22, re < 5e7)
    }
}

/// The number of beam elements along the well.
const N_EL: usize = 60;

/// Solves A x = b (dense, partial pivoting). A is n × n row-major.
fn solve_dense(a: &[f64], b: &[f64], n: usize) -> Vec<f64> {
    let mut m = a.to_vec();
    let mut x = b.to_vec();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| m[i * n + c].abs().total_cmp(&m[j * n + c].abs())).unwrap_or(c);
        if p != c {
            for k in 0..n {
                m.swap(c * n + k, p * n + k);
            }
            x.swap(c, p);
        }
        let piv = m[c * n + c];
        for r in c + 1..n {
            let f = m[r * n + c] / piv;
            if f != 0.0 {
                for k in c..n {
                    m[r * n + k] -= f * m[c * n + k];
                }
                x[r] -= f * x[c];
            }
        }
    }
    for c in (0..n).rev() {
        let mut s = x[c];
        for k in c + 1..n {
            s -= m[c * n + k] * x[k];
        }
        x[c] = s / m[c * n + c];
    }
    x
}

/// The shear coefficient of a hollow circle (Cowper): 6 (1 + ν)(1 + m²)² / ((7 + 6ν)(1 + m²)² +
/// (20 + 12ν) m²), m = d / D.
pub fn shear_coef(d: f64, bore: f64) -> f64 {
    let m2 = (bore / d).powi(2);
    6.0 * (1.0 + NU) * (1.0 + m2).powi(2) / ((7.0 + 6.0 * NU) * (1.0 + m2).powi(2) + (20.0 + 12.0 * NU) * m2)
}

/// The well's lowest natural frequency (Hz) with the given fluid density for the added mass: the
/// Timoshenko beam, with the mounting's spring (not H_c).
pub fn natural_frequency(w: &Thermowell, rho_f: f64) -> f64 {
    frequency(w, rho_f, true, true)
}

/// As `natural_frequency` without shear and rotary inertia (the Euler–Bernoulli beam): for the
/// benchmarks of simple bending.
pub fn natural_frequency_eb(w: &Thermowell, rho_f: f64) -> f64 {
    frequency(w, rho_f, false, true)
}

fn frequency(w: &Thermowell, rho_f: f64, timoshenko: bool, spring: bool) -> f64 {
    let h = w.length / N_EL as f64;
    // Unknowns: deflection and rotation at nodes 0..N; node 0's deflection is held, its rotation
    // too unless the mounting is a spring.
    let nd = 2 * (N_EL + 1);
    let mut k = vec![0.0; nd * nd];
    let mut mm = vec![0.0; nd * nd];
    let g = w.e / (2.0 * (1.0 + NU));
    for el in 0..N_EL {
        let xm = (el as f64 + 0.5) * h;
        let d = w.d_at(xm);
        let i = PI / 64.0 * (d.powi(4) - w.bore.powi(4));
        let a = PI / 4.0 * (d * d - w.bore * w.bore);
        let wet = xm >= w.shield;
        let m = w.rho_m * a + w.rho_s * PI * w.bore * w.bore / 4.0 + if wet { w.ca * rho_f * PI * d * d / 4.0 } else { 0.0 };
        // Shear: Φ = 12 EI / (κ G A h²) (0 for simple bending); rotary inertia ρ_m I.
        let phi = if timoshenko { 12.0 * w.e * i / (shear_coef(d, w.bore) * g * a * h * h) } else { 0.0 };
        let ei = w.e * i / ((1.0 + phi) * h.powi(3));
        let ke = [12.0, 6.0 * h, -12.0, 6.0 * h, 6.0 * h, (4.0 + phi) * h * h, -6.0 * h, (2.0 - phi) * h * h, -12.0, -6.0 * h, 12.0, -6.0 * h, 6.0 * h, (2.0 - phi) * h * h, -6.0 * h, (4.0 + phi) * h * h];
        // The consistent mass of the Timoshenko element (translation, and rotation of the section),
        // which with Φ = 0 is the simple beam's.
        let p2 = phi * phi;
        let t = m * h / (1.0 + phi).powi(2);
        let (t1, t2, t3, t4) = (13.0 / 35.0 + 7.0 * phi / 10.0 + p2 / 3.0, (11.0 / 210.0 + 11.0 * phi / 120.0 + p2 / 24.0) * h, 9.0 / 70.0 + 3.0 * phi / 10.0 + p2 / 6.0, (13.0 / 420.0 + 3.0 * phi / 40.0 + p2 / 24.0) * h);
        let (t5, t6) = ((1.0 / 105.0 + phi / 60.0 + p2 / 120.0) * h * h, (1.0 / 140.0 + phi / 60.0 + p2 / 120.0) * h * h);
        let me = [t1, t2, t3, -t4, t2, t5, t4, -t6, t3, t4, t1, -t2, -t4, -t6, -t2, t5];
        let rf = if timoshenko { w.rho_m * i / ((1.0 + phi).powi(2) * h) } else { 0.0 };
        let (r1, r2, r3, r4) = (1.2, (0.1 - phi / 2.0) * h, (2.0 / 15.0 + phi / 6.0 + p2 / 3.0) * h * h, (-1.0 / 30.0 - phi / 6.0 + p2 / 6.0) * h * h);
        let mr = [r1, r2, -r1, r2, r2, r3, -r2, r4, -r1, -r2, r1, -r2, r2, r4, -r2, r3];
        for r in 0..4 {
            for c in 0..4 {
                let (gr, gc) = (2 * el + r, 2 * el + c);
                k[gr * nd + gc] += ei * ke[r * 4 + c];
                mm[gr * nd + gc] += t * me[r * 4 + c] + rf * mr[r * 4 + c];
            }
        }
    }
    // The sensor at the tip, the mounting at the root.
    mm[(nd - 2) * nd + nd - 2] += w.sensor;
    let rigid = !spring || w.mount != Mount::Stiffness || w.mount_k <= 0.0;
    if !rigid {
        k[nd + 1] += w.mount_k;
    }
    let free: Vec<usize> = (0..nd).filter(|&j| j != 0 && !(rigid && j == 1)).collect();
    let n = free.len();
    let sub = |g: &[f64]| -> Vec<f64> { let mut s = vec![0.0; n * n]; for (a, &i) in free.iter().enumerate() { for (b, &j) in free.iter().enumerate() { s[a * n + b] = g[i * nd + j]; } } s };
    let (ks, ms) = (sub(&k), sub(&mm));
    let mul = |a: &[f64], x: &[f64]| -> Vec<f64> { (0..n).map(|r| (0..n).map(|c| a[r * n + c] * x[c]).sum()).collect() };
    // Inverse iteration: x ← K⁻¹ M x converges to the lowest mode; λ by the Rayleigh quotient.
    let mut x: Vec<f64> = (0..n).map(|j| if j % 2 == 0 { (j + 1) as f64 } else { 0.0 }).collect();
    let mut lam = 0.0;
    for _ in 0..300 {
        let y = solve_dense(&ks, &mul(&ms, &x), n);
        let norm = y.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-300);
        x = y.iter().map(|v| v / norm).collect();
        let kx = mul(&ks, &x);
        let mx = mul(&ms, &x);
        let l = x.iter().zip(&kx).map(|(a, b)| a * b).sum::<f64>() / x.iter().zip(&mx).map(|(a, b)| a * b).sum::<f64>();
        if (l - lam).abs() <= 1e-14 * l.abs() {
            lam = l;
            break;
        }
        lam = l;
    }
    lam.max(0.0).sqrt() / (2.0 * PI)
}

/// The bending moment at x from a load per length `q coef D(ξ)` on the wetted part beyond x.
fn moment(w: &Thermowell, q: f64, coef: f64, x: f64) -> f64 {
    // M(x) = ∫ₓᴸ load(ξ) (ξ − x) dξ, Simpson's rule on each piece between the shield's edge and
    // a step (exact: on each piece the integrand is a polynomial of degree 2 at most).
    let simpson = |a: f64, b: f64| -> f64 {
        if b <= a {
            return 0.0;
        }
        let mid = 0.5 * (a + b);
        // The load on the piece, from its inside (a step's diameter changes at the piece's ends).
        let f = |xi: f64, at: f64| q * coef * w.d_at(at) * (xi - x);
        (b - a) / 6.0 * (f(a, a + 1e-12 * (b - a).max(1e-12)) + 4.0 * f(mid, mid) + f(b, b - 1e-12 * (b - a).max(1e-12)))
    };
    let a = x.max(w.shield);
    let mut cuts = vec![a];
    if w.shape == WellShape::Stepped && w.step > a && w.step < w.length {
        cuts.push(w.step);
    }
    cuts.push(w.length);
    cuts.windows(2).map(|c| simpson(c[0], c[1])).sum()
}

/// The bending stress at x (just past a step, on the smaller section).
fn stress_at(w: &Thermowell, q: f64, coef: f64, x: f64) -> f64 {
    let d = w.d_at(x);
    let i = PI / 64.0 * (d.powi(4) - w.bore.powi(4));
    moment(w, q, coef, x) * d / 2.0 / i
}

/// The bending stress along the well: (largest, where from the root, at the root).
fn bending(w: &Thermowell, q: f64, coef: f64) -> (f64, f64, f64) {
    let n = 400;
    let h = w.length / n as f64;
    let root = stress_at(w, q, coef, 0.0);
    let (mut best, mut at) = (root, 0.0);
    for k in 1..n {
        let x = k as f64 * h;
        let s = stress_at(w, q, coef, x);
        if s > best {
            (best, at) = (s, x);
        }
    }
    (best, at, root)
}

/// The dynamic factor of ASME PTC 19.3 TW: 1 / |1 − r²|, and 1 / (2ζ) for r from 0.8 to 1.2.
pub fn dyn_factor(r: f64, zeta: f64) -> f64 {
    if (0.8..=1.2).contains(&r) || (1.0 - r * r).abs() < 1e-12 { 1.0 / (2.0 * zeta) } else { 1.0 / (1.0 - r * r).abs() }
}

/// Where the well is outside the range of the standard's equations (dimensions from its scope).
fn scope(w: &Thermowell) -> Vec<String> {
    let mut s = vec![];
    let mm = |v: f64| format!("{:.1} mm", v * 1e3);
    // 0.7.22: a threaded well shorter than 0.9 of its root diameter has no mounting factor (it is 0 or
    // less), so its frequency cannot be worked out.
    if w.hc() <= 0.0 {
        s.push(format!("A threaded well this short ({} long, {} at the root) is outside the mounting factor's equation: its natural frequency cannot be worked out.", mm(w.length), mm(w.root)));
    }
    let (a, b, d, l) = (w.root, w.tip, w.bore, w.length);
    if l < 0.0635 {
        s.push(format!("The length {} is below 63.5 mm.", mm(l)));
    }
    if (b - d) / 2.0 < 0.003 {
        s.push(format!("The wall at the tip, {}, is thinner than 3 mm.", mm((b - d) / 2.0)));
    }
    if w.tip_t > 0.0 && w.tip_t < 0.003 {
        s.push(format!("The tip, {}, is thinner than 3 mm.", mm(w.tip_t)));
    }
    if l > 0.6096 {
        s.push(format!("The length {} is over 609.6 mm: the standard covers wells drilled from one bar.", mm(l)));
    }
    if w.shape != WellShape::Stepped {
        if !(0.0092..=0.0465).contains(&b) {
            s.push(format!("The tip diameter {} is outside 9.2–46.5 mm.", mm(b)));
        }
        if !(0.003175..=0.020955).contains(&d) {
            s.push(format!("The bore {} is outside 3.2–21 mm.", mm(d)));
        }
        if !(0.58..=1.0 + 1e-9).contains(&(b / a)) {
            s.push(format!("The taper B/A {:.2} is outside 0.58–1.", b / a));
        }
        if !(0.16..=0.71).contains(&(d / b)) {
            s.push(format!("The bore ratio d/B {:.2} is outside 0.16–0.71.", d / b));
        }
        if l / b < 2.0 {
            s.push(format!("The length is {:.1} tip diameters, less than 2.", l / b));
        }
    } else if (l - w.step) / l > 0.6 {
        s.push(format!("The reduced length is {:.0} % of the length, more than 60 %.", (l - w.step) / l * 100.0));
    }
    s
}

/// The shedding frequency St(V) V / B and the Strouhal number at a velocity.
fn shed(w: &Thermowell, rho_f: f64, v: f64) -> (f64, f64) {
    let b = w.tip.min(w.root);
    let st = if w.st_auto { strouhal(rho_f * v * b / w.visc).0 } else { w.st };
    (st * v / b, st)
}

/// Checks a thermowell with the given pressure and fluid density.
pub fn check_with(w: &Thermowell, pressure: f64, rho_f: f64) -> ThermowellCheck {
    let b = w.tip.min(w.root);
    let reynolds = rho_f * w.velocity * b / w.visc;
    let (fs, st) = shed(w, rho_f, w.velocity);
    let mut notes = vec![];
    if w.st_auto && !strouhal(reynolds).1 {
        notes.push(format!("The Reynolds number {reynolds:.3e} is outside the Strouhal correlation's range (22 to 5 × 10⁷): St 0.22 is used."));
    }
    let hc = w.hc();
    let fn_beam = frequency(w, rho_f, true, true);
    let fn_ = hc * fn_beam;
    let ratio = if fn_ > 0.0 { fs / fn_ } else { f64::INFINITY };
    let q = 0.5 * rho_f * w.velocity * w.velocity;
    let (steady, steady_at, steady_root) = bending(w, q, w.cd);
    let (amp_lift, amp_drag) = (dyn_factor(ratio, w.damping), dyn_factor(2.0 * ratio, w.damping));
    let cyclic_lift = bending(w, q, w.cl).0 * amp_lift;
    let cyclic_drag = bending(w, q, w.cdi).0 * amp_drag;
    // The checked sections: the root, and just past a step.
    let stepped = w.shape == WellShape::Stepped;
    let places: Vec<(f64, bool)> = if stepped { vec![(0.0, false), (w.step, true)] } else { vec![(0.0, false)] };
    let (kt_root, kt_step) = (w.kt(false), if stepped { w.kt(true) } else { 0.0 });
    let steady_step = if stepped { stress_at(w, q, w.cd, w.step) } else { 0.0 };
    let worst = |f: &dyn Fn(f64, bool) -> f64| places.iter().map(|&(x, s)| (f(x, s), x)).fold((0.0f64, 0.0), |a, b| if b.0 > a.0 { b } else { a });
    let (cyclic, cyclic_at) = worst(&|x, s| w.kt(s) * ((stress_at(w, q, w.cdi, x) * amp_drag).powi(2) + (stress_at(w, q, w.cl, x) * amp_lift).powi(2)).sqrt());
    // Pressure with the steady bending: σ_r = P, σ_t = P (1 + q)/(1 − q), σ_a = P/(1 − q), q = (d/D)².
    let (vm, vm_at) = worst(&|x, _| {
        let qd = (w.bore / w.d_at(x)).powi(2);
        let (sr, stt, sa) = (pressure, pressure * (1.0 + qd) / (1.0 - qd), pressure / (1.0 - qd));
        let sm = stress_at(w, q, w.cd, x) + sa;
        (((sm - sr).powi(2) + (sm - stt).powi(2) + (stt - sr).powi(2)) / 2.0).sqrt()
    });
    let ft = if w.e_ref > 0.0 { w.e / w.e_ref } else { 1.0 };
    let fatigue_allow = ft * w.fe * w.fatigue;
    let vm_allow = 1.5 * w.allow;
    // The in-line resonance: the velocity where 2 f_s = f_n (by bisection: St may vary with V).
    let v_ir = if fn_ > 0.0 {
        let g = |v: f64| 2.0 * shed(w, rho_f, v).0 - fn_;
        let mut hi = fn_ * b / (2.0 * 0.1);
        while g(hi) < 0.0 && hi < 1e6 {
            hi *= 2.0;
        }
        let mut lo = 0.0;
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if g(mid) < 0.0 { lo = mid } else { hi = mid }
        }
        0.5 * (lo + hi)
    } else {
        0.0
    };
    let q_ir = 0.5 * rho_f * v_ir * v_ir;
    let cyclic_ir = worst(&|x, s| w.kt(s) * stress_at(w, q_ir, w.cdi, x) / (2.0 * w.damping)).0;
    let scruton = if rho_f > 0.0 { PI * PI * w.damping * (w.rho_m / rho_f) * (1.0 - (w.bore / b).powi(2)) } else { f64::INFINITY };
    let (rule, upper, band, freq_pass) = match w.rule {
        FreqRule::Limit => (format!("f_s / f_n at most {:.2} (your limit).", w.limit), w.limit, false, ratio <= w.limit),
        FreqRule::Ptc if reynolds < 1e5 && scruton > 2.5 => ("Scruton number over 2.5 at a Reynolds number below 10⁵ (a light gas): f_s / f_n below 0.8.".into(), 0.8, false, ratio < 0.8),
        // 0.7.24: with no fatigue limit given, the in-line band cannot be allowed (it was, as if the
        // cyclic stress were known to be low): the strict rule applies.
        FreqRule::Ptc if w.fatigue > 0.0 && cyclic_ir <= fatigue_allow => ("The cyclic stress at the in-line resonance is within the fatigue limit: f_s / f_n below 0.4, or between 0.6 and 0.8.".into(), 0.8, true, ratio < 0.4 || (ratio > 0.6 && ratio < 0.8)),
        FreqRule::Ptc => ("The cyclic stress at the in-line resonance is over the fatigue limit, so the well may not pass through it: f_s / f_n below 0.4.".into(), 0.4, true, ratio < 0.4),
    };
    // The thinnest wall: the smallest outside diameter.
    let dmin = w.root.min(w.tip);
    let hoop = 2.0 * pressure * dmin * dmin / (dmin * dmin - w.bore * w.bore);
    let p_shank = 0.66 * w.allow * (2.167 / (2.0 * b / (b - w.bore)) - 0.0833);
    let p_tip = if w.tip_t > 0.0 { w.allow / 0.13 * (w.tip_t / w.bore).powi(2) } else { 0.0 };
    let p_rating = if p_tip > 0.0 { p_shank.min(p_tip) } else { p_shank };
    let press_pass = w.allow <= 0.0 || pressure <= p_rating;
    if !freq_pass {
        notes.push(format!("The shedding frequency is {ratio:.2} of the natural frequency, which the rule does not allow: shorten the well, make it stiffer, or add a support collar."));
    }
    if (0.8..1.25).contains(&ratio) || (0.8..1.25).contains(&(2.0 * ratio)) {
        notes.push("Near resonance the cyclic stress depends almost wholly on the damping ratio, which is uncertain: the stress shown is not reliable there.".into());
    }
    if w.allow > 0.0 && vm > vm_allow {
        notes.push("The steady stress from the drag and the pressure is above 1.5 S.".into());
    }
    if w.fatigue > 0.0 && cyclic > fatigue_allow {
        notes.push("The cyclic stress is above the fatigue limit.".into());
    }
    if !press_pass {
        notes.push("The pressure is above the well's pressure rating.".into());
    }
    if w.allow > 0.0 && w.tip_t <= 0.0 {
        notes.push("The tip's thickness is not given: its pressure rating is not checked.".into());
    }
    // 0.7.24: a check that could not be made is not a pass. A check that fails is a fail; otherwise,
    // with anything missing or outside the equations' range, the well is not checked.
    let scope_notes = scope(w);
    let mut missing: Vec<String> = vec![];
    if w.fatigue <= 0.0 {
        missing.push("No fatigue limit: the cyclic stress is not checked.".into());
    }
    if w.allow <= 0.0 {
        missing.push("No allowable stress: the steady stress and the pressure rating are not checked.".into());
    } else if w.tip_t <= 0.0 {
        missing.push("No tip thickness: the tip's pressure rating is not checked.".into());
    }
    if !scope_notes.is_empty() {
        missing.push("Outside the range the equations cover (see the notes on the range).".into());
    }
    let fails = !freq_pass || (w.allow > 0.0 && vm > vm_allow) || (w.fatigue > 0.0 && cyclic > fatigue_allow) || !press_pass;
    let pass = if fails { Some(false) } else if missing.is_empty() { Some(true) } else { None };
    let vmax = (1.5 * w.velocity).max(1e-6);
    let sweep = (0..=60).map(|k| { let v = vmax * k as f64 / 60.0; [v, shed(w, rho_f, v).0] }).collect();
    ThermowellCheck {
        name: w.name.clone(), node: w.node, pressure, rho_f, reynolds, st, fs, fn_beam, hc, fn_, ratio, rule, upper, band, freq_pass,
        steady, steady_at, steady_root, steady_step, vm, vm_at, vm_allow, cyclic_lift, cyclic_drag, amp_lift, amp_drag, kt_root, kt_step, cyclic, cyclic_at, fatigue_allow,
        v_ir, cyclic_ir, hoop, p_shank, p_tip, p_rating, scruton, allow: w.allow, fatigue: w.fatigue, pass, missing, notes, scope: scope_notes, sweep,
        case: 0, from: 0, to: 0, cases: vec![],
    }
}

/// Checks a thermowell with its own pressure and fluid density.
pub fn check(w: &Thermowell) -> ThermowellCheck {
    check_with(w, w.pressure, w.rho_f)
}

/// A check's ratios to its limits (those that are given): f_s/f_n to the rule's limit, the
/// steady stress to 1.5 S, the pressure to the rating, the cyclic stress to the fatigue limit.
fn ratios(r: &ThermowellCheck) -> Vec<f64> {
    let mut u = vec![if r.upper > 0.0 { r.ratio / r.upper } else { 0.0 }];
    if r.allow > 0.0 {
        u.push(r.vm / r.vm_allow);
        if r.p_rating > 0.0 {
            u.push(r.pressure / r.p_rating);
        }
    }
    if r.fatigue > 0.0 && r.fatigue_allow > 0.0 {
        u.push(r.cyclic / r.fatigue_allow);
    }
    u
}

/// The model's thermowells, checked. A well linked to a node is checked for every element at the
/// node and every operating case the model uses (0.8.2; it took the first element and case 1
/// only): each with that element's line pressure in the case and its pipe's contents density.
/// The well's velocity, modulus, allowable stress and fatigue limit are its own inputs, the same
/// in every case. The governing check is the worst: a fail before a pass, then the largest ratio
/// to a limit (the earlier case on a tie); its values are the result, and every check is listed
/// in `cases`. It is not a pass unless every case passes; it is warned of when it reaches past
/// the pipe's bore.
pub fn check_all(m: &crate::model::Model) -> Vec<ThermowellCheck> {
    let used = crate::cases::used(m);
    m.thermowells.iter().map(|w| {
        let els: Vec<&crate::model::Element> = if w.node == 0 { vec![] } else { m.elements.iter().filter(|e| e.from == w.node || e.to == w.node).collect() };
        if els.is_empty() {
            return check(w);
        }
        // Every (element, case) check, the governing one and its check.
        let mut all: Vec<(WellCase, ThermowellCheck, bool, f64)> = vec![];
        for e in &els {
            let cond = m.cond(e.cond);
            let pipe = m.pipes.iter().find(|x| x.id == e.pipe);
            // 0.7.19: a line with no contents density given keeps the well's own (it checked at zero load).
            let line_rho = pipe.map_or(0.0, |x| x.fluid_rho);
            let rho = if line_rho > 0.0 { line_rho } else { w.rho_f };
            for (i, _) in used.iter().enumerate().filter(|x| *x.1) {
                let p = cond.map_or(w.pressure, |c| c.p[i]);
                let r = check_with(w, p, rho);
                let u = ratios(&r);
                let c = WellCase { case: i as u8 + 1, from: e.from, to: e.to, cond: cond.map_or(String::new(), |c| c.name.clone()), t: cond.map_or(0.0, |c| c.t[i]), pressure: p, rho_f: rho, ratio: r.ratio, vm: r.vm, p_rating: r.p_rating, util: u.iter().copied().fold(0.0, f64::max), pass: r.pass };
                all.push((c, r, line_rho > 0.0, u.iter().sum::<f64>()));
            }
        }
        // Worst first: a fail, then the largest ratio, then (on a tie, as when the frequency
        // ratio, the same in every case, is the largest) the largest sum of the ratios.
        let key = |x: &(WellCase, ThermowellCheck, bool, f64)| (x.0.pass == Some(false), x.0.util, x.3);
        let mut gi = 0;
        for k in 1..all.len() {
            let (a, b) = (key(&all[k]), key(&all[gi]));
            let more = |x: f64, y: f64| x > y * (1.0 + 1e-12) + 1e-300;
            if (a.0 && !b.0) || (a.0 == b.0 && (more(a.1, b.1) || ((a.1 - b.1).abs() <= 1e-12 * b.1.abs() && more(a.2, b.2)))) {
                gi = k;
            }
        }
        let cases: Vec<WellCase> = all.iter().map(|x| x.0.clone()).collect();
        let (gc, mut r, own_rho, _) = all.swap_remove(gi);
        let several = cases.len() > 1;
        r.pass = if cases.iter().any(|c| c.pass == Some(false)) { Some(false) } else if cases.iter().all(|c| c.pass == Some(true)) { Some(true) } else { None };
        let which = format!("case {} on element {}–{}", gc.case, gc.from, gc.to);
        r.notes.insert(0, if own_rho {
            format!("Pressure and fluid density from the line at node {} ({which}).", w.node)
        } else {
            format!("Pressure from the line at node {} ({which}); its pipe has no contents density, so the well's own fluid density is used.", w.node)
        });
        if several {
            let list: Vec<String> = cases.iter().map(|c| format!("{}–{} case {}", c.from, c.to, c.case)).collect();
            r.notes.insert(1, format!("Checked in every operating case the model uses, for each element at node {} ({}): {which} governs. The well's velocity, modulus, allowable stress and fatigue limit are its own, the same in every case: give them for the hottest case.", w.node, list.join(", ")));
        }
        let ge = els.iter().find(|e| e.from == gc.from && e.to == gc.to).unwrap_or(&els[0]);
        if let Some(pp) = m.pipes.iter().find(|x| x.id == ge.pipe) {
            let id = pp.od - 2.0 * pp.wall;
            if w.length - w.shield > id {
                r.notes.push(format!("The wetted length {:.0} mm is more than the pipe's bore {:.0} mm.", (w.length - w.shield) * 1e3, id * 1e3));
            }
        }
        r.case = gc.case;
        r.from = gc.from;
        r.to = gc.to;
        r.cases = cases;
        r
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_inputs_are_not_a_pass() {
        // 0.7.24: with no fatigue limit the in-line band was allowed as if the cyclic stress were
        // known to be low, and no allowable skipped the steady and pressure checks: the well passed.
        let m = crate::examples::get("twworked").unwrap();
        let full = check(&m.thermowells[0]);
        assert_eq!(full.pass, Some(true), "{:?} {:?}", full.missing, full.scope);
        let no_fatigue = check(&Thermowell { fatigue: 0.0, ..m.thermowells[0].clone() });
        assert!(no_fatigue.pass.is_none() && no_fatigue.missing.iter().any(|x| x.contains("fatigue")));
        let no_allow = check(&Thermowell { allow: 0.0, ..m.thermowells[0].clone() });
        assert!(no_allow.pass.is_none() && no_allow.missing.iter().any(|x| x.contains("allowable")));
        // Without a fatigue limit the strict rule applies: a ratio in the 0.6–0.8 band is a fail.
        let w = Thermowell { rule: FreqRule::Ptc, fatigue: 0.0, ..m.thermowells[0].clone() };
        let r = check(&w);
        assert_eq!(r.upper, 0.4, "{}", r.rule);
    }

    #[test]
    fn no_damping_is_refused_and_a_stub_threaded_well_is_explained() {
        // 0.7.22: both gave an infinite ratio and a fail with no reason.
        let w = Thermowell { damping: 0.0, ..Default::default() };
        assert!(w.check_data().unwrap_err().contains("damping"));
        let stub = Thermowell { mount: Mount::Threaded, length: 0.02, root: 0.025, tip: 0.02, bore: 0.0066, ..Default::default() };
        assert!(stub.hc() <= 0.0);
        assert!(check(&stub).scope.iter().any(|s| s.contains("mounting factor")), "{:?}", check(&stub).scope);
        // A file without damping opens with the typical value.
        let mut m = crate::examples::get("thermowells").unwrap();
        m.thermowells[0].damping = 0.0;
        let (m2, warn) = crate::model::from_json(&crate::model::to_json(&m)).unwrap();
        assert!(m2.thermowells.len() == m.thermowells.len() && m2.thermowells[0].damping == 0.0005 && warn.iter().any(|w| w.contains("damping")));
    }

    #[test]
    fn a_well_on_a_line_with_no_contents_density_keeps_its_own() {
        let mut m = crate::examples::get("steam").expect("steam");
        let n = m.thermowells.len();
        assert!(n > 0);
        for p in &mut m.pipes { p.fluid_rho = 0.0; }
        let alone = check(&m.thermowells[0]);
        let linked = &check_all(&m)[0];
        assert!(m.thermowells[0].rho_f > 0.0 && linked.rho_f == m.thermowells[0].rho_f, "{}", linked.rho_f);
        assert!(linked.steady > 0.0 && (linked.steady - alone.steady).abs() / alone.steady < 0.5, "{} {}", linked.steady, alone.steady);
        assert!(linked.notes[0].contains("no contents density"));
    }

    #[test]
    fn a_linked_well_is_checked_in_every_operating_case_and_for_each_element() {
        // 0.8.2: a linked well took the first element at its node and case 1 only. The steam line
        // at 20 bar in case 1 and 60 bar in case 2 (both used): case 2's pressure gives the larger
        // steady stress and pressure ratio, so case 2 governs, with that pressure.
        let mut m = crate::examples::get("steam").expect("steam");
        let w = m.thermowells[0].clone();
        assert!(w.node != 0 && w.allow > 0.0);
        let at: Vec<u32> = m.elements.iter().filter(|e| e.from == w.node || e.to == w.node).map(|e| e.cond).collect();
        for c in &mut m.conds {
            c.p[0] = 20e5;
            c.p[1] = 60e5;
            c.t[1] = c.t[0] + 20.0;
        }
        let r = &check_all(&m)[0];
        let used = crate::cases::used(&m).iter().filter(|u| **u).count();
        assert_eq!(r.cases.len(), used * at.len(), "{:?}", r.cases);
        assert_eq!(r.case, 2, "{:?}", r.cases);
        assert_eq!(r.pressure, 60e5);
        // By hand: the same well at 60 bar on its own gives the same stress.
        let alone = check_with(&w, 60e5, r.rho_f);
        assert!((r.vm - alone.vm).abs() <= 1e-9 * alone.vm && r.vm > r.cases[0].vm, "{} {}", r.vm, r.cases[0].vm);
        assert!(r.notes.iter().any(|n| n.contains("case 2 on element") && n.contains("governs")), "{:?}", r.notes);
        // A pressure over the rating in case 2 only: the well fails, in case 2, though case 1 passes.
        for c in &mut m.conds {
            c.p[1] = 2.0 * r.p_rating;
        }
        let r = &check_all(&m)[0];
        assert_eq!(r.case, 2);
        assert_eq!(r.pass, Some(false));
        assert!(r.cases.iter().any(|c| c.case == 1 && c.pass != Some(false)));
        // Two elements at the node with different line conditions: the one with the higher
        // pressure governs, named by its ends.
        let mut m = crate::examples::get("steam").expect("steam");
        let node = m.thermowells[0].node;
        let mut hot = m.conds[0].clone();
        hot.id = m.next;
        hot.name = "Hot".into();
        hot.p = [0.0; crate::model::N_OPE];
        hot.p[0] = 80e5;
        m.next += 1;
        m.conds.push(hot.clone());
        for c in m.conds.iter_mut().filter(|c| c.id != hot.id) {
            c.p = [0.0; crate::model::N_OPE];
            c.p[0] = 10e5;
        }
        let e = m.elements.iter_mut().filter(|e| e.from == node || e.to == node).nth(1).expect("two elements at the well's node");
        e.cond = hot.id;
        let (from, to) = (e.from, e.to);
        let r = &check_all(&m)[0];
        assert_eq!((r.from, r.to, r.case, r.pressure), (from, to, 1, 80e5), "{:?}", r.cases);
        assert!(r.cases.iter().any(|c| c.cond == "Hot") && r.cases.iter().any(|c| c.cond != "Hot"));
        // On its own: one check, no cases.
        let r = check(&m.thermowells[0]);
        assert!(r.case == 0 && r.cases.is_empty());
    }

    #[test]
    fn a_straight_cantilever_matches_beam_theory_and_bad_data_is_refused() {
        let w = Thermowell { shape: WellShape::Straight, length: 0.2, root: 0.025, tip: 0.025, bore: 0.0066, rho_f: 0.0, ..Default::default() };
        let i = PI / 64.0 * (0.025f64.powi(4) - 0.0066f64.powi(4));
        let m = 8000.0 * PI / 4.0 * (0.025f64.powi(2) - 0.0066f64.powi(2));
        let exact = 1.875_104_068_711_96f64.powi(2) / (2.0 * PI * 0.04) * (186e9 * i / m).sqrt();
        let f = natural_frequency_eb(&w, 0.0);
        assert!((f - exact).abs() / exact < 1e-6, "{f} {exact}");
        // Shear and rotary inertia lower it a little at L/D 8.
        let ft = natural_frequency(&w, 0.0);
        assert!(ft < f && ft > 0.97 * f, "{ft} {f}");
        assert!(w.check_data().is_ok());
        assert!(Thermowell { bore: 0.03, ..w.clone() }.check_data().is_err());
        assert!(Thermowell { shield: 0.3, ..w.clone() }.check_data().is_err());
        assert!(Thermowell { visc: 0.0, ..w.clone() }.check_data().is_err());
        assert!(Thermowell { fe: 0.0, ..w.clone() }.check_data().is_err());
        assert!(Thermowell { shape: WellShape::Stepped, step: 0.0, ..w }.check_data().is_err());
    }

    #[test]
    fn a_stepped_well_is_most_stressed_just_past_its_step() {
        // 0.2 m, 32 mm for the first 0.08 m then 16 mm: at the step M = q Cd B (L − s)² / 2 on the
        // small section, larger than at the root, where M = q Cd (A s²/2 + B (L² − s²)/2).
        let w = Thermowell { shape: WellShape::Stepped, length: 0.2, root: 0.032, tip: 0.016, step: 0.08, bore: 0.0066, rho_f: 1000.0, velocity: 5.0, ..Default::default() };
        let c = check(&w);
        let q = 0.5 * 1000.0 * 25.0;
        let ii = |d: f64| PI / 64.0 * (d.powi(4) - 0.0066f64.powi(4));
        let at_step = q * 1.4 * 0.016 * 0.12f64.powi(2) / 2.0 * 0.008 / ii(0.016);
        let at_root = q * 1.4 * (0.032 * 0.08f64.powi(2) / 2.0 + 0.016 * (0.04 - 0.08f64.powi(2)) / 2.0) * 0.016 / ii(0.032);
        assert!((c.steady - at_step).abs() / at_step < 1e-3 && (c.steady_at - 0.08).abs() < 1e-3, "{} {} {}", c.steady, at_step, c.steady_at);
        assert!((c.steady_root - at_root).abs() / at_root < 1e-9, "{} {}", c.steady_root, at_root);
        assert!(c.steady > c.steady_root);
        // The cyclic and von Mises stresses are checked at the step too.
        assert!((c.cyclic_at - 0.08).abs() < 1e-12 && (c.vm_at - 0.08).abs() < 1e-12);
    }

    #[test]
    fn the_rules_mounting_and_older_files() {
        // Strouhal: the three ranges and outside.
        assert!((strouhal(1000.0).0 - 0.22 * (1.0 - 0.022)).abs() < 1e-12);
        assert!((strouhal(1300.0).0 - 0.213).abs() < 1e-12 && strouhal(1e6) == (0.22, true) && !strouhal(10.0).1 && !strouhal(1e8).1);
        // Mounting factors and stress concentrations.
        let w = Thermowell { shape: WellShape::Straight, length: 0.2, root: 0.025, tip: 0.025, mount: Mount::Threaded, ..Default::default() };
        assert!((w.hc() - (1.0 - 0.9 * 0.125)).abs() < 1e-12 && w.kt(false) == 2.3);
        let wl = Thermowell { mount: Mount::Welded, fillet: 0.003, ..w.clone() };
        assert!((wl.hc() - (1.0 - 0.61 * 0.125 / (1.0 + 1.5 * 0.12f64).powi(2))).abs() < 1e-12 && (wl.kt(false) - (1.1 + 0.033 * 0.025 / 0.003)).abs() < 1e-12);
        assert_eq!(Thermowell { fillet: 0.0, ..wl.clone() }.kt(false), 2.2);
        // Dynamic factor: 1/(2ζ) in 0.8–1.2.
        assert_eq!(dyn_factor(0.9, 0.0005), 1000.0);
        assert!((dyn_factor(0.5, 0.0005) - 1.0 / 0.75).abs() < 1e-12);
        // The rules: a stiff short well in water passes, a slender fast one fails below 0.4 but
        // between 0.6 and 0.8 may pass if the in-line resonance stress is low.
        let ok = check(&Thermowell { rule: FreqRule::Ptc, velocity: 2.0, ..Default::default() });
        assert!(ok.freq_pass && ok.band && ok.ratio < 0.4, "{}", ok.ratio);
        // A light gas: Scruton over 2.5 and Re below 1e5 allows up to 0.8.
        let gas = check(&Thermowell { rule: FreqRule::Ptc, rho_f: 1.2, visc: 1.8e-5, velocity: 2.0, damping: 0.0005, ..Default::default() });
        assert!(gas.scruton > 2.5 && gas.reynolds < 1e5 && gas.upper == 0.8 && !gas.band, "{} {}", gas.scruton, gas.reynolds);
        // The in-line resonance velocity: 2 St V / B = f_n.
        assert!((2.0 * 0.22 * ok.v_ir / 0.022 - ok.fn_).abs() / ok.fn_ < 1e-9);
        // An older file (no new fields) keeps its old meaning: spring mounting, your limit, fixed St.
        let old: Thermowell = serde_json::from_str(r#"{"name":"TW","length":0.14,"root":0.032,"tip":0.022,"bore":0.0066,"mount_k":0,"limit":0.4,"st":0.22}"#).unwrap();
        assert!(old.mount == Mount::Stiffness && old.rule == FreqRule::Limit && !old.st_auto && old.fe == 1.0 && old.rho_s == 0.0 && old.tip_t == 0.0);
        let c = check(&old);
        assert!(c.hc == 1.0 && c.notes.iter().any(|n| n.contains("tip's thickness")));
        // The sweep runs to 1.5 V.
        assert!((c.sweep.last().unwrap()[0] - 30.0).abs() < 1e-9 && c.sweep.len() == 61);
    }
}
