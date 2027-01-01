// Title bar, quick access toolbar, Tell Me and the ribbon (Home · Model · Loads · Supports · Analyze
// · Results · Isometric · Vessels · Instruments · View · Help; the workspaces' tabs 0.7.15). Copied from Datum Plan's ribbon by way of Datum Mesh;
// planned tools are shown dimmed with the release they arrive in.
import { For, Show, JSX, createSignal, createMemo, createEffect, on, onMount } from "solid-js";
import { call, out, model, tab, setTab, setBackstage, openMenu, openDialog, closeDialog, theme, setTheme, sel, setSel, opts, setOpts, act, view, setView, toast } from "./store";
import { C, ALL_CMDS, SUPPORTS } from "./cmds";
import { ResultsRibbon } from "./results";
import { results, stale } from "./rstate";
import { checkModel } from "./checker";
import { setCardOpen } from "./tree";
import { IsoRibbon } from "./iso";
import * as D from "./dialogs";
import * as P from "./props";
import * as T from "./tools";
import { Icon } from "./ui";
import { Help, helpCard, HELP, sourcesDialog } from "./help";
import { invoke, Example } from "./api";
import { COMPS, compFrom, compKey } from "./table";
import { MODULES, mod, setMod, addThermowell } from "./instruments";
import { addVessel } from "./vessel";

const GH = "https://github.com/Edgar-Mendonca/Datum-Pipe";

export const B = (p: { i: string; l: string; run?: (e: MouseEvent) => void; big?: boolean; on?: boolean; off?: boolean; dd?: (e: MouseEvent) => void; title?: string }) => p.big && p.run && p.dd ? (
  <div class="rbw big splitbig" classList={{ on: p.on }}>
    <button class="rb top" title={p.title ?? p.l} disabled={p.off} onClick={e => p.run!(e)}><Icon n={p.i} /></button>
    <button class="rb bot" title={`${p.l} options`} onClick={e => p.dd!(e)}><span>{p.l}</span><b class="car">▾</b></button>
  </div>
) : (
  <div class="rbw" classList={{ big: p.big }}>
    <button class="rb" classList={{ big: p.big, on: p.on }} disabled={p.off} title={p.title ?? p.l} onClick={e => (p.run ?? p.dd)?.(e)}><Icon n={p.i} />{p.big ? <span>{p.l}{p.dd && !p.run ? " ▾" : ""}</span> : <span>{p.l}</span>}{!p.big && p.dd && !p.run && <b class="car">▾</b>}</button>
    {p.run && p.dd && <button class="rb split" onClick={e => p.dd!(e)}>▾</button>}
  </div>
);
export const G = (p: { l: string; h?: string; children: JSX.Element }) => <div class="grp"><div class="items">{p.children}</div><div class="cap">{p.l}{p.h && <Help k={p.h} />}</div></div>;
export const S = (p: { children: JSX.Element }) => <div class="stack">{p.children}</div>;
/** A planned tool: shown dimmed with the release it arrives in. */
export const Planned = (p: { i: string; l: string; v: string; big?: boolean }) => <B i={p.i} l={p.l} big={p.big} off title={`${p.l}: planned for ${p.v}`} />;

/** Tell Me / command search (Ctrl+K). */
export const palette = () => openDialog(() => {
  const [q, setQ] = createSignal(""), [k, setK] = createSignal(0);
  const list = createMemo(() => { const s = q().toLowerCase(); return ALL_CMDS.filter(c => c[0].toLowerCase().includes(s)).slice(0, 14); });
  const go = (i: number) => { const c = list()[i]; if (c) { closeDialog(); setTimeout(() => c[1]()); } };
  let input!: HTMLInputElement;
  onMount(() => input.focus());
  return (
    <div class="ov top" onMouseDown={e => e.target === e.currentTarget && closeDialog()}>
      <div class="pal">
        <input ref={input} placeholder="Tell me what you want to do" value={q()} onInput={e => { setQ(e.currentTarget.value); setK(0); }}
          onKeyDown={e => { if (e.key === "ArrowDown") { e.preventDefault(); setK(Math.min(list().length - 1, k() + 1)); } else if (e.key === "ArrowUp") { e.preventDefault(); setK(Math.max(0, k() - 1)); } else if (e.key === "Enter") { e.preventDefault(); go(k()); } else if (e.key === "Escape") closeDialog(); }} />
        <div class="pl"><For each={list()}>{(c, i) => <button classList={{ on: i() === k() }} onMouseEnter={() => setK(i())} onClick={() => go(i())}><span>{c[0]}</span>{c[2] && <kbd>{c[2]}</kbd>}</button>}</For></div>
      </div>
    </div>
  );
});

export const TABS: [string, string][] = [["home", "Route"], ["model", "Properties"], ["loads", "Loads"], ["supports", "Supports"], ["analyze", "Analyze"], ["results", "Results"], ["isometric", "Isometric"], ["vessels", "Vessels"], ["instruments", "Instruments"], ["view", "View"], ["help", "Help"]];
/** The workspaces' tabs and their views (0.7.15): a click on Vessels or Instruments opens its page,
 *  a click on a model tab from there goes back to the model; opening a page anywhere else (the left
 *  bar, the tree, Home) shows its tab. */
const TAB_VIEW: Record<string, string> = { vessels: "vessel", instruments: "instruments" };
const MODEL_TABS = ["home", "model", "loads", "supports", "analyze", "view", "element"];
export const openTab = (k: string) => {
  setTab(k);
  if (TAB_VIEW[k]) setView(TAB_VIEW[k] as never);
  else if (MODEL_TABS.includes(k) && (view() === "vessel" || view() === "instruments")) setView("model");
};
/** The icons of the Instruments modules. */
const MOD_ICON: Record<string, string> = { fluids: "temp", thermowells: "well", orifices: "orifice", ro: "orifice", psv: "relief", cv: "cvalve" };

export const TitleBar = (p: { update: string | null }) => (
  <header class="top">
    <div class="bar">
      <div class="qat">
        <img src="logo.svg" alt="" class="logo" />
        <button title="Save (Ctrl+S)" onClick={() => C.save()}><Icon n="save" /></button>
        <button title="Undo (Ctrl+Z)" disabled={!out()?.undo} onClick={C.undo}><Icon n="undo" /></button>
        <button title="Redo (Ctrl+Y)" disabled={!out()?.redo} onClick={C.redo}><Icon n="redo" /></button>
        <button title="Print (Ctrl+P)" onClick={C.print}><Icon n="print" /></button>
      </div>
      <div class="title">{out() ? `${out()!.m.name}${out()!.dirty ? " •" : ""} — Datum Pipe` : "Datum Pipe"}<Show when={model()}>{m => <small class="facts">{docFacts(m())}</small>}</Show></div>
      <button class="search" onClick={palette} title="Tell me what you want to do (Ctrl+K)"><Icon n="search" /><span>Tell me what you want to do</span><kbd>Ctrl+K</kbd></button>
      <Show when={p.update}><button class="upd" onClick={() => setBackstage("about")}>Update {p.update} available</button></Show>
      <button class="theme" title="Theme: Auto follows Windows" onClick={() => setTheme(theme() === "auto" ? "light" : theme() === "light" ? "dark" : "auto")}>Theme · {theme()}</button>
    </div>
    <nav class="tabs">
      <button class="file" onClick={() => setBackstage("home")}>File</button>
      <For each={TABS}>{([k, l]) => <button classList={{ on: tab() === k }} data-tab={k} onClick={() => openTab(k)}>{l}</button>}</For>
      <div class="ctxgrp" style={{ visibility: selEl() ? "visible" : "hidden" }}><small>Element Tools</small><button classList={{ on: tab() === "element" }} onClick={() => openTab("element")}>Component</button></div>
    </nav>
  </header>
);

/** What the open file is, in a line for the title bar (0.6.1): code, units, size, and its analysis. */
const CODE: Record<string, string> = { "b31.3": "B31.3", "b31.1": "B31.1", en13480: "EN 13480" };
const docFacts = (m: NonNullable<ReturnType<typeof model>>) => [CODE[m.settings.code ?? "b31.3"] ?? "B31.3", m.units === "US" ? "US" : "SI", `${m.elements.length} elements`, `${m.supports.length} supports`, ...(m.vessels?.length ? [`${m.vessels.length} vessel${m.vessels.length > 1 ? "s" : ""}`] : []), results() ? (stale() ? "results out of date" : "analysed") : "not analysed"].join(" · ");

/** The selected element, for the contextual Component tab. */
const selEl = () => { const s = sel(), m = model(); return s?.kind === "element" && m ? m.elements.find(e => e.id === s.id) : undefined; };

/** Shrinks the ribbon in steps instead of scrolling sideways (FAMILY §6). */
const fitRibbon = (el: HTMLElement) => {
  const fit = () => {
    const gs = [...el.querySelectorAll<HTMLElement>(":scope > .grp")];
    el.dataset.fit = "0"; gs.forEach(g => delete g.dataset.fit);
    const over = () => el.scrollWidth > el.clientWidth + 1;
    if (!over()) return;
    el.dataset.fit = "1";
    for (const lvl of ["2", "3"]) for (let i = gs.length - 1; i >= 0 && over(); i--) gs[i].dataset.fit = lvl;
  };
  new ResizeObserver(fit).observe(el);
  new MutationObserver(() => requestAnimationFrame(fit)).observe(el, { childList: true, subtree: false });
};

const exampleMenu = async (e: MouseEvent) => {
  const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
  const list = await invoke<Example[]>("examples_list").catch(() => [] as Example[]);
  openMenu({ x: r.left, y: r.bottom + 2 }, list.map(x => ({ label: x.name, run: () => C.newModel(x.id) })));
};

/** Sets the component of the selected element. */
const setComp = (key: string) => { const e = selEl(), m = model(); if (!e || !m) return; act({ Set: { item: { Element: { ...e, comp: compFrom(key, e, m) } } } }); };
const Comp = (p: { k: string; i: string; l: string; big?: boolean }) => <B i={p.i} l={p.l} big={p.big} on={!!selEl() && compKey(selEl()!.comp) === p.k} off={!selEl()} run={() => setComp(p.k)} title={selEl() ? p.l : `${p.l}: select an element first`} />;
const Sup = (p: { k: string; i: string; big?: boolean; l?: string }) => <B i={p.i} l={p.l ?? SUPPORTS.find(s => s[0] === p.k)![1]} big={p.big} run={() => C.support(p.k)} />;

export const Ribbon = () => {
  const m = () => model();
  createEffect(on(view, v => {
    const k = Object.keys(TAB_VIEW).find(t => TAB_VIEW[t] === v);
    if (k) { if (tab() !== k) setTab(k); }
    else if (TAB_VIEW[tab()]) setTab(v === "results" ? "results" : v === "iso" ? "isometric" : "home");
  }));
  return (
    <section class="ribbon" ref={fitRibbon}>
      <Show when={tab() === "home"}>
        <G l="Elements" h="table"><B big i="addel" l="Add Element" run={C.addAfter} title="Add an element after the selected one (Ctrl+Enter)" /><S><B i="split" l="Insert Node" run={C.split} /><B i="del" l="Delete" run={C.del} off={!sel()} /></S></G>
        <G l="Units" h="units"><S><B i="units" l="SI: mm, N, MPa, bar" on={m()?.units === "SI"} run={() => C.units("SI")} /><B i="units" l="US: ft, in, lbf, psi" on={m()?.units === "US"} run={() => C.units("US")} /></S></G>
        <G l="Examples" h="examples"><B big i="open" l="Examples" dd={exampleMenu} /></G>
        <G l="Analyze" h="analyze"><B big i="solve" l="Analyze" run={C.analyze} title="Solve every load case and check the code stresses (F5)" /></G>
      </Show>
      <Show when={tab() === "model"}>
        <G l="Elements" h="elements"><B big i="addel" l="Add Element" run={C.addAfter} /><S><B i="split" l="Insert Node" run={C.split} /><B i="renum" l="Renumber" run={C.renumber} /><B i="del" l="Delete" run={C.del} off={!sel()} /></S></G>
        <G l="Components" h="components"><Comp big k="bend:long" i="bend" l="Bend" /><S><Comp k="tee:welding" i="tee" l="Tee" /><Comp k="reducer" i="reducer" l="Reducer" /><Comp k="pipe" i="pipe" l="Straight" /></S><S><Comp k="rigid:valve" i="valve" l="Valve" /><Comp k="rigid:flange" i="flange" l="Flange Pair" /><Comp k="rigid:rigid" i="rigid" l="Rigid" /></S><S><Comp k="bellows" i="bellows" l="Expansion Joint" /><Comp k="bellows:hinged" i="hinge" l="Hinged Joint" /><Comp k="bellows:gimbal" i="gimbal" l="Gimbal Joint" /></S><S><Comp k="bellows:slip" i="slip" l="Slip Joint" /></S></G>
        <G l="Properties" h="pipes"><B big i="pipe" l="Pipes" run={() => P.pipes()} /><B big i="material" l="Materials" run={() => P.materials()} /><B big i="temp" l="Line Conditions" run={() => P.conds()} /><B big i="jacket" l="Jackets" run={() => P.jacketDialog()} title="Jacketed pipe: a jacket round the core, with its own pipe, material and line conditions" /></G>
        <G l="Edit" h="edit"><B big i="loop" l="Expansion Loop" run={() => T.loopWizard()} title="Turn the selected straight element into an expansion loop" /><S><B i="copy" l="Copy Section" run={() => T.copySection()} /><B i="mirror" l="Mirror Section" run={() => T.copySection(true)} /></S></G>
      </Show>
      <Show when={tab() === "loads"}>
        <G l="Conditions" h="conds"><B big i="temp" l="Line Conditions" run={() => P.conds()} /></G>
        <G l="Extra Loads" h="loads"><B big i="force" l="Force at Node" run={C.load} /><S><B i="dist" l="Uniform Load" run={() => selEl() ? setTab("element") : toast("Select an element first: its extra load per length is in its card.")} title="Select an element and set its extra load (per length) in the Inspector" /></S></G>
        <G l="Displacements" h="disp"><B big i="disp" l="Imposed Displacement" run={() => C.support("anchor")} title="Put an anchor on the selected node and set its movements per case in the Inspector" /></G>
        <G l="Load Cases" h="cases"><B big i="cases" l="Load Cases" run={() => P.cases()} /><S><B i="check" l="Recommend" run={C.recommendCases} on={!!m()?.settings.auto_cases} /><label class="chk"><input type="checkbox" checked={!!m()?.settings.hydro} onChange={e => C.settings({ hydro: e.currentTarget.checked })} />Hydrotest case</label><label class="chk" title="Also check the sustained stress with the one-way rests and gapped supports as each operating case left them: a rest lifted off by the heat carries nothing (the cases SUS-OPE1, SUS-OPE2, …)"><input type="checkbox" class="susope" checked={!!m()?.settings.sus_ope} onChange={e => C.settings({ sus_ope: e.currentTarget.checked })} />Sustained, hot supports</label></S></G>
        <G l="Occasional" h="occasional"><S><B i="wind" l="Wind" run={() => setSel(null)} title="Wind: set the design pressure in the Inspector (Occasional loads)" /><B i="seismic" l="Static Seismic" run={() => setSel(null)} title="Static seismic: set the factors in the Inspector (Occasional loads)" /></S></G>
        <G l="Relief" h="relief"><B big i="relief" l="Relief Valves" run={() => P.reliefDialog()} title="Relief valves discharging to the open air: their thrust as an occasional load" /></G>
        <G l="Buried" h="buried"><B big i="soil" l="Soils" run={() => P.soilDialog()} title="Soils for buried pipe: the soil's springs along the pipe" /></G>
        <G l="Flanges" h="flanges"><B big i="flange" l="Flange Leakage" run={() => P.flangeDialog()} title="Check flanged joints for leakage by the equivalent pressure method" /></G>
      </Show>
      <Show when={tab() === "supports"}>
        <G l="Supports" h="supports"><Sup big k="anchor" i="anchor" /><Sup big k="rest" i="rest" l="Rest" /><Sup big k="guide" i="guide" /><Sup big k="linestop" i="linestop" /></G>
        <G l="Restraints" h="supports"><S><Sup k="rx" i="restraint" /><Sup k="ry" i="restraint" /><Sup k="rz" i="restraint" /></S><S><Sup k="skew" i="restraint" l="Skewed" /><Sup k="spring" i="spring" l="Spring" /><Sup k="rotspring" i="spring" l="Rotational Spring" /></S></G>
        <G l="Hangers" h="hangers"><Sup big k="hanger" i="spring" l="Spring Hanger" /><Sup big k="constant" i="constant" l="Constant Force" /><S><B i="list" l="Spring Table" run={() => P.springTable()} title="The springs hangers are chosen from, and the load variation allowed" /></S></G>
        <G l="Equipment" h="nozzles"><B big i="nozzle" l="Nozzle Point" run={C.nozzle} /><S><B i="nozzle" l="Equipment Checks" run={() => P.equipmentDialog()} title="Group nozzles into pumps, compressors and turbines, checked against their standards' criteria" /></S></G>
      </Show>
      <Show when={tab() === "analyze"}>
        <G l="Analyze" h="analyze"><B big i="solve" l="Analyze" run={C.analyze} title="Solve every load case (F5)" /><B big i="check" l="Check Model" run={checkModel} title="The pre-flight check: everything wrong or worth a look, grouped, each with a button to what it is about" /><S><B i="cases" l="Load Cases" run={() => P.cases()} /><B i="verify" l="Verification" run={() => P.verification()} /></S></G>
        <G l="Compare" h="compare"><B big i="list" l="Compare With…" run={C.compareWith} title="Compare this model with another .dpipe file: the inputs that differ, and the changes in loads, stresses and movements" /></G>
        <G l="Code" h="code"><S>
          <label class="chk"><input type="checkbox" checked={!!m()?.settings.liberal} onChange={e => C.settings({ liberal: e.currentTarget.checked })} />Liberal allowable range</label>
          <label class="chk"><input type="checkbox" checked={!!m()?.settings.bend_pressure} onChange={e => C.settings({ bend_pressure: e.currentTarget.checked })} />Pressure correction on bends</label>
          <B i="opts" l="Analysis Settings" run={() => { setSel(null); setView("model"); setCardOpen(true); }} title="The model's settings in the Inspector" />
        </S></G>
        <G l="Dynamics" h="modes"><S><B i="wave" l="Natural Frequencies" run={() => { setSel(null); setCardOpen(true); }} title="Dynamics in the model's settings: the modes to find" /><B i="wave" l="Response Spectrum" run={() => { setSel(null); setCardOpen(true); }} title="Dynamics in the model's settings: the spectrum and the harmonic load" /></S></G>
      </Show>
      <Show when={tab() === "results"}><ResultsRibbon /></Show>
      <Show when={tab() === "isometric"}><IsoRibbon /></Show>
      <Show when={tab() === "vessels"}>
        <G l="Add" h="vessels"><B big i="vessel" l="Vertical Vessel" run={() => { setView("vessel"); addVessel(true); }} title="A vertical vessel: two heads and a shell, with example values to change" /><B big i="vessel" l="Horizontal Vessel" run={() => { setView("vessel"); addVessel(false); }} title="A horizontal vessel: two heads and a shell, with example values to change" /></G>
        <G l="Examples" h="examples"><S><B i="open" l="Vertical separator V-101" run={() => C.newModel("separator", () => setView("vessel"))} /><B i="open" l="Horizontal drum D-201" run={() => C.newModel("drum", () => setView("vessel"))} /></S></G>
        <G l="Report"><B big i="report" l="Report" run={() => setView("report")} title="The vessels' calculations are in the report" /><B big i="report" l="Report Builder" run={() => import("./print").then(p => p.openBuilder())} title="The report's sections, their order and your notes" /></G>
      </Show>
      <Show when={tab() === "instruments"}>
        <G l="Modules" h="instruments"><For each={MODULES}>{([k, l, built]) => <B big i={MOD_ICON[k] ?? "temp"} l={l} on={view() === "instruments" && mod() === k} off={!built} title={built ? l : `${l}: planned (Help › Roadmap)`} run={() => { setMod(k); setView("instruments"); }} />}</For></G>
        <G l="Thermowells" h="instruments"><B big i="well" l="Add Thermowell" run={() => { setView("instruments"); addThermowell(); }} title="A tapered well with example values to change: on its own, or at a node of the piping" /><S><B i="open" l="Example: thermowells on their own" run={() => C.newModel("thermowells", () => setView("instruments"))} /><B i="open" l="Example: steam line with TW-301" run={() => C.newModel("steam", () => setView("instruments"))} /><B i="open" l="Example: two worked thermowells" run={() => C.newModel("twworked", () => setView("instruments"))} /></S></G>
        <G l="Report"><B big i="report" l="Report" run={() => setView("report")} title="The thermowells' checks are in the report" /><B big i="report" l="Report Builder" run={() => import("./print").then(p => p.openBuilder())} title="The report's sections, their order and your notes" /></G>
      </Show>
      <Show when={tab() === "view"}>
        <G l="Zoom" h="view"><B big i="fit" l="Fit" run={C.fit} /></G>
        <G l="Standard Views" h="view"><B big i="cube" l="Isometric" run={() => C.std("iso")} /><S><B i="plan" l="Plan (from above)" run={() => C.std("plan")} /><B i="front" l="Front (from south)" run={() => C.std("front")} /><B i="side" l="Side (from east)" run={() => C.std("side")} /></S></G>
        <G l="Show" h="view"><S><label class="chk"><input type="checkbox" checked={opts().labels} onChange={e => setOpts({ ...opts(), labels: e.currentTarget.checked })} />Node numbers</label></S></G>
        <G l="Views" h="view"><S><B i="model" l="Model" on={view() === "model"} run={() => setView("model")} /><B i="table" l="Results" on={view() === "results"} run={() => setView("results")} /><B i="iso" l="Isometric" on={view() === "iso"} run={() => setView("iso")} /></S></G>
      </Show>
      <Show when={tab() === "element"}>
        <Show when={selEl()} fallback={<G l="Component"><div class="rnote">Select an element in the table or the 3D view.</div></G>}>
          <G l="Component" h="components"><For each={COMPS.slice(0, 4)}>{c => <Comp k={c[0]} i={c[0] === "pipe" ? "pipe" : "bend"} l={c[1]} />}</For></G>
          <G l="Tees" h="components"><S><For each={COMPS.slice(4, 7)}>{c => <Comp k={c[0]} i="tee" l={c[1]} />}</For></S></G>
          <G l="Fittings" h="components"><S><Comp k="reducer" i="reducer" l="Reducer" /><Comp k="rigid:valve" i="valve" l="Valve" /><Comp k="rigid:rigid" i="rigid" l="Rigid" /></S><S><Comp k="rigid:flange" i="flange" l="Flange pair, weld neck" /><Comp k="rigid:slipon" i="flange" l="Flange pair, slip-on" /></S><S><Comp k="bellows" i="bellows" l="Expansion joint" /><Comp k="bellows:hinged" i="hinge" l="Hinged joint" /><Comp k="bellows:gimbal" i="gimbal" l="Gimbal joint" /></S><S><Comp k="bellows:slip" i="slip" l="Slip joint" /></S></G>
        </Show>
      </Show>
      <Show when={tab() === "help"}>
        <G l="Learn"><B big i="report" l="Getting Started" run={() => D.gettingStarted()} /><B big i="info" l="Glossary" run={() => D.glossary()} /><B big i="help" l="What Is This Tool?" dd={e => openMenu(e, Object.entries(HELP).map(([k, h]) => ({ label: h.t, run: () => helpCard(k) })))} /><B big i="keys" l="Shortcuts" run={() => D.shortcuts()} /><B big i="search" l="Tell Me" run={palette} /></G>
        <G l="Trust"><B big i="verify" l="Verification" run={() => P.verification()} /><B big i="info" l="Sources" run={sourcesDialog} title="Where each equation is published" /></G>
        <G l="Datum Pipe on GitHub"><B big i="github" l="GitHub" run={() => call("open_url", { url: GH })} /><B big i="tag" l="Releases" run={() => call("open_url", { url: `${GH}/releases` })} /><B big i="bug" l="Report an Issue" run={() => call("open_url", { url: `${GH}/issues/new` })} /></G>
        <G l="Updates"><B big i="upd" l="Check for Updates" run={() => setBackstage("about")} /><B big i="list" l="Roadmap" run={() => setBackstage("roadmap")} /></G>
      </Show>
    </section>
  );
};
