// 0.8.7: two reviews the engine works out and the window only shows. The .pcf import's preview:
// what the file has against what the model would have, every change the import made with its line,
// and what the file does not carry; nothing is created until Import. And the comparison of the open
// model with another .dpipe file: the inputs that differ and, when both analyse, the changes in
// support and nozzle loads, stress ratios, pass and fail, and movements.
import { For, Show, createSignal, JSX } from "solid-js";
import { PcfPreview, Comparison, CmpField, InputDiff, LoadChange, Peak } from "./api";
import { openDialog, loadOut } from "./store";
import { Dialog } from "./ui";
import { fmt, Q } from "./units";
import { num } from "./api";

/** Items grouped by their `group`, in the order the groups first appear. */
const grouped = <T extends { group: string }>(xs: T[]): [string, T[]][] => {
  const m = new Map<string, T[]>();
  for (const x of xs) { if (!m.has(x.group)) m.set(x.group, []); m.get(x.group)!.push(x); }
  return [...m.entries()];
};

// ---------------------------------------------------------------- the import preview

export const importPreview = (pv: PcfPreview, done: () => void) => openDialog(() => {
  const r = pv.report;
  return (
    <Dialog title={`Import ${pv.file}: preview`} wide help="import" okText="Import" ok={async () => { const o = await loadOut("import_pcf"); if (!o) return false; done(); }}>
      <div class="ipreview">
        <p class="muted">{r.components} components read. Nothing is created until you press Import; Cancel leaves the open model as it is.</p>
        <table class="tbl icounts"><thead><tr><th>What</th><th>In the file</th><th>In the model</th></tr></thead><tbody>
          <For each={r.counts}>{c => <tr classList={{ differs: c.differs }} data-what={c.what}><td>{c.what}</td><td>{c.file ?? "–"}</td><td>{c.model}</td></tr>}</For>
          <tr classList={{ differs: r.length_differs }} data-what="length"><td>Pipe length</td><td>{fmt("coord", r.length_file, 6)}</td><td>{fmt("coord", r.length_model, 6)}</td></tr>
        </tbody></table>
        <Show when={r.counts.some(c => c.differs) || r.length_differs}><p class="muted small">Highlighted rows differ between the file and the model: the changes below say why. Elements are not counted in the file: an elbow becomes two elements, a tee three, and a support inside a pipe splits it.</p></Show>
        <Show when={r.changes.length} fallback={<p class="okline">No changes: every component was read as the file gives it.</p>}>
          <h4>{r.changes.length} {r.changes.length === 1 ? "change" : "changes"} from the file</h4>
          <For each={grouped(r.changes)}>{([g, xs]) => <div class="pfgroup" data-g={g}><h4>{g} ({xs.length})</h4><div class="findings"><For each={xs}>{x => <div class="finding warning"><i>{x.line ? `Line ${x.line}` : "File"}</i><span>{x.text}</span></div>}</For></div></div>}</For>
        </Show>
        <Show when={r.assumed.length}>
          <h4>Not in the file, so assumed: check these</h4>
          <div class="findings assumed"><For each={r.assumed}>{x => <div class="finding note"><i>{x.group === "Supports" ? "Supports" : "Assumed"}</i><span>{x.text}</span></div>}</For></div>
        </Show>
      </div>
    </Dialog>
  );
});

// ---------------------------------------------------------------- the comparison

const fieldText = (f: CmpField): string => {
  const at = f.at !== null && f.at !== undefined ? ` at ${fmt("temp", f.at)}` : "";
  if (f.q && f.a !== null && f.b !== null) return `${f.name}${at}: ${fmt(f.q as Q, f.a)} → ${fmt(f.q as Q, f.b)}`;
  return `${f.name}${at}: ${f.ta || "–"} → ${f.tb || "–"}`;
};
const COMP = ["FX", "FY", "FZ", "MX", "MY", "MZ"], NCOMP = ["Fa", "Fb", "Fc", "Ma", "Mb", "Mc"];
const peakRow = (p: Peak | null, q: Q, names: string[]) => p
  ? <><td>{p.case}</td><td>{names[p.comp]}</td><td class="num">{fmt(q, p.a)}</td><td class="num">{fmt(q, p.b)}</td><td class="num">{(p.b - p.a >= 0 ? "+" : "") + fmt(q, p.b - p.a)}</td></>
  : <><td colspan={5} class="muted">No change</td></>;
const passWord = (p: boolean | null) => p === null ? "not checked" : p ? "pass" : "fail";

const LoadTable = (p: { rows: LoadChange[]; nozzle?: boolean }) => (
  <table class="tbl cmploads"><thead><tr><th>{p.nozzle ? "Nozzle" : "Support"}</th><th>Load</th><th>Case</th><th>Part</th><th>Before</th><th>After</th><th>Change</th><Show when={p.nozzle}><th>Ratio before</th><th>Ratio after</th></Show></tr></thead><tbody>
    <For each={p.rows}>{s => <>
      <tr data-item={s.item}><td rowspan={2}>{s.item}</td><td>Force</td>{peakRow(s.force, "force", p.nozzle ? NCOMP : COMP)}
        <Show when={p.nozzle}><td rowspan={2} class="num">{s.ratio_a === null ? "–" : `${num(s.ratio_a, 3)} (${passWord(s.pass_a)})`}</td><td rowspan={2} class="num" classList={{ bad: s.pass_b === false }}>{s.ratio_b === null ? "–" : `${num(s.ratio_b, 3)} (${passWord(s.pass_b)})`}</td></Show></tr>
      <tr><td>Moment</td>{peakRow(s.moment, "moment", p.nozzle ? NCOMP : COMP)}</tr>
    </>}</For>
  </tbody></table>
);

const Inputs = (p: { c: Comparison }) => {
  const [g, setG] = createSignal("all"), [q, setQ] = createSignal("");
  const groups = () => grouped(p.c.inputs).map(([k, xs]) => [k, xs.length] as [string, number]);
  const shown = () => p.c.inputs.filter(d => (g() === "all" || d.group === g()) && (!q() || (d.item + " " + d.fields.map(fieldText).join(" ")).toLowerCase().includes(q().toLowerCase())));
  return <Show when={p.c.inputs.length} fallback={<p class="okline">No input differs: the two models are the same to the analysis.</p>}>
    <div class="chips cmpgroups"><button classList={{ on: g() === "all" }} onClick={() => setG("all")}>All ({p.c.inputs.length})</button>
      <For each={groups()}>{([k, n]) => <button classList={{ on: g() === k }} data-g={k} onClick={() => setG(k)}>{k} ({n})</button>}</For></div>
    <input class="cmpsearch" placeholder="Search the differences" value={q()} onInput={e => setQ(e.currentTarget.value)} />
    <table class="tbl cmpinputs"><thead><tr><th>What</th><th>Item</th><th>Change</th><th>Before → after</th></tr></thead><tbody>
      <For each={shown()}>{(d: InputDiff) => <tr data-group={d.group} classList={{ [d.change]: true }}><td>{d.group}</td><td>{d.item}</td><td>{d.change}</td>
        <td>{d.change === "added" ? "only in the other model" : d.change === "removed" ? "only in this model" : <For each={d.fields}>{f => <div>{fieldText(f)}</div>}</For>}</td></tr>}</For>
    </tbody></table>
  </Show>;
};

const Results = (p: { c: Comparison }) => {
  const [all, setAll] = createSignal(false);
  return <Show when={p.c.results} fallback={<p class="muted">The results were not compared.</p>}>{r => {
    const moved = (xs: LoadChange[]) => all() ? xs : xs.filter(s => s.force || s.moment);
    return <>
      <p class="muted small">The cases both models have: {r().cases.join(", ") || "none"}. Each support and nozzle shows its largest change, in the case where it changes most.</p>
      <h4>Highest stress ratio of each checked case</h4>
      <table class="tbl cmpratios"><thead><tr><th>Case</th><th>Before</th><th>Where</th><th>After</th><th>Where</th></tr></thead><tbody>
        <For each={r().ratios}>{x => <tr data-case={x.case}><td>{x.case}</td><td class="num" classList={{ bad: x.a > 1 }}>{num(x.a, 3)}</td><td>{x.at_a}</td><td class="num" classList={{ bad: x.b > 1 }}>{num(x.b, 3)}</td><td>{x.at_b}</td></tr>}</For>
      </tbody></table>
      <h4>Points that changed between pass and fail</h4>
      <Show when={r().flips.length} fallback={<p class="okline cmpnoflip">None: every point checked in both passes or fails in both.</p>}>
        <table class="tbl cmpflips"><thead><tr><th>Case</th><th>Point</th><th>Ratio before</th><th>Ratio after</th><th>Now</th></tr></thead><tbody>
          <For each={r().flips}>{x => <tr><td>{x.case}</td><td>{x.at}</td><td class="num">{num(x.a, 3)}</td><td class="num">{num(x.b, 3)}</td><td classList={{ bad: !x.pass_b }}>{x.pass_b ? "passes" : "fails"}</td></tr>}</For>
        </tbody></table>
      </Show>
      <h4>Support loads <label class="chk inl"><input type="checkbox" checked={all()} onChange={e => setAll(e.currentTarget.checked)} />Show unchanged</label></h4>
      <Show when={moved(r().supports).length} fallback={<p class="muted">No support load changed.</p>}><LoadTable rows={moved(r().supports)} /></Show>
      <Show when={r().nozzles.length}><h4>Nozzle loads</h4><LoadTable rows={moved(r().nozzles)} nozzle /></Show>
      <h4>Largest changes of movement</h4>
      <Show when={r().disp.length} fallback={<p class="muted">No node moves differently.</p>}>
        <table class="tbl cmpdisp"><thead><tr><th>Node</th><th>Case</th><th>Before</th><th>After</th><th>Change</th></tr></thead><tbody>
          <For each={r().disp.slice(0, 20)}>{x => <tr><td>{x.node}</td><td>{x.case}</td><td class="num">{fmt("disp", Math.hypot(...x.a))}</td><td class="num">{fmt("disp", Math.hypot(...x.b))}</td><td class="num">{fmt("disp", x.change)}</td></tr>}</For>
        </tbody></table>
      </Show>
    </>;
  }}</Show>;
};

export const compareDialog = (c: Comparison) => openDialog(() => {
  const [tab, setTab] = createSignal<"inputs" | "results">("inputs");
  const T = (k: "inputs" | "results", l: JSX.Element) => <button classList={{ on: tab() === k }} data-tab={k} onClick={() => setTab(k)}>{l}</button>;
  return (
    <Dialog title={`Compare with ${c.file || c.b}`} wide help="compare">
      <div class="cmp">
        <p class="muted">Before: this model, “{c.a}”. After: “{c.b}”{c.file ? ` (${c.file})` : ""}. Differences are listed largest first.</p>
        <Show when={c.notes.length}><div class="findings cmpnotes"><For each={c.notes}>{n => <div class="finding warning"><i>Note</i><span>{n}</span></div>}</For></div></Show>
        <div class="dtabs">{T("inputs", <>Inputs ({c.inputs.length})</>)}{T("results", <>Results{c.results ? "" : " (not compared)"}</>)}</div>
        <Show when={tab() === "inputs"} fallback={<Results c={c} />}><Inputs c={c} /></Show>
      </div>
    </Dialog>
  );
});
