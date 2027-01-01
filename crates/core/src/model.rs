//! The piping model, the way piping engineers think about it: an element table (From node, To node,
//! DX, DY, DZ, pipe, material, line conditions, component), with supports, nozzles and extra loads
//! at nodes, and the load cases. Everything is in SI base units (m, kg, N, Pa, K); the window
//! converts for display. Y is up. Node positions follow from the element deltas: the first node
//! of each connected piece keeps its coordinates and the others are laid out from it.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// The `.dpipe` format version; older files are migrated when read.
pub const FORMAT: u32 = 2;
/// The most operating cases (0.7.10: nine; three before).
pub const N_OPE: usize = 9;
/// The pressure index of the hydrotest in a load case's recipe (4 before 0.7.10, now after the
/// operating cases).
pub const HYDRO_P: u8 = 10;
/// The most load patterns of your own (0.8.3): F1 to F9. Pattern 0 is the weight's.
pub const N_PAT: u8 = 9;
/// The first operating cases' values, the rest `fill` (cases unused): `nine(&[t1, t2], ambient)`.
pub fn nine<T: Copy>(first: &[T], fill: T) -> [T; N_OPE] {
    std::array::from_fn(|i| first.get(i).copied().unwrap_or(fill))
}
/// Kelvin at 0 °C.
pub const K0: f64 = 273.15;
/// A support with stiffness 0 is rigid: this stiffness (N/m and N·m/rad).
pub const RIGID: f64 = 1e12;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Node {
    /// The node number shown everywhere (10, 20, 30 …).
    pub num: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Node {
    pub fn p(&self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }
}

/// How a bend's radius is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BendKind {
    /// 1.5 × the nominal size (long-radius elbow).
    #[default]
    Long,
    /// 1.0 × the nominal size (short-radius elbow).
    Short,
    /// The radius given.
    Custom,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TeeKind {
    /// A forged welding tee (ASME B16.9).
    #[default]
    Welding,
    /// A fabricated branch connection without a pad.
    Fabricated,
    /// A fabricated branch with a reinforcing pad.
    Reinforced,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RigidKind {
    #[default]
    Valve,
    /// A pair of welding-neck flanges.
    Flange,
    /// A pair of slip-on flanges.
    Slipon,
    /// Any other rigid part (a strainer, an instrument).
    Rigid,
}

/// The component on an element. A bend or a tee sits at the element's To node.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Comp {
    #[default]
    Pipe,
    /// A bend at the To node, turning into the next element. `r` is the radius for a custom bend.
    Bend { bend: BendKind, r: f64 },
    /// A tee at the To node, where a branch joins. `pad` is the reinforcing pad's thickness.
    Tee { tee: TeeKind, pad: f64 },
    /// A concentric reducer from this element's pipe (at From) to `to` (at To).
    Reducer { to: u32 },
    /// A valve, flanged joint or other rigid part with its weight (kg, without the fluid).
    Rigid { rigid: RigidKind, mass: f64 },
    /// A bellows expansion joint (0.2.7) along the whole element, with the maker's spring rates.
    Bellows(Bellows),
}

/// A bellows expansion joint's data from its maker: axial and lateral spring rates (N/m),
/// angular and torsional (N·m/rad), 0 = rigid; the effective area for the pressure thrust (m²,
/// 0 = the area of the pipe's outside diameter); tied (tie rods carry the pressure thrust and hold
/// its length); and its weight (kg, without the fluid).
///
/// 0.7.16: the kind of joint. A hinged joint turns about its pin only (`pin`, a direction across
/// the pipe; 0 = up, or east on a vertical pipe), a gimbal joint about any axis across the pipe,
/// each at the joint's middle with the angular rate, and both carry the pressure thrust in their
/// hardware. A slip joint slides along its axis only (the axial rate, 0 = free), the pressure on
/// its area pushes its ends apart, and its packing's friction (`friction`, N) resists the sliding.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bellows {
    pub axial: f64,
    pub lateral: f64,
    pub angular: f64,
    pub torsion: f64,
    pub area: f64,
    pub tied: bool,
    pub mass: f64,
    pub joint: JointKind,
    pub pin: [f64; 3],
    pub friction: f64,
}

/// The kind of expansion joint (0.7.16).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JointKind {
    #[default]
    Bellows,
    Hinged,
    Gimbal,
    Slip,
}

impl Default for Bellows {
    fn default() -> Self {
        // Typical of a 6" single bellows (example values: take yours from the maker).
        Bellows { axial: 2e5, lateral: 1e6, angular: 3e4, torsion: 0.0, area: 0.0, tied: false, mass: 25.0, joint: JointKind::Bellows, pin: [0.0; 3], friction: 0.0 }
    }
}

/// A direction made a unit vector (zero stays zero).
fn unit3(v: [f64; 3]) -> [f64; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if n > 0.0 { [v[0] / n, v[1] / n, v[2] / n] } else { v }
}

impl Bellows {
    pub fn valid(&self) -> bool {
        [self.axial, self.lateral, self.angular, self.torsion, self.area, self.mass, self.friction].iter().all(|v| v.is_finite() && *v >= 0.0) && self.pin.iter().all(|v| v.is_finite())
    }
    /// Whether the joint's own hardware carries the pressure thrust (tie rods, hinges, gimbal ring).
    pub fn holds_thrust(&self) -> bool {
        match self.joint {
            JointKind::Bellows => self.tied,
            JointKind::Hinged | JointKind::Gimbal => true,
            JointKind::Slip => false,
        }
    }
    /// A hinged joint's pin across a pipe along `t` (a unit vector): the given direction with its
    /// part along the pipe taken out, or up (east on a vertical pipe) when none is given. None when
    /// the given direction is along the pipe.
    pub fn pin_across(&self, t: [f64; 3]) -> Option<[f64; 3]> {
        let n = |v: [f64; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        let given = n(self.pin) > 1e-12;
        let raw = if given { self.pin } else if t[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
        let a = raw[0] * t[0] + raw[1] * t[1] + raw[2] * t[2];
        let p = [raw[0] - a * t[0], raw[1] - a * t[1], raw[2] - a * t[2]];
        let np = n(p);
        if np < 1e-6 * n(raw) { None } else { Some([p[0] / np, p[1] / np, p[2] / np]) }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Element {
    pub id: u32,
    pub from: u32,
    pub to: u32,
    /// DX, DY, DZ from the From node to the To node (m).
    pub d: [f64; 3],
    pub pipe: u32,
    pub material: u32,
    /// The line conditions (temperatures and pressures) this element runs at.
    pub cond: u32,
    pub comp: Comp,
    /// An extra uniform load along the element, downwards (N/m): a walkway, ice, a cable tray.
    pub extra: f64,
    /// Cold spring (0.5.1): the straight pipe is made this much short (m) and pulled together at
    /// installation, so it is stretched in every case but the sustained one.
    pub cold: f64,
    /// Buried in this soil (0.5.4): the id of one of the model's soils, or 0 above ground.
    pub soil: u32,
    /// Jacketed (0.7.13): the id of one of the model's jackets, or 0 for bare pipe.
    pub jacket: u32,
    /// Your own stress intensification and flexibility factors for this element's component
    /// (0.7.28): the bend, the tee at its To node, the reducer or flanged joint, or on plain pipe
    /// the point at its To node (a branch fitting, a weld). None: calculated.
    pub sif: Option<SifOver>,
}

/// Factors given by the user with their source (0.7.28): in-plane and out-of-plane SIFs (0 = the
/// calculated one, else at least 1) and a bend's flexibility factor (0 = calculated, else at
/// least 1).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SifOver {
    pub ii: f64,
    pub io: f64,
    pub k: f64,
    pub source: String,
}

impl Element {
    /// A cold spring is on straight pipe, 0 or more and under a tenth of the element's length.
    pub fn cold_ok(&self) -> bool {
        self.cold == 0.0 || (self.cold > 0.0 && self.cold.is_finite() && matches!(self.comp, Comp::Pipe) && self.cold < 0.1 * self.length())
    }
}

impl Default for Element {
    fn default() -> Self {
        Element { id: 0, from: 10, to: 20, d: [1.0, 0.0, 0.0], pipe: 0, material: 0, cond: 0, comp: Comp::Pipe, extra: 0.0, cold: 0.0, soil: 0, jacket: 0, sif: None }
    }
}

impl Element {
    pub fn length(&self) -> f64 {
        (self.d[0].powi(2) + self.d[1].powi(2) + self.d[2].powi(2)).sqrt()
    }
}

/// A jacket (0.7.13): the outer pipe of jacketed pipe, round the core pipe of each element that
/// names it, with its own section (a pipe of the model), material and line conditions (the
/// heating or cooling medium's temperatures and pressures; its contents density is the medium's).
/// The core and the jacket are two pipes on the same nodes, joined at every node: the closures and
/// spacers make them move together, and their different growth puts the one in tension and the
/// other in compression. The insulation is the jacket's; the core's is left out.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Jacket {
    pub id: u32,
    pub name: String,
    pub pipe: u32,
    pub material: u32,
    pub cond: u32,
}

impl Default for Jacket {
    fn default() -> Self {
        Jacket { id: 0, name: "Jacket".into(), pipe: 0, material: 0, cond: 0 }
    }
}

/// A pipe section: its size, allowances, insulation, cladding and contents.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pipe {
    pub id: u32,
    pub name: String,
    /// The nominal size ("6") and schedule ("40") when it came from the library; empty for your own size.
    pub nps: String,
    pub sched: String,
    /// Outside diameter and nominal wall (m).
    pub od: f64,
    pub wall: f64,
    /// Corrosion and erosion allowance (m).
    pub corrosion: f64,
    /// Mill under-tolerance as a fraction of the wall (0.125 for 12.5 %).
    pub mill: f64,
    pub ins_t: f64,
    pub ins_rho: f64,
    pub clad_t: f64,
    pub clad_rho: f64,
    pub fluid_rho: f64,
    /// External pressure (0.8.8): the spacing of stiffening rings or other circumferential
    /// stiffeners along the pipe (m; 0 = none, a long tube; ordinary supports are not stiffeners),
    /// the initial ovality (Dmax − Dmin)/D, the fabrication factor αf on the yield, and the chart
    /// factors of ASME VIII-1 UG-28 from your code edition (none given: the code check is not made).
    pub stiffener: f64,
    pub ovality: f64,
    pub alpha_f: f64,
    pub ug28: crate::pressure::Ug28,
}

impl Default for Pipe {
    fn default() -> Self {
        Pipe::std(0, "6", "40")
    }
}

impl Pipe {
    /// A library size, without insulation and empty.
    pub fn std(id: u32, nps: &str, sched: &str) -> Pipe {
        let (od, wall) = crate::library::pipe(nps, sched).unwrap_or((0.168_275, 0.007_112));
        let name = match crate::library::parse_dn(nps) { Some(dn) => format!("DN {dn} Sch {sched}"), None => format!("{nps}\" Sch {sched}") };
        Pipe { id, name, nps: nps.into(), sched: sched.into(), od, wall, corrosion: 0.0, mill: 0.125, ins_t: 0.0, ins_rho: 0.0, clad_t: 0.0, clad_rho: 0.0, fluid_rho: 0.0, stiffener: 0.0, ovality: 0.005, alpha_f: 1.0, ug28: Default::default() }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Material {
    pub id: u32,
    pub name: String,
    pub rho: f64,
    pub nu: f64,
    /// Elastic modulus against temperature: [K, Pa].
    pub e: Vec<[f64; 2]>,
    /// Mean thermal expansion coefficient from 21 °C against temperature: [K, 1/K].
    pub alpha: Vec<[f64; 2]>,
    /// Allowable stress against temperature: [K, Pa]. Your values: the library fills typical ones.
    pub allow: Vec<[f64; 2]>,
    /// Weld joint quality factor E and weld strength reduction factor W (hoop and minimum wall).
    pub quality: f64,
    pub weld: f64,
    /// The Y coefficient of the minimum wall equation.
    pub y: f64,
    pub source: String,
    /// Where the allowable stresses came from (0.7.27), e.g. the code's edition and table: "" =
    /// not stated (the report says so, and whether they are still the library's typical values).
    pub allow_source: String,
    /// The yield strength against temperature (0.8.8): [K, Pa], for the pressure test's limits and
    /// the external pressure collapse; empty = not given (those checks are not made). The library
    /// fills typical minimum yields: check them against your material specification. A file
    /// without them reads none (not the default material's).
    #[serde(default)]
    pub sy: Vec<[f64; 2]>,
    #[serde(default)]
    pub sy_source: String,
}

impl Default for Material {
    fn default() -> Self {
        Material::from_lib(0, "cs")
    }
}

impl Material {
    pub fn from_lib(id: u32, lib: &str) -> Material {
        let all = crate::library::materials();
        let m = all.iter().find(|m| m.id == lib).unwrap_or(&all[0]);
        Material { id, name: m.name.clone(), rho: m.rho, nu: m.nu, e: m.e.clone(), alpha: m.alpha.clone(), allow: m.allow.clone(), quality: 1.0, weld: 1.0, y: 0.4, source: m.source.clone(), allow_source: String::new(), sy: m.yield_t.clone(), sy_source: crate::library::YIELD_SOURCE.into() }
    }
}

/// Line conditions: up to nine operating temperatures and pressures, and the hydrotest pressure.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cond {
    pub id: u32,
    pub name: String,
    /// T1–T9 (K) and P1–P9 (Pa, gauge). A temperature equal to the installed temperature, and a
    /// pressure of 0, mean the case is not used by this line.
    pub t: [f64; N_OPE],
    pub p: [f64; N_OPE],
    pub hydro: f64,
}

impl Default for Cond {
    fn default() -> Self {
        Cond { id: 0, name: "Operating".into(), t: [K0 + 21.0; N_OPE], p: [0.0; N_OPE], hydro: 0.0 }
    }
}

/// What a support does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SupKind {
    /// Holds all six directions.
    #[default]
    Anchor,
    /// Holds the pipe up (+Y). One-way when the support says so (the pipe can lift off), otherwise
    /// it also holds the pipe down (rests in files from before 0.1.7).
    Rest,
    /// Holds the pipe sideways: horizontally across a horizontal pipe, both horizontal directions
    /// on a vertical pipe.
    Guide,
    /// Holds the pipe along its axis.
    Linestop,
    /// Holds one direction (X, Y, Z or any skewed direction).
    Restraint { dir: [f64; 3] },
    /// A translational spring along a direction (N/m).
    Spring { dir: [f64; 3], k: f64 },
    /// A rotational spring about a direction (N·m/rad).
    Rotspring { dir: [f64; 3], k: f64 },
    /// A constant-force support carrying the given load upwards (N).
    Constant { load: f64 },
    /// A variable spring hanger (holds up, +Y), sized by the analysis from the spring table: its
    /// rate `k` (N/m) and cold (installed) load `cold` (N) are filled in on the copy that is solved
    /// (0 in the file). A spring that cannot be found becomes a constant-force support (k = 0).
    Hanger {
        #[serde(default)]
        k: f64,
        #[serde(default)]
        cold: f64,
    },
}

impl SupKind {
    /// The kind in words, for messages ("anchor", "spring hanger").
    pub fn word(&self) -> &'static str {
        match self {
            SupKind::Anchor => "anchor",
            SupKind::Rest => "rest",
            SupKind::Guide => "guide",
            SupKind::Linestop => "line stop",
            SupKind::Restraint { .. } => "restraint",
            SupKind::Spring { .. } => "spring",
            SupKind::Rotspring { .. } => "rotational spring",
            SupKind::Constant { .. } => "constant-force support",
            SupKind::Hanger { .. } => "spring hanger",
        }
    }
}

/// One spring size of the spring table: its name, rate (N/m) and working load range (N).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpringSize {
    pub name: String,
    pub k: f64,
    pub min: f64,
    pub max: f64,
}

impl Default for SpringSize {
    fn default() -> Self {
        SpringSize { name: String::new(), k: 1e5, min: 1000.0, max: 2000.0 }
    }
}

/// A generic spring table to start from: three series with working travels of 25, 50 and 100 mm,
/// each of twenty sizes whose top load grows by half each size from 400 N, working from 1/1.8 of
/// that, so the rate is (max − min) / travel. Not any maker's catalogue: replace it with your
/// supplier's sizes.
pub fn typical_springs() -> Vec<SpringSize> {
    let mut out = vec![];
    for (series, travel) in [("A", 0.025), ("B", 0.05), ("C", 0.1)] {
        for i in 0..20 {
            let max = 400.0 * 1.5f64.powi(i);
            let max = (max / 10.0).round() * 10.0;
            let min = (max / 1.8 / 10.0).round() * 10.0;
            out.push(SpringSize { name: format!("{series}-{:02}", i + 1), k: ((max - min) / travel).round(), min, max });
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Support {
    pub id: u32,
    pub node: u32,
    pub kind: SupKind,
    /// Stiffness of a restraint (N/m; 0 = rigid).
    pub k: f64,
    /// Imposed displacements for cases 1–9 (equipment growth, settlement): dx, dy, dz (m) and
    /// rx, ry, rz (rad). Anchors use all six; directional restraints the part along their direction.
    pub disp: [[f64; 6]; N_OPE],
    /// A tag for the support loads table ("PS-101").
    pub tag: String,
    /// A rest that only pushes up: the pipe can lift off it (rests only).
    pub one_way: bool,
    /// Clearance before the support takes load (m): on each side for a guide, line stop or
    /// restraint, below the pipe for a rest.
    pub gap: f64,
    /// Friction coefficient across the support's direction (0 = none): the pipe sticks while the
    /// force needed is within μ × the support's load, and slides against μ × that load beyond.
    pub mu: f64,
}

impl Default for Support {
    fn default() -> Self {
        Support { id: 0, node: 10, kind: SupKind::Anchor, k: 0.0, disp: [[0.0; 6]; N_OPE], tag: String::new(), one_way: false, gap: 0.0, mu: 0.0 }
    }
}

impl Support {
    /// Whether the support's state depends on the solution (one-way, or with a gap): those are
    /// solved by iteration.
    pub fn conditional(&self) -> bool {
        let gappable = matches!(self.kind, SupKind::Rest | SupKind::Guide | SupKind::Linestop | SupKind::Restraint { .. });
        (self.one_way && self.kind == SupKind::Rest) || (gappable && self.gap > 0.0)
    }
    /// Whether the support has friction (rests, guides, line stops and restraints).
    pub fn has_friction(&self) -> bool {
        matches!(self.kind, SupKind::Rest | SupKind::Guide | SupKind::Linestop | SupKind::Restraint { .. }) && self.mu > 0.0
    }
}

/// An equipment nozzle point: the loads there are reported in the nozzle's axes and compared with
/// the allowable loads given (0 = not checked).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Nozzle {
    pub id: u32,
    pub node: u32,
    pub name: String,
    /// The nozzle axis (pointing from the equipment into the pipe); zero = along the pipe.
    pub axis: [f64; 3],
    /// Allowable axial force, shear force, torsion and bending moment (N, N·m).
    pub allow: [f64; 4],
    /// The flexibility of the equipment wall at the nozzle (0.2.6), the user's values (from the
    /// vessel's maker, or their own calculation): axial and shear stiffness (N/m), torsional,
    /// longitudinal and circumferential bending stiffness (N·m/rad); 0 = rigid. Used when an
    /// anchor sits at the nozzle's node: it then holds along the nozzle's own axes.
    #[serde(default)]
    pub stiff: [f64; 5],
    /// The vessel's axis, which tells longitudinal from circumferential bending; 0 = vertical.
    #[serde(default)]
    pub vessel: [f64; 3],
}

impl Nozzle {
    /// Whether the wall at the nozzle is flexible in any direction.
    pub fn flexible(&self) -> bool {
        self.stiff.iter().any(|v| *v > 0.0)
    }
}

impl Default for Nozzle {
    fn default() -> Self {
        Nozzle { id: 0, node: 10, name: "Nozzle".into(), axis: [0.0; 3], allow: [0.0; 4], stiff: [0.0; 5], vessel: [0.0; 3] }
    }
}

/// An extra force and moment at a node. In pattern 0 it is sustained: it acts in every case with
/// the weight. In a pattern of your own, 1 to 9 (0.8.3), it acts only in the load cases that
/// include that pattern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Load {
    pub id: u32,
    pub node: u32,
    pub f: [f64; 3],
    pub m: [f64; 3],
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub pattern: u8,
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

impl Default for Load {
    fn default() -> Self {
        Load { id: 0, node: 10, f: [0.0, -1000.0, 0.0], m: [0.0; 3], pattern: 0 }
    }
}

/// What fills the pipe in a load case with weight (0.8.3): its contents as entered with the pipe
/// (operating), nothing (empty), or water at 1000 kg/m³ (flooded, as for the hydrotest). Read from
/// a file it also takes the older `water` true or false (true: full of water).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Contents {
    #[default]
    Operating,
    Empty,
    Water,
}

impl<'de> Deserialize<'de> for Contents {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Old(bool),
            New(String),
        }
        match Raw::deserialize(d)? {
            Raw::Old(w) => Ok(if w { Contents::Water } else { Contents::Operating }),
            Raw::New(s) => match s.as_str() {
                "operating" => Ok(Contents::Operating),
                "empty" => Ok(Contents::Empty),
                "water" => Ok(Contents::Water),
                _ => Err(serde::de::Error::custom(format!("unknown contents \"{s}\""))),
            },
        }
    }
}

/// The kind of load case decides which code check applies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaseKind {
    /// Sustained: weight and pressure, checked against the hot allowable.
    #[default]
    Sus,
    /// Operating: everything acting at once; no code check (support and nozzle loads).
    Ope,
    /// Displacement stress range: checked against the allowable range.
    Exp,
    /// Hydrotest: weight full of water and the test pressure (loads for information).
    Hyd,
    /// Occasional: the sustained stress plus the stress of the occasional loads (a range from the
    /// operating case), checked against 1.33 Sh.
    Occ,
}

/// How a load case is built: a sum of basic loads, or the range between two other cases.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Recipe {
    /// W weight (pipe, contents, insulation, the point loads of pattern 0, constant supports);
    /// `fill` what fills the pipe (0.8.3; before, `water` true filled it with water); `pats` the
    /// load patterns of your own it includes (1–9, with or without the weight); `t` thermal case
    /// 1–9 (0 none); `d` imposed displacements of case 1–9; `p` pressure of case 1–9, or HYDRO_P
    /// (10) for the hydrotest pressure; `wind` and `seis` the occasional wind and static seismic
    /// loads of the settings; `relief` the relief valves' thrust.
    Sum {
        w: bool,
        #[serde(default, alias = "water")]
        fill: Contents,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        pats: Vec<u8>,
        t: u8,
        d: u8,
        p: u8,
        #[serde(default)]
        wind: bool,
        #[serde(default)]
        seis: bool,
        /// The thrust of the relief valves discharging (0.2.5).
        #[serde(default)]
        relief: bool,
        /// The wind and seismic loads act the other way (0.2.8).
        #[serde(default)]
        neg: bool,
        /// The cold spring is pulled in (0.5.1).
        #[serde(default)]
        cs: bool,
    },
    /// The results of case `a` minus case `b` (the expansion range).
    Range { a: u32, b: u32 },
    /// A load combination (0.7.6): the results of other cases, each times its factor, combined by
    /// the rule; checked as its kind says.
    Combo { rule: ComboRule, parts: Vec<ComboPart> },
}

/// How a combination puts its cases' results together, value by value (each displacement, section
/// force and support load), each case's value first multiplied by its factor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ComboRule {
    /// The sum with signs: Σ f R. Equilibrium holds, as for any case.
    #[default]
    Algebraic,
    /// The sum of the sizes: Σ |f R| (signs are lost).
    Scalar,
    /// The square root of the sum of the squares: √Σ (f R)².
    Srss,
    /// The value of the largest size, with its sign.
    Max,
    /// The largest value, signs counted.
    Signmax,
    /// The smallest value, signs counted.
    Signmin,
}

impl ComboRule {
    /// Combines the values (each already times its factor).
    pub fn apply(self, v: &[f64]) -> f64 {
        match self {
            ComboRule::Algebraic => v.iter().sum(),
            ComboRule::Scalar => v.iter().map(|x| x.abs()).sum(),
            ComboRule::Srss => v.iter().map(|x| x * x).sum::<f64>().sqrt(),
            ComboRule::Max => v.iter().cloned().fold(0.0, |a: f64, x| if x.abs() > a.abs() { x } else { a }),
            ComboRule::Signmax => v.iter().cloned().fold(f64::NEG_INFINITY, f64::max),
            ComboRule::Signmin => v.iter().cloned().fold(f64::INFINITY, f64::min),
        }
    }
}

/// A case in a combination and its factor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComboPart {
    pub case: u32,
    pub factor: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoadCase {
    pub id: u32,
    pub name: String,
    pub kind: CaseKind,
    pub recipe: Recipe,
    /// A sum case solved with the one-way and gapped supports as another case left them (0.7.8):
    /// that case's id (0: its own states). Their states are kept as they are: a rest that lifted off
    /// stays off, a gap that closed holds the pipe where it is; friction is left out.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub states: u32,
}

fn is_zero_u32(v: &u32) -> bool {
    *v == 0
}

impl Default for LoadCase {
    fn default() -> Self {
        LoadCase { id: 0, name: "SUS".into(), kind: CaseKind::Sus, recipe: Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: 0, d: 0, p: 1, wind: false, seis: false, relief: false, neg: false, cs: false }, states: 0 }
    }
}

/// The title block of the report and the drawing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    pub project: String,
    pub line: String,
    pub calc: String,
    pub by: String,
    pub checked: String,
    pub rev: String,
    pub client: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The installed (ambient) temperature (K).
    pub ambient: f64,
    /// Gravity (m/s²).
    pub g: f64,
    /// Include the hydrotest case.
    pub hydro: bool,
    /// Use the liberal allowable stress range (adds the unused part of the sustained allowable).
    pub liberal: bool,
    /// The piping code the stresses are calculated with (0.5.2), and the factor on the hot
    /// allowable for occasional loads (an input; each code's usual value is offered).
    pub code: crate::code::PipingCode,
    pub occ_k: f64,
    /// Equivalent full displacement cycles over the plant's life (sets the range factor f).
    pub cycles: f64,
    /// Correct bends' flexibility and intensification for pressure.
    pub bend_pressure: bool,
    /// Build the load cases from the model after every edit.
    pub auto_cases: bool,
    /// How many operating cases the window shows (0.7.10: 3 to 9); cases past the last one used are
    /// unused.
    pub n_ope: u8,
    /// Also check the sustained stress with the supports as operating case 1 left them (0.7.8):
    /// the case SUS-OPE1, when the model has one-way or gapped supports.
    pub sus_ope: bool,
    /// Add the axial growth of straight pipe under pressure to the operating cases.
    pub pressure_elongation: bool,
    /// Use the effective section modulus Ze = π r² Ts at a tee's branch (earlier code editions);
    /// off: the branch pipe's own section modulus.
    pub branch_ze: bool,
    /// Number new nodes in steps of this.
    pub step: u32,
    /// Wind: the design wind pressure (Pa, 0 = no wind), the shape (drag) factor, and the direction
    /// the wind blows (horizontal).
    pub wind_q: f64,
    pub wind_cd: f64,
    pub wind_dir: [f64; 3],
    /// Static seismic: the acceleration along X, Y and Z as a fraction of g (all 0 = none).
    pub seis: [f64; 3],
    /// Wind pressure against elevation (0.2.8): rows of (elevation Y in m, pressure in Pa) in
    /// rising order, from the wind standard for the site. Empty: `wind_q` everywhere. Between
    /// rows the pressure is interpolated; below the first and above the last it stays at their value.
    pub wind_profile: Vec<[f64; 2]>,
    /// Wind and seismic also act the other way (0.2.8): a second operating and occasional case each.
    pub occ_both: bool,
    /// The number of natural modes to find (0.4.1); 0 = none.
    pub modes: u32,
    /// The support states the natural modes (and the spectrum and harmonic response with them)
    /// are found in: 0 = installed (every one-way rest and gapped support touching, as before); 1–9
    /// = as that operating case's solve left them (an open support adds nothing). Friction is left
    /// out either way.
    pub modal_state: u8,
    /// Response spectrum (0.4.3): rows of (frequency in Hz, acceleration in g) in rising
    /// frequency, the factor on it in X, Y and Z (0 = not in that direction), and the damping ratio
    /// for combining the modes.
    pub spectrum: Vec<[f64; 2]>,
    pub rs_dir: [f64; 3],
    pub damping: f64,
    /// A spectrum of its own for X, Y and Z (0.7.14), as rows like `spectrum`; empty: the common
    /// one. Each is still multiplied by its direction's factor.
    pub dir_spectra: [Vec<[f64; 2]>; 3],
    /// The missing-mass correction (0.7.14): the mass the modes found leave out, shaken at the
    /// spectrum's rigid (zero period) acceleration, its last row's, and solved statically, added to
    /// the modes' result by the square root of the sum of squares.
    pub missing_mass: bool,
    /// Harmonic response (0.4.4): a force and moment amplitude at a node, at a frequency (Hz).
    pub harmonic: Option<Harmonic>,
    /// Spring hangers: the spring table (in order of preference) and the largest load variation
    /// allowed, |k Δ| / hot load.
    pub springs: Vec<SpringSize>,
    pub variability: f64,
    /// The edition of the code the project uses (0.7.27), as the user writes it: the report states
    /// it. "" = not stated.
    pub edition: String,
    /// External pressure (0.8.8): the design factor the collapse screening divides the collapse
    /// pressure by (3, as for vessels).
    pub ext_factor: f64,
    /// The pressure test (0.8.8): hydrostatic or pneumatic, and its temperature (K; 0 = the
    /// installed temperature).
    pub test: crate::pressure::TestKind,
    pub test_t: f64,
    /// High pressure service (ASME B31.3 Chapter IX, 0.8.8): the minimum wall by K304.1.2
    /// eq. 34a with your own allowables, in place of eq. 3a and its D/6 limit.
    pub chapter9: bool,
    /// The factor k of Chapter IX's eq. 34a, t = (D − 2co)/2 (1 − e^(−k P/S)) (0.8.9): 1.155 in
    /// some code editions, 1 in others; only these two are taken. Files without it read 1.155,
    /// the thicker wall.
    pub k9: f64,
}

/// The two factors of Chapter IX's eq. 34a that code editions print.
pub const K9_VALUES: [f64; 2] = [1.155, 1.0];

/// Whether a Chapter IX factor is one of the two printed.
pub fn k9_ok(k: f64) -> bool {
    K9_VALUES.contains(&k)
}

/// A harmonic load: force and moment amplitudes (N, N·m, global) at a node, at a frequency (Hz).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Harmonic {
    pub node: u32,
    pub f: [f64; 3],
    pub m: [f64; 3],
    pub freq: f64,
}

impl Default for Harmonic {
    fn default() -> Self {
        Harmonic { node: 10, f: [0.0, 1000.0, 0.0], m: [0.0; 3], freq: 10.0 }
    }
}

impl Settings {
    /// Whether there is any wind: a pressure, or a profile with one above 0.
    pub fn has_wind(&self) -> bool {
        self.wind_q > 0.0 || self.wind_profile.iter().any(|r| r[1] > 0.0)
    }
    /// The design wind pressure at elevation y (Pa).
    pub fn wind_at(&self, y: f64) -> f64 {
        let p = &self.wind_profile;
        match p.len() {
            0 => self.wind_q,
            _ if y <= p[0][0] => p[0][1],
            n if y >= p[n - 1][0] => p[n - 1][1],
            _ => {
                let i = p.windows(2).position(|w| y <= w[1][0]).unwrap_or(0);
                let (a, b) = (p[i], p[i + 1]);
                a[1] + (b[1] - a[1]) * (y - a[0]) / (b[0] - a[0])
            }
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings { ambient: K0 + 21.0, g: 9.806_65, hydro: false, liberal: false, code: crate::code::PipingCode::Process, occ_k: 1.33, cycles: 7000.0, bend_pressure: true, auto_cases: true, n_ope: 3, sus_ope: false, pressure_elongation: false, branch_ze: true, step: 10, wind_q: 0.0, wind_cd: 0.7, wind_dir: [1.0, 0.0, 0.0], seis: [0.0; 3], wind_profile: vec![], occ_both: false, modes: 0, modal_state: 0, spectrum: vec![], rs_dir: [0.0; 3], damping: 0.05, dir_spectra: Default::default(), missing_mass: false, harmonic: None, springs: typical_springs(), variability: 0.25, edition: String::new(), ext_factor: 3.0, test: crate::pressure::TestKind::Hydrostatic, test_t: 0.0, chapter9: false, k9: 1.155 }
    }
}

/// The report builder's choices (0.7.23), kept with the model so its report prints the same next
/// time: the sections in the order they print (the window's keys; an unknown key is skipped and a
/// section not listed goes in its usual place), the ones left out, your notes, and the load cases
/// whose full tables go in (empty: the usual ones).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportSetup {
    pub order: Vec<String>,
    pub off: Vec<String>,
    pub notes: String,
    pub cases: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Model {
    pub format: u32,
    pub name: String,
    pub notes: String,
    /// "SI" or "US": how values are shown and typed.
    pub units: String,
    pub project: Project,
    pub settings: Settings,
    pub nodes: Vec<Node>,
    pub elements: Vec<Element>,
    pub pipes: Vec<Pipe>,
    pub materials: Vec<Material>,
    pub conds: Vec<Cond>,
    pub supports: Vec<Support>,
    pub nozzles: Vec<Nozzle>,
    /// Rotating equipment: groups of nozzles checked against the published criteria.
    pub equipment: Vec<crate::equip::Equipment>,
    /// Flanged joints checked for leakage (equivalent pressure).
    pub flanges: Vec<crate::flange::Flange>,
    /// Relief valves discharging to the open air (thrust as an occasional load).
    /// Soils for buried pipe (0.5.4).
    pub soils: Vec<crate::soil::Soil>,
    pub reliefs: Vec<crate::relief::Relief>,
    /// Pressure vessels (0.3.1), checked on their own.
    pub vessels: Vec<crate::vessel::Vessel>,
    /// Thermowells (0.7.9), in the Instruments workspace: on their own or at a node of the piping.
    pub thermowells: Vec<crate::thermowell::Thermowell>,
    /// Fluids for the instruments and hydraulics (0.8.1): water and steam, liquids, gases.
    pub fluids: Vec<crate::fluid::Fluid>,
    /// Jackets for jacketed pipe (0.7.13).
    pub jackets: Vec<Jacket>,
    pub loads: Vec<Load>,
    /// The names of the load patterns of your own (0.8.3): F1 is the first, up to F9.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<String>,
    pub cases: Vec<LoadCase>,
    /// The report builder's choices (0.7.23).
    pub report: ReportSetup,
    /// The next id for any item.
    pub next: u32,
}

impl Default for Model {
    fn default() -> Self {
        Model {
            format: FORMAT,
            name: "New piping model".into(),
            notes: String::new(),
            units: "SI".into(),
            project: Project::default(),
            settings: Settings::default(),
            nodes: vec![],
            elements: vec![],
            pipes: vec![Pipe::std(1, "6", "40")],
            materials: vec![Material::from_lib(2, "cs")],
            conds: vec![Cond { id: 3, ..Cond::default() }],
            supports: vec![],
            nozzles: vec![],
            equipment: vec![],
            flanges: vec![],
            reliefs: vec![],
            soils: vec![],
            vessels: vec![],
            thermowells: vec![],
            fluids: vec![],
            jackets: vec![],
            loads: vec![],
            patterns: vec![],
            cases: vec![],
            report: ReportSetup::default(),
            next: 4,
        }
    }
}

impl Model {
    /// A load pattern's name as shown (0.8.3): "F1", or "F1 Anchor load" with its name; 0 is "W".
    pub fn pattern_name(&self, k: u8) -> String {
        if k == 0 {
            return "W".into();
        }
        match self.patterns.get(k as usize - 1).map(|s| s.trim()).filter(|s| !s.is_empty()) {
            Some(n) => format!("F{k} {n}"),
            None => format!("F{k}"),
        }
    }

    pub fn new() -> Model {
        let mut m = Model::default();
        crate::cases::rebuild(&mut m);
        m
    }

    /// Every id in use, and the largest.
    pub fn max_id(&self) -> u32 {
        let ids = self.elements.iter().map(|x| x.id).chain(self.pipes.iter().map(|x| x.id)).chain(self.materials.iter().map(|x| x.id)).chain(self.conds.iter().map(|x| x.id));
        let ids = ids.chain(self.supports.iter().map(|x| x.id)).chain(self.nozzles.iter().map(|x| x.id)).chain(self.loads.iter().map(|x| x.id)).chain(self.cases.iter().map(|x| x.id));
        ids.max().unwrap_or(0)
    }

    /// Ids handed out by `recommend` and other builders may clash; give them fresh numbers.
    pub fn fix_ids(&mut self) {
        let mut seen = HashSet::new();
        let mut next = self.next.max(self.max_id() + 1);
        for c in &mut self.cases {
            if c.id == 0 || !seen.insert(c.id) {
                c.id = next;
                next += 1;
                seen.insert(c.id);
            }
        }
        self.next = next.max(self.max_id() + 1);
    }

    pub fn node(&self, num: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.num == num)
    }
    pub fn pipe(&self, id: u32) -> Option<&Pipe> {
        self.pipes.iter().find(|x| x.id == id)
    }
    pub fn material(&self, id: u32) -> Option<&Material> {
        self.materials.iter().find(|x| x.id == id)
    }
    pub fn cond(&self, id: u32) -> Option<&Cond> {
        self.conds.iter().find(|x| x.id == id)
    }

    /// The node numbers in table order (as they first appear).
    pub fn node_order(&self) -> Vec<u32> {
        let mut seen = HashSet::new();
        let mut out = vec![];
        for e in &self.elements {
            for n in [e.from, e.to] {
                if seen.insert(n) {
                    out.push(n);
                }
            }
        }
        out
    }

    /// Lays the nodes out from the element deltas. The first node of each connected piece keeps its
    /// coordinates (or starts at the origin); every other node is reached through the elements. An
    /// element that closes a loop must end where its To node already is.
    pub fn layout(&mut self) -> Result<(), String> {
        let old: HashMap<u32, [f64; 3]> = self.nodes.iter().map(|n| (n.num, n.p())).collect();
        let order = self.node_order();
        let mut adj: HashMap<u32, Vec<(u32, [f64; 3], u32)>> = HashMap::new();
        for e in &self.elements {
            adj.entry(e.from).or_default().push((e.to, e.d, e.id));
            adj.entry(e.to).or_default().push((e.from, [-e.d[0], -e.d[1], -e.d[2]], e.id));
        }
        let mut pos: HashMap<u32, [f64; 3]> = HashMap::new();
        for &root in &order {
            if pos.contains_key(&root) {
                continue;
            }
            pos.insert(root, old.get(&root).copied().unwrap_or([0.0; 3]));
            let mut stack = vec![root];
            while let Some(a) = stack.pop() {
                let pa = pos[&a];
                for &(b, d, id) in adj.get(&a).map(|v| v.as_slice()).unwrap_or(&[]) {
                    let pb = [pa[0] + d[0], pa[1] + d[1], pa[2] + d[2]];
                    match pos.get(&b) {
                        Some(q) => {
                            let gap = ((q[0] - pb[0]).powi(2) + (q[1] - pb[1]).powi(2) + (q[2] - pb[2]).powi(2)).sqrt();
                            if gap > 1e-6 {
                                let e = self.elements.iter().find(|e| e.id == id).map(|e| format!("{}–{}", e.from, e.to)).unwrap_or_default();
                                return Err(format!("The loop through element {e} does not close: node {b} would be {:.1} mm from where the other elements put it.", gap * 1000.0));
                            }
                        }
                        None => {
                            pos.insert(b, pb);
                            stack.push(b);
                        }
                    }
                }
            }
        }
        self.nodes = order.iter().map(|n| { let p = pos[n]; Node { num: *n, x: p[0], y: p[1], z: p[2] } }).collect();
        Ok(())
    }

    /// Every rule the model must keep. An edit that breaks one is refused.
    pub fn check(&self) -> Result<(), String> {
        let fin = |v: f64| v.is_finite();
        let mut ids = HashSet::new();
        for id in self.elements.iter().map(|x| x.id).chain(self.pipes.iter().map(|x| x.id)).chain(self.materials.iter().map(|x| x.id)).chain(self.conds.iter().map(|x| x.id)).chain(self.supports.iter().map(|x| x.id)).chain(self.nozzles.iter().map(|x| x.id)).chain(self.loads.iter().map(|x| x.id)).chain(self.cases.iter().map(|x| x.id)) {
            if !ids.insert(id) {
                return Err(format!("Two items share the id {id}."));
            }
        }
        if self.next <= self.max_id() {
            return Err("The id counter is behind the items.".into());
        }
        if self.pipes.is_empty() || self.materials.is_empty() || self.conds.is_empty() {
            return Err("A model needs at least one pipe, one material and one set of line conditions.".into());
        }
        let s = &self.settings;
        if !(s.ambient > 0.0 && s.ambient < 2000.0 && fin(s.g) && s.g >= 0.0 && s.cycles >= 1.0 && fin(s.cycles) && s.step >= 1) {
            return Err("The installed temperature, gravity, cycles and node step must be sensible numbers.".into());
        }
        let horiz = (s.wind_dir[0].powi(2) + s.wind_dir[2].powi(2)).sqrt();
        if !(s.wind_q >= 0.0 && fin(s.wind_q) && s.wind_cd > 0.0 && fin(s.wind_cd) && s.wind_dir.iter().all(|v| fin(*v)) && horiz > 1e-6) {
            return Err("Wind needs a pressure of 0 or more, a shape factor above 0 and a horizontal direction.".into());
        }
        if !s.wind_profile.iter().all(|r| fin(r[0]) && fin(r[1]) && r[1] >= 0.0) || s.wind_profile.windows(2).any(|w| w[1][0] <= w[0][0]) {
            return Err("The wind profile needs elevations in rising order, each with a pressure of 0 or more.".into());
        }
        if s.modes > 200 {
            return Err("Up to 200 natural modes.".into());
        }
        if s.modal_state as usize > N_OPE {
            return Err("The modes are found in the installed state or in operating case 1 to 9.".into());
        }
        if let Some(h) = &s.harmonic {
            if !(h.freq >= 0.0 && fin(h.freq)) || !h.f.iter().chain(&h.m).all(|v| fin(*v)) || !self.nodes.iter().any(|n| n.num == h.node) {
                return Err("The harmonic load needs a node of the model, a frequency of 0 or more and finite amplitudes.".into());
            }
        }
        if !(s.occ_k >= 1.0 && s.occ_k <= 2.0) {
            return Err("The occasional load factor on the hot allowable is between 1 and 2.".into());
        }
        if !(s.ext_factor >= 1.0 && s.ext_factor <= 10.0) || !(s.test_t >= 0.0 && fin(s.test_t)) {
            return Err("The external pressure design factor is from 1 to 10, and the test temperature above absolute zero (0 = the installed temperature).".into());
        }
        if !k9_ok(s.k9) {
            return Err("The Chapter IX equation factor is 1.155 or 1 (check your code edition).".into());
        }
        let spec_ok = |sp: &[[f64; 2]]| sp.iter().all(|r| fin(r[0]) && fin(r[1]) && r[0] > 0.0 && r[1] >= 0.0) && sp.windows(2).all(|w| w[1][0] > w[0][0]);
        if !spec_ok(&s.spectrum) || !s.dir_spectra.iter().all(|sp| spec_ok(sp)) || !s.rs_dir.iter().all(|v| fin(*v) && *v >= 0.0) || !(s.damping > 0.0 && s.damping < 1.0) {
            return Err("The response spectrum needs frequencies above 0 in rising order with accelerations of 0 or more, direction factors of 0 or more, and a damping ratio between 0 and 1.".into());
        }
        if !s.seis.iter().all(|v| fin(*v) && v.abs() <= 10.0) {
            return Err("The seismic factors must be numbers of g between −10 and 10.".into());
        }
        if !(s.variability > 0.0 && s.variability <= 1.0) || s.springs.iter().any(|x| !(x.k > 0.0 && fin(x.k) && x.min >= 0.0 && x.max > x.min && fin(x.max))) {
            return Err("Each spring needs a rate above 0 and a working range from a load to a larger one; the load variation allowed is from 0 to 100 %.".into());
        }
        for p in &self.pipes {
            if !(p.od > 0.0 && fin(p.od) && p.wall > 0.0 && p.wall < p.od / 2.0) {
                return Err(format!("{}: the wall must be thinner than half the outside diameter.", p.name));
            }
            if !(p.corrosion >= 0.0 && p.corrosion < p.wall && (0.0..0.5).contains(&p.mill)) {
                return Err(format!("{}: the corrosion allowance must be less than the wall, and the mill tolerance under 50 %.", p.name));
            }
            // 0.7.26: the wall that is left after the mill tolerance must outlast the corrosion.
            if p.wall * (1.0 - p.mill) <= p.corrosion {
                return Err(format!("{}: the wall less its mill tolerance ({:.2} mm) must be more than the corrosion allowance ({:.2} mm).", p.name, p.wall * (1.0 - p.mill) * 1e3, p.corrosion * 1e3));
            }
            for v in [p.ins_t, p.ins_rho, p.clad_t, p.clad_rho, p.fluid_rho] {
                if !(v >= 0.0 && fin(v)) {
                    return Err(format!("{}: insulation, cladding and contents must be 0 or more.", p.name));
                }
            }
            if !(p.stiffener >= 0.0 && fin(p.stiffener) && (0.0..0.2).contains(&p.ovality) && p.alpha_f > 0.0 && p.alpha_f <= 1.5) {
                return Err(format!("{}: the stiffener spacing must be 0 or more, the ovality from 0 to 20 % and the fabrication factor above 0 and at most 1.5.", p.name));
            }
            if ![p.ug28.a, p.ug28.b, p.ug28.e].iter().all(|v| *v >= 0.0 && fin(*v)) || p.ug28.a > 0.1 {
                return Err(format!("{}: the chart factors A (at most 0.1), B and E must be 0 or more.", p.name));
            }
        }
        for m in &self.materials {
            if !(m.rho >= 0.0 && fin(m.rho) && m.nu > -1.0 && m.nu < 0.5) || m.e.is_empty() || m.alpha.is_empty() {
                return Err(format!("{}: density, Poisson's ratio, modulus and expansion must be given.", m.name));
            }
            for t in [&m.e, &m.alpha, &m.allow, &m.sy] {
                if t.iter().any(|r| !(r[0] > 0.0 && fin(r[0]) && fin(r[1]))) || t.windows(2).any(|w| w[1][0] <= w[0][0]) {
                    return Err(format!("{}: each table needs rising temperatures above absolute zero.", m.name));
                }
            }
            if m.e.iter().any(|r| r[1] <= 0.0) || m.allow.iter().any(|r| r[1] <= 0.0) || m.sy.iter().any(|r| r[1] <= 0.0) {
                return Err(format!("{}: the modulus, allowable stresses and yield must be above 0.", m.name));
            }
            if !(m.quality > 0.0 && m.quality <= 1.0 && m.weld > 0.0 && m.weld <= 1.0 && (0.0..=1.0).contains(&m.y)) {
                return Err(format!("{}: the quality factor E and weld factor W are between 0 and 1.", m.name));
            }
        }
        for c in &self.conds {
            if c.t.iter().chain(c.p.iter()).chain([&c.hydro]).any(|v| !fin(*v)) || c.t.iter().any(|t| *t <= 0.0) || c.p.iter().chain([&c.hydro]).any(|p| *p < -101_325.0) {
                return Err(format!("{}: temperatures must be above absolute zero and pressures above full vacuum.", c.name));
            }
        }
        let mut pairs = HashSet::new();
        let mut bends_at: HashMap<u32, usize> = HashMap::new();
        for e in self.elements.iter().filter(|e| matches!(e.comp, Comp::Bend { .. })) {
            *bends_at.entry(e.to).or_default() += 1;
        }
        for e in &self.elements {
            if e.from == e.to || e.from == 0 || e.to == 0 {
                return Err(format!("Element {}–{} must join two different nodes (numbers from 1).", e.from, e.to));
            }
            if !pairs.insert((e.from.min(e.to), e.from.max(e.to))) {
                return Err(format!("There are two elements between nodes {} and {}.", e.from, e.to));
            }
            if e.d.iter().any(|v| !fin(*v)) || e.length() < 1e-4 {
                return Err(format!("Element {}–{} needs a length (DX, DY, DZ).", e.from, e.to));
            }
            if self.pipe(e.pipe).is_none() || self.material(e.material).is_none() || self.cond(e.cond).is_none() {
                return Err(format!("Element {}–{} uses a pipe, material or line conditions that do not exist.", e.from, e.to));
            }
            if !(e.extra >= 0.0 && fin(e.extra)) {
                return Err(format!("Element {}–{}: the extra load must be 0 or more.", e.from, e.to));
            }
            if !e.cold_ok() {
                return Err(format!("Element {}–{}: a cold spring is on straight pipe, 0 or more and less than a tenth of its length.", e.from, e.to));
            }
            if let Some(o) = &e.sif {
                let ok = |v: f64| v == 0.0 || (1.0..=100.0).contains(&v);
                if !(ok(o.ii) && ok(o.io) && ok(o.k)) {
                    return Err(format!("Element {}–{}: your SIFs and flexibility factor are 0 (calculated) or from 1 to 100.", e.from, e.to));
                }
                if o.k != 0.0 && !matches!(e.comp, Comp::Bend { .. }) {
                    return Err(format!("Element {}–{}: a flexibility factor is for a bend.", e.from, e.to));
                }
                if matches!(e.comp, Comp::Bellows(_)) {
                    return Err(format!("Element {}–{}: an expansion joint has no SIF of its own.", e.from, e.to));
                }
            }
            // One bend at a node (0.7.21: a second was taken, and the analysis failed with a
            // misleading message).
            if matches!(e.comp, Comp::Bend { .. }) && bends_at.get(&e.to).copied().unwrap_or(0) > 1 {
                return Err(format!("Two elements put a bend at node {}: a bend joins two elements, so mark only one of them.", e.to));
            }
            match &e.comp {
                Comp::Bend { bend: BendKind::Custom, r } if !(*r > 0.0 && fin(*r)) => return Err(format!("The bend at node {} needs a radius.", e.to)),
                // A bend's radius must be more than half its pipe's diameter (found by the 0.2.0
                // review: the wall check's bend factor turns negative there).
                Comp::Bend { bend: BendKind::Custom, r } if self.pipe(e.pipe).is_some_and(|p| *r <= p.od / 2.0) => return Err(format!("The bend at node {} needs a radius larger than half its pipe's outside diameter.", e.to)),
                Comp::Tee { pad, .. } if !(*pad >= 0.0 && fin(*pad)) => return Err(format!("The tee at node {}: the pad thickness must be 0 or more.", e.to)),
                Comp::Reducer { to } if self.pipe(*to).is_none() => return Err(format!("The reducer {}–{} needs the pipe at its small end.", e.from, e.to)),
                Comp::Rigid { mass, .. } if !(*mass >= 0.0 && fin(*mass)) => return Err(format!("The rigid part {}–{}: its weight must be 0 or more.", e.from, e.to)),
                Comp::Bellows(b) if !b.valid() => return Err(format!("The expansion joint {}–{}: its spring rates, area and weight must be 0 or more.", e.from, e.to)),
                Comp::Bellows(b) if b.joint == JointKind::Hinged && b.pin_across(unit3(e.d)).is_none() => return Err(format!("The hinged joint {}–{}: its pin must lie across the pipe, not along it.", e.from, e.to)),
                _ => {}
            }
        }
        let nodes: HashSet<u32> = self.nodes.iter().map(|n| n.num).collect();
        if nodes.len() != self.nodes.len() || self.nodes.iter().any(|n| !(fin(n.x) && fin(n.y) && fin(n.z))) {
            return Err("The node list is damaged.".into());
        }
        for s in &self.supports {
            if !nodes.contains(&s.node) {
                return Err(format!("A support is on node {}, which is not in the model.", s.node));
            }
            let dir_ok = |d: &[f64; 3]| d.iter().all(|v| fin(*v)) && d.iter().map(|v| v * v).sum::<f64>() > 1e-12;
            let ok = match &s.kind {
                SupKind::Restraint { dir } => dir_ok(dir),
                SupKind::Spring { dir, k } | SupKind::Rotspring { dir, k } => dir_ok(dir) && *k > 0.0 && fin(*k),
                SupKind::Constant { load } => fin(*load) && *load >= 0.0,
                SupKind::Hanger { k, cold } => fin(*k) && *k >= 0.0 && fin(*cold) && *cold >= 0.0,
                _ => true,
            };
            if !(s.gap >= 0.0 && fin(s.gap)) {
                return Err(format!("The support at node {}: the gap must be 0 or more.", s.node));
            }
            if !(s.mu >= 0.0 && s.mu <= 2.0) {
                return Err(format!("The support at node {}: the friction coefficient must be between 0 and 2.", s.node));
            }
            if !ok || !(s.k >= 0.0 && fin(s.k)) || s.disp.iter().flatten().any(|v| !fin(*v)) {
                return Err(format!("The support at node {} needs a direction and a stiffness above 0.", s.node));
            }
        }
        for f in &self.flanges {
            if !self.elements.iter().any(|e| e.id == f.element) || !(f.gasket >= 0.0 && fin(f.gasket) && f.rating >= 0.0 && fin(f.rating)) {
                return Err("A flange check needs an element of the model, and a gasket diameter and rating of 0 or more.".into());
            }
        }
        for v in &self.vessels {
            v.check_data()?;
        }
        let mut fids = HashSet::new();
        for f in &self.fluids {
            f.check()?;
            if f.id == 0 || !fids.insert(f.id) {
                return Err(format!("The fluid {} needs a number of its own.", f.name));
            }
        }
        for w in &self.thermowells {
            w.check_data()?;
            if w.node != 0 && !nodes.contains(&w.node) {
                return Err(format!("The thermowell {} is at node {}, which is not in the model.", w.name, w.node));
            }
        }
        let mut soil_ids = HashSet::new();
        for s in &self.soils {
            if s.id == 0 || !soil_ids.insert(s.id) || !s.valid() {
                return Err(format!("The soil {} needs its own number, a depth, unit weight and yield movements above 0, a friction angle from 0 to 60°, factors from 0 to 1, and a friction angle or cohesion.", s.name));
            }
        }
        if let Some(e) = self.elements.iter().find(|e| e.soil != 0 && !soil_ids.contains(&e.soil)) {
            return Err(format!("Element {}–{} is buried in a soil that does not exist.", e.from, e.to));
        }
        let mut jacket_ids = HashSet::new();
        for j in &self.jackets {
            if j.id == 0 || !jacket_ids.insert(j.id) {
                return Err(format!("The jacket {} needs its own number.", j.name));
            }
            if self.pipe(j.pipe).is_none() || self.material(j.material).is_none() || self.cond(j.cond).is_none() {
                return Err(format!("The jacket {} uses a pipe, material or line conditions that do not exist.", j.name));
            }
        }
        for e in self.elements.iter().filter(|e| e.jacket != 0) {
            let Some(j) = self.jackets.iter().find(|j| j.id == e.jacket) else {
                return Err(format!("Element {}–{} has a jacket that does not exist.", e.from, e.to));
            };
            jacket_fits(self, e, j).map_err(|why| format!("Element {}–{}: {why}", e.from, e.to))?;
        }
        for r in &self.reliefs {
            if !self.nodes.iter().any(|n| n.num == r.node) || !r.valid() {
                return Err(format!("The relief valve {} needs a node of the model, a flow above 0, k between 1 and 2, a temperature and molar mass above 0, and a dynamic load factor between 0 and 10.", r.name));
            }
        }
        for e in &self.equipment {
            let c = &e.coef;
            let nums = c.single.iter().chain(&c.combined).chain(&c.comp).chain(&c.de_over).chain(&c.dc_over).chain([&c.de_cap, &c.dc_cap, &e.factor]).chain(e.shaft.iter()).chain(e.pump.iter().flat_map(|p| p.f.iter().chain(&p.m).chain([&p.fr, &p.mr])));
            if !nums.into_iter().all(|v| fin(*v) && *v >= -1e300) || !(e.factor > 0.0) || e.nozzles.iter().any(|id| !self.nozzles.iter().any(|z| z.id == *id)) {
                return Err(format!("The equipment {} needs nozzles of the model, a factor above 0 and numbers in its criteria.", e.name));
            }
        }
        let mut nz_seen = HashSet::new();
        for z in &self.nozzles {
            if !nz_seen.insert(z.node) {
                return Err(format!("Two nozzles are at node {}: a node has one nozzle.", z.node));
            }
            if !nodes.contains(&z.node) || z.axis.iter().chain(z.allow.iter()).chain(z.stiff.iter()).chain(z.vessel.iter()).any(|v| !fin(*v)) || z.allow.iter().chain(z.stiff.iter()).any(|v| *v < 0.0) {
                return Err(format!("The nozzle {} must be on a node of the model, with allowables and stiffnesses of 0 or more.", z.name));
            }
        }
        for l in &self.loads {
            if !nodes.contains(&l.node) || l.f.iter().chain(l.m.iter()).any(|v| !fin(*v)) {
                return Err(format!("A load is on node {}, which is not in the model.", l.node));
            }
            if l.pattern > N_PAT {
                return Err(format!("The load at node {}: load patterns are numbered 0 (with the weight) to {N_PAT}.", l.node));
            }
        }
        if self.patterns.len() > N_PAT as usize {
            return Err(format!("There are at most {N_PAT} load patterns of your own."));
        }
        let cases: HashSet<u32> = self.cases.iter().map(|c| c.id).collect();
        for c in &self.cases {
            match &c.recipe {
                Recipe::Sum { pats, .. } if pats.iter().any(|&k| k == 0 || k > N_PAT) || (1..=N_PAT).any(|k| pats.iter().filter(|&&x| x == k).count() > 1) => return Err(format!("Load case {}: it includes load patterns F1 to F{N_PAT}, each once.", c.name)),
                Recipe::Sum { t, d, p, .. } if *t as usize > N_OPE || *d as usize > N_OPE || (*p as usize > N_OPE && *p != HYDRO_P) => return Err(format!("Load case {}: operating cases are numbered 1 to {N_OPE}.", c.name)),
                Recipe::Range { a, b } if !cases.contains(a) || !cases.contains(b) || a == b || *a == c.id || *b == c.id => return Err(format!("Load case {}: a range needs two other load cases.", c.name)),
                Recipe::Combo { parts, .. } if parts.is_empty() || parts.iter().any(|p| !cases.contains(&p.case) || p.case == c.id || !fin(p.factor)) => return Err(format!("Load case {}: a combination needs one or more other load cases, each with a factor.", c.name)),
                _ => {}
            }
        }
        // Ranges may only use cases listed before them, so they can be worked out in order.
        let mut before = HashSet::new();
        for c in &self.cases {
            if c.states != 0 && (!matches!(c.recipe, Recipe::Sum { .. }) || !before.contains(&c.states) || !self.cases.iter().any(|x| x.id == c.states && matches!(x.recipe, Recipe::Sum { .. }))) {
                return Err(format!("Load case {}: the support states must be those of a load case (a sum) above it.", c.name));
            }
            if let Recipe::Range { a, b } = c.recipe {
                if !before.contains(&a) || !before.contains(&b) {
                    return Err(format!("Load case {}: a range must come after the two cases it uses.", c.name));
                }
            }
            if let Recipe::Combo { parts, .. } = &c.recipe {
                if parts.iter().any(|p| !before.contains(&p.case)) {
                    return Err(format!("Load case {}: a combination must come after the cases it uses.", c.name));
                }
            }
            before.insert(c.id);
        }
        Ok(())
    }

    /// The bounding box of the nodes: [min, max].
    pub fn bounds(&self) -> Option<([f64; 3], [f64; 3])> {
        let first = self.nodes.first()?;
        let (mut lo, mut hi) = (first.p(), first.p());
        for n in &self.nodes {
            for i in 0..3 {
                lo[i] = lo[i].min(n.p()[i]);
                hi[i] = hi[i].max(n.p()[i]);
            }
        }
        Some((lo, hi))
    }
}

// ---------------------------------------------------------------- reading and writing

/// What the hash leaves out: the title block, the name and notes, the display units, the report's
/// choices, the id counter and the window's own settings (the numbering step, how many operating
/// cases it shows). None of them is read by the analysis.
const NOT_HASHED: [&str; 7] = ["format", "name", "notes", "units", "project", "report", "next"];
const NOT_HASHED_SETTINGS: [&str; 2] = ["step", "n_ope"];

/// A stable hash of everything the analysis reads (64-bit FNV-1a of the model written as JSON,
/// with the items in `NOT_HASHED` left out), as 12 hex digits. The same model gives the same hash
/// on every machine and in every session; any change to an engineering input changes it.
pub fn model_hash(m: &Model) -> String {
    let mut v = serde_json::to_value(m).unwrap_or(Value::Null);
    if let Some(o) = v.as_object_mut() {
        for k in NOT_HASHED {
            o.remove(k);
        }
        if let Some(s) = o.get_mut("settings").and_then(Value::as_object_mut) {
            for k in NOT_HASHED_SETTINGS {
                s.remove(k);
            }
        }
    }
    format!("{:012x}", fnv1a(serde_json::to_string(&v).unwrap_or_default().as_bytes()) >> 16)
}

/// The 64-bit FNV-1a hash.
pub fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

pub fn to_json(m: &Model) -> String {
    serde_json::to_string_pretty(m).unwrap_or_default()
}

/// Older files are brought up to the current format here.
fn migrate(mut v: Value) -> Result<Value, String> {
    let f = v.get("format").and_then(Value::as_u64).unwrap_or(1);
    if f > FORMAT as u64 {
        return Err(format!("This model was saved by a newer Datum Pipe (format {f}). Update Datum Pipe to open it."));
    }
    // Format 1 (before 0.7.10): three operating cases, the hydrotest pressure as case 4. The lists
    // are padded to nine (the new cases unused: the installed temperature, no pressure, no
    // movement) and the hydrotest gets its new number.
    let ambient = v.pointer("/settings/ambient").and_then(Value::as_f64).unwrap_or(K0 + 21.0);
    let pad = |a: &mut Value, with: Value| {
        if let Some(l) = a.as_array_mut() {
            while l.len() < N_OPE {
                l.push(with.clone());
            }
        }
    };
    if let Some(cs) = v.get_mut("conds").and_then(Value::as_array_mut) {
        for c in cs {
            if let Some(t) = c.get_mut("t") {
                pad(t, Value::from(ambient));
            }
            if let Some(p) = c.get_mut("p") {
                pad(p, Value::from(0.0));
            }
        }
    }
    if let Some(ss) = v.get_mut("supports").and_then(Value::as_array_mut) {
        for sp in ss {
            if let Some(d) = sp.get_mut("disp") {
                pad(d, serde_json::json!([0.0, 0.0, 0.0, 0.0, 0.0, 0.0]));
            }
        }
    }
    if f < 2 {
        if let Some(cs) = v.get_mut("cases").and_then(Value::as_array_mut) {
            for c in cs {
                if let Some(r) = c.get_mut("recipe") {
                    if r.get("kind").and_then(Value::as_str) == Some("sum") && r.get("p").and_then(Value::as_u64) == Some(4) {
                        r["p"] = Value::from(HYDRO_P);
                    }
                }
            }
        }
    }
    Ok(v)
}

/// Whether a jacket fits round an element (0.7.13): on straight pipe or a bend, without a cold
/// spring, its bore wider than the core and its bend radius more than half its diameter.
pub fn jacket_fits(m: &Model, e: &Element, j: &Jacket) -> Result<(), String> {
    let (Some(core), Some(jp)) = (m.pipe(e.pipe), m.pipe(j.pipe)) else { return Err("its jacket's pipe does not exist.".into()) };
    if !matches!(e.comp, Comp::Pipe | Comp::Bend { .. }) {
        return Err("a jacket goes on straight pipe and bends only.".into());
    }
    if e.cold != 0.0 {
        return Err("a jacketed element cannot have a cold spring.".into());
    }
    if jp.od - 2.0 * jp.wall <= core.od {
        return Err(format!("the jacket {} must be wider inside than the core pipe's outside diameter.", j.name));
    }
    if let Comp::Bend { bend, r } = e.comp {
        if crate::geom::bend_radius(m, bend, r, e.pipe) <= jp.od / 2.0 {
            return Err(format!("the bend's radius must be more than half the jacket {}'s outside diameter.", j.name));
        }
    }
    Ok(())
}

/// Reads a `.dpipe` file. A damaged file opens as far as possible: lists are read item by item, bad
/// items are left out, settings of the wrong type fall back to the defaults, and the model is
/// repaired until it passes `check`. Returns the warnings that say what was lost.
pub fn from_json(text: &str) -> Result<(Model, Vec<String>), String> {
    // A byte-order mark, as some editors save, is not part of the file (0.7.20).
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let v: Value = serde_json::from_str(text).map_err(|e| format!("This is not a Datum Pipe model: {e}"))?;
    if !v.is_object() {
        return Err("This is not a Datum Pipe model.".into());
    }
    let mut v = migrate(v)?;
    let mut warn = vec![];
    let lists = ["nodes", "elements", "pipes", "materials", "conds", "supports", "nozzles", "loads", "patterns", "cases", "equipment", "flanges", "reliefs", "vessels", "soils", "thermowells", "fluids", "jackets"];
    let mut keep: Vec<(String, Vec<Value>)> = vec![];
    if let Some(o) = v.as_object_mut() {
        for k in lists {
            match o.remove(k) {
                Some(Value::Array(a)) => keep.push((k.into(), a)),
                Some(Value::Null) | None => {}
                Some(_) => warn.push(format!("The {k} list was damaged and was left out.")),
            }
        }
        for (k, ok) in [("settings", o.get("settings").is_none_or(|x| serde_json::from_value::<Settings>(x.clone()).is_ok())), ("project", o.get("project").is_none_or(|x| serde_json::from_value::<Project>(x.clone()).is_ok()))] {
            if !ok {
                o.remove(k);
                warn.push(format!("The {k} were damaged; the defaults are used."));
            }
        }
        let d = serde_json::to_value(Model::default()).unwrap_or_default();
        for (k, dv) in d.as_object().cloned().unwrap_or_default() {
            if lists.contains(&k.as_str()) || k == "settings" || k == "project" {
                continue;
            }
            if let Some(x) = o.get(&k) {
                let bad = std::mem::discriminant(x) != std::mem::discriminant(&dv) && !(x.is_number() && dv.is_number());
                let neg = k == "next" && !x.is_u64();
                if bad || neg {
                    warn.push(format!("The setting \"{k}\" was damaged; the default is used."));
                    o.remove(&k);
                }
            }
        }
    }
    let mut m: Model = serde_json::from_value(v).map_err(|e| format!("The model file is damaged: {e}"))?;
    // 0.8.2: each item that could not be read is named, as far as the file still says what it was.
    fn read<T: serde::de::DeserializeOwned>(a: Vec<Value>, what: &str, warn: &mut Vec<String>) -> Vec<T> {
        let mut lines = vec![];
        let out: Vec<T> = a
            .into_iter()
            .enumerate()
            .filter_map(|(i, x)| {
                let r = serde_json::from_value(x.clone()).ok();
                if r.is_none() {
                    lines.push(format!("One of the {what} ({}) could not be read and was left out.", raw_label(&x, i)));
                }
                r
            })
            .collect();
        say_all(warn, lines);
        out
    }
    for (k, a) in keep {
        match k.as_str() {
            "nodes" => m.nodes = read(a, "nodes", &mut warn),
            "elements" => {
                // An element without its From or To node would take the default node 10 and join
                // the wrong place (0.7.20): it is left out instead.
                let mut lines = vec![];
                let a: Vec<Value> = a
                    .into_iter()
                    .enumerate()
                    .filter(|(i, x)| {
                        let ok = x.get("from").is_some_and(|v| v.is_u64()) && x.get("to").is_some_and(|v| v.is_u64());
                        if !ok {
                            lines.push(format!("One of the elements ({}) had no From or To node and was left out.", raw_label(x, *i)));
                        }
                        ok
                    })
                    .map(|x| x.1)
                    .collect();
                say_all(&mut warn, lines);
                m.elements = read(a, "elements", &mut warn)
            }
            "pipes" => m.pipes = read(a, "pipes", &mut warn),
            "materials" => m.materials = read(a, "materials", &mut warn),
            "conds" => m.conds = read(a, "line conditions", &mut warn),
            "supports" => m.supports = read(a, "supports", &mut warn),
            "nozzles" => m.nozzles = read(a, "nozzles", &mut warn),
            "loads" => m.loads = read(a, "loads", &mut warn),
            "patterns" => m.patterns = read(a, "load pattern names", &mut warn),
            "cases" => m.cases = read(a, "load cases", &mut warn),
            "equipment" => m.equipment = read(a, "equipment", &mut warn),
            "flanges" => m.flanges = read(a, "flange checks", &mut warn),
            "reliefs" => m.reliefs = read(a, "relief valves", &mut warn),
            "soils" => m.soils = read(a, "soils", &mut warn),
            "vessels" => m.vessels = read(a, "vessels", &mut warn),
            "thermowells" => m.thermowells = read(a, "thermowells", &mut warn),
            "fluids" => m.fluids = read(a, "fluids", &mut warn),
            "jackets" => m.jackets = read(a, "jackets", &mut warn),
            _ => {}
        }
    }
    m.format = FORMAT;
    repair(&mut m, &mut warn);
    Ok((m, warn))
}

/// The most lines said for one kind of repair; the rest are counted (0.8.2).
const SAY_MAX: usize = 20;

/// Says every line, up to `SAY_MAX`, then how many more there were.
fn say_all(warn: &mut Vec<String>, lines: Vec<String>) {
    let n = lines.len();
    warn.extend(lines.into_iter().take(SAY_MAX));
    if n > SAY_MAX {
        warn.push(format!("… and {} more like the line above.", n - SAY_MAX));
    }
}

/// Keeps the items that pass `ok`; each one left out is said by `say` (its name and why).
fn drop_said<T>(list: &mut Vec<T>, mut ok: impl FnMut(&T) -> bool, say: impl Fn(&T) -> String, warn: &mut Vec<String>) {
    let mut lines = vec![];
    list.retain(|x| {
        let keep = ok(x);
        if !keep {
            lines.push(say(x));
        }
        keep
    });
    say_all(warn, lines);
}

/// An item by its name, or by its number when it has none: `the pipe "6 in"`, `the pipe number 4`.
fn called(kind: &str, name: &str, id: u32) -> String {
    if name.trim().is_empty() { format!("the {kind} number {id}") } else { format!("the {kind} \"{}\"", name.trim()) }
}

/// Why an item's own check failed, without the item's name it starts with.
fn reason(r: Result<(), String>, name: &str) -> String {
    let e = r.err().unwrap_or_default();
    let e = e.strip_prefix(&format!("{name}: ")).map(str::to_string).unwrap_or(e);
    if e.is_empty() { "its values are damaged.".into() } else { e }
}

/// The text with its first letter in capitals.
pub(crate) fn cap(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// A support in messages: its kind, its tag (or number) and its node.
fn support_called(sp: &Support) -> String {
    let tag = if sp.tag.trim().is_empty() { format!("number {}", sp.id) } else { sp.tag.trim().to_string() };
    format!("the {} {tag} at node {}", sp.kind.word(), sp.node)
}

/// What an unreadable item in a file still says about itself: its name or tag, number, node or
/// ends, else its place in the list.
fn raw_label(x: &Value, i: usize) -> String {
    let mut bits = vec![];
    for k in ["name", "tag"] {
        if let Some(t) = x.get(k).and_then(|v| v.as_str()).filter(|t| !t.trim().is_empty()) {
            bits.push(format!("\"{}\"", t.trim()));
        }
    }
    if let Some(n) = x.get("id").and_then(|v| v.as_u64()) {
        bits.push(format!("number {n}"));
    }
    if let (Some(a), Some(b)) = (x.get("from").and_then(|v| v.as_u64()), x.get("to").and_then(|v| v.as_u64())) {
        bits.push(format!("{a}–{b}"));
    } else if let Some(n) = x.get("node").and_then(|v| v.as_u64()) {
        bits.push(format!("at node {n}"));
    }
    if bits.is_empty() { format!("item {} in the list", i + 1) } else { bits.join(", ") }
}

/// Mends a model read from a damaged file until it passes `check`, saying what changed.
fn repair(m: &mut Model, warn: &mut Vec<String>) {
    let d = Model::default();
    let fin = |v: f64| v.is_finite();
    // Ids: unique and below the counter.
    let mut seen = HashSet::new();
    let mut next = m.next.max(1);
    let mut fresh = |id: &mut u32, seen: &mut HashSet<u32>| {
        if *id == 0 || !seen.insert(*id) {
            next = next.max(*id + 1).max(seen.iter().max().copied().unwrap_or(0) + 1);
            *id = next;
            next += 1;
            seen.insert(*id);
        }
    };
    let mut renumbered = HashMap::<u32, u32>::new();
    // 0.8.2: every item given a new number is said.
    let mut renum: Vec<String> = vec![];
    let mut moved = |what: String, old: u32, new: u32| {
        if old != new {
            renum.push(format!("{} had no number, or another item's: it is now number {new}.", cap(&what)));
        }
    };
    for p in &mut m.pipes {
        let old = p.id;
        fresh(&mut p.id, &mut seen);
        moved(called("pipe", &p.name, old), old, p.id);
        renumbered.entry(old).or_insert(p.id);
    }
    for x in &mut m.materials {
        let old = x.id;
        fresh(&mut x.id, &mut seen);
        moved(called("material", &x.name, old), old, x.id);
    }
    for x in &mut m.conds {
        let old = x.id;
        fresh(&mut x.id, &mut seen);
        moved(called("line conditions", &x.name, old), old, x.id);
    }
    for x in &mut m.elements {
        let old = x.id;
        fresh(&mut x.id, &mut seen);
        moved(format!("element {}–{}", x.from, x.to), old, x.id);
    }
    for x in &mut m.supports {
        let old = x.id;
        fresh(&mut x.id, &mut seen);
        moved(support_called(&Support { id: old, ..x.clone() }), old, x.id);
    }
    for x in &mut m.nozzles {
        let old = x.id;
        fresh(&mut x.id, &mut seen);
        moved(called("nozzle", &x.name, old), old, x.id);
    }
    for x in &mut m.loads {
        let old = x.id;
        fresh(&mut x.id, &mut seen);
        moved(format!("the load number {old} at node {}", x.node), old, x.id);
    }
    for x in &mut m.cases {
        let old = x.id;
        fresh(&mut x.id, &mut seen);
        moved(called("load case", &x.name, old), old, x.id);
    }
    say_all(warn, renum);
    m.next = next.max(m.max_id() + 1);
    // Properties: bad ones are dropped, and at least one of each is kept.
    drop_said(&mut m.pipes, |p| p.od > 0.0 && fin(p.od) && p.wall > 0.0 && p.wall < p.od / 2.0, |p| format!("{} was left out: its outside diameter or wall is impossible.", cap(&called("pipe", &p.name, p.id))), warn);
    for p in &mut m.pipes {
        let who = cap(&called("pipe", &p.name, p.id));
        if !(p.corrosion >= 0.0 && p.corrosion < p.wall * (1.0 - p.mill.clamp(0.0, 0.49))) {
            p.corrosion = 0.0;
            warn.push(format!("{who}: its corrosion allowance was damaged or left no wall, so it is 0."));
        }
        if !(0.0..0.5).contains(&p.mill) {
            p.mill = 0.125;
            warn.push(format!("{who}: its mill tolerance was damaged, so it is 12.5 %."));
        }
        let mut bad = false;
        for v in [&mut p.ins_t, &mut p.ins_rho, &mut p.clad_t, &mut p.clad_rho, &mut p.fluid_rho] {
            if !(*v >= 0.0 && fin(*v)) {
                *v = 0.0;
                bad = true;
            }
        }
        if bad {
            warn.push(format!("{who}: a damaged insulation, cladding or fluid value is 0."));
        }
        if !(p.stiffener >= 0.0 && fin(p.stiffener) && (0.0..0.2).contains(&p.ovality) && p.alpha_f > 0.0 && p.alpha_f <= 1.5) || ![p.ug28.a, p.ug28.b, p.ug28.e].iter().all(|v| *v >= 0.0 && fin(*v)) || p.ug28.a > 0.1 {
            (p.stiffener, p.ovality, p.alpha_f, p.ug28) = (0.0, 0.005, 1.0, Default::default());
            warn.push(format!("{who}: its external pressure inputs were damaged, so there are no stiffeners, the ovality is 0.5 %, the fabrication factor 1 and no chart factors."));
        }
    }
    drop_said(&mut m.materials, |x| x.rho >= 0.0 && fin(x.rho) && x.nu > -1.0 && x.nu < 0.5, |x| format!("{} was left out: its density or Poisson's ratio is impossible.", cap(&called("material", &x.name, x.id))), warn);
    for x in &mut m.materials {
        let lib = Material::from_lib(0, "cs");
        let who = cap(&called("material", &x.name, x.id));
        let good = |t: &Vec<[f64; 2]>, pos: bool| !t.is_empty() && t.iter().all(|r| r[0] > 0.0 && fin(r[0]) && fin(r[1]) && (!pos || r[1] > 0.0)) && t.windows(2).all(|w| w[1][0] > w[0][0]);
        if !good(&x.e, true) {
            x.e = lib.e.clone();
            warn.push(format!("{who}: its modulus table was damaged; carbon steel's is used."));
        }
        if !good(&x.alpha, false) {
            x.alpha = lib.alpha.clone();
            warn.push(format!("{who}: its expansion table was damaged; carbon steel's is used."));
        }
        if !(x.allow.is_empty() || good(&x.allow, true)) {
            x.allow = lib.allow.clone();
            warn.push(format!("{who}: its allowable stress table was damaged; carbon steel's typical values are used (check against your code edition)."));
        }
        if !(x.quality > 0.0 && x.quality <= 1.0) {
            x.quality = 1.0;
            warn.push(format!("{who}: its quality factor was damaged, so it is 1."));
        }
        if !(x.weld > 0.0 && x.weld <= 1.0) {
            x.weld = 1.0;
            warn.push(format!("{who}: its weld joint factor was damaged, so it is 1."));
        }
        if !(0.0..=1.0).contains(&x.y) {
            x.y = 0.4;
            warn.push(format!("{who}: its Y coefficient was damaged, so it is 0.4."));
        }
        if !(x.sy.is_empty() || good(&x.sy, true)) {
            x.sy.clear();
            warn.push(format!("{who}: its yield strength table was damaged and was left out, so the checks that need it are not made."));
        }
    }
    drop_said(&mut m.conds, |c| c.t.iter().chain(c.p.iter()).chain([&c.hydro]).all(|v| fin(*v)) && c.t.iter().all(|t| *t > 0.0) && c.p.iter().chain([&c.hydro]).all(|p| *p >= -101_325.0), |c| format!("{} was left out: a temperature or pressure is impossible.", cap(&called("line conditions", &c.name, c.id))), warn);
    for (list_empty, what) in [(m.pipes.is_empty(), 0), (m.materials.is_empty(), 1), (m.conds.is_empty(), 2)] {
        if list_empty {
            warn.push(format!("No {} was left, so the default one is used.", ["pipe", "material", "line conditions"][what]));
            let id = m.next;
            m.next += 1;
            match what {
                0 => m.pipes.push(Pipe { id, ..d.pipes[0].clone() }),
                1 => m.materials.push(Material { id, ..d.materials[0].clone() }),
                _ => m.conds.push(Cond { id, ..d.conds[0].clone() }),
            }
        }
    }
    let s = &mut m.settings;
    // 0.8.2: each setting mended is said.
    let mut fixed = |what: &str, to: &str| warn.push(format!("The setting \"{what}\" was damaged; {to} is used."));
    if !(s.ambient > 0.0 && s.ambient < 2000.0) {
        s.ambient = d.settings.ambient;
        fixed("installed temperature", "the default");
    }
    if !(fin(s.g) && s.g >= 0.0) {
        s.g = d.settings.g;
        fixed("gravity", "the default");
    }
    if !(s.cycles >= 1.0 && fin(s.cycles)) {
        s.cycles = d.settings.cycles;
        fixed("displacement cycles", "the default");
    }
    if s.step == 0 {
        s.step = 10;
        fixed("node number step", "10");
    }
    if !(s.wind_q >= 0.0 && fin(s.wind_q)) {
        s.wind_q = 0.0;
        fixed("design wind pressure", "0 (no wind)");
    }
    if !(s.wind_cd > 0.0 && fin(s.wind_cd)) {
        s.wind_cd = d.settings.wind_cd;
        fixed("wind shape factor", "the default");
    }
    if !(s.wind_dir.iter().all(|v| fin(*v)) && (s.wind_dir[0].powi(2) + s.wind_dir[2].powi(2)).sqrt() > 1e-6) {
        s.wind_dir = d.settings.wind_dir;
        fixed("wind direction", "the default");
    }
    if !s.wind_profile.iter().all(|r| fin(r[0]) && fin(r[1]) && r[1] >= 0.0) || s.wind_profile.windows(2).any(|w| w[1][0] <= w[0][0]) {
        s.wind_profile = vec![];
        fixed("wind pressure by height", "one pressure at every height");
    }
    if !s.seis.iter().all(|v| fin(*v) && v.abs() <= 10.0) {
        s.seis = [0.0; 3];
        fixed("static seismic", "0 (no seismic)");
    }
    let n_springs = s.springs.len();
    s.springs.retain(|x| x.k > 0.0 && x.k.is_finite() && x.min >= 0.0 && x.max > x.min && x.max.is_finite());
    if s.springs.len() < n_springs {
        warn.push(format!("{} sizes of the spring table had impossible values and were left out.", n_springs - s.springs.len()));
    }
    if !(s.variability > 0.0 && s.variability <= 1.0) {
        s.variability = 0.25;
        warn.push("The setting \"load variation allowed\" was damaged; 25 % is used.".into());
    }
    if m.units != "SI" && m.units != "US" {
        m.units = "SI".into();
        warn.push("The units were damaged; SI is used.".into());
    }
    // Elements: missing properties fall back to the first; impossible ones are dropped.
    let (p0, m0, c0) = (m.pipes[0].id, m.materials[0].id, m.conds[0].id);
    let pipes: HashSet<u32> = m.pipes.iter().map(|x| x.id).collect();
    let mats: HashSet<u32> = m.materials.iter().map(|x| x.id).collect();
    let conds: HashSet<u32> = m.conds.iter().map(|x| x.id).collect();
    let mut pairs = HashSet::new();
    let mut lines = vec![];
    m.elements.retain(|e| {
        let why = if !(e.from != e.to && e.from != 0 && e.to != 0) {
            "its From and To nodes are not two nodes"
        } else if !(e.d.iter().all(|v| fin(*v)) && e.length() >= 1e-4) {
            "it has no length"
        } else if !pairs.insert((e.from.min(e.to), e.from.max(e.to))) {
            "another element joins the same two nodes"
        } else {
            return true;
        };
        lines.push(format!("Element {}–{} was left out: {why}.", e.from, e.to));
        false
    });
    say_all(warn, lines);
    let mut seen = HashSet::new();
    drop_said(&mut m.soils, |s| s.id != 0 && s.valid() && seen.insert(s.id), |s| format!("{} was left out: its values are damaged or its number repeats another's.", cap(&called("soil", &s.name, s.id))), warn);
    let mut seen = HashSet::new();
    drop_said(&mut m.jackets, |j| j.id != 0 && seen.insert(j.id) && pipes.contains(&j.pipe) && mats.contains(&j.material) && conds.contains(&j.cond), |j| format!("{} was left out: its pipe, material or line conditions are missing, or its number repeats another's.", cap(&called("jacket", &j.name, j.id))), warn);
    let soil_ids: HashSet<u32> = m.soils.iter().map(|s| s.id).collect();
    for e in &mut m.elements {
        if e.soil != 0 && !soil_ids.contains(&e.soil) {
            e.soil = 0;
            warn.push(format!("Element {}–{}: its soil was missing, so it is above ground.", e.from, e.to));
        }
        if !pipes.contains(&e.pipe) {
            let to = renumbered.get(&e.pipe).copied().filter(|p| pipes.contains(p));
            e.pipe = to.unwrap_or(p0);
            if to.is_none() {
                warn.push(format!("Element {}–{}: its pipe was missing, so it uses the first pipe.", e.from, e.to));
            }
        }
        if !mats.contains(&e.material) {
            e.material = m0;
            warn.push(format!("Element {}–{}: its material was missing, so it uses the first material.", e.from, e.to));
        }
        if !conds.contains(&e.cond) {
            e.cond = c0;
            warn.push(format!("Element {}–{}: its line conditions were missing, so it uses the first.", e.from, e.to));
        }
        if !(e.extra >= 0.0 && fin(e.extra)) {
            e.extra = 0.0;
            warn.push(format!("Element {}–{}: its extra weight was damaged, so it is 0.", e.from, e.to));
        }
        if !e.cold_ok() {
            e.cold = 0.0;
            warn.push(format!("Element {}–{}: its cold spring was damaged and was left out.", e.from, e.to));
        }
        let bad = match &e.comp {
            Comp::Bend { bend: BendKind::Custom, r } => !(*r > 0.0 && fin(*r)) || m.pipes.iter().find(|p| p.id == e.pipe).is_some_and(|p| *r <= p.od / 2.0),
            Comp::Tee { pad, .. } => !(*pad >= 0.0 && fin(*pad)),
            Comp::Reducer { to } => !pipes.contains(to),
            Comp::Rigid { mass, .. } => !(*mass >= 0.0 && fin(*mass)),
            Comp::Bellows(b) => !b.valid() || (b.joint == JointKind::Hinged && b.pin_across(unit3(e.d)).is_none()),
            _ => false,
        };
        if bad {
            warn.push(format!("The component on element {}–{} was damaged and became straight pipe.", e.from, e.to));
            e.comp = Comp::Pipe;
        }
    }
    for i in 0..m.elements.len() {
        let e = &m.elements[i];
        if e.jacket != 0 && m.jackets.iter().find(|j| j.id == e.jacket).is_none_or(|j| jacket_fits(m, e, j).is_err()) {
            warn.push(format!("Element {}–{}: its jacket was missing or did not fit, so it is bare pipe.", e.from, e.to));
            m.elements[i].jacket = 0;
        }
    }
    // Positions: keep each piece's first node, drop elements that break a loop.
    drop_said(&mut m.nodes, |n| fin(n.x) && fin(n.y) && fin(n.z), |n| format!("The position of node {} was damaged and was left out (it is placed from its elements).", n.num), warn);
    let mut uniq = HashSet::new();
    drop_said(&mut m.nodes, |n| uniq.insert(n.num), |n| format!("Node {} was listed twice: its first position is kept.", n.num), warn);
    while let Err(e) = m.layout() {
        let Some(bad) = loop_breaker(m) else {
            warn.push(e);
            break;
        };
        let name = m.elements.iter().find(|x| x.id == bad).map_or(String::new(), |x| format!(" ({}–{})", x.from, x.to));
        warn.push(format!("{e} The last element of the loop{name} was left out."));
        m.elements.retain(|x| x.id != bad);
    }
    let nodes: HashSet<u32> = m.nodes.iter().map(|n| n.num).collect();
    // A support's damaged gap, friction or stiffness is mended; one whose kind is damaged is left
    // out alone (0.7.20: one bad support failed the last check, and the fallback dropped every
    // support, nozzle, load and case).
    for sp in &mut m.supports {
        if !(sp.gap >= 0.0 && fin(sp.gap)) {
            sp.gap = 0.0;
            warn.push(format!("{}: its gap was damaged and is 0.", cap(&support_called(sp))));
        }
        if !(sp.mu >= 0.0 && sp.mu <= 2.0) {
            sp.mu = if sp.mu > 2.0 { 2.0 } else { 0.0 };
            warn.push(format!("{}: its friction coefficient was damaged and is {}.", cap(&support_called(sp)), sp.mu));
        }
        if !(sp.k >= 0.0 && fin(sp.k)) {
            sp.k = 0.0;
            warn.push(format!("{}: its stiffness was damaged, so it is rigid.", cap(&support_called(sp))));
        }
        let mut bad = false;
        for d in sp.disp.iter_mut().flatten() {
            if !fin(*d) {
                *d = 0.0;
                bad = true;
            }
        }
        if bad {
            warn.push(format!("{}: a damaged imposed displacement is 0.", cap(&support_called(sp))));
        }
    }
    let dir_ok = |d: &[f64; 3]| d.iter().all(|v| fin(*v)) && d.iter().map(|v| v * v).sum::<f64>() > 1e-12;
    let kind_ok = |k: &SupKind| match k {
        SupKind::Restraint { dir } => dir_ok(dir),
        SupKind::Spring { dir, k } | SupKind::Rotspring { dir, k } => dir_ok(dir) && *k > 0.0 && fin(*k),
        SupKind::Constant { load } => fin(*load) && *load >= 0.0,
        SupKind::Hanger { k, cold } => fin(*k) && *k >= 0.0 && fin(*cold) && *cold >= 0.0,
        _ => true,
    };
    let not_in = |n: u32| format!("node {n} is not in the model");
    drop_said(&mut m.supports, |s| nodes.contains(&s.node) && kind_ok(&s.kind), |s| format!("{} was left out: {}.", cap(&support_called(s)), if nodes.contains(&s.node) { "its kind's values are damaged".to_string() } else { not_in(s.node) }), warn);
    // One nozzle per node (0.7.26: a file could hold two, and each took the node's whole load).
    let mut nz_nodes = HashSet::new();
    drop_said(&mut m.nozzles, |z| nz_nodes.insert(z.node), |z| format!("{} at node {} was left out: another nozzle is at node {}.", cap(&called("nozzle", &z.name, z.id)), z.node, z.node), warn);
    drop_said(&mut m.nozzles, |z| nodes.contains(&z.node) && z.axis.iter().chain(z.allow.iter()).chain(z.stiff.iter()).chain(z.vessel.iter()).all(|v| fin(*v)) && z.allow.iter().chain(z.stiff.iter()).all(|v| *v >= 0.0), |z| format!("{} at node {} was left out: {}.", cap(&called("nozzle", &z.name, z.id)), z.node, if nodes.contains(&z.node) { "its axis, allowable loads or stiffness are damaged".to_string() } else { not_in(z.node) }), warn);
    let els: HashSet<u32> = m.elements.iter().map(|e| e.id).collect();
    let el_name = |id: u32| m.elements.iter().find(|e| e.id == id).map_or(format!("number {id}, which is not in the model"), |e| format!("{}–{}", e.from, e.to));
    let mut flanges = std::mem::take(&mut m.flanges);
    drop_said(&mut flanges, |f| els.contains(&f.element) && f.gasket >= 0.0 && fin(f.gasket) && f.rating >= 0.0 && fin(f.rating), |f| format!("The flange check on element {} was left out: {}.", el_name(f.element), if els.contains(&f.element) { "its gasket or rating is damaged" } else { "its element is missing" }), warn);
    m.flanges = flanges;
    if m.settings.harmonic.as_ref().is_some_and(|h| !nodes.contains(&h.node) || !(h.freq >= 0.0 && fin(h.freq)) || !h.f.iter().chain(&h.m).all(|v| fin(*v))) {
        m.settings.harmonic = None;
        warn.push("The harmonic load was damaged or on a missing node and was left out.".into());
    }
    for (k, sp) in m.settings.dir_spectra.iter_mut().enumerate() {
        if !sp.iter().all(|r| fin(r[0]) && fin(r[1]) && r[0] > 0.0 && r[1] >= 0.0) || sp.windows(2).any(|w| w[1][0] <= w[0][0]) {
            sp.clear();
            warn.push(format!("The response spectrum of direction {} was damaged and was left out.", ["X", "Y", "Z"].get(k).copied().unwrap_or("?")));
        }
    }
    if !m.settings.spectrum.iter().all(|r| fin(r[0]) && fin(r[1]) && r[0] > 0.0 && r[1] >= 0.0) || m.settings.spectrum.windows(2).any(|w| w[1][0] <= w[0][0]) {
        m.settings.spectrum = vec![];
        warn.push("The response spectrum was damaged and was left out.".into());
    }
    if !(m.settings.ext_factor >= 1.0 && m.settings.ext_factor <= 10.0) || !(m.settings.test_t >= 0.0 && fin(m.settings.test_t)) {
        (m.settings.ext_factor, m.settings.test_t) = (3.0, 0.0);
        warn.push("The external pressure design factor or the test temperature was damaged; 3 and the installed temperature are used.".into());
    }
    if !k9_ok(m.settings.k9) {
        m.settings.k9 = 1.155;
        warn.push("The Chapter IX equation factor was damaged; 1.155 (the thicker wall) is used.".into());
    }
    if !(m.settings.occ_k >= 1.0 && m.settings.occ_k <= 2.0) {
        m.settings.occ_k = m.settings.code.occ_factor();
        warn.push(format!("The occasional load factor k was damaged; the code's {} is used.", m.settings.occ_k));
    }
    if !(m.settings.damping > 0.0 && m.settings.damping < 1.0) {
        m.settings.damping = 0.05;
        warn.push("The damping ratio of the spectrum was damaged; 0.05 is used.".into());
    }
    if !m.settings.rs_dir.iter().all(|v| fin(*v) && *v >= 0.0) {
        m.settings.rs_dir = [0.0; 3];
        warn.push("The spectrum's directions were damaged; none is used.".into());
    }
    if m.settings.modes > 200 {
        m.settings.modes = 200;
        warn.push("The number of modes was over 200; 200 is used.".into());
    }
    if m.settings.modal_state as usize > N_OPE {
        m.settings.modal_state = 0;
        warn.push("The support state for the modes was damaged; the installed state is used.".into());
    }
    // Three to nine operating cases shown (the window also shows every case that is used).
    m.settings.n_ope = m.settings.n_ope.clamp(3, N_OPE as u8);
    // Fluids (0.8.1): damaged ones left out, numbers made unique.
    drop_said(&mut m.fluids, |f| f.check().is_ok(), |f| format!("{} was left out: {}", cap(&called("fluid", &f.name, f.id)), reason(f.check(), &f.name)), warn);
    crate::fluid::number(&mut m.fluids);
    // A file from before 0.7.22 may have no damping: it gets the typical value, with a note.
    for w in &mut m.thermowells {
        if w.damping == 0.0 {
            w.damping = 0.0005;
            warn.push(format!("The thermowell {} had no damping ratio: 0.0005 is used.", w.name));
        }
    }
    drop_said(&mut m.thermowells, |w| w.check_data().is_ok(), |w| format!("The thermowell {} was left out: {}", w.name, reason(w.check_data(), &w.name)), warn);
    for w in &mut m.thermowells {
        if w.node != 0 && !nodes.contains(&w.node) {
            warn.push(format!("The thermowell {} was on node {}, which is not in the model: it is no longer linked to the piping.", w.name, w.node));
            w.node = 0;
        }
    }
    drop_said(&mut m.vessels, |v| v.check_data().is_ok(), |v| format!("The vessel {} was left out: {}", v.name, reason(v.check_data(), &v.name)), warn);
    drop_said(&mut m.reliefs, |r| nodes.contains(&r.node) && r.valid(), |r| format!("The relief valve {} at node {} was left out: {}.", r.name, r.node, if nodes.contains(&r.node) { "its values are damaged".to_string() } else { not_in(r.node) }), warn);
    let zs: HashSet<u32> = m.nozzles.iter().map(|z| z.id).collect();
    for e in &mut m.equipment {
        let n = e.nozzles.len();
        e.nozzles.retain(|id| zs.contains(id));
        if e.nozzles.len() < n {
            warn.push(format!("The equipment {}: {} of its nozzles are not in the model and were left out of it.", e.name, n - e.nozzles.len()));
        }
        if !(e.factor > 0.0 && fin(e.factor)) {
            e.factor = 1.0;
            warn.push(format!("The equipment {}: its factor on the criteria was damaged, so it is 1.", e.name));
        }
    }
    drop_said(
        &mut m.equipment,
        |e| {
            let c = &e.coef;
            c.single.iter().chain(&c.combined).chain(&c.comp).chain(&c.de_over).chain(&c.dc_over).chain([&c.de_cap, &c.dc_cap]).chain(e.shaft.iter()).chain(e.pump.iter().flat_map(|p| p.f.iter().chain(&p.m).chain([&p.fr, &p.mr]))).all(|v| fin(*v))
        },
        |e| format!("The equipment {} was left out: its criteria are damaged.", e.name),
        warn,
    );
    drop_said(&mut m.loads, |l| nodes.contains(&l.node) && l.f.iter().chain(l.m.iter()).all(|v| fin(*v)), |l| format!("The load at node {} was left out: {}.", l.node, if nodes.contains(&l.node) { "its force or moment is damaged".to_string() } else { not_in(l.node) }), warn);
    for l in &mut m.loads {
        if l.pattern > N_PAT {
            warn.push(format!("The load at node {} was in load pattern {}, which is not made (patterns are 0 to {N_PAT}); it was put with the weight (pattern 0).", l.node, l.pattern));
            l.pattern = 0;
        }
    }
    if m.patterns.len() > N_PAT as usize {
        warn.push(format!("The load patterns past F{N_PAT} were left out."));
        m.patterns.truncate(N_PAT as usize);
    }
    for s in &mut m.supports {
        let unit = |d: &mut [f64; 3]| {
            if !(d.iter().all(|v| fin(*v)) && d.iter().map(|v| v * v).sum::<f64>() > 1e-12) {
                *d = [0.0, 1.0, 0.0];
            }
        };
        match &mut s.kind {
            SupKind::Restraint { dir } => unit(dir),
            SupKind::Spring { dir, k } | SupKind::Rotspring { dir, k } => {
                unit(dir);
                if !(*k > 0.0 && fin(*k)) {
                    *k = 1e6;
                }
            }
            SupKind::Constant { load } if !(fin(*load) && *load >= 0.0) => *load = 0.0,
            SupKind::Hanger { k, cold } if !(fin(*k) && *k >= 0.0 && fin(*cold) && *cold >= 0.0) => {
                *k = 0.0;
                *cold = 0.0;
            }
            _ => {}
        }
        if !(s.k >= 0.0 && fin(s.k)) {
            s.k = 0.0;
        }
        for v in s.disp.iter_mut().flatten() {
            if !fin(*v) {
                *v = 0.0;
            }
        }
    }
    // Load cases: rebuilt when they cannot be worked out.
    let ok_cases = {
        let mut t2 = m.clone();
        t2.next = t2.next.max(t2.max_id() + 1);
        t2.check().is_ok()
    };
    if !ok_cases {
        if !m.cases.is_empty() {
            warn.push("The load cases were damaged and were built again from the model.".into());
        }
        m.cases.clear();
        crate::cases::rebuild(m);
    }
    m.next = m.next.max(m.max_id() + 1);
    m.fix_ids();
    if let Err(e) = m.check() {
        // Anything still wrong: start the lists that break the rules afresh.
        warn.push(format!("The file still broke a rule ({e}); its supports, loads and cases were rebuilt."));
        m.supports.clear();
        m.nozzles.clear();
        m.loads.clear();
        m.cases.clear();
        crate::cases::rebuild(m);
    }
}

/// An element whose removal helps a loop that does not close: the last element that joins two
/// nodes already reached.
fn loop_breaker(m: &Model) -> Option<u32> {
    let mut reached = HashSet::new();
    let mut last = None;
    for e in &m.elements {
        if reached.contains(&e.from) && reached.contains(&e.to) {
            last = Some(e.id);
        }
        reached.insert(e.from);
        reached.insert(e.to);
    }
    last.or(m.elements.last().map(|e| e.id))
}

#[cfg(test)]
mod hash_tests {
    use super::*;

    #[test]
    fn fnv1a_gives_the_published_values() {
        // The reference values of the FNV-1a 64-bit hash.
        assert_eq!(fnv1a(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn results_carry_the_hash_of_the_model_they_came_from() {
        let m = crate::examples::get("lbend").unwrap();
        assert_eq!(crate::solve::analyze(&m).unwrap().model_hash, model_hash(&m));
    }

    #[test]
    fn the_hash_is_stable_and_ignores_what_the_analysis_does_not_read() {
        let m = crate::examples::get("lbend").unwrap();
        let h = model_hash(&m);
        assert_eq!(h.len(), 12);
        assert!(h.chars().all(|c| c.is_ascii_hexdigit()));
        // The same model, written and read back, gives the same hash.
        let (back, _) = from_json(&to_json(&m)).unwrap();
        assert_eq!(model_hash(&back), h);
        // The title block, name, notes, display units, report choices, id counter and the window's
        // own settings leave it as it is.
        let mut v = m.clone();
        v.name = "Another name".into();
        v.notes = "notes".into();
        v.units = "US".into();
        v.project.project = "P-1".into();
        v.project.rev = "B".into();
        v.report.notes = "for review".into();
        v.report.off = vec!["modes".into()];
        v.next += 50;
        v.settings.step = 5;
        v.settings.n_ope = 6;
        assert_eq!(model_hash(&v), h);
    }

    #[test]
    fn any_engineering_input_changes_the_hash() {
        let m = crate::examples::get("lbend").unwrap();
        let h = model_hash(&m);
        let edits: Vec<Box<dyn Fn(&mut Model)>> = vec![
            Box::new(|m| m.elements[0].d[0] += 0.001),
            Box::new(|m| m.pipes[0].wall *= 1.01),
            Box::new(|m| m.materials[0].allow[0][1] += 1.0),
            Box::new(|m| m.conds[0].t[0] += 1.0),
            Box::new(|m| m.conds[0].p[0] += 1.0),
            Box::new(|m| m.supports[0].mu = 0.3),
            Box::new(|m| m.settings.ambient += 1.0),
            Box::new(|m| m.settings.cycles = 20000.0),
            Box::new(|m| m.settings.edition = "2022".into()),
            Box::new(|m| m.pipes[0].stiffener = 3.0),
            Box::new(|m| m.pipes[0].ovality = 0.01),
            Box::new(|m| m.pipes[0].ug28.b = 20e6),
            Box::new(|m| m.materials[0].sy[0][1] += 1.0),
            Box::new(|m| m.settings.ext_factor = 2.0),
            Box::new(|m| m.settings.test = crate::pressure::TestKind::Pneumatic),
            Box::new(|m| m.settings.test_t = 300.0),
            Box::new(|m| m.settings.chapter9 = true),
            Box::new(|m| m.settings.k9 = 1.0),
            Box::new(|m| m.cases[0].name = "OPE".into()),
            Box::new(|m| m.loads.push(Load::default())),
        ];
        for (i, f) in edits.iter().enumerate() {
            let mut v = m.clone();
            f(&mut v);
            assert_ne!(model_hash(&v), h, "edit {i} left the hash unchanged");
        }
    }
}
