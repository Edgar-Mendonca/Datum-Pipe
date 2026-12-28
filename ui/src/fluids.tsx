// Fluids (0.8.1): the fluids the instruments and hydraulics use, saved with the model. Water and
// steam come from the engine's IAPWS-IF97; a liquid or a gas from your own data. The state at a
// pressure and temperature is worked out by the engine (`fluid_state`): this page only shows it.
import { For, Show, createSignal, createEffect } from "solid-js";
import { Fluid, FluidState, invoke, num } from "./api";
import { model, act, toast } from "./store";
import { F, T } from "./props";
import { fmt } from "./units";

const list = () => model()?.fluids ?? [];
const setList = (l: Fluid[]) => act({ SetFluids: { list: l } });
const KINDS: [Fluid["kind"], string][] = [["water", "Water and steam (IAPWS-IF97)"], ["liquid", "Liquid (your data)"], ["gas", "Gas (ideal gas with Z)"]];
const fresh = (kind: Fluid["kind"]): Fluid => ({
  id: 0, kind, source: "",
  name: kind === "water" ? "Water and steam" : kind === "liquid" ? "Liquid" : "Gas",
  rho: 1000, pv: 0, pc: 0, mu: kind === "gas" ? 1.8e-5 : 1e-3, m: 0.028_96, k: 1.4, z: 1,
});

const [cur, setCur] = createSignal(0);
const [pAbs, setPAbs] = createSignal(10e5);
const [tK, setTK] = createSignal(273.15 + 180);
const [st, setSt] = createSignal<FluidState | string | null>(null);

export const FluidsPage = () => {
  const f = () => list()[Math.min(cur(), list().length - 1)];
  const put = (x: Partial<Fluid>) => { const i = list().indexOf(f()!); setList(list().map((y, k) => k === i ? { ...y, ...x } : y)); };
  const add = (kind: Fluid["kind"]) => { setList([...list(), fresh(kind)]); setCur(list().length); };
  const remove = () => { const i = list().indexOf(f()!); setList(list().filter((_, k) => k !== i)); setCur(Math.max(0, i - 1)); };
  // The state, from the engine, whenever the fluid or the conditions change.
  createEffect(() => {
    const x = f(), p = pAbs(), t = tK();
    if (!x) { setSt(null); return; }
    invoke<FluidState>("fluid_state", { fluid: x, p, t }).then(setSt).catch(e => setSt(String(e)));
  });
  const pos = (v: number, what: string, set: () => unknown) => v > 0 ? set() : toast(`${what} must be more than 0.`);
  return <div class="fluidpage">
    <p class="muted small">The fluids the instrument modules and the hydraulics use, saved with the model. Water and steam are calculated using the equations of IAPWS-IF97 (IAPWS R7-97(2012)), with the viscosity of IAPWS R12-08 (industrial form); a liquid takes your data; a gas is an ideal gas with your compressibility factor Z. Pressures here are absolute.</p>
    <p class="ibtns"><button class="btn sm fadd" onClick={() => add("water")}>Add water and steam</button><button class="btn sm" onClick={() => add("liquid")}>Add a liquid</button><button class="btn sm" onClick={() => add("gas")}>Add a gas</button></p>
    <Show when={f()} fallback={<div class="emptypage"><b>No fluids yet</b><span>Add water and steam, a liquid or a gas. Each module will take its fluid from this list.</span></div>}>{x => <>
      <div class="ctabs"><For each={list()}>{(y, k) => <button classList={{ on: y === x() }} onClick={() => setCur(k())}><b>{y.name}</b><small>{KINDS.find(z => z[0] === y.kind)?.[1]}</small></button>}</For></div>
      <div class="vgrid">
        <div class="vleft">
          <h4>Fluid</h4>
          <div class="two"><T l="Name" v={x().name} set={name => put({ name })} /><div class="iprow"><label>Kind</label><select class="fkind" onChange={e => put({ kind: e.currentTarget.value as Fluid["kind"] })}><For each={KINDS}>{([k, l]) => <option value={k} selected={x().kind === k}>{l}</option>}</For></select></div></div>
          <Show when={x().kind === "liquid"}>
            <div class="two"><F l="Density" q="density" v={x().rho} set={rho => pos(rho, "The density", () => put({ rho }))} /><F l="Viscosity" q="visc" v={x().mu} set={mu => pos(mu, "The viscosity", () => put({ mu }))} /></div>
            <div class="two"><F l="Vapour pressure (absolute; 0: not given)" q="press" v={x().pv} set={pv => put({ pv: Math.max(0, pv) })} /><F l="Critical pressure (absolute; 0: not given)" q="press" v={x().pc} set={pc => put({ pc: Math.max(0, pc) })} /></div>
            <p class="muted small">A liquid's density and viscosity are taken as they are at every state: give them at the flowing temperature. The vapour pressure is for the cavitation and flashing checks.</p>
          </Show>
          <Show when={x().kind === "gas"}>
            <div class="two"><F l="Molar mass" q="molar" v={x().m} set={m => pos(m, "The molar mass", () => put({ m }))} /><F l="Viscosity" q="visc" v={x().mu} set={mu => pos(mu, "The viscosity", () => put({ mu }))} /></div>
            <div class="two"><F l="Ratio of specific heats k" q="ratio" v={x().k} set={k => k > 1 && k < 2 ? put({ k }) : toast("k is between 1 and 2.")} /><F l="Compressibility factor Z" q="ratio" v={x().z} set={z => pos(z, "Z", () => put({ z }))} /></div>
            <p class="muted small">ρ = p M / (Z R T); speed of sound √(k Z R T / M), R the molar gas constant over M.</p>
          </Show>
          <Show when={x().kind === "water"}><p class="muted small">Every property from IAPWS-IF97 at the state: compressed liquid (region 1), steam (region 2), the dense region near the critical point (region 3, its density solved from the pressure), and steam above 800 °C (region 5), from 0 °C to 2000 °C and up to 100 MPa (50 MPa above 800 °C). Help › Verification checks them against IAPWS's own values.</p></Show>
          <div class="iprow"><label>Source of the data</label><input class="fsrc" value={x().source} placeholder="not stated" onChange={e => put({ source: e.currentTarget.value.trim() })} /></div>
          <p class="ibtns"><button class="btn sm" onClick={remove}>Remove this fluid</button></p>
        </div>
        <div class="vright">
          <h4>State</h4>
          <div class="two"><F l="Pressure (absolute)" q="press" v={pAbs()} set={v => pos(v, "The pressure", () => setPAbs(v))} /><F l="Temperature" q="temp" v={tK()} set={v => pos(v, "The temperature", () => setTK(v))} /></div>
          <Show when={st()}>{s => typeof s() === "string" ? <p class="badline fstate">{s() as string}</p> : (() => { const y = s() as FluidState; return <>
            <table class="vmini fstate"><tbody>
              <tr><td>Phase</td><td class="r">{y.phase}</td></tr>
              <tr><td>Density</td><td class="r">{fmt("density", y.rho, 6)}</td></tr>
              <tr><td>Specific volume</td><td class="r">{fmt("spvol", 1 / y.rho, 6)}</td></tr>
              <tr><td>Dynamic viscosity</td><td class="r">{fmt("visc", y.mu, 6)}</td></tr>
              <Show when={y.cp > 0}><tr><td>Specific heat cp</td><td class="r">{fmt("sheat", y.cp, 6)}</td></tr><tr><td>k = cp/cv</td><td class="r">{num(y.k, 5)}</td></tr><tr><td>Speed of sound</td><td class="r">{fmt("speed", y.w, 6)}</td></tr></Show>
              <Show when={x().kind === "water"}><tr><td>Specific enthalpy</td><td class="r">{fmt("enthalpy", y.h, 6)}</td></tr><tr><td>Specific entropy</td><td class="r">{fmt("sheat", y.s, 6)}</td></tr></Show>
              <Show when={y.pv > 0}><tr><td>{x().kind === "water" ? "Saturation pressure at this temperature" : "Vapour pressure"}</td><td class="r">{fmt("press", y.pv, 6)}</td></tr></Show>
              <Show when={y.tsat > 0}><tr><td>Saturation temperature at this pressure</td><td class="r">{fmt("temp", y.tsat, 6)}</td></tr></Show>
              <Show when={y.m > 0}><tr><td>Compressibility factor Z</td><td class="r">{num(y.z, 5)}</td></tr></Show>
            </tbody></table>
            <For each={y.notes}>{n => <p class="warnline small">{n}</p>}</For>
          </>; })()}</Show>
        </div>
      </div>
    </>}</Show>
  </div>;
};
