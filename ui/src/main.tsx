// Datum Pipe window: layout, sidebar, status bar, keyboard shortcuts, start-up and recovery.
import { render } from "solid-js/web";
import { For, Show, Switch, Match, onMount, createEffect, on } from "solid-js";
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-500.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "@fontsource/ibm-plex-sans/latin-700.css";
import "@fontsource/ibm-plex-mono/latin-400.css";
import "@fontsource/ibm-plex-mono/latin-500.css";
import "@fontsource/ibm-plex-mono/latin-600.css";
import "./styles.css";
import { invoke, listen, Out, Options, Shown, Typed } from "./api";
import { out, setOut, view, setView, View, backstage, setBackstage, setOpts, opts, dialogs, closeDialog, toast, loadOut, setThemeRaw, applyTheme, sel, setSel, model, tab, setTab } from "./store";
import { C } from "./cmds";
import { TitleBar, Ribbon, palette } from "./ribbon";
import { Backstage, update, checkUpdate } from "./backstage";
import { ElementTable } from "./table";
import { Inspector } from "./panels";
import { View3D, CtxBar } from "./view3d";
import { ResultsPage } from "./results";
import { IsoPage } from "./iso";
import { ReportPage, setVesselBlocks, setInstrumentBlocks, addCheckedHook } from "./report";
import { InstrumentsPage, instrumentReport, instrumentChecked } from "./instruments";
import { VesselPage, vesselReport, vesselChecked } from "./vessel";
setVesselBlocks(vesselReport);
setInstrumentBlocks(instrumentReport);
addCheckedHook(vesselChecked);
addCheckedHook(instrumentChecked);
import { Menu, Toast, Icon } from "./ui";
import { setUnitTable } from "./units";
import * as D from "./dialogs";
import { solving, results, stale } from "./rstate";
import { Tree, cardOpen, setCardOpen } from "./tree";

const SIDE: ([View, string, string] | "-")[] = [["model", "model", "Model"], "-", ["results", "table", "Results"], ["iso", "iso", "Isometric"], ["vessel", "vessel", "Vessels"], ["instruments", "well", "Instruments"], ["report", "report", "Report"]];

/** The workflow bar (0.6.1, after Datum Mesh): the steps of a piping analysis down the left, each
 *  icon green once done, no numbers (the owner's choice). A click opens the step's ribbon tab and
 *  view. 0.7.15: two labelled groups, the analysis and the modules (Vessels, Instruments), so the
 *  workspaces are seen; the bar tightens on short windows so its last icon always shows. */
type Step = { k: string; i: string; l: string; go: () => void; done: () => boolean; on: () => boolean };
const STEPS: (Step | string)[] = [
  "Analysis",
  { k: "route", i: "pipe", l: "Route", go: () => { setView("model"); setTab("home"); }, done: () => !!model()?.elements.length, on: () => view() === "model" && tab() === "home" },
  { k: "props", i: "material", l: "Pipes", go: () => { setView("model"); setTab("model"); }, done: () => !!model()?.elements.length, on: () => view() === "model" && tab() === "model" },
  { k: "supports", i: "anchor", l: "Supports", go: () => { setView("model"); setTab("supports"); }, done: () => !!model()?.supports.length, on: () => view() === "model" && tab() === "supports" },
  { k: "loads", i: "force", l: "Loads", go: () => { setView("model"); setTab("loads"); }, done: () => !!model()?.cases.length && !!model()?.elements.length, on: () => view() === "model" && tab() === "loads" },
  { k: "analyze", i: "solve", l: "Analyze", go: () => { setView("model"); setTab("analyze"); C.analyze(); }, done: () => !!results() && !stale(), on: () => view() === "model" && tab() === "analyze" },
  { k: "results", i: "table", l: "Results", go: () => { setView("results"); setTab("results"); }, done: () => !!results() && !stale(), on: () => view() === "results" },
  { k: "iso", i: "iso", l: "Isometric", go: () => { setView("iso"); setTab("isometric"); }, done: () => false, on: () => view() === "iso" },
  { k: "report", i: "report", l: "Report", go: () => setView("report"), done: () => false, on: () => view() === "report" },
  "Modules",
  { k: "vessel", i: "vessel", l: "Vessels", go: () => setView("vessel"), done: () => !!model()?.vessels?.length, on: () => view() === "vessel" },
  { k: "instruments", i: "well", l: "Instruments", go: () => setView("instruments"), done: () => !!model()?.thermowells?.length, on: () => view() === "instruments" },
];
const Flow = () => <nav class="flow side"><For each={STEPS}>{s => typeof s === "string" ? <small class="fgrp">{s}</small> : <button classList={{ on: s.on(), done: s.done() }} data-step={s.k} onClick={s.go} title={s.l}><Icon n={s.i} /><span>{s.l}</span></button>}</For></nav>;

const Status = () => (
  <footer class="status">
    <span>{solving() ? "Analyzing…" : "Ready"}</span>
    <span class="muted">{model() ? `${model()!.elements.length} elements · ${model()!.nodes.length} nodes · ${model()!.supports.length} supports · ${model()!.cases.length} load cases` : ""}</span>
    <Show when={sel()}>{s => <span class="muted">{s().kind === "node" ? `Node ${s().id}` : s().kind === "element" ? (() => { const e = model()?.elements.find(x => x.id === s().id); return e ? `Element ${e.from}–${e.to}` : ""; })() : s().kind}</span>}</Show>
    <span class="grow" />
    <span class="muted">{model()?.units === "US" ? "US units" : "SI units"}</span>
    <span class="vsc"><For each={SIDE.filter(x => x !== "-") as [View, string, string][]}>{x => <button title={x[2]} onClick={() => setView(x[0])}><Icon n={x[1]} /></button>}</For></span>
  </footer>
);

const App = () => {
  // Picking something opens its card over the view.
  createEffect(on(sel, s => { if (s) setCardOpen(true); }, { defer: true }));
  onMount(async () => {
    try {
      const o = await invoke<Options>("options"); setOpts(o); setThemeRaw(o.theme || "auto"); applyTheme();
      setUnitTable(await invoke<[Shown[], Shown[], Typed[]]>("unit_table"));
      setOut(await invoke<Out>("state"));
      const start = await invoke<string | null>("startup_file");
      if (start) { await loadOut("open", { path: start }); setTimeout(C.fit, 80); }
      const rec = await invoke<{ name: string; saved: string } | null>("recovery");
      if (rec) D.recoverDialog(rec.name, rec.saved, () => { setBackstage(null); setTimeout(C.fit, 60); });
      checkUpdate(true);
      setInterval(() => { if (opts().autosave > 0) invoke("autosave").catch(() => {}); }, Math.max(1, opts().autosave) * 60000);
      listen("close-requested", () => D.confirmClose(() => invoke("quit")));
    } catch (e) { toast(String(e)); }
  });
  const keys = (e: KeyboardEvent) => {
    const ctrl = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
    // A dialog whose focus was lost (its table drawn again after an edit) still closes on Escape
    // (0.7.6); inside the dialog its own handler closes it first.
    if (dialogs().length) { if (e.key === "Escape") closeDialog(); return; }
    const typing = e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLSelectElement;
    if ((ctrl && k === "k") || (e.altKey && k === "q")) { e.preventDefault(); palette(); }
    else if (ctrl && k === "s") { e.preventDefault(); C.save(e.shiftKey); }
    else if (ctrl && k === "o") { e.preventDefault(); C.open(); }
    else if (ctrl && k === "n") { e.preventDefault(); setBackstage("home"); }
    else if (ctrl && k === "p") { e.preventDefault(); C.print(); }
    else if (ctrl && k === "z" && !typing) { e.preventDefault(); C.undo(); }
    else if (ctrl && k === "y" && !typing) { e.preventDefault(); C.redo(); }
    else if (ctrl && e.key === "Enter" && !backstage()) { e.preventDefault(); C.addAfter(); }
    else if (e.key === "F1") { e.preventDefault(); D.shortcuts(); }
    else if (e.key === "F5") { e.preventDefault(); C.analyze(); }
    else if (e.key === "Delete" && !typing && !backstage()) { e.preventDefault(); C.del(); }
    else if (!typing && !ctrl && !backstage() && view() === "model" && k === "f") C.fit();
    else if (!typing && !ctrl && !backstage() && view() === "model" && "1234".includes(k) && k.length === 1) C.std(["iso", "plan", "front", "side"][+k - 1]);
    else if (e.key === "Escape" && backstage() && out()) setBackstage(null);
    else if (e.key === "Escape" && !typing && !backstage()) { setSel(null); setCardOpen(false); }
  };
  return (
    <div class="app" ref={() => document.addEventListener("keydown", keys)}>
      <TitleBar update={update()?.available ? update()!.latest : null} />
      <Ribbon />
      <main class="work">
        <Flow />
        <div class="content">
          <Show when={out()}>
            <Switch fallback={<div class="modelview"><Tree /><div class="center"><div class="vwrap"><CtxBar /><View3D /><Show when={cardOpen() || sel()}><div class="ipop"><Inspector /></div></Show></div><ElementTable /></div></div>}>
              <Match when={view() === "results"}><ResultsPage /></Match>
              <Match when={view() === "iso"}><IsoPage /></Match>
              <Match when={view() === "report"}><ReportPage /></Match>
              <Match when={view() === "vessel"}><VesselPage /></Match>
              <Match when={view() === "instruments"}><InstrumentsPage /></Match>
            </Switch>
          </Show>
        </div>
      </main>
      <Status />
      <Show when={backstage()}><Backstage /></Show>
      <For each={dialogs()}>{d => d()}</For>
      <Menu /><Toast />
    </div>
  );
};

render(() => <App />, document.getElementById("app")!);
