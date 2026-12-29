// File (backstage): home with examples and recent models, export, print, options, roadmap, updates.
import { For, Show, createSignal, createResource, onMount, JSX } from "solid-js";
import { PAPERS, PrintPage } from "./print";
import { RoadmapPage } from "./roadmap";
import { Options, Out, Example, listen, invoke, SAND } from "./api";
import { backstage, setBackstage, call, out, setOut, opts, setOpts, toast, setThemeRaw, applyTheme, setView, act } from "./store";
import { verification } from "./props";
import { C } from "./cmds";
import * as D from "./dialogs";
import { Icon, Text, Pick, Check } from "./ui";
import { addThermowell, MODULES } from "./instruments";
import { addVessel } from "./vessel";

/** This version's notes from the change log, built in (vite.config.ts). */
declare const __NOTES__: { version: string; body: string };

type Info = { current: string; latest: string | null; beta: boolean; available: boolean; notes: string; published: string; url: string | null; sums: string | null; size: number; page: string };
export const [update, setUpdate] = createSignal<Info | null>(null);
export const [checking, setChecking] = createSignal(false), [checkedAt, setCheckedAt] = createSignal("");
export const checkUpdate = async (quiet: boolean) => {
  setChecking(true);
  try { setUpdate(await invoke<Info>("check_update")); setCheckedAt(new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })); if (!quiet) toast(update()?.available ? `Version ${update()!.latest} is available.` : "You have the latest version.", true); }
  catch (e) { if (!quiet) toast(`Could not check for updates: ${e}`); }
  finally { setChecking(false); }
};
const GH = "https://github.com/Edgar-Mendonca/Datum-Pipe";
export const GitHubLinks = () => (
  <div class="ghlinks">
    <For each={[["", "GitHub", "The project and its code"], ["/releases", "Releases", "Every version and its change log"], ["/issues/new", "Report an issue", "Tell us about a bug or an idea"]]}>{([path, l, t]) =>
      <button class="btn" title={t} onClick={() => call("open_url", { url: GH + path })}><svg class="ic"><use href={path === "/issues/new" ? "#i-bug" : path ? "#i-tag" : "#i-github"} /></svg>{l}</button>}</For>
  </div>
);
const md = (s: string) => s.split("\n").map(l => {
  const e = l.replace(/[&<>]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;" })[c]!).replace(/\*\*(.+?)\*\*/g, "<b>$1</b>").replace(/`(.+?)`/g, "<code>$1</code>");
  return l.startsWith("## ") ? `<h3>${e.slice(3)}</h3>` : l.startsWith("- ") ? `<li>${e.slice(2)}</li>` : e.trim() ? `<p>${e}</p>` : "";
}).join("");

/** A small drawing for each example tile. */
const ExampleArt = (p: { id: string }) => {
  const s = { fill: "none", stroke: "var(--blue)", "stroke-width": 2, "stroke-linecap": "round" as const, "stroke-linejoin": "round" as const };
  const pics: Record<string, string> = {
    blank: "M20 40h60M20 34v12",
    lbend: "M18 46H62Q70 46 70 38V12M14 40v12M64 12h12",
    zbend: "M14 46H44Q50 46 50 40V22Q50 16 56 16H86M10 40v12M86 10v12",
    bellows: "M8 40H38M62 40H92M38 30l4 20 4-20 4 20 4-20 4 20 4-20M8 34v12M92 34v12",
    relief: "M6 54H36M20 54V48M15 48h10l-5-7zM20 41V38Q20 34 24 34H58Q62 34 62 30V10M56 14l6-6 6 6M57 39h10",
    pump: "M10 50H30V40Q30 34 36 34H44V14H70V34H80Q86 34 86 40V50M6 44h10v12H6z",
    compressor: "M12 50H40V20H88M40 20V10M88 14v12M6 44h12v12H6z",
    steam: "M6 30H94M18 30v14M38 30v14M58 30v14M78 30v14M14 44h8M34 44h8M54 44h8M74 44h8",
    tank: "M8 14h24v36H8zM32 40H62Q68 40 68 46V54M60 54h16",
    power: "M8 54h14M15 54V22Q15 16 21 16H64Q70 16 70 22V40Q70 46 76 46H92M92 40v12M40 16v6M36 22h8",
    jacketed: "M10 30H64Q72 30 72 38V52M10 24H64Q78 24 78 38V52M10 36H64Q66 36 66 38V52M6 20v20M60 54h24",
    buried: "M4 22H96M8 22l-4 6M28 22l-4 6M48 22l-4 6M68 22l-4 6M10 44H74Q80 44 80 38V10M74 10h12M6 38v12",
    separator: "M38 14Q38 6 50 6Q62 6 62 14V46Q62 54 50 54Q38 54 38 46zM62 22H90M90 16v12",
    drum: "M16 22Q8 22 8 30Q8 38 16 38H84Q92 38 92 30Q92 22 84 22zM30 38v10h-6M70 38v10h6",
    hinged: "M6 20H40M40 20V46M40 46H94M36 26h8M36 40h8M6 14v12M94 40v12M37 30h6v4h-6zM37 34h6v4h-6z",
    slip: "M6 32H46M46 24H74V40H46zM74 32H94M44 22v20M6 26v12M94 26v12",
    header: "M6 24H94M30 24V52M26 40h8M60 24v-0M64 24V8M58 24h12M8 18v12M92 18v12M30 52h-8",
  };

  return <svg viewBox="0 0 100 60" class="exart"><path d={pics[p.id] ?? pics.blank} {...s} /></svg>;
};

/** The examples' folders (0.6.7, after Datum Mesh): by kind, in this order. 0.7.15: each folder is
 *  also a filter chip, as in Datum Plot; an example can show under a second chip (the steam rack
 *  has a thermowell, so it is under Instruments too). */
const FOLDERS: [string, string[]][] = [["Process piping", ["pump", "compressor", "steam", "tank", "relief", "bellows", "hinged", "slip", "header", "jacketed"]], ["Other codes", ["power", "buried"]], ["Vessels", ["separator", "drum"]], ["Instruments", ["thermowells", "twworked"]], ["Check by hand", ["lbend", "zbend"]]];
const ALSO: Record<string, string[]> = { steam: ["Instruments"] };
const folderOf = (id: string) => FOLDERS.find(f => f[1].includes(id))?.[0] ?? "More";
const inChip = (id: string, chip: string) => chip === "All" || folderOf(id) === chip || (ALSO[id] ?? []).includes(chip);
/** The page an example opens on: a model with no piping opens on its workspace. */
const EX_VIEW: Record<string, "instruments"> = { thermowells: "instruments", twworked: "instruments" };

/** File › Home's New cards, by workspace (0.7.15): what Datum Pipe can start, so its modules are
 *  seen before a model is open. Planned modules are shown, dimmed. */
type NewCard = { k: string; l: string; w: string; pic: () => JSX.Element; go?: () => void };
const ic = (n: string) => () => <svg class="ic"><use href={`#i-${n}`} /></svg>;
const MOD_ICON: Record<string, string> = { fluids: "temp", orifices: "orifice", ro: "orifice", psv: "relief", cv: "cvalve" };
const NEW: [string, NewCard[]][] = [
  ["Piping", [
    { k: "blank", l: "Piping model", w: "Type the route in the table", pic: () => <ExampleArt id="blank" />, go: () => C.newModel("blank") },
    { k: "pcf", l: "From a .pcf file", w: "A design tool's pipeline", pic: ic("import"), go: () => C.importPcf() },
    { k: "soil", l: "Buried line", w: "With a soil to start", pic: ic("soil"), go: () => C.newModel("blank", () => act({ SetSoils: { list: [{ ...SAND, id: 1 }] } }, true)) },
  ]],
  ["Vessels", [
    { k: "vessel", l: "Vertical vessel", w: "Two heads and a shell to change", pic: () => <ExampleArt id="separator" />, go: () => C.newModel("blank", () => { setView("vessel"); addVessel(true); }) },
    { k: "hvessel", l: "Horizontal vessel", w: "On two saddles", pic: () => <ExampleArt id="drum" />, go: () => C.newModel("blank", () => { setView("vessel"); addVessel(false); }) },
  ]],
  ["Instruments", [
    { k: "thermowell", l: "Thermowell", w: "Wake frequency and stresses", pic: ic("well"), go: () => C.newModel("blank", () => { setView("instruments"); addThermowell(); }) },
    ...MODULES.filter(m => !m[2]).map(([k, l]) => ({ k, l, w: "Planned", pic: ic(MOD_ICON[k] ?? "temp") })),
  ]],
  ["Checks", [
    { k: "verify", l: "Verification", w: "Benchmarks solved in front of you", pic: ic("verify"), go: () => verification() },
  ]],
];

const Home = () => {
  const [ex] = createResource(() => call<Example[]>("examples_list"));
  const [recent] = createResource(() => call<{ path: string; name: string; modified: string }[]>("recent"));
  const [q, setQ] = createSignal("");
  const [chip, setChip] = createSignal("All");
  const shown = () => (ex() ?? []).filter(t => t.id !== "blank" && inChip(t.id, chip()) && (!q().trim() || `${t.name} ${t.what}`.toLowerCase().includes(q().trim().toLowerCase())));
  const groups = () => chip() !== "All" ? [[chip(), shown()] as [string, Example[]]].filter(g => g[1].length) : [...FOLDERS.map(f => f[0]), "More"].map(f => [f, shown().filter(t => folderOf(t.id) === f)] as [string, Example[]]).filter(g => g[1].length);
  const chips = () => ["All", ...FOLDERS.map(f => f[0]).filter(f => (ex() ?? []).some(t => inChip(t.id, f)))];
  const openEx = (id: string) => C.newModel(id, EX_VIEW[id] ? () => setView(EX_VIEW[id]) : undefined);
  return (
    <div class="home">
      <div>
        <h1>Good {new Date().getHours() < 12 ? "morning" : new Date().getHours() < 18 ? "afternoon" : "evening"}</h1>
        <h2 class="cap">New</h2>
        <div class="newgrid">
          <For each={NEW}>{([g, cards]) => <div class="ngrp" data-group={g} style={{ flex: `${cards.length} 1 ${cards.length * 118}px` }}>
            <h3 class="ncap">{g}</h3>
            <div class="tiles new" style={{ "grid-template-columns": `repeat(${cards.length}, minmax(0, 1fr))` }}>
              <For each={cards}>{c => <button class="tile" classList={{ planned: !c.go }} data-new={c.k} disabled={!c.go} title={c.go ? c.l : `${c.l}: planned (File › Roadmap)`} onClick={() => c.go?.()}><div class="pic">{c.pic()}<Show when={!c.go}><small>Planned</small></Show></div><b>{c.l}</b><span>{c.w}</span></button>}</For>
            </div>
          </div>}</For>
        </div>
        <div class="exhead"><h2 class="cap">Examples</h2><span class="muted small">{(ex() ?? []).filter(t => t.id !== "blank").length} ready-made models</span><input class="exsearch" placeholder="Search the examples: loop, turbine, buried, vessel, thermowell…" value={q()} onInput={e => setQ(e.currentTarget.value)} aria-label="Search the examples" /></div>
        <div class="chips"><For each={chips()}>{c => <button classList={{ on: chip() === c }} data-chip={c} onClick={() => setChip(c)}>{c}</button>}</For></div>
        <For each={groups()} fallback={<p class="muted">No example matches “{q()}”{chip() !== "All" ? ` in ${chip()}` : ""}.</p>}>{([f, list]) => <>
          <h3 class="folder"><svg class="ic"><use href="#i-open" /></svg>{f} <span class="muted">· {list.length}</span></h3>
          <div class="tiles"><For each={list}>{t => <button class="tile" data-ex={t.id} onClick={() => openEx(t.id)}><div class="pic"><ExampleArt id={t.id} /></div><b>{t.name}</b><span>{t.what}</span></button>}</For></div>
        </>}</For>
        <button class="wide" onClick={() => setBackstage("roadmap")}><svg class="ic"><use href="#i-list" /></svg><b>Roadmap</b><span class="muted">Everything Datum Pipe will do, and when</span></button>
        <h2>Recent</h2>
        <table class="recent"><tbody>
          <For each={recent() ?? []} fallback={<tr><td class="muted">Models you open or save appear here.</td></tr>}>{r => <tr class="f" onClick={() => C.openPath(r.path)}><td><b>{r.name}</b><div class="p">{r.path}</div></td><td class="p">{r.modified}</td></tr>}</For>
        </tbody></table>
      </div>
      <UpdateCard />
    </div>
  );
};

const UpdateCard = () => {
  const [pct, setPct] = createSignal<number | null>(null);
  const [ver] = createResource(() => call<string>("version"));
  onMount(() => { listen("update-progress", (p: number) => setPct(p)); if (!update()) checkUpdate(true); });
  const install = async () => { const u = update(); if (!u?.url) return; setPct(0); await call("install_update", { url: u.url, sums: u.sums }); setPct(null); };
  return (
    <div class="card">
      <div class="brand"><img src="logo.svg" alt="" /><div><b>Datum Pipe</b><span class="muted">Version {ver()}{opts().beta ? " · beta channel" : ""}</span></div></div>
      <Show when={update()} fallback={<><span class="pill">{checking() ? "Checking for updates…" : "Not checked yet"}</span><button class="btn wide" disabled={checking()} onClick={() => checkUpdate(false)}>{checking() ? <><i class="spin" /> Checking…</> : "Check for updates"}</button><GitHubLinks /></>}>{u => <>
        <Show when={u().available} fallback={<span class="pill ok">You have the latest version</span>}><span class="pill warn">Version {u().latest}{u().beta ? " (beta)" : ""} is ready</span></Show>
        <Show when={u().available && u().url}><button class="btn pri wide" disabled={pct() !== null} onClick={install}>{pct() === null ? `Update now (${Math.round(u().size / 1048576)} MB)` : `Downloading… ${pct()}%`}</button></Show>
        <Show when={pct() !== null}><div class="prog"><i style={{ width: `${pct()}%` }} /></div></Show>
        <button class="btn wide" disabled={checking()} onClick={() => checkUpdate(false)}>{checking() ? <><i class="spin" /> Checking…</> : "Check again"}</button>
        <Show when={checkedAt() && !checking()}><span class="muted small">Checked at {checkedAt()}</span></Show>
        <GitHubLinks />
        <Show when={u().available && u().notes}><div class="notes"><h4>What's new in {u().latest}</h4><div innerHTML={md(u().notes)} /></div></Show>
      </>}</Show>
      <Show when={!update()?.available && __NOTES__.body}><div class="notes" data-notes="this"><h4>What's new in {__NOTES__.version}</h4><div innerHTML={md(__NOTES__.body)} /></div></Show>
    </div>
  );
};

const Export = () => (
  <div><h1>Export</h1>
    <div class="tiles">
      <button class="tile" onClick={() => setBackstage("print")}><div class="pic"><svg class="ic"><use href="#i-print" /></svg></div><b>Print or save as PDF</b><span>The stress report with its title block, input echo, results and the isometric.</span></button>
      <button class="tile" onClick={() => C.view("iso")}><div class="pic"><svg class="ic"><use href="#i-iso" /></svg></div><b>Isometric as SVG</b><span>The isometric drawing as a vector file: open the Isometric view and use Save as SVG.</span></button>
      <button class="tile" onClick={C.importPcf}><div class="pic"><svg class="ic"><use href="#i-import" /></svg></div><b>Import a piping component file</b><span>A plain-text .pcf file from a design tool, as a new model: pipes, bends, tees, reducers, valves, flanges and supports.</span></button>
      <button class="tile" data-k="compare" onClick={C.compareWith}><div class="pic"><svg class="ic"><use href="#i-list" /></svg></div><b>Compare with another model</b><span>This model beside another .dpipe file: the inputs that differ, and how the support and nozzle loads, stresses and movements change.</span></button>
      <button class="tile" onClick={C.exportPcf}><div class="pic"><svg class="ic"><use href="#i-export" /></svg></div><b>Export a piping component file</b><span>The model's geometry as a plain-text .pcf file for design tools: pipes, bends, tees, reducers, valves, flanges and supports.</span></button>
    </div>
  </div>
);

const Opt = (p: { l: string; hint?: string; children: JSX.Element }) => <div class="opt"><div><b>{p.l}</b>{p.hint && <small>{p.hint}</small>}</div><div class="ctl">{p.children}</div></div>;
const Sec = (p: { t: string; about: string; children: JSX.Element }) => <section class="osec"><h3>{p.t}</h3><p class="muted">{p.about}</p>{p.children}</section>;

const OptionsPage = () => {
  const [o, setO] = createSignal<Options>({ ...opts() });
  const save = async () => { const r = await call<Out>("set_options", { opts: o() }); if (r) { setOpts(o()); setOut(r); toast("Options saved.", true); } };
  const put = <K extends keyof Options>(k: K, v: Options[K]) => setO({ ...o(), [k]: v });
  return (
    <div class="options"><h1>Options</h1>
      <p class="muted">Settings for Datum Pipe on this computer. Defaults for new models apply when a model is created; the settings of an open model (installed temperature, cycles, allowables) are in the Inspector when nothing is selected.</p>
      <Sec t="General" about="How the window looks.">
        <Opt l="Theme" hint="Auto follows the Windows light or dark setting."><Pick value={o().theme || "auto"} set={v => { put("theme", v); setThemeRaw(v); applyTheme(); }} options={[["auto", "Auto (follow Windows)"], ["light", "Light"], ["dark", "Dark"]]} /></Opt>
        <Opt l="3D view" hint="Node numbers in the 3D view, and the deformed shape's scale (0 picks one that shows the movement clearly)."><span class="inline"><Check label="Node numbers" value={o().labels} set={v => put("labels", v)} /> Deformation × <input type="number" min="0" style={{ width: "70px" }} value={o().deform} onChange={e => put("deform", Math.max(0, +e.currentTarget.value))} /></span></Opt>
        <Opt l="Analysis" hint="Analyze again after every edit, so the results, colours and tables follow what you type. Turn it off for very large models."><Check label="Analyze automatically" value={o().autoAnalyze ?? true} set={v => put("autoAnalyze", v)} /></Opt>
        <Opt l="Stress ratio colours" hint="Blue (low) to red (high), or viridis, which people with colour-blindness read as well as anyone."><Pick value={o().contours} set={v => put("contours", v as any)} options={[["rainbow", "Blue to red"], ["viridis", "Viridis (colour-blind safe)"]]} /></Opt>
      </Sec>
      <Sec t="Start-up and saving" about="What happens when Datum Pipe starts, and how your work is protected.">
        <Opt l="When Datum Pipe starts" hint="Show the File page, or reopen the model you used last."><Pick value={o().openLast ? "last" : "home"} set={v => put("openLast", v === "last")} options={[["home", "Show the File page"], ["last", "Reopen the last model"]]} /></Opt>
        <Opt l="Recovery copy every" hint="A copy is kept while you work, so a crash or power cut loses little. 0 turns it off."><span class="inline"><input type="number" min="0" style={{ width: "70px" }} value={o().autosave} onChange={e => put("autosave", +e.currentTarget.value)} /> minutes</span></Opt>
      </Sec>
      <Sec t="New models" about="Defaults given to every new model. Each model keeps its own settings afterwards.">
        <Opt l="Units" hint="How values are shown and typed. Files always keep SI units."><Pick value={o().units} set={v => put("units", v as any)} options={[["SI", "SI: mm, N, N·m, MPa, bar, °C"], ["US", "US: ft, in, lbf, lbf·ft, psi, °F"]]} /></Opt>
      </Sec>
      <Sec t="Printing" about="Defaults for File › Print.">
        <Opt l="Paper" hint="Default paper for printouts."><span class="inline"><Pick value={o().paper || "A4"} set={v => put("paper", v)} options={PAPERS.map(p => p[0])} /><Pick value={o().landscape ? "1" : "0"} set={v => put("landscape", v === "1")} options={[["0", "Portrait"], ["1", "Landscape"]]} /></span></Opt>
        <Opt l="Company" hint="Shown in the header of printouts."><Text value={o().company} set={v => put("company", v)} /></Opt>
      </Sec>
      <Sec t="Updates" about="Datum Pipe checks GitHub for new versions when it starts. Updates install from File › Updates.">
        <Opt l="Beta versions" hint="Get new features early. They may have bugs."><Check label="Get beta versions" value={o().beta} set={v => put("beta", v)} /></Opt>
      </Sec>
      <p class="osave"><button class="btn pri" onClick={save}>Save options</button><span class="muted">Datum Pipe keeps everything on this computer. Its only connection is the update check to GitHub.</span></p>
    </div>
  );
};

export const Backstage = () => (
  <div class="bs">
    <aside>
      <button class="back" onClick={() => out() && setBackstage(null)} title="Back">←</button>
      <For each={[["home", "home", "Home"], ["new", "new", "New"], ["open", "open", "Open"], ["save", "save", "Save"], ["saveas", "save", "Save As"], ["export", "export", "Export"], ["print", "print", "Print"], ["roadmap", "list", "Roadmap"]]}>{([k, i, l]) =>
        <button classList={{ on: backstage() === k }} onClick={() => {
          if (k === "open") C.open(); else if (k === "save") C.save(); else if (k === "saveas") C.save(true);
          else setBackstage(k === "new" ? "home" : k);
        }}><Icon n={i} size={22} />{l}</button>}</For>
      <span class="grow" />
      <button classList={{ on: backstage() === "options" }} onClick={() => setBackstage("options")}><Icon n="opts" size={22} />Options</button>
      <button classList={{ on: backstage() === "about" }} onClick={() => setBackstage("about")}><Icon n="upd" size={22} />Updates</button>
    </aside>
    <section class="bsmain">
      <Show when={backstage() === "home"}><Home /></Show>
      <Show when={backstage() === "export"}><Export /></Show>
      <Show when={backstage() === "options"}><OptionsPage /></Show>
      <Show when={backstage() === "print"}><PrintPage /></Show>
      <Show when={backstage() === "roadmap"}><RoadmapPage /></Show>
      <Show when={backstage() === "about"}><div class="about"><h1>Updates</h1><UpdateCard /><p><button class="btn" onClick={() => D.shortcuts()}>Keyboard shortcuts</button></p></div></Show>
    </section>
  </div>
);
