// Display units. The engine and the file use SI base units (m, kg, N, Pa, K); the engine also sends
// how every quantity is shown in SI and US units (crates/core/src/units.rs, from Datum Calc's unit
// table), so this file holds no conversion factors of its own: it only applies them.
import { createSignal } from "solid-js";
import { out } from "./store";
import { num, parseNum, Shown, Typed } from "./api";

export type Q = "coord" | "len" | "disp" | "rot" | "force" | "moment" | "stress" | "press" | "wpress" | "modulus" | "temp" | "dtemp" | "density" | "expansion" | "mass" | "wlen" | "tstiff" | "rstiff" | "radius" | "ratio" | "mflow" | "area" | "speed" | "vol" | "uweight" | "visc" | "freq" | "inertia" | "spvol" | "enthalpy" | "sheat" | "molar";

const [tables, setTables] = createSignal<[Shown[], Shown[]] | null>(null);
let typedUnits: Typed[] = [];
export const setUnitTable = (t: [Shown[], Shown[], Typed[]?]) => { setTables([t[0], t[1]]); typedUnits = t[2] ?? []; };

const row = (q: Q, us?: boolean): Shown => {
  const t = tables(); const sys = us ?? out()?.m.units === "US";
  return t?.[sys ? 1 : 0].find(s => s.q === q) ?? { q, label: "", factor: 1, offset: 0 };
};

/** SI value → display value. */
export const toU = (q: Q, v: number) => { const r = row(q); return v / r.factor - r.offset; };
/** Display value → SI value. */
export const fromU = (q: Q, v: number) => { const r = row(q); return (v + r.offset) * r.factor; };
export const unit = (q: Q, us?: boolean) => row(q, us).label;
/** A value with its unit, for labels. */
export const fmt = (q: Q, v: number, sig = 4) => `${num(toU(q, v), sig)}${unit(q) ? " " + unit(q) : ""}`;
/** A temperature difference or rise has no offset. */
export const fmtD = (q: Q, v: number, sig = 4) => `${num(v / row(q).factor, sig)}${unit(q) ? " " + unit(q) : ""}`;

/** A value as a person types it, in the display unit of `q`: a plain number ("20"), or numbers with
 *  units, added up ("20 ft", "6 in", "3' 6\"", "3'-6\"", "1 ft 6 in", "150 mm", "3.5 bar", "300 °F").
 *  0.7.20: a dash between feet and inches is a separator and a bare number after feet is inches
 *  ("3'-6\"" and "3' 6" are 3.5 ft); a sign in front is the whole value's ("-3'-6\"" is −3.5 ft);
 *  ".5 in" and "1e+3 mm" are read. The units and their factors come from the engine's unit table.
 *  Gives the value in display units, or a reason it cannot be read. */
export const parseQ = (s: string, q: Q): number | string => {
  const plain = parseNum(s);
  if (plain !== null) return plain;
  let t = s.trim().replace(/[′’']/g, " ft ").replace(/[″”"]/g, " in ").replace(/[−–]/g, "-").trim();
  const neg = /^-/.test(t); if (neg || t.startsWith("+")) t = t.slice(1).trim();
  t = t.replace(/(?<![a-z])(ft|feet|foot)\s*-\s*(?=[\d.])/gi, "$1 ");
  const parts = [...t.matchAll(/((?:\d[\d.,]*|\.\d+)(?:[eE][+-]?\d+)?)\s*([^\d\s.+-][^\d\s]*)?/g)];
  if (!parts.length || parts.map(p => p[0]).join("").replace(/\s/g, "") !== t.replace(/\s/g, "")) return `“${s}” is not a number.`;
  const r = row(q);
  const find = (sym: string) => typedUnits.find(x => x.sym === sym) ?? typedUnits.find(x => x.sym.toLowerCase() === sym.toLowerCase());
  let si = 0, prev = "";
  for (const [, n, sym0] of parts) {
    const v = parseNum(n);
    if (v === null) return `“${s}” is not a number.`;
    // A bare number after feet is inches.
    const sym = sym0 ?? (/^(ft|feet|foot)$/i.test(prev) ? "in" : undefined);
    prev = sym ?? "";
    const sv = neg ? -v : v;
    if (!sym) { si += fromU(q, sv); continue; }
    const u = find(sym);
    if (!u) return `“${sym}” is not a unit Datum Pipe knows.`;
    if (r.dim && u.dim.some((d, i) => d !== r.dim![i])) return `“${sym}” is not a unit of ${QNAME[q] ?? "this value"}.`;
    si += sv * u.factor + (parts.length === 1 ? u.offset : 0);
  }
  return toU(q, si);
};
const QNAME: Partial<Record<Q, string>> = { coord: "length", len: "length", disp: "length", radius: "length", force: "force", moment: "moment", stress: "stress", press: "pressure", wpress: "pressure", temp: "temperature", mass: "mass", density: "density", wlen: "load per length", tstiff: "stiffness", rot: "angle", mflow: "mass flow", area: "area", speed: "speed" };
