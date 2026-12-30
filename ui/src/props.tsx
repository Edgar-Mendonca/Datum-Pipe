// The property managers: pipes (sizes, allowances, insulation, contents), materials (tables
// against temperature and allowables, with sources), line conditions (T1–T3, P1–P3, hydrotest)
// and the load cases. Each edit goes to the engine as one operation.
import { For, Index, Show, createSignal, createResource, createMemo, createRenderEffect, untrack, JSX } from "solid-js";
import { Pipe, Material, Cond, LoadCase, Library, Recipe, ComboRule, Model, Fill, N_OPE, HYDRO_P, opeCases, Check, SpringSize, Equipment, EquipKind, FlangeSpec, Relief, Soil, Jacket, SAND, V3, num, parseNum } from "./api";
import { openDialog, act, call, model, toast, settled } from "./store";
import { C } from "./cmds";
import { Dialog, Icon } from "./ui";
import { Q, toU, fromU, unit, parseQ } from "./units";

let lib: Promise<Library | undefined> | null = null;
export const library = () => (lib ??= call<Library>("library"));

/** 0.7.20: once the edit is answered the field shows the model's value again, so an edit the
 *  engine (or a check here) refused no longer stays typed in. Text typed since is left alone. */
export const reshow = (el: HTMLInputElement | HTMLTextAreaElement, r: unknown, shown: () => string | number) => {
  const typed = el.value;
  const put = () => { if (el.value !== typed) return; try { el.value = String(shown()); } catch { /* the item is gone */ } };
  if (r === false) return put();
  Promise.resolve(r).then(settled).then(put);
};
export const numIn = (f: (v: number) => unknown, shown: () => string | number) => (e: Event & { currentTarget: HTMLInputElement }) => {
  const el = e.currentTarget, v = parseNum(el.value);
  if (v === null) { el.value = String(shown()); return; }
  reshow(el, f(v), shown);
};
/** A field in display units that also takes a value with its unit ("20 ft", "150 mm"). */
export const numInQ = (q: Q, f: (v: number) => unknown, shown: () => string | number) => (e: Event & { currentTarget: HTMLInputElement }) => {
  const el = e.currentTarget, v = parseQ(el.value, q);
  if (typeof v === "string") { toast(v); el.value = String(shown()); return; }
  reshow(el, f(v), shown);
};
/** An object that always reads the current item (0.7.20): a form drawn once for an item follows
 *  the model's new copies of it, so its inputs (and the focus) are kept across edits. */
export const live = <X extends object>(get: () => X | undefined): X => new Proxy({} as X, {
  get: (_, k) => (get() as any)?.[k],
  has: (_, k) => k in (get() ?? {}),
  ownKeys: () => Reflect.ownKeys(get() ?? {}),
  getOwnPropertyDescriptor: (_, k) => { const d = Reflect.getOwnPropertyDescriptor(get() ?? {}, k); return d && { ...d, configurable: true }; },
});
const show = (q: Q, v: number) => num(toU(q, v), 6).replace("−", "-");

/** An input that shows `value`. 0.7.20: the field being typed in is written only when its value
 *  changes (written on every edit of the model, it lost its text when the edit before it was
 *  answered); any other field always shows the value. */
export const In = (p: { value: string | number; onChange: (e: Event & { currentTarget: HTMLInputElement }) => void; class?: string; title?: string; id?: string; style?: JSX.CSSProperties; placeholder?: string; onKeyDown?: (e: KeyboardEvent) => void }) => {
  let last: string | undefined;
  const el = <input class={p.class} id={p.id} title={p.title} style={p.style} placeholder={p.placeholder} onChange={e => p.onChange(e)} onKeyDown={e => p.onKeyDown?.(e)} /> as HTMLInputElement;
  createRenderEffect(() => { const v = String(p.value); if (v !== last || (document.activeElement !== el && el.value !== v)) el.value = v; last = v; });
  return el;
};
/** A number field shown in display units and stored in SI. */
export const F = (p: { l: string; q: Q; v: number; set: (v: number) => unknown; hint?: string }) => (
  <div class="iprow"><label>{p.l}<span class="unit">{unit(p.q)}</span></label>
    <In class="mono" value={show(p.q, p.v)} onChange={numInQ(p.q, v => p.set(fromU(p.q, v)), () => show(p.q, p.v))} />
    {p.hint && <span class="hint">{p.hint}</span>}</div>
);
export const T = (p: { l: string; v: string; set: (v: string) => unknown }) => (
  <div class="iprow"><label>{p.l}</label><In value={p.v} onChange={e => reshow(e.currentTarget, p.set(e.currentTarget.value), () => p.v)} /></div>
);

/** A list on the left and a form on the right, with add and delete. */
const Manager = <X extends { id: number; name: string }>(p: { list: () => X[]; cur: () => number; setCur: (id: number) => void; add: () => void; del: () => void; extra?: JSX.Element; children: (x: X) => JSX.Element; used: (id: number) => number }) => {
  const shownId = createMemo(() => p.list().some(x => x.id === p.cur()) ? p.cur() : undefined);
  return <div class="mgr">
    <div class="mlist"><For each={p.list()}>{x => <button classList={{ on: x.id === p.cur() }} onClick={() => p.setCur(x.id)}>{x.name}<small class="muted"> · {p.used(x.id)}</small></button>}</For>
      <p class="ibtns"><button class="btn sm" onClick={p.add}>Add a copy</button><button class="btn sm" onClick={p.del} disabled={p.list().length < 2 || p.used(p.cur()) > 0} title="Only what no element uses can be deleted">Delete</button></p>
      {p.extra}</div>
    {/* 0.7.20: drawn once for each item (keyed by its id), reading the item's current values: drawn
        again on every edit, it lost the focus after each one ("9.53" saved 9). */}
    <Show when={shownId()} keyed>{id => <div class="form">{untrack(() => p.children(live(() => p.list().find(x => x.id === id))))}</div>}</Show>
  </div>;
};

const usedBy = (k: "pipe" | "material" | "cond") => (id: number) => (model()?.elements ?? []).filter(e => e[k] === id).length;

export const pipes = (focus?: number) => openDialog(() => {
  const list = () => model()?.pipes ?? [];
  const [cur, setCur] = createSignal(focus ?? list()[0]?.id ?? 0);
  const [L] = createResource(library);
  const put = (x: Partial<Pipe>) => { const p = list().find(y => y.id === cur()); return p ? act({ Set: { item: { Pipe: { ...p, ...x } } } }) : false; };
  const add = async () => { const p = list().find(y => y.id === cur()) ?? list()[0]; const o = await act({ Add: { item: { Pipe: { ...p, id: 0, name: `${p.name} (copy)` } }, after: null } }); if (o?.created.length) setCur(o.created[0]); };
  // A metric size (0.7.12) is "DN100": its own outside diameter, its inch size's schedules, or your
  // own wall ("DN 100 × 6.3"); an inch size as before.
  const dnOf = (nps: string) => /^DN\s*\d+$/i.test(nps) ? L()?.dn?.find(z => z.dn === +nps.replace(/\D/g, "")) : undefined;
  const schedulesOf = (nps: string) => dnOf(nps)?.schedules ?? L()?.sizes.find(s => s.nps === nps)?.schedules ?? [];
  const dnName = (dn: number, sched: string, wall: number) => sched ? `DN ${dn} Sch ${sched}` : `DN ${dn} × ${num(wall * 1000, 3)}`;
  const pick = (nps: string, sched: string) => {
    const d = dnOf(nps);
    if (d) {
      const w = d.schedules.find(z => z[0] === sched) ?? (sched === "" ? undefined : d.schedules.find(z => z[0] === "STD"));
      const now = list().find(y => y.id === cur()), wall = w ? w[1] : now?.wall ?? d.schedules[0][1];
      return put({ nps: `DN${d.dn}`, sched: w ? w[0] : "", od: d.od, wall, name: dnName(d.dn, w ? w[0] : "", wall) });
    }
    const s = L()?.sizes.find(z => z.nps === nps); const w = s?.schedules.find(z => z[0] === sched) ?? s?.schedules.find(z => z[0] === "STD"); if (s && w) put({ nps, sched: w[0], od: s.od, wall: w[1], name: `${nps}" Sch ${w[0]}` });
  };
  return (
    <Dialog title="Pipes" wide help="pipes">
      <Manager list={list} cur={cur} setCur={setCur} add={add} del={() => act({ Delete: { ids: [cur()] } }).then(o => o && setCur(list()[0]?.id ?? 0))} used={usedBy("pipe")}
        extra={<p class="muted small">{L()?.source}. {L()?.dn_source}.</p>}>{p => <>
        <T l="Name" v={p.name} set={name => put({ name })} />
        <div class="iprow"><label>Nominal size and schedule</label><span class="inline">
          <select class="psize" onChange={e => pick(e.currentTarget.value, p.sched || "STD")}><option value="" selected={!p.nps}>Own size</option>
            <optgroup label="Inch (NPS)"><For each={L()?.sizes ?? []}>{s => <option value={s.nps} selected={s.nps === p.nps}>{s.nps}"</option>}</For></optgroup>
            <optgroup label="Metric (DN)"><For each={L()?.dn ?? []}>{s => <option value={`DN${s.dn}`} selected={`DN${s.dn}` === p.nps.replace(/\s/g, "").toUpperCase()}>DN {s.dn} · {num(toU("len", s.od), 4)}</option>}</For></optgroup></select>
          <select class="psched" disabled={!p.nps} onChange={e => pick(p.nps, e.currentTarget.value)}><Show when={dnOf(p.nps)}><option value="" selected={!p.sched}>Own wall</option></Show><For each={schedulesOf(p.nps)}>{s => <option value={s[0]} selected={s[0] === p.sched}>Sch {s[0]} · {num(toU("len", s[1]), 4)} {unit("len")}</option>}</For></select></span></div>
        <div class="two"><F l="Outside diameter" q="len" v={p.od} set={od => put({ od, nps: "", sched: "" })} /><F l="Nominal wall" q="len" v={p.wall} set={wall => { const d = dnOf(p.nps); return d ? put({ wall, sched: "", name: dnName(d.dn, "", wall) }) : put({ wall, nps: "", sched: "" }); }} /></div>
        <div class="two"><F l="Corrosion allowance" q="len" v={p.corrosion} set={corrosion => put({ corrosion })} />
          <div class="iprow"><label>Mill tolerance<span class="unit">%</span></label><In class="mono" value={num(p.mill * 100, 4)} onChange={numIn(v => put({ mill: v / 100 }), () => num(p.mill * 100, 4))} /></div></div>
        <div class="two"><F l="Insulation thickness" q="len" v={p.ins_t} set={ins_t => put({ ins_t })} /><F l="Insulation density" q="density" v={p.ins_rho} set={ins_rho => put({ ins_rho })} /></div>
        <div class="two"><F l="Cladding thickness" q="len" v={p.clad_t} set={clad_t => put({ clad_t })} /><F l="Cladding density" q="density" v={p.clad_rho} set={clad_rho => put({ clad_rho })} /></div>
        <F l="Contents density" q="density" v={p.fluid_rho} set={fluid_rho => put({ fluid_rho })} hint="0 for gas or an empty line; water is 1000 kg/m³ (62.4 lb/ft³). The hydrotest fills the line with water." />
        {/* 0.8.8: external pressure: stiffeners, ovality and the code's chart factors (the user's). */}
        <h4 class="psub">External pressure <span class="muted small">(vacuum, a jacket on its core)</span></h4>
        <div class="two"><F l="Stiffener spacing (0 = none)" q="coord" v={p.stiffener ?? 0} set={stiffener => put({ stiffener })} hint="Rings or other circumferential stiffeners only: ordinary supports are not stiffeners." />
          <div class="iprow"><label>Initial ovality<span class="unit">%</span></label><In class="mono povality" value={num((p.ovality ?? 0.005) * 100, 4)} onChange={numIn(v => v >= 0 && v < 20 ? put({ ovality: v / 100 }) : toast("The ovality is from 0 to 20 %."), () => num((p.ovality ?? 0.005) * 100, 4))} /><span class="hint">(Dmax − Dmin)/D; 0.5 % is a typical value: check.</span></div></div>
        <div class="two"><div class="iprow"><label>Fabrication factor αf</label><In class="mono" value={p.alpha_f ?? 1} onChange={numIn(v => v > 0 && v <= 1.5 ? put({ alpha_f: v }) : toast("The fabrication factor is above 0 and at most 1.5."), () => p.alpha_f ?? 1)} /></div><span /></div>
        <p class="muted small">The code check of para. 304.1.3 (UG-28(c)) needs the chart factors from your code edition for this pipe: A for its length and Do/t, B for its material and temperature. None given: only the collapse screening is made, and the code check reads not checked.</p>
        <div class="two"><div class="iprow"><label>Chart factor A</label><In class="mono pug-a" value={p.ug28?.a ?? 0} onChange={numIn(v => v >= 0 && v <= 0.1 ? put({ ug28: { ...UG0, ...p.ug28, a: v } }) : toast("A is from 0 to 0.1."), () => p.ug28?.a ?? 0)} /></div>
          <F l="Chart factor B (0 = not given)" q="stress" v={p.ug28?.b ?? 0} set={b => b >= 0 ? put({ ug28: { ...UG0, ...p.ug28, b } }) : toast("B is 0 or more.")} /></div>
        <div class="two"><label class="chk"><input type="checkbox" class="pug-left" checked={!!p.ug28?.left} onChange={e => put({ ug28: { ...UG0, ...p.ug28, left: e.currentTarget.checked } })} />A lies left of the material curve (pa = 2AE/(3 Do/t))</label>
          <F l="E for that branch (0 = the material's)" q="modulus" v={p.ug28?.e ?? 0} set={e => e >= 0 ? put({ ug28: { ...UG0, ...p.ug28, e } }) : toast("E is 0 or more.")} /></div>
        <div class="iprow"><label>Chart and edition</label><input class="msrc pug-src" value={p.ug28?.source ?? ""} placeholder="not stated" onChange={e => put({ ug28: { ...UG0, ...p.ug28, source: e.currentTarget.value.trim() } })} /></div>
        <table class="vmini"><tbody><tr><td>Inside diameter</td><td class="r">{num(toU("len", p.od - 2 * p.wall), 5)} {unit("len")}</td></tr><tr><td>Wall after corrosion and mill tolerance</td><td class="r">{num(toU("len", p.wall * (1 - p.mill) - p.corrosion), 4)} {unit("len")}</td></tr></tbody></table>
      </>}</Manager>
    </Dialog>
  );
});

const UG0 = { a: 0, b: 0, e: 0, left: false, source: "" };

/** A table of [temperature, value] rows (`empty`: it may have none, and starts from that row). */
const TTable = (p: { l: string; q: Q; rows: [number, number][]; set: (r: [number, number][]) => void; scale?: number; empty?: [number, number] }) => {
  const s = p.scale ?? 1;
  return <div class="ttab"><h4>{p.l}</h4>
    <table class="ptbl"><thead><tr><th>{unit("temp")}</th><th>{p.q === "expansion" ? unit("expansion") : unit(p.q)}</th><th /></tr></thead><tbody>
      {/* By row (0.7.20): the rows are new arrays after each edit, and drawn again they lost the focus. */}
      <Index each={p.rows}>{(r, i) => <tr>
        <td><In class="mono" value={num(toU("temp", r()[0]), 5)} onChange={numInQ("temp", v => p.set(p.rows.map((x, k) => k === i ? [fromU("temp", v), x[1]] : x) as [number, number][]), () => num(toU("temp", r()[0]), 5))} /></td>
        <td><In class="mono" value={num(toU(p.q, r()[1]) * s, 5)} onChange={numIn(v => p.set(p.rows.map((x, k) => k === i ? [x[0], fromU(p.q, v / s)] : x) as [number, number][]), () => num(toU(p.q, r()[1]) * s, 5))} /></td>
        <td><button class="x" title="Remove this row" disabled={p.rows.length < (p.empty ? 1 : 2)} onClick={() => p.set(p.rows.filter((_, k) => k !== i))}>×</button></td></tr>}</Index></tbody></table>
    <Show when={!p.rows.length}><p class="muted small">None given.</p></Show>
    <button class="btn sm" onClick={() => { const l = p.rows[p.rows.length - 1]; p.set(l ? [...p.rows, [l[0] + 50, l[1]]] : [p.empty!]); }}>Add a row</button></div>;
};

/** A material property against temperature as a small line chart (0.6.6), from its table. */
const Curve = (p: { l: string; q: Q; rows: [number, number][] }) => {
  const W = 220, H = 90;
  const xs = () => p.rows.map(r => toU("temp", r[0])), ys = () => p.rows.map(r => toU(p.q, r[1]));
  const lo = () => Math.min(...xs()), hi = () => Math.max(...xs()), ylo = () => Math.min(0, ...ys()), yhi = () => Math.max(...ys(), 1e-12);
  const sx = (x: number) => 30 + (W - 36) * (hi() > lo() ? (x - lo()) / (hi() - lo()) : 0.5), sy = (y: number) => 8 + (H - 26) * (1 - (y - ylo()) / (yhi() - ylo() || 1));
  return <Show when={p.rows.length > 1} fallback={<span />}>
    <svg class="mcurve" viewBox={`0 0 ${W} ${H}`} role="img" aria-label={`${p.l} against temperature`}>
      <line x1="30" y1="8" x2="30" y2={H - 18} class="ax" /><line x1="30" y1={H - 18} x2={W - 6} y2={H - 18} class="ax" />
      <polyline points={p.rows.map((_, i) => `${sx(xs()[i])},${sy(ys()[i])}`).join(" ")} class="ln" />
      <text x="4" y="14" class="tk">{p.l}</text><text x="30" y={H - 4} class="tk">{num(lo(), 3)}</text><text x={W - 6} y={H - 4} class="tk e">{num(hi(), 3)} {unit("temp")}</text>
    </svg>
  </Show>;
};

export const materials = (focus?: number) => openDialog(() => {
  const list = () => model()?.materials ?? [];
  const [cur, setCur] = createSignal(focus ?? list()[0]?.id ?? 0);
  const [L] = createResource(library);
  const put = (x: Partial<Material>) => { const p = list().find(y => y.id === cur()); return p ? act({ Set: { item: { Material: { ...p, ...x } } } }) : false; };
  const add = async () => { const p = list().find(y => y.id === cur()) ?? list()[0]; const o = await act({ Add: { item: { Material: { ...p, id: 0, name: `${p.name} (copy)`, source: "Your own values" } }, after: null } }); if (o?.created.length) setCur(o.created[0]); };
  const fromLib = async (id: string) => { const x = L()?.materials.find(y => y.id === id); if (!x) return; const o = await act({ Add: { item: { Material: { id: 0, name: x.name, rho: x.rho, nu: x.nu, e: x.e, alpha: x.alpha, allow: x.allow, quality: 1, weld: 1, y: 0.4, source: x.source, sy: x.yield_t ?? [], sy_source: x.yield_t?.length ? "Typical minimum yield for the material family against temperature: check against your material specification." : "" } }, after: null } }); if (o?.created.length) setCur(o.created[0]); };
  return (
    <Dialog title="Materials" wide help="materials">
      <Manager list={list} cur={cur} setCur={setCur} add={add} del={() => act({ Delete: { ids: [cur()] } }).then(o => o && setCur(list()[0]?.id ?? 0))} used={usedBy("material")}
        extra={<div class="iprow"><label>Add from the library</label><select onChange={e => { fromLib(e.currentTarget.value); e.currentTarget.value = ""; }}><option value="">Choose…</option><For each={L()?.materials ?? []}>{x => <option value={x.id}>{x.name}</option>}</For></select></div>}>{x => <>
        <T l="Name" v={x.name} set={name => put({ name })} />
        <div class="two"><F l="Density" q="density" v={x.rho} set={rho => put({ rho })} /><div class="iprow"><label>Poisson's ratio</label><In class="mono" value={x.nu} onChange={numIn(v => put({ nu: v }), () => x.nu)} /></div></div>
        <div class="three"><TTable l="Modulus E" q="modulus" rows={x.e} set={e => put({ e })} /><TTable l="Mean expansion from 21 °C" q="expansion" rows={x.alpha} set={alpha => put({ alpha })} /><TTable l="Allowable stress S" q="stress" rows={x.allow} set={allow => put({ allow })} /></div>
        <div class="three mcurves"><Curve l="E" q="modulus" rows={x.e} /><Curve l="α" q="expansion" rows={x.alpha} /><Curve l="S" q="stress" rows={x.allow} /></div>
        <p class="warnline"><Icon n="info" /> Allowable stresses are your inputs. The values filled in are typical (the lower of a third of the tensile strength and two thirds of the yield at temperature): check them against your code edition.</p>
        <div class="three"><div class="iprow"><label>Quality factor E</label><In class="mono" value={x.quality} onChange={numIn(v => put({ quality: v }), () => x.quality)} /></div>
          <div class="iprow"><label>Weld strength factor W</label><In class="mono" value={x.weld} onChange={numIn(v => put({ weld: v }), () => x.weld)} /></div>
          <div class="iprow"><label>Coefficient Y</label><In class="mono" value={x.y} onChange={numIn(v => put({ y: v }), () => x.y)} /></div></div>
        <div class="iprow"><label>Source of the allowable stresses</label><input class="msrc" value={x.allow_source ?? ""} placeholder="not stated (typical values)" onChange={e => put({ allow_source: e.currentTarget.value.trim() })} /></div>
        {/* 0.8.8: the yield, for the pressure test's limits and the external pressure collapse. */}
        <div class="two myield"><TTable l="Yield strength Sy" q="stress" rows={x.sy ?? []} set={sy => put({ sy })} empty={[294.15, 240e6]} /><Curve l="Sy" q="stress" rows={x.sy ?? []} /></div>
        <p class="muted small">The yield sets the pressure test's limits and the external pressure collapse; with none, those checks are not made. The values filled in are typical minimums for the family: check them against your material specification.</p>
        <div class="iprow"><label>Source of the yield strengths</label><input class="msrc msysrc" value={x.sy_source ?? ""} placeholder="not stated" onChange={e => put({ sy_source: e.currentTarget.value.trim() })} /></div>
        <div class="iprow"><label>Source</label><textarea rows="3" value={x.source} onChange={e => put({ source: e.currentTarget.value })} /></div>
      </>}</Manager>
    </Dialog>
  );
});

export const conds = (focus?: number) => openDialog(() => {
  const list = () => model()?.conds ?? [];
  const [cur, setCur] = createSignal(focus ?? list()[0]?.id ?? 0);
  const put = (x: Partial<Cond>) => { const p = list().find(y => y.id === cur()); return p ? act({ Set: { item: { Cond: { ...p, ...x } } } }) : false; };
  const add = async () => { const p = list().find(y => y.id === cur()) ?? list()[0]; const o = await act({ Add: { item: { Cond: { ...p, id: 0, name: `${p.name} (copy)` } }, after: null } }); if (o?.created.length) setCur(o.created[0]); };
  return (
    <Dialog title="Line conditions" wide help="conds">
      <Manager list={list} cur={cur} setCur={setCur} add={add} del={() => act({ Delete: { ids: [cur()] } }).then(o => o && setCur(list()[0]?.id ?? 0))} used={usedBy("cond")}
        extra={<p class="muted small">Installed temperature: {num(toU("temp", model()?.settings.ambient ?? 294.15), 4)} {unit("temp")} (in the Inspector with nothing selected).</p>}>{c => <>
        <T l="Name" v={c.name} set={name => put({ name })} />
        <table class="ptbl conds"><thead><tr><th /><th>Temperature ({unit("temp")})</th><th>Pressure ({unit("press")})</th></tr></thead><tbody>
          <For each={opeCases(model())}>{i => <tr><td>Case {i + 1}</td>
            <td><In class="mono" value={num(toU("temp", c.t[i]), 5)} onChange={numInQ("temp", v => put({ t: c.t.map((x, k) => k === i ? fromU("temp", v) : x) as any }), () => num(toU("temp", c.t[i]), 5))} /></td>
            <td><In class="mono" value={num(toU("press", c.p[i]), 5)} onChange={numInQ("press", v => put({ p: c.p.map((x, k) => k === i ? fromU("press", v) : x) as any }), () => num(toU("press", c.p[i]), 5))} /></td></tr>}</For>
          <tr><td>Hydrotest</td><td class="muted">ambient</td><td><In class="mono" value={num(toU("press", c.hydro), 5)} onChange={numInQ("press", v => put({ hydro: fromU("press", v) }), () => num(toU("press", c.hydro), 5))} /></td></tr></tbody></table>
        <p class="ibtns"><Show when={opeCases(model()).length < N_OPE}><button class="btn sm addope" title="Another operating condition (start-up, upset, steam-out…): up to nine" onClick={() => C.settings({ n_ope: opeCases(model()).length + 1 })}>Add an operating case</button></Show></p>
        <p class="muted small">Pressures are gauge. A case whose temperature is the installed temperature and whose pressure is 0 is not used by these elements. Up to nine operating cases: each one used gets its OPE and EXP case; with four or more, the range between the hottest and the coldest is checked too.</p>
      </>}</Manager>
    </Dialog>
  );
});

const KINDS: [string, string][] = [["sus", "Sustained (SUS)"], ["ope", "Operating (OPE)"], ["exp", "Expansion range (EXP)"], ["hyd", "Hydrotest (HYD)"], ["occ", "Occasional (OCC)"]];
/** How a combination puts its cases together (0.7.6). */
export const RULES: [ComboRule, string, string][] = [
  ["algebraic", "Algebraic", "The sum with signs: Σ f R. Balances like any case."],
  ["scalar", "Scalar", "The sizes added: Σ |f R|."],
  ["srss", "SRSS", "The square root of the sum of the squares: √Σ (f R)²."],
  ["max", "Largest in size", "Of the values, the one largest in size, with its sign."],
  ["signmax", "Largest value", "The largest of the values, signs counted."],
  ["signmin", "Smallest value", "The smallest of the values, signs counted."],
];
/** Load patterns of your own (0.8.3): F1–F9, each with a name you give it; 0 is the weight's. */
export const N_PAT = 9;
export const patName = (m: Model | null | undefined, k: number) => k === 0 ? "W" : `F${k}${m?.patterns?.[k - 1]?.trim() ? ` ${m.patterns[k - 1].trim()}` : ""}`;
/** How many patterns the window shows: those named, and any a load or a case uses. */
export const patCount = (m: Model | null | undefined) => Math.min(N_PAT, Math.max(m?.patterns?.length ?? 0, ...(m?.loads ?? []).map(l => l.pattern ?? 0), ...(m?.cases ?? []).flatMap(c => c.recipe.kind === "sum" ? c.recipe.pats ?? [] : [])));
/** A point load's pattern, chosen from the weight's and F1–F9 (with their names). */
export const PatSel = (p: { m: Model | null | undefined; v: number; set: (k: number) => void; title?: string }) =>
  <select class="pat" title={p.title ?? "The load pattern: with the weight in every case, or a pattern of your own that acts only in the load cases that include it"} onChange={e => p.set(+e.currentTarget.value)}>
    <For each={Array.from({ length: N_PAT + 1 }, (_, k) => k)}>{k => <option value={k} selected={k === p.v}>{k === 0 ? "W (with the weight)" : patName(p.m, k)}</option>}</For></select>;
const FILL_TEXT: Record<Fill, string> = { operating: "W", empty: "W (empty)", water: "W (full of water)" };
export const recipeText = (c: LoadCase, all: LoadCase[]) => {
  const r = c.recipe;
  if (r.kind === "range") return `${all.find(x => x.id === r.a)?.name ?? "?"} − ${all.find(x => x.id === r.b)?.name ?? "?"}`;
  if (r.kind === "combo") {
    const nm = (id: number) => all.find(x => x.id === id)?.name ?? "?";
    const term = (p: { case: number; factor: number }, first: boolean) => { const f = Math.abs(p.factor), s = p.factor < 0 ? "−" : first ? "" : "+"; return `${first ? s : ` ${s} `}${f === 1 ? "" : `${num(f, 4)} × `}${nm(p.case)}`; };
    const body = r.rule === "algebraic" ? r.parts.map((p, i) => term(p, i === 0)).join("") : r.parts.map(p => term(p, true)).join(", ");
    return r.rule === "algebraic" ? body : `${RULES.find(x => x[0] === r.rule)?.[1] ?? r.rule} of ${body}`;
  }
  const st = c.states ? `; supports as ${all.find(x => x.id === c.states)?.name ?? "?"} left them` : "";
  return [r.w ? FILL_TEXT[r.fill ?? "operating"] : "", ...(r.pats ?? []).map(k => `F${k}`), r.t ? `T${r.t}` : "", r.d ? `D${r.d}` : "", r.p ? (r.p === HYDRO_P ? "HP" : `P${r.p}`) : "", r.wind ? (r.neg ? "−WIN" : "WIN") : "", r.seis ? (r.neg ? "−SEIS" : "SEIS") : "", r.relief ? "RV" : "", r.cs ? "CS" : ""].filter(Boolean).join(" + ") + st || "nothing";
};

/** A combination's row (0.7.6): its rule, and its cases with their factors (only cases above it). */
const ComboEdit = (p: { c: LoadCase; before: LoadCase[]; put: (r: Recipe) => void }) => {
  const r = () => p.c.recipe as Extract<Recipe, { kind: "combo" }>;
  const parts = (ps: { case: number; factor: number }[]) => p.put({ ...r(), parts: ps });
  return (
    <td colSpan={8} class="comboedit">
      <span class="inline"><select class="rule" title={RULES.find(x => x[0] === r().rule)?.[2]} onChange={e => p.put({ ...r(), rule: e.currentTarget.value as ComboRule })}><For each={RULES}>{x => <option value={x[0]} selected={x[0] === r().rule} title={x[2]}>{x[1]}</option>}</For></select>
        <For each={r().parts}>{(q, k) => <span class="part"><In class="mono fac" value={num(q.factor, 6)} title="Factor" onChange={numIn(v => parts(r().parts.map((x, j) => j === k() ? { ...x, factor: v } : x)), () => num(q.factor, 6))} />×<select onChange={e => parts(r().parts.map((x, j) => j === k() ? { ...x, case: +e.currentTarget.value } : x))}><For each={p.before}>{o => <option value={o.id} selected={o.id === q.case}>{o.name}</option>}</For></select><Show when={r().parts.length > 1}><button class="x" title="Take this case out" onClick={() => parts(r().parts.filter((_, j) => j !== k()))}>×</button></Show></span>}</For>
        <button class="btn sm" title="Add a case to the combination" onClick={() => { const o = p.before.find(x => !r().parts.some(q => q.case === x.id)) ?? p.before[0]; if (o) parts([...r().parts, { case: o.id, factor: 1 }]); }}>+ case</button></span>
    </td>
  );
};

/** The load patterns' names (0.8.3), under the cases. */
const PatternsEdit = () => {
  const names = () => model()?.patterns ?? [];
  const n = () => patCount(model());
  const set = (list: string[]) => act({ SetPatterns: { list } });
  const used = (k: number) => (model()?.loads ?? []).some(l => (l.pattern ?? 0) === k) || (model()?.cases ?? []).some(c => c.recipe.kind === "sum" && (c.recipe.pats ?? []).includes(k));
  return <div class="patterns">
    <h4>Load patterns</h4>
    <p class="muted small">Point loads in pattern W act with the weight in every case. A pattern of your own (F1 to F{N_PAT}) acts only in the cases that tick it, with or without the weight: OPE1 + F1, or F2 alone. Set a load's pattern in the Loads table or the Inspector.</p>
    <Show when={n()} fallback={<p class="muted small">No patterns of your own yet.</p>}>
      <table class="tbl"><thead><tr><th>Pattern</th><th>Name</th><th>Loads</th><th /></tr></thead><tbody>
        <For each={Array.from({ length: n() }, (_, k) => k + 1)}>{k => <tr><td>F{k}</td><td><In class="patname" value={names()[k - 1] ?? ""} placeholder="A name" onChange={e => set(Array.from({ length: Math.max(names().length, k) }, (_, j) => j === k - 1 ? e.currentTarget.value : names()[j] ?? ""))} /></td>
          <td class="r">{(model()?.loads ?? []).filter(l => (l.pattern ?? 0) === k).length}</td>
          <td><Show when={k === n() && !used(k)}><button class="x" title="Remove this pattern" onClick={() => set(names().slice(0, k - 1))}>×</button></Show></td></tr>}</For></tbody></table>
    </Show>
    <Show when={n() < N_PAT}><p class="ibtns"><button class="btn sm addpat" onClick={() => set([...Array.from({ length: n() }, (_, j) => names()[j] ?? ""), ""])}>Add a pattern</button></p></Show>
  </div>;
};

export const cases = () => openDialog(() => {
  const list = () => model()?.cases ?? [];
  const set = (cs: LoadCase[]) => act({ SetCases: { cases: cs } });
  const put = (id: number, x: Partial<LoadCase>) => set(list().map(c => c.id === id ? { ...c, ...x } : c));
  const putR = (c: LoadCase, x: Partial<Recipe>) => put(c.id, { recipe: { ...c.recipe, ...x } as Recipe });
  const sel = (v: number, set: (n: number) => void, opts: [number, string][]) => <select onChange={e => set(+e.currentTarget.value)}><For each={opts}>{o => <option value={o[0]} selected={o[0] === v}>{o[1]}</option>}</For></select>;
  const n03 = (): [number, string][] => [[0, "—"], ...opeCases(model()).map(i => [i + 1, String(i + 1)] as [number, string])];
  return (
    <Dialog title="Load cases" wide help="cases">
      <p class="muted">{model()?.settings.auto_cases ? "Built from the model, and kept up to date as you edit. Changing a case here turns that off; adding or changing a combination does not." : "Your own load cases. Recommend builds them from the model again."}</p>
      <div class="tscroll"><table class="tbl cases"><thead><tr><th>Name</th><th>Kind</th><th title="The weight, and what fills the pipe">Weight</th><th title="Load patterns of your own included in the case">Patterns</th><th>Temperature</th><th>Displacements</th><th>Pressure</th><th>Occasional</th><th title="The cold spring pulled in">Cold spring</th><th title="A range's two cases; for a sum, whose one-way and gapped supports it is solved with">Range · supports</th><th>Made of</th><th /></tr></thead><tbody>
        {/* By row, reading the case's current values (0.7.20): the cases are new objects after each
            edit, and drawn again the row lost the focus. */}
        <Index each={list()}>{(cc, n) => { const c = live(cc), i = () => n; return <tr classList={{ combo: c.recipe.kind === "combo" }}>
          <td><In value={c.name} onChange={e => reshow(e.currentTarget, put(c.id, { name: e.currentTarget.value }), () => c.name)} /></td>
          <td><select onChange={e => put(c.id, { kind: e.currentTarget.value as any })}><For each={KINDS}>{k => <option value={k[0]} selected={k[0] === c.kind}>{k[1]}</option>}</For></select></td>
          <Show when={c.recipe.kind !== "combo"} fallback={<ComboEdit c={c} before={list().slice(0, i())} put={r => put(c.id, { recipe: r })} />}>
          <Show when={c.recipe.kind === "sum"} fallback={<><td colSpan={7} class="muted">The range between two cases</td><td>{c.recipe.kind === "range" && <span class="inline">{sel(c.recipe.a, a => putR(c, { a } as any), list().filter(x => x.id !== c.id).map(x => [x.id, x.name]))} − {sel(c.recipe.b, b => putR(c, { b } as any), list().filter(x => x.id !== c.id).map(x => [x.id, x.name]))}</span>}</td></>}>{_ => { const r = live(() => c.recipe as Extract<Recipe, { kind: "sum" }>); return <>
            <td><select class="contents" title="The weight, with the pipe's contents, empty, or full of water (flooded, as for the hydrotest); insulation and the pipe's own weight are the same in each" onChange={e => { const v = e.currentTarget.value; putR(c, { w: v !== "none", fill: v === "none" ? "operating" : v as Fill } as any); }}><option value="none" selected={!r.w}>—</option><option value="operating" selected={r.w && (r.fill ?? "operating") === "operating"}>W</option><option value="empty" selected={r.w && r.fill === "empty"}>W empty</option><option value="water" selected={r.w && r.fill === "water"}>W full of water</option></select></td>
            <td class="pats"><Show when={patCount(model())} fallback={<span class="muted">—</span>}><span class="inline"><For each={Array.from({ length: patCount(model()) }, (_, k) => k + 1)}>{k => <label class="chk" title={patName(model(), k)}><input type="checkbox" class={`pat${k}`} checked={(r.pats ?? []).includes(k)} onChange={e => putR(c, { pats: e.currentTarget.checked ? [...(r.pats ?? []), k].sort((a, b) => a - b) : (r.pats ?? []).filter(x => x !== k) } as any)} />F{k}</label>}</For></span></Show></td>
            <td>{sel(r.t, t => putR(c, { t } as any), n03())}</td><td>{sel(r.d, d => putR(c, { d } as any), n03())}</td><td>{sel(r.p, p => putR(c, { p } as any), [...n03(), [HYDRO_P, "Hydrotest"]])}</td>
            <td>{sel((r.wind ? 1 : 0) + (r.seis ? 2 : 0) + (r.relief ? 4 : 0) + (r.neg ? 8 : 0), o => putR(c, { wind: !!(o & 1), seis: !!(o & 2), relief: !!(o & 4), neg: !!(o & 8) } as any), [[0, "—"], [1, "Wind"], [2, "Seismic"], [3, "Wind and seismic"], [9, "Wind, reversed"], [10, "Seismic, reversed"], [11, "Both, reversed"], [4, "Relief thrust"]])}</td><td><input type="checkbox" class="cs" checked={!!r.cs} onChange={e => putR(c, { cs: e.currentTarget.checked } as any)} /></td>
            <td><select class="states" title="Solve it with the one-way and gapped supports as this case left them (a rest lifted off stays off, a closed gap holds the pipe; no friction)" onChange={e => put(c.id, { states: +e.currentTarget.value })}><option value="0" selected={!c.states}>Own supports</option><For each={list().slice(0, i()).filter(x => x.recipe.kind === "sum")}>{o => <option value={o.id} selected={o.id === c.states}>As {o.name}</option>}</For></select></td></>; }}</Show></Show>
          <td class="muted">{recipeText(c, list())}</td>
          <td><button class="x" title="Remove this case" onClick={() => set(list().filter(x => x.id !== c.id))}>×</button></td></tr>; }}</Index></tbody></table></div>
      <p class="ibtns"><button class="btn sm" onClick={() => set([...list(), { id: 0, name: `L${list().length + 1}`, kind: "ope", recipe: { kind: "sum", w: true, fill: "operating", t: 1, d: 1, p: 1, wind: false, seis: false, relief: false, neg: false, cs: false } }])}>Add a case</button>
        <button class="btn sm" onClick={() => { const a = list()[0], b = list()[1]; if (!a || !b) return toast("A range needs two cases."); set([...list(), { id: 0, name: `EXP${list().length + 1}`, kind: "exp", recipe: { kind: "range", a: a.id, b: b.id } }]); }}>Add a range</button>
        <button class="btn sm" title="The results of other cases, each times its factor, put together by a rule" onClick={() => {
          const l = list(); if (!l.length) return toast("A combination needs a case to combine.");
          const sus = l.find(x => x.kind === "sus") ?? l[0], occ = l.find(x => x.kind === "occ");
          set([...l, { id: 0, name: `COMB${l.filter(x => x.recipe.kind === "combo").length + 1}`, kind: occ ? "occ" : "sus", recipe: { kind: "combo", rule: occ ? "scalar" : "algebraic", parts: [{ case: sus.id, factor: 1 }, ...(occ ? [{ case: occ.id, factor: 1 }] : [])] } }]);
        }}>Add a combination</button>
        <button class="btn sm pri" onClick={C.recommendCases}>Recommend</button></p>
      <PatternsEdit />
    </Dialog>
  );
});

/** The spring table hangers are sized from: your supplier's sizes, in order of preference. */
export const springTable = () => openDialog(() => {
  const s = () => model()!.settings;
  const set = (springs: SpringSize[]) => C.settings({ springs });
  const put = (i: number, x: Partial<SpringSize>) => set(s().springs.map((r, k) => k === i ? { ...r, ...x } : r));
  const [L] = createResource(library);
  const cell = (q: "tstiff" | "force", val: number, f: (v: number) => void) => <input class="mono" value={num(toU(q, val), 6)} onChange={e => { const v = parseNum(e.currentTarget.value); if (v !== null && v >= 0) f(fromU(q, v)); }} />;
  return (
    <Dialog title="Spring table" wide help="hangers">
      <p class="muted">Spring hangers are sized from these springs, in this order: the first whose working range takes both the hot and the cold load, with the load variation within the limit, is chosen. The table filled in is generic: replace it with your supplier's sizes and check the result against their catalogue.</p>
      <div class="iprow"><label>Load variation allowed (|k Δ| / hot load), %</label><input class="mono" value={num(100 * s().variability, 4)} onChange={e => { const v = parseNum(e.currentTarget.value); if (v !== null && v > 0 && v <= 100) C.settings({ variability: v / 100 }); }} /></div>
      <table class="tbl"><thead><tr><th>Size</th><th>Rate ({unit("tstiff")})</th><th>Working from ({unit("force")})</th><th>to ({unit("force")})</th><th /></tr></thead><tbody>
        <For each={s().springs}>{(r, i) => <tr><td><input value={r.name} onChange={e => put(i(), { name: e.currentTarget.value })} /></td><td>{cell("tstiff", r.k, k => k > 0 && put(i(), { k }))}</td><td>{cell("force", r.min, min => put(i(), { min }))}</td><td>{cell("force", r.max, max => put(i(), { max }))}</td>
          <td><button class="x" title="Remove this size" onClick={() => set(s().springs.filter((_, k) => k !== i()))}>×</button></td></tr>}</For></tbody></table>
      <p class="ibtns"><button class="btn sm" onClick={() => set([...s().springs, { name: `S-${s().springs.length + 1}`, k: 1e5, min: 1000, max: 2000 }])}>Add a size</button>
        <button class="btn sm" onClick={() => L() && set(L()!.springs)}>Back to the generic table</button></p>
    </Dialog>
  );
});

/** Flanged joints checked for leakage: each rigid element (flange pair, valve) with its gasket
 *  reaction diameter and pressure rating at temperature, the user's inputs from their flange data. */
export const flangeDialog = () => openDialog(() => {
  const m = () => model()!;
  const list = () => m().flanges ?? [];
  const rigid = () => m().elements.filter(e => e.comp.kind === "rigid");
  const spec = (id: number): FlangeSpec => list().find(f => f.element === id) ?? { element: id, gasket: 0, rating: 0 };
  const put = (id: number, x: Partial<FlangeSpec>) => { const f = { ...spec(id), ...x }; act({ SetFlanges: { list: [...list().filter(g => g.element !== id), ...(f.gasket > 0 || f.rating > 0 ? [f] : [])] } }); };
  const cell = (q: Q, val: number, f: (v: number) => void) => <input class="mono" style={{ width: "90px" }} value={val ? num(toU(q, val), 6) : ""} placeholder="—" onChange={e => { const v = parseQ(e.currentTarget.value || "0", q); if (typeof v === "string") return toast(v); if (v >= 0) f(fromU(q, v)); }} />;
  return (
    <Dialog title="Flange leakage" wide help="flanges">
      <p class="muted">Each flanged joint (a flange pair, or a valve's flanged ends) is checked by the equivalent pressure method: the bending moment M and axial force F at the joint act on the gasket like an extra pressure P_eq = 16M/(πG³) + 4F/(πG²), which with the design pressure must stay within the flange's rating at temperature. The gasket reaction diameter G and the rating are your inputs from your flange data; leave them empty to skip a joint.</p>
      <Show when={rigid().length} fallback={<p class="warnline">No flange pairs or valves yet: set an element's component to a flange pair or a valve.</p>}>
        <table class="tbl"><thead><tr><th>Element</th><th>Component</th><th>Gasket reaction diameter G ({unit("len")})</th><th>Rating at temperature ({unit("press")})</th></tr></thead><tbody>
          <For each={rigid()}>{e => <tr><td>{e.from}–{e.to}</td><td>{(e.comp as any).rigid}</td><td>{cell("len", spec(e.id).gasket, gasket => put(e.id, { gasket }))}</td><td>{cell("press", spec(e.id).rating, rating => put(e.id, { rating }))}</td></tr>}</For>
        </tbody></table>
      </Show>
    </Dialog>
  );
});

/** Relief valves discharging to the open air: the thrust at the outlet's open end, from the
 *  relieving flow and the gas, as an occasional load (the engine works it out). */
const DIRS: [string, string, V3][] = [["pipe", "Along the pipe", [0, 0, 0]], ["+x", "+X", [1, 0, 0]], ["-x", "−X", [-1, 0, 0]], ["+y", "Up (+Y)", [0, 1, 0]], ["-y", "Down (−Y)", [0, -1, 0]], ["+z", "+Z", [0, 0, 1]], ["-z", "−Z", [0, 0, -1]]];
export const reliefDialog = () => openDialog(() => {
  const m = () => model()!;
  const list = () => m().reliefs ?? [];
  const set = (l: Relief[]) => act({ SetReliefs: { list: l } });
  const put = (i: number, x: Partial<Relief>) => set(list().map((r, k) => k === i ? { ...r, ...x } : r));
  // Open ends: nodes on one element only.
  const ends = () => { const c = new Map<number, number>(); for (const e of m().elements) { c.set(e.from, (c.get(e.from) ?? 0) + 1); c.set(e.to, (c.get(e.to) ?? 0) + 1); } return [...c].filter(([, n]) => n === 1).map(([k]) => k); };
  const qIn = (q: Q, val: number, f: (v: number) => void, empty = false) => <input class="mono" style={{ width: "68px" }} value={empty && !val ? "" : num(toU(q, val), 6)} placeholder={empty ? "bore" : ""} onChange={e => { const v = parseQ(e.currentTarget.value || "0", q); if (typeof v === "string") { e.currentTarget.value = empty && !val ? "" : num(toU(q, val), 6); return toast(v); } f(fromU(q, v)); }} />;
  const nIn = (val: number, f: (v: number) => void) => <input class="mono" style={{ width: "58px" }} value={num(val, 6)} onChange={e => { const v = parseNum(e.currentTarget.value); if (v !== null) f(v); else e.currentTarget.value = num(val, 6); }} />;
  const dirKey = (d: V3) => DIRS.find(x => x[2].every((v, k) => v === d[k]))?.[0] ?? "pipe";
  const add = () => { const n = ends().slice(-1)[0] ?? m().nodes.slice(-1)[0]?.num ?? 0; set([...list(), { name: `PSV-${list().length + 1}`, node: n, flow: 1, k: 1.3, temp: 273.15 + 200, mw: 18.015, area: 0, dir: [0, 0, 0], dlf: 2, ambient: 101325 }]); };
  return (
    <Dialog title="Relief valves" wide help="relief">
      <p class="muted">A relief valve discharging to the open air pushes its outlet pipe back with F = DLF × (ṁ V + (P − Pa) A) at the open end: the gas at sound speed V with exit pressure P, from the relieving flow ṁ, the ratio of specific heats k, the relieving temperature and the molar mass. It is added to operating case 1 (OPE1+RV), and OCC RV checks its stress as an occasional load. The flow, the gas and the dynamic load factor are your inputs: check the factor against your code edition.</p>
      <Show when={list().length} fallback={<p class="warnline">No relief valves yet. Model the outlet pipe up to its open end, then add one.</p>}>
        <table class="tbl"><thead><tr><th>Name</th><th>Open end</th><th>Flow ({unit("mflow")})</th><th>Temperature ({unit("temp")})</th><th>k</th><th>M (kg/kmol)</th><th>Exit area ({unit("area")})</th><th>Discharges</th><th>DLF</th><th /></tr></thead><tbody>
          <For each={list()}>{(r, i) => <tr>
            <td><input style={{ width: "64px" }} value={r.name} onChange={e => put(i(), { name: e.currentTarget.value })} /></td>
            <td><select onChange={e => put(i(), { node: +e.currentTarget.value })}><For each={[...new Set([...ends(), r.node])]}>{n => <option value={n} selected={n === r.node}>{n}{ends().includes(n) ? "" : " (not an open end)"}</option>}</For></select></td>
            <td>{qIn("mflow", r.flow, flow => flow > 0 ? put(i(), { flow }) : toast("The flow must be above 0."))}</td>
            <td>{qIn("temp", r.temp, temp => temp > 0 ? put(i(), { temp }) : toast("The temperature must be above absolute zero."))}</td>
            <td>{nIn(r.k, k => k > 1 && k < 2 ? put(i(), { k }) : toast("k must be between 1 and 2."))}</td>
            <td>{nIn(r.mw, mw => mw > 0 ? put(i(), { mw }) : toast("The molar mass must be above 0."))}</td>
            <td>{qIn("area", r.area, area => area >= 0 && put(i(), { area }), true)}</td>
            <td><select onChange={e => put(i(), { dir: DIRS.find(x => x[0] === e.currentTarget.value)![2] })}><For each={DIRS}>{d => <option value={d[0]} selected={d[0] === dirKey(r.dir)}>{d[1]}</option>}</For></select></td>
            <td>{nIn(r.dlf, dlf => dlf > 0 && dlf <= 10 ? put(i(), { dlf }) : toast("The dynamic load factor must be above 0 and at most 10."))}</td>
            <td><button class="x" title="Remove this relief valve" onClick={() => set(list().filter((_, k) => k !== i()))}>×</button></td></tr>}</For>
        </tbody></table>
        <p class="muted small">M is the molar mass. Steam: k ≈ 1.3, M 18.015 kg/kmol; air: k 1.4, 28.96 kg/kmol. An empty exit area takes the bore of the pipe at the node.</p>
      </Show>
      <p class="ibtns"><button class="btn sm" onClick={add}>Add a relief valve</button></p>
    </Dialog>
  );
});

/** Jackets for jacketed pipe (0.7.13): each an outer pipe with its own material and line
 *  conditions, put on elements in their Inspector or on every one here. */
export const jacketDialog = () => openDialog(() => {
  const m = () => model()!;
  const list = () => m().jackets ?? [];
  const set = (l: Jacket[]) => act({ SetJackets: { list: l } });
  const put = (i: number, x: Partial<Jacket>) => set(list().map((r, k) => k === i ? { ...r, ...x } : r));
  const sel = (items: { id: number; name: string }[], v: number, f: (id: number) => void) => <select onChange={e => f(+e.currentTarget.value)}><For each={items}>{x => <option value={x.id} selected={x.id === v}>{x.name}</option>}</For></select>;
  const add = () => {
    // The smallest pipe of the model whose bore takes the first element's pipe, if there is one.
    const core = m().pipes.find(p => p.id === m().elements[0]?.pipe) ?? m().pipes[0];
    const wider = [...m().pipes].filter(p => p.od - 2 * p.wall > core.od).sort((a, b) => a.od - b.od)[0];
    set([...list(), { id: Math.max(0, ...list().map(j => j.id)) + 1, name: `Jacket ${list().length + 1}`, pipe: (wider ?? core).id, material: m().materials[0].id, cond: m().conds[0].id }]);
    if (!wider) toast("No pipe of the model is wide enough for a jacket yet: add one in Properties › Pipes and choose it here.");
  };
  const on = (id: number) => m().elements.filter(e => e.jacket === id);
  const everywhere = (id: number) => act({ Batch: m().elements.filter(e => e.comp.kind === "pipe" || e.comp.kind === "bend").map(e => ({ Set: { item: { Element: { ...e, jacket: id } } } })) });
  return (
    <Dialog title="Jackets" wide help="jacket">
      <p class="muted">Jacketed pipe is a core pipe inside a jacket that carries a heating or cooling medium. Each jacket is a pipe of the model (with the insulation, and the medium's density as its contents: it fills the annulus only), a material and line conditions (the medium's temperatures and pressures in each case). The core and the jacket are analysed as two pipes on the same nodes, joined at every node: the closures and spacers make them move together, so when one grows more than the other it pulls the other along. Both are checked with the piping code's equations; the core's insulation is left out. Put a jacket on straight pipe and bends in the element's Inspector, or on every one here.</p>
      <Show when={list().length} fallback={<p class="warnline">No jackets yet.</p>}>
        <table class="tbl"><thead><tr><th>Name</th><th>Jacket pipe</th><th>Material</th><th>Line conditions</th><th>On elements</th><th /><th /></tr></thead><tbody>
          <For each={list()}>{(j, i) => <tr>
            <td><input style={{ width: "110px" }} value={j.name} onChange={e => put(i(), { name: e.currentTarget.value })} /></td>
            <td>{sel(m().pipes, j.pipe, pipe => put(i(), { pipe }))}</td>
            <td>{sel(m().materials, j.material, material => put(i(), { material }))}</td>
            <td>{sel(m().conds, j.cond, cond => put(i(), { cond }))}</td>
            <td class="small">{on(j.id).length ? on(j.id).map(e => `${e.from}–${e.to}`).join(", ") : <span class="muted">none</span>}</td>
            <td><button class="btn sm" title="Put this jacket on every straight pipe and bend" onClick={() => everywhere(j.id)}>On every element</button></td>
            <td><button class="x" title="Remove this jacket (its elements are bare again)" onClick={() => set(list().filter((_, k) => k !== i()))}>×</button></td></tr>}</For>
        </tbody></table>
        <p class="muted small">The jacket's bore must be wider than the core's outside diameter, and a bend's radius more than half the jacket's diameter. Jackets go on straight pipe and bends only; a jacketed element has no cold spring. The core's wall under the jacket's pressure from outside (collapse) is not checked.</p>
      </Show>
      <p class="ibtns"><button class="btn sm" onClick={add}>Add a jacket</button><button class="btn sm" onClick={() => pipes()}>Pipes</button><button class="btn sm" onClick={() => conds()}>Line conditions</button></p>
    </Dialog>
  );
});

/** Soils for buried pipe: the properties the engine works the soil's resistances out from. */
export const soilDialog = () => openDialog(() => {
  const m = () => model()!;
  const list = () => m().soils ?? [];
  const set = (l: Soil[]) => act({ SetSoils: { list: l } });
  const put = (i: number, x: Partial<Soil>) => set(list().map((r, k) => k === i ? { ...r, ...x } : r));
  const qIn = (q: Q, val: number, f: (v: number) => void, placeholder = "") => <input class="mono" style={{ width: "62px" }} value={placeholder && !val ? "" : num(toU(q, val), 6)} placeholder={placeholder} onChange={e => { const v = parseQ(e.currentTarget.value || "0", q); if (typeof v === "string") { e.currentTarget.value = placeholder && !val ? "" : num(toU(q, val), 6); return toast(v); } f(fromU(q, v)); }} />;
  const nIn = (val: number, f: (v: number) => void) => <input class="mono" style={{ width: "48px" }} value={num(val, 6)} onChange={e => { const v = parseNum(e.currentTarget.value); if (v !== null) f(v); else e.currentTarget.value = num(val, 6); }} />;
  const pos = (v: number) => v > 0 || (toast("The value must be above 0."), false);
  const add = () => set([...list(), { ...SAND, id: Math.max(0, ...list().map(s => s.id)) + 1, name: `Soil ${list().length + 1}` }]);
  return (
    <Dialog title="Soils" wide help="buried">
      <p class="muted">Buried pipe is held by the soil along its length: springs along the pipe, across it and up and down, each elastic up to the soil's ultimate resistance and then yielding at it. The resistances are worked out from the soil's properties by classical soil mechanics (shown in Help); give your own where you have them. Take every property from the site's soil report. Choose the soil for each buried element in its Inspector.</p>
      <Show when={list().length} fallback={<p class="warnline">No soils yet.</p>}>
        <table class="tbl"><thead><tr><th>Name</th><th>Depth to centre ({unit("coord")})</th><th>γ ({unit("uweight")})</th><th>φ (°)</th><th>c ({unit("wpress")})</th><th>f</th><th>α</th><th>Yield along, across, up, down ({unit("disp")})</th><th>Own ultimates along, across, up, down ({unit("wlen")})</th><th /></tr></thead><tbody>
          <For each={list()}>{(s, i) => <tr>
            <td><input style={{ width: "70px" }} value={s.name} onChange={e => put(i(), { name: e.currentTarget.value })} /></td>
            <td>{qIn("coord", s.depth, depth => pos(depth) && put(i(), { depth }))}</td>
            <td>{qIn("uweight", s.gamma, gamma => pos(gamma) && put(i(), { gamma }))}</td>
            <td>{nIn(s.phi, phi => phi >= 0 && phi < 60 ? put(i(), { phi }) : toast("The friction angle is from 0 to 60°."))}</td>
            <td>{qIn("wpress", s.c, c => c >= 0 && put(i(), { c }))}</td>
            <td>{nIn(s.f, f => f >= 0 && f <= 1 ? put(i(), { f }) : toast("The factor is from 0 to 1."))}</td>
            <td>{nIn(s.alpha, alpha => alpha >= 0 && alpha <= 1 ? put(i(), { alpha }) : toast("The factor is from 0 to 1."))}</td>
            <td><span class="inline">{qIn("disp", s.y_axial, y_axial => pos(y_axial) && put(i(), { y_axial }))}{qIn("disp", s.y_lateral, y_lateral => pos(y_lateral) && put(i(), { y_lateral }))}{qIn("disp", s.y_up, y_up => pos(y_up) && put(i(), { y_up }))}{qIn("disp", s.y_down, y_down => pos(y_down) && put(i(), { y_down }))}</span></td>
            <td><span class="inline"><For each={[0, 1, 2, 3]}>{k => qIn("wlen", s.ult[k], v => v >= 0 && put(i(), { ult: s.ult.map((x, j) => j === k ? v : x) as Soil["ult"] }), "calc")}</For></span></td>
            <td><button class="x" title="Remove this soil (its elements are above ground again)" onClick={() => set(list().filter((_, k) => k !== i()))}>×</button></td></tr>}</For>
        </tbody></table>
        <p class="muted small">γ unit weight, φ friction angle, c cohesion (clay), f the pipe surface's friction as a share of φ (about 0.6 to 1 by coating), α adhesion in clay. Typical yield movements: along 3–8 mm; across a few percent of the depth; up about 1 % of the depth; down about 10 % of the diameter. Check every value against the soil report.</p>
      </Show>
      <p class="ibtns"><button class="btn sm" onClick={add}>Add a soil</button></p>
    </Dialog>
  );
});

/** The rotating equipment the nozzle points belong to, and the criteria each is checked against. */
const COEF0 = { single: [3, 1, 500], de_cap: 8, de_over: [16, 3], combined: [2, 1, 250], dc_cap: 9, dc_over: [18, 3], comp: [50, 125, 100, 250, 125, 125] } as Equipment["coef"];
export const equipmentDialog = () => openDialog(() => {
  const list = () => model()?.equipment ?? [];
  const zs = () => model()?.nozzles ?? [];
  const set = (l: Equipment[]) => act({ SetEquipment: { list: l } });
  const put = (i: number, x: Partial<Equipment>) => set(list().map((e, k) => k === i ? { ...e, ...x } : e));
  const nIn = (val: number, f: (v: number) => void, w = 56) => <input class="mono" style={{ width: `${w}px` }} value={num(val, 6)} onChange={e => { const v = parseNum(e.currentTarget.value); if (v !== null && v >= 0) f(v); else e.currentTarget.value = num(val, 6); }} />;
  const add = (kind: EquipKind) => set([...list(), { name: kind === "pump" ? "Pump" : kind === "compressor" ? "Compressor" : "Steam turbine", kind, nozzles: zs().map(z => z.id), reference: zs()[0]?.id ?? 0, shaft: [1, 0, 0], factor: kind === "compressor" ? 1.85 : 1, coef: JSON.parse(JSON.stringify(COEF0)), pump: [] }]);
  return (
    <Dialog title="Rotating equipment" wide help="equipment">
      <p class="muted">Each machine groups its nozzle points (put a nozzle point and an anchor at each connection first). Steam turbines and compressors are checked against the published criteria as equations: each nozzle c1·F + c2·M ≤ c3·De, and all nozzles together at the reference nozzle c1·Fc + c2·Mc ≤ c3·Dc with limits on each component (lb, ft·lb, inches). Pumps are checked against the allowable loads of the pump standard's table, which you enter. Every number here is filled with typical values: check them against the edition of the standard that applies.</p>
      <Show when={!zs().length}><p class="warnline">The model has no nozzle points yet: add one at each equipment connection (Supports › Nozzle Point).</p></Show>
      <For each={list()}>{(e, i) => <div class="eqcard">
        <div class="two"><T l="Name" v={e.name} set={name => put(i(), { name })} />
          <div class="iprow"><label>Kind</label><select onChange={ev => put(i(), { kind: ev.currentTarget.value as EquipKind })}><For each={[["turbine", "Steam turbine"], ["compressor", "Compressor"], ["pump", "Pump"]]}>{([k, l]) => <option value={k} selected={k === e.kind}>{l}</option>}</For></select></div></div>
        <div class="iprow"><label>Nozzles</label><span class="inline"><For each={zs()}>{z => <label class="chk"><input type="checkbox" checked={e.nozzles.includes(z.id)} onChange={ev => put(i(), { nozzles: ev.currentTarget.checked ? [...e.nozzles, z.id] : e.nozzles.filter(x => x !== z.id) })} />{z.name}</label>}</For></span></div>
        <div class="two"><div class="iprow"><label>Shaft along</label><select onChange={ev => put(i(), { shaft: ev.currentTarget.value === "z" ? [0, 0, 1] : [1, 0, 0] })}><option value="x" selected={Math.abs(e.shaft[0]) >= Math.abs(e.shaft[2])}>X</option><option value="z" selected={Math.abs(e.shaft[2]) > Math.abs(e.shaft[0])}>Z</option></select></div>
          <div class="iprow"><label>{e.kind === "pump" ? "Multiplier on the table values" : e.kind === "compressor" ? "Multiplier on the turbine criteria" : "Multiplier"}</label>{nIn(e.factor, factor => factor > 0 && put(i(), { factor }))}</div></div>
        <Show when={e.kind !== "pump"}>
          <div class="iprow"><label>All nozzles resolved at</label><select onChange={ev => put(i(), { reference: +ev.currentTarget.value })}><For each={zs().filter(z => e.nozzles.includes(z.id))}>{z => <option value={z.id} selected={z.id === e.reference}>{z.name}</option>}</For></select></div>
          <p class="small">Each nozzle: {nIn(e.coef.single[0], v => put(i(), { coef: { ...e.coef, single: [v, e.coef.single[1], e.coef.single[2]] } }), 40)}·F + {nIn(e.coef.single[1], v => put(i(), { coef: { ...e.coef, single: [e.coef.single[0], v, e.coef.single[2]] } }), 40)}·M ≤ {nIn(e.coef.single[2], v => put(i(), { coef: { ...e.coef, single: [e.coef.single[0], e.coef.single[1], v] } }))}·De; De is the nominal size up to {nIn(e.coef.de_cap, v => put(i(), { coef: { ...e.coef, de_cap: v } }), 40)} in, above it ({nIn(e.coef.de_over[0], v => put(i(), { coef: { ...e.coef, de_over: [v, e.coef.de_over[1]] } }), 40)} + D) / {nIn(e.coef.de_over[1], v => v > 0 && put(i(), { coef: { ...e.coef, de_over: [e.coef.de_over[0], v] } }), 40)}.</p>
          <p class="small">All nozzles: {nIn(e.coef.combined[0], v => put(i(), { coef: { ...e.coef, combined: [v, e.coef.combined[1], e.coef.combined[2]] } }), 40)}·Fc + {nIn(e.coef.combined[1], v => put(i(), { coef: { ...e.coef, combined: [e.coef.combined[0], v, e.coef.combined[2]] } }), 40)}·Mc ≤ {nIn(e.coef.combined[2], v => put(i(), { coef: { ...e.coef, combined: [e.coef.combined[0], e.coef.combined[1], v] } }))}·Dc; Dc from the nozzles' combined area up to {nIn(e.coef.dc_cap, v => put(i(), { coef: { ...e.coef, dc_cap: v } }), 40)} in, above it ({nIn(e.coef.dc_over[0], v => put(i(), { coef: { ...e.coef, dc_over: [v, e.coef.dc_over[1]] } }), 40)} + Dc) / {nIn(e.coef.dc_over[1], v => v > 0 && put(i(), { coef: { ...e.coef, dc_over: [e.coef.dc_over[0], v] } }), 40)}.</p>
          <p class="small">Component limits (× Dc): <For each={["Fx", "Fy", "Fz", "Mx", "My", "Mz"]}>{(c, k) => <span class="inline">{c} {nIn(e.coef.comp[k()], v => { const comp = [...e.coef.comp] as Equipment["coef"]["comp"]; comp[k()] = v; put(i(), { coef: { ...e.coef, comp } }); }, 48)} </span>}</For></p>
        </Show>
        <Show when={e.kind === "pump"}>
          <table class="tbl"><thead><tr><th>Nozzle</th><For each={["Fx", "Fy", "Fz", "FR"]}>{c => <th>{c} ({unit("force")})</th>}</For><For each={["Mx", "My", "Mz", "MR"]}>{c => <th>{c} ({unit("moment")})</th>}</For></tr></thead><tbody>
            <For each={zs().filter(z => e.nozzles.includes(z.id))}>{z => { const a = () => e.pump.find(p => p.nozzle === z.id) ?? { nozzle: z.id, f: [0, 0, 0] as [number, number, number], m: [0, 0, 0] as [number, number, number], fr: 0, mr: 0 };
              const putA = (x: Partial<Equipment["pump"][number]>) => put(i(), { pump: [...e.pump.filter(p => p.nozzle !== z.id), { ...a(), ...x }] });
              return <tr><td>{z.name}</td>
                <For each={[0, 1, 2]}>{k => <td>{nIn(toU("force", a().f[k]), v => { const f = [...a().f] as [number, number, number]; f[k] = fromU("force", v); putA({ f }); }, 70)}</td>}</For>
                <td>{nIn(toU("force", a().fr), v => putA({ fr: fromU("force", v) }), 70)}</td>
                <For each={[0, 1, 2]}>{k => <td>{nIn(toU("moment", a().m[k]), v => { const m = [...a().m] as [number, number, number]; m[k] = fromU("moment", v); putA({ m }); }, 70)}</td>}</For>
                <td>{nIn(toU("moment", a().mr), v => putA({ mr: fromU("moment", v) }), 70)}</td></tr>; }}</For></tbody></table>
          <p class="muted small">The allowable loads of your pump standard's table for each nozzle, in the pump's axes (x along the shaft, y up, z across); 0 is not checked.</p>
        </Show>
        <p class="ibtns"><button class="btn sm" onClick={() => set(list().filter((_, k) => k !== i()))}>Remove {e.name}</button></p>
      </div>}</For>
      <p class="ibtns"><button class="btn sm" onClick={() => add("turbine")}>Add a steam turbine</button><button class="btn sm" onClick={() => add("compressor")}>Add a compressor</button><button class="btn sm" onClick={() => add("pump")}>Add a pump</button></p>
    </Dialog>
  );
});

/** Help › Verification: every benchmark solved now by this version, against its reference. */
export const verification = () => openDialog(() => {
  const [rows] = createResource(() => call<Check[]>("verification"));
  const [ver] = createResource(() => call<string>("version"));
  const val = (q: string, v: number) => (q === "ratio" ? num(v, 7) : fmtQ(q as Q, v));
  return (
    <Dialog title="Verification" wide help="verification">
      <div class="verif">
        <p>Every check below was solved just now by Datum Pipe {ver()} and compared with a reference worked out independently. A check fails if its error is over the tolerance; the same checks run as tests before every release.</p>
        <Show when={rows()} fallback={<p class="muted">Solving the benchmarks…</p>}>{r => <>
          <p classList={{ okline: r().every(x => x.pass), badline: !r().every(x => x.pass) }}><Icon n={r().every(x => x.pass) ? "check" : "info"} /> {r().filter(x => x.pass).length} of {r().length} checks pass. <button class="btn sm vreport" onClick={async () => {
            const html = await call<string>("validation_report", { date: new Date().toLocaleDateString() });
            if (html) await call("save_file", { name: `Datum Pipe ${ver() ?? ""} validation report.html`, data: html });
          }}>Save the validation report</button></p>
          <table class="tbl"><thead><tr><th>#</th><th>Benchmark</th><th>Quantity</th><th class="r">Datum Pipe</th><th class="r">Reference</th><th class="r">Error</th><th>Source</th><th /></tr></thead><tbody>
            <For each={r()}>{x => <tr><td>{x.bench}</td><td>{x.name}</td><td>{x.quantity}</td><td class="r">{val(x.q, x.result)}</td><td class="r">{val(x.q, x.reference)}</td><td class="r">{x.error < 1e-12 ? "< 1e-12" : x.error.toExponential(1)}</td><td>{x.source}</td><td>{x.pass ? "✓ pass" : "✗ fail"}</td></tr>}</For></tbody></table>
          <p class="muted small">Not yet here: the public piping benchmark problems published by nuclear regulators (whole lines with modes and response spectra). The natural frequencies and the response spectrum are checked above against hand results.</p>
        </>}</Show>
      </div>
    </Dialog>
  );
});
const fmtQ = (q: Q, v: number) => `${num(toU(q, v), 7)} ${unit(q)}`;
