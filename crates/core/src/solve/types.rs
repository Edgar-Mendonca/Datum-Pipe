//! The analysis's results: each case's reactions, stresses, contacts and friction, the design
//! loads, modes and hanger sizing (moved out of the solver in 0.8.9, unchanged).

use super::*;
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
