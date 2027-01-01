// Results › Pressure (0.8.8): pipe under external pressure, the pressure test of each line
// condition and the thick walls' Lamé stresses, as the engine checked them (`Results.pressure`,
// `Results.walls`). The window only shows them, in the engine's units.
import { For, Show, JSX } from "solid-js";
import { Results, ExtRow, TestRow, Lame, Wall, num } from "./api";
import { model } from "./store";
import { Help } from "./help";
import { unit, toU } from "./units";
import { Badge } from "./results";

const Th = (p: { children: JSX.Element; r?: boolean }) => <th class={p.r ? "r" : ""}>{p.children}</th>;
const u = (q: Parameters<typeof unit>[0]) => <span class="unit">{unit(q)}</span>;
const v = (q: Parameters<typeof toU>[0], x: number | null | undefined, sig = 4) => x === null || x === undefined ? "—" : num(toU(q, x), sig);
const el = (id: number) => { const e = model()?.elements.find(x => x.id === id); return e ? `${e.from}–${e.to}` : `element ${id}`; };
const caseName = (c: number) => c === 0 ? "jacket test" : String(c);
/** A check's verdict: pass, fail, or not checked (grey, never a pass). */
const verdict = (x: boolean | null | undefined) => x === null || x === undefined ? "not checked" as const : x;
/** An external pressure row's verdict (0.8.9): the engine's, and incomplete where a check that
 *  applies did not run but the screening did (no chart factors). */
export const extRowVerdict = (x: ExtRow) => x.pass === null && x.screen_pass !== null ? "incomplete" as const : verdict(x.pass);
/** A pressure test's verdict (0.8.9): incomplete where a minimum was found but a limit that applies
 *  was not checked. */
export const testVerdict = (t: TestRow) => t.pass === null && t.design_case > 0 ? "incomplete" as const : verdict(t.pass);

/** The summary's lines for the pressure checks. */
export const PressureSummary = (p: { r: Results }) => {
  const ext = () => p.r.pressure?.external ?? [], tst = () => p.r.pressure?.tests ?? [];
  const worst = (l: (number | null)[]) => { const x = l.filter((y): y is number => y !== null); return x.length ? num(Math.max(...x), 3) : "—"; };
  type V = boolean | "incomplete" | "not checked";
  const overall = (l: V[]) => l.some(x => x === false) ? false : l.length && l.every(x => x === true) ? true : l.some(x => x === true || x === "incomplete") ? "incomplete" as const : "not checked" as const;
  // A row passes only when every check that applies ran (the engine's verdict); with the screening
  // alone where the code check applies it is incomplete, never a pass.
  const extVerdict = () => overall(ext().map(extRowVerdict));
  return <>
    <Show when={ext().length}><tr class="f psum-ext"><td><b>Pressure</b></td><td>External pressure</td><td>Screening and code check</td><td class="r">{worst(ext().map(x => Math.max(x.screen_ratio ?? 0, x.code_ratio ?? 0) || null))}</td><td /><td /><td /><td><Badge pass={extVerdict()} why={ext().some(x => x.pass === null) ? "The code check of para. 304.1.3 needs the chart factors from your code edition (Pipes)." : undefined} /></td><td /></tr></Show>
    <Show when={tst().length}><tr class="f psum-test"><td><b>Pressure</b></td><td>Pressure test</td><td>Minimum and limits (para. 345)</td><td /><td /><td /><td /><td><Badge pass={overall(tst().map(testVerdict))} why={tst().some(x => x.pass === null) ? tst().flatMap(x => x.not_checked).join(" ") : undefined} /></td><td /></tr></Show>
  </>;
};

const LameRows = (p: { l: [Lame, Lame] }) => <For each={[["bore", 0], ["outside", 1]] as [string, number][]}>{([w, k]) => <tr><td>{w}</td><td class="r">{v("len", p.l[k].r * 2)}</td><td class="r">{v("stress", p.l[k].radial)}</td><td class="r">{v("stress", p.l[k].hoop)}</td><td class="r">{v("stress", p.l[k].axial)}</td><td class="r">{v("stress", p.l[k].vm)}</td><td class="r">{v("stress", p.l[k].tresca)}</td></tr>}</For>;
const LameHead = () => <thead><tr><Th>At</Th><Th r>Diameter {u("len")}</Th><Th r>Radial {u("stress")}</Th><Th r>Hoop</Th><Th r>Axial</Th><Th r>Von Mises</Th><Th r>Tresca</Th></tr></thead>;

const External = (p: { rows: ExtRow[] }) => <>
  <h3>External pressure <Help k="extpressure" /></h3>
  <p class="muted small">Each place where the pressure outside is higher than inside, at the minimum wall (nominal less mill tolerance and corrosion). Elastic collapse by the von Mises equation between stiffeners (n lobes; the long tube p∞ without stiffeners); collapse with yield and ovality pc by the DNV-ST-F101 equations; the screening allowable is pc / {model()?.settings.ext_factor ?? 3} (a screening, not a code allowable). The code check of para. 304.1.3 (UG-28(c)) is made only with your chart factors.</p>
  <table class="tbl rtable prtab ext"><thead><tr><Th>Element</Th><Th>At</Th><Th>Case</Th><Th r>Δp {u("press")}</Th><Th r>T {u("temp")}</Th><Th r>D/t</Th><Th r>L {u("coord")}</Th><Th r>p∞ {u("press")}</Th><Th r>pcr (n)</Th><Th r>pel</Th><Th r>pp</Th><Th r>pc</Th><Th r>Screening</Th><Th r>Ratio</Th><Th>Screen</Th><Th r>Code pa</Th><Th r>Ratio</Th><Th>Code</Th><Th>Result</Th></tr></thead><tbody>
    <For each={p.rows}>{x => <tr data-el={x.element}><td>{el(x.element)}</td><td>{x.at}</td><td>{caseName(x.case)}</td><td class="r">{v("press", x.dp)}</td><td class="r">{v("temp", x.temp)}</td><td class="r">{num(x.dt, 4)}</td><td class="r">{x.l > 0 ? v("coord", x.l) : "none"}</td>
      <td class="r">{v("press", x.p_long)}</td><td class="r">{v("press", x.p_cr)} ({x.n})</td><td class="r">{v("press", x.pel)}</td><td class="r">{v("press", x.pp)}</td><td class="r">{v("press", x.pc)}</td><td class="r">{v("press", x.screen_allow)}</td><td class="r">{x.screen_ratio === null ? "—" : num(x.screen_ratio, 3)}</td>
      <td><Badge pass={verdict(x.screen_pass)} why={x.screen_pass === null ? "Not checked: give the yield strength at this temperature (Materials)." : undefined} /></td>
      <td class="r" title={x.code_branch}>{v("press", x.code_allow)}{x.code_s !== null ? ` (S ${v("stress", x.code_s)} ${unit("stress")})` : ""}</td><td class="r">{x.code_ratio === null ? "—" : num(x.code_ratio, 3)}</td>
      <td class="pcode"><Badge pass={verdict(x.code_pass)} why={x.code_pass === null ? x.code_why : x.code_branch} /></td><td class="pres"><Badge pass={extRowVerdict(x)} why={x.pass === null && x.screen_pass !== null ? `The screening ${x.screen_pass ? "passes" : "fails"}; the code check was not made: ${x.code_why}.` : undefined} /></td></tr>}</For></tbody></table>
  <Show when={p.rows.some(x => x.code_pass === null)}><p class="muted small pnocode">The code check: {p.rows.find(x => x.code_pass === null)?.code_why}.</p></Show>
</>;

const Test = (p: { t: TestRow }) => {
  const t = () => p.t;
  const cap = (x: number | null, at: string, why: string) => x === null ? <span class="nchk" title={why}>NOT CHECKED</span> : <>{v("press", x)} {unit("press")}{at ? <span class="muted small"> · {at}</span> : null}</>;
  const nc = (k: string) => t().not_checked.find(x => x.includes(k)) ?? "";
  return <div class="ptest" data-cond={t().cond}>
    <h4>{t().name} · {t().kind} <Badge pass={testVerdict(t())} why={t().not_checked.length ? t().not_checked.join(" ") : undefined} /></h4>
    <table class="tbl"><tbody>
      <tr><td>Test pressure given (at the highest point, {v("coord", t().top)} {unit("coord")})</td><td class="r">{v("press", t().given)} {unit("press")}</td></tr>
      <tr><td>Test temperature</td><td class="r">{v("temp", t().test_t)} {unit("temp")}</td></tr>
      <Show when={t().head > 0}><tr><td>Largest static head below it (water)</td><td class="r">{v("press", t().head)} {unit("press")}</td></tr></Show>
      <tr><td>{t().kind === "pneumatic" ? "Lower limit 1.1 P" : "Minimum 1.5 P ST/S"}</td><td class="r">{v("press", t().required)} {unit("press")}<Show when={t().design_case}><span class="muted small"> · P {v("press", t().design_p)} in case {t().design_case} at {v("temp", t().design_t)} {unit("temp")}{t().kind === "hydrostatic" ? `, S ${v("stress", t().s)}, ST ${v("stress", t().st)} ${unit("stress")}` : ""}, {el(t().element)}</span></Show></td></tr>
      <tr><td>Hoop yield at the bore (Lamé)</td><td class="r">{cap(t().hoop_cap, t().hoop_at, nc("yield limits"))}</td></tr>
      <tr><td>Longitudinal yield in the hydrotest case</td><td class="r">{cap(t().long_cap, t().long_at, nc("longitudinal"))}</td></tr>
      <tr><td>1.5 × a component's rating</td><td class="r">{t().rating_cap === null && (t().info ?? []).some(x => x.includes("rating")) ? <span class="muted">not applicable</span> : cap(t().rating_cap, t().rating_at, nc("rating"))}</td></tr>
      <tr><td>{t().kind === "pneumatic" ? "Upper limit min(1.33 P, 0.9 × the lowest limit)" : "The lowest limit"}</td><td class="r">{t().upper === null ? "—" : `${v("press", t().upper)} ${unit("press")}`}</td></tr>
    </tbody></table>
    <Show when={t().flags.length}><ul class="pflags"><For each={t().flags}>{f => <li class="fail">{f}</li>}</For></ul></Show>
    <Show when={t().not_checked.length}><ul class="pnot muted small"><For each={t().not_checked}>{f => <li>Not checked: {f}</li>}</For></ul></Show>
    <Show when={(t().info ?? []).length}><ul class="pinfo muted small"><For each={t().info}>{f => <li>Not applicable: {f}</li>}</For></ul></Show>
    <Show when={t().lame}><p class="muted small">Lamé at the given pressure plus the head, where the hoop limit governs (closed ends):</p><table class="tbl"><LameHead /><tbody><LameRows l={t().lame!} /></tbody></table></Show>
  </div>;
};

const Thick = (p: { rows: Wall[] }) => <>
  <h3>Thick-wall pipe <Help k="thickwall" /></h3>
  <p class="muted small">Walls that need special consideration (para. 304.1.2(b): t ≥ D/6 or P/(S E) above 0.385). Lamé's elastic stresses at the minimum wall, closed ends, with a jacket's pressure outside a core: for the thick-wall design, not an allowable.</p>
  <For each={p.rows}>{w => <div class="pthick" data-el={w.element}><h4>{el(w.element)} · {w.at} · case {w.case} · P {v("press", w.p)} {unit("press")}{(w.po ?? 0) !== 0 ? ` · outside ${v("press", w.po!)} ${unit("press")}` : ""} <Badge pass="special" /> <span class="muted small">{w.special}</span></h4>
    <Show when={w.lame}><table class="tbl"><LameHead /><tbody><LameRows l={w.lame!} /></tbody></table></Show></div>}</For>
</>;

/** The Pressure tab, and the report's section. */
export const PressureTable = (p: { r: Results; print?: boolean }) => {
  const ext = () => p.r.pressure?.external ?? [], tst = () => p.r.pressure?.tests ?? [], thick = () => p.r.walls.filter(w => w.thick);
  return <div class="pressp">
    <Show when={!p.print}><p class="muted small">Pressure checks beyond the minimum wall <Help k="pressure" />. Each says what it used; what could not be checked is grey, never a pass.</p></Show>
    <Show when={!ext().length && !tst().length && !thick().length}><p class="muted pnone">No element is under external pressure, no line condition has a test pressure and no wall needs special consideration.</p></Show>
    <Show when={ext().length}><External rows={ext()} /></Show>
    <Show when={tst().length}><h3>The pressure test <Help k="pressuretest" /></h3><p class="muted small">Calculated for information (para. 345): the minimum and the limits, each referred to the line's highest point. A pressure outside them is flagged, never changed. Not a field test procedure.</p><For each={tst()}>{t => <Test t={t} />}</For></Show>
    <Show when={thick().length}><Thick rows={thick()} /></Show>
  </div>;
};

/** What the report says was checked, and what was not, for the pressure checks. */
export const pressureChecked = (r: Results, ran: string[], not: string[]) => {
  const ext = r.pressure?.external ?? [], tst = r.pressure?.tests ?? [];
  const scr = ext.filter(x => x.screen_pass !== null), code = ext.filter(x => x.code_pass !== null);
  if (scr.length) ran.push(`External pressure collapse screening (von Mises and DNV-ST-F101 equations) at ${scr.length} ${scr.length === 1 ? "place" : "places"}, ${scr.filter(x => x.screen_pass === false).length} over.`);
  if (code.length) ran.push(`External pressure by para. 304.1.3 (UG-28(c) with your chart factors) at ${code.length} ${code.length === 1 ? "place" : "places"}, ${code.filter(x => x.code_pass === false).length} over.`);
  if (tst.length) ran.push(`Pressure test (para. 345) of ${tst.length} line ${tst.length === 1 ? "condition" : "conditions"}: ${tst.filter(x => x.pass === false).length} flagged, ${tst.filter(x => x.pass === null).length} incomplete.`);
  for (const n of r.pressure?.notes ?? []) not.push(n);
};
