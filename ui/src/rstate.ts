// Results state: the last analysis, whether the model changed since, the load case shown, and what
// the 3D view shows (stress ratio colours, the deformed shape and its scale).
import { createSignal, batch } from "solid-js";
import { Results, CaseResult, invoke, num } from "./api";
import { model, out, toast, onEditHook, onLoadHook, setTab, opts, setSel, setView, note } from "./store";
import { setSolve } from "./cmds";
import { fmt } from "./units";

/** Where a stress was found (0.7.25): a point's label, or inside a straight pipe ("10–20 at
 *  7.5 m"), where its peak is above both ends'. */
export const stressAt = (r: Results, s: { seg: number; end: number; point: number; at?: number }): string => {
  if (s.end !== 2) return r.geom.points[s.point]?.label ?? "";
  const sg = r.geom.segs[s.seg];
  return sg ? `${r.geom.points[sg.a]?.label ?? ""}–${r.geom.points[sg.b]?.label ?? ""} at ${fmt("coord", s.at ?? 0)}` : "";
};

export const [results, setResults] = createSignal<Results | null>(null);
export const [stale, setStale] = createSignal(false);
export const [solving, setSolving] = createSignal(false);
/** Why the last analysis of the open model could not be made (null: it was, or none was asked). */
export const [solveError, setSolveError] = createSignal<string | null>(null);
/** The solver's log (0.6.1): one line per solve, with what it took. */
export const [solverLog, setSolverLog] = createSignal<string[]>([]);
export const [caseId, setCaseId] = createSignal<number | null>(null);
/** The natural mode drawn in the 3D view (its index), or none: then the load case's shape. */
export const [modeNo, setModeNo] = createSignal<number | null>(null);
export type ShowRes = { colour: boolean; deformed: boolean; scale: number; anim: boolean; tags: boolean };
export const [show, setShow] = createSignal<ShowRes>({ colour: true, deformed: false, scale: 0, anim: false, tags: true });
export const setShowPart = (s: Partial<ShowRes>) => setShow({ ...show(), ...s });
/** The player's speed (0.6.6): 0.5, 1 or 2 times. */
export const [speed, setSpeed] = createSignal(1);

/** What the 3D view colours the pipe by (0.6.4): a result (the stress ratio, the movement) or a
 *  property (pipe size, material, line conditions, temperature, buried); "plain" is steel grey. */
export type ColourBy = "ratio" | "move" | "size" | "material" | "cond" | "temp" | "soil" | "plain";
export const [colourBy, setColourBy] = createSignal<ColourBy>("ratio");
/** Solid pipe at its diameter, or its centre line. */
export const [drawMode, setDrawMode] = createSignal<"solid" | "centre">("solid");
/** The case shown: the chosen one, else the first expansion case, else the first. */
export const curCase = (): CaseResult | null => {
  const r = results(); if (!r) return null;
  return r.cases.find(c => c.id === caseId()) ?? r.cases.find(c => c.kind === "exp") ?? r.cases[0] ?? null;
};
/** The highest stress ratio of every segment in a case (or over every checked case). A segment of
 *  an element whose code stress was not checked in those cases is NaN (0.7.24: drawn grey, never as
 *  a low ratio); one with no check at all is −1. */
export const segRatios = (c: CaseResult | null, nseg: number): number[] => {
  const out = new Array(nseg).fill(-1);
  const r = results(); if (!r) return out;
  const cs = c && c.stresses.length ? [c] : r.cases.filter(x => x.stresses.length);
  for (const x of cs) for (const s of x.stresses) out[s.seg] = Math.max(out[s.seg], s.ratio);
  const names = new Set((c ? [c] : cs).map(x => x.name));
  const skipped = new Set((r.unchecked ?? []).filter(u => u.cases.some(n => names.has(n))).map(u => u.element));
  if (skipped.size) r.geom.segs.forEach((sg, i) => { if (i < nseg && skipped.has(sg.element)) out[i] = NaN; });
  return out;
};

/** What a check came to (0.7.24): PASS (true), FAIL (false), not checked (it could not be made: never
 *  a pass), not valid (the case's solve did not settle), or — (nothing here to check). */
export type Verdict = boolean | null | undefined | "not checked" | "incomplete" | "not valid" | "special";
/** A case's solve did not settle: none of its results is valid. */
export const notValid = (c: CaseResult) => c.status === "not settled";
/** A nozzle load whose allowables were entered but which the engine could not check (nothing holds
 *  the pipe there); a nozzle with no allowables, or a harmonic case's amplitudes, has nothing to check. */
export const nozzleNotChecked = (c: CaseResult, z: CaseResult["nozzles"][number]) =>
  z.pass === null && !(c.spectrum && c.kind === "ope") && (model()?.nozzles.find(n => n.id === z.nozzle)?.allow ?? []).some(v => v > 0);
/** A row of a case: a not-valid case's rows are not valid, whatever their numbers say. */
export const rowVerdict = (c: CaseResult, pass: Verdict): Verdict => notValid(c) ? "not valid" : pass;
/** A case's verdict: not valid when its solve did not settle; FAIL when anything checked fails;
 *  incomplete (or not checked, when nothing was) when a check that applies could not be made; PASS
 *  only when everything that applies was checked and passed; — when nothing in it is checked. */
export const caseVerdict = (c: CaseResult): Verdict => {
  if (notValid(c)) return "not valid";
  const eq = c.equipment ?? [], fl = (c.flanges ?? []).filter(f => f.rating > 0);
  const fails = c.stresses.some(s => !s.pass) || c.nozzles.some(z => z.pass === false) || eq.some(e => e.pass === false) || fl.some(f => !f.pass);
  if (fails) return false;
  const checked = c.stresses.length > 0 || c.nozzles.some(z => z.pass === true) || eq.some(e => e.pass === true) || fl.length > 0;
  const missing = (c.unchecked ?? 0) > 0 || c.nozzles.some(z => nozzleNotChecked(c, z)) || eq.some(e => e.pass === null);
  if (missing) return checked ? "incomplete" : "not checked";
  return checked ? true : null;
};
/** The words for a case's solve status that is not plain (0.7.24). */
export const statusText = (c: CaseResult) => c.status === "not settled"
  ? `${c.name}: the one-way and gapped supports and friction did not settle, so its results are not valid and none of its checks is a pass.`
  : c.status === "stabilized" ? `${c.name}: stabilized. Supports that were open or sliding kept a light stiffness of 1 N/mm so the case could be solved; its results are valid, but check those supports.` : "";

/** What an analysis came to, counted (shared by the message after a solve, the status strip and
 *  the report's draft mark): each kind of failing check, what could not be checked, the cases that
 *  are not valid and those whose reactions do not balance. Only valid cases count. */
export const tally = (r: Results) => {
  const valid = r.cases.filter(c => !notValid(c)), nv = r.cases.filter(notValid);
  const applies = r.cases.filter(c => !c.spectrum && !c.combined), na = r.cases.filter(c => c.spectrum || c.combined);
  const bad = applies.filter(c => c.imbalance > 1e-6);
  const stresses = valid.flatMap(c => c.stresses);
  const worst = stresses.reduce((m, s) => Math.max(m, s.ratio), 0);
  const sFails = stresses.filter(s => !s.pass).length;
  const other = ([
    [r.walls.filter(w => !w.pass && !w.thick).length, "minimum wall"],
    // 0.8.8: external pressure and the pressure test, only where their checks ran and failed.
    [(r.pressure?.external ?? []).filter(x => x.pass === false).length, "external pressure"],
    [(r.pressure?.tests ?? []).filter(x => x.pass === false).length, "pressure test"],
    [valid.flatMap(c => c.nozzles).filter(z => z.pass === false).length, "nozzle load"],
    [valid.flatMap(c => c.equipment ?? []).filter(e => e.pass === false).length, "equipment"],
    [valid.flatMap(c => c.flanges ?? []).filter(f => f.rating > 0 && !f.pass).length, "flange"],
    [(r.vessel_links ?? []).filter(x => !x.pass).length, "vessel nozzle"],
  ] as [number, string][]).filter(([n]) => n > 0);
  const fails = sFails + other.reduce((a, [n]) => a + n, 0);
  // What could not be checked: never counted as a pass.
  const els = new Set((r.unchecked ?? []).map(u => u.element)).size;
  const nzs = new Set(valid.flatMap(c => c.nozzles.filter(z => nozzleNotChecked(c, z)).map(z => z.nozzle))).size;
  const eqs = [...new Set(valid.flatMap(c => (c.equipment ?? []).filter(e => e.pass === null).map(e => e.name)))];
  // 0.8.8: walls that need special consideration (thick): not a pass, and not a plain fail.
  const spec = new Set(r.walls.filter(w => w.thick).map(w => w.element)).size;
  // … and external pressure whose checks that apply were not all made (0.8.9: the engine's row
  // verdict is null then; under the European code the screening is the check): never a pass.
  const extNot = (r.pressure?.external ?? []).filter(x => x.pass === null).length;
  // … and pressure tests with a limit that applies left unchecked (0.8.9: incomplete).
  const testNot = (r.pressure?.tests ?? []).filter(x => x.pass === null).length;
  return { valid, nv, applies, na, bad, worst, sFails, other, fails, els, nzs, eqs, spec, extNot, testNot };
};

/** The message after a solve (0.7.24): each kind of failing check counted on its own (0.7.1:
 *  "6 checks fail" read as failing stresses when the 6 were nozzle loads), what could not be
 *  checked and which cases are not valid; "every check passes" only when every check that applies
 *  was made and passed. Equilibrium is claimed only for the cases it applies to. */
export const solveMessage = (r: Results, ms: string) => {
  const names = (l: CaseResult[]) => l.map(c => c.name).join(", ");
  const plural = (n: number, one: string, many = one + "s") => `${n} ${n === 1 ? one : many}`;
  const { nv, applies, na, bad, worst, sFails, other, fails, els, nzs, eqs, spec, extNot, testNot } = tally(r);
  const eqTxt = bad.length ? `The reactions do not balance the loads in ${names(bad)}: see Results.`
    : applies.length ? `Reactions balance the loads in every case${na.length ? ` where equilibrium applies (it does not in ${names(na)}: combined without signs, or amplitudes)` : ""}.`
    : "Equilibrium does not apply to these cases (combined without signs, or amplitudes).";
  const otherTxt = other.map(([n, k]) => `${n} ${k} check${n > 1 ? "s" : ""}`).join(", ");
  const nc = [els ? `the code stresses of ${plural(els, "element")}` : "", nzs ? plural(nzs, "nozzle load") : "", eqs.length ? `equipment ${eqs.join(", ")}` : "", spec ? `the wall of ${plural(spec, "element")} (special consideration needed)` : "", extNot ? `the external pressure checks at ${plural(extNot, "place")}` : "", testNot ? `the pressure test limits of ${plural(testNot, "line condition")}` : ""].filter(Boolean);
  const ncTxt = nc.length ? `not checked: ${nc.join(", ")}` : "";
  const nvTxt = nv.length ? `not valid (the supports did not settle): ${names(nv)}` : "";
  const failTxt = fails ? `${sFails ? `${sFails} code stress${sFails > 1 ? "es" : ""} fail` : worst > 0 ? `every code stress ${els ? "that was checked " : ""}passes` : ""}${otherTxt ? `${sFails || worst > 0 ? "; " : ""}${otherTxt} fail${other.length === 1 && other[0][0] === 1 ? "s" : ""}` : ""}`
    : ncTxt || nvTxt ? (worst > 0 ? `every code stress ${els ? "that was checked " : ""}passes` : "") : "every check passes";
  const findings = [failTxt, ncTxt, nvTxt].filter(Boolean).join("; ");
  const tail = worst > 0 || otherTxt || ncTxt || nvTxt ? `${worst > 0 ? `Highest stress ratio ${num(worst, 3)}: ` : ""}${findings}.` : "";
  return { msg: `Analyzed ${r.cases.length} load cases (${r.stats.equations} equations) in ${ms}. ${eqTxt} ${tail}`, clean: !bad.length && !fails && !ncTxt && !nvTxt };
};

/** The model's generation (0.7.19): one more at every edit and every model opened. An answer to a
 *  solve that started on an older generation is not the open model's: it is put aside (the results
 *  stay out of date, or empty for a model just opened), and a solve asked for meanwhile runs then.
 *  Before, an edit made during a solve was marked up to date by the solve's answer, and a model
 *  opened during one showed the previous model's results. */
let gen = 0;
// An edit makes the results out of date unless the engine's hash of the model is still the one they
// were calculated from (a title or notes edit, or an undo back to the analysed model).
export const matches = (r: Results | null = results()) => !!r?.model_hash && r.model_hash === out()?.hash;
onEditHook(() => { gen++; if (results()) setStale(!matches()); });
onLoadHook(() => {
  gen++;
  setResults(null); setStale(false); setCaseId(null); setModeNo(null); setSolveError(null);
  // With Analyze automatically on, a model that opens is analysed too (quietly).
  if (opts().autoAnalyze ?? true) { clearTimeout(timer); timer = window.setTimeout(() => { if (model()?.elements.length) solve(true); }, 300); }
});

/** Run the analysis. Quiet (after an edit, with Analyze automatically on): stay on the tab you are
 *  on, and only speak up when something is wrong or has changed. */
let lastQuiet = "", lastLogged = "";
/** A solve asked for while one runs: null, or whether it is quiet (one asked for aloud wins). */
let again: boolean | null = null;
const solve = async (quiet = false): Promise<void> => {
  if (!model()) return;
  if (solving()) { again = again === null ? quiet : again && quiet; return; }
  setSolving(true);
  const g = gen;
  try {
    const r = await invoke<Results>("analyze");
    if (g !== gen) return;
    batch(() => { setResults(r); setStale(false); setSolveError(null); if (!r.cases.some(c => c.id === caseId())) setCaseId(null); if (!quiet) setTab("results"); });
    const ms = r.stats.ms < 1 ? "under 1 ms" : r.stats.ms < 2000 ? `${Math.round(r.stats.ms)} ms` : `${(r.stats.ms / 1000).toFixed(1)} s`;
    const { msg, clean: allClear } = solveMessage(r, ms);
    const text = [...r.warnings, msg].join(" ");
    // Messages keep what changed: every solve asked for, and a quiet one only when its findings differ.
    const key = text.replace(/ in [\d.]+ (ms|s)\.| in under 1 ms\./, "");
    if (!quiet || key !== lastLogged) { for (const w of r.warnings) note(w, "warn"); note(msg.trim(), "solve"); }
    lastLogged = key;
    setSolverLog(l => [...l.slice(-199), `${new Date().toLocaleTimeString()}  ${r.cases.length} load cases · ${r.stats.equations} equations · ${r.stats.nonzeros} stored entries · residual ${r.stats.residual.toExponential(1)} · ${ms}`, ...r.cases.filter(c => c.iterations > 1).map(c => `          ${c.name}: the one-way, gapped and friction supports and the soil ${notValid(c) ? `did not settle in ${c.iterations} solves: not valid` : `settled in ${c.iterations} solves`}`), ...(r.modes?.length ? [`          ${r.modes.length} natural modes, the lowest ${num(r.modes[0].freq, 4)} Hz`] : [])]);
    const good = !r.warnings.length && allClear;
    if (!quiet) toast(text, good, false);
    else if (!good && text.replace(/ in [\d.]+ (ms|s)\.| in under 1 ms\./, "") !== lastQuiet) toast(text, false, false);
    lastQuiet = good ? "" : text.replace(/ in [\d.]+ (ms|s)\.| in under 1 ms\./, "");
  } catch (e) {
    if (g !== gen) return;
    const s = String(e);
    setResults(null); setSolveError(s);
    setSolverLog(l => [...l.slice(-199), `${new Date().toLocaleTimeString()}  not solved: ${s}`]);
    if (!quiet || s !== lastQuiet) toast(s);
    lastQuiet = s;
    // A model that can move freely: show where.
    const at = /at node (\d+)/.exec(s);
    if (at && !quiet) { setSel({ kind: "node", id: +at[1] }); setView("model"); }
  }
  finally {
    setSolving(false);
    const q = again; again = null;
    if (q !== null && model()?.elements.length) void solve(q);
  }
};
setSolve(() => solve(false));

// Analyze automatically: after an edit settles for a moment, solve again quietly.
let timer = 0;
onEditHook(() => {
  if (!(opts().autoAnalyze ?? true)) return;
  clearTimeout(timer);
  timer = window.setTimeout(() => { if (model()?.elements.length) solve(true); }, 400);
});
