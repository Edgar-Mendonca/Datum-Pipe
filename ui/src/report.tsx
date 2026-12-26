// The stress report: the title block, the input echo (pipes, materials, line conditions, elements,
// supports, nozzles), the load cases, and once analysed the results sections. Each block is a
// function so the print page can lay the report out on as many pages as it needs.
import { For, Show, JSX, onMount } from "solid-js";
import { Model, num, codeName, codeBody, opeCases } from "./api";
import { checkText } from "./results";
import { call, setBackstage, model } from "./store";
import { Help } from "./help";
import { TitleBlock, version, setVersion } from "./print";
import { fmt, unit, toU } from "./units";
import { compName } from "./table";
import { supName } from "./panels";
import { recipeText } from "./props";

type Block = () => JSX.Element;
let resultBlocks: (m: Model) => Block[] = () => [() => <p class="muted">Analyze the model (F5) to add the stress summary, support loads, nozzle loads and the equilibrium checks.</p>];
export const setResultBlocks = (f: (m: Model) => Block[]) => { resultBlocks = f; };
let isoPages: (m: Model, w: number, h: number) => JSX.Element[] = () => [];
export const setIsoPages = (f: (m: Model, w: number, h: number) => JSX.Element[]) => { isoPages = f; };
export const reportExtras = (m: Model, w: number, h: number) => isoPages(m, w, h);
let vesselBlocks: () => Block[] = () => [];
export const setVesselBlocks = (f: () => Block[]) => { vesselBlocks = f; };
let instrumentBlocks: () => Block[] = () => [];
export const setInstrumentBlocks = (f: () => Block[]) => { instrumentBlocks = f; };

const v = (q: Parameters<typeof fmt>[0], x: number) => num(toU(q, x), 4);

export const ReportBody = (p: { m: Model }): Block[] => {
  const m = p.m;
  const name = (l: { id: number; name: string }[], id: number) => l.find(x => x.id === id)?.name ?? "?";
  return [
    () => <div><h2>{m.project.project || m.name}</h2><TitleBlock m={m} /><Show when={m.notes}><p>{m.notes}</p></Show>
      <p class="muted small">{m.elements.length ? <>Calculated using the published equations of {codeName(m.settings.code)}; not affiliated with or endorsed by {codeBody(m.settings.code)}.</> : <>No piping in this model: each section below names the published equations it is calculated with.</>} Allowable stresses are the user's inputs. Results must be checked by a qualified engineer against the code edition that applies to the project.</p></div>,
    () => <div><h3>1. Input</h3><h4>Pipes</h4>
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
        <p class="muted small">{x.source}</p></div>}</For></div>,
    () => <div><h4>Line conditions</h4>
      <table class="tbl"><thead><tr><th>Conditions</th><For each={opeCases(m)}>{i => <th class="r">T{i + 1}</th>}</For><For each={opeCases(m)}>{i => <th class="r">P{i + 1}</th>}</For><th class="r">Hydrotest</th></tr></thead><tbody>
        <For each={m.conds}>{c => <tr><td>{c.name}</td><For each={opeCases(m)}>{i => <td class="r">{fmt("temp", c.t[i])}</td>}</For><For each={opeCases(m)}>{i => <td class="r">{fmt("press", c.p[i])}</td>}</For><td class="r">{fmt("press", c.hydro)}</td></tr>}</For></tbody></table>
      <p class="muted small">Installed temperature {fmt("temp", m.settings.ambient)}; {m.settings.cycles} displacement cycles; {m.settings.liberal ? "liberal" : "basic"} allowable stress range; bend pressure correction {m.settings.bend_pressure ? "on" : "off"}; pressure elongation {m.settings.pressure_elongation ? "on" : "off"}; branch section modulus {m.settings.branch_ze ? "effective (Ze)" : "of the branch pipe"}; wind {(m.settings.wind_profile ?? []).length ? `by height (${(m.settings.wind_profile ?? []).map(r => `${fmt("wpress", r[1])} at ${fmt("coord", r[0])}`).join(", ")}) × Cd ${m.settings.wind_cd} towards (${m.settings.wind_dir.join(", ")})` : m.settings.wind_q > 0 ? `${fmt("wpress", m.settings.wind_q)} × Cd ${m.settings.wind_cd} towards (${m.settings.wind_dir.join(", ")})` : "none"}; static seismic {m.settings.seis.some(v => v !== 0) ? `(${m.settings.seis.join(", ")}) g` : "none"}{m.settings.occ_both ? "; wind and seismic in both directions" : ""}.</p>
      <Show when={(m.settings.modes ?? 0) > 0}><p class="muted small">Dynamics: {m.settings.modes} natural modes; damping ratio {m.settings.damping ?? 0.05}{(m.settings.spectrum ?? []).length ? `; response spectrum ${(m.settings.spectrum ?? []).map(r => `${num(r[0], 4)} Hz ${num(r[1], 4)} g`).join(", ")} with factors (${(m.settings.rs_dir ?? [0, 0, 0]).join(", ")}) in X, Y, Z${(m.settings.dir_spectra ?? [[], [], []]).map((sp, d) => sp.length ? `; in ${"XYZ"[d]} its own spectrum ${sp.map(r => `${num(r[0], 4)} Hz ${num(r[1], 4)} g`).join(", ")}` : "").join("")}${m.settings.missing_mass ? "; with the missing-mass correction" : "; without the missing-mass correction"}` : ""}{m.settings.harmonic ? `; harmonic load at node ${m.settings.harmonic.node}: force ${m.settings.harmonic.f.map(x => v("force", x)).join(", ")} ${unit("force")}, moment ${m.settings.harmonic.m.map(x => v("moment", x)).join(", ")} ${unit("moment")} at ${num(m.settings.harmonic.freq, 4)} Hz` : ""}.</p></Show></div>,
    () => <div><h4>Elements</h4>
      <table class="tbl small"><thead><tr><th>From</th><th>To</th><th class="r">DX ({unit("coord")})</th><th class="r">DY</th><th class="r">DZ</th><th>Pipe</th><th>Material</th><th>Conditions</th><th>Component</th></tr></thead><tbody>
        <For each={m.elements}>{e => <tr><td>{e.from}</td><td>{e.to}</td><For each={e.d}>{d => <td class="r">{d ? v("coord", d) : ""}</td>}</For><td>{name(m.pipes, e.pipe)}</td><td>{name(m.materials, e.material).split(",")[0]}</td><td>{name(m.conds, e.cond)}</td><td>{compName(e.comp)}{e.cold ? ` (cold spring ${v("len", e.cold)} ${unit("len")})` : ""}</td></tr>}</For></tbody></table></div>,
    () => <div><h4>Supports, nozzles and loads</h4>
      <table class="tbl"><thead><tr><th>Node</th><th>Kind</th><th>Tag</th></tr></thead><tbody>
        <For each={m.supports} fallback={<tr><td colSpan={3}>No supports.</td></tr>}>{s => <tr><td>{s.node}</td><td>{supName(s.kind)}{s.k ? ` (${fmt("tstiff", s.k)})` : ""}</td><td>{s.tag}</td></tr>}</For>
        <For each={m.nozzles}>{z => <tr><td>{z.node}</td><td>Nozzle point</td><td>{z.name}</td></tr>}</For>
        <For each={m.loads}>{l => <tr><td>{l.node}</td><td>Force {l.f.map(x => v("force", x)).join(", ")} {unit("force")}; moment {l.m.map(x => v("moment", x)).join(", ")} {unit("moment")}</td><td /></tr>}</For></tbody></table></div>,
    ...((m.soils ?? []).length ? [() => <div><h4>Soils (buried pipe)</h4>
      <table class="tbl"><thead><tr><th>Soil</th><th class="r">Depth ({unit("coord")})</th><th class="r">γ ({unit("uweight")})</th><th class="r">φ (°)</th><th class="r">c ({unit("wpress")})</th><th class="r">f</th><th class="r">α</th><th>Elements</th></tr></thead><tbody>
        <For each={m.soils}>{s => <tr><td>{s.name}</td><td class="r">{v("coord", s.depth)}</td><td class="r">{v("uweight", s.gamma)}</td><td class="r">{s.phi}</td><td class="r">{v("wpress", s.c)}</td><td class="r">{s.f}</td><td class="r">{s.alpha}</td><td>{m.elements.filter(e => e.soil === s.id).map(e => `${e.from}–${e.to}`).join(", ")}</td></tr>}</For></tbody></table>
      <p class="muted small">The soil's resistances along, across, up and down are worked out from these by classical soil mechanics (Help › Sources), elastic up to the ultimate and then yielding; values given by the user replace them.</p></div>] : []),
    ...((m.jackets ?? []).length ? [() => <div><h4>Jackets (jacketed pipe)</h4>
      <table class="tbl"><thead><tr><th>Jacket</th><th>Pipe</th><th>Material</th><th>Line conditions</th><th>Elements</th></tr></thead><tbody>
        <For each={m.jackets}>{j => <tr><td>{j.name}</td><td>{m.pipes.find(p => p.id === j.pipe)?.name}</td><td>{m.materials.find(x => x.id === j.material)?.name}</td><td>{m.conds.find(x => x.id === j.cond)?.name}</td><td>{m.elements.filter(e => e.jacket === j.id).map(e => `${e.from}–${e.to}`).join(", ")}</td></tr>}</For></tbody></table>
      <p class="muted small">The core and the jacket are two pipes on the same nodes, joined at every node; each is checked with the piping code's equations, the jacket's pressure acting on the annulus. The core's collapse under the jacket's pressure is not checked.</p></div>] : []),
    () => <div><h3>2. Load cases</h3>
      <table class="tbl"><thead><tr><th>Case</th><th>Kind</th><th>Made of</th><th>Check</th></tr></thead><tbody>
        <For each={m.cases}>{c => <tr><td>{c.name}</td><td>{c.kind.toUpperCase()}</td><td>{recipeText(c, m.cases)}</td><td>{checkText(c.kind)}</td></tr>}</For></tbody></table>
      <p class="muted small">W weight (pipe, contents, insulation, cladding, components, extra loads); T thermal; D imposed displacements; P pressure; HP hydrotest pressure; CS cold spring.</p></div>,
    ...(m.elements.length ? resultBlocks(m) : []),
    ...vesselBlocks(),
    ...instrumentBlocks(),
    () => <p class="muted small">Datum Pipe {version()} · free and open source (MIT) · https://github.com/Edgar-Mendonca/Datum-Pipe</p>,
  ];
};

/** The Report view: the stress report on screen, with a button to print it. */
export const ReportPage = () => {
  onMount(async () => { if (!version()) setVersion(await call<string>("version") ?? ""); });
  return <div class="page">
    <h1>Report <Help k="report" /></h1>
    <p class="muted">The stress report as it prints: the input, the load cases, and once analysed the stress summary, support and nozzle loads, the isometric and the equilibrium checks. <button class="btn pri sm" onClick={() => setBackstage("print")}>Print or save as PDF</button></p>
    <div class="rsheet"><Show when={model()}>{mm => <div class="preport">{ReportBody({ m: mm() }).map(b => b())}</div>}</Show></div>
  </div>;
};
