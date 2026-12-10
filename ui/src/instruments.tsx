// The Instruments workspace (0.7.9): checks of the instruments in the line, each kind a module of
// its own (the owner's choice). Thermowells first: a wake frequency and stress check by beam
// theory and the Strouhal relation, on their own or at a node of the piping. The engine checks
// them after every edit; this page shows the data, a drawing and the results.
import { For, Show, createSignal } from "solid-js";
import { Thermowell, ThermowellCheck, invoke, num } from "./api";
import { model, act, toast, onEditHook, onLoadHook } from "./store";
import { Help } from "./help";
import { F, T } from "./props";
import { toU, unit, fmt } from "./units";
import { Badge } from "./results";

export const [twChecks, setTwChecks] = createSignal<ThermowellCheck[]>([]);
const refresh = () => {
  if (!(model()?.thermowells ?? []).length) { setTwChecks([]); return; }
  invoke<ThermowellCheck[]>("thermowell_check").then(setTwChecks).catch(() => setTwChecks([]));
};
onEditHook(refresh);
onLoadHook(refresh);

/** The modules of the workspace: those built, and those planned (shown, not yet usable). */
export const MODULES: [string, string, boolean][] = [["thermowells", "Thermowells", true], ["orifices", "Orifice plates", false], ["ro", "Restriction orifices", false], ["psv", "Relief valve sizing", false], ["cv", "Control valve sizing", false]];

const [twNo, setTwNo] = createSignal(0);
/** The module shown (0.7.15: set by the ribbon's Instruments tab as well as the page's tabs). */
export const [mod, setMod] = createSignal("thermowells");
const list = () => model()?.thermowells ?? [];
const setList = (l: Thermowell[]) => act({ SetThermowells: { list: l } });
const putW = (i: number, x: Partial<Thermowell>) => setList(list().map((w, k) => k === i ? { ...w, ...x } : w));

/** A new thermowell: a tapered well with example values to change. */
const fresh = (n: number): Thermowell => ({
  name: `TW-${n}`, node: 0, shape: "tapered", length: 0.14, root: 0.032, tip: 0.022, bore: 0.0066, step: 0, shield: 0,
  e: 186e9, rho_m: 8000, allow: 138e6, fatigue: 48e6, sensor: 0, mount_k: 0,
  velocity: 20, rho_f: 1000, visc: 1e-3, pressure: 10e5, st: 0.22, cd: 1.4, cl: 1, cdi: 0.1, ca: 1, damping: 0.0005, limit: 0.4,
});

/** The well drawn from the side: the root at the top (the support plane), the flow from the left. */
const WellDrawing = (p: { w: Thermowell }) => {
  const W = 260, H = 300;
  const s = () => (H - 80) / p.w.length;
  const d = (x: number) => p.w.shape === "straight" ? p.w.root : p.w.shape === "tapered" ? p.w.root + (p.w.tip - p.w.root) * x / p.w.length : x < p.w.step ? p.w.root : p.w.tip;
  const pts = () => { const xs = p.w.shape === "stepped" ? [0, p.w.step, p.w.step, p.w.length] : [0, p.w.length]; return xs.map((x, k) => [x, d(p.w.shape === "stepped" && k === 2 ? x + 1e-9 : x)] as [number, number]); };
  const y = (x: number) => 40 + x * s();
  const out = () => { const a = pts().map(([x, dd]) => `${W / 2 + dd / 2 * s()},${y(x)}`), b = pts().slice().reverse().map(([x, dd]) => `${W / 2 - dd / 2 * s()},${y(x)}`); return [...a, ...b].join(" "); };
  return (
    <svg class="twdraw" width={W} height={H} viewBox={`0 0 ${W} ${H}`}>
      <line x1={20} y1={40} x2={W - 20} y2={40} stroke="var(--muted)" stroke-dasharray="5 3" />
      <text x={22} y={34} class="lbl">Support plane</text>
      <Show when={p.w.shield > 0}><rect x={20} y={40} width={W - 40} height={p.w.shield * s()} fill="var(--panel2)" opacity="0.7" /><text x={22} y={40 + p.w.shield * s() / 2 + 4} class="lbl">Shielded</text></Show>
      <polygon points={out()} fill="var(--bg2)" stroke="var(--text)" stroke-width="1.6" />
      <rect x={W / 2 - p.w.bore / 2 * s()} y={40} width={p.w.bore * s()} height={(p.w.length - Math.min(p.w.root, p.w.tip) * 0.25) * s()} fill="var(--panel)" stroke="var(--muted)" stroke-width="0.8" />
      <For each={[0.35, 0.55, 0.75]}>{f => { const yy = y(p.w.shield + (p.w.length - p.w.shield) * f); return <path d={`M20 ${yy}h40m-8 -4l8 4l-8 4`} stroke="var(--blue)" fill="none" stroke-width="1.4" />; }}</For>
      <text x={22} y={H - 14} class="lbl">Flow →  {fmt("speed", p.w.velocity)}</text>
      <text x={W / 2 + p.w.root / 2 * s() + 6} y={52} class="lbl">A {num(toU("len", p.w.root), 4)}</text>
      <text x={W / 2 + p.w.tip / 2 * s() + 6} y={y(p.w.length) - 4} class="lbl">B {num(toU("len", p.w.tip), 4)}</text>
    </svg>
  );
};

const Row = (p: { l: string; v: string; ok?: boolean | null; note?: string }) => <tr><td>{p.l}</td><td class="r">{p.v}</td><td>{p.note ?? ""}</td><td><Show when={p.ok !== undefined}><Badge pass={p.ok ?? null} /></Show></td></tr>;

const TwResults = (p: { c: ThermowellCheck }) => {
  const c = () => p.c;
  return <>
    <table class="tbl twres"><tbody>
      <Row l="Reynolds number (at the tip)" v={num(c().reynolds, 3)} />
      <Row l="Vortex shedding frequency f_s = St V / B" v={`${num(c().fs, 4)} Hz`} />
      <Row l="Natural frequency f_n (beam model)" v={`${num(c().fn_, 4)} Hz`} />
      <Row l="Frequency ratio f_s / f_n" v={num(c().ratio, 3)} note={`limit ${num(list()[twNo()]?.limit ?? 0.4, 3)}`} ok={c().freq_pass} />
      <Row l="Steady stress from drag (largest)" v={fmt("stress", c().steady)} note={`at ${fmt("len", c().steady_at)} from the root; allowable ${fmt("stress", c().allow)}`} ok={c().allow > 0 ? c().steady <= c().allow : null} />
      <Row l="Cyclic stress across the flow (lift, at f_s)" v={fmt("stress", c().cyclic_lift)} note={`dynamic factor ${num(c().amp_lift, 3)}`} />
      <Row l="Cyclic stress in line (drag, at 2 f_s)" v={fmt("stress", c().cyclic_drag)} note={`dynamic factor ${num(c().amp_drag, 3)}; fatigue limit ${fmt("stress", c().fatigue)}`} ok={c().fatigue > 0 ? Math.max(c().cyclic_lift, c().cyclic_drag) <= c().fatigue : null} />
      <Row l="Hoop stress from the outside pressure" v={fmt("stress", c().hoop)} note={`at ${fmt("press", c().pressure)}`} ok={c().allow > 0 ? c().hoop <= c().allow : null} />
      <Row l="Scruton number π² ζ m / (ρ B²)" v={num(c().scruton, 3)} note="for information" />
      <tr class="tot"><td><b>Result</b></td><td /><td /><td><Badge pass={c().pass} /></td></tr>
    </tbody></table>
    <For each={c().notes}>{n => <p class="muted small">{n}</p>}</For>
  </>;
};

/** Adds a thermowell with example values and shows it (the page, the ribbon and Home's New card). */
export const addThermowell = () => { const n = list().length; setList([...list(), fresh(n + 1)]); setTwNo(n); setMod("thermowells"); };
export const InstrumentsPage = () => {
  const i = () => Math.min(twNo(), Math.max(0, list().length - 1));
  const w = () => list()[i()];
  const chk = () => twChecks()[i()];
  const add = addThermowell;
  const nodes = () => model()?.nodes.map(n => n.num) ?? [];
  const pos = (f: (v: number) => void, what: string) => (v: number) => v >= 0 ? f(v) : toast(`${what} must be 0 or more.`);
  return (
    <div class="page vpage ipage">
      <h1>Instruments <Help k="instruments" /><span class="grow" /><Show when={mod() === "thermowells"}><button class="btn sm" onClick={add}>Add a thermowell</button></Show></h1>
      <div class="rtabs modtabs"><For each={MODULES}>{([k, l, built]) => <button classList={{ on: mod() === k, planned: !built }} disabled={!built} title={built ? l : `${l}: planned`} onClick={() => setMod(k)}>{l}{built ? "" : " · planned"}</button>}</For></div>
      <Show when={mod() === "thermowells"}>
        <p class="muted small">A wake frequency and stress check by beam theory and the Strouhal relation: the vortex shedding frequency against the well's natural frequency (a beam model of its shape with the sensor, the fluid's added mass and the mounting), and the steady, cyclic and pressure stresses. The coefficients, limits and allowables are your inputs, filled with typical values: check them against your standard and your material.</p>
        <Show when={w()} fallback={<div class="emptypage"><b>No thermowells yet</b><span>Add one: a tapered well with example values to change. Put it at a node of the piping to take the line's pressure and fluid density, or leave it on its own. Or open File › Steam line on a pipe rack (TW-301).</span><p class="ibtns"><button class="btn pri" onClick={add}>Add a thermowell</button></p></div>}>
          <div class="ctabs"><For each={list()}>{(x, k) => <button classList={{ on: k() === i() }} onClick={() => setTwNo(k())}><b>{x.name}</b><small>{x.node ? `node ${x.node}` : "on its own"}</small><Badge pass={twChecks()[k()]?.pass} /></button>}</For></div>
          <div class="vgrid">
            <div class="vleft">
              <h4>Well</h4>
              <div class="two"><T l="Tag" v={w()!.name} set={name => putW(i(), { name })} />
                <div class="iprow"><label>At node</label><select class="twnode" onChange={e => putW(i(), { node: +e.currentTarget.value })}><option value="0" selected={!w()!.node}>On its own</option><For each={nodes()}>{n => <option value={n} selected={n === w()!.node}>Node {n}</option>}</For></select></div></div>
              <div class="two"><div class="iprow"><label>Shape</label><select class="twshape" onChange={e => putW(i(), { shape: e.currentTarget.value as Thermowell["shape"] })}><option value="straight" selected={w()!.shape === "straight"}>Straight</option><option value="tapered" selected={w()!.shape === "tapered"}>Tapered</option><option value="stepped" selected={w()!.shape === "stepped"}>Stepped</option></select></div>
                <F l="Unsupported length L" q="len" v={w()!.length} set={pos(length => putW(i(), { length }), "The length")} /></div>
              <div class="two"><F l="Root diameter A" q="len" v={w()!.root} set={pos(root => putW(i(), { root }), "The diameter")} /><F l="Tip diameter B" q="len" v={w()!.tip} set={pos(tip => putW(i(), { tip }), "The diameter")} /></div>
              <div class="two"><F l="Bore" q="len" v={w()!.bore} set={pos(bore => putW(i(), { bore }), "The bore")} /><Show when={w()!.shape === "stepped"} fallback={<div />}><F l="Step from the root" q="len" v={w()!.step} set={pos(step => putW(i(), { step }), "The step")} /></Show></div>
              <div class="two"><F l="Shielded length (no flow)" q="len" v={w()!.shield} set={pos(shield => putW(i(), { shield }), "The shielded length")} /><F l="Sensor mass at the tip" q="mass" v={w()!.sensor} set={pos(sensor => putW(i(), { sensor }), "The mass")} /></div>
              <div class="two"><F l="Mounting stiffness (0 = rigid)" q="rstiff" v={w()!.mount_k} set={pos(mount_k => putW(i(), { mount_k }), "The stiffness")} /><div /></div>
              <h4>Material</h4>
              <div class="two"><F l="Elastic modulus (at temperature)" q="modulus" v={w()!.e} set={pos(e => putW(i(), { e }), "The modulus")} /><F l="Density" q="density" v={w()!.rho_m} set={pos(rho_m => putW(i(), { rho_m }), "The density")} /></div>
              <div class="two"><F l="Allowable stress" q="stress" v={w()!.allow} set={pos(allow => putW(i(), { allow }), "The allowable")} /><F l="Fatigue limit (cyclic)" q="stress" v={w()!.fatigue} set={pos(fatigue => putW(i(), { fatigue }), "The fatigue limit")} /></div>
              <h4>Flow</h4>
              <div class="two"><F l="Velocity" q="speed" v={w()!.velocity} set={pos(velocity => putW(i(), { velocity }), "The velocity")} /><F l="Viscosity" q="visc" v={w()!.visc} set={pos(visc => putW(i(), { visc }), "The viscosity")} /></div>
              <Show when={!w()!.node} fallback={<p class="muted small">Pressure and fluid density from the line at node {w()!.node} (operating case 1, the pipe's contents).</p>}>
                <div class="two"><F l="Fluid density" q="density" v={w()!.rho_f} set={pos(rho_f => putW(i(), { rho_f }), "The density")} /><F l="Pressure outside" q="press" v={w()!.pressure} set={pos(pressure => putW(i(), { pressure }), "The pressure")} /></div></Show>
              <h4>Coefficients and limits</h4>
              <div class="two"><F l="Strouhal number St" q="ratio" v={w()!.st} set={st => st > 0 && putW(i(), { st })} /><F l="Limit on f_s / f_n" q="ratio" v={w()!.limit} set={limit => limit > 0 && putW(i(), { limit })} /></div>
              <div class="two"><F l="Drag coefficient Cd" q="ratio" v={w()!.cd} set={pos(cd => putW(i(), { cd }), "Cd")} /><F l="Lift coefficient Cl" q="ratio" v={w()!.cl} set={pos(cl => putW(i(), { cl }), "Cl")} /></div>
              <div class="two"><F l="Fluctuating drag Cd′ (at 2 f_s)" q="ratio" v={w()!.cdi} set={pos(cdi => putW(i(), { cdi }), "Cd′")} /><F l="Added mass coefficient Ca" q="ratio" v={w()!.ca} set={pos(ca => putW(i(), { ca }), "Ca")} /></div>
              <div class="two"><F l="Damping ratio ζ" q="ratio" v={w()!.damping} set={pos(damping => putW(i(), { damping }), "The damping")} /><div /></div>
              <p class="muted small">Typical values: St 0.22, Cd 1.4, Cl 1, Cd′ 0.1, Ca 1, ζ 0.0005; a limit of 0.4 keeps the in-line resonance (at 2 f_s) below 0.8 f_n too. Check them, the allowable and the fatigue limit against your standard and material.</p>
              <p class="ibtns"><button class="btn sm" onClick={() => { setList(list().filter((_, k) => k !== i())); setTwNo(Math.max(0, i() - 1)); }}>Remove this thermowell</button></p>
            </div>
            <div class="vright">
              <WellDrawing w={w()!} />
              <Show when={chk()} fallback={<p class="muted">Checking…</p>}>{c => <TwResults c={c()} />}</Show>
            </div>
          </div>
        </Show>
      </Show>
    </div>
  );
};

/** The report's pages for the thermowells. */
export const instrumentReport = () => {
  const l = list(), cs = twChecks();
  if (!l.length || !cs.length) return [];
  return [() => <div><h3>Thermowells</h3>
    <p class="muted small">Wake frequency and stress check by beam theory and the Strouhal relation; coefficients, limits and allowables are the user's inputs.</p>
    <table class="tbl"><thead><tr><th>Tag</th><th>Shape</th><th class="r">L ({unit("len")})</th><th class="r">A / B</th><th class="r">V ({unit("speed")})</th><th class="r">f_s (Hz)</th><th class="r">f_n (Hz)</th><th class="r">f_s/f_n</th><th class="r">Steady ({unit("stress")})</th><th class="r">Cyclic</th><th class="r">Hoop</th><th>Result</th></tr></thead><tbody>
      <For each={l}>{(w, k) => { const c = cs[k()]; return <Show when={c}><tr><td>{w.name}{w.node ? ` (node ${w.node})` : ""}</td><td>{w.shape}</td><td class="r">{num(toU("len", w.length), 4)}</td><td class="r">{num(toU("len", w.root), 3)} / {num(toU("len", w.tip), 3)}</td><td class="r">{num(toU("speed", w.velocity), 3)}</td><td class="r">{num(c!.fs, 4)}</td><td class="r">{num(c!.fn_, 4)}</td><td class="r">{num(c!.ratio, 3)}</td><td class="r">{num(toU("stress", c!.steady), 3)}</td><td class="r">{num(toU("stress", Math.max(c!.cyclic_lift, c!.cyclic_drag)), 3)}</td><td class="r">{num(toU("stress", c!.hoop), 3)}</td><td><Badge pass={c!.pass} /></td></tr></Show>; }}</For></tbody></table></div>];
};
