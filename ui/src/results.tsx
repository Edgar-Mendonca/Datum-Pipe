// Results: the ribbon's Results tab and the Results view, with a tab per load case and the tables
// the engine computed: summary, displacements, forces and moments, support loads, nozzle loads,
// code stresses, minimum wall and the equilibrium check.
import { For, Show, createSignal, createMemo, JSX } from "solid-js";
import { CaseResult, Results, num, codeName, SteelLoad, V3, EquipRow } from "./api";
import { model, setSel, setView, openMenu, toast } from "./store";
import { C } from "./cmds";
import { G, S, B } from "./ribbon";
import { Help } from "./help";
import { results, stale, solving, show, setShowPart, curCase, setCaseId, setModeNo, Verdict, caseVerdict, notValid, rowVerdict, nozzleNotChecked, statusText, stressAt } from "./rstate";
import { unit, toU, fmt } from "./units";
import { supName } from "./panels";
import { Icon } from "./ui";
import { outputDialog } from "./output";
import { PressureTable, PressureSummary, pressureChecked } from "./pressure";

export const [tableKind, setTableKind] = createSignal("summary");
const TABLES: [string, string][] = [["summary", "Summary"], ["stress", "Code stresses"], ["disp", "Displacements"], ["forces", "Forces and moments"], ["supports", "Support loads"], ["design", "Design loads"], ["schedule", "Support schedule"], ["nozzles", "Nozzle loads"], ["wall", "Minimum wall"], ["pressure", "Pressure"], ["hangers", "Hangers"], ["equip", "Equipment"], ["machines", "Equipment report"], ["flanges", "Flanges"], ["relief", "Relief"], ["joints", "Expansion joints"], ["soil", "Soil"], ["modes", "Modes"], ["equilibrium", "Equilibrium"]];
const KIND: Record<string, string> = { sus: "Sustained", ope: "Operating", exp: "Expansion range", hyd: "Hydrotest", occ: "Occasional" };
const CHECK0: Record<string, string> = { sus: "Sustained stress ≤ Sh", exp: "Stress range ≤ SA", ope: "Loads only", hyd: "Loads only" };
/** What each kind of case is checked against; the occasional factor is the model's. */
export const checkText = (kind: string) => kind === "occ" ? `≤ ${model()?.settings.occ_k ?? 1.33} Sh` : CHECK0[kind];
const openTable = (k: string) => { setTableKind(k); setView("results"); };

// Reactive (0.7.17): a badge drawn before its check arrives (the thermowell tabs) follows it.
// 0.7.24: four looks: PASS, FAIL, NOT CHECKED (grey: the check could not be made, never a pass;
// INCOMPLETE when part of it was) and NOT VALID (amber: the case's solve did not settle); — where
// there is nothing to check. `why` is the tooltip.
const BADGE: Record<string, [string, string]> = { "not checked": ["nchk", "NOT CHECKED"], incomplete: ["nchk", "INCOMPLETE"], "not valid": ["nvalid", "NOT VALID"], special: ["nvalid", "SPECIAL CONSIDERATION"] };
export const Badge = (p: { pass: Verdict; why?: string }) => <>{p.pass === null || p.pass === undefined ? <span class="muted">—</span>
  : typeof p.pass === "string" ? <span class={BADGE[p.pass][0]} title={p.why ?? (p.pass === "not valid" ? "The supports did not settle in this case: its results are not valid." : p.pass === "special" ? "The thin-wall equation does not apply here (para. 304.1.2(b)): a thick-wall design is needed. Lamé's stresses are in Results › Pressure." : "Not every check that applies could be made: see the stress summary.")}>{BADGE[p.pass][1]}</span>
  : <span class={p.pass ? "pass" : "fail"} title={p.why}>{p.pass ? "PASS" : "FAIL"}</span>}</>;
/** A case's verdict (0.7.24: see `caseVerdict`). */
const casePass = caseVerdict;
/** A caution mark for a case solved with a light stiffness at open supports (its results are valid). */
export const Caution = (p: { c: CaseResult }) => <Show when={p.c.status === "stabilized"}><span class="caution" title={statusText(p.c)}>⚠ stabilized</span></Show>;
/** Above a not-valid case's tables: its numbers are shown, but none of its checks is a pass. */
const NotValidLine = (p: { c: CaseResult }) => <Show when={notValid(p.c)}><p class="warnline nvline">{statusText(p.c)}</p></Show>;
/** A case's name in a heading, with "not valid" when its solve did not settle. */
const cname = (c: CaseResult) => notValid(c) ? `${c.name} (not valid)` : c.name;
/** What the summary says beside its table (0.7.24): each element whose code stresses were not
 *  checked, why and in which cases, and each case whose solve was not plain. */
export const NotChecked = (p: { r: Results }) => {
  const el = (id: number) => { const e = model()?.elements.find(x => x.id === id); return e ? `${e.from}–${e.to}` : `element ${id}`; };
  const odd = () => p.r.cases.filter(c => c.status && c.status !== "ok");
  return <Show when={(p.r.unchecked ?? []).length || odd().length}>
    <div class="uncheck">
      <Show when={(p.r.unchecked ?? []).length}><h4>Not checked</h4>
        <p class="muted small">The code stresses of these elements could not be checked. Their cases are incomplete, not passes.</p>
        <table class="tbl uctable"><thead><tr><Th>Element</Th><Th>Why</Th><Th>Cases</Th></tr></thead><tbody>
          <For each={p.r.unchecked}>{u => <tr><td>{el(u.element)}</td><td>{u.reason}</td><td>{u.cases.join(", ")}</td></tr>}</For></tbody></table></Show>
      <Show when={odd().length}><h4>How the cases were solved</h4><ul class="cstatus"><For each={odd()}>{c => <li classList={{ nv: notValid(c) }}>{statusText(c)}</li>}</For></ul></Show>
    </div>
  </Show>;
};

export const ResultsRibbon = () => {
  const r = () => results();
  return <>
    <G l="Analyze" h="analyze"><B big i="solve" l="Analyze" run={C.analyze} off={solving()} title="Solve every load case (F5)" /></G>
    <G l="Load Case" h="results"><B big i="cases" l={curCase()?.name ?? "Load Case"} off={!r()} dd={e => openMenu(e, (r()?.cases ?? []).map(c => ({ label: `${c.name} · ${KIND[c.kind]}`, on: c.id === curCase()?.id, run: () => setCaseId(c.id) })))} /></G>
    <G l="Show" h="results"><S><B i="contour" l="Stress Ratio Colours" on={show().colour} off={!r()} run={() => setShowPart({ colour: !show().colour })} /><B i="deform" l="Deformed Shape" on={show().deformed} off={!r()} run={() => setShowPart({ deformed: !show().deformed })} /><B i="play" l="Animate" on={show().anim} off={!r()} run={() => setShowPart({ anim: !show().anim, deformed: true })} /></S></G>
    <G l="Tables" h="results"><S><B i="table" l="Summary" off={!r()} run={() => openTable("summary")} /><B i="table" l="Code Stresses" off={!r()} run={() => openTable("stress")} /><B i="table" l="Displacements" off={!r()} run={() => openTable("disp")} /></S>
      <S><B i="table" l="Support Loads" off={!r()} run={() => openTable("supports")} /><B i="nozzle" l="Nozzle Loads" off={!r()} run={() => openTable("nozzles")} /><B i="table" l="Forces" off={!r()} run={() => openTable("forces")} /></S></G>
    <G l="Output" h="results"><B big i="export" l="Output" off={!r()} run={outputDialog} title="Chosen cases and reports to a spreadsheet file (CSV)" /></G>
    <G l="Report" h="report"><B big i="report" l="Report Builder" run={() => import("./print").then(p => p.openBuilder())} title="The report's sections: which print, in what order, the full tables of the cases you choose, and your notes" /></G>
    <G l="Overstressed" h="code"><B big i="check" l="Next Overstress" off={!r()} run={nextOver} title="Select the next overstressed point, worst first" /><B big i="info" l="Overstressed" off={!r()} dd={e => { const list = over(); openMenu(e, list.length ? list.slice(0, 30).map(o => ({ label: `${o.label} · ${o.case} · ratio ${num(o.ratio, 3)}`, run: () => jump(o.node) })) : [{ label: "Nothing is overstressed", off: true }]); }} /></G>
  </>;
};

/** Every failing point, worst first. */
const over = () => {
  const r = results(); if (!r) return [];
  return r.cases.flatMap(c => c.stresses.filter(s => !s.pass).map(s => ({ case: c.name, ratio: s.ratio, label: stressAt(r, s), node: nodeOf(r, s.point) }))).sort((a, b) => b.ratio - a.ratio);
};
/** The model node nearest a point (bends' near and far points belong to the bend's node). */
const nodeOf = (r: Results, pt: number) => r.geom.points[pt]?.node ?? (parseInt(r.geom.points[pt]?.label ?? "") || null);
const jump = (node: number | null) => { if (node !== null) { setSel({ kind: "node", id: node }); setView("model"); } };
/** Next Overstress (0.6.5): each press selects the next overstressed point, worst first, in its case. */
let overAt = -1;
export const nextOver = () => {
  const list = over(); const r = results();
  if (!list.length || !r) { overAt = -1; return toast("Nothing is overstressed.", true); }
  overAt = (overAt + 1) % list.length;
  const o = list[overAt]; const c = r.cases.find(x => x.name === o.case);
  if (c) setCaseId(c.id);
  jump(o.node);
  toast(`${overAt + 1} of ${list.length} overstressed: ${o.label} in ${o.case}, ratio ${num(o.ratio, 3)}.`, false, false);
};

const Th = (p: { children: JSX.Element; r?: boolean }) => <th class={p.r ? "r" : ""}>{p.children}</th>;
const u = (q: Parameters<typeof unit>[0]) => <span class="unit">{unit(q)}</span>;
const v = (q: Parameters<typeof toU>[0], x: number, sig = 4) => num(toU(q, x), sig);

export const ResultsPage = () => {
  const r = () => results();
  const c = () => curCase();
  return (
    <div class="page results">
      <h1>Results <Help k="results" /><Show when={r()}><span class="muted">{r()!.cases.length} load cases · {r()!.stats.equations} equations · Datum Pipe {r()!.version}</span></Show></h1>
      <Show when={r()} fallback={<div class="emptypage"><Icon n="solve" size={30} /><b>No results yet</b><span>Analyze the model (F5): every load case is solved, the stresses are checked and the support and nozzle loads are worked out.</span><button class="btn pri" onClick={C.analyze}>Analyze</button></div>}>
        <Show when={stale()}><p class="warnline">The model changed since this analysis. Press F5 to analyze again.</p></Show>
        <Show when={r()!.warnings.length}><p class="warnline">{r()!.warnings.join(" ")}</p></Show>
        <div class="rtabs"><For each={TABLES}>{([k, l]) => <button classList={{ on: tableKind() === k }} onClick={() => setTableKind(k)}>{l}</button>}</For></div>
        <Show when={!["summary", "wall", "pressure", "equilibrium", "relief", "modes", "design", "schedule", "machines", "hangers"].includes(tableKind())}>
          <div class="ctabs"><For each={r()!.cases}>{x => <button classList={{ on: x.id === c()?.id }} onClick={() => setCaseId(x.id)}><b>{x.name}</b><small>{KIND[x.kind]}</small><Badge pass={casePass(x)} /><Caution c={x} /></button>}</For></div>
        </Show>
        <div class="rtable">
          <Show when={tableKind() === "summary"}><Summary r={r()!} /></Show>
          <Show when={tableKind() === "stress" && c()}><Stresses r={r()!} c={c()!} /></Show>
          <Show when={tableKind() === "disp" && c()}><Disp r={r()!} c={c()!} /></Show>
          <Show when={tableKind() === "forces" && c()}><Forces r={r()!} c={c()!} /></Show>
          <Show when={tableKind() === "supports" && c()}><Supports r={r()!} c={c()!} /></Show>
          <Show when={tableKind() === "nozzles" && c()}><Nozzles r={r()!} c={c()!} /></Show>
          <Show when={tableKind() === "design"}><DesignTable r={r()!} /></Show>
          <Show when={tableKind() === "schedule"}><ScheduleTable r={r()!} /></Show>
          <Show when={tableKind() === "machines"}><MachineReport r={r()!} /></Show>
          <Show when={tableKind() === "wall"}><Walls r={r()!} /></Show>
          <Show when={tableKind() === "pressure"}><PressureTable r={r()!} /></Show>
          <Show when={tableKind() === "hangers"}><Hangers r={r()!} /></Show>
          <Show when={tableKind() === "equip" && c()}><EquipTable c={c()!} /></Show>
          <Show when={tableKind() === "flanges" && c()}><FlangeTable c={c()!} /></Show>
          <Show when={tableKind() === "relief"}><ReliefTable r={r()!} /></Show>
          <Show when={tableKind() === "soil" && c()}><SoilTable r={r()!} c={c()!} /></Show>
          <Show when={tableKind() === "joints"}><JointTable r={r()!} c={c() ?? undefined} /></Show>
          <Show when={tableKind() === "modes"}><ModesTable r={r()!} /></Show>
          <Show when={tableKind() === "equilibrium"}><Equilibrium r={r()!} /></Show>
        </div>
      </Show>
    </div>
  );
};

export const Summary = (p: { r: Results }) => (<>
  <table class="tbl sumtable"><thead><tr><Th>Case</Th><Th>Kind</Th><Th>Check</Th><Th r>Highest ratio</Th><Th>At</Th><Th r>Stress {u("stress")}</Th><Th r>Allowable</Th><Th>Result</Th><Th r>Equilibrium</Th></tr></thead><tbody>
    <For each={p.r.cases}>{c => { const w = c.worst !== null ? c.stresses[c.worst] : null; return <tr class="f" data-case={c.id} onClick={() => { setCaseId(c.id); setTableKind(c.stresses.length ? "stress" : "supports"); }}>
      <td><b>{c.name}</b></td><td>{KIND[c.kind]}</td><td>{c.spectrum && c.kind === "ope" ? "Amplitudes, not checked" : checkText(c.kind)}</td>
      <td class="r">{w ? num(w.ratio, 3) : "—"}</td><td>{w ? stressAt(p.r, w) : ""}</td><td class="r">{w ? v("stress", w.stress) : ""}</td><td class="r">{w ? v("stress", w.allow) : ""}</td>
      <td><Badge pass={casePass(c)} why={(c.unchecked ?? 0) > 0 ? `${c.unchecked} ${c.unchecked === 1 ? "point" : "points"} of this case could not be checked: see Not checked below.` : undefined} /> <Caution c={c} /></td><td class="r" classList={{ bad: c.imbalance > 1e-6 }}>{c.spectrum || c.combined ? "not applicable" : c.imbalance < 1e-12 ? "< 1e-12" : c.imbalance.toExponential(1)}</td></tr>; }}</For>
    <Show when={p.r.walls.length}><tr class="f" onClick={() => setTableKind("wall")}><td><b>Pressure</b></td><td>Minimum wall</td><td>Nominal wall ≥ needed</td><td class="r">{num(Math.max(...p.r.walls.map(w => w.ratio)), 3)}</td><td /><td /><td /><td><Badge pass={p.r.walls.some(w => !w.pass && !w.thick) ? false : p.r.walls.some(w => w.thick) ? "special" : true} /></td><td /></tr></Show>
    <PressureSummary r={p.r} />
  </tbody></table>
  <NotChecked r={p.r} />
</>);

/** Every expansion joint's movement (0.7.16): in one case, or (in the report) in every case, for
 *  the maker's limits. Opening is the change of length across the joint (its own growth too). */
const JNAME: Record<string, string> = { bellows: "Bellows", hinged: "Hinged", gimbal: "Gimbal", slip: "Slip" };
export const JointTable = (p: { r: Results; c?: CaseResult }) => {
  const el = (id: number) => model()?.elements.find(e => e.id === id);
  const rows = () => (p.c ? [p.c] : p.r.cases).filter(c => (c.joints ?? []).length).flatMap(c => c.joints!.map(j => ({ c, j })));
  return <Show when={rows().length} fallback={<p class="muted">{(p.r.cases.some(c => (c.joints ?? []).length)) ? "This case is a combination that drops signs, or the spectrum's: its joint movements are not one case's movements. Pick another case." : "No expansion joints. Set an element's component to an expansion joint, or a hinged, gimbal or slip joint (Properties › Components)."}</p>}>
    <p class="muted small">The movement across each joint: its change of length (+ opening; its own growth included), the parallel offset of its ends (their mean turn taken out) and the angle between its ends. Compare them with the maker's movement limits. A slip joint sticks while the force its sleeve holds is below its packing friction (the force shown is then the one it holds) and slides once it is above (the force is then its friction, against the movement); + resists its opening. A hinged or single joint has no offset of its own.</p>
    <table class="tbl rtable jtable"><thead><tr><Show when={!p.c}><Th>Case</Th></Show><Th>Element</Th><Th>Kind</Th><Th r>Opening {u("disp")}</Th><Th r>Offset {u("disp")}</Th><Th r>Angle {u("rot")}</Th><Th r>Friction {u("force")}</Th><Th>Slip</Th></tr></thead><tbody>
      <For each={rows()}>{({ c, j }) => { const e = el(j.element); return <tr><Show when={!p.c}><td>{c.name}</td></Show><td>{e ? `${e.from}–${e.to}` : ""}</td><td>{JNAME[j.kind] ?? j.kind}</td><td class="r">{v("disp", j.axial)}</td><td class="r">{v("disp", j.lateral)}</td><td class="r">{v("rot", j.angle)}</td><td class="r">{j.kind === "slip" ? v("force", j.friction) : "—"}</td><td class="jstate">{j.kind === "slip" ? (j.state ?? "—") : "—"}</td></tr>; }}</For>
    </tbody></table>
  </Show>;
};

/** The soil's loads on buried pipe in one case, point by point, and where it has yielded. */
export const SoilTable = (p: { r: Results; c: CaseResult }) => {
  const el = (id: number) => model()?.elements.find(e => e.id === id);
  return <Show when={(p.c.soil ?? []).length} fallback={<p class="muted">No buried pipe{p.c.kind === "exp" || p.c.kind === "occ" ? " loads in this case" : ""}. Put elements in a soil in their Inspector (Buried in), with the soils under Loads › Soils.</p>}>
    <p class="muted small">The force the soil puts on the pipe at each buried point (half of each buried segment's length on either side). Yielded: the soil has reached its ultimate resistance there in some direction, so the pipe slides through it.</p>
    <table class="tbl rtable"><thead><tr><Th>Point</Th><Th>Element</Th><Th r>FX {u("force")}</Th><Th r>FY</Th><Th r>FZ</Th><Th>Soil</Th></tr></thead><tbody>
      <For each={p.c.soil}>{x => { const e = el(x.element); return <tr><td>{p.r.geom.points[x.point]?.label ?? ""}</td><td>{e ? `${e.from}–${e.to}` : ""}</td><For each={[0, 1, 2]}>{k => <td class="r">{v("force", x.force[k])}</td>}</For><td>{x.yielded ? <span class="fail">yielded</span> : "elastic"}</td></tr>; }}</For></tbody></table>
  </Show>;
};

export const Stresses = (p: { r: Results; c: CaseResult; print?: boolean }) => {
  const [worst, setWorst] = createSignal(false);
  // In table order: by element, then along it (its straight part, then its bend).
  const order = createMemo(() => { const m = model(); const idx = new Map((m?.elements ?? []).map((e, i) => [e.id, i])); return (si: number) => idx.get(p.r.geom.segs[si]?.element) ?? 0; });
  const rows = createMemo(() => { const s = [...p.c.stresses]; return worst() ? s.sort((a, b) => b.ratio - a.ratio) : s.sort((a, b) => order()(a.seg) - order()(b.seg)); });
  const el = (si: number) => { const e = model()?.elements.find(x => x.id === p.r.geom.segs[si]?.element); return e ? `${e.from}–${e.to}${p.r.geom.segs[si]?.jacket ? " jacket" : ""}` : ""; };
  return <Show when={p.c.stresses.length} fallback={<p class="muted">{(p.c.unchecked ?? 0) > 0 ? "No point of this case could be checked: see Not checked in the summary." : `${KIND[p.c.kind]} cases have no code stress check: see the support and nozzle loads.`}</p>}>
    <NotValidLine c={p.c} />
    <Show when={(p.c.unchecked ?? 0) > 0}><p class="warnline">{p.c.unchecked} {p.c.unchecked === 1 ? "point" : "points"} of this case could not be checked and {p.c.unchecked === 1 ? "is" : "are"} not listed: see Not checked in the summary. The case is incomplete, not a pass.</p></Show>
    <p class="ibtns"><Show when={!p.print}><label class="chk"><input type="checkbox" checked={worst()} onChange={e => setWorst(e.currentTarget.checked)} />Worst first</label></Show><span class="muted small">{p.c.kind === "sus" ? "Sustained longitudinal stress SL (pressure and weight, wall less corrosion) against the hot allowable Sh." : p.c.kind === "exp" ? "Displacement stress range SE (nominal wall, in- and out-of-plane SIFs) against the allowable range SA." : `Sustained plus occasional stress against ${model()?.settings.occ_k ?? 1.33} Sh.`}</span></p>
    <table class="tbl"><thead><tr><Th>Point</Th><Th>Element</Th><Th r>Stress {u("stress")}</Th><Th r>Allowable</Th><Th r>Ratio</Th><Th r>SIF in / out</Th><Th>Result</Th></tr></thead><tbody>
      <For each={rows()}>{s => <tr class="f" onClick={() => jump(nodeOf(p.r, s.point))}><td>{stressAt(p.r, s)}</td><td>{el(s.seg)}</td><td class="r">{v("stress", s.stress)}</td><td class="r">{v("stress", s.allow)}</td><td class="r"><b>{num(s.ratio, 3)}</b></td><td class="r">{num(s.ii, 3)} / {num(s.io, 3)}</td><td><Badge pass={rowVerdict(p.c, s.pass)} /></td></tr>}</For></tbody></table>
  </Show>;
};

export const Disp = (p: { r: Results; c: CaseResult }) => (
  <table class="tbl"><thead><tr><Th>Point</Th><Th r>DX {u("disp")}</Th><Th r>DY</Th><Th r>DZ</Th><Th r>RX {u("rot")}</Th><Th r>RY</Th><Th r>RZ</Th></tr></thead><tbody>
    <For each={p.c.disp}>{(d, i) => <tr><td>{p.r.geom.points[i()].label}</td><For each={[0, 1, 2]}>{k => <td class="r">{v("disp", Math.abs(d[k]) < 1e-12 ? 0 : d[k], 4)}</td>}</For><For each={[3, 4, 5]}>{k => <td class="r">{v("rot", Math.abs(d[k]) < 1e-14 ? 0 : d[k], 4)}</td>}</For></tr>}</For></tbody></table>
);

const Forces = (p: { r: Results; c: CaseResult }) => {
  const el = (si: number) => { const e = model()?.elements.find(x => x.id === p.r.geom.segs[si]?.element); return e ? `${e.from}–${e.to}${p.r.geom.segs[si]?.jacket ? " jacket" : ""}` : ""; };
  return <>
    <p class="muted small">In the pipe's local axes: x along the pipe (from the From node to the To node), y up (across a vertical pipe: towards X), z across. The force and moment the part towards the From node exerts on the rest.</p>
    <table class="tbl"><thead><tr><Th>Element</Th><Th>Point</Th><Th r>Fx (axial) {u("force")}</Th><Th r>Fy</Th><Th r>Fz</Th><Th r>Mx (torsion) {u("moment")}</Th><Th r>My</Th><Th r>Mz</Th></tr></thead><tbody>
      <For each={p.c.forces}>{(f, i) => <For each={[0, 1]}>{end => <tr><td>{end === 0 ? el(i()) : ""}</td><td>{p.r.geom.points[end === 0 ? p.r.geom.segs[i()].a : p.r.geom.segs[i()].b]?.label}</td><For each={[0, 1, 2]}>{k => <td class="r">{v("force", f[end][k])}</td>}</For><For each={[3, 4, 5]}>{k => <td class="r">{v("moment", f[end][k])}</td>}</For></tr>}</For>}</For></tbody></table>
  </>;
};

/** The state of a one-way, gapped or friction support in a case: "touching", "open, 2.1 mm of
 *  3 mm", "sliding, 1.2 kN (μ 0.3)". */
export const contactText = (c: CaseResult, support: number) => [
  ...(c.contacts ?? []).filter(x => x.support === support)
    .map(x => x.state === "touching" ? "touching" : `${x.state}, ${v("disp", Math.abs(x.movement))} ${unit("disp")}${x.gap > 0 ? ` of ${v("disp", x.gap)}` : ""}`),
  ...(c.friction ?? []).filter(x => x.support === support && x.state !== "free")
    .map(x => `${x.state}, ${v("force", Math.hypot(...x.force))} ${unit("force")} (μ ${x.mu})`),
].join("; ");

export const Supports = (p: { r: Results; c: CaseResult }) => {
  const m = () => model();
  const hot = () => (p.r.hot ?? []).filter(h => h.case === p.c.id);
  return <>
    <p class="muted small">The force and moment each support puts on the pipe, in global axes (Y up): a rest carrying weight shows a positive FY. The support itself carries the same load the other way. One-way rests and supports with a gap show whether they are touching, open or lifted off, with the pipe's movement along them; supports with friction whether they stick or slide, with the friction force (included in the loads).</p>
    <NotValidLine c={p.c} />
    <Show when={p.c.contacts?.length && !notValid(p.c)}><p class="muted small">{p.c.name}: the supports settled after {p.c.iterations} {p.c.iterations === 1 ? "solve" : "solves"}.{p.c.status === "stabilized" ? " Some open or sliding supports kept a light stiffness of 1 N/mm so the case could be solved." : ""}</p></Show>
    <table class="tbl"><thead><tr><Th>Node</Th><Th>Support</Th><Th>Tag</Th><Th>State</Th><Th r>FX {u("force")}</Th><Th r>FY</Th><Th r>FZ</Th><Th r>MX {u("moment")}</Th><Th r>MY</Th><Th r>MZ</Th></tr></thead><tbody>
      <For each={p.c.reactions} fallback={<tr><td colSpan={10} class="muted">No supports.</td></tr>}>{x => { const s = m()?.supports.find(y => y.id === x.support); return <tr class="f" onClick={() => jump(x.node)}><td>{x.node}</td><td>{s ? supName(s.kind) : ""}</td><td>{s?.tag}</td><td>{contactText(p.c, x.support)}</td><For each={[0, 1, 2]}>{k => <td class="r">{v("force", x.f[k])}</td>}</For><For each={[3, 4, 5]}>{k => <td class="r">{v("moment", x.f[k])}</td>}</For></tr>; }}</For></tbody></table>
    <Show when={hot().length && !notValid(p.c)}>
      <h5 class="hotmod">{p.c.name} at the hot modulus</h5>
      <p class="muted small">The analysis uses the installed modulus. Hot, the pipe is softer: here the installed state's load plus the thermal part (this case less the installed state) times Em/Ea, the modulus at this case's temperature over the installed one, of the pipe at the support (the code's reaction equation; a cold spring is in the analysis itself). With one-way supports, gaps or friction it is an estimate.</p>
      <table class="tbl hottbl"><thead><tr><Th>Node</Th><Th>Support</Th><Th>Tag</Th><Th r>Em/Ea</Th><Th r>FX {u("force")}</Th><Th r>FY</Th><Th r>FZ</Th><Th r>MX {u("moment")}</Th><Th r>MY</Th><Th r>MZ</Th></tr></thead><tbody>
        <For each={hot()}>{x => { const s = m()?.supports.find(y => y.id === x.support); return <tr class="f" onClick={() => jump(x.node)}><td>{x.node}</td><td>{s ? supName(s.kind) : ""}</td><td>{s?.tag}</td><td class="r">{num(x.ratio, 4)}</td><For each={[0, 1, 2]}>{k => <td class="r">{v("force", x.f[k])}</td>}</For><For each={[3, 4, 5]}>{k => <td class="r">{v("moment", x.f[k])}</td>}</For></tr>; }}</For></tbody></table>
    </Show>
  </>;
};

/** Design support loads (0.7.7): for each support, the largest and smallest of each force and
 *  moment over the load cases, each with its case, and the largest resultant force and moment. */
export const DesignTable = (p: { r: Results }) => {
  const m = () => model();
  const cname = (id: number) => p.r.cases.find(c => c.id === id)?.name ?? "";
  const taken = () => (p.r.design_cases ?? []).map(cname).join(", ");
  // A value that is nought in every case (a rest's moments) has no case to name.
  const cell = (q: "force" | "moment", val: number, id: number) => <td class="r">{Math.abs(val) < 1e-9 ? "0" : v(q, val)}<small class="dcase">{Math.abs(val) < 1e-9 ? "" : cname(id)}</small></td>;
  return <Show when={(p.r.design ?? []).length} fallback={<p class="muted">No supports, or no load cases to design for (sustained, operating, occasional, hydrotest or a combination).</p>}>
    <p class="muted small">For each support, the largest and smallest of each force and moment over the load cases {taken()}, with the case each comes from; and the largest resultant force and moment. The loads are what the support puts on the pipe, in global axes (Y up), as in Support Loads: the steel carries the same the other way. Expansion ranges and occasional ranges are not loads and are left out; so are the spectrum's and the harmonic case's amplitudes (add the operating case to them in a combination to design for them).</p>
    <table class="tbl design"><thead><tr><Th>Node</Th><Th>Support</Th><Th>Tag</Th><th /><Th r>FX {u("force")}</Th><Th r>FY</Th><Th r>FZ</Th><Th r>MX {u("moment")}</Th><Th r>MY</Th><Th r>MZ</Th><Th r>Largest force</Th><Th r>Largest moment</Th></tr></thead><tbody>
      <For each={p.r.design}>{d => { const s = m()?.supports.find(y => y.id === d.support); return <>
        <tr class="f" onClick={() => jump(d.node)}><td rowSpan={2}>{d.node}</td><td rowSpan={2}>{s ? supName(s.kind) : ""}</td><td rowSpan={2}>{s?.tag}</td><td class="muted">largest</td>
          <For each={[0, 1, 2]}>{k => cell("force", d.max[k], d.max_case[k])}</For><For each={[3, 4, 5]}>{k => cell("moment", d.max[k], d.max_case[k])}</For>
          <td class="r" rowSpan={2}>{v("force", d.force)}<small class="dcase">{cname(d.force_case)}</small></td><td class="r" rowSpan={2}>{d.moment < 1e-9 ? "0" : v("moment", d.moment)}<small class="dcase">{d.moment < 1e-9 ? "" : cname(d.moment_case)}</small></td></tr>
        <tr class="f lo" onClick={() => jump(d.node)}><td class="muted">smallest</td>
          <For each={[0, 1, 2]}>{k => cell("force", d.min[k], d.min_case[k])}</For><For each={[3, 4, 5]}>{k => cell("moment", d.min[k], d.min_case[k])}</For></tr></>; }}</For></tbody></table>
  </Show>;
};

export const Nozzles = (p: { r: Results; c: CaseResult }) => (
  <Show when={p.c.nozzles.length} fallback={<p class="muted">No nozzle points in the model. Select the node at an equipment nozzle and use Supports › Nozzle Point.</p>}>
    <NotValidLine c={p.c} />
    <p class="muted small">The load the pipe puts on each nozzle, in the nozzle's axes: a along the nozzle, b and c across it. Ratios against the allowables you entered (— where none is given).</p>
    <table class="tbl"><thead><tr><Th>Nozzle</Th><Th r>Fa {u("force")}</Th><Th r>Fb</Th><Th r>Fc</Th><Th r>Ma (torsion) {u("moment")}</Th><Th r>Mb</Th><Th r>Mc</Th><Th r>Shear</Th><Th r>Bending</Th><Th r>Ratios a · s · t · b</Th><Th>Result</Th></tr></thead><tbody>
      <For each={p.c.nozzles}>{z => <tr class="f" onClick={() => jump(z.node)}><td>{model()?.nozzles.find(x => x.id === z.nozzle)?.name} ({z.node})</td><For each={[0, 1, 2]}>{k => <td class="r">{v("force", z.local[k])}</td>}</For><For each={[3, 4, 5]}>{k => <td class="r">{v("moment", z.local[k])}</td>}</For>
        <td class="r">{v("force", z.shear)}</td><td class="r">{v("moment", z.bending)}</td><td class="r">{z.ratios.map(x => x ? num(x, 2) : "—").join(" · ")}</td><td><Badge pass={nozzleNotChecked(p.c, z) ? "not checked" : rowVerdict(p.c, z.pass)} why={nozzleNotChecked(p.c, z) ? "Nothing holds the pipe at this nozzle (no anchor or support at its node): its loads are not checked." : undefined} /></td></tr>}</For></tbody></table>
  </Show>
);

export const Hangers = (p: { r: Results }) => <Show when={p.r.hangers?.length} fallback={<p class="muted">No spring hangers. Put one on a node from Supports › Spring Hanger; Analyze sizes it.</p>}>
  <p class="muted small">Hot load H: the weight the hanger carries with the pipe held level there. Travel Δ: its movement from the installed state (with the cold spring pulled in, if there is one) to each operating case (up positive). The spring is the first in the spring table whose working range takes H, the cold load C = H + k Δ₁ and its load in every case C − k Δ, with every case's load variation |k Δ| / H within {num(100 * (model()?.settings.variability ?? 0.25), 3)} %; the governing case is marked. Set the spring to C when installing.</p>
  <table class="tbl hangers"><thead><tr><Th>Node</Th><Th>Tag</Th><Th>Size</Th><Th r>Rate {u("tstiff")}</Th><Th r>Hot load {u("force")}</Th><Th r>Cold load {u("force")}</Th><Th r>Variation</Th><Th r>Range {u("force")}</Th><Th>By case: travel {u("disp")} · load {u("force")}</Th></tr></thead><tbody>
    <For each={p.r.hangers}>{h => <tr class="f" onClick={() => jump(h.node)}><td>{h.node}</td><td>{model()?.supports.find(s => s.id === h.support)?.tag}</td><td>{h.size === "constant" ? "constant-force" : h.size}</td><td class="r">{h.k ? v("tstiff", h.k) : "—"}</td><td class="r">{v("force", h.hot)}</td><td class="r">{v("force", h.cold)}</td><td class="r">{h.k ? `${num(100 * h.variability, 3)} %` : "—"}</td><td class="r">{h.k ? `${v("force", h.range[0])}–${v("force", h.range[1])}` : "—"}</td>
      <td class="bycase"><For each={h.cases ?? [{ case: 1, travel: h.travel, load: h.hot }]}>{c => <span classList={{ gov: c.case === (h.governs ?? 1) && (h.cases ?? []).length > 1 }} title={c.case === h.governs ? "Governs the load variation" : ""}>OPE{c.case}: {v("disp", c.travel)} · {v("force", c.load)}</span>}</For></td></tr>}</For></tbody></table>
</Show>;

/** One line of an equipment check: the value and allowable in display units (the criteria's own
 *  units, lb and ft·lb, stay as the engine gives them), and the ratio. */
const EquipRowLine = (p: { r: EquipRow; c?: CaseResult }) => {
  const q = () => p.r.unit === "N" ? "force" : p.r.unit === "N·m" ? "moment" : null;
  const val = (x: number) => q() ? v(q()!, x) : num(x, 5);
  return <tr><td>{p.r.what}</td><td class="r">{val(p.r.value)}</td><td class="r">{val(p.r.allow)}</td><td>{q() ? unit(q()!) : p.r.unit}</td><td class="r">{num(p.r.ratio, 3)}</td>
    <Show when={p.c}><td><Badge pass={rowVerdict(p.c!, p.r.pass === null || p.r.pass === undefined ? "not checked" : p.r.pass)} why={p.r.pass === null ? "This line has no allowable (0): it is not checked." : undefined} /></td></Show></tr>;
};

/** A support's state in a case of the schedule (0.8.6): a one-way or gapped support's contact, and
 *  friction, as the engine gives them. */
export const steelState = (l: SteelLoad) => [
  l.contact ? (l.contact === "touching" ? "touching" : `${l.contact}, ${v("disp", Math.abs(l.movement))} ${unit("disp")}${l.gap > 0 ? ` of ${v("disp", l.gap)}` : ""}`) : "",
  l.friction ? `${l.friction}, ${v("force", l.friction_force)} ${unit("force")} (μ ${l.mu})` : "",
].filter(Boolean).join("; ");
const GOV: Record<string, string> = { down: "Largest load down", uplift: "Largest uplift", horizontal: "Largest horizontal", axial: "Largest along the pipe", moment: "Largest moment" };
const vec = (a: V3, q?: "coord") => `(${a.map(x => q ? v(q, x, 5) : num(x, 3)).join(", ")})`;

/** The support schedule (0.8.6): per support, the loads on the steel (the pipe's reaction reversed)
 *  in the governing cases, each the whole case's six components; every case on request. */
export const ScheduleTable = (p: { r: Results; print?: boolean }) => {
  const [every, setEvery] = createSignal(false);
  const cname = (id: number) => { const c = p.r.cases.find(x => x.id === id); return c ? (notValid(c) ? `${c.name} (not valid)` : c.name) : ""; };
  const six = (l: SteelLoad) => <><For each={[0, 1, 2]}>{k => <td class="r">{v("force", l.f[k])}</td>}</For><For each={[3, 4, 5]}>{k => <td class="r">{v("moment", l.f[k])}</td>}</For></>;
  return <Show when={(p.r.schedule ?? []).length} fallback={<p class="muted">No supports, or no load cases to design for (sustained, operating, occasional, hydrotest, or a combination that keeps the signs).</p>}>
    <p class="muted small">The loads on the steel: what the pipe puts on each support, which is the support's load on the pipe (Support Loads) with the sign reversed, in global axes with Y up, so a load down on the steel is a negative FY. For each support, the cases with the largest load down, the largest uplift, the largest horizontal load, the largest load along the pipe and the largest moment, each with all six components of that same case: every row is one load that acts at once. Over the cases {(p.r.schedule_cases ?? []).map(cname).join(", ")}; combinations that drop signs are left out (their values are each one's own extreme, not one load).</p>
    <Show when={!p.print}><p class="ibtns"><label class="chk"><input type="checkbox" class="schevery" checked={every()} onChange={e => setEvery(e.currentTarget.checked)} />Every case</label></p></Show>
    <table class="tbl schedule"><thead><tr><Th>Listed as</Th><Th>Case</Th><Th r>Value</Th><Th r>FX {u("force")}</Th><Th r>FY</Th><Th r>FZ</Th><Th r>MX {u("moment")}</Th><Th r>MY</Th><Th r>MZ</Th><Th>State</Th></tr></thead><tbody>
      <For each={p.r.schedule}>{x => <>
        <tr class="shead f" data-support={x.support} onClick={() => jump(x.node)}><td colSpan={10}><b>{x.tag || `Support ${x.support}`}</b> · node {x.node} · {x.kind} · at {vec(x.at, "coord")} {unit("coord")} · pipe {x.axis ? vec(x.axis) : "not one direction (pipes meet at an angle)"}</td></tr>
        <For each={x.governs} fallback={<tr><td colSpan={10} class="muted">No load on the steel in any of the cases.</td></tr>}>{g => <tr class="gov" data-what={g.what} data-case={g.load.case}><td>{GOV[g.what]}</td><td>{cname(g.load.case)}</td><td class="r">{fmt(g.what === "moment" ? "moment" : "force", g.value)}</td>{six(g.load)}<td>{steelState(g.load)}</td></tr>}</For>
        <Show when={every()}><For each={x.loads}>{l => <tr class="lo" data-case={l.case}><td class="muted">case</td><td>{cname(l.case)}</td><td />{six(l)}<td>{steelState(l)}</td></tr>}</For></Show>
      </>}</For></tbody></table>
  </Show>;
};

/** The rotating equipment report (0.8.6): each machine over the cases that check it, its governing
 *  case, each nozzle's signed loads in the machine's axes case by case, the combined loads, and the
 *  governing case's checks with their allowables and where those come from. */
const KINDNAME: Record<string, string> = { turbine: "Steam turbine", compressor: "Compressor", pump: "Pump" };
export const MachineReport = (p: { r: Results }) => {
  const cname = (id: number) => { const c = p.r.cases.find(x => x.id === id); return c ? (notValid(c) ? `${c.name} (not valid)` : c.name) : ""; };
  const six = (f: number[]) => <><For each={[0, 1, 2]}>{k => <td class="r">{v("force", f[k])}</td>}</For><For each={[3, 4, 5]}>{k => <td class="r">{v("moment", f[k])}</td>}</For></>;
  return <Show when={(p.r.machines ?? []).length} fallback={<p class="muted">No rotating equipment. Group the nozzle points of a pump, compressor or turbine with Supports › Equipment Checks.</p>}>
    <p class="muted small">For each machine, over every load case that checks it: the loads the pipe puts on each nozzle, signed, in the machine's axes (x along the shaft, y up, z across), case by case with the governing case marked ▶; for turbines and compressors the loads of all nozzles resolved at the reference nozzle; then the checks of the governing case, each with its allowable and ratio. The allowables are your inputs: check them against your standard's edition.</p>
    <For each={p.r.machines}>{q => {
      const checks = () => p.r.cases.filter(c => q.cases.includes(c.id)).map(c => ({ c, e: c.equipment?.[q.index] })).filter(x => x.e && x.e.name === q.name);
      const gov = () => checks().find(x => x.c.id === q.governs);
      const first = () => checks()[0]?.e;
      return <div class="machine" data-name={q.name}>
        <h4>{q.name} · {KINDNAME[q.kind] ?? q.kind} <Badge pass={q.pass === null ? "not checked" : q.pass} why={q.why.join(" ") || undefined} /></h4>
        <p class="small mgov">Governing case: <b>{q.governs ? cname(q.governs) : "none"}</b>{q.governs ? `, highest ratio ${num(q.ratio, 3)}` : ""}.{first()?.axes ? ` Machine axes: x ${vec(first()!.axes![0])}, y ${vec(first()!.axes![1])}, z ${vec(first()!.axes![2])}.` : ""}</p>
        <Show when={q.why.length}><ul class="missing">{q.why.map(x => <li>{x}</li>)}</ul></Show>
        <Show when={gov()?.e?.source ?? first()?.source}><p class="muted small msource">Allowables: {gov()?.e?.source ?? first()?.source}</p></Show>
        <table class="tbl mach"><thead><tr><Th>Case</Th><Th r>FX {u("force")}</Th><Th r>FY</Th><Th r>FZ</Th><Th r>MX {u("moment")}</Th><Th r>MY</Th><Th r>MZ</Th><Th r>Ratio</Th><Th>Result</Th></tr></thead><tbody>
          <For each={first()?.nozzles ?? []}>{n => { const g = () => q.nozzles.find(x => x.id === n.id); return <>
            <tr class="shead f" data-nozzle={n.id} onClick={() => jump(n.node)}><td colSpan={9}><b>{n.name}</b> · node {n.node} · at {vec(n.at, "coord")} {unit("coord")} · nozzle axis {vec(n.axis)}{g()?.case ? ` · governs: ${cname(g()!.case)}, ratio ${num(g()!.ratio, 3)}` : " · not checked"}</td></tr>
            <For each={checks()}>{({ c, e }) => { const z = e!.nozzles?.find(x => x.id === n.id); return <Show when={z}><tr classList={{ gov: c.id === g()?.case }} data-case={c.id}><td>{c.id === g()?.case ? "▶ " : ""}{cname(c.id)}</td>{six(z!.f)}<td class="r">{z!.ratio ? num(z!.ratio, 3) : "—"}</td><td><Badge pass={rowVerdict(c, z!.pass === null || z!.pass === undefined ? "not checked" : z!.pass)} /></td></tr></Show>; }}</For>
          </>; }}</For>
          <Show when={checks().some(x => x.e?.combined)}>
            <tr class="shead"><td colSpan={9}><b>All nozzles resolved at {checks().find(x => x.e?.combined)!.e!.combined!.name}</b>{q.combined_case ? ` · governs: ${cname(q.combined_case)}, ratio ${num(q.combined_ratio, 3)}` : ""}</td></tr>
            <For each={checks().filter(x => x.e?.combined)}>{({ c, e }) => <tr classList={{ gov: c.id === q.combined_case }} data-case={c.id} class="comb"><td>{c.id === q.combined_case ? "▶ " : ""}{cname(c.id)}</td>{six(e!.combined!.f)}<td class="r">{num(e!.combined!.ratio, 3)}</td><td><Badge pass={rowVerdict(c, e!.combined!.pass === null || e!.combined!.pass === undefined ? "not checked" : e!.combined!.pass)} /></td></tr>}</For>
          </Show>
        </tbody></table>
        <Show when={gov()}><h5>The checks in {cname(q.governs)}, the governing case</h5>
          <table class="tbl rtable mchecks"><thead><tr><Th>Check</Th><Th r>Value</Th><Th r>Allowable</Th><Th>Unit</Th><Th r>Ratio</Th><Th>Result</Th></tr></thead><tbody>
            <For each={gov()!.e!.rows}>{r => <EquipRowLine r={r} c={gov()!.c} />}</For></tbody></table></Show>
      </div>;
    }}</For>
  </Show>;
};

export const EquipTable = (p: { c: CaseResult }) => <Show when={p.c.equipment?.length} fallback={<p class="muted">{(model()?.equipment?.length ?? 0) ? "Equipment is checked in the cases that are loads (operating, sustained), not in ranges: pick one of those." : "No rotating equipment. Group the nozzle points of a pump, compressor or turbine with Supports › Equipment Checks."}</p>}>
  <p class="muted small">Turbines and compressors: the published criteria as equations, in the standard's units (lb, ft·lb, inches). Pumps: the components and resultants against your table values. The coefficients are your inputs, filled with typical values: check them against your standard's edition.</p>
  <NotValidLine c={p.c} />
  <For each={p.c.equipment ?? []}>{e => <>
    <h4>{e.name} <Badge pass={rowVerdict(p.c, e.pass === null ? "not checked" : e.pass)} why={(e.missing ?? []).join(" ") || undefined} /></h4>
    <Show when={e.pass === null || (e.missing ?? []).length}><ul class="missing">{(e.missing ?? ["The check could not be made in full."]).map(x => <li>{x}</li>)}</ul></Show>
    <table class="tbl rtable"><thead><tr><Th>Check</Th><Th r>Value</Th><Th r>Allowable</Th><Th>Unit</Th><Th r>Ratio</Th></tr></thead><tbody>
      <For each={e.rows}>{r => <EquipRowLine r={r} />}</For></tbody></table>
  </>}</For>
</Show>;

export const FlangeTable = (p: { c: CaseResult }) => {
  const el = (id: number) => { const e = model()?.elements.find(x => x.id === id); return e ? `${e.from}–${e.to}` : ""; };
  return <Show when={p.c.flanges?.length} fallback={<p class="muted">{(model()?.flanges?.length ?? 0) ? "Flanges are checked in the operating and sustained cases (not in ranges, nor the hydrotest, which has its own test rating): pick one of those." : "No flange checks. Give a flange pair or valve its gasket diameter and rating in Loads › Flange Leakage."}</p>}>
    <p class="muted small">Equivalent pressure method: P_eq = 16M/(πG³) + 4F/(πG²) from the bending moment and axial force at the joint (largest along it), added to the case's pressure and compared with the rating you entered.</p>
    <table class="tbl rtable"><thead><tr><Th>Element</Th><Th>At</Th><Th r>F {u("force")}</Th><Th r>M {u("moment")}</Th><Th r>P {u("press")}</Th><Th r>P_eq</Th><Th r>Rating</Th><Th r>Ratio</Th><Th>Result</Th></tr></thead><tbody>
      <For each={p.c.flanges}>{f => <tr><td>{el(f.element)}</td><td>{f.at}</td><td class="r">{v("force", f.force)}</td><td class="r">{v("moment", f.moment)}</td><td class="r">{v("press", f.pressure)}</td><td class="r">{v("press", f.equivalent)}</td><td class="r">{v("press", f.rating)}</td><td class="r">{num(f.ratio, 3)}</td><td><Badge pass={f.rating > 0 ? rowVerdict(p.c, f.pass) : null} /></td></tr>}</For></tbody></table>
  </Show>;
};

/** Which support states the modes were found in (0.8.4). */
export const modalStateText = (r: Results) => r.modal_case
  ? `the one-way rests and gapped supports as ${r.modal_case} left them: ${r.modal_open ? `${r.modal_open} open ${r.modal_open === 1 ? "one adds" : "ones add"} nothing, the touching ones as in that case` : "every one touching in that case"}.`
  : "installed: every one-way rest and gapped support taken as touching.";

export const ModesTable = (p: { r: Results; print?: boolean }) => {
  const list = () => p.r.modes ?? [];
  const cum = (k: number, d: number) => list().slice(0, k + 1).reduce((s, m) => s + m.mass_frac[d], 0);
  return <Show when={list().length} fallback={<p class="muted">No natural modes. Set the number to find under Dynamics in Analysis settings (select nothing on the Model view), then analyze.</p>}>
    <p class="muted small">Natural frequencies of the piping as it stands in operation, with its contents, insulation and rigid parts as masses at the points; friction left out (at supports and in slip joints). The effective mass of each mode is a share of the mass that moves in each direction (X {num(p.r.mass?.[0] ?? 0, 4)}, Y {num(p.r.mass?.[1] ?? 0, 4)}, Z {num(p.r.mass?.[2] ?? 0, 4)} kg).</p>
    <p class="small mstate"><b>Support state:</b> {modalStateText(p.r)}</p>
    <Show when={(p.r.divided ?? []).length}><p class="muted small mdivided">Divided for the dynamics only (0.7.30), so each span's own bending is in the modes: {(p.r.divided ?? []).map(([id, k]) => { const e = model()?.elements.find(x => x.id === id); return `${e ? `${e.from}–${e.to}` : id} into ${k}`; }).join(", ")}. The static analysis and the nodes are as you drew them.</p></Show>
    <table class="tbl rtable"><thead><tr><Th>Mode</Th><Th r>Frequency Hz</Th><Th r>Period s</Th><Th r>Mass X %</Th><Th r>Mass Y %</Th><Th r>Mass Z %</Th><Th r>Total X %</Th><Th r>Total Y %</Th><Th r>Total Z %</Th><Show when={!p.print}><th /></Show></tr></thead><tbody>
      <For each={list()}>{(m, k) => <tr><td>{m.n}</td><td class="r">{num(m.freq, 4)}</td><td class="r">{num(m.period, 4)}</td><For each={[0, 1, 2]}>{d => <td class="r">{num(100 * m.mass_frac[d], 3)}</td>}</For><For each={[0, 1, 2]}>{d => <td class="r">{num(100 * cum(k(), d), 3)}</td>}</For><Show when={!p.print}><td><button class="btn sm" title="Draw this mode moving in the 3D view" onClick={() => { setModeNo(k()); setView("model"); }}>Show</button></td></Show></tr>}</For></tbody></table>
  </Show>;
};

export const ReliefTable = (p: { r: Results }) => {
  const list = () => p.r.reliefs ?? [];
  return <Show when={list().length} fallback={<p class="muted">No relief valves. Add one in Loads › Relief Valves.</p>}>
    <p class="muted small">The reaction at each open end: F = DLF × (ṁ V + (P − Pa) A), with the gas at sound speed V and exit pressure P (absolute). It acts in the cases with relief (OPE1+RV), and OCC RV is its own effect, checked as occasional. Where the exit is not choked the pressure term is 0 and the sound speed is kept, which overstates the thrust.</p>
    <table class="tbl rtable"><thead><tr><Th>Valve</Th><Th>Node</Th><Th r>Exit area {u("area")}</Th><Th r>Velocity {u("speed")}</Th><Th r>Exit pressure {u("press")}</Th><Th>Choked</Th><Th r>Thrust {u("force")}</Th><Th r>DLF</Th><Th r>With DLF {u("force")}</Th></tr></thead><tbody>
      <For each={list()}>{x => <tr><td>{x.name}</td><td>{x.node}</td><td class="r">{v("area", x.area)}</td><td class="r">{v("speed", x.velocity)}</td><td class="r">{v("press", x.pressure)}</td><td>{x.choked ? "yes" : "no"}</td><td class="r">{v("force", x.stat)}</td><td class="r">{num(x.dlf, 3)}</td><td class="r">{v("force", x.thrust)}</td></tr>}</For></tbody></table>
  </Show>;
};

export const Walls = (p: { r: Results }) => {
  const el = (id: number) => { const e = model()?.elements.find(x => x.id === id); return e ? `${e.from}–${e.to}` : ""; };
  return <Show when={p.r.walls.length} fallback={<p class="muted">No element has an internal pressure.</p>}>
    <p class="muted small">Pressure design thickness t = P D / (2 (S E W / I + P Y)), plus the corrosion allowance, divided by (1 − mill tolerance), against the nominal wall; the hoop stress on the wall that is left. I = 1 on straight pipe; on a bend, the factor at its intrados, (4R/D − 1) / (4R/D − 2). A reducer is checked at both ends. A thickness of D/6 or more, or P/(S E) above 0.385, needs special consideration (para. 304.1.2(b)): the thin-wall equation does not apply, so the row does not pass; Lamé's stresses are in the Pressure tab.{p.r.walls.some(w => w.chapter9) ? ` High pressure service: t = D/2 (1 − e^(−k P/S)) with k = ${model()?.settings.k9 ?? 1.155} (Chapter IX, K304.1.2 eq. 34a; check the factor against your code edition) with your allowables; the stress shown is k P / ln(D/(D − 2T)).` : ""}</p>
    <table class="tbl"><thead><tr><Th>Element</Th><Th>At</Th><Th r>I</Th><Th>Case</Th><Th r>P {u("press")}</Th><Th r>T {u("temp")}</Th><Th r>S {u("stress")}</Th><Th r>t {u("len")}</Th><Th r>tm</Th><Th r>Nominal needed</Th><Th r>Nominal</Th><Th r>Hoop {u("stress")}</Th><Th r>Ratio</Th><Th>Result</Th></tr></thead><tbody>
      <For each={p.r.walls}>{w => <tr><td>{el(w.element)}</td><td>{w.at}</td><td class="r">{num(w.i, 3)}</td><td>{w.case}</td><td class="r">{v("press", w.p)}</td><td class="r">{v("temp", w.t)}</td><td class="r">{v("stress", w.s)}</td><td class="r">{v("len", w.t_design)}</td><td class="r">{v("len", w.t_min)}</td><td class="r">{v("len", w.t_nominal_needed)}</td><td class="r">{v("len", w.t_nominal)}</td><td class="r">{v("stress", w.hoop)}</td><td class="r">{num(w.ratio, 3)}</td><td><Badge pass={w.thick ? "special" : w.pass} />{w.thick ? ` ${w.special ?? "t ≥ D/6"}` : ""}{w.chapter9 ? " Chapter IX" : ""}</td></tr>}</For></tbody></table>
  </Show>;
};

export const Equilibrium = (p: { r: Results }) => (
  <>
    <p class="muted small">For every case, the applied loads (weight, extra loads) and the support reactions are added up independently: they must balance. Moments are about the middle of the model{p.r.moment_centre ? ` (${p.r.moment_centre.map(x => v("len", x)).join(", ")} ${unit("len")})` : ""}, so where the model sits does not change the check.</p>
    <table class="tbl"><thead><tr><Th>Case</Th><Th r>Σ FX loads {u("force")}</Th><Th r>Σ FX reactions</Th><Th r>Σ FY loads</Th><Th r>Σ FY reactions</Th><Th r>Σ FZ loads</Th><Th r>Σ FZ reactions</Th><Th r>Σ M loads {u("moment")}</Th><Th r>Σ M reactions</Th><Th r>Imbalance</Th></tr></thead><tbody>
      <For each={p.r.cases}>{c => <tr><td>{c.name}</td><For each={[0, 1, 2]}>{k => <><td class="r">{v("force", c.applied[k])}</td><td class="r">{v("force", c.reacted[k])}</td></>}</For>
        <td class="r">{v("moment", Math.hypot(c.applied[3], c.applied[4], c.applied[5]))}</td><td class="r">{v("moment", Math.hypot(c.reacted[3], c.reacted[4], c.reacted[5]))}</td>
        <td class="r" classList={{ bad: c.imbalance > 1e-6 }}>{c.combined ? "not applicable (combined without signs)" : c.spectrum ? (c.kind === "ope" ? "not applicable (amplitudes)" : "not applicable (combined)") : <>{c.imbalance < 1e-12 ? "< 1e-12" : c.imbalance.toExponential(1)} {c.imbalance <= 1e-6 ? "✓" : "✗"}</>}</td></tr>}</For></tbody></table>
    <p class="muted small">Solver: {p.r.stats.equations} equations, {p.r.stats.nonzeros} stored entries, residual {p.r.stats.residual.toExponential(1)}, {num(p.r.stats.ms, 3)} ms. Datum Pipe {p.r.version}.</p>
  </>
);

// ---------- the report's results pages ----------
import { setResultBlocks, Part } from "./report";
/** The results' sections of the report (0.7.23: by key, for the report builder), and what was
 *  checked: only the checks the engine ran on this model, with their counts from its results. */
setResultBlocks(m => {
  const r = results();
  if (!r || stale()) return { parts: {}, pending: () => <p class="muted">Analyze the model (F5) to add the stress summary, support loads, nozzle loads and the equilibrium checks to the report.{r && stale() ? " (The model changed since the last analysis.)" : ""}</p>,
    ran: [], not: [r ? "The model changed since the last analysis: no result is checked until it is analysed again." : "The model has not been analysed: none of the results' checks has run."] };
  const exp = r.cases.find(c => c.kind === "exp") ?? r.cases[0];
  const sus = r.cases.find(c => c.kind === "sus");
  const ope = r.cases.find(c => c.kind === "ope") ?? r.cases[0];
  const part = (title: string, blocks: (() => JSX.Element)[]): Part | undefined => blocks.length ? { title, blocks } : undefined;
  const others = r.cases.filter(c => (c.kind !== "ope" || c.spectrum) && c.id !== ope.id && c.kind !== "exp");
  const chosen = (m.report?.cases ?? []).map(id => r.cases.find(c => c.id === id)).filter((c): c is CaseResult => !!c);
  const b = r.basis;
  const parts: Record<string, Part | undefined> = {
    basis: b ? part("Basis of the analysis", [() => <div class="rbasis">
      <table class="tbl"><tbody><For each={b.rows}>{x => <tr><td><b>{x.topic}</b></td><td>{x.basis}</td></tr>}</For></tbody></table>
      <Show when={b.materials.length}><h4>Material data</h4>
        <table class="tbl"><thead><tr><th>Material</th><th>Allowable stresses</th><th>Modulus, expansion, density</th></tr></thead><tbody>
          <For each={b.materials}>{x => <tr><td>{x.name}</td><td>{x.allow}</td><td class="small">{x.other}</td></tr>}</For></tbody></table></Show></div>]) : undefined,
    summary: part("Stress summary", [() => <div><Summary r={r} />
      <p class="muted small">Calculated using the equations of {codeName(m.settings.code)}: sustained stress SL against Sh, displacement stress range SE against SA = f (1.25 Sc + 0.25 Sh){m.settings.liberal ? " with the liberal allowance" : ""}, f = {num(r.range_factor ?? Math.min(1, 6 * Math.pow(Math.max(1, m.settings.cycles), -0.2)), 3)} for {m.settings.cycles} cycles.</p></div>]),
    stresses: part("Highest stresses", [
      ...(sus ? [() => <div><h4>Highest sustained stresses ({cname(sus)})</h4><TopStresses r={r} c={sus} /></div>] : []),
      ...(exp && exp.stresses.length ? [() => <div><h4>Highest expansion stress ranges ({cname(exp)})</h4><TopStresses r={r} c={exp} /></div>] : []),
    ]),
    supports: part("Support loads", [
      () => <div><h4>{cname(ope)}</h4><Supports r={r} c={ope} /></div>,
      ...others.map(c => () => <div><h4>{cname(c)}{c.spectrum && c.kind === "ope" ? ", amplitudes" : ""}</h4><Supports r={r} c={c} /></div>),
    ]),
    design: part("Design support loads", (r.design ?? []).length ? [() => <div><DesignTable r={r} /></div>] : []),
    hangers: part("Spring hangers", r.hangers?.length ? [() => <div><Hangers r={r} /></div>] : []),
    equipment: part("Rotating equipment", (r.machines ?? []).length ? [() => <div><MachineReport r={r} /></div>] : ope.equipment?.length ? [() => <div><h4>{cname(ope)}</h4><EquipTable c={ope} /></div>] : []),
    schedule: part("Support schedule", (r.schedule ?? []).length ? [() => <div><ScheduleTable r={r} print /></div>] : []),
    flanges: part(`Flange leakage (${cname(ope)})`, ope.flanges?.length ? [() => <div><FlangeTable c={ope} /></div>] : []),
    reliefs: part("Relief valve thrust", r.reliefs?.length ? [() => <div><ReliefTable r={r} /></div>] : []),
    soil: part(`Soil loads on buried pipe (${cname(ope)})`, (ope.soil ?? []).length ? [() => <div><SoilTable r={r} c={ope} /></div>] : []),
    joints: part("Expansion joint movements", r.cases.some(c => (c.joints ?? []).length) ? [() => <div><JointTable r={r} /></div>] : []),
    modes: part("Natural modes", r.modes?.length ? [() => <div><ModesTable r={r} print /></div>] : []),
    nozzles: part("Nozzle loads", m.nozzles.length ? r.cases.filter(c => c.kind !== "exp").map(c => () => <div><h4>{cname(c)}</h4><Nozzles r={r} c={c} /></div>) : []),
    walls: part("Minimum wall", r.walls.length ? [() => <div><Walls r={r} /></div>] : []),
    pressure: part("External pressure, pressure test and thick wall", (r.pressure?.external.length || r.pressure?.tests.length || r.walls.some(w => w.thick)) ? [() => <div><PressureTable r={r} print /></div>] : []),
    equilibrium: part("Equilibrium checks", [() => <div><Equilibrium r={r} /></div>]),
    // 0.7.24: every warning the engine gave, as it gave it (the printed report never showed them).
    warnings: part("Warnings from the analysis", [() => <div class="rwarn">{r.warnings.length ? <><p class="muted small">The engine's warnings for this analysis, each as it gave it.</p><ul>{r.warnings.map(w => <li>{w}</li>)}</ul></> : <p class="muted small">The analysis gave no warnings.</p>}</div>]),
    // The full tables of the cases chosen in the report builder: every value as the engine gave it.
    tables: part("Results for the chosen load cases", chosen.flatMap(c => [
      () => <div class="rfull" data-case={c.id} data-t="disp"><h4>{cname(c)}: movements at every point</h4><Disp r={r} c={c} /></div>,
      () => <div class="rfull" data-case={c.id} data-t="supports"><h4>{cname(c)}: support loads</h4><Supports r={r} c={c} /></div>,
      ...(c.stresses.length ? [() => <div class="rfull" data-case={c.id} data-t="stress"><h4>{cname(c)}: code stresses at every point</h4><Stresses r={r} c={c} print /></div>] : []),
    ])),
  };
  // What was checked: each line only when that check ran here, with the engine's own pass flags.
  const ran: string[] = [], not: string[] = [];
  const bal = r.cases.filter(c => !c.spectrum && !c.combined), na = r.cases.filter(c => c.spectrum || c.combined);
  if (bal.length) ran.push(`Equilibrium: the loads and the support reactions were added up independently in ${bal.length} ${bal.length === 1 ? "case" : "cases"} (${bal.map(c => c.name).join(", ")}); ${bal.filter(c => c.imbalance <= 1e-6).length} balance within 1e-6.`);
  if (na.length) not.push(`Equilibrium does not apply to ${na.map(c => c.name).join(", ")}: combined without signs, or amplitudes.`);
  // 0.7.24: only checks that ran count; a case whose solve did not settle is not valid, and what
  // could not be checked is listed by name.
  const valid = r.cases.filter(c => !notValid(c)), nv = r.cases.filter(notValid);
  const elName = (id: number) => { const e = m.elements.find(x => x.id === id); return e ? `${e.from}–${e.to}` : `element ${id}`; };
  const sc = valid.filter(c => c.stresses.length);
  if (sc.length) ran.push(`Code stresses, using the equations of ${codeName(m.settings.code)}, in ${sc.map(c => `${c.name} (${c.stresses.length} points, ${c.stresses.filter(s => !s.pass).length} over the allowable${(c.unchecked ?? 0) > 0 ? `, ${c.unchecked} not checked` : ""})`).join(", ")}.`);
  if (nv.length) not.push(`Not valid: ${nv.map(c => c.name).join(", ")}. The one-way and gapped supports and friction did not settle, so none of ${nv.length === 1 ? "its" : "their"} checks is a pass.`);
  for (const u of r.unchecked ?? []) not.push(`Code stresses of element ${elName(u.element)} not checked: ${u.reason} (${u.cases.join(", ")}).`);
  const st = r.cases.filter(c => c.status === "stabilized");
  if (st.length) not.push(`${st.map(c => c.name).join(", ")}: stabilized. Supports that were open or sliding kept a light stiffness of 1 N/mm so the case could be solved; the results are valid, but those supports are not checked for it.`);
  const loads = r.cases.filter(c => !c.stresses.length && !(c.unchecked ?? 0));
  if (loads.length) not.push(`${loads.map(c => c.name).join(", ")}: loads only, no code stress check.`);
  if (r.walls.length) ran.push(`Minimum wall for pressure at ${r.walls.length} ${r.walls.length === 1 ? "place" : "places"}, ${r.walls.filter(w => !w.pass && !w.thick).length} short.`);
  if (r.walls.some(w => w.thick)) not.push(`Minimum wall of ${new Set(r.walls.filter(w => w.thick).map(w => w.element)).size} ${new Set(r.walls.filter(w => w.thick).map(w => w.element)).size === 1 ? "element" : "elements"} not checked: special consideration needed (para. 304.1.2(b)); Lamé's stresses are given for the thick-wall design.`);
  pressureChecked(r, ran, not);
  const zn = (id: number) => m.nozzles.find(z => z.id === id)?.name ?? `nozzle ${id}`;
  const nz = valid.flatMap(c => c.nozzles), nzc = nz.filter(z => z.pass === true || z.pass === false);
  const nzIds = new Set(nzc.map(z => z.nozzle));
  if (nzc.length) ran.push(`Nozzle loads against the allowables you entered: ${nzIds.size} ${nzIds.size === 1 ? "nozzle" : "nozzles"}, ${new Set(nzc.filter(z => !z.pass).map(z => z.nozzle)).size} over in some case.`);
  const nzNot = [...new Set(valid.flatMap(c => c.nozzles.filter(z => nozzleNotChecked(c, z)).map(z => z.nozzle)))];
  if (nzNot.length) not.push(`Nozzle loads of ${nzNot.map(zn).join(", ")} not checked: nothing holds the pipe at ${nzNot.length === 1 ? "its node" : "their nodes"} (put an anchor there).`);
  if (m.nozzles.some(z => !z.allow.some(x => x > 0)) && r.cases.some(c => c.nozzles.length)) not.push("Nozzle loads are listed but not checked where no allowable loads were entered.");
  const eq = valid.flatMap(c => c.equipment ?? []);
  const eqRan = [...new Set(eq.filter(e => e.pass !== null).map(e => e.name))];
  if (eqRan.length) ran.push(`Rotating equipment against the published criteria: ${eqRan.join(", ")}; ${new Set(eq.filter(e => e.pass === false).map(e => e.name)).size} over in some case.`);
  const eqNot = [...new Map(eq.filter(e => e.pass === null).map(e => [e.name, e] as [string, typeof e])).values()];
  for (const e of eqNot) not.push(`Rotating equipment ${e.name} not checked: ${(e.missing ?? []).join(" ") || "the check could not be made in full."}`);
  const fl = valid.flatMap(c => c.flanges ?? []).filter(f => f.rating > 0);
  if (fl.length) ran.push(`Flange leakage by the equivalent pressure method at ${new Set(fl.map(f => f.element)).size} ${new Set(fl.map(f => f.element)).size === 1 ? "joint" : "joints"}.`);
  const vl = r.vessel_links ?? [];
  if (vl.length) ran.push(`Vessel nozzle necks under the piping loads against 1.5 S: ${vl.length} ${vl.length === 1 ? "check" : "checks"}, ${vl.filter(x => !x.pass).length} over.`);
  if (r.hangers?.length) {
    const sized = r.hangers.filter(h => h.size !== "constant").length, cons = r.hangers.length - sized;
    ran.push(`Spring hangers sized from the spring table: ${sized} with their load variation within the limit set${cons ? `; ${cons} with no spring that fits, made constant-force supports` : ""}.`);
  }
  if (r.cases.some(c => (c.joints ?? []).length)) not.push("Expansion joint movements are listed, not checked: compare them with the maker's limits.");
  if ((m.soils ?? []).length) not.push("Buried pipe: the codes' own rules for restrained buried pipe are not applied.");
  for (const n of b?.notes ?? []) not.push(n);
  not.push("Branch reinforcement at tees and pressure ratings of fittings, flanges and valves are not checked: the minimum wall is for straight pipe and bends.");
  return { parts: Object.fromEntries(Object.entries(parts).filter(([, x]) => x)) as Record<string, Part>, ran, not };
});

/** The ten highest stress ratios of a case. */
const TopStresses = (p: { r: Results; c: CaseResult }) => {
  const top = [...p.c.stresses].sort((a, b) => b.ratio - a.ratio).slice(0, 10);
  return <table class="tbl"><thead><tr><Th>Point</Th><Th r>Stress {u("stress")}</Th><Th r>Allowable</Th><Th r>Ratio</Th><Th r>SIF in / out</Th><Th>Result</Th></tr></thead><tbody>
    <For each={top}>{s => <tr><td>{stressAt(p.r, s)}</td><td class="r">{v("stress", s.stress)}</td><td class="r">{v("stress", s.allow)}</td><td class="r">{num(s.ratio, 3)}</td><td class="r">{num(s.ii, 3)} / {num(s.io, 3)}</td><td><Badge pass={rowVerdict(p.c, s.pass)} /></td></tr>}</For></tbody></table>;
};
