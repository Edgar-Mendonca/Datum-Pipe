// The element table: the piping as rows (From, To, DX, DY, DZ, pipe, material, line conditions,
// component). Typing in the last row adds an element that starts at the node above; every cell
// sends one edit to the engine. The selected row follows the 3D view and the other way round.
import { For, Index, Show, createSignal, createMemo, createEffect, on } from "solid-js";
import { Element, Comp, Model, JointKind, num, parseNum } from "./api";
import { model, act, sel, setSel, toast, ptab, commitField, onLoadHook } from "./store";
import { PanelTabs, Messages, SolverLog, NodesTable, SupportsTable, LoadsTable, Graphs, pasteDialog } from "./console";
import { toU, fromU, unit, parseQ } from "./units";
import { Help } from "./help";
import { In } from "./props";

/** The component choices in the table, as "kind" or "kind:variant". */
export const COMPS: [string, string][] = [
  ["pipe", "Pipe"], ["bend:long", "Bend, long radius (1.5D)"], ["bend:short", "Bend, short radius (1D)"], ["bend:custom", "Bend, own radius"],
  ["tee:welding", "Welding tee at end"], ["tee:fabricated", "Fabricated tee at end"], ["tee:reinforced", "Reinforced tee at end"],
  ["reducer", "Reducer"], ["rigid:valve", "Valve"], ["rigid:flange", "Flange pair, weld neck"], ["rigid:slipon", "Flange pair, slip-on"], ["rigid:rigid", "Rigid part"], ["bellows", "Expansion joint"],
  ["bellows:hinged", "Hinged joint"], ["bellows:gimbal", "Gimbal joint"], ["bellows:slip", "Slip joint"],
];
export const compKey = (c: Comp) => c.kind === "bend" ? `bend:${c.bend}` : c.kind === "tee" ? `tee:${c.tee}` : c.kind === "rigid" ? `rigid:${c.rigid}` : c.kind === "bellows" && c.joint && c.joint !== "bellows" ? `bellows:${c.joint}` : c.kind;
export const compName = (c: Comp) => COMPS.find(x => x[0] === compKey(c))?.[1] ?? "Pipe";

/** A component from a table choice, keeping the values it already had. */
export const compFrom = (key: string, e: Element, m: Model): Comp => {
  const [k, v] = key.split(":");
  const old = e.comp as any;
  if (k === "bend") return { kind: "bend", bend: v as any, r: old.kind === "bend" && old.r > 0 ? old.r : 1.5 * (m.pipes.find(p => p.id === e.pipe)?.od ?? 0.17) };
  if (k === "tee") return { kind: "tee", tee: v as any, pad: old.kind === "tee" ? old.pad : (m.pipes.find(p => p.id === e.pipe)?.wall ?? 0.007) };
  if (k === "reducer") { const p = m.pipes.find(p => p.id === e.pipe); const smaller = m.pipes.filter(q => p && q.od < p.od).sort((a, b) => b.od - a.od)[0]; return { kind: "reducer", to: old.kind === "reducer" ? old.to : (smaller ?? p ?? m.pipes[0]).id }; }
  if (k === "rigid") return { kind: "rigid", rigid: v as any, mass: old.kind === "rigid" ? old.mass : 0 };
  // Example rates of a 6" single bellows: the person enters the maker's.
  // 0.7.16: hinged and gimbal joints turn at their middle by the angular rate and carry the
  // pressure thrust; a slip joint slides freely (axial rate 0) against its packing's friction.
  if (k === "bellows") {
    const joint = (v ?? "bellows") as JointKind;
    if (old.kind === "bellows" && (old.joint ?? "bellows") === joint) return old;
    if (joint === "slip") return { kind: "bellows", axial: 0, lateral: 0, angular: 0, torsion: 0, area: 0, tied: false, mass: 40, joint, pin: [0, 0, 0], friction: 5000 };
    if (joint !== "bellows") return { kind: "bellows", axial: 0, lateral: 0, angular: 3e4, torsion: 0, area: 0, tied: false, mass: 40, joint, pin: [0, 0, 0], friction: 0 };
    return { kind: "bellows", axial: 2e5, lateral: 1e6, angular: 3e4, torsion: 0, area: 0, tied: false, mass: 25, joint, pin: [0, 0, 0], friction: 0 };
  }
  return { kind: "pipe" };
};

const put = (e: Element, x: Partial<Element>) => act({ Set: { item: { Element: { ...e, ...x } } } });
/** A cell's edit; refused, the cell shows the model's value again (0.7.20: it kept the typed one). */
const putC = (el: HTMLInputElement, e: Element, x: Partial<Element>, shown: () => string) => {
  const typed = el.value;
  put(e, x).then(o => { if (!o && el.value === typed) el.value = shown(); });
};
const len = (d: number[]) => Math.hypot(d[0], d[1], d[2]);
const shownC = (v: number) => num(toU("coord", v), 6).replace("−", "-");

/** Moves the focus to the same column of the row above or below. */
const move = (el: HTMLElement, by: number) => {
  const td = el.closest("td"), tr = el.closest("tr"); if (!td || !tr) return;
  const col = [...tr.children].indexOf(td), rows = [...tr.parentElement!.children];
  const next = rows[rows.indexOf(tr) + by]?.children[col]?.querySelector("input,select") as HTMLElement | null;
  next?.focus(); if (next instanceof HTMLInputElement) next.select();
};
const keys = (e: KeyboardEvent) => {
  const t = e.currentTarget as HTMLElement;
  if (e.key === "Enter" && !e.ctrlKey) { e.preventDefault(); (t as HTMLInputElement).blur?.(); setTimeout(() => move(t, e.shiftKey ? -1 : 1)); }
  else if (e.key === "ArrowDown" && t instanceof HTMLInputElement) { e.preventDefault(); move(t, 1); }
  else if (e.key === "ArrowUp" && t instanceof HTMLInputElement) { e.preventDefault(); move(t, -1); }
};

/** In the new row, Enter adds the element and stays there for the next one. */
const newKeys = (e: KeyboardEvent) => {
  const t = e.currentTarget as HTMLInputElement;
  if (e.key === "Enter") { e.preventDefault(); t.blur(); setTimeout(() => { t.focus(); t.closest(".escroll")?.scrollTo({ top: 1e6 }); }, 60); }
  else if (e.key === "ArrowUp") { e.preventDefault(); move(t, -1); }
};

export const [tableH, setTableH] = createSignal(230);

/** The node the new row starts from, when typed (0.7.20: it outlived undo and the next model
 *  opened, and new elements went on from a node no longer there). */
const [newFrom, setNewFrom] = createSignal<number | null>(null);
onLoadHook(() => setNewFrom(null));

/** Rows are 24 px with a 1 px line. Only the rows in view (and WINDOW_PAD more each side) are drawn,
 *  so a table of thousands of elements opens and redraws as fast as a short one. */
const ROW_H = 25;
const WINDOW_PAD = 15;

export const ElementTable = () => {
  const m = () => model()!;
  const step = () => m().settings.step || 10;
  const last = () => m().elements[m().elements.length - 1];
  const from = () => newFrom() ?? last()?.to ?? 10;
  const nextNum = (f: number) => { const used = new Set(m().nodes.map(n => n.num)); let n = Math.ceil((f + 1) / step()) * step(); while (used.has(n)) n += step(); return n; };
  const rowOn = (e: Element) => { const s = sel(); return !!s && ((s.kind === "element" && s.id === e.id) || (s.kind === "node" && (e.from === s.id || e.to === s.id))); };
  const add = async (axis: number, v: number) => {
    if (!v) return;
    const d: [number, number, number] = [0, 0, 0]; d[axis] = fromU("coord", v);
    const base = m().elements.find(e => e.to === from()) ?? last();
    const el = { id: 0, from: from(), to: nextNum(from()), d, pipe: base?.pipe ?? m().pipes[0].id, material: base?.material ?? m().materials[0].id, cond: base?.cond ?? m().conds[0].id, comp: { kind: "pipe" }, extra: 0 };
    const o = await act({ Add: { item: { Element: el }, after: null } });
    if (o?.created.length) { setNewFrom(null); setSel({ kind: "element", id: o.created[0] }); }
  };
  createEffect(on(model, mm => { const f = newFrom(); if (f !== null && mm && !mm.nodes.some(n => n.num === f)) setNewFrom(null); }, { defer: true }));
  const total = createMemo(() => m().elements.reduce((s, e) => s + len(e.d), 0));
  // The rows in view.
  const [top, setTop] = createSignal(0);
  let scroller: HTMLDivElement | undefined, typed: HTMLElement | null = null;
  const n = () => m().elements.length;
  const first = () => Math.max(0, Math.floor(top() / ROW_H) - WINDOW_PAD);
  const last_ = () => Math.min(n(), Math.ceil((top() + tableH()) / ROW_H) + WINDOW_PAD);
  const shown = createMemo(() => m().elements.slice(first(), last_()));
  // A row selected elsewhere (the 3D view, a results table) is scrolled into view.
  createEffect(on(sel, s => {
    if (!s || s.kind !== "element" || !scroller) return;
    const i = m().elements.findIndex(e => e.id === s.id);
    if (i < 0) return;
    const y = i * ROW_H, h = scroller.clientHeight - 2 * ROW_H;
    if (y < scroller.scrollTop || y > scroller.scrollTop + h) scroller.scrollTop = Math.max(0, y - h / 2);
  }, { defer: true }));
  let drag = 0;
  const resize = (e: PointerEvent) => {
    const y0 = e.clientY, h0 = tableH(); drag = 1;
    const mv = (ev: PointerEvent) => setTableH(Math.max(90, Math.min(innerHeight - 260, h0 - (ev.clientY - y0))));
    const up = () => { drag = 0; removeEventListener("pointermove", mv); removeEventListener("pointerup", up); };
    addEventListener("pointermove", mv); addEventListener("pointerup", up);
  };
  return (
    <section class="etable" style={{ height: `${tableH()}px` }}>
      <div class="ehandle" onPointerDown={resize} title="Drag to resize" />
      <header><PanelTabs /><Help k="table" /><Show when={ptab() === "elements"}><span class="muted">{m().elements.length} elements · {m().nodes.length} nodes · {num(toU("coord", total()), 5)} {unit("coord")} of pipe</span><span class="grow" />
        <span class="muted small">Lengths in {unit("coord")} · Y is up</span><button class="btn sm" onClick={pasteDialog} title="Add elements from rows copied in a spreadsheet">Paste from Excel</button></Show></header>
      <Show when={ptab() === "nodes"}><NodesTable /></Show>
      <Show when={ptab() === "supports"}><SupportsTable /></Show>
      <Show when={ptab() === "loads"}><LoadsTable /></Show>
      <Show when={ptab() === "graphs"}><Graphs /></Show>
      <Show when={ptab() === "messages"}><Messages /></Show>
      <Show when={ptab() === "log"}><SolverLog /></Show>
      <Show when={ptab() === "elements"}>
      {/* 0.7.20: a cell typed in is sent before a scroll redraws its row for another element (the rows
          in view are reused); the typed text was lost. */}
      <div class="escroll" ref={scroller} onInput={e => { typed = e.target as HTMLElement; }} onFocusIn={e => { if (e.target !== typed) typed = null; }}
        onScroll={e => { const a = document.activeElement; if (typed && a === typed && !a.closest(".newrow")) (a as HTMLInputElement).blur(); typed = null; setTop(e.currentTarget.scrollTop); }}>
        <table class="egrid">
          <thead><tr><th class="rn">#</th><th>From</th><th>To</th><th>DX</th><th>DY</th><th>DZ</th><th>Length</th><th>Pipe</th><th>Material</th><th>Conditions</th><th>Component</th></tr></thead>
          <tbody>
            <Show when={first() > 0}><tr class="spacer" style={{ height: `${first() * ROW_H}px` }}><td colSpan={11} /></tr></Show>
            <Index each={shown()}>{(e, i) => (
              <tr classList={{ on: rowOn(e()) }} onPointerDown={ev => { if (drag) return; if (!ev.currentTarget.contains(document.activeElement)) commitField(); setSel({ kind: "element", id: e().id }); }}>
                <td class="rn">{first() + i + 1}</td>
                <td><In class="mono n" value={e().from} onKeyDown={keys} onChange={ev => { const v = parseNum(ev.currentTarget.value); if (v === null || v < 1 || v % 1) { ev.currentTarget.value = String(e().from); return toast("Node numbers are whole numbers from 1."); } putC(ev.currentTarget, e(), { from: v }, () => String(e().from)); }} /></td>
                <td><In class="mono n" value={e().to} onKeyDown={keys} onChange={ev => { const v = parseNum(ev.currentTarget.value); if (v === null || v < 1 || v % 1) { ev.currentTarget.value = String(e().to); return toast("Node numbers are whole numbers from 1."); } putC(ev.currentTarget, e(), { to: v }, () => String(e().to)); }} /></td>
                <For each={[0, 1, 2]}>{k => <td><In class="mono" value={e().d[k] ? shownC(e().d[k]) : ""} placeholder="0" onKeyDown={keys}
                  onChange={ev => { const t = ev.currentTarget.value.trim(); const q = t === "" ? 0 : parseQ(t, "coord"); if (typeof q === "string") toast(q); const v = typeof q === "string" ? null : q; if (v === null) { ev.currentTarget.value = e().d[k] ? shownC(e().d[k]) : ""; return; } const d = [...e().d] as [number, number, number]; d[k] = fromU("coord", v); putC(ev.currentTarget, e(), { d }, () => e().d[k] ? shownC(e().d[k]) : ""); }} /></td>}</For>
                <td class="r mono muted">{num(toU("coord", len(e().d)), 5)}</td>
                <td><select onKeyDown={keys} onChange={ev => put(e(), { pipe: +ev.currentTarget.value })}><For each={m().pipes}>{p => <option value={p.id} selected={p.id === e().pipe}>{p.name}</option>}</For></select></td>
                <td><select onKeyDown={keys} onChange={ev => put(e(), { material: +ev.currentTarget.value })}><For each={m().materials}>{p => <option value={p.id} selected={p.id === e().material}>{p.name}</option>}</For></select></td>
                <td><select onKeyDown={keys} onChange={ev => put(e(), { cond: +ev.currentTarget.value })}><For each={m().conds}>{p => <option value={p.id} selected={p.id === e().cond}>{p.name}</option>}</For></select></td>
                <td><select onKeyDown={keys} onChange={ev => put(e(), { comp: compFrom(ev.currentTarget.value, e(), m()) })}><For each={COMPS}>{c => <option value={c[0]} selected={c[0] === compKey(e().comp)}>{c[1]}</option>}</For></select></td>
              </tr>
            )}</Index>
            <Show when={last_() < n()}><tr class="spacer" style={{ height: `${(n() - last_()) * ROW_H}px` }}><td colSpan={11} /></tr></Show>
            <tr class="newrow">
              <td class="rn">+</td>
              <td><input class="mono n" value={from()} title="The new element starts here" onKeyDown={keys} onChange={ev => { const v = parseNum(ev.currentTarget.value); setNewFrom(v && v >= 1 && v % 1 === 0 ? v : null); }} /></td>
              <td class="mono muted">{nextNum(from())}</td>
              <For each={[0, 1, 2]}>{k => <td><input class="mono" placeholder={["DX", "DY", "DZ"][k]} onKeyDown={newKeys} onChange={ev => { const q = parseQ(ev.currentTarget.value, "coord"); ev.currentTarget.value = ""; if (typeof q === "string") return toast(q); if (q) add(k, q); }} /></td>}</For>
              <td colSpan={5} class="muted small">Type a length in DX, DY or DZ to add an element from node {from()}.</td>
            </tr>
          </tbody>
        </table>
        <Show when={!m().elements.length}><div class="etip"><b>Start here.</b> Type the first element's length in DX (east), DY (up) or DZ (south) in the row above. Node 10 is at the origin.</div></Show>
      </div>
      </Show>
    </section>
  );
};
