// The Instruments workspace (0.7.9): checks of the instruments in the line, each kind a module of
// its own (the owner's choice). Thermowells first: a wake frequency and stress check (0.7.17: the
// full check, using the equations of ASME PTC 19.3 TW with a beam model for the frequency), on
// their own or at a node of the piping. The engine checks them after every edit; this page shows
// the data, a drawing, the frequencies over velocity and the results.
import { For, Show, createSignal } from "solid-js";
import { Thermowell, ThermowellCheck, WellCase, invoke, num } from "./api";
import { model, act, toast, onEditHook, onLoadHook } from "./store";
import { Help } from "./help";
import { FluidsPage } from "./fluids";
import { F, T } from "./props";
import { toU, unit, fmt } from "./units";
import { Badge } from "./results";
import type { Verdict } from "./rstate";

export const [twChecks, setTwChecks] = createSignal<ThermowellCheck[]>([]);
const refresh = () => {
  if (!(model()?.thermowells ?? []).length) { setTwChecks([]); return; }
  invoke<ThermowellCheck[]>("thermowell_check").then(setTwChecks).catch(() => setTwChecks([]));
};
onEditHook(refresh);
onLoadHook(refresh);

/** The modules of the workspace: those built, and those planned (shown, not yet usable). */
export const MODULES: [string, string, boolean][] = [["fluids", "Fluids", true], ["thermowells", "Thermowells", true], ["orifices", "Orifice plates", false], ["ro", "Restriction orifices", false], ["psv", "Relief valve sizing", false], ["cv", "Control valve sizing", false]];

const [twNo, setTwNo] = createSignal(0);
// A file opened shows its first well (0.7.17: it kept the last file's choice).
onLoadHook(() => setTwNo(0));
/** The module shown (0.7.15: set by the ribbon's Instruments tab as well as the page's tabs). */
export const [mod, setMod] = createSignal("thermowells");
const list = () => model()?.thermowells ?? [];
const setList = (l: Thermowell[]) => act({ SetThermowells: { list: l } });
const putW = (i: number, x: Partial<Thermowell>) => setList(list().map((w, k) => k === i ? { ...w, ...x } : w));

/** A new thermowell: a tapered well welded in, with example values to change, on the full check. */
const fresh = (n: number): Thermowell => ({
  name: `TW-${n}`, node: 0, shape: "tapered", length: 0.14, root: 0.032, tip: 0.022, bore: 0.0066, step: 0, shield: 0, tip_t: 0.0064, fillet: 0.003, fillet_step: 0,
  e: 186e9, rho_m: 8000, allow: 138e6, fatigue: 48e6, e_ref: 195e9, fe: 1, sensor: 0, rho_s: 2700, mount: "welded", mount_k: 0,
  velocity: 20, rho_f: 1000, visc: 1e-3, pressure: 10e5, st: 0.22, st_auto: true, cd: 1.4, cl: 1, cdi: 0.1, ca: 1, damping: 0.0005, rule: "ptc", limit: 0.4,
});

/** The shedding frequency f_s and 2 f_s over velocity (the engine's sweep), against the natural
 *  frequency, the rule's upper limit and the band it rules out: where the well runs, and where not. */
const FreqGraph = (p: { w: Thermowell; c: ThermowellCheck }) => {
  const W = 300, H = 200, L = 44, B = 30, T = 12, R = 10;
  const vmax = () => p.c.sweep[p.c.sweep.length - 1]?.[0] || 1;
  const fmax = () => Math.max(p.c.fn_ * 1.1, 2 * (p.c.sweep[p.c.sweep.length - 1]?.[1] ?? 0)) || 1;
  const x = (v: number) => L + (W - L - R) * v / vmax();
  const y = (f: number) => H - B - (H - B - T) * Math.min(f, fmax()) / fmax();
  const line = (k: number) => p.c.sweep.map(([v, f], j) => `${j ? "L" : "M"}${x(v).toFixed(1)} ${y(k * f).toFixed(1)}`).join("");
  return (
    <svg class="twgraph" width={W} height={H} viewBox={`0 0 ${W} ${H}`} role="img" aria-label="Frequencies over velocity">
      <Show when={p.c.band}><rect x={L} y={y(0.6 * p.c.fn_)} width={W - L - R} height={y(0.4 * p.c.fn_) - y(0.6 * p.c.fn_)} fill="var(--crit)" opacity="0.12" /></Show>
      <rect x={L} y={T} width={W - L - R} height={Math.max(0, y(p.c.upper * p.c.fn_) - T)} fill="var(--crit)" opacity="0.08" />
      <line x1={L} x2={W - R} y1={y(p.c.fn_)} y2={y(p.c.fn_)} stroke="var(--text)" stroke-width="1.4" /><text x={L + 4} y={y(p.c.fn_) - 4} class="lbl">f_n {num(p.c.fn_, 4)} Hz</text>
      <line x1={L} x2={W - R} y1={y(p.c.upper * p.c.fn_)} y2={y(p.c.upper * p.c.fn_)} stroke="var(--crit)" stroke-dasharray="4 3" /><text x={W - R - 4} y={y(p.c.upper * p.c.fn_) + 12} text-anchor="end" class="lbl">{num(p.c.upper, 2)} f_n</text>
      <path d={line(1)} fill="none" stroke="var(--blue)" stroke-width="1.8" class="fsline" />
      <path d={line(2)} fill="none" stroke="var(--blue)" stroke-width="1.2" stroke-dasharray="5 3" />
      <line x1={x(p.w.velocity)} x2={x(p.w.velocity)} y1={T} y2={H - B} stroke="var(--muted)" stroke-dasharray="2 3" /><circle cx={x(p.w.velocity)} cy={y(p.c.fs)} r="4" fill="var(--blue)" />
      <line x1={L} x2={W - R} y1={H - B} y2={H - B} stroke="var(--line3)" /><line x1={L} x2={L} y1={T} y2={H - B} stroke="var(--line3)" />
      <text x={L} y={H - B + 13} class="lbl">0</text><text x={W - R} y={H - B + 13} text-anchor="end" class="lbl">{fmt("speed", vmax())}</text>
      <text x={(L + W) / 2} y={H - 4} text-anchor="middle" class="lbl">Velocity · ● design point</text>
      <text x={4} y={T + 8} class="lbl">Hz</text><text x={L + 4} y={T + 22} class="lbl">— f_s  - - 2 f_s</text>
    </svg>
  );
};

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
      <rect x={W / 2 - p.w.bore / 2 * s()} y={40} width={p.w.bore * s()} height={(p.w.length - (p.w.tip_t > 0 ? p.w.tip_t : Math.min(p.w.root, p.w.tip) * 0.25)) * s()} fill="var(--panel)" stroke="var(--muted)" stroke-width="0.8" />
      <For each={[0.35, 0.55, 0.75]}>{f => { const yy = y(p.w.shield + (p.w.length - p.w.shield) * f); return <path d={`M20 ${yy}h40m-8 -4l8 4l-8 4`} stroke="var(--blue)" fill="none" stroke-width="1.4" />; }}</For>
      <text x={22} y={H - 14} class="lbl">Flow →  {fmt("speed", p.w.velocity)}</text>
      <text x={W / 2 + p.w.root / 2 * s() + 6} y={52} class="lbl">A {num(toU("len", p.w.root), 4)}</text>
      <text x={W / 2 + p.w.tip / 2 * s() + 6} y={y(p.w.length) - 4} class="lbl">B {num(toU("len", p.w.tip), 4)}</text>
    </svg>
  );
};

const Row = (p: { l: string; v: string; ok?: Verdict; note?: string }) => <tr><td>{p.l}</td><td class="r">{p.v}</td><td>{p.note ?? ""}</td><td><Show when={p.ok !== undefined}><Badge pass={p.ok ?? null} /></Show></td></tr>;

const TwResults = (p: { c: ThermowellCheck; w: Thermowell }) => {
  const c = () => p.c;
  const at = (x: number) => x > 0 ? `just past the step, ${fmt("len", x)} from the root` : "at the root";
  return <>
    <table class="tbl twres"><tbody>
      <Row l="Reynolds number (at the tip)" v={num(c().reynolds, 3)} />
      <Row l="Strouhal number" v={num(c().st, 4)} note={p.w.st_auto ? "from the Reynolds number" : "your value"} />
      <Row l="Vortex shedding frequency f_s = St V / B" v={`${num(c().fs, 4)} Hz`} />
      <Row l="Natural frequency, beam model (with shear)" v={`${num(c().fn_beam, 4)} Hz`} note={p.w.mount === "stiffness" ? (p.w.mount_k > 0 ? "with the mounting's spring" : "rigid root") : `mounting factor H_c ${num(c().hc, 4)}`} />
      <Row l="Natural frequency f_n" v={`${num(c().fn_, 4)} Hz`} />
      <Row l="Frequency ratio f_s / f_n" v={num(c().ratio, 3)} note={c().rule} ok={c().freq_pass} />
      <Row l="In-line resonance velocity (2 f_s = f_n)" v={fmt("speed", c().v_ir)} note={`cyclic stress there ${fmt("stress", c().cyclic_ir)}`} />
      <Row l="Steady stress from drag (largest)" v={fmt("stress", c().steady)} note={`${at(c().steady_at)}; for information`} />
      <Row l="Steady von Mises stress with the pressure" v={fmt("stress", c().vm)} note={`${at(c().vm_at)}; limit 1.5 S ${fmt("stress", c().vm_allow)}`} ok={c().allow > 0 ? c().vm <= c().vm_allow : "not checked"} />
      <Row l="Cyclic stress, lift (at f_s) · in line (at 2 f_s)" v={`${fmt("stress", c().cyclic_lift)} · ${fmt("stress", c().cyclic_drag)}`} note={`dynamic factors ${num(c().amp_lift, 3)} · ${num(c().amp_drag, 3)}`} />
      <Row l="Cyclic stress K_t √(Sd² + Sl²)" v={fmt("stress", c().cyclic)} note={`${at(c().cyclic_at)}; K_t ${num(c().kt_root, 3)} at the root${c().kt_step ? `, ${num(c().kt_step, 3)} at the step` : ""}; fatigue limit ${fmt("stress", c().fatigue_allow)}`} ok={c().fatigue > 0 ? c().cyclic <= c().fatigue_allow : "not checked"} />
      <Row l="Pressure rating (shank · tip)" v={fmt("press", c().p_rating)} note={`${fmt("press", c().p_shank)} · ${c().p_tip > 0 ? fmt("press", c().p_tip) : "tip not checked"}; at ${fmt("press", c().pressure)}`} ok={c().allow > 0 ? (c().pressure <= c().p_rating ? (c().p_tip > 0 ? true : "incomplete") : false) : "not checked"} />
      <Row l="Hoop stress from the outside pressure" v={fmt("stress", c().hoop)} note="Lamé at the bore; for information" />
      <Row l="Scruton number π² ζ (ρ_m/ρ)(1 − (d/B)²)" v={num(c().scruton, 3)} note="for information" />
      <tr class="tot"><td><b>Result</b></td><td /><td>{twMissing(c()).join(" ")}</td><td><Badge pass={twVerdict(c())} why={twMissing(c()).join(" ") || undefined} /></td></tr>
    </tbody></table>
    <Show when={(c().cases ?? []).length}><WellCases c={c()} /></Show>
    <Show when={twVerdict(c()) === "not checked"}><div class="twmissing"><b>Not checked</b>, so not a pass:<ul class="missing">{twMissing(c()).map(x => <li>{x}</li>)}</ul></div></Show>
    <For each={c().notes}>{n => <p class="muted small">{n}</p>}</For>
    <Show when={c().scope.length}><div class="twscope"><b>Outside the range of the standard's equations</b> (a note, not a fail):<For each={c().scope}>{n => <p class="muted small">{n}</p>}</For></div></Show>
  </>;
};

/** A linked well's check in every operating case and for each element at its node (0.8.2): the
 *  governing one, whose values are above, is marked. */
const WellCases = (p: { c: ThermowellCheck }) => {
  const gov = (x: WellCase) => x.case === p.c.case && x.from === p.c.from && x.to === p.c.to;
  return <>
    <h4>Operating cases</h4>
    <p class="muted small twgov">Case {p.c.case} on element {p.c.from}–{p.c.to} governs: the values above are that case's.</p>
    <table class="tbl twcases"><thead><tr><th>Case</th><th>Element</th><th>Line</th><th class="r">T</th><th class="r">P</th><th class="r">f_s/f_n</th><th class="r">Steady VM</th><th class="r">Largest ratio</th><th>Result</th></tr></thead><tbody>
      <For each={p.c.cases ?? []}>{x => <tr classList={{ gov: gov(x) }}><td>{gov(x) ? <b>{x.case} · governs</b> : x.case}</td><td>{x.from}–{x.to}</td><td>{x.cond}</td><td class="r">{fmt("temp", x.t)}</td><td class="r">{fmt("press", x.pressure)}</td><td class="r">{num(x.ratio, 3)}</td><td class="r">{fmt("stress", x.vm)}</td><td class="r">{num(x.util, 3)}</td><td><Badge pass={x.pass === null ? "not checked" : x.pass} /></td></tr>}</For>
    </tbody></table>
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
      <Show when={mod() === "fluids"}><FluidsPage /></Show>
      <Show when={mod() === "thermowells"}>
        <p class="muted small">A wake frequency and stress check that calculates using the equations of ASME PTC 19.3 TW: the vortex shedding frequency against the well's natural frequency (a beam model of its shape with shear, the sensor, the fluid's added mass and the mounting), the standard's acceptance rules, and the steady, cyclic and pressure checks. The coefficients, allowables and fatigue limit are your inputs, filled with typical values: check them against your code edition and your material.</p>
        <Show when={w()} fallback={<div class="emptypage"><b>No thermowells yet</b><span>Add one: a tapered well with example values to change. Put it at a node of the piping to take the line's pressure and fluid density, or leave it on its own. Or open File › Steam line on a pipe rack (TW-301).</span><p class="ibtns"><button class="btn pri" onClick={add}>Add a thermowell</button></p></div>}>
          <div class="ctabs"><For each={list()}>{(x, k) => <button classList={{ on: k() === i() }} onClick={() => setTwNo(k())}><b>{x.name}</b><small>{x.node ? `node ${x.node}` : "on its own"}</small><Badge pass={twChecks()[k()] ? twVerdict(twChecks()[k()]) : undefined} why={twChecks()[k()] ? twMissing(twChecks()[k()]).join(" ") || undefined : undefined} /></button>}</For></div>
          <div class="vgrid">
            <div class="vleft">
              <h4>Well</h4>
              <div class="two"><T l="Tag" v={w()!.name} set={name => putW(i(), { name })} />
                <div class="iprow"><label>At node</label><select class="twnode" onChange={e => putW(i(), { node: +e.currentTarget.value })}><option value="0" selected={!w()!.node}>On its own</option><For each={nodes()}>{n => <option value={n} selected={n === w()!.node}>Node {n}</option>}</For></select></div></div>
              <div class="two"><div class="iprow"><label>Shape</label><select class="twshape" onChange={e => putW(i(), { shape: e.currentTarget.value as Thermowell["shape"] })}><option value="straight" selected={w()!.shape === "straight"}>Straight</option><option value="tapered" selected={w()!.shape === "tapered"}>Tapered</option><option value="stepped" selected={w()!.shape === "stepped"}>Stepped</option></select></div>
                <F l="Unsupported length L" q="len" v={w()!.length} set={pos(length => putW(i(), { length }), "The length")} /></div>
              <div class="two"><F l="Root diameter A" q="len" v={w()!.root} set={pos(root => putW(i(), { root }), "The diameter")} /><F l="Tip diameter B" q="len" v={w()!.tip} set={pos(tip => putW(i(), { tip }), "The diameter")} /></div>
              <div class="two"><F l="Bore" q="len" v={w()!.bore} set={pos(bore => putW(i(), { bore }), "The bore")} /><Show when={w()!.shape === "stepped"} fallback={<div />}><F l="Step from the root" q="len" v={w()!.step} set={pos(step => putW(i(), { step }), "The step")} /></Show></div>
              <div class="two"><F l="Shielded length (no flow)" q="len" v={w()!.shield} set={pos(shield => putW(i(), { shield }), "The shielded length")} /><F l="Tip thickness (0 = not checked)" q="len" v={w()!.tip_t} set={pos(tip_t => putW(i(), { tip_t }), "The thickness")} /></div>
              <div class="two"><F l="Sensor: density in the bore" q="density" v={w()!.rho_s} set={pos(rho_s => putW(i(), { rho_s }), "The density")} /><F l="Sensor: mass at the tip" q="mass" v={w()!.sensor} set={pos(sensor => putW(i(), { sensor }), "The mass")} /></div>
              <h4>Mounting</h4>
              <div class="two"><div class="iprow"><label>Root</label><select class="twmount" onChange={e => putW(i(), { mount: e.currentTarget.value as Thermowell["mount"] })}><option value="welded" selected={w()!.mount === "welded"}>Welded or flanged (H_c)</option><option value="threaded" selected={w()!.mount === "threaded"}>Threaded (H_c, K_t 2.3)</option><option value="stiffness" selected={w()!.mount === "stiffness"}>A stiffness (beam model)</option></select></div>
                <Show when={w()!.mount === "stiffness"} fallback={<Show when={w()!.mount === "welded"} fallback={<div />}><F l="Fillet radius at the root" q="len" v={w()!.fillet} set={pos(fillet => putW(i(), { fillet }), "The radius")} /></Show>}><F l="Rotational stiffness (0 = rigid)" q="rstiff" v={w()!.mount_k} set={pos(mount_k => putW(i(), { mount_k }), "The stiffness")} /></Show></div>
              <div class="two"><Show when={w()!.mount === "stiffness"} fallback={<div />}><F l="Fillet radius at the root" q="len" v={w()!.fillet} set={pos(fillet => putW(i(), { fillet }), "The radius")} /></Show><Show when={w()!.shape === "stepped"} fallback={<div />}><F l="Fillet radius at the step" q="len" v={w()!.fillet_step} set={pos(fillet_step => putW(i(), { fillet_step }), "The radius")} /></Show></div>
              <h4>Material</h4>
              <div class="two"><F l="Elastic modulus (at temperature)" q="modulus" v={w()!.e} set={pos(e => putW(i(), { e }), "The modulus")} /><F l="Density" q="density" v={w()!.rho_m} set={pos(rho_m => putW(i(), { rho_m }), "The density")} /></div>
              <div class="two"><F l="Allowable stress S" q="stress" v={w()!.allow} set={pos(allow => putW(i(), { allow }), "The allowable")} /><F l="Fatigue limit S_f (cyclic)" q="stress" v={w()!.fatigue} set={pos(fatigue => putW(i(), { fatigue }), "The fatigue limit")} /></div>
              <div class="two"><F l="Modulus S_f is for, E_ref (0 = E)" q="modulus" v={w()!.e_ref} set={pos(e_ref => putW(i(), { e_ref }), "The modulus")} /><F l="Environment factor F_E" q="ratio" v={w()!.fe} set={fe => fe > 0 ? putW(i(), { fe }) : toast("F_E must be above 0.")} /></div>
              <h4>Flow</h4>
              <div class="two"><F l="Velocity" q="speed" v={w()!.velocity} set={pos(velocity => putW(i(), { velocity }), "The velocity")} /><F l="Viscosity" q="visc" v={w()!.visc} set={pos(visc => putW(i(), { visc }), "The viscosity")} /></div>
              <Show when={!w()!.node} fallback={<p class="muted small">Pressure and fluid density from the line at node {w()!.node}: checked in every operating case the model uses, with each element's line conditions there, and the worst governs (the pipe's contents density).</p>}>
                <div class="two"><F l="Fluid density" q="density" v={w()!.rho_f} set={pos(rho_f => putW(i(), { rho_f }), "The density")} /><F l="Pressure outside" q="press" v={w()!.pressure} set={pos(pressure => putW(i(), { pressure }), "The pressure")} /></div></Show>
              <h4>Coefficients and limits</h4>
              <div class="two"><div class="iprow"><label>Strouhal number</label><select class="twst" onChange={e => putW(i(), { st_auto: e.currentTarget.value === "auto" })}><option value="auto" selected={w()!.st_auto}>From the Reynolds number</option><option value="fixed" selected={!w()!.st_auto}>Your value</option></select></div><Show when={!w()!.st_auto} fallback={<div />}><F l="Strouhal number St" q="ratio" v={w()!.st} set={st => st > 0 && putW(i(), { st })} /></Show></div>
              <div class="two"><div class="iprow"><label>Frequency limit</label><select class="twrule" onChange={e => putW(i(), { rule: e.currentTarget.value as Thermowell["rule"] })}><option value="ptc" selected={w()!.rule === "ptc"}>Rules of ASME PTC 19.3 TW</option><option value="limit" selected={w()!.rule === "limit"}>Your limit</option></select></div><Show when={w()!.rule === "limit"} fallback={<div />}><F l="Limit on f_s / f_n" q="ratio" v={w()!.limit} set={limit => limit > 0 && putW(i(), { limit })} /></Show></div>
              <div class="two"><F l="Drag coefficient Cd" q="ratio" v={w()!.cd} set={pos(cd => putW(i(), { cd }), "Cd")} /><F l="Lift coefficient Cl" q="ratio" v={w()!.cl} set={pos(cl => putW(i(), { cl }), "Cl")} /></div>
              <div class="two"><F l="Fluctuating drag Cd′ (at 2 f_s)" q="ratio" v={w()!.cdi} set={pos(cdi => putW(i(), { cdi }), "Cd′")} /><F l="Added mass coefficient Ca" q="ratio" v={w()!.ca} set={pos(ca => putW(i(), { ca }), "Ca")} /></div>
              <div class="two"><F l="Damping ratio ζ" q="ratio" v={w()!.damping} set={pos(damping => putW(i(), { damping }), "The damping")} /><div /></div>
              <p class="muted small">Typical values: Cd 1.4, Cl 1, Cd′ 0.1, Ca 1, ζ 0.0005, F_E 1. The rules: f_s / f_n below 0.8 at a Scruton number over 2.5 and a Reynolds number below 10⁵; else below 0.4, or 0.6–0.8 too when the cyclic stress at the in-line resonance is within the fatigue limit. Check the coefficients, the allowable and the fatigue limit against your code edition and material.</p>
              <p class="ibtns"><button class="btn sm" onClick={() => { setList(list().filter((_, k) => k !== i())); setTwNo(Math.max(0, i() - 1)); }}>Remove this thermowell</button></p>
            </div>
            <div class="vright">
              <WellDrawing w={w()!} />
              <Show when={chk()} fallback={<p class="muted">Checking…</p>}>{c => <><h4>Frequencies over velocity</h4><FreqGraph w={w()!} c={c()} /><TwResults c={c()} w={w()!} /></>}</Show>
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
  return [() => <div>
    <p class="muted small">Wake frequency and stress check using the equations of ASME PTC 19.3 TW, the natural frequency from a beam model with shear; coefficients, allowables and fatigue limits are the user's inputs (check against your code edition).</p>
    <table class="tbl twrep"><thead><tr><th>Tag</th><th>Shape</th><th class="r">L ({unit("len")})</th><th class="r">A / B</th><th class="r">V ({unit("speed")})</th><th class="r">f_s (Hz)</th><th class="r">f_n (Hz)</th><th class="r">f_s/f_n</th><th class="r">Limit</th><th class="r">Steady VM ({unit("stress")})</th><th class="r">Cyclic</th><th class="r">Fatigue limit</th><th class="r">P rating ({unit("press")})</th><th>Result</th></tr></thead><tbody>
      <For each={l}>{(w, k) => { const c = cs[k()]; return <Show when={c}><tr><td>{w.name}{w.node ? ` (node ${w.node}${c!.case ? `, case ${c!.case} governs` : ""})` : ""}</td><td>{w.shape}</td><td class="r">{num(toU("len", w.length), 4)}</td><td class="r">{num(toU("len", w.root), 3)} / {num(toU("len", w.tip), 3)}</td><td class="r">{num(toU("speed", w.velocity), 3)}</td><td class="r">{num(c!.fs, 4)}</td><td class="r">{num(c!.fn_, 4)}</td><td class="r">{num(c!.ratio, 3)}</td><td class="r">{c!.band ? `${num(c!.upper, 2)}, not 0.4–0.6` : num(c!.upper, 2)}</td><td class="r">{num(toU("stress", c!.vm), 3)}</td><td class="r">{num(toU("stress", c!.cyclic), 3)}</td><td class="r">{num(toU("stress", c!.fatigue_allow), 3)}</td><td class="r">{num(toU("press", c!.p_rating), 4)}</td><td><Badge pass={twVerdict(c!)} /></td></tr></Show>; }}</For></tbody></table>
    <For each={l}>{(w, k) => { const c = cs[k()]; return <Show when={c && (c.notes.length || c.scope.length || twMissing(c).length)}><p class="muted small"><b>{w.name}:</b> {twVerdict(c!) === "not checked" ? `Not checked: ${twMissing(c!).join(" ")} ` : ""}{[...c!.notes, ...c!.scope].join(" ")}</p></Show>; }}</For></div>];
};

/** A thermowell's verdict (0.7.24): the engine's pass, or not checked (null) when a check could not
 *  be made; never a pass for want of an input. */
export const twVerdict = (c: ThermowellCheck): Verdict => c.pass === null ? "not checked" : c.pass;
const twMissing = (c: ThermowellCheck) => c.missing ?? [];

// What was checked (0.7.23): the thermowells whose check came back; 0.7.24: only those whose every
// check was made count as checked, the others are listed with what stopped them.
export const instrumentChecked = () => {
  const l = list(), cs = twChecks();
  const done = l.filter((_, k) => cs[k] && cs[k].pass !== null), notDone = l.map((w, k) => [w, cs[k]] as const).filter(([, c]) => c && c.pass === null);
  const ran = done.length ? [`Thermowells, using the equations of ASME PTC 19.3 TW: wake frequency, steady and cyclic stress and the pressure rating of ${done.map(w => w.name).join(", ")}; ${l.filter((_, k) => cs[k] && cs[k].pass === false).length} failing.`] : [];
  const not = [...notDone.map(([w, c]) => `Thermowell ${w.name} not checked: ${twMissing(c!).join(" ") || "a check could not be made."}`), ...(done.length || notDone.length ? ["Thermowells: the coefficients, allowables and fatigue limits are your inputs; check them against your code edition."] : [])];
  return { ran, not };
};
