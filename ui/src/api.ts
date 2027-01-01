// Calls into the Rust shell and the shapes it returns (they mirror crates/core/src/model.rs).
declare global {
  interface Window { __TAURI__?: { core: { invoke: (cmd: string, args?: object) => Promise<any> }; event: { listen: (e: string, f: (x: { payload: any }) => void) => Promise<() => void> } } }
}

export const invoke = <T = any>(cmd: string, args?: object): Promise<T> =>
  window.__TAURI__ ? window.__TAURI__.core.invoke(cmd, args) : Promise.reject("Datum Pipe must run inside its desktop window.");
export const listen = (e: string, f: (p: any) => void) => window.__TAURI__?.event.listen(e, x => f(x.payload));

export type V3 = [number, number, number];
export interface Node { num: number; x: number; y: number; z: number }
export type BendKind = "long" | "short" | "custom";
export type TeeKind = "welding" | "fabricated" | "reinforced";
export type RigidKind = "valve" | "flange" | "slipon" | "rigid";
export type Comp =
  | { kind: "pipe" } | { kind: "bend"; bend: BendKind; r: number } | { kind: "tee"; tee: TeeKind; pad: number }
  | { kind: "reducer"; to: number } | { kind: "rigid"; rigid: RigidKind; mass: number } | ({ kind: "bellows" } & Bellows);
export interface Bellows { axial: number; lateral: number; angular: number; torsion: number; area: number; tied: boolean; mass: number; joint?: JointKind; pin?: V3; friction?: number }
/** The kind of expansion joint (0.7.16). */
export type JointKind = "bellows" | "hinged" | "gimbal" | "slip";
/** An expansion joint's movement in one case (0.7.16). */
export interface JointMove { element: number; seg: number; kind: JointKind; axial: number; lateral: number; angle: number; friction: number; state?: "sticking" | "sliding" | "free" }
export interface Element { id: number; from: number; to: number; d: V3; pipe: number; material: number; cond: number; comp: Comp; extra: number; cold?: number; soil?: number; jacket?: number; sif?: SifOver | null }
/** 0.7.28: your own SIFs and a bend's flexibility factor, with their source (0 = calculated). */
export interface SifOver { ii: number; io: number; k: number; source: string }
/** A jacket (0.7.13): the outer pipe round the core of each jacketed element, with its own pipe,
 *  material and line conditions (the heating or cooling medium's). */
export interface Jacket { id: number; name: string; pipe: number; material: number; cond: number }
export interface Pipe { id: number; name: string; nps: string; sched: string; od: number; wall: number; corrosion: number; mill: number; ins_t: number; ins_rho: number; clad_t: number; clad_rho: number; fluid_rho: number; stiffener?: number; ovality?: number; alpha_f?: number; ug28?: Ug28 }
/** The chart factors of UG-28 the user gives from their code edition (0.8.8): A, B (Pa), the modulus for the branch left of the material curve (Pa; 0 = the material's), and their source. */
export interface Ug28 { a: number; b: number; e: number; left: boolean; source: string }
export interface Material { id: number; name: string; rho: number; nu: number; e: [number, number][]; alpha: [number, number][]; allow: [number, number][]; quality: number; weld: number; y: number; source: string; allow_source?: string; sy?: [number, number][]; sy_source?: string }
export interface Cond { id: number; name: string; t: V3; p: V3; hydro: number }
export type SupKind =
  | { kind: "anchor" } | { kind: "rest" } | { kind: "guide" } | { kind: "linestop" } | { kind: "restraint"; dir: V3 }
  | { kind: "spring"; dir: V3; k: number } | { kind: "rotspring"; dir: V3; k: number } | { kind: "constant"; load: number } | { kind: "hanger"; k: number; cold: number };
export interface Support { id: number; node: number; kind: SupKind; k: number; disp: [number[], number[], number[]]; tag: string; one_way: boolean; gap: number; mu: number }
export interface Nozzle { id: number; node: number; name: string; axis: V3; allow: [number, number, number, number]; stiff?: [number, number, number, number, number]; vessel?: V3 }
/** A point load; `pattern` 0 (or absent) acts with the weight, 1–9 where a load case includes it (0.8.3). */
export interface Load { id: number; node: number; f: V3; m: V3; pattern?: number }
/** What fills the pipe in a case with weight (0.8.3). */
export type Fill = "operating" | "empty" | "water";
export type CaseKind = "sus" | "ope" | "exp" | "hyd" | "occ";
export type ComboRule = "algebraic" | "scalar" | "srss" | "max" | "signmax" | "signmin";
export type Recipe = { kind: "sum"; w: boolean; fill?: Fill; pats?: number[]; t: number; d: number; p: number; wind?: boolean; seis?: boolean; relief?: boolean; neg?: boolean; cs?: boolean } | { kind: "range"; a: number; b: number } | { kind: "combo"; rule: ComboRule; parts: { case: number; factor: number }[] };
export interface LoadCase { id: number; name: string; kind: CaseKind; recipe: Recipe; states?: number }
export interface Project { project: string; line: string; calc: string; by: string; checked: string; rev: string; client: string }
export interface HarmonicLoad { node: number; f: V3; m: V3; freq: number }
export type PipingCode = "b31.3" | "b31.1" | "en13480";
/** The most operating cases (0.7.10), and the hydrotest's pressure index in a recipe. */
export const N_OPE = 9, HYDRO_P = 10;
/** The operating case numbers the window shows: 1 to the model's n_ope (3 by default), and at least
 *  to the last case any line or support uses. */
export const opeCases = (m?: { settings: { n_ope?: number; ambient: number }; conds: { t: number[]; p: number[] }[]; supports: { disp: number[][] }[] } | null) => {
  let last = 0;
  for (let i = 0; i < N_OPE; i++) if (m && (m.conds.some(c => Math.abs((c.t[i] ?? m.settings.ambient) - m.settings.ambient) > 1e-6 || (c.p[i] ?? 0) !== 0) || m.supports.some(s => (s.disp[i] ?? []).some(v => v !== 0)))) last = i + 1;
  return Array.from({ length: Math.min(N_OPE, Math.max(3, m?.settings.n_ope ?? 3, last)) }, (_, i) => i);
};
export interface Settings { n_ope?: number; sus_ope?: boolean; ambient: number; g: number; hydro: boolean; liberal: boolean; code?: PipingCode; occ_k?: number; cycles: number; bend_pressure: boolean; auto_cases: boolean; pressure_elongation: boolean; branch_ze: boolean; step: number; wind_q: number; wind_cd: number; wind_dir: V3; seis: V3; wind_profile?: [number, number][]; occ_both?: boolean; modes?: number; modal_state?: number; spectrum?: [number, number][]; rs_dir?: V3; damping?: number; dir_spectra?: [[number, number][], [number, number][], [number, number][]]; missing_mass?: boolean; harmonic?: HarmonicLoad | null; springs: SpringSize[]; variability: number; edition?: string; ext_factor?: number; test?: "hydrostatic" | "pneumatic"; test_t?: number; chapter9?: boolean; k9?: number }
export interface Model {
  format: number; name: string; notes: string; units: "SI" | "US"; project: Project; settings: Settings;
  nodes: Node[]; elements: Element[]; pipes: Pipe[]; materials: Material[]; conds: Cond[]; supports: Support[]; nozzles: Nozzle[]; loads: Load[]; patterns?: string[]; cases: LoadCase[]; next: number; equipment?: Equipment[]; flanges?: FlangeSpec[]; reliefs?: Relief[]; vessels?: Vessel[]; soils?: Soil[]; thermowells?: Thermowell[]; fluids?: Fluid[]; jackets?: Jacket[];
  /** The report builder's choices (0.7.23), saved with the model. */
  report?: ReportSetup;
}
/** The report builder's choices (0.7.23): the sections in print order (the window's keys), the ones
 *  left out, your notes, and the load cases whose full tables go in. */
export interface ReportSetup { order: string[]; off: string[]; notes: string; cases: number[] }
/** A thermowell (0.7.9): shape, material, flow, and the check's coefficients and limits (SI). */
export interface Thermowell { name: string; node: number; shape: "straight" | "tapered" | "stepped"; length: number; root: number; tip: number; bore: number; step: number; shield: number; tip_t: number; fillet: number; fillet_step: number; e: number; rho_m: number; allow: number; fatigue: number; e_ref: number; fe: number; sensor: number; rho_s: number; mount: "stiffness" | "threaded" | "welded"; mount_k: number; velocity: number; rho_f: number; visc: number; pressure: number; st: number; st_auto: boolean; cd: number; cl: number; cdi: number; ca: number; damping: number; rule: "limit" | "ptc"; limit: number }
export interface ThermowellCheck { name: string; node: number; pressure: number; rho_f: number; reynolds: number; st: number; fs: number; fn_beam: number; hc: number; fn_: number; ratio: number; rule: string; upper: number; band: boolean; freq_pass: boolean; steady: number; steady_at: number; steady_root: number; steady_step: number; vm: number; vm_at: number; vm_allow: number; cyclic_lift: number; cyclic_drag: number; amp_lift: number; amp_drag: number; kt_root: number; kt_step: number; cyclic: number; cyclic_at: number; fatigue_allow: number; v_ir: number; cyclic_ir: number; hoop: number; p_shank: number; p_tip: number; p_rating: number; scruton: number; allow: number; fatigue: number; pass: boolean | null; missing?: string[]; notes: string[]; scope: string[]; sweep: [number, number][]; case?: number; from?: number; to?: number; cases?: WellCase[] }
/** A linked thermowell's check in one operating case with one element's line conditions (0.8.2). */
export interface WellCase { case: number; from: number; to: number; cond: string; t: number; pressure: number; rho_f: number; ratio: number; vm: number; p_rating: number; util: number; pass: boolean | null }
/** A pre-flight issue (crates/core/src/preflight.rs): its group, how serious, and what it is about. */
export type IssueGroup = "geometry" | "supports" | "materials" | "cases" | "nozzles" | "other";
export interface Issue { group: IssueGroup; severity: "error" | "warning" | "note"; text: string; node: number | null; element: number | null }
export interface Out { m: Model; path: string | null; dirty: boolean; undo: boolean; redo: boolean; created: number[]; warnings: string[]; geom: Geom | null; geom_error: string | null; preflight?: Issue[]; hash?: string }

// ---------- analysis geometry and results (crates/core/src/geom.rs, solve.rs) ----------
export interface GPoint { p: V3; label: string; node: number | null }
export type GShape = { kind: "straight" } | { kind: "arc"; centre: V3; normal: V3; r: number; angle: number };
export interface Seg { a: number; b: number; shape: GShape; element: number; pipe: number; pipe_b: number; material: number; cond: number; rigid: [RigidKind, number] | null; bellows?: Bellows; bend: number | null; extra: number; length: number; jacket?: boolean }
export interface GTee { node: number; point: number; kind: TeeKind; pad: number; pipe: number; normal: V3; branch?: [number, number] | null }
export interface Geom { points: GPoint[]; segs: Seg[]; tees: GTee[]; node_point: Record<string, number>; warnings: string[] }
export type Six = [number, number, number, number, number, number];
export interface Reaction { support: number; node: number; f: Six }
export interface NozzleLoad { nozzle: number; node: number; local: Six; shear: number; bending: number; ratios: [number, number, number, number]; pass: boolean | null }
export interface Stress { seg: number; end: number; point: number; stress: number; allow: number; ratio: number; pass: boolean; ii: number; io: number; at?: number }
export interface CaseResult { id: number; name: string; kind: CaseKind; disp: Six[]; forces: [Six, Six][]; reactions: Reaction[]; nozzles: NozzleLoad[]; stresses: Stress[]; applied: Six; reacted: Six; imbalance: number; worst: number | null; contacts: Contact[]; iterations: number; friction: Friction[]; equipment?: EquipCheck[]; flanges?: FlangeCheck[]; spectrum?: boolean; combined?: boolean; soil?: SoilLoad[]; joints?: JointMove[];
  /** How the case was solved (0.7.24): "stabilized" (open supports kept a light stiffness: valid, with a caution) or "not settled" (not valid). */
  status?: CaseStatus;
  /** Points whose code stress could not be checked (0.7.24). */
  unchecked?: number }
export type CaseStatus = "ok" | "stabilized" | "not settled";
/** An element whose code stresses were not checked (0.7.24), why, and in which cases. */
export interface Unchecked { element: number; reason: string; cases: string[] }
export interface Friction { support: number; node: number; state: "sticking" | "sliding" | "free"; force: V3; normal: number; mu: number }
export interface Contact { support: number; node: number; dir: V3; state: "touching" | "open" | "lifted off"; movement: number; gap: number }
export interface Wall { element: number; case: number; p: number; t: number; s: number; t_design: number; t_min: number; t_nominal_needed: number; t_nominal: number; hoop: number; ratio: number; pass: boolean; at: string; i: number; od: number; thick: boolean; special?: string; lame?: [Lame, Lame] | null; po?: number; chapter9?: boolean }
/** Lamé's stresses at a radius (0.8.8). */
export interface Lame { r: number; radial: number; hoop: number; axial: number; vm: number; tresca: number }
/** One external pressure check (0.8.8). */
export interface ExtRow { element: number; case: number; at: string; dp: number; temp: number; od: number; t: number; dt: number; l: number; e: number; nu: number; p_long: number; p_cr: number; n: number; fy: number | null; ovality: number; alpha_f: number; pel: number; pp: number | null; pc: number | null; screen_allow: number | null; screen_ratio: number | null; screen_pass: boolean | null; code_allow: number | null; code_ratio: number | null; code_pass: boolean | null; code_branch: string; code_s: number | null; code_why: string; pass: boolean | null }
/** One line condition's pressure test (0.8.8). */
export interface TestRow { cond: number; name: string; kind: string; given: number; test_t: number; design_p: number; design_case: number; design_t: number; element: number; s: number; st: number; required: number; hoop_cap: number | null; hoop_at: string; long_cap: number | null; long_at: string; rating_cap: number | null; rating_at: string; limit: number | null; upper: number | null; top: number; head: number; lame: [Lame, Lame] | null; flags: string[]; not_checked: string[]; info?: string[]; pass: boolean | null }
export interface PressureResults { external: ExtRow[]; tests: TestRow[]; notes: string[] }
export interface Sif { ii: number; io: number; k: number; h: number }
export interface SolveStats { equations: number; nonzeros: number; residual: number; ms: number }
/** A support's design loads (0.7.7): each force and moment's largest and smallest over the load cases, with their cases. */
export interface DesignLoad { support: number; node: number; max: Six; max_case: Six; min: Six; min_case: Six; force: number; force_case: number; moment: number; moment_case: number }
/** 0.8.6: a support's load on the steel in one case (the reaction on the pipe reversed), with its state. */
export interface SteelLoad { case: number; f: Six; contact: "" | "touching" | "open" | "lifted off"; movement: number; gap: number; friction: "" | "sticking" | "sliding"; friction_force: number; mu: number; not_valid: boolean }
export type GovernWhat = "down" | "uplift" | "horizontal" | "axial" | "moment";
/** 0.8.6: the support schedule's row: the loads on the steel in every design case, and the governing cases as whole cases. */
export interface ScheduleRow { support: number; node: number; tag: string; kind: string; at: V3; axis: V3 | null; loads: SteelLoad[]; governs: { what: GovernWhat; value: number; load: SteelLoad }[] }
/** 0.8.6: a machine over the load cases that check it. */
export interface MachineReport { name: string; kind: EquipKind; index: number; cases: number[]; governs: number; ratio: number; nozzles: { id: number; name: string; node: number; case: number; ratio: number }[]; combined_case: number; combined_ratio: number; pass: boolean | null; why: string[] }
/** 0.7.27: what the analysis was calculated with and where its data came from (from the engine). */
export interface Basis { code: string; edition: string; rows: { topic: string; basis: string }[]; materials: { material: number; name: string; allow: string; typical: boolean; other: string; yield_src?: string }[]; notes: string[] }
/** 0.7.29: an operating support load at the hot modulus. */
export interface HotLoad { support: number; node: number; case: number; ratio: number; f: number[] }
/** 0.8.1: a fluid of the model, and its state from the engine (SI; pressures absolute). */
export interface Fluid { id: number; name: string; kind: "water" | "liquid" | "gas"; rho: number; pv: number; pc: number; mu: number; m: number; k: number; z: number; source: string }
export interface FluidState { p: number; t: number; rho: number; mu: number; phase: string; h: number; s: number; cp: number; cv: number; w: number; k: number; pv: number; tsat: number; m: number; z: number; notes: string[] }
export interface Results { model_hash?: string; divided?: [number, number][]; hot?: HotLoad[]; basis?: Basis; range_factor?: number; unchecked?: Unchecked[]; design?: DesignLoad[]; design_cases?: number[]; schedule?: ScheduleRow[]; schedule_cases?: number[]; machines?: MachineReport[]; geom: Geom; cases: CaseResult[]; walls: Wall[]; sifs: [Sif, Sif][]; stats: SolveStats; warnings: string[]; version: string; hangers: HangerDesign[]; reliefs?: ReliefResult[]; vessel_links?: LinkCheck[]; modes?: Mode[]; modal_case?: string; modal_open?: number; moment_centre?: V3; mass?: V3; pressure?: PressureResults }
export interface Mode { n: number; freq: number; period: number; shape: Six[]; participation: V3; mass_frac: V3 }
export interface LinkCheck { index: number; vessel: string; nozzle: string; case: string; local: Six; stress: number; allow: number; ratio: number; pass: boolean }
export interface Check { bench: number; name: string; quantity: string; q: string; reference: number; result: number; error: number; tolerance: number; source: string; pass: boolean }
export interface Example { id: string; name: string; what: string }
export interface Size { nps: string; od: number; schedules: [string, number][] }
export interface LibMaterial { id: string; name: string; family: string; rho: number; nu: number; e: [number, number][]; alpha: [number, number][]; allow: [number, number][]; sy: number; su: number; yield_t?: [number, number][]; source: string }
/** A metric size (0.7.12): DN, outside diameter (m), its inch size and that size's schedules. */
export interface DnSize { dn: number; od: number; nps: string; schedules: [string, number][] }
export interface Library { sizes: Size[]; dn?: DnSize[]; dn_source?: string; materials: LibMaterial[]; source: string; springs: SpringSize[] }
export interface SpringSize { name: string; k: number; min: number; max: number }
export interface HangerDesign { support: number; node: number; hot: number; travel: number; cases?: { case: number; travel: number; load: number }[]; governs?: number; size: string; k: number; cold: number; variability: number; range: [number, number] }
export interface Shown { q: string; label: string; factor: number; offset: number; dim?: number[] }
export interface Typed { sym: string; factor: number; offset: number; dim: number[] }
export interface Options {
  autosave: number; beta: boolean; theme: string; openLast: boolean; units: "SI" | "US"; contours: "rainbow" | "viridis"; labels: boolean; deform: number;
  paper: string; landscape: boolean; company: string; autoAnalyze: boolean;
}

/** Rounding noise to zero: values smaller than a billionth of the scale they belong to. */
export const clean = (v: number, scale: number) => (Math.abs(v) <= 1e-9 * Math.abs(scale) ? 0 : v);

/** A number typed by a person: "−" and "," are understood ("1,5" is 1.5, "1,200" is 1200); empty or
 * not a number gives null. */
export const parseNum = (s: string): number | null => {
  let t = s.trim().replace(/[−–]/g, "-").replace(/\s/g, "");
  if (!t) return null;
  if (t.includes(",")) t = t.includes(".") || /^-?\d{1,3}(,\d{3})+$/.test(t) ? t.replace(/,/g, "") : t.replace(",", ".");
  const v = Number(t);
  return Number.isFinite(v) ? v : null;
};

/** Numbers for people: up to 4 significant digits, no trailing zeros. */
export const num = (v: number, sig = 4) => {
  if (!isFinite(v)) return v > 0 ? "∞" : v < 0 ? "−∞" : "—";
  if (v === 0) return "0";
  const a = Math.abs(v);
  if (a >= 1e7 || a < 1e-3) return v.toExponential(Math.max(0, sig - 1)).replace(/\.?0+e/, "e").replace("-", "−");
  return String(+v.toPrecision(Math.max(sig, Math.ceil(Math.log10(a + 1))))).replace("-", "−");
};

export type EquipKind = "turbine" | "compressor" | "pump";
export interface Coef { single: [number, number, number]; de_cap: number; de_over: [number, number]; combined: [number, number, number]; dc_cap: number; dc_over: [number, number]; comp: [number, number, number, number, number, number] }
export interface PumpAllow { nozzle: number; f: V3; m: V3; fr: number; mr: number }
export interface Equipment { name: string; kind: EquipKind; nozzles: number[]; reference: number; shaft: V3; factor: number; coef: Coef; pump: PumpAllow[] }
export interface EquipRow { nozzle?: number; what: string; unit: string; value: number; allow: number; ratio: number; pass?: boolean | null }
export interface EquipNozzle { id: number; name: string; node: number; at: V3; axis: V3; size: number; f: Six; ratio: number; pass?: boolean | null }
export interface EquipCheck { name: string; kind: EquipKind; rows: EquipRow[]; pass: boolean | null; missing?: string[]; axes?: [V3, V3, V3]; source?: string; nozzles?: EquipNozzle[]; combined?: (Omit<EquipNozzle, "node" | "axis" | "size" | "id"> & { reference: number }) | null; ratio?: number }
export type PartKind = { kind: "cylinder" } | { kind: "ellipsoidal" } | { kind: "torispherical"; crown: number; knuckle: number } | { kind: "hemispherical" } | { kind: "cone"; d_end: number };
export type VPart = { name: string; d: number; len: number; t: number; e: number } & PartKind;
export interface VNozzle { name: string; part: number; pos: number; angle: number; nps: string; od: number; t: number; pipe: boolean; leg: number; pad_od: number; pad_t: number; pad_leg: number; proj: number; link?: number }
export interface NozzleResult { name: string; d: number; tr: number; trn: number; a_req: number; a1: number; a2: number; a41: number; a5: number; a42: number; a_avail: number; small?: boolean; area_pass: boolean; t_neck_req: number; t_neck: number; neck_pass: boolean; pass: boolean; at: [number, number]; warnings: string[] }
export interface Saddles { a: number; theta: number; b: number; welded: boolean; rings: boolean }
export interface SaddleRow { what: string; stress: number; allow: number; ratio: number; pass: boolean }
export interface SaddleResult { q: number; m1: number; m2: number; k: number[]; rows: SaddleRow[]; pass: boolean }
export interface Skirt { h: number; t: number; ring_od: number; ring_id: number; ring_t: number; bolts: number; bolt_d: number; bc: number; bolt_s: number; bearing: number }
export interface SectionRow { name: string; z: number; m_wind: number; m_seis: number; weight: number; tension: number; compression: number; allow_t: number; allow_c: number; pass: boolean }
export interface SupportResult { shear_wind: number; moment_wind: number; shear_seis: number; moment_seis: number; weight_op: number; weight_empty: number; sections: SectionRow[]; bolt_load: number; bolt_stress: number; bolt_allow: number; bearing: number; bearing_allow: number; ring_t_req: number; ring_t: number; pass: boolean }
export interface BodyFlange { name: string; blind: boolean; a: number; b: number; c: number; t: number; g_od: number; g_id: number; m: number; y: number; bolts: number; bolt_area: number; sa: number; sb: number; sfa: number; sfo: number }
export interface VFlangeResult { name: string; b_eff: number; g: number; h: number; wm1: number; wm2: number; am: number; ab: number; w_seat: number; m_op: number; m_seat: number; y_factor: number; op: number; seat: number; op_allow: number; seat_allow: number; bolts_pass: boolean; pass: boolean }
export interface Lifting { lugs: number; t: number; w: number; h: number; r: number; hole: number; pin: number; weld: number; sling: number; tr_od: number; tr_t: number; tr_arm: number; impact: number; sy: number }
export interface Legs { n: number; len: number; area: number; z: number; rg: number; circle: number; sy: number }
export interface CheckRow { what: string; value: number; allow: number; ratio: number; pass: boolean }
export interface ExternalRow { name: string; length: number; t: number; elastic: number; yield_p: number; allow: number; ratio: number; pass: boolean }
export interface Vessel { rules?: "default" | "en13445"; pe?: number; ext_fs?: number; ring_spacing?: number; ring_i?: number; lifting?: Lifting | null; legs?: Legs | null; flanges?: BodyFlange[]; skirt?: Skirt | null; wind_cd?: number; wind_dfac?: number; seis?: number; emod?: number; base_el?: number; saddles?: Saddles | null; nozzles?: VNozzle[]; name: string; vertical: boolean; p: number; temp: number; s: number; s_cold: number; sy: number; corrosion: number; under: number; rho: number; liquid: number; level: number; extra: number; parts: VPart[] }
export interface VPartResult { name: string; z: [number, number]; p: number; static_head: number; t_req: number; t_min: number; t_nom: number; mawp: number; mawp_top: number; map: number; test_stress: number; test_allow: number; pass: boolean; formula: string; volume: number; metal: number }
export interface VesselResult { name: string; parts: VPartResult[]; mawp: number; map: number; test: number; governs: number | null; volume: number; empty: number; operating: number; test_weight: number; pass: boolean; outline: [number, number, number][]; nozzles?: NozzleResult[]; saddles?: SaddleResult | null; support?: SupportResult | null; flanges?: VFlangeResult[]; lifting?: CheckRow[]; legs?: CheckRow[]; external?: ExternalRow[]; rings?: CheckRow | null; warnings: string[] }
export interface VesselCheck { result: VesselResult | null; error: string | null }
export interface Relief { name: string; node: number; flow: number; k: number; temp: number; mw: number; area: number; dir: V3; dlf: number; ambient: number }
export interface ReliefResult { name: string; node: number; area: number; velocity: number; pressure: number; choked: boolean; stat: number; thrust: number; dlf: number; force: V3 }
export interface FlangeSpec { element: number; gasket: number; rating: number }
export interface FlangeCheck { element: number; at: string; force: number; moment: number; pressure: number; equivalent: number; rating: number; ratio: number; pass: boolean }

/** The piping code whose equations the stresses use, in words, and its usual occasional factor. */
export const CODES: [PipingCode, string, string, number][] = [["b31.3", "Process piping (ASME B31.3)", "the process piping code (ASME B31.3)", 1.33], ["b31.1", "Power piping (ASME B31.1)", "the power piping code (ASME B31.1)", 1.2], ["en13480", "European piping (EN 13480-3)", "the European piping standard (EN 13480-3)", 1.2]];
/** Who publishes the chosen code, for "not affiliated with or endorsed by". */
export const codeBody = (c?: PipingCode) => c === "en13480" ? "CEN" : "ASME";
export const codeName = (c?: PipingCode) => (CODES.find(x => x[0] === (c ?? "b31.3")) ?? CODES[0])[2];

/** A soil for buried pipe: depth to the pipe's centre line (m), unit weight (N/m³), friction angle
 *  (degrees), cohesion (Pa), interface and adhesion factors, yield movements (m) along, across, up,
 *  down, and your own ultimate loads per length (N/m; 0 = calculated). */
export interface Soil { id: number; name: string; depth: number; gamma: number; phi: number; c: number; f: number; alpha: number; y_axial: number; y_lateral: number; y_up: number; y_down: number; ult: [number, number, number, number] }
export interface SoilLoad { element: number; node: number | null; point: number; force: V3; yielded: boolean }
export const SAND: Omit<Soil, "id"> = { name: "Sand", depth: 1.5, gamma: 18000, phi: 30, c: 0, f: 0.8, alpha: 0.5, y_axial: 0.005, y_lateral: 0.04, y_up: 0.015, y_down: 0.02, ult: [0, 0, 0, 0] };

/** 0.8.7: what a .pcf import would make, before the model is created (crates/core/src/import.rs). */
export interface ImportCount { what: string; file: number | null; model: number; differs: boolean }
export interface ImportChange { group: string; line: number; text: string }
export interface Reconcile { components: number; counts: ImportCount[]; length_file: number; length_model: number; length_differs: boolean; changes: ImportChange[]; assumed: ImportChange[] }
export interface PcfPreview { file: string; report: Reconcile }

/** 0.8.7: the open model compared with another (crates/core/src/compare.rs). SI values; `q` names
 *  the quantity of a numeric field. */
export interface CmpField { name: string; q: string | null; a: number | null; b: number | null; ta: string; tb: string; at: number | null }
export interface InputDiff { group: string; item: string; change: "added" | "removed" | "changed"; fields: CmpField[]; size: number }
export interface Peak { case: string; comp: number; a: number; b: number }
export interface LoadChange { item: string; node: number; force: Peak | null; moment: Peak | null; ratio_a: number | null; ratio_b: number | null; pass_a: boolean | null; pass_b: boolean | null }
export interface CaseRatio { case: string; a: number; b: number; at_a: string; at_b: string }
export interface Flip { case: string; at: string; a: number; b: number; pass_b: boolean }
export interface DispChange { node: number; case: string; a: V3; b: V3; change: number }
export interface ResultDiff { cases: string[]; ratios: CaseRatio[]; flips: Flip[]; supports: LoadChange[]; nozzles: LoadChange[]; disp: DispChange[] }
export interface Comparison { a: string; b: string; file: string; inputs: InputDiff[]; results: ResultDiff | null; notes: string[] }
