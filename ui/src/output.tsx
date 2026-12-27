// Output (0.6.8): the cases and the reports chosen, written as one spreadsheet file (CSV, opened by
// Excel and every spreadsheet) in the units shown. Each report is a block with its own heading row.
import { For, createSignal } from "solid-js";
import { model, openDialog, call, toast, closeDialog } from "./store";
import { results, stale, notValid, nozzleNotChecked, stressAt } from "./rstate";
import { CaseResult } from "./api";
import { Dialog } from "./ui";
import { toU, unit } from "./units";

const REPORTS: [string, string][] = [["stress", "Code stresses"], ["disp", "Movements"], ["support", "Support loads"], ["design", "Design support loads (all load cases)"], ["nozzle", "Nozzle loads"]];

/** One CSV cell: quoted when it needs to be, and never read as a formula (a leading = + - @ is
 *  kept as text, FAMILY's formula guard). */
const cell = (v: string | number): string => {
  // A number as a spreadsheet reads one: a plain minus sign and exponent (0.7.22: the typographic
  // minus of the window, −12.5, opened as text).
  // 0.7.26: every digit the engine gave (six figures lost precision), and a value that is not a
  // number written as such (it was a blank cell, read as nothing). Text that starts with a space,
  // tab or line break before = + - @ is guarded too, and a carriage return is quoted.
  let s = typeof v === "number" ? (Number.isFinite(v) ? String(v) : Number.isNaN(v) ? "not a number" : v > 0 ? "infinite" : "−infinite") : v;
  if (typeof v === "string" && /^[\s]*[=+\-@]/.test(s)) s = "'" + s;
  return /[",\r\n;]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s;
};
const row = (xs: (string | number)[]) => xs.map(cell).join(",");

/** The CSV for the cases and reports chosen. */
export const toCsv = (cases: number[], reports: string[]): string => {
  const r = results(), m = model(); if (!r || !m) return "";
  const tag = (id: number) => m.supports.find(s => s.id === id)?.tag ?? "";
  const zname = (id: number) => m.nozzles.find(z => z.id === id)?.name ?? "";
  const lines: string[] = [row([`Datum Pipe ${r.version}`, m.name, m.project?.line ?? "", new Date().toISOString().slice(0, 16).replace("T", " ")])];
  const chosen = r.cases.filter(c => cases.includes(c.id));
  // 0.7.24: a case whose solve did not settle is marked on every row it has: its results are not valid.
  const nv = chosen.filter(notValid);
  if (nv.length) lines.push(row([`NOT VALID: ${nv.map(c => c.name).join(", ")}: the one-way and gapped supports and friction did not settle, so these results are not valid and none of their checks is a pass.`]));
  const cn = (c: CaseResult) => notValid(c) ? `${c.name} (NOT VALID)` : c.name;
  const verdict = (c: CaseResult, pass: boolean | null) => notValid(c) ? "NOT VALID" : pass === null ? "" : pass ? "PASS" : "FAIL";
  if (reports.includes("stress")) {
    lines.push("", row(["Code stresses"]), row(["Case", "Point", `Stress (${unit("stress")})`, `Allowable (${unit("stress")})`, "Ratio", "Result", "SIF in-plane", "SIF out-of-plane"]));
    const names = new Set(chosen.map(c => c.name));
    for (const u of (r.unchecked ?? []).filter(x => x.cases.some(n => names.has(n)))) { const e = m.elements.find(x => x.id === u.element); lines.push(row([`NOT CHECKED: element ${e ? `${e.from}-${e.to}` : u.element}: ${u.reason} (${u.cases.filter(n => names.has(n)).join(", ")})`])); }
    for (const c of chosen) for (const s of c.stresses) lines.push(row([cn(c), stressAt(r, s), toU("stress", s.stress), toU("stress", s.allow), s.ratio, verdict(c, s.pass), s.ii, s.io]));
  }
  if (reports.includes("disp")) {
    lines.push("", row(["Movements"]), row(["Case", "Node", `X (${unit("disp")})`, "Y", "Z", `RX (${unit("rot")})`, "RY", "RZ"]));
    for (const c of chosen) for (const [n, pt] of Object.entries(r.geom.node_point)) { const d = c.disp[pt]; if (d) lines.push(row([cn(c), n, ...[0, 1, 2].map(k => toU("disp", d[k])), ...[3, 4, 5].map(k => toU("rot", d[k]))])); }
  }
  if (reports.includes("support")) {
    lines.push("", row(["Support loads (what each support puts on the pipe, global axes, Y up, as in the Support Loads table)"]), row(["Case", "Support", "Node", `FX (${unit("force")})`, "FY", "FZ", `MX (${unit("moment")})`, "MY", "MZ"]));
    for (const c of chosen) for (const x of c.reactions) lines.push(row([cn(c), tag(x.support), x.node, ...[0, 1, 2].map(k => toU("force", x.f[k])), ...[3, 4, 5].map(k => toU("moment", x.f[k]))]));
  }
  if (reports.includes("design") && (r.design ?? []).length) {
    const cn = (id: number) => { const c = r.cases.find(x => x.id === id); return c ? (notValid(c) ? `${c.name} (NOT VALID)` : c.name) : ""; };
    lines.push("", row([`Design support loads (largest and smallest over the load cases ${(r.design_cases ?? []).map(cn).join(", ")}; what each support puts on the pipe, global axes, Y up)`]), row(["Support", "Node", "Load", "Largest", "Case", "Smallest", "Case"]));
    for (const d of r.design ?? []) {
      ["FX", "FY", "FZ", "MX", "MY", "MZ"].forEach((l, k) => { const q = k < 3 ? "force" : "moment"; lines.push(row([tag(d.support), d.node, `${l} (${unit(q)})`, toU(q, d.max[k]), cn(d.max_case[k]), toU(q, d.min[k]), cn(d.min_case[k])])); });
      lines.push(row([tag(d.support), d.node, `Resultant force (${unit("force")})`, toU("force", d.force), cn(d.force_case), "", ""]), row([tag(d.support), d.node, `Resultant moment (${unit("moment")})`, toU("moment", d.moment), cn(d.moment_case), "", ""]));
    }
  }
  if (reports.includes("nozzle")) {
    lines.push("", row(["Nozzle loads (in the nozzle's axes)"]), row(["Case", "Nozzle", "Node", `Axial (${unit("force")})`, "Shear", `Torsion (${unit("moment")})`, "Bending", "Result"]));
    for (const c of chosen) for (const z of c.nozzles) lines.push(row([cn(c), zname(z.nozzle), z.node, toU("force", z.local[0]), toU("force", z.shear), toU("moment", z.local[3]), toU("moment", z.bending), nozzleNotChecked(c, z) && !notValid(c) ? "NOT CHECKED" : verdict(c, z.pass)]));
  }
  return lines.join("\r\n") + "\r\n";
};

export const outputDialog = () => {
  const r = results();
  if (!r) return toast("Analyze (F5) first: the output is the results of the cases you choose.");
  openDialog(() => {
    const [cases, setCases] = createSignal<number[]>(r.cases.filter(c => c.kind !== "ope" || r.cases.length < 6).map(c => c.id));
    const [reps, setReps] = createSignal<string[]>(["stress", "support"]);
    const flip = <T,>(l: T[], x: T) => l.includes(x) ? l.filter(y => y !== x) : [...l, x];
    const save = async () => {
      // 0.7.24: results that no longer match the model are not written out.
      if (stale()) { toast("The model changed since this analysis: press F5, then save the spreadsheet."); return false; }
      if (!cases().length || !reps().length) { toast("Choose at least one case and one report."); return false; }
      const path = await call<string | null>("save_file", { name: `${model()?.name || "piping"} results.csv`, data: toCsv(cases(), reps()) });
      if (path) { toast("Saved the results as a spreadsheet file (CSV): it opens in Excel.", true); closeDialog(); }
      return false;
    };
    return (
      <Dialog title="Output: cases and reports" ok={save} okText="Save as a spreadsheet" okOff={stale()} okTitle={stale() ? "The results are out of date: press F5 to analyze again first" : undefined} help="results">
        <p class="muted">Tick the load cases and the reports; they are written as one spreadsheet file (CSV, which Excel opens) in the units shown.</p>
        {stale() && <p class="warnline outstale">The model changed since this analysis, so these results are out of date and cannot be saved. Press F5 to analyze again, then save.</p>}
        <div class="outgrid">
          <div><b class="cap">Load cases</b><For each={r.cases}>{c => <label class="chk"><input type="checkbox" checked={cases().includes(c.id)} onChange={() => setCases(flip(cases(), c.id))} />{c.name}</label>}</For>
            <p class="ibtns"><button class="btn sm" onClick={() => setCases(r.cases.map(c => c.id))}>All</button><button class="btn sm" onClick={() => setCases([])}>None</button></p></div>
          <div><b class="cap">Reports</b><For each={REPORTS}>{([k, l]) => <label class="chk"><input type="checkbox" checked={reps().includes(k)} onChange={() => setReps(flip(reps(), k))} />{l}</label>}</For></div>
        </div>
      </Dialog>
    );
  });
};
