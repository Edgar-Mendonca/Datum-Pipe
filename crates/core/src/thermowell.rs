//! Thermowells (0.7.9): the first module of the Instruments workspace. A wake frequency and
//! stress check by beam theory and the Strouhal relation (the owner's choice: from first
//! principles, not a standard's text, so every factor is an input and every step can be checked):
//!
//! - Vortices shed from the well at f_s = St V / B (B the tip diameter: the highest frequency
//!   along a tapered well). St is an input, 0.22 for a cylinder over the usual range.
//! - The well's lowest natural frequency f_n by a beam model of its real shape: straight, tapered
//!   or stepped, hollow; the fluid's added mass (Ca ρ π D²/4 per length on the wetted part), the
//!   sensor's mass at the tip, and the mounting's flexibility as a rotational spring at the root.
//!   Euler–Bernoulli elements with consistent mass; the lowest eigenvalue by inverse iteration.
//! - The frequency ratio f_s / f_n against a limit (an input: 0.4 keeps the in-line resonance at
//!   2 f_s below 0.8 f_n as well).
//! - Steady stress from drag, ½ ρ V² Cd D per length on the wetted part, the bending stress M c / I
//!   along the well, its largest against the allowable.
//! - Cyclic stress from the lift (Cl, across the flow, at f_s) and the in-line drag fluctuation
//!   (Cd', at 2 f_s), each amplified by the single-mode factor 1 / √((1 − r²)² + (2 ζ r)²), the
//!   larger against the fatigue limit.
//! - External pressure: the hoop stress at the bore by Lamé, 2 P D² / (D² − d²), at the thinnest
//!   wall, against the allowable.
//! - The Scruton number π² ζ m / (ρ B²) and the Reynolds number ρ V B / μ, for information.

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

/// A thermowell: its shape and material, the flow it stands in, and the coefficients and limits
/// of the check (inputs, with typical values to check against your standard).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thermowell {
    pub name: String,
    /// The node of the piping it is in (0: on its own). Linked, it takes the line's pressure (case 1)
    /// and its fluid's density, and is drawn on the pipe.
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
    /// Material: elastic modulus at temperature (Pa), density (kg/m³), the allowable stress and
    /// the fatigue limit for the cyclic stress (Pa).
    pub e: f64,
    pub rho_m: f64,
    pub allow: f64,
    pub fatigue: f64,
    /// The sensor's mass at the tip (kg).
    pub sensor: f64,
    /// The mounting's rotational stiffness at the root (N·m/rad; 0: rigid).
    pub mount_k: f64,
    /// The flow: velocity (m/s), density (kg/m³), viscosity (Pa·s), and the pressure outside (Pa).
    pub velocity: f64,
    pub rho_f: f64,
    pub visc: f64,
    pub pressure: f64,
    /// Strouhal number; drag, lift and in-line fluctuating drag coefficients; the added mass
    /// coefficient; the damping ratio; and the limit on f_s / f_n.
    pub st: f64,
    pub cd: f64,
    pub cl: f64,
    pub cdi: f64,
    pub ca: f64,
    pub damping: f64,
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
            e: 186e9,
            rho_m: 8000.0,
            allow: 138e6,
            fatigue: 48e6,
            sensor: 0.0,
            mount_k: 0.0,
            velocity: 20.0,
            rho_f: 1000.0,
            visc: 1e-3,
            pressure: 10e5,
            st: 0.22,
            cd: 1.4,
            cl: 1.0,
            cdi: 0.1,
            ca: 1.0,
            damping: 0.0005,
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
    /// Vortex shedding frequency, the well's natural frequency (Hz), and their ratio.
    pub fs: f64,
    pub fn_: f64,
    pub ratio: f64,
    pub freq_pass: bool,
    /// The largest steady stress, where (m from the root), and at the root (Pa).
    pub steady: f64,
    pub steady_at: f64,
    pub steady_root: f64,
    /// The cyclic stress amplitudes across the flow (at f_s) and in line (at 2 f_s), and their
    /// dynamic factors.
    pub cyclic_lift: f64,
    pub cyclic_drag: f64,
    pub amp_lift: f64,
    pub amp_drag: f64,
    /// The hoop stress from the outside pressure at the thinnest wall (Pa).
    pub hoop: f64,
    pub scruton: f64,
    pub allow: f64,
    pub fatigue: f64,
    pub pass: bool,
    pub notes: Vec<String>,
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
        let all = [self.length, self.root, self.tip, self.bore, self.step, self.shield, self.e, self.rho_m, self.allow, self.fatigue, self.sensor, self.mount_k, self.velocity, self.rho_f, self.visc, self.pressure, self.st, self.cd, self.cl, self.cdi, self.ca, self.damping, self.limit];
        if !all.iter().all(|v| fin(*v) && *v >= 0.0) {
            return Err(format!("The thermowell {} needs numbers of 0 or more.", self.name));
        }
        if !(self.length > 0.0 && self.root > 0.0 && self.tip > 0.0 && self.e > 0.0 && self.rho_m > 0.0 && self.st > 0.0 && self.limit > 0.0 && self.visc > 0.0) {
            return Err(format!("The thermowell {} needs a length, its diameters, the material's modulus and density, a viscosity, a Strouhal number and a frequency limit above 0.", self.name));
        }
        if self.bore >= self.tip.min(self.root) {
            return Err(format!("The thermowell {}'s bore must be smaller than its outside diameters.", self.name));
        }
        if self.shield >= self.length || (self.shape == WellShape::Stepped && !(self.step > 0.0 && self.step < self.length)) {
            return Err(format!("The thermowell {}'s shielded length (and a stepped well's step) must be within its length.", self.name));
        }
        Ok(())
    }
}

const PI: f64 = std::f64::consts::PI;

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

/// The well's lowest natural frequency (Hz) with the given fluid density for the added mass.
pub fn natural_frequency(w: &Thermowell, rho_f: f64) -> f64 {
    let h = w.length / N_EL as f64;
    // Unknowns: deflection and rotation at nodes 0..N; node 0's deflection is held, its rotation
    // too unless the mounting is flexible.
    let nd = 2 * (N_EL + 1);
    let mut k = vec![0.0; nd * nd];
    let mut mm = vec![0.0; nd * nd];
    for el in 0..N_EL {
        let xm = (el as f64 + 0.5) * h;
        let d = w.d_at(xm);
        let i = PI / 64.0 * (d.powi(4) - w.bore.powi(4));
        let a = PI / 4.0 * (d * d - w.bore * w.bore);
        let wet = xm >= w.shield;
        let m = w.rho_m * a + if wet { w.ca * rho_f * PI * d * d / 4.0 } else { 0.0 };
        let ei = w.e * i / h.powi(3);
        let ke = [12.0, 6.0 * h, -12.0, 6.0 * h, 6.0 * h, 4.0 * h * h, -6.0 * h, 2.0 * h * h, -12.0, -6.0 * h, 12.0, -6.0 * h, 6.0 * h, 2.0 * h * h, -6.0 * h, 4.0 * h * h];
        let me = [156.0, 22.0 * h, 54.0, -13.0 * h, 22.0 * h, 4.0 * h * h, 13.0 * h, -3.0 * h * h, 54.0, 13.0 * h, 156.0, -22.0 * h, -13.0 * h, -3.0 * h * h, -22.0 * h, 4.0 * h * h];
        let mf = m * h / 420.0;
        for r in 0..4 {
            for c in 0..4 {
                let (gr, gc) = (2 * el + r, 2 * el + c);
                k[gr * nd + gc] += ei * ke[r * 4 + c];
                mm[gr * nd + gc] += mf * me[r * 4 + c];
            }
        }
    }
    // The sensor at the tip, the mounting at the root.
    mm[(nd - 2) * nd + nd - 2] += w.sensor;
    let rigid = w.mount_k <= 0.0;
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

/// The bending stress along the well from a load per length `c ρ V²/2 D(x)` on the wetted part:
/// (largest, where from the root, at the root).
fn bending(w: &Thermowell, q: f64, coef: f64) -> (f64, f64, f64) {
    let n = 400;
    let h = w.length / n as f64;
    // M(x) = ∫ₓᴸ load(ξ) (ξ − x) dξ, Simpson's rule on each piece between the shield's edge and
    // a step (exact: on each piece the integrand is a polynomial of degree 2 at most).
    let simpson = |a: f64, b: f64, x: f64| -> f64 {
        if b <= a {
            return 0.0;
        }
        let mid = 0.5 * (a + b);
        // The load on the piece, from its inside (a step's diameter changes at the piece's ends).
        let f = |xi: f64, at: f64| q * coef * w.d_at(at) * (xi - x);
        (b - a) / 6.0 * (f(a, a + 1e-12 * (b - a).max(1e-12)) + 4.0 * f(mid, mid) + f(b, b - 1e-12 * (b - a).max(1e-12)))
    };
    let moment = |x: f64| -> f64 {
        let a = x.max(w.shield);
        let mut cuts = vec![a];
        if w.shape == WellShape::Stepped && w.step > a && w.step < w.length {
            cuts.push(w.step);
        }
        cuts.push(w.length);
        cuts.windows(2).map(|c| simpson(c[0], c[1], x)).sum()
    };
    let stress = |x: f64| { let d = w.d_at(x); let i = PI / 64.0 * (d.powi(4) - w.bore.powi(4)); moment(x) * d / 2.0 / i };
    let root = stress(0.0);
    let (mut best, mut at) = (root, 0.0);
    for k in 1..n {
        let x = k as f64 * h;
        // Just past a step, the smaller section.
        let s = stress(x);
        if s > best {
            (best, at) = (s, x);
        }
    }
    (best, at, root)
}

/// Checks a thermowell with the given pressure and fluid density.
pub fn check_with(w: &Thermowell, pressure: f64, rho_f: f64) -> ThermowellCheck {
    let b = w.tip.min(w.root);
    let reynolds = rho_f * w.velocity * b / w.visc;
    let fs = w.st * w.velocity / b;
    let fn_ = natural_frequency(w, rho_f);
    let ratio = if fn_ > 0.0 { fs / fn_ } else { f64::INFINITY };
    let q = 0.5 * rho_f * w.velocity * w.velocity;
    let (steady, steady_at, steady_root) = bending(w, q, w.cd);
    let amp = |r: f64| 1.0 / ((1.0 - r * r).powi(2) + (2.0 * w.damping * r).powi(2)).sqrt();
    let (amp_lift, amp_drag) = (amp(ratio), amp(2.0 * ratio));
    let cyclic_lift = bending(w, q, w.cl).0 * amp_lift;
    let cyclic_drag = bending(w, q, w.cdi).0 * amp_drag;
    // The thinnest wall: the smallest outside diameter.
    let dmin = w.root.min(w.tip);
    let hoop = 2.0 * pressure * dmin * dmin / (dmin * dmin - w.bore * w.bore);
    let mean_mass = (0..20).map(|k| { let d = w.d_at((k as f64 + 0.5) / 20.0 * w.length); w.rho_m * PI / 4.0 * (d * d - w.bore * w.bore) }).sum::<f64>() / 20.0;
    let scruton = if rho_f > 0.0 { PI * PI * w.damping * mean_mass / (rho_f * b * b) } else { f64::INFINITY };
    let freq_pass = ratio <= w.limit;
    let cyclic = cyclic_lift.max(cyclic_drag);
    let mut notes = vec![];
    if !freq_pass {
        notes.push(format!("The shedding frequency is {:.2} of the natural frequency, above the limit {:.2}: shorten the well, make it stiffer, or add a support collar.", ratio, w.limit));
    }
    if (0.8..1.25).contains(&ratio) || (0.8..1.25).contains(&(2.0 * ratio)) {
        notes.push("Near resonance the cyclic stress depends almost wholly on the damping ratio, which is uncertain: the stress shown is not reliable there.".into());
    }
    if w.allow > 0.0 && steady > w.allow {
        notes.push("The steady stress from the drag is above the allowable.".into());
    }
    if w.fatigue > 0.0 && cyclic > w.fatigue {
        notes.push("The cyclic stress is above the fatigue limit.".into());
    }
    if w.allow > 0.0 && hoop > w.allow {
        notes.push("The hoop stress from the outside pressure is above the allowable.".into());
    }
    let pass = freq_pass && (w.allow <= 0.0 || (steady <= w.allow && hoop <= w.allow)) && (w.fatigue <= 0.0 || cyclic <= w.fatigue);
    ThermowellCheck { name: w.name.clone(), node: w.node, pressure, rho_f, reynolds, fs, fn_, ratio, freq_pass, steady, steady_at, steady_root, cyclic_lift, cyclic_drag, amp_lift, amp_drag, hoop, scruton, allow: w.allow, fatigue: w.fatigue, pass, notes }
}

/// Checks a thermowell with its own pressure and fluid density.
pub fn check(w: &Thermowell) -> ThermowellCheck {
    check_with(w, w.pressure, w.rho_f)
}

/// The model's thermowells, checked: a well linked to a node takes the pressure of the line there
/// (operating case 1) and its fluid's density, and is warned of when it reaches past the pipe's bore.
pub fn check_all(m: &crate::model::Model) -> Vec<ThermowellCheck> {
    m.thermowells.iter().map(|w| {
        let el = (w.node != 0).then(|| m.elements.iter().find(|e| e.from == w.node || e.to == w.node)).flatten();
        let Some(e) = el else { return check(w) };
        let p = m.cond(e.cond).map_or(w.pressure, |c| c.p[0]);
        let pipe = m.pipes.iter().find(|x| x.id == e.pipe);
        let rho = pipe.map_or(w.rho_f, |x| x.fluid_rho);
        let mut r = check_with(w, p, rho);
        r.notes.insert(0, format!("Pressure and fluid density from the line at node {} (case 1).", w.node));
        if let Some(pp) = pipe {
            let id = pp.od - 2.0 * pp.wall;
            if w.length - w.shield > id {
                r.notes.push(format!("The wetted length {:.0} mm is more than the pipe's bore {:.0} mm.", (w.length - w.shield) * 1e3, id * 1e3));
            }
        }
        r
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_cantilever_matches_beam_theory_and_bad_data_is_refused() {
        let w = Thermowell { shape: WellShape::Straight, length: 0.2, root: 0.025, tip: 0.025, bore: 0.0066, rho_f: 0.0, ..Default::default() };
        let i = PI / 64.0 * (0.025f64.powi(4) - 0.0066f64.powi(4));
        let m = 8000.0 * PI / 4.0 * (0.025f64.powi(2) - 0.0066f64.powi(2));
        let exact = 1.875_104_068_711_96f64.powi(2) / (2.0 * PI * 0.04) * (186e9 * i / m).sqrt();
        let f = natural_frequency(&w, 0.0);
        assert!((f - exact).abs() / exact < 1e-6, "{f} {exact}");
        assert!(w.check_data().is_ok());
        assert!(Thermowell { bore: 0.03, ..w.clone() }.check_data().is_err());
        assert!(Thermowell { shield: 0.3, ..w.clone() }.check_data().is_err());
        assert!(Thermowell { visc: 0.0, ..w.clone() }.check_data().is_err());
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
    }
}
