// The stress report: the title block, the input echo (pipes, materials, line conditions, elements,
// supports, nozzles), the load cases, and once analysed the results sections. Each block is a
// function so the print page can lay the report out on as many pages as it needs.
// 0.7.23, the report builder (copied from Datum Mesh's): the report is made of named sections, which
// print in the order chosen, can be left out, and number themselves; with your notes, the full tables
// of the load cases you choose, and what was checked and what was not. The choices are the model's
// (ReportSetup), so they are saved with it and undo like any edit.
import { For, Show, JSX, onMount } from "solid-js";
import { Model, ReportSetup, num, codeName, codeBody, opeCases } from "./api";
import { checkText } from "./results";
import { call, setBackstage, model, act } from "./store";
import { Help } from "./help";
import { TitleBlock, version, setVersion } from "./print";
import { fmt, unit, toU } from "./units";
import { compName } from "./table";
import { supName } from "./panels";
import { recipeText, patName } from "./props";

export type Block = () => JSX.Element;
/** A section's title (numbered when it prints) and its blocks. */
export type Part = { title: string; blocks: Block[] };
/** What the results give the report: their sections, the line shown before they exist, and what
 *  was checked and what was not. */
export type ResultParts = { parts: Record<string, Part>; pending?: Block; ran: string[]; not: string[] };
let resultParts: (m: Model) => ResultParts = () => ({ parts: {}, pending: () => <p class="muted">Analyze the model (F5) to add the stress summary, support loads, nozzle loads and the equilibrium checks.</p>, ran: [], not: [] });
export const setResultBlocks = (f: (m: Model) => ResultParts) => { resultParts = f; };
let isoPages: (m: Model, w: number, h: number) => JSX.Element[] = () => [];
export const setIsoPages = (f: (m: Model, w: number, h: number) => JSX.Element[]) => { isoPages = f; };
export const reportExtras = (m: Model, w: number, h: number) => isoPages(m, w, h);
let vesselBlocks: () => Block[] = () => [];
export const setVesselBlocks = (f: () => Block[]) => { vesselBlocks = f; };
let instrumentBlocks: () => Block[] = () => [];
export const setInstrumentBlocks = (f: () => Block[]) => { instrumentBlocks = f; };
/** Whether the report is a draft (0.8.5), and why: no results, results out of date or of another
 *  model, a case not valid, or checks that could not be made. With the model's hash and the hash of
 *  the model the results were calculated from, so a reader sees whether they match. */
export type Draft = { draft: boolean; why: string[]; model: string; results: string | null };
let draftInfo: () => Draft = () => ({ draft: false, why: [], model: "", results: null });
export const setDraftInfo = (f: () => Draft) => { draftInfo = f; };
export const reportDraft = () => draftInfo();
/** The hashes in words, for the cover and the last line. */
const hashLine = (d: Draft) => d.model ? `Model ${d.model}${d.results ? ` · results calculated from model ${d.results}${d.results === d.model ? " (they match)" : " (they do not match)"}` : " · no results"}` : "";

/** The checks the vessels and the instruments ran, and what they leave out. */
const checkedHooks: (() => { ran: string[]; not: string[] })[] = [];
export const addCheckedHook = (f: () => { ran: string[]; not: string[] }) => { checkedHooks.push(f); };

/** The report's sections, in their usual order. The title is always first and cannot be left out;
 *  the contents are left out unless chosen. */
export const SECTIONS: [string, string][] = [
  ["cover", "Title, title block and basis"], ["contents", "Contents"], ["input", "Input"], ["cases", "Load cases"],
  ["basis", "Basis of the analysis"], ["summary", "Stress summary"], ["stresses", "Highest stresses"], ["supports", "Support loads"], ["design", "Design support loads"], ["schedule", "Support schedule"],
  ["hangers", "Spring hangers"], ["equipment", "Rotating equipment"], ["flanges", "Flange leakage"], ["reliefs", "Relief valve thrust"],
  ["soil", "Soil loads on buried pipe"], ["joints", "Expansion joint movements"], ["modes", "Natural modes"], ["nozzles", "Nozzle loads"],
  ["walls", "Minimum wall"], ["pressure", "External pressure, pressure test and thick wall"], ["equilibrium", "Equilibrium checks"], ["tables", "Results for the chosen load cases"],
  ["vessels", "Vessels"], ["instruments", "Thermowells"], ["warnings", "Warnings from the analysis"], ["checked", "What was checked, and what was not"], ["notes", "Your notes"],
];
const KEYS = SECTIONS.map(x => x[0]);
const RESULT_KEYS = new Set(["basis", "summary", "stresses", "supports", "design", "schedule", "hangers", "equipment", "flanges", "reliefs", "soil", "joints", "modes", "nozzles", "walls", "pressure", "equilibrium", "tables", "warnings"]);
export const sectionName = (k: string) => SECTIONS.find(x => x[0] === k)?.[1] ?? k;
const setup = (m: Model | undefined): ReportSetup => ({ order: m?.report?.order ?? [], off: m?.report?.off ?? [], notes: m?.report?.notes ?? "", cases: m?.report?.cases ?? [] });
/** The sections in print order: those listed in the model's order (unknown keys skipped), and each
 *  one not listed in its usual place, after the section it usually follows. */
export const sectionOrder = (m: Model | undefined): string[] => {
  const list = [...new Set(setup(m).order.filter(k => KEYS.includes(k) && k !== "cover"))];
  KEYS.forEach((k, i) => {
    if (k === "cover" || list.includes(k)) return;
    let at = -1;
    for (let q = i - 1; q >= 0 && at < 0; q--) at = list.indexOf(KEYS[q]);
    list.splice(at + 1, 0, k);
  });
  return ["cover", ...list];
};
/** The sections left out: those the model lists, and the contents unless the order names them
 *  (the usual report, whose order is empty, has none). */
export const sectionsOff = (m: Model | undefined): Set<string> => {
  const r = setup(m);
  return new Set([...r.off.filter(k => k !== "cover"), ...(r.order.includes("contents") ? [] : ["contents"])]);
};
/** Send the report's choices, the whole order and every section left out each time. */
export const setReport = (patch: Partial<ReportSetup>) => {
  const m = model(); if (!m) return;
  const r = setup(m);
  return act({ SetReport: { report: { order: sectionOrder(m), off: [...sectionsOff(m)], notes: r.notes, cases: r.cases, ...patch } } });
};

const v = (q: Parameters<typeof fmt>[0], x: number) => num(toU(q, x), 4);

export const ReportBody = (p: { m: Model }): Block[] => {
  const m = p.m;
  const name = (l: { id: number; name: string }[], id: number) => l.find(x => x.id === id)?.name ?? "?";
  const cover: Block = () => <div data-sec="cover"><Show when={reportDraft().draft}><div class="rdraft"><b>DRAFT</b><span>Not for issue: {reportDraft().why.join("; ")}.</span></div></Show><h2>{m.project.project || m.name}</h2><TitleBlock m={m} />
      <Show when={reportDraft().model}><p class="rhash small">{hashLine(reportDraft())}</p></Show><Show when={m.notes}><p>{m.notes}</p></Show>
      <p class="muted small">{m.elements.length ? <>Calculated using the published equations of {codeName(m.settings.code)}{m.settings.edition ? `, ${m.settings.edition} (as entered)` : ""}; not affiliated with or endorsed by {codeBody(m.settings.code)}.</> : <>No piping in this model: each section below names the published equations it is calculated with.</>} Allowable stresses are the user's inputs. Results must be checked by a qualified engineer against the code edition that applies to the project.</p></div>;
  const input: Block[] = [
    () => <div><h4>Pipes</h4>
      <table class="tbl"><thead><tr><th>Pipe</th><th class="r">OD ({unit("len")})</th><th class="r">Wall</th><th class="r">Corrosion</th><th class="r">Mill tol.</th><th class="r">Insulation</th><th class="r">Ins. density ({unit("density")})</th><th class="r">Contents ({unit("density")})</th></tr></thead><tbody>
        <For each={m.pipes}>{x => <tr><td>{x.name}</td><td class="r">{v("len", x.od)}</td><td class="r">{v("len", x.wall)}</td><td class="r">{v("len", x.corrosion)}</td><td class="r">{num(x.mill * 100, 3)} %</td><td class="r">{v("len", x.ins_t)}</td><td class="r">{v("density", x.ins_rho)}</td><td class="r">{v("density", x.fluid_rho)}</td></tr>}</For></tbody></table></div>,
    () => <div><h4>Materials</h4>
      <For each={m.materials}>{x => <div class="rmat"><b>{x.name}</b> · density {fmt("density", x.rho)} · ν {x.nu} · E {x.quality}, W {x.weld}, Y {x.y}
        <table class="tbl"><thead><tr><th>{unit("temp")}</th><For each={x.e}>{r => <th class="r">{v("temp", r[0])}</th>}</For></tr></thead><tbody>
          <tr><td>E ({unit("modulus")})</td><For each={x.e}>{r => <td class="r">{v("modulus", r[1])}</td>}</For></tr></tbody></table>
        <table class="tbl"><thead><tr><th>{unit("temp")}</th><For each={x.alpha}>{r => <th class="r">{v("temp", r[0])}</th>}</For></tr></thead><tbody>
          <tr><td>α ({unit("expansion")})</td><For each={x.alpha}>{r => <td class="r">{v("expansion", r[1])}</td>}</For></tr></tbody></table>
        <table class="tbl"><thead><tr><th>{unit("temp")}</th><For each={x.allow}>{r => <th class="r">{v("temp", r[0])}</th>}</For></tr></thead><tbody>
          <tr><td>S ({unit("stress")})</td><For each={x.allow}>{r => <td class="r">{v("stress", r[1])}</td>}</For></tr></tbody></table>
        <Show when={(x.sy ?? []).length}><table class="tbl"><thead><tr><th>{unit("temp")}</th><For each={x.sy}>{r => <th class="r">{v("temp", r[0])}</th>}</For></tr></thead><tbody>
          <tr><td>Sy ({unit("stress")})</td><For each={x.sy}>{r => <td class="r">{v("stress", r[1])}</td>}</For></tr></tbody></table><p class="muted small">Yield: {x.sy_source || "source not stated"}</p></Show>
        <p class="muted small">{x.source}</p></div>}</For></div>,
    // 0.8.8: the pipes' external pressure inputs, where any is given.
    ...(m.pipes.some(x => (x.stiffener ?? 0) > 0 || (x.ug28?.a ?? 0) > 0 || (x.ug28?.b ?? 0) > 0) ? [() => <div><h4>External pressure inputs</h4>
      <table class="tbl"><thead><tr><th>Pipe</th><th class="r">Stiffeners ({unit("coord")})</th><th class="r">Ovality</th><th class="r">αf</th><th class="r">A</th><th class="r">B ({unit("stress")})</th><th>Left of curve</th><th>Chart and edition</th></tr></thead><tbody>
        <For each={m.pipes}>{x => <tr><td>{x.name}</td><td class="r">{(x.stiffener ?? 0) > 0 ? v("coord", x.stiffener!) : "none"}</td><td class="r">{num((x.ovality ?? 0.005) * 100, 3)} %</td><td class="r">{x.alpha_f ?? 1}</td><td class="r">{x.ug28?.a || "—"}</td><td class="r">{x.ug28?.b ? v("stress", x.ug28.b) : "—"}</td><td>{x.ug28?.left ? "yes" : ""}</td><td>{x.ug28?.source || (x.ug28?.a || x.ug28?.b ? "not stated" : "")}</td></tr>}</For></tbody></table></div>] : []),
    () => <div><h4>Line conditions</h4>
      <table class="tbl"><thead><tr><th>Conditions</th><For each={opeCases(m)}>{i => <th class="r">T{i + 1}</th>}</For><For each={opeCases(m)}>{i => <th class="r">P{i + 1}</th>}</For><th class="r">Hydrotest</th></tr></thead><tbody>
        <For each={m.conds}>{c => <tr><td>{c.name}</td><For each={opeCases(m)}>{i => <td class="r">{fmt("temp", c.t[i])}</td>}</For><For each={opeCases(m)}>{i => <td class="r">{fmt("press", c.p[i])}</td>}</For><td class="r">{fmt("press", c.hydro)}</td></tr>}</For></tbody></table>
      <p class="muted small">Installed temperature {fmt("temp", m.settings.ambient)}; {m.settings.cycles} displacement cycles; {m.settings.liberal ? "liberal" : "basic"} allowable stress range; bend pressure correction {m.settings.bend_pressure ? "on" : "off"}; pressure elongation {m.settings.pressure_elongation ? "on" : "off"}; branch section modulus {m.settings.branch_ze ? "effective (Ze)" : "of the branch pipe"}; wind {(m.settings.wind_profile ?? []).length ? `by height (${(m.settings.wind_profile ?? []).map(r => `${fmt("wpress", r[1])} at ${fmt("coord", r[0])}`).join(", ")}) × Cd ${m.settings.wind_cd} towards (${m.settings.wind_dir.join(", ")})` : m.settings.wind_q > 0 ? `${fmt("wpress", m.settings.wind_q)} × Cd ${m.settings.wind_cd} towards (${m.settings.wind_dir.join(", ")})` : "none"}; static seismic {m.settings.seis.some(v => v !== 0) ? `(${m.settings.seis.join(", ")}) g` : "none"}{m.settings.occ_both ? "; wind and seismic in both directions" : ""}.</p>
      <Show when={(m.settings.modes ?? 0) > 0}><p class="muted small">Dynamics: {m.settings.modes} natural modes; damping ratio {m.settings.damping ?? 0.05}; supports in the modes {(m.settings.modal_state ?? 0) > 0 ? `as operating case ${m.settings.modal_state} left them` : "as installed (all touching)"}, friction left out{(m.settings.spectrum ?? []).length ? `; response spectrum ${(m.settings.spectrum ?? []).map(r => `${num(r[0], 4)} Hz ${num(r[1], 4)} g`).join(", ")} with factors (${(m.settings.rs_dir ?? [0, 0, 0]).join(", ")}) in X, Y, Z${(m.settings.dir_spectra ?? [[], [], []]).map((sp, d) => sp.length ? `; in ${"XYZ"[d]} its own spectrum ${sp.map(r => `${num(r[0], 4)} Hz ${num(r[1], 4)} g`).join(", ")}` : "").join("")}${m.settings.missing_mass ? "; with the missing-mass correction" : "; without the missing-mass correction"}` : ""}{m.settings.harmonic ? `; harmonic load at node ${m.settings.harmonic.node}: force ${m.settings.harmonic.f.map(x => v("force", x)).join(", ")} ${unit("force")}, moment ${m.settings.harmonic.m.map(x => v("moment", x)).join(", ")} ${unit("moment")} at ${num(m.settings.harmonic.freq, 4)} Hz` : ""}.</p></Show></div>,
    () => <div><h4>Elements</h4>
      <table class="tbl small"><thead><tr><th>From</th><th>To</th><th class="r">DX ({unit("coord")})</th><th class="r">DY</th><th class="r">DZ</th><th>Pipe</th><th>Material</th><th>Conditions</th><th>Component</th></tr></thead><tbody>
        <For each={m.elements}>{e => <tr><td>{e.from}</td><td>{e.to}</td><For each={e.d}>{d => <td class="r">{d ? v("coord", d) : ""}</td>}</For><td>{name(m.pipes, e.pipe)}</td><td>{name(m.materials, e.material).split(",")[0]}</td><td>{name(m.conds, e.cond)}</td><td>{compName(e.comp)}{e.cold ? ` (cold spring ${v("len", e.cold)} ${unit("len")})` : ""}</td></tr>}</For></tbody></table></div>,
    () => <div><h4>Supports, nozzles and loads</h4>
      <table class="tbl"><thead><tr><th>Node</th><th>Kind</th><th>Tag</th></tr></thead><tbody>
        <For each={m.supports} fallback={<tr><td colSpan={3}>No supports.</td></tr>}>{s => <tr><td>{s.node}</td><td>{supName(s.kind)}{s.k ? ` (${fmt("tstiff", s.k)})` : ""}</td><td>{s.tag}</td></tr>}</For>
        <For each={m.nozzles}>{z => <tr><td>{z.node}</td><td>Nozzle point</td><td>{z.name}</td></tr>}</For>
        <For each={m.loads}>{l => <tr><td>{l.node}</td><td>Force {l.f.map(x => v("force", x)).join(", ")} {unit("force")}; moment {l.m.map(x => v("moment", x)).join(", ")} {unit("moment")}{l.pattern ? `; load pattern ${patName(m, l.pattern)}` : ""}</td><td /></tr>}</For></tbody></table></div>,
    ...((m.soils ?? []).length ? [() => <div><h4>Soils (buried pipe)</h4>
      <table class="tbl"><thead><tr><th>Soil</th><th class="r">Depth ({unit("coord")})</th><th class="r">γ ({unit("uweight")})</th><th class="r">φ (°)</th><th class="r">c ({unit("wpress")})</th><th class="r">f</th><th class="r">α</th><th>Elements</th></tr></thead><tbody>
        <For each={m.soils}>{s => <tr><td>{s.name}</td><td class="r">{v("coord", s.depth)}</td><td class="r">{v("uweight", s.gamma)}</td><td class="r">{s.phi}</td><td class="r">{v("wpress", s.c)}</td><td class="r">{s.f}</td><td class="r">{s.alpha}</td><td>{m.elements.filter(e => e.soil === s.id).map(e => `${e.from}–${e.to}`).join(", ")}</td></tr>}</For></tbody></table>
      <p class="muted small">The soil's resistances along, across, up and down are worked out from these by classical soil mechanics (Help › Sources), elastic up to the ultimate and then yielding; values given by the user replace them.</p></div>] : []),
    ...((m.jackets ?? []).length ? [() => <div><h4>Jackets (jacketed pipe)</h4>
      <table class="tbl"><thead><tr><th>Jacket</th><th>Pipe</th><th>Material</th><th>Line conditions</th><th>Elements</th></tr></thead><tbody>
        <For each={m.jackets}>{j => <tr><td>{j.name}</td><td>{m.pipes.find(p => p.id === j.pipe)?.name}</td><td>{m.materials.find(x => x.id === j.material)?.name}</td><td>{m.conds.find(x => x.id === j.cond)?.name}</td><td>{m.elements.filter(e => e.jacket === j.id).map(e => `${e.from}–${e.to}`).join(", ")}</td></tr>}</For></tbody></table>
      <p class="muted small">The core and the jacket are two pipes on the same nodes, joined at every node; each is checked with the piping code's equations, the jacket's pressure acting on the annulus. The core's collapse under the jacket's pressure is not checked.</p></div>] : []),
  ];
  const cases: Block[] = [
    () => <div>
      <table class="tbl"><thead><tr><th>Case</th><th>Kind</th><th>Made of</th><th>Check</th></tr></thead><tbody>
        <For each={m.cases}>{c => <tr><td>{c.name}</td><td>{c.kind.toUpperCase()}</td><td>{recipeText(c, m.cases)}</td><td>{checkText(c.kind)}</td></tr>}</For></tbody></table>
      <p class="muted small">W weight (pipe, contents, insulation, cladding, components, extra loads); T thermal; D imposed displacements; P pressure; HP hydrotest pressure; CS cold spring.</p></div>,
  ];
  const rp = m.elements.length ? resultParts(m) : null;
  const vb = vesselBlocks(), ib = instrumentBlocks(), notes = setup(m).notes;
  const parts: Record<string, Part | undefined> = {
    input: { title: "Input", blocks: input }, cases: { title: "Load cases", blocks: cases },
    ...(rp?.parts ?? {}),
    vessels: vb.length ? { title: "Vessels", blocks: vb } : undefined,
    instruments: ib.length ? { title: "Thermowells", blocks: ib } : undefined,
    checked: { title: "What was checked, and what was not", blocks: [() => checkedBlock(m, rp)] },
    notes: notes.trim() ? { title: "Your notes", blocks: [() => <p class="rbnote">{notes}</p>] } : undefined,
  };
  const off = sectionsOff(m), order = sectionOrder(m).filter(k => !off.has(k));
  // The sections number themselves in print order; one with nothing to show is left out.
  const shown = new Map<string, string>();
  for (const k of order) { const pt = parts[k]; if (pt?.blocks.length && !(rp?.pending && RESULT_KEYS.has(k))) shown.set(k, `${shown.size + 1}. ${pt.title}`); }
  const blocks: Block[] = [];
  let pending = false;
  for (const k of order) {
    if (k === "cover") blocks.push(cover);
    else if (k === "contents") blocks.push(() => <div data-sec="contents" class="rcontents"><h3>Contents</h3><ul>{[...shown.values()].map(t => <li>{t}</li>)}</ul></div>);
    else if (rp?.pending && RESULT_KEYS.has(k)) { if (!pending) { pending = true; blocks.push(rp.pending); } }
    else {
      const pt = parts[k], t = shown.get(k);
      if (!pt || !t) continue;
      const [first, ...rest] = pt.blocks;
      blocks.push(() => <div data-sec={k}><h3>{t}</h3>{first()}</div>, ...rest);
    }
  }
  blocks.push(() => <p class="muted small">Datum Pipe {version()}{reportDraft().model ? ` · ${hashLine(reportDraft())}` : ""}{reportDraft().draft ? " · DRAFT" : ""} · free and open source (MIT) · https://github.com/Edgar-Mendonca/Datum-Pipe</p>);
  return blocks;
};

/** What was checked, and what was not (0.7.23): only the checks that ran on this model, from the
 *  results and the vessels' and thermowells' checks; then plainly what none of them covers. */
const checkedBlock = (m: Model, rp: ResultParts | null) => {
  const hooks = checkedHooks.map(f => f());
  const ran = [...(rp?.ran ?? []), ...hooks.flatMap(h => h.ran)];
  const not = [...(rp?.not ?? []), ...hooks.flatMap(h => h.not)];
  if (m.elements.length) not.push(
    "Allowable stresses and the material data are your inputs, pre-filled with typical values: check them against the code edition that applies.",
    "Local stresses in the vessel or equipment shell around a nozzle are not calculated: the loads on the nozzles are given for that check.",
    "Anything the model leaves out is not checked: loads not entered (slug flow or water hammer, for example), the supporting steel and foundations, and the equipment's own design.");
  return <div class="rchecked">
    <p class="muted small">Only the checks that ran on this model are listed. Results must be checked by a qualified engineer.</p>
    <h4>Checked</h4>
    {ran.length ? <ul class="ran">{ran.map(t => <li>{t}</li>)}</ul> : <p class="ran muted">No checks have run on this model yet.</p>}
    <h4>Not checked</h4>
    <ul class="notran">{not.map(t => <li>{t}</li>)}</ul>
    <p class="muted small">The engine's own benchmarks, each against a known answer, are listed in Help › Verification for the version that made this report{version() ? ` (${version()})` : ""}.</p>
  </div>;
};

/** The Report view: the stress report on screen, with a button to print it. */
export const ReportPage = () => {
  onMount(async () => { if (!version()) setVersion(await call<string>("version") ?? ""); });
  return <div class="page">
    <h1>Report <Help k="report" /></h1>
    <p class="muted">The stress report as it prints: the input, the load cases, and once analysed the stress summary, support and nozzle loads, the isometric and the equilibrium checks. <button class="btn pri sm" onClick={() => setBackstage("print")}>Print or save as PDF</button></p>
    <details class="rbdet"><summary>Sections, their order, the full tables and your notes</summary><Builder /></details>
    <div class="rsheet"><Show when={model()}>{mm => <div class="preport">{ReportBody({ m: mm() }).map(b => b())}</div>}</Show></div>
  </div>;
};

/** The report builder (0.7.23, from Datum Mesh's): a tick for each section, ↑ and ↓ to move it,
 *  the load cases whose full tables go in, and your notes. Every change is an edit of the model. */
export const Builder = () => {
  const order = () => sectionOrder(model()), off = () => sectionsOff(model()), r = () => setup(model());
  const move = (k: string, d: number) => { const o = order(), i = o.indexOf(k), j = i + d; if (i < 1 || j < 1 || j >= o.length) return; [o[i], o[j]] = [o[j], o[i]]; setReport({ order: o }); };
  const tick = (k: string, on: boolean) => { const o = [...off()].filter(x => x !== k); setReport({ off: on ? o : [...o, k] }); };
  const pick = (id: number, on: boolean) => { const c = r().cases.filter(x => x !== id); setReport({ cases: on ? [...c, id] : c }); };
  return <div class="rbuild">
    <For each={order()}>{(k, i) => <div class="rbrow" data-k={k}>
      <label class="chk"><input type="checkbox" checked={!off().has(k)} disabled={k === "cover"} onChange={e => tick(k, e.currentTarget.checked)} />{sectionName(k)}</label>
      <span class="rbmv"><button class="x" title="Earlier in the report" disabled={i() <= 1} onClick={() => move(k, -1)}>↑</button><button class="x" title="Later in the report" disabled={i() === 0 || i() === order().length - 1} onClick={() => move(k, 1)}>↓</button></span></div>}</For>
    <div class="rbcases"><small class="muted">Full tables (the movements at every point, the support loads and the code stresses) for</small>
      <For each={model()?.cases ?? []} fallback={<small class="muted">no load cases yet.</small>}>{c => <label class="chk"><input type="checkbox" checked={r().cases.includes(c.id)} onChange={e => pick(c.id, e.currentTarget.checked)} />{c.name}</label>}</For></div>
    <label class="rbnotes"><span class="muted small">Your notes (printed as their own section)</span><textarea rows="4" value={r().notes} onChange={e => setReport({ notes: e.currentTarget.value })} placeholder="What was asked, what was assumed, what the results mean." /></label>
    <p class="muted small">Kept with the model: saved in its file, and undone like any edit.</p>
  </div>;
};
