// Results state: the last analysis, whether the model changed since, the load case shown, and what
// the 3D view shows (stress ratio colours, the deformed shape and its scale).
import { createSignal, batch } from "solid-js";
import { Results, CaseResult, invoke, num } from "./api";
import { model, toast, onEditHook, onLoadHook, setTab, opts, setSel, setView, note } from "./store";
import { setSolve } from "./cmds";

export const [results, setResults] = createSignal<Results | null>(null);
export const [stale, setStale] = createSignal(false);
export const [solving, setSolving] = createSignal(false);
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
/** The highest stress ratio of every segment in a case (or over every checked case). */
export const segRatios = (c: CaseResult | null, nseg: number): number[] => {
  const out = new Array(nseg).fill(-1);
  const r = results(); if (!r) return out;
  const cs = c && c.stresses.length ? [c] : r.cases.filter(x => x.stresses.length);
  for (const x of cs) for (const s of x.stresses) out[s.seg] = Math.max(out[s.seg], s.ratio);
  return out;
};

/** The model's generation (0.7.19): one more at every edit and every model opened. An answer to a
 *  solve that started on an older generation is not the open model's: it is put aside (the results
 *  stay out of date, or empty for a model just opened), and a solve asked for meanwhile runs then.
 *  Before, an edit made during a solve was marked up to date by the solve's answer, and a model
 *  opened during one showed the previous model's results. */
let gen = 0;
onEditHook(() => { gen++; if (results()) setStale(true); });
onLoadHook(() => {
  gen++;
  setResults(null); setStale(false); setCaseId(null); setModeNo(null);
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
    batch(() => { setResults(r); setStale(false); if (!r.cases.some(c => c.id === caseId())) setCaseId(null); if (!quiet) setTab("results"); });
    const bad = r.cases.filter(c => c.imbalance > 1e-6);
    const worst = r.cases.flatMap(c => c.stresses).reduce((m, s) => Math.max(m, s.ratio), 0);
    // Each kind of check counted on its own (0.7.1: "Highest stress ratio 0.494: 6 checks fail"
    // read as failing stresses when the 6 were nozzle loads).
    const sFails = r.cases.flatMap(c => c.stresses).filter(s => !s.pass).length;
    const other = ([[r.walls.filter(w => !w.pass).length, "minimum wall"], [r.cases.flatMap(c => c.equipment ?? []).filter(e => !e.pass).length, "nozzle load"], [r.cases.flatMap(c => c.flanges ?? []).filter(f => f.rating > 0 && !f.pass).length, "flange"], [(r.vessel_links ?? []).filter(x => !x.pass).length, "vessel nozzle"]] as [number, string][]).filter(([n]) => n > 0);
    const fails = sFails + other.reduce((a, [n]) => a + n, 0);
    const otherTxt = other.map(([n, k]) => `${n} ${k} check${n > 1 ? "s" : ""}`).join(", ");
    const ms = r.stats.ms < 1 ? "under 1 ms" : r.stats.ms < 2000 ? `${Math.round(r.stats.ms)} ms` : `${(r.stats.ms / 1000).toFixed(1)} s`;
    const msg = `Analyzed ${r.cases.length} load cases (${r.stats.equations} equations) in ${ms}. ${bad.length ? `The reactions do not balance the loads in ${bad.map(c => c.name).join(", ")}: see Results.` : "Reactions balance the loads in every case."} ${worst > 0 ? `Highest stress ratio ${num(worst, 3)}: ` : ""}${worst > 0 || otherTxt ? (!fails ? "every check passes." : `${sFails ? `${sFails} code stress${sFails > 1 ? "es" : ""} fail` : worst > 0 ? "every code stress passes" : ""}${otherTxt ? `${sFails || worst > 0 ? "; " : ""}${otherTxt} fail${other.length === 1 && other[0][0] === 1 ? "s" : ""}` : ""}.`) : ""}`;
    const text = [...r.warnings, msg].join(" ");
    // Messages keep what changed: every solve asked for, and a quiet one only when its findings differ.
    const key = text.replace(/ in [\d.]+ (ms|s)\.| in under 1 ms\./, "");
    if (!quiet || key !== lastLogged) { for (const w of r.warnings) note(w, "warn"); note(msg.trim(), "solve"); }
    lastLogged = key;
    setSolverLog(l => [...l.slice(-199), `${new Date().toLocaleTimeString()}  ${r.cases.length} load cases · ${r.stats.equations} equations · ${r.stats.nonzeros} stored entries · residual ${r.stats.residual.toExponential(1)} · ${ms}`, ...r.cases.filter(c => c.iterations > 1).map(c => `          ${c.name}: the one-way, gapped and friction supports and the soil settled in ${c.iterations} solves`), ...(r.modes?.length ? [`          ${r.modes.length} natural modes, the lowest ${num(r.modes[0].freq, 4)} Hz`] : [])]);
    const good = !r.warnings.length && !bad.length && !fails;
    if (!quiet) toast(text, good, false);
    else if (!good && text.replace(/ in [\d.]+ (ms|s)\.| in under 1 ms\./, "") !== lastQuiet) toast(text, false, false);
    lastQuiet = good ? "" : text.replace(/ in [\d.]+ (ms|s)\.| in under 1 ms\./, "");
  } catch (e) {
    if (g !== gen) return;
    const s = String(e);
    setResults(null);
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
