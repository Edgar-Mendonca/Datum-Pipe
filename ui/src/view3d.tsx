// The 3D view (three.js, MIT): the piping at its true diameter from the engine's analysis geometry
// (bends as arcs), insulation as a translucent sleeve, valves, flanges, reducers, tees, support and
// nozzle symbols, node numbers; orbit, pan, zoom, fit and the standard views; click to select (the
// table follows). After an analysis: colours by stress ratio with a legend, and the deformed shape
// with a scale, animated between installed and operating. The window draws what the engine gives:
// positions, arcs and results all come from it.
import { onMount, onCleanup, createEffect, createSignal, on, Show, For } from "solid-js";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { RoomEnvironment } from "three/examples/jsm/environments/RoomEnvironment.js";
import { RoundedBoxGeometry } from "three/examples/jsm/geometries/RoundedBoxGeometry.js";
import { Geom, Model, Seg, V3, num } from "./api";
import { out, model, sel, setSel, opts, themeTick, openMenu, act, Item, note } from "./store";
import { cardOpen } from "./tree";
import { C, setFit, setStdView, SUPPORTS } from "./cmds";
import { COMPS, compFrom, compKey } from "./table";
import { results, stale, show, curCase, segRatios, setShowPart, modeNo, setModeNo, colourBy, setColourBy, drawMode, setDrawMode, setCaseId, ColourBy, speed, setSpeed } from "./rstate";
import { fmt } from "./units";

type Vec = [number, number, number];
const sub = (a: Vec, b: Vec): Vec => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const addv = (a: Vec, b: Vec): Vec => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const mul = (a: Vec, s: number): Vec => [a[0] * s, a[1] * s, a[2] * s];
const cross = (a: Vec, b: Vec): Vec => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const len = (a: Vec) => Math.hypot(a[0], a[1], a[2]);
const unitv = (a: Vec): Vec => { const n = len(a); return n > 0 ? mul(a, 1 / n) : [0, 0, 0]; };
const V = (a: Vec) => new THREE.Vector3(a[0], a[1], a[2]);
const IDENTITY = new THREE.Matrix4();

/** A point along a segment at fraction s, and the direction there (the engine's arc rule). */
export const segAt = (g: Geom, s: Seg, f: number): [Vec, Vec] => {
  const pa = g.points[s.a].p as Vec, pb = g.points[s.b].p as Vec;
  if (s.shape.kind === "straight") return [addv(pa, mul(sub(pb, pa), f)), unitv(sub(pb, pa))];
  const { centre, normal, r, angle } = s.shape as { centre: Vec; normal: Vec; r: number; angle: number };
  const ra = unitv(sub(pa, centre)), t0 = cross(normal, ra), phi = angle * f;
  const rp = addv(mul(ra, Math.cos(phi)), mul(t0, Math.sin(phi)));
  return [addv(centre, mul(rp, r)), unitv(cross(normal, rp))];
};

/** Stress ratio colours: blue (low) to red (1.0), magenta above; or viridis. */
export const ratioColour = (r: number, scheme = opts().contours) => {
  // No check (−1) or not checked (NaN, 0.7.24): grey, never a colour of the scale.
  if (!(r >= 0)) return "#9AA5B1";
  if (r > 1) return "#B0127A";
  const stops = scheme === "viridis" ? ["#440154", "#3B528B", "#21918C", "#5DC863", "#FDE725"] : ["#2B6FD6", "#2BB3D6", "#3BB273", "#E3B505", "#D64545"];
  const k = Math.min(stops.length - 1, Math.floor(r * stops.length));
  return stops[k];
};

const css = (v: string) => getComputedStyle(document.documentElement).getPropertyValue(v).trim() || "#fff";

class ArcCurve extends THREE.Curve<THREE.Vector3> {
  constructor(private f: (t: number) => Vec) { super(); }
  getPoint(t: number, target = new THREE.Vector3()) { const p = this.f(t); return target.set(p[0], p[1], p[2]); }
}

let fitNow: () => void = () => {};

/** The family's colour-blind-safe series colours (FAMILY §7, Okabe-Ito). */
const SERIES = ["#0072B2", "#E69F00", "#009E73", "#D55E00", "#CC79A7", "#56B4E9", "#F0E442", "#000000"];
/** Colour by a property (0.6.4): each segment's category and the legend's rows. Temperatures are
 *  ordered and coloured cold to hot; the rest take the series colours in the model's order. */
export const categories = (m: Model | undefined, g: Geom | null | undefined, cb: string): { colourOf: (si: number) => string; items: [string, string][] } | null => {
  if (!m || !g || !["size", "material", "cond", "temp", "soil"].includes(cb)) return null;
  const el = new Map(m.elements.map(e => [e.id, e]));
  const key = (si: number): string => {
    const sg = g.segs[si];
    if (cb === "size") return m.pipes.find(p => p.id === sg.pipe)?.name ?? "?";
    if (cb === "material") return m.materials.find(x => x.id === sg.material)?.name.split(",")[0] ?? "?";
    if (cb === "cond") return m.conds.find(x => x.id === sg.cond)?.name ?? "?";
    if (cb === "temp") { const c = m.conds.find(x => x.id === sg.cond); return c ? `${fmt("temp", c.t[0])}` : "?"; }
    const s = el.get(sg.element)?.soil; return s ? `Buried in ${m.soils?.find(x => x.id === s)?.name ?? "soil"}` : "Above ground";
  };
  const keys = g.segs.map((_, si) => key(si));
  let order = [...new Set(keys)];
  if (cb === "temp") { const tOf = (k: string) => m.conds.find(c => fmt("temp", c.t[0]) === k)?.t[0] ?? 0; order = order.sort((a, b) => tOf(a) - tOf(b)); }
  const colour = new Map(order.map((k, i) => [k, cb === "temp" ? ratioColour(order.length > 1 ? i / (order.length - 1) : 0.5) : cb === "soil" && k === "Above ground" ? "#9AA5B1" : SERIES[i % SERIES.length]]));
  return { colourOf: si => colour.get(keys[si])!, items: order.map(k => [k, colour.get(k)!]) };
};

/** Drawn again from nothing when the graphics card resets and WebGL does not come back by itself
 *  (a driver update, sleep; 0.7.1: the view stayed black until another view was opened). */
const [glGen, setGlGen] = createSignal(1);
export const View3D = () => <Show when={glGen()} keyed>{_ => <View3DInner />}</Show>;

const View3DInner = () => {
  let host!: HTMLDivElement, labels!: HTMLDivElement;
  let renderer: THREE.WebGLRenderer | null = null;
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(35, 1, 0.01, 1e5);
  let controls: OrbitControls | null = null;
  let group = new THREE.Group();
  let pickables: THREE.Object3D[] = [];
  let anim = 0, animT = 0, modeShown = false;
  /** Vertices to move for the deformed shape: [attribute, base positions, displacement per vertex]. */
  let deform: [THREE.BufferAttribute, Float32Array, Float32Array][] = [];
  let ampl = 1;
  let failed = false;
  let dark = false;
  // The look (0.7.3): a soft room's light reflected by the steel (set once the renderer exists), a
  // low sky light and a key light from over the viewer's shoulder, a ground that shades from light
  // to a little darker towards the bottom, and dark outlines round every solid.
  const sky = new THREE.HemisphereLight(0xffffff, 0x8899aa, 0.55);
  scene.add(sky);
  let roomLight: THREE.Texture | null = null;
  const sun = new THREE.DirectionalLight(0xffffff, 1.1);
  sun.position.set(-2, 4, 3);
  camera.add(sun);
  scene.add(camera);
  let bgKey = "";
  /** The ground: a vertical shade in the theme's colours, made again only when the theme changes. */
  const ground = () => {
    const [top, bot] = dark ? ["#1B2633", "#0C121A"] : ["#FFFFFF", "#DCE2E7"];
    if (bgKey === top + bot) return;
    bgKey = top + bot;
    const c = document.createElement("canvas"); c.width = 2; c.height = 256;
    const x = c.getContext("2d")!, gr = x.createLinearGradient(0, 0, 0, 256);
    gr.addColorStop(0, top); gr.addColorStop(0.55, top); gr.addColorStop(1, bot);
    x.fillStyle = gr; x.fillRect(0, 0, 2, 256);
    (scene.background as THREE.Texture | null)?.dispose?.();
    const t = new THREE.CanvasTexture(c); t.colorSpace = THREE.SRGBColorSpace; scene.background = t;
  };
  /** Outlines: each solid drawn again from behind, pushed out by a pixel and a half on screen, in
   *  the ink colour (the way drawings show a part's edges). `px` is that push in clip units. */
  const px = { value: new THREE.Vector2(0.002, 0.003) };
  const outlineMat = (color: string) => {
    const m = new THREE.MeshBasicMaterial({ color: new THREE.Color(color), side: THREE.BackSide });
    m.onBeforeCompile = sh => {
      sh.uniforms.uPx = px;
      sh.vertexShader = sh.vertexShader.replace("#include <common>", "#include <common>\nuniform vec2 uPx;").replace("#include <project_vertex>", `#include <project_vertex>
  vec2 dn = (projectionMatrix * modelViewMatrix * vec4(normal, 0.0)).xy;
  if (length(dn) > 1e-6) gl_Position.xy += normalize(dn) * uPx * gl_Position.w;`);
    };
    return m;
  };
  // The floor grid (after Datum Mesh): big squares with small ones inside, sized to the zoom,
  // centred under what the view looks at and fading out round it; made again only when its squares'
  // size or place changes. It lies just under the lowest pipe.
  const floorGrp = new THREE.Group();
  scene.add(floorGrp);
  let floorY = 0, floorL = 10, floorKey = "", floorOn = false;
  const nice = (v: number) => { const p = 10 ** Math.floor(Math.log10(v)), k = v / p; return (k <= 1 ? 1 : k <= 2 ? 2 : k <= 5 ? 5 : 10) * p; };
  const adaptFloor = () => {
    floorGrp.visible = floorOn;
    if (!floorOn) return;
    const t = controls?.target ?? new THREE.Vector3(), d = Math.max(camera.position.distanceTo(t), 1e-3);
    const minor = nice(d / 12), mant = Math.round(minor / 10 ** Math.floor(Math.log10(minor) + 1e-9)), major = minor * (mant === 5 ? 10 : 5);
    const R = Math.ceil(Math.min(Math.max(floorL * 0.8, d * 1.6), d * 4) / major) * major, Rm = Math.min(R, d * 1.1);
    const cx = Math.round(t.x / major) * major, cz = Math.round(t.z / major) * major;
    const bgc = dark ? "#121A24" : "#F4F6F8", c2 = dark ? "#3A4A5C" : css("--line3");
    const key = `${minor}|${cx}|${cz}|${R}|${floorY}|${bgc}|${c2}`;
    if (key === floorKey) return;
    floorKey = key;
    floorGrp.children.forEach(o => { const x = o as THREE.LineSegments; x.geometry.dispose(); (x.material as THREE.Material).dispose(); });
    floorGrp.clear();
    const bg = new THREE.Color(bgc), cMin = new THREE.Color(c2).lerp(bg, 0.68), cMaj = new THREE.Color(c2).lerp(bg, 0.3);
    const pos: number[] = [], col: number[] = [];
    // A line in short pieces, each faded by its distance from the centre (out to `reach`).
    const seg = (a: [number, number], b: [number, number], c: THREE.Color, reach: number) => {
      const k = 16;
      for (let i = 0; i < k; i++) for (const u of [i / k, (i + 1) / k]) {
        const x = a[0] + (b[0] - a[0]) * u, z = a[1] + (b[1] - a[1]) * u, f = Math.min(1, Math.hypot(x - cx, z - cz) / reach) ** 1.5, cc = c.clone().lerp(bg, f);
        pos.push(x, floorY, z); col.push(cc.r, cc.g, cc.b);
      }
    };
    const nm = Math.ceil(Rm / minor), nM = Math.round(R / major), per = Math.round(major / minor);
    for (let i = -nm; i <= nm; i++) {
      if (i % per === 0) continue;
      const v = i * minor;
      seg([cx + v, cz - Rm], [cx + v, cz + Rm], cMin, Rm); seg([cx - Rm, cz + v], [cx + Rm, cz + v], cMin, Rm);
    }
    for (let i = -nM; i <= nM; i++) {
      const v = i * major;
      seg([cx + v, cz - R], [cx + v, cz + R], cMaj, R); seg([cx - R, cz + v], [cx + R, cz + v], cMaj, R);
    }
    const g = new THREE.BufferGeometry();
    g.setAttribute("position", new THREE.BufferAttribute(new Float32Array(pos), 3));
    g.setAttribute("color", new THREE.BufferAttribute(new Float32Array(col), 3));
    floorGrp.add(new THREE.LineSegments(g, new THREE.LineBasicMaterial({ vertexColors: true })));
  };
  // The view cube (after Datum Mesh): turns with the view; a click on a face looks from that side.
  let cubeEl: SVGSVGElement | undefined;
  const FACES: [string, Vec][] = [["Front", [0, 0, 1]], ["Back", [0, 0, -1]], ["Right", [1, 0, 0]], ["Left", [-1, 0, 0]], ["Top", [0, 1, 0]], ["Bottom", [0, -1, 0]]];
  const turnCube = () => {
    if (!cubeEl) return;
    const e = camera.matrixWorldInverse.elements, R = (i: number, j: number) => e[j * 4 + i];
    const rot = (v: number[]) => [0, 1, 2].map(i => R(i, 0) * v[0] + R(i, 1) * v[1] + R(i, 2) * v[2]);
    const order: [number, SVGGElement][] = [];
    FACES.forEach(([name, n]) => {
      const g = cubeEl!.querySelector(`[data-face="${name}"]`) as SVGGElement; if (!g) return;
      const a = n.findIndex(c => c !== 0), [u, w] = [0, 1, 2].filter(i => i !== a);
      const pts = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([p, q]) => { const v = [0, 0, 0]; v[a] = n[a]; v[u] = p; v[w] = q; const r = rot(v); return `${(32 + 17 * r[0]).toFixed(1)},${(32 - 17 * r[1]).toFixed(1)}`; });
      const depth = rot(n)[2];
      g.style.display = depth > 0.02 ? "" : "none";
      g.querySelector("polygon")!.setAttribute("points", pts.join(" "));
      const t = g.querySelector("text")!, c = rot(n); t.setAttribute("x", (32 + 17 * c[0]).toFixed(1)); t.setAttribute("y", (34.5 - 17 * c[1]).toFixed(1));
      t.style.opacity = String(Math.min(1, depth * 1.6));
      order.push([depth, g]);
    });
    order.sort((x, y) => x[0] - y[0]).forEach(([, g]) => cubeEl!.appendChild(g));
  };

  const draw = () => {
    if (!renderer) return;
    if (deform.length && (show().anim || modeShown)) {
      // A load case swings between installed and operating; a mode about the still position.
      const f = modeShown ? Math.sin(animT * 1.6) : 0.5 - 0.5 * Math.cos(animT);
      for (const [attr, base, dv] of deform) { const a = attr.array as Float32Array; for (let i = 0; i < a.length; i++) a[i] = base[i] + f * ampl * dv[i]; attr.needsUpdate = true; }
    }
    clip(); camera.updateMatrixWorld(); turnCube(); adaptFloor();
    renderer.render(scene, camera);
    placeLabels();
  };
  /** The camera's near and far planes follow its distance (0.7.21): set once by Fit, zooming in on a
   *  large model cut the pipe away (near was a thousandth of the whole model's distance). */
  let modelC = new THREE.Vector3(), modelR = 1;
  const clip = () => {
    const t = controls?.target ?? new THREE.Vector3(), dist = Math.max(camera.position.distanceTo(t), 1e-4);
    const far = Math.max(dist * 6, camera.position.distanceTo(modelC) + modelR * 2, 1);
    const near = Math.max(dist / 1000, far / 1e6, 1e-4);
    if (Math.abs(camera.near - near) > near * 1e-3 || Math.abs(camera.far - far) > far * 1e-3) { camera.near = near; camera.far = far; camera.updateProjectionMatrix(); }
    host.dataset.near = String(camera.near); host.dataset.camDist = String(dist);
  };
  // ---------- node numbers (0.7.21): every node's label, decluttered on screen ----------
  /** Each label: its node, place and width on screen, and its element once it has been shown (made
   *  then, so a large model does not carry thousands of them). */
  type Lbl = { el: HTMLElement | null; n: number; p: THREE.Vector3; w: number; on: boolean };
  let lbls: Lbl[] = [], lblH = 15, lblKey = "", lblT = 0, lblLast = 0, selNodeN = -1;
  const lblEl = (L: Lbl) => {
    if (!L.el) { const el = document.createElement("div"); el.className = "nlabel" + (L.n === selNodeN ? " on" : ""); el.textContent = String(L.n); el.dataset.n = String(L.n); labels.append(el); L.el = el; }
    return L.el;
  };
  /** Labels always shown: the selected item's nodes. */
  let lblAlways = new Set<number>();
  const pv = new THREE.Vector3();
  const toScreen = (p: THREE.Vector3, w: number, h: number): [number, number, number] | null => {
    pv.copy(p).project(camera);
    if (pv.z >= 1 || pv.z <= -1 || pv.x < -1.05 || pv.x > 1.05 || pv.y < -1.05 || pv.y > 1.05) return null;
    return [(pv.x + 1) / 2 * w, (1 - pv.y) / 2 * h, pv.z];
  };
  /** Each frame: the labels shown follow the view; which are shown is decided as the view settles. */
  const placeLabels = () => {
    const w = renderer?.domElement.clientWidth || host.clientWidth, h = host.clientHeight;
    for (const L of lbls) {
      if (!L.on || !L.el) continue;
      const s = toScreen(L.p, w, h);
      if (!s) { L.el.style.display = "none"; continue; }
      L.el.style.display = "";
      L.el.style.transform = `translate(${s[0] + 6}px, ${s[1] - 16}px)`;
    }
    declutterSoon();
  };
  /** At most one pass every 120 ms, and one after the last change. */
  const declutterSoon = (now = false) => {
    if (now) { clearTimeout(lblT); lblT = 0; lblKey = ""; declutter(); return; }
    if (lblT) return;
    lblT = window.setTimeout(() => { lblT = 0; lblLast = performance.now(); declutter(); }, Math.max(0, 120 - (performance.now() - lblLast)));
  };
  /** The pipe as chords for the labels' line of sight: [ax, ay, az, bx, by, bz, radius] each. */
  let chords = new Float32Array(0);
  /** Whether pipe nearer the camera than `p` (by more than `tol`) hides it. */
  const hidden = (p: THREE.Vector3, tol: number) => {
    const c = camera.position, dx = p.x - c.x, dy = p.y - c.y, dz = p.z - c.z, a = dx * dx + dy * dy + dz * dz, L = Math.sqrt(a);
    if (L <= tol) return false;
    for (let i = 0; i < chords.length; i += 7) {
      const ax = chords[i], ay = chords[i + 1], az = chords[i + 2], ex = chords[i + 3] - ax, ey = chords[i + 4] - ay, ez = chords[i + 5] - az, rr = chords[i + 6];
      // Closest points of the sight line c→p (s) and the chord a→b (t), clamped (after Ericson).
      const rx = c.x - ax, ry = c.y - ay, rz = c.z - az;
      const e = ex * ex + ey * ey + ez * ez, f = ex * rx + ey * ry + ez * rz, cc = dx * rx + dy * ry + dz * rz, b = dx * ex + dy * ey + dz * ez;
      const den = a * e - b * b;
      let s = den > 1e-12 * a * e ? Math.min(1, Math.max(0, (b * f - cc * e) / den)) : 0;
      let t = e > 0 ? (b * s + f) / e : 0;
      if (t < 0) { t = 0; s = Math.min(1, Math.max(0, -cc / a)); } else if (t > 1) { t = 1; s = Math.min(1, Math.max(0, (b - cc) / a)); }
      if (s * L > L - tol) continue;
      const qx = c.x + dx * s - (ax + ex * t), qy = c.y + dy * s - (ay + ey * t), qz = c.z + dz * s - (az + ez * t);
      if (qx * qx + qy * qy + qz * qz < rr * rr) return true;
    }
    return false;
  };
  /** Which labels show: the selected item's always, then the nearest first, each only where it
   *  overlaps no label already placed and no pipe stands in front of its node. */
  const declutter = () => {
    if (!renderer || !lbls.length) return;
    const w = renderer.domElement.clientWidth || host.clientWidth, h = host.clientHeight;
    camera.updateMatrixWorld();
    const key = camera.matrixWorld.elements.join(",") + camera.projectionMatrix.elements.join(",") + w + "," + h;
    if (key === lblKey) return;
    lblKey = key;
    const cand: [Lbl, number, number, number][] = [];
    for (const L of lbls) { const s = toScreen(L.p, w, h); if (s) cand.push([L, s[0] + 6, s[1] - 16, L.p.distanceToSquared(camera.position)]); }
    cand.sort((x, y) => (+lblAlways.has(y[0].n) - +lblAlways.has(x[0].n)) || x[3] - y[3]);
    const CELL = 48, grid = new Map<number, number[][]>(), on = new Set<Lbl>();
    const cells = (x: number, y: number, ww: number) => { const out: number[] = []; for (let i = Math.floor(x / CELL); i <= Math.floor((x + ww) / CELL); i++) for (let j = Math.floor(y / CELL); j <= Math.floor((y + lblH) / CELL); j++) out.push(i * 100003 + j); return out; };
    let tests = 0;
    for (const [L, x, y] of cand) {
      const always = lblAlways.has(L.n), r = [x - 1, y - 1, x + L.w + 1, y + lblH + 1], ks = cells(r[0], r[1], L.w + 2);
      if (!always) {
        if (x + L.w < 0 || y + lblH < 0 || x > w || y > h) continue;
        if (ks.some(k => grid.get(k)?.some(q => r[0] < q[2] && q[0] < r[2] && r[1] < q[3] && q[1] < r[3]))) continue;
        if (++tests > 1500 || hidden(L.p, Math.max(lblTol.get(L.n) ?? 0, 1e-3))) continue;
      }
      on.add(L);
      for (const k of ks) { const l = grid.get(k); if (l) l.push(r); else grid.set(k, [r]); }
      lblEl(L).style.transform = `translate(${x}px, ${y}px)`;
    }
    for (const L of lbls) { const v = on.has(L); if (v) L.el!.style.display = ""; else if (L.on && L.el) L.el.style.display = "none"; L.on = v; }
    host.dataset.labels = String(on.size);
  };
  /** How far behind pipe a node may be and still count as seen: the pipe's own size there. */
  let lblTol = new Map<number, number>();

  /** The pipe's tubes kept from one build to the next (0.7.2): a change of colour, case or
   *  selection redraws without making a single tube again; an edit makes only the tubes it moved.
   *  Tubes that move with the deformed shape are made fresh, as their vertices are changed. */
  let geoCache = new Map<string, THREE.BufferGeometry>();
  /** One build per frame, however many of its inputs change together (0.7.2: an edit built the
   *  scene twice, once for the new model and again as its results went out of date). */
  let pendingBuild = 0;
  const later = () => { if (!pendingBuild) pendingBuild = requestAnimationFrame(() => { pendingBuild = 0; build(); }); };
  /** Builds the scene from the engine's geometry, the selection and the results. */
  const build = () => {
    const o = out(), m = model(); if (!o || !m) return;
    scene.remove(group); group.traverse(x => { const mm = x as THREE.Mesh; if (!mm.geometry?.userData.kept) mm.geometry?.dispose?.(); }); group = new THREE.Group(); scene.add(group);
    const lastGeo = geoCache; geoCache = new Map(); drawn = {};
    let made = 0;
    pickables = []; deform = []; labels.innerHTML = ""; lbls = []; lblKey = ""; selGrp = null; nodeInfo = new Map(); lblTol = new Map(); chords = new Float32Array(0);
    // The ground follows the theme (Light, Dark or Auto, which follows Windows), and nothing
    // else: 0.6.4 turned the view navy whenever results were coloured, which read as the window
    // going dark by itself once a model was analysed (0.7.1, the owner).
    dark = document.documentElement.dataset.theme === "dark"; host?.classList.toggle("dark", dark);
    if (renderer) renderer.setClearColor(new THREE.Color(css("--bg2")));
    ground(); floorOn = false;
    const g = o.geom; if (!g || !g.segs.length) { for (const gg of lastGeo.values()) gg.dispose(); draw(); return; }
    const res = results() && !stale() ? results() : null;
    const c = res ? curCase() : null;
    // A natural mode, when one is chosen, replaces the case's shape (and is always drawn moving).
    const md = res && modeNo() !== null ? res.modes?.[modeNo()!] ?? null : null;
    modeShown = !!md;
    // Only a shape with one movement for every point of this geometry (0.7.19): results of another
    // model must never be drawn on this one, nor index past its points.
    const dsrc0 = md ? md.shape : c?.disp ?? null;
    const dsrc = dsrc0 && dsrc0.length === g.points.length ? dsrc0 : null;
    // Colour by (0.6.4): a result needs an analysis that is up to date; a property needs none.
    const cb = colourBy();
    const ratios = res && show().colour && !md && cb === "ratio" ? segRatios(c, g.segs.length) : null;
    const moves = res && c && !md && cb === "move" ? g.segs.map(sg => Math.max(Math.hypot(...(c.disp[sg.a] ?? [0, 0, 0]).slice(0, 3) as [number, number, number]), Math.hypot(...(c.disp[sg.b] ?? [0, 0, 0]).slice(0, 3) as [number, number, number]))) : null;
    const mmax = moves ? Math.max(1e-12, ...moves) : 1;
    const cat = categories(m, g, cb);
    // Deformed shape: the case's displacements (or the mode's), scaled so the largest shows as 4 %
    // of the model (8 % for a mode, whose size has no meaning).
    const ext = extent(g);
    const dmax = dsrc ? Math.max(1e-12, ...dsrc.map(d => Math.hypot(d[0], d[1], d[2]))) : 1;
    const auto = (md ? 0.08 : 0.04) * ext / dmax;
    ampl = !dsrc || (!show().deformed && !md) ? 0 : md ? auto : show().scale > 0 ? show().scale : opts().deform > 0 ? opts().deform : auto;
    const pipeOf = (id: number) => m.pipes.find(p => p.id === id);
    // Brushed steel; colours (results, properties) less metallic so they read true. Every solid
    // material is outlined (`userData.ol`), not the translucent insulation.
    const ol = <M extends THREE.Material>(m: M) => { m.userData.ol = true; return m; };
    const steel = ol(new THREE.MeshStandardMaterial({ color: 0xa3adb8, metalness: 0.6, roughness: 0.36 }));
    // The selection is drawn over the scene (0.7.21, `showSel`), so a click builds nothing again.
    selMat = new THREE.MeshStandardMaterial({ color: new THREE.Color(css("--blue")), metalness: 0.2, roughness: 0.45, emissive: new THREE.Color(css("--blue")), emissiveIntensity: 0.25, polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -4 });
    selGlass = selMat.clone(); selGlass.transparent = true; selGlass.opacity = 0.45; selGlass.depthWrite = false;
    const insMat = new THREE.MeshStandardMaterial({ color: 0xdfe5ea, metalness: 0.4, roughness: 0.35, transparent: true, opacity: 0.3, depthWrite: false });
    const darkMat = ol(new THREE.MeshStandardMaterial({ color: 0x56616d, metalness: 0.55, roughness: 0.38 }));
    const supMat = ol(new THREE.MeshStandardMaterial({ color: new THREE.Color(css("--green")), metalness: 0.15, roughness: 0.5 }));
    const nozMat = ol(new THREE.MeshStandardMaterial({ color: 0xb7791f, metalness: 0.3, roughness: 0.5 }));
    FM = {
      forged: ol(new THREE.MeshStandardMaterial({ color: 0x939ea9, metalness: 0.6, roughness: 0.4 })),
      bolt: ol(new THREE.MeshStandardMaterial({ color: 0x40474f, metalness: 0.7, roughness: 0.35 })),
      gasket: new THREE.MeshStandardMaterial({ color: 0x2a2e33, roughness: 0.85 }),
      wheel: ol(new THREE.MeshStandardMaterial({ color: 0xa8352b, metalness: 0.2, roughness: 0.5 })),
      body: ol(new THREE.MeshStandardMaterial({ color: 0x6f7b88, metalness: 0.45, roughness: 0.45 })),
      bell: ol(new THREE.MeshStandardMaterial({ color: 0xc3cad2, metalness: 0.75, roughness: 0.28 })),
    };
    const colourMats = new Map<string, THREE.Material>();
    // Buried pipe is drawn earth-coloured (when the stresses are not shown).
    const soilMat = ol(new THREE.MeshStandardMaterial({ color: 0x9c7a4f, roughness: 0.8 }));
    const buried = new Set((model()?.elements ?? []).filter(e => e.soil).map(e => e.id));
    const matFor = (si: number, sg: Seg) => {
      const col = ratios ? ratioColour(ratios[si]) : moves ? ratioColour(moves[si] / mmax) : cat ? cat.colourOf(si) : null;
      if (col) { if (!colourMats.has(col)) colourMats.set(col, ol(new THREE.MeshStandardMaterial({ color: col, metalness: 0.1, roughness: 0.5 }))); return colourMats.get(col)!; }
      return sg.rigid ? darkMat : buried.has(sg.element) ? soilMat : steel;
    };
    // A jacket (0.7.13) is see-through, in its own colour, so its core shows inside it.
    const glass = new Map<THREE.Material, THREE.Material>();
    const jacketMat = (base: THREE.Material) => {
      let gm = glass.get(base);
      if (!gm) { gm = base.clone(); gm.transparent = true; gm.opacity = 0.32; gm.depthWrite = false; gm.userData = {}; glass.set(base, gm); }
      return gm;
    };
    /** The material of an element's pipe (its colour by result or property). */
    const sg0Mat = (el: number) => { const si = g.segs.findIndex(x => x.element === el && !x.jacket); return si >= 0 ? matFor(si, g.segs[si]) : steel; };
    const dispAt = (sg: Seg, f: number): Vec => {
      if (!dsrc) return [0, 0, 0];
      const da = dsrc[sg.a], db = dsrc[sg.b];
      if (!da || !db) return [0, 0, 0];
      return [0, 1, 2].map(i => da[i] + (db[i] - da[i]) * f) as Vec;
    };
    // The pipe at each point (0.7.19): the largest outside diameter of the pieces that meet there, and
    // with its insulation. Every symbol at a node (its ball, a support, a nozzle, a load's arrow) is
    // sized from it, never from the model's extent: on a large plant model with small lines, sizes
    // from the extent made the node balls many times the pipe and hid it.
    const odAt = new Map<number, [number, number]>();
    for (const sg of g.segs) for (const [pi, pid] of [[sg.a, sg.pipe], [sg.b, sg.pipe_b]] as [number, number][]) {
      const p = pipeOf(pid) ?? pipeOf(sg.pipe); if (!p) continue;
      const was = odAt.get(pi) ?? [0, 0];
      odAt.set(pi, [Math.max(was[0], p.od), Math.max(was[1], p.od + 2 * ((p.ins_t ?? 0) + (p.clad_t ?? 0)))]);
    }
    const od0 = m.pipes[0]?.od ?? 0.17;
    /** The outside diameter at a point, and with insulation. */
    const localOd = (pi: number): [number, number] => odAt.get(pi) ?? [od0, od0];
    // Detail by size: a large model is seen from far away, so fewer facets cost nothing visible.
    const big = g.segs.length > 600, rad = big ? 10 : 24, arcSteps = big ? 6 : 16;
    const rings: number[] = [], nodePts = new Set(Object.values(g.node_point));
    // A very large model is lit by the sky and key lights alone: the room's reflections cost the
    // most to draw and show least from far off.
    scene.environment = big ? null : roomLight; sky.intensity = big ? 1.5 : 0.55;
    g.segs.forEach((sg, si) => {
      const p = pipeOf(sg.pipe), pb = pipeOf(sg.pipe_b) ?? p; if (!p) return;
      // Centre line: a thin rod in place of the pipe (0.6.4), a fraction of the pipe's own size
      // (0.7.19: not of the model's extent); the line under it keeps it seen from far off.
      const thin = drawMode() === "centre" ? Math.max(p.od * CL_ROD, 0.002) : 0;
      const r0 = thin || p.od / 2, r1 = thin || (pb?.od ?? p.od) / 2;
      const curve = new ArcCurve(f => segAt(g, sg, f)[0]);
      const steps = sg.shape.kind === "arc" ? arcSteps : 1;
      let geo: THREE.BufferGeometry;
      curve.arcLengthDivisions = steps * 4;
      // Straight pipe (and a reducer's cone) as a cylinder along the segment, which is far cheaper to
      // build than a tube along a curve; arcs as a tube.
      const straight = (ra: number, rb: number) => {
        const a = g.points[sg.a].p as Vec, b = g.points[sg.b].p as Vec, L = len(sub(b, a));
        const c = new THREE.CylinderGeometry(rb, ra, L, rad, 1, true);
        c.rotateX(Math.PI / 2); c.lookAt(V(sub(b, a))); c.translate(...(addv(a, mul(sub(b, a), 0.5)) as Vec));
        return c;
      };
      const pa = g.points[sg.a].p, pb2 = g.points[sg.b].p, shp = sg.shape.kind === "arc" ? JSON.stringify(sg.shape) : "";
      const keep = (k: string, make: () => THREE.BufferGeometry) => {
        if (ampl > 0) return make();
        const key = `${k}|${pa}|${pb2}|${shp}|${rad}|${steps}`;
        let gg = geoCache.get(key) ?? lastGeo.get(key);
        if (!gg) { gg = make(); gg.userData.kept = true; made++; }
        geoCache.set(key, gg); return gg;
      };
      geo = keep(`${r0},${r1}`, () => sg.shape.kind === "arc" ? new THREE.TubeGeometry(curve, steps, r0, rad, false) : Math.abs(r0 - r1) > 1e-6 ? reducerGeo(pa as Vec, pb2 as Vec, r0, r1, rad) : straight(r0, r1));
      const mesh = new THREE.Mesh(geo, sg.jacket ? jacketMat(matFor(si, sg)) : matFor(si, sg));
      mesh.userData = { element: sg.element };
      group.add(mesh); pickables.push(mesh);
      if (ampl > 0) addDeform(geo, sg, dispAt);
      if (p.ins_t > 0 && !thin) { const ro = r0 + p.ins_t + p.clad_t, ig = keep(`i${ro}`, () => sg.shape.kind === "arc" ? new THREE.TubeGeometry(curve, steps, ro, rad, false) : straight(ro, ro)); group.add(new THREE.Mesh(ig, insMat)); if (ampl > 0) addDeform(ig, sg, dispAt); }
      // The edge where one piece meets the next (a weld, a bend's tangent line), as drawings show it.
      if (!thin && !big && ampl === 0) for (const [pt, rr, dirF] of [[sg.a, r0, 0], [sg.b, r1, 1]] as [number, number, number][]) {
        // Only at the model's nodes and a bend's two ends, not at every point the pipe is split at.
        if (sg.shape.kind !== "arc" && !nodePts.has(pt)) continue;
        const [c0, t0] = segAt(g, sg, dirF), u = unitv(Math.abs(t0[1]) < 0.9 ? cross(t0, [0, 1, 0]) : cross(t0, [1, 0, 0])), w = cross(t0, u);
        for (let k = 0; k < rad; k++) for (const kk of [k, k + 1]) { const th = 2 * Math.PI * kk / rad; rings.push(...addv(c0, addv(mul(u, rr * Math.cos(th)), mul(w, rr * Math.sin(th))))); }
      }
      if (sg.shape.kind === "arc" && !thin && !big && ampl === 0) for (const f of [0, 1]) { const [c0, t0] = segAt(g, sg, f); bead(c0, t0, r0, sg.element); }
      if (sg.rigid && !thin) rigidSymbol(sg, r0);
      if (sg.bellows && !thin) bellowsSymbol(sg, r0);
    });
    // The centre line drawn as a line too (0.7.19), a pixel wide at any distance: with the symbols
    // sized from the pipe, a long model seen whole would otherwise be too thin to see.
    if (ampl === 0) {
      const lp: number[] = [], lc: number[] = [], cc = new THREE.Color();
      g.segs.forEach((sg, si) => {
        if (sg.jacket) return;
        const mt = matFor(si, sg) as THREE.MeshStandardMaterial; cc.copy(mt === steel ? darkMat.color : mt.color);
        const n = sg.shape.kind === "arc" ? 8 : 1;
        for (let k = 0; k < n; k++) { lp.push(...segAt(g, sg, k / n)[0], ...segAt(g, sg, (k + 1) / n)[0]); lc.push(cc.r, cc.g, cc.b, cc.r, cc.g, cc.b); }
      });
      const lg = new THREE.BufferGeometry(); lg.setAttribute("position", new THREE.Float32BufferAttribute(lp, 3)); lg.setAttribute("color", new THREE.Float32BufferAttribute(lc, 3));
      group.add(new THREE.LineSegments(lg, new THREE.LineBasicMaterial({ vertexColors: true })));
    }
    // The pipe as chords, for whether a node's number is hidden behind it (0.7.21).
    { const ch: number[] = [];
      g.segs.forEach(sg => {
        const p = pipeOf(sg.pipe); if (sg.jacket || !p) return;
        const rr = drawMode() === "centre" ? Math.max(p.od * CL_ROD, 0.002) : p.od / 2, n = sg.shape.kind === "arc" ? 4 : 1;
        for (let k = 0; k < n; k++) ch.push(...segAt(g, sg, k / n)[0], ...segAt(g, sg, (k + 1) / n)[0], rr);
      });
      chords = new Float32Array(ch); }
    // Tees: the run and the branch found from the pieces that meet at the tee's point.
    for (const t of g.tees) {
      const p = pipeOf(t.pipe); if (!p) continue;
      const R = drawMode() === "centre" ? 0 : p.od / 2, c = g.points[t.point].p as Vec;
      const away = g.segs.filter(x => !x.jacket && (x.a === t.point || x.b === t.point)).map(x => ({ el: x.element, d: x.a === t.point ? segAt(g, x, 0)[1] : mul(segAt(g, x, 1)[1], -1), pipe: x.a === t.point ? x.pipe : x.pipe_b }));
      const br = t.branch ? away.find(x => x.el === t.branch![0]) : undefined, run = away.find(x => x !== br);
      if (!R || !br || !run) { if (R) { const sp = new THREE.Mesh(new THREE.SphereGeometry(R * 1.04, 24, 16), steel); sp.position.copy(V(c)); group.add(sp); } continue; }
      const rb = (pipeOf(br.pipe)?.od ?? p.od) / 2;
      teeSymbol(t, R, rb, unitv(run.d), unitv(br.d), sg0Mat(run.el));
    }
    // Nodes: spheres to click, a little larger than the pipe at the node (a fraction of it on the
    // centre line, still larger than its rod), and their numbers.
    const centre = drawMode() === "centre";
    let ballLo = Infinity, ballHi = 0;
    for (const [num, pi] of Object.entries(g.node_point)) {
      const n = +num, pt = g.points[pi].p as Vec, od = localOd(pi)[0];
      const nodeR = od * (centre ? CL_BALL : NODE_BALL);
      ballLo = Math.min(ballLo, nodeR / od); ballHi = Math.max(ballHi, nodeR / od);
      nodeInfo.set(n, { p: V(pt), r: nodeR, od: localOd(pi)[1] });
      const br = nodeR, bk = `ball|${br.toPrecision(5)}|${big}`;
      let bg = geoCache.get(bk) ?? lastGeo.get(bk);
      if (!bg) { bg = new THREE.SphereGeometry(br, big ? 8 : 14, big ? 6 : 10); bg.userData.kept = true; }
      geoCache.set(bk, bg);
      const ball = new THREE.Mesh(bg, darkMat);
      ball.position.copy(V(pt)); ball.userData = { node: n }; ball.renderOrder = 2; group.add(ball); pickables.push(ball);
      // Every node's number (0.7.21: none above 400 nodes); `declutter` chooses which show.
      if (opts().labels) lbls.push({ el: null, n, p: V(pt), w: 0, on: false });
      lblTol.set(n, localOd(pi)[1] * 1.5);
    }
    // For the window checks: the node balls' radius over the pipe's diameter at their node.
    host.dataset.nodeBall = Number.isFinite(ballLo) ? `${ballLo.toFixed(3)},${ballHi.toFixed(3)}` : "";
    // Supports, nozzles and loads.
    const dirAt = (pi: number): Vec => { const sg = g.segs.find(x => x.a === pi || x.b === pi); return sg ? segAt(g, sg, sg.a === pi ? 0 : 1)[1] : [1, 0, 0]; };
    // The pipe's radius (and with insulation) at a point: of the largest piece that meets it (a
    // jacket's, where there is one: the supports carry the jacket).
    const radAt = (pi: number): [number, number] => { const [od, oi] = localOd(pi); return [od / 2, oi / 2]; };
    const atNozzle = new Set(m.nozzles.map(z => z.node));
    const beamMat = ol(new THREE.MeshStandardMaterial({ color: 0x7d8792, metalness: 0.45, roughness: 0.5 }));
    for (const sp of m.supports) {
      const pi = g.node_point[String(sp.node)]; if (pi === undefined) continue;
      // An anchor at a nozzle is the equipment itself (drawn below).
      if (sp.kind.kind === "anchor" && atNozzle.has(sp.node)) continue;
      const pt = g.points[pi].p as Vec, t = dirAt(pi), [r, ro] = radAt(pi);
      const grp = supportSymbol(sp.kind, r, ro, t, { sup: supMat, beam: beamMat }, big);
      count(`support-${sp.kind.kind}`);
      grp.position.copy(V(pt)); grp.traverse(x => { x.userData = { support: sp.id }; }); group.add(grp); pickables.push(grp);
    }
    const eqMat = new THREE.MeshStandardMaterial({ color: 0xc9b48a, metalness: 0.1, roughness: 0.6, transparent: true, opacity: 0.32, depthWrite: false });
    for (const z of m.nozzles) {
      const pi = g.node_point[String(z.node)]; if (pi === undefined) continue;
      const pt = g.points[pi].p as Vec;
      let ax = len(z.axis as Vec) > 0 ? unitv(z.axis as Vec) : null;
      if (!ax) { const sg = g.segs.find(x => x.a === pi || x.b === pi); ax = sg ? (sg.a === pi ? segAt(g, sg, 0)[1] : mul(segAt(g, sg, 1)[1], -1)) : [1, 0, 0]; }
      // The nozzle (0.7.5): a flanged joint at the node, the nozzle's neck, and the equipment's body
      // behind it, light and see-through (its shape is not in the model).
      // Floors scaled to the pipe (0.7.19), so a small line's nozzle is not a 0.7 m box.
      const [r] = radAt(pi), k = small(r), neck = Math.max(r * 2.2, 0.2 * k), B = Math.max(r * 7, 0.7 * k);
      flangeJoint(addv(pt, mul(ax, -Math.max(r * 0.35, 0.012 * k))), ax, r, Math.max(r * 0.5, 0.04 * k), false, { nozzle: z.id });
      part(new THREE.CylinderGeometry(r * 1.02, r * 1.02, neck, 32), nozMat, addv(pt, mul(ax, -neck / 2 - Math.max(r * 0.7, 0.025 * k))), ax, { nozzle: z.id });
      count("nozzle");
      const eq = new THREE.Mesh(new RoundedBoxGeometry(B, B, B, 3, B * 0.12), eqMat);
      eq.position.copy(V(addv(pt, mul(ax, -neck - B / 2 - Math.max(r * 0.6, 0.02 * k))))); group.add(eq);
    }
    // Thermowells at nodes (0.7.9): the nozzle on top of the pipe (across it on a vertical line),
    // its flange and the sensor's head, in proportion to the well.
    for (const tw of m.thermowells ?? []) {
      if (!tw.node || drawMode() === "centre") continue;
      const pi = g.node_point[String(tw.node)]; if (pi === undefined) continue;
      const pt = g.points[pi].p as Vec, t = dirAt(pi), [, ro] = radAt(pi);
      const up: Vec = Math.abs(t[1]) > 0.9 ? across(t)[0] : [0, 1, 0];
      const rn = tw.root * 0.8, neck = Math.max(tw.root * 3, 0.08);
      part(new THREE.CylinderGeometry(rn, rn, neck, 24), FM!.forged, addv(pt, mul(up, ro + neck / 2)), up, null);
      flangeJoint(addv(pt, mul(up, ro + neck)), up, rn, 0, true, {}, true);
      part(new THREE.CylinderGeometry(tw.root * 1.5, tw.root * 1.5, tw.root * 2.4, 24), FM!.body, addv(pt, mul(up, ro + neck + tw.root * 2)), up, null);
      count("thermowell");
    }
    for (const l of m.loads) {
      const pi = g.node_point[String(l.node)]; if (pi === undefined) continue;
      const f = l.f as Vec; if (len(f) === 0) continue;
      // An arrow a few pipe diameters long, its tip at the pipe's surface (0.7.19: at its node's pipe).
      const d = unitv(f), [od, oi] = localOd(pi), L = od * 4;
      const arr = new THREE.ArrowHelper(V(d), V(sub(g.points[pi].p as Vec, mul(d, L + oi / 2))), L, 0xc0392b, L * 0.3, L * 0.18);
      group.add(arr);
    }
    // Deformed shape: the undeformed centreline as a faint line.
    if (ampl > 0) {
      const pts: THREE.Vector3[] = [];
      g.segs.forEach(sg => { for (let k = 0; k < (sg.shape.kind === "arc" ? 8 : 1); k++) { const n = sg.shape.kind === "arc" ? 8 : 1; pts.push(V(segAt(g, sg, k / n)[0]), V(segAt(g, sg, (k + 1) / n)[0])); } });
      group.add(new THREE.LineSegments(new THREE.BufferGeometry().setFromPoints(pts), new THREE.LineDashedMaterial({ color: 0x8090a0, dashSize: ext * 0.01, gapSize: ext * 0.006 })).computeLineDistances());
      if (!show().anim && !modeShown) for (const [attr, base, dv] of deform) { const a = attr.array as Float32Array; for (let i = 0; i < a.length; i++) a[i] = base[i] + ampl * dv[i]; attr.needsUpdate = true; }
    }
    // A ground grid under the model.
    const lo = Math.min(...g.points.map(p => p.p[1])) - Math.max(od0 * 2, ext * 0.05);
    const size = Math.pow(10, Math.ceil(Math.log10(Math.max(ext * 1.6, 1))));
    floorY = lo; floorL = size; floorOn = true; floorKey = "";
    batch();
    // Outlines round every solid, and the edges where pieces meet (not on a very large model, seen
    // from far off, where they would double the drawing for little to see).
    const olMat = outlineMat(dark ? "#05080C" : "#3B4652");
    group.updateMatrixWorld(true);
    const solids: THREE.Mesh[] = [];
    group.traverse(x => { const mm = x as THREE.Mesh; if (mm.isMesh && !Array.isArray(mm.material) && mm.material.userData.ol) solids.push(mm); });
    if (!big) for (const mm of solids) { const o = new THREE.Mesh(mm.geometry, olMat); o.matrixAutoUpdate = false; o.matrix.copy(mm.matrixWorld); o.raycast = () => {}; group.add(o); }
    host.dataset.outlined = String(big ? 0 : solids.length);
    if (rings.length) {
      const rg = new THREE.BufferGeometry(); rg.setAttribute("position", new THREE.BufferAttribute(new Float32Array(rings), 3));
      group.add(new THREE.LineSegments(rg, new THREE.LineBasicMaterial({ color: new THREE.Color(dark ? "#05080C" : "#2C3540"), transparent: true, opacity: 0.55 })));
    }
    for (const [k, gg] of lastGeo) if (!geoCache.has(k)) gg.dispose();
    // For the window checks: how many builds, and how many tubes the last one had to make.
    host.dataset.builds = String(+(host.dataset.builds ?? 0) + 1); host.dataset.made = String(made); host.dataset.parts = JSON.stringify(drawn);
    { const [blo, bhi] = bounds(g); modelC.set((blo[0] + bhi[0]) / 2, (blo[1] + bhi[1]) / 2, (blo[2] + bhi[2]) / 2); modelR = Math.max(0.5, ext / 2); }
    // The labels' widths from two measured ones: the padding and a digit's width.
    if (lbls.length) {
      const probe = (t: string) => { const el = document.createElement("div"); el.className = "nlabel"; el.textContent = t; el.style.visibility = "hidden"; labels.append(el); const r = [el.offsetWidth, el.offsetHeight]; el.remove(); return r; };
      const [w1, h1] = probe("0"), [w8] = probe("00000000"), cw = w8 > w1 ? (w8 - w1) / 7 : 6.5, pad = w1 ? w1 - cw : 6;
      for (const L of lbls) L.w = Math.ceil(pad + cw * String(L.n).length) + 1;
      lblH = h1 || 15;
    }
    showSel(false);
    draw(); declutterSoon(true);
  };
  /** The selection, drawn over the scene in the selection's colour (0.7.21): the triangles of the
   *  item picked, copied out of the merged meshes, and a larger ball for a node. A click changes
   *  only this (it built the whole scene and took about a second on a large model). */
  let selMat: THREE.Material | null = null, selGlass: THREE.Material | null = null;
  let selGrp: THREE.Group | null = null;
  /** Each node's place, its ball's radius and the pipe's outside diameter there. */
  let nodeInfo = new Map<number, { p: THREE.Vector3; r: number; od: number }>();
  const showSel = (redraw = true) => {
    if (selGrp) { selGrp.parent?.remove(selGrp); selGrp.traverse(x => { const mm = x as THREE.Mesh; if (mm.isMesh && !mm.userData.shared) mm.geometry.dispose(); }); selGrp = null; }
    const s = sel(), m = model();
    // The selected item's nodes: their numbers always shown.
    const always = new Set<number>();
    if (s?.kind === "node") always.add(s.id);
    else if (s?.kind === "element") { const e = m?.elements.find(x => x.id === s.id); if (e) { always.add(e.from); always.add(e.to); } }
    else if (s) { const it = (s.kind === "support" ? m?.supports : s.kind === "nozzle" ? m?.nozzles : s.kind === "load" ? m?.loads : undefined) as { id: number; node: number }[] | undefined; const x = it?.find(q => q.id === s.id); if (x) always.add(x.node); }
    lblAlways = always;
    const was = selNodeN; selNodeN = s?.kind === "node" ? s.id : -1;
    for (const L of lbls) if (L.el && (L.n === was || L.n === selNodeN)) L.el.classList.toggle("on", L.n === selNodeN);
    let tris = 0;
    if (s && selMat && ["element", "node", "support", "nozzle"].includes(s.kind)) {
      const key = s.kind as string, gp = new THREE.Group(); selGrp = gp;
      group.updateMatrixWorld(true);
      group.traverse(x => {
        const mm = x as THREE.Mesh; if (!mm.isMesh || Array.isArray(mm.material) || mm.parent === gp) return;
        const mat = (mm.material as THREE.Material).transparent ? selGlass! : selMat!;
        const ranges = mm.userData.ranges as Map<string, number[]> | undefined;
        if (ranges) {
          // A merged mesh: copy out the item's triangles.
          const r = ranges.get(`${key}:${s.id}`); if (!r) return;
          const src = mm.geometry, sp = src.getAttribute("position") as THREE.BufferAttribute, sn = src.getAttribute("normal") as THREE.BufferAttribute, ix = src.index!.array;
          let n = 0; for (let i = 1; i < r.length; i += 2) n += r[i];
          const pos = new Float32Array(n * 9), nor = new Float32Array(n * 9); let o = 0;
          for (let i = 0; i < r.length; i += 2) for (let f = r[i]; f < r[i] + r[i + 1]; f++) for (let k = 0; k < 3; k++, o += 3) {
            const v = ix[f * 3 + k]; pos[o] = sp.getX(v); pos[o + 1] = sp.getY(v); pos[o + 2] = sp.getZ(v); nor[o] = sn.getX(v); nor[o + 1] = sn.getY(v); nor[o + 2] = sn.getZ(v);
          }
          const gg = new THREE.BufferGeometry(); gg.setAttribute("position", new THREE.BufferAttribute(pos, 3)); gg.setAttribute("normal", new THREE.BufferAttribute(nor, 3));
          const hm = new THREE.Mesh(gg, mat); hm.matrixAutoUpdate = false; hm.matrix.copy(mm.matrixWorld); hm.renderOrder = 3; hm.raycast = () => {}; gp.add(hm); tris += n;
        } else if (mm.userData[key] === s.id) {
          // A mesh of its own (one that moves with the deformed shape): drawn again over itself.
          const hm = new THREE.Mesh(mm.geometry, mat); hm.matrixAutoUpdate = false; hm.matrix.copy(mm.matrixWorld); hm.renderOrder = 3; hm.userData.shared = true; hm.raycast = () => {}; gp.add(hm);
          tris += (mm.geometry.index ? mm.geometry.index.count : mm.geometry.getAttribute("position").count) / 3;
        }
      });
      const ni = s.kind === "node" ? nodeInfo.get(s.id) : undefined;
      if (ni) { const b = new THREE.Mesh(new THREE.SphereGeometry(ni.r * 1.3, 14, 10), selMat); b.position.copy(ni.p); b.updateMatrix(); b.matrixAutoUpdate = false; b.renderOrder = 3; b.raycast = () => {}; gp.add(b); tris += 1; }
      scene.add(gp);
    }
    // For the window checks: what is selected and how much of it is drawn.
    host.dataset.sel = s ? `${s.kind}:${s.id}` : ""; host.dataset.selTris = String(tris);
    if (redraw) { draw(); declutterSoon(true); }
  };
  /** Thousands of small meshes are thousands of draw calls: merge every still mesh that shares a
   *  material into one, keeping which element, node, support or nozzle each triangle belongs to so
   *  clicks still find it. Meshes that move with the deformed shape stay as they are. */
  const batch = () => {
    group.updateMatrixWorld(true);
    const moving = new Set(deform.map(d => d[0]));
    const buckets = new Map<THREE.Material, THREE.Mesh[]>();
    group.traverse(x => {
      const mm = x as THREE.Mesh;
      if (!mm.isMesh || Array.isArray(mm.material) || (mm as any).isInstancedMesh) return;
      const geo = mm.geometry as THREE.BufferGeometry;
      if (moving.has(geo.getAttribute("position") as THREE.BufferAttribute)) return;
      const list = buckets.get(mm.material) ?? []; list.push(mm); buckets.set(mm.material, list);
    });
    for (const [mat, list] of buckets) {
      if (list.length < 2) continue;
      // One position, normal and index buffer for the bucket, each mesh moved into place as it is
      // copied (most pipe meshes are built in place already); `starts` maps triangles back.
      let nv = 0, ni = 0;
      // Shapes without an index (extruded ones) count each vertex once, in order.
      const icount = (gg: THREE.BufferGeometry) => gg.index ? gg.index.count : gg.getAttribute("position").count;
      for (const mm of list) { nv += mm.geometry.getAttribute("position").count; ni += icount(mm.geometry); }
      const pos = new Float32Array(nv * 3), nor = new Float32Array(nv * 3), idx = nv > 65535 ? new Uint32Array(ni) : new Uint16Array(ni);
      const starts: number[] = [], tags = list.map(mm => mm.userData);
      const v = new THREE.Vector3(), nm = new THREE.Matrix3();
      let ov = 0, oi = 0;
      for (const mm of list) {
        const gp = mm.geometry.getAttribute("position") as THREE.BufferAttribute, gn = mm.geometry.getAttribute("normal") as THREE.BufferAttribute, gi = mm.geometry.index;
        const still = mm.matrixWorld.equals(IDENTITY);
        if (still) { pos.set(gp.array as Float32Array, ov * 3); if (gn) nor.set(gn.array as Float32Array, ov * 3); }
        else {
          nm.getNormalMatrix(mm.matrixWorld);
          for (let i = 0; i < gp.count; i++) {
            v.fromBufferAttribute(gp, i).applyMatrix4(mm.matrixWorld); pos[(ov + i) * 3] = v.x; pos[(ov + i) * 3 + 1] = v.y; pos[(ov + i) * 3 + 2] = v.z;
            if (gn) { v.fromBufferAttribute(gn, i).applyMatrix3(nm).normalize(); nor[(ov + i) * 3] = v.x; nor[(ov + i) * 3 + 1] = v.y; nor[(ov + i) * 3 + 2] = v.z; }
          }
        }
        starts.push(oi / 3);
        const nidx = icount(mm.geometry);
        if (gi) { const ga = gi.array; for (let i = 0; i < nidx; i++) idx[oi + i] = ga[i] + ov; } else for (let i = 0; i < nidx; i++) idx[oi + i] = i + ov;
        ov += gp.count; oi += nidx;
      }
      const merged = new THREE.BufferGeometry();
      merged.setAttribute("position", new THREE.BufferAttribute(pos, 3));
      merged.setAttribute("normal", new THREE.BufferAttribute(nor, 3));
      merged.setIndex(new THREE.BufferAttribute(idx, 1));
      merged.computeBoundingSphere();
      const big = new THREE.Mesh(merged, mat);
      big.renderOrder = Math.max(...list.map(mm => mm.renderOrder));
      // Each item's triangles, as [first, count] pairs by "kind:id", for drawing the selection.
      const ranges = new Map<string, number[]>();
      list.forEach((mm, i) => { const n = icount(mm.geometry) / 3; for (const k of ["element", "node", "support", "nozzle"]) if (mm.userData[k] !== undefined) { const key = `${k}:${mm.userData[k]}`, r = ranges.get(key); if (r && r[r.length - 2] + r[r.length - 1] === starts[i]) r[r.length - 1] += n; else if (r) r.push(starts[i], n); else ranges.set(key, [starts[i], n]); } });
      big.userData = { ranges, pick: (face: number) => { let lo = 0, hi = starts.length - 1; while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (starts[mid] <= face) lo = mid; else hi = mid - 1; } return tags[lo]; } };
      const picked = list.some(mm => pickables.includes(mm) || pickables.some(p => p !== mm && p.getObjectById(mm.id)));
      for (const mm of list) { mm.parent?.remove(mm); if (!mm.geometry.userData.kept) mm.geometry.dispose(); }
      group.add(big);
      pickables = pickables.filter(p => p.parent || p === group);
      if (picked) pickables.push(big);
    }
  };
  const addDeform = (geo: THREE.BufferGeometry, sg: Seg, dispAt: (s: Seg, f: number) => Vec) => {
    const attr = geo.getAttribute("position") as THREE.BufferAttribute;
    const a = attr.array as Float32Array, base = new Float32Array(a), dv = new Float32Array(a.length);
    const pa = V(out()!.geom!.points[sg.a].p as Vec), pb = V(out()!.geom!.points[sg.b].p as Vec);
    const ab = pb.clone().sub(pa), l2 = Math.max(ab.lengthSq(), 1e-18);
    for (let i = 0; i < a.length; i += 3) {
      // The vertex's place along the segment: projected on the chord (good for arcs up to 45°).
      const f = Math.min(1, Math.max(0, new THREE.Vector3(a[i], a[i + 1], a[i + 2]).sub(pa).dot(ab) / l2));
      const d = dispAt(sg, f); dv[i] = d[0]; dv[i + 1] = d[1]; dv[i + 2] = d[2];
    }
    deform.push([attr, base, dv]);
  };
  // ---------- fittings (0.7.4): drawn as the parts look, in proportion to the pipe ----------
  // Their sizes are proportions of the pipe's diameter for the picture only (no dimension table):
  // the analysis uses the element's length, weight and stiffness as before.
  /** The materials of the parts, made once per build (`fitMats`). */
  let FM: { forged: THREE.Material; bolt: THREE.Material; gasket: THREE.Material; wheel: THREE.Material; body: THREE.Material; bell: THREE.Material } | null = null;
  /** Two directions square to `t` and to each other. */
  const across = (t: Vec): [Vec, Vec] => { const u = unitv(Math.abs(t[1]) < 0.9 ? cross(t, [0, 1, 0]) : cross(t, [1, 0, 0])); return [u, cross(t, u)]; };
  /** A part made along +Y, turned to `axis` and placed at `at`; picked as the element. */
  const part = (geo: THREE.BufferGeometry, mat: THREE.Material, at: Vec, axis: Vec, el: number | null | Record<string, number>) => {
    const mm = new THREE.Mesh(geo, mat); mm.position.copy(V(at)); mm.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), V(unitv(axis)));
    if (el !== null) { mm.userData = typeof el === "number" ? { element: el } : el; pickables.push(mm); }
    group.add(mm); return mm;
  };
  const boltCount = (r: number) => { const d = 2 * r; return d < 0.115 ? 4 : d < 0.33 ? 8 : d < 0.6 ? 12 : d < 0.9 ? 16 : 20; };
  /** A flanged joint at `c` on axis `t`: two flanges (weld-neck hubs `hub` long, or slip-on), the
   *  gasket between them and the bolts with their nuts. `one` draws one flange only (facing +t). */
  const flangeJoint = (c: Vec, t: Vec, r: number, hub: number, slip: boolean, el: number | Record<string, number>, one = false) => {
    const M = FM!, R = r * 2.0, T = Math.max(r * 0.32, 0.01), gk = T * 0.14, seg = 36;
    const sides = one ? [1] : [1, -1];
    for (const sd of sides) {
      const x0 = one ? 0 : gk / 2, dir = mul(t, sd);
      part(new THREE.CylinderGeometry(R, R, T, seg), M.forged, addv(c, mul(dir, x0 + T / 2)), dir, el);
      if (slip) part(new THREE.CylinderGeometry(r * 1.22, r * 1.22, T * 0.7, seg), M.forged, addv(c, mul(dir, x0 + T + T * 0.35)), dir, el);
      else if (hub > 0) part(new THREE.CylinderGeometry(r * 1.03, r * 1.38, hub, seg), M.forged, addv(c, mul(dir, x0 + T + hub / 2)), dir, el);
    }
    if (!one) part(new THREE.CylinderGeometry(r * 1.5, r * 1.5, gk, seg), M.gasket, c, t, el);
    // Bolts through both flanges, a nut on each side.
    const [u, w] = across(t), n = boltCount(r), Rb = (R + r * 1.38) / 2, rb = Math.max(r * 0.085, 0.004);
    const span = (one ? T : 2 * T + gk), cc = one ? addv(c, mul(t, T / 2)) : c, nh = rb * 1.6;
    for (let k = 0; k < n; k++) {
      const th = 2 * Math.PI * (k + 0.5) / n, at = addv(cc, addv(mul(u, Rb * Math.cos(th)), mul(w, Rb * Math.sin(th))));
      part(new THREE.CylinderGeometry(rb, rb, span + nh * 2 + rb * 2, 8), M.bolt, at, t, null);
      for (const sd of [1, -1]) part(new THREE.CylinderGeometry(rb * 1.9, rb * 1.9, nh, 6), M.bolt, addv(at, mul(t, sd * (span / 2 + nh / 2))), t, null);
    }
  };
  /** What was drawn, by kind of fitting (for the window checks). */
  let drawn: Record<string, number> = {};
  const count = (k: string) => { drawn[k] = (drawn[k] ?? 0) + 1; };
  const rigidSymbol = (sg: Seg, r: number) => {
    count(sg.rigid![0]);
    const g = out()!.geom!, a = g.points[sg.a].p as Vec, b = g.points[sg.b].p as Vec, mid = addv(a, mul(sub(b, a), 0.5)), t = unitv(sub(b, a)), L = len(sub(b, a));
    const M = FM!, kind = sg.rigid![0], T = Math.max(r * 0.32, 0.01);
    if (kind === "flange" || kind === "slipon") {
      flangeJoint(mid, t, r, Math.min(Math.max((L - 2 * T) / 2, r * 0.3), r * 1.6), kind === "slipon", sg.element);
    } else if (kind === "valve") {
      // A flanged gate valve: end flanges, the body, the bonnet, the yoke, the stem and the wheel.
      for (const [e, d] of [[a, t], [b, mul(t, -1)]] as [Vec, Vec][]) flangeJoint(e, d, r, 0, true, sg.element, true);
      const neck = Math.max(L / 2 - T * 1.7 - r * 0.9, 0);
      if (neck > 0) for (const sd of [1, -1]) part(new THREE.CylinderGeometry(r * 1.08, r * 1.08, neck, 32), M.body, addv(mid, mul(t, sd * (r * 0.9 + neck / 2))), t, sg.element);
      const body = new THREE.SphereGeometry(r * 1.45, 32, 20); body.scale(1, 1.15, 1);
      part(body, M.body, mid, t, sg.element);
      const up: Vec = Math.abs(t[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0];
      const bon = r * 1.5;
      part(new THREE.CylinderGeometry(r * 0.72, r * 0.9, bon, 28), M.body, addv(mid, mul(up, r * 0.9 + bon / 2)), up, sg.element);
      part(new THREE.CylinderGeometry(r * 1.0, r * 1.0, r * 0.2, 28), M.forged, addv(mid, mul(up, r * 0.9 + bon)), up, sg.element);
      const [yu] = across(up), yh = r * 1.6, ytop = r * 0.9 + bon + yh;
      for (const sd of [1, -1]) part(new THREE.CylinderGeometry(r * 0.09, r * 0.09, yh, 8), M.forged, addv(mid, addv(mul(up, r * 0.9 + bon + yh / 2), mul(cross(up, t), sd * r * 0.55))), up, null);
      void yu;
      part(new THREE.CylinderGeometry(r * 0.62, r * 0.62, r * 0.14, 20), M.forged, addv(mid, mul(up, ytop)), up, null);
      part(new THREE.CylinderGeometry(r * 0.07, r * 0.07, r * 1.1, 8), M.bolt, addv(mid, mul(up, ytop + r * 0.4)), up, null);
      const wh = addv(mid, mul(up, ytop + r * 0.75)), wr = r * 1.35;
      const ring = new THREE.TorusGeometry(wr, Math.max(r * 0.08, 0.004), 10, 40); ring.rotateX(Math.PI / 2);
      part(ring, M.wheel, wh, up, sg.element);
      const [s1, s2] = across(up);
      for (const sv of [s1, s2]) part(new THREE.CylinderGeometry(r * 0.05, r * 0.05, wr * 2, 6), M.wheel, wh, sv, null);
      part(new THREE.CylinderGeometry(r * 0.16, r * 0.16, r * 0.2, 12), M.wheel, wh, up, null);
    } else {
      // Another rigid part (a strainer, an instrument): a body between two flanges.
      for (const [e, d] of [[a, t], [b, mul(t, -1)]] as [Vec, Vec][]) flangeJoint(e, d, r, 0, true, sg.element, true);
      part(new THREE.CylinderGeometry(r * 1.3, r * 1.3, Math.max(L - 2 * T * 1.7, r * 0.5), 32), M.body, mid, t, sg.element);
    }
  };
  /** A concentric reducer: straight ends, a smooth shoulder between (a lathe along the element). */
  const reducerGeo = (a: Vec, b: Vec, r0: number, r1: number, rad: number) => {
    count("reducer");
    const L = len(sub(b, a)), n = 24, pts: THREE.Vector2[] = [];
    for (let i = 0; i <= n; i++) {
      const y = L * i / n, f = Math.min(1, Math.max(0, (i / n - 0.2) / 0.6)), sm = f * f * (3 - 2 * f);
      pts.push(new THREE.Vector2(r0 + (r1 - r0) * sm, y));
    }
    const geo = new THREE.LatheGeometry(pts, rad);
    geo.applyQuaternion(new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), V(unitv(sub(b, a))))); geo.translate(...a);
    return geo;
  };
  /** A weld bead round the pipe at `c`, square to `t`. */
  const bead = (c: Vec, t: Vec, r: number, el: number | null) => {
    const tg = new THREE.TorusGeometry(r * 1.005, Math.max(r * 0.035, 0.0015), 6, 36); tg.rotateX(Math.PI / 2);
    part(tg, FM!.forged, c, t, el);
  };
  /** A tee: a welding tee's body; a fabricated branch's saddle weld; a reinforcing pad. */
  const teeSymbol = (tee: Geom["tees"][number], R: number, rb: number, ex: Vec, ez: Vec, steel: THREE.Material) => {
    count(`tee-${tee.kind}`);
    const g = out()!.geom!, c = g.points[tee.point].p as Vec, ey = cross(ez, ex);
    // A point on the run's surface (radius Rs) above the branch's circle of radius rho, at angle phi.
    const onRun = (rho: number, phi: number, Rs: number): Vec => { const x = rho * Math.cos(phi), y = Math.max(-Rs * 0.999, Math.min(Rs * 0.999, rho * Math.sin(phi))), z = Math.sqrt(Rs * Rs - y * y); return addv(c, addv(mul(ex, x), addv(mul(ey, y), mul(ez, z)))); };
    if (tee.kind === "welding") {
      part(new THREE.CylinderGeometry(R * 1.04, R * 1.04, R * 2.6, 40), steel, c, ex, null);
      part(new THREE.CylinderGeometry(rb * 1.04, rb * 1.04, R * 1.3, 40), steel, addv(c, mul(ez, R * 0.65)), ez, null);
      for (const sd of [1, -1]) bead(addv(c, mul(ex, sd * R * 1.3)), ex, R * 1.04, null);
      bead(addv(c, mul(ez, R * 1.3)), ez, rb * 1.04, null);
      return;
    }
    if (tee.kind === "reinforced") {
      // The pad: a ring on the run round the branch, its own thickness proud of the run.
      const tp = Math.max(tee.pad, R * 0.06), Rp = R + tp, ro = Math.min(rb * 1.9, R * 0.98), nr = 4, nf = 48;
      const pos: number[] = [], idx: number[] = [];
      for (let i = 0; i <= nr; i++) for (let k = 0; k <= nf; k++) pos.push(...onRun(rb + (ro - rb) * i / nr, 2 * Math.PI * k / nf, Rp));
      for (let k = 0; k <= nf; k++) { pos.push(...onRun(ro, 2 * Math.PI * k / nf, Rp)); pos.push(...onRun(ro, 2 * Math.PI * k / nf, R)); }
      const row = nf + 1, edge = (nr + 1) * row;
      for (let i = 0; i < nr; i++) for (let k = 0; k < nf; k++) { const q0 = i * row + k; idx.push(q0, q0 + 1, q0 + row, q0 + 1, q0 + row + 1, q0 + row); }
      for (let k = 0; k < nf; k++) { const q0 = edge + 2 * k; idx.push(q0, q0 + 1, q0 + 2, q0 + 1, q0 + 3, q0 + 2); }
      const pg = new THREE.BufferGeometry(); pg.setAttribute("position", new THREE.BufferAttribute(new Float32Array(pos), 3)); pg.setIndex(idx); pg.computeVertexNormals();
      const padMat = FM!.forged.clone(); padMat.side = THREE.DoubleSide; padMat.userData = {}; group.add(new THREE.Mesh(pg, padMat));
    }
    // The weld where the branch meets the run (or the pad).
    const Rs = tee.kind === "reinforced" ? R + Math.max(tee.pad, R * 0.06) : R;
    const curve = new THREE.CatmullRomCurve3(Array.from({ length: 48 }, (_, k) => V(onRun(rb * 1.01, 2 * Math.PI * k / 48, Rs))), true);
    group.add(new THREE.Mesh(new THREE.TubeGeometry(curve, 96, Math.max(rb * 0.05, 0.002), 6, true), FM!.forged));
  };

  // An expansion joint: the convolutions between two collars, and tie rods when it is tied.
  // 0.7.16: a slip joint's sleeve over the pipe's end and its packing gland; a hinged joint's two
  // hinge plates and the pin through them; a gimbal joint's ring with its four pins.
  const bellowsSymbol = (sg: Seg, r: number) => {
    const g = out()!.geom!, a = g.points[sg.a].p as Vec, b = g.points[sg.b].p as Vec, t = unitv(sub(b, a)), L = len(sub(b, a));
    const kind = sg.bellows!.joint ?? "bellows";
    if (kind === "slip") {
      count("slip");
      const M = FM!;
      part(new THREE.CylinderGeometry(r * 1.32, r * 1.32, L * 0.55, 32), M.bell, addv(a, mul(t, L * 0.725)), t, sg.element);
      part(new THREE.CylinderGeometry(r * 1.6, r * 1.6, L * 0.08, 32), M.forged, addv(a, mul(t, L * 0.46)), t, null);
      part(new THREE.CylinderGeometry(r * 1.6, r * 1.6, L * 0.06, 32), M.forged, addv(a, mul(t, L * 0.97)), t, null);
      part(new THREE.CylinderGeometry(r * 1.02, r * 1.02, L * 0.5, 24), M.bell, addv(a, mul(t, L * 0.25)), t, sg.element);
      return;
    }
    if (kind === "hinged" || kind === "gimbal") {
      count(kind === "hinged" ? "hinge" : "gimbal");
      const M = FM!, mid = addv(a, mul(t, L / 2)), rr = Math.max(r * 0.12, 0.005);
      const given = sg.bellows!.pin ?? [0, 0, 0];
      const raw: Vec = Math.hypot(...given) > 1e-12 ? given as Vec : Math.abs(t[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0];
      const pin = unitv(sub(raw, mul(t, raw[0] * t[0] + raw[1] * t[1] + raw[2] * t[2])));
      const other = unitv([t[1] * pin[2] - t[2] * pin[1], t[2] * pin[0] - t[0] * pin[2], t[0] * pin[1] - t[1] * pin[0]]);
      const pins = kind === "hinged" ? [pin, mul(pin, -1)] : [pin, mul(pin, -1), other, mul(other, -1)];
      if (kind === "gimbal") group.add(Object.assign(new THREE.Mesh(new THREE.TorusGeometry(r * 1.75, r * 0.14, 10, 40), M.forged), { position: new THREE.Vector3(...mid), quaternion: new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 0, 1), new THREE.Vector3(...t)) }));
      // Hinged: both plates on each pin side; gimbal: the pin sides' plates to one end, the others' to the other.
      for (const sv of pins) {
        const sides = kind === "hinged" ? [-1, 1] : [sv === pins[0] || sv === pins[1] ? -1 : 1];
        for (const side of sides) part(new THREE.BoxGeometry(r * 0.5, L * 0.42, r * 0.12), M.forged, addv(addv(mid, mul(t, side * L * 0.22)), mul(sv, r * 1.6)), t, null);
        part(new THREE.CylinderGeometry(rr, rr, r * 0.5, 10), M.bolt, addv(mid, mul(sv, r * 1.6)), sv, null);
      }
    }
    count("bellows");
    const M = FM!, col = Math.min(L * 0.12, r * 0.8), Lc = L - 2 * col, nc = Math.max(5, Math.round(Lc / (r * 0.32)));
    const pts: THREE.Vector2[] = [new THREE.Vector2(r * 1.06, 0), new THREE.Vector2(r * 1.12, col * 0.15), new THREE.Vector2(r * 1.12, col)];
    for (let i = 1; i <= nc * 8; i++) { const y = col + Lc * i / (nc * 8); pts.push(new THREE.Vector2(r * 1.3 - r * 0.18 * Math.cos(2 * Math.PI * i / 8), y)); }
    pts.push(new THREE.Vector2(r * 1.12, L - col), new THREE.Vector2(r * 1.12, L - col * 0.15), new THREE.Vector2(r * 1.06, L));
    const lg = new THREE.LatheGeometry(pts, 40);
    part(lg, M.bell, a, t, sg.element);
    if (sg.bellows!.tied) {
      const [u, w] = across(t), rr = Math.max(r * 0.07, 0.004);
      for (const sv of [u, mul(u, -1), w, mul(w, -1)].slice(0, 4)) {
        const off = mul(sv, r * 1.75);
        for (const e of [addv(a, mul(t, col * 0.5)), addv(b, mul(t, -col * 0.5))]) part(new THREE.BoxGeometry(r * 0.5, col * 0.6, r * 0.18), M.forged, addv(e, mul(sv, r * 1.45)), t, null);
        part(new THREE.CylinderGeometry(rr, rr, L - col * 0.4, 8), M.bolt, addv(addv(a, mul(sub(b, a), 0.5)), off), t, null);
        for (const e of [addv(a, mul(t, col * 0.5 - col * 0.45)), addv(b, mul(t, -col * 0.5 + col * 0.45))]) part(new THREE.CylinderGeometry(rr * 1.9, rr * 1.9, rr * 1.6, 6), M.bolt, addv(e, off), t, null);
      }
    }
  };

  const fit = () => {
    const g = out()?.geom; if (!g || !g.points.length) { camera.position.set(8, 6, 8); camera.lookAt(0, 0, 0); controls?.target.set(0, 0, 0); controls?.update(); draw(); return; }
    const [lo, hi] = bounds(g);
    const c = new THREE.Vector3((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2);
    const r = Math.max(0.5, new THREE.Vector3(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]).length() / 2);
    const dir = camera.position.clone().sub(controls?.target ?? new THREE.Vector3()).normalize();
    if (dir.lengthSq() < 0.5) dir.set(1, 0.8, 1).normalize();
    const fov = Math.min(camera.fov, 2 * THREE.MathUtils.radToDeg(Math.atan(Math.tan(THREE.MathUtils.degToRad(camera.fov / 2)) * freeAspect)));
    const d = r / Math.sin(THREE.MathUtils.degToRad(fov / 2)) * 0.9;
    camera.position.copy(c.clone().add(dir.multiplyScalar(d)));
    controls?.target.copy(c); controls?.update(); draw();
  };
  const stdView = (v: string) => {
    const t = controls?.target ?? new THREE.Vector3();
    const d = Math.max(1, camera.position.distanceTo(t));
    const dirs: Record<string, [number, number, number]> = { iso: [1, 0.8, 1], plan: [0, 1, 1e-4], front: [0, 0, 1], side: [1, 0, 0] };
    const dv = new THREE.Vector3(...(dirs[v] ?? dirs.iso)).normalize().multiplyScalar(d);
    camera.up.set(0, 1, 0);
    if (v === "plan") camera.up.set(0, 0, -1);
    camera.position.copy(t.clone().add(dv)); camera.lookAt(t); controls?.update(); fit();
  };
  fitNow = fit;
  /** Look from a direction (the view cube), keeping the distance, then fit. */
  const lookFrom = (dv: Vec) => {
    const t = controls?.target ?? new THREE.Vector3(), d = Math.max(1, camera.position.distanceTo(t));
    const v = V(unitv(dv[1] !== 0 ? [dv[0], dv[1], dv[2] + 1e-4 * dv[1]] : dv)).multiplyScalar(d);
    camera.up.set(0, 1, 0); if (dv[1] !== 0) camera.up.set(0, 0, -dv[1]);
    camera.position.copy(t.clone().add(v)); camera.lookAt(t); controls?.update(); fit();
  };
  /** The Inspector card covers the view's right side (0.7.1: Fit put the model's far end under it):
   *  the canvas stops at the card, so the picture is centred, and Fit fills, the part left free. (A
   *  camera view offset did the same but WebKit drew the grid's lines as wide bands with it.) */
  let freeAspect = 1;
  const resize = () => {
    const w = host.clientWidth, h = host.clientHeight; if (!w || !h || !renderer) return;
    const card = (cardOpen() || sel()) ? host.parentElement?.querySelector(".ipop") : null;
    const fw = Math.round(w - (card ? Math.min(w * 0.5, card.getBoundingClientRect().width + 8) : 0));
    renderer.setSize(fw, h, false);
    renderer.domElement.style.width = `${fw}px`;
    freeAspect = camera.aspect = fw / h;
    px.value.set(2 * 1.0 / fw, 2 * 1.0 / h);
    if (cubeEl) cubeEl.parentElement!.style.left = `${fw - 100}px`;
    camera.updateProjectionMatrix(); draw();
  };

  onMount(() => {
    try { renderer = new THREE.WebGLRenderer({ antialias: true, preserveDrawingBuffer: true }); }
    catch { failed = true; host.querySelector(".nogl")?.classList.add("on"); return; }
    renderer.setPixelRatio(Math.min(2, devicePixelRatio));
    renderer.toneMapping = THREE.NeutralToneMapping;
    { const pm = new THREE.PMREMGenerator(renderer); roomLight = pm.fromScene(new RoomEnvironment(), 0.04, 0.1, 100, { size: 64 }).texture; scene.environment = roomLight; scene.environmentIntensity = 0.9; pm.dispose(); }
    renderer.setClearColor(new THREE.Color(css("--bg2")));
    host.prepend(renderer.domElement);
    controls = new OrbitControls(camera, renderer.domElement);
    controls.enableDamping = false;
    // The wheel zooms towards the pointer, as CAD programs do (0.7.4).
    controls.zoomToCursor = true;
    controls.mouseButtons = { LEFT: THREE.MOUSE.ROTATE, MIDDLE: THREE.MOUSE.PAN, RIGHT: THREE.MOUSE.PAN };
    controls.addEventListener("change", draw);
    camera.position.set(8, 6, 8);
    const ro = new ResizeObserver(resize); ro.observe(host); resize();
    // The graphics card reset: WebGL comes back by itself (draw everything again) or, if it has not
    // within 3 s, the view is made again from nothing.
    let lostT = 0;
    renderer.domElement.addEventListener("webglcontextlost", e => { e.preventDefault(); clearTimeout(lostT); lostT = window.setTimeout(() => { if (renderer?.getContext().isContextLost()) { note("The graphics card restarted: the 3D view was made again.", "note"); setGlGen(g => g + 1); } }, 3000); });
    renderer.domElement.addEventListener("webglcontextrestored", () => { clearTimeout(lostT); build(); });
    // Click (not drag) to select.
    let down: [number, number] | null = null;
    renderer.domElement.addEventListener("pointerdown", e => { down = [e.clientX, e.clientY]; });
    // What is under the pointer (0.7.21): what the ray hits first. A support, nozzle or node ball
    // hit is picked as it is; over pipe (or nothing), a node whose ball is within a few pixels of the
    // pointer and not behind that pipe by more than the pipe's size (a node within 14 px won, even
    // behind pipe: on a dense view the pipe, and a support on its node, could not be picked).
    const pickAt = (e: MouseEvent): Record<string, number> => {
      const r = renderer!.domElement.getBoundingClientRect(), mx = e.clientX - r.left, my = e.clientY - r.top;
      const ray = new THREE.Raycaster(); ray.setFromCamera(new THREE.Vector2(mx / r.width * 2 - 1, -my / r.height * 2 + 1), camera);
      const hit = ray.intersectObjects(pickables, true)[0];
      const u0 = hit?.object.userData ?? {};
      const u: Record<string, number> = u0.pick && hit?.faceIndex !== undefined && hit.faceIndex !== null ? u0.pick(hit.faceIndex) : u0;
      if (u.support !== undefined || u.nozzle !== undefined || u.node !== undefined) return u;
      const k = r.height / 2 / Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
      let best: [number, number] | null = null;
      for (const [n, ni] of nodeInfo) {
        const s = toScreen(ni.p, r.width, r.height); if (!s) continue;
        const d = Math.hypot(s[0] - mx, s[1] - my), far = camera.position.distanceTo(ni.p);
        if (d > Math.max(6, ni.r / far * k + 3)) continue;
        if (hit && far > hit.distance + Math.max(ni.od * 1.5, ni.r * 2)) continue;
        if (!best || d < best[1]) best = [n, d];
      }
      return best ? { node: best[0] } : u;
    };
    // Right-click (not a right-drag, which pans): select what is under the pointer and offer what
    // can be done to it.
    renderer.domElement.addEventListener("contextmenu", e => {
      e.preventDefault();
      if (down && Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 4) return;
      const u = pickAt(e);
      const s = u.node !== undefined ? { kind: "node" as const, id: u.node } : u.support !== undefined ? { kind: "support" as const, id: u.support } : u.nozzle !== undefined ? { kind: "nozzle" as const, id: u.nozzle } : u.element !== undefined ? { kind: "element" as const, id: u.element } : null;
      setSel(s);
      openMenu(e, contextItems(s));
    });
    renderer.domElement.addEventListener("pointerup", e => {
      if (!down || Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 4 || e.button !== 0) return;
      const u = pickAt(e);
      if (u.node !== undefined) setSel({ kind: "node", id: u.node });
      else if (u.support !== undefined) setSel({ kind: "support", id: u.support });
      else if (u.nozzle !== undefined) setSel({ kind: "nozzle", id: u.nozzle });
      else if (u.element !== undefined) setSel({ kind: "element", id: u.element });
      else setSel(null);
    });
    setFit(fit); setStdView(stdView);
    // For the window checks: the camera, the controls and a world point's place on the page.
    (host as any).__v3d = { camera, controls, toPage: (x: number, y: number, z: number) => { const b = renderer!.domElement.getBoundingClientRect(), s = toScreen(new THREE.Vector3(x, y, z), b.width, b.height); return s && [b.left + s[0], b.top + s[1]]; } };
    build(); setTimeout(fit, 30);
    const tick = (t: number) => { anim = requestAnimationFrame(tick); if (((show().anim && show().deformed) || modeShown) && deform.length) { animT = t * speed() / 600; draw(); } };
    anim = requestAnimationFrame(tick);
    // Leaving the view frees the GPU: the scene's geometry, and the WebGL context itself (dispose()
    // alone keeps the context; switching views many times ran the GPU out of contexts, found 0.3.7).
    onCleanup(() => {
      cancelAnimationFrame(anim); cancelAnimationFrame(pendingBuild); ro.disconnect(); controls?.dispose();
      scene.traverse(x => { const mm = x as THREE.Mesh; mm.geometry?.dispose?.(); }); for (const gg of geoCache.values()) gg.dispose(); geoCache.clear();
      renderer?.dispose(); renderer?.forceContextLoss(); renderer = null;
    });
  });
  createEffect(on([() => out(), results, stale, show, colourBy, drawMode, curCase, () => opts().labels, () => opts().contours, () => opts().deform, themeTick], () => { if (!failed) later(); }, { defer: true }));
  createEffect(on([cardOpen, () => !!sel()], () => requestAnimationFrame(resize), { defer: true }));
  createEffect(on(sel, () => { if (!failed && renderer) showSel(); }, { defer: true }));
  // The model's first elements: fit as it grows from nothing.
  createEffect(on(() => out()?.geom?.points.length ?? 0, (n, prev) => { if (renderer && (prev ?? 0) < 2 && n >= 2) setTimeout(fit, 20); }, { defer: true }));

  return (
    <div class="v3d" ref={host}>
      <div class="labels" ref={labels} />
      <div class="nogl"><b>The 3D view needs WebGL</b><span>This computer's graphics did not start it. The element table, analysis, results and isometric all work without it.</span></div>
      <Show when={!model()?.elements.length}><div class="empty"><b>Route the piping</b><span>Type the first element in the table below: its length in DX (east), DY (up) or DZ (south). It draws here at once, at its true diameter.</span></div></Show>
      <Show when={out()?.geom_error}><div class="geoerr">{out()!.geom_error}</div></Show>
      <Show when={out()?.geom?.warnings.length}><div class="geowarn">{out()!.geom!.warnings.join(" ")}</div></Show>
      <Show when={results() && !stale() && (show().colour && colourBy() === "ratio" || modeNo() !== null)}><Legend /></Show>
      <Show when={results() && !stale() && colourBy() === "move" && modeNo() === null}><MoveLegend /></Show>
      <Show when={results() && !stale()}><Player /></Show>
      <Show when={categories(model(), out()?.geom, colourBy())}>{c => <div class="legend3d"><b>{CB.find(x => x[0] === colourBy())?.[1]}</b><For each={c().items}>{([k, col]) => <span class="catrow"><i style={{ background: col }} />{k}</span>}</For></div>}</Show>
      <Show when={results() && stale()}><div class="stalebar3d">The model changed since the analysis: press F5 to analyze again.</div></Show>
      <div class="vcube"><svg class="cube" ref={cubeEl} viewBox="0 0 64 64" width="76" height="76">{FACES.map(([n, d]) => <g class={`cf cf-${n.toLowerCase()}`} data-face={n} onClick={() => lookFrom(d)}><title>{`Look from the ${n.toLowerCase()}`}</title><polygon /><text text-anchor="middle">{n}</text></g>)}</svg></div>
      <div class="axes3d"><span style={{ color: "#D64545" }}>X east</span><span style={{ color: "#3BB273" }}>Y up</span><span style={{ color: "#2B6FD6" }}>Z south</span></div>
    </div>
  );
};

/** What the pipe can be coloured by (0.6.4). */
export const CB: [ColourBy, string][] = [["ratio", "Stress ratio"], ["move", "Movement"], ["size", "Pipe size"], ["material", "Material"], ["cond", "Line conditions"], ["temp", "Temperature (case 1)"], ["soil", "Buried or not"], ["plain", "Plain"]];

/** The bar above the 3D view (0.6.4, after Datum Mesh): the case, colour by, solid or centre line,
 *  the standard views and fit. */
export const CtxBar = () => (
  <div class="ctxbar">
    <label>Case</label>
    <select class="casepick" disabled={!results()} onChange={e => setCaseId(+e.currentTarget.value)} title={results() ? "The load case the view shows" : "Analyze (F5) to choose a case"}>
      <Show when={results()} fallback={<option>—</option>}><For each={results()!.cases}>{c => <option value={c.id} selected={c.id === curCase()?.id}>{c.name}</option>}</For></Show>
    </select>
    <span class="sep" />
    <label>Colour by</label>
    <select class="cbpick" onChange={e => setColourBy(e.currentTarget.value as ColourBy)}><For each={CB}>{([k, l]) => <option value={k} selected={k === colourBy()}>{l}</option>}</For></select>
    <span class="sep" />
    <span class="seg"><button classList={{ on: drawMode() === "solid" }} onClick={() => setDrawMode("solid")}>Solid</button><button classList={{ on: drawMode() === "centre" }} onClick={() => setDrawMode("centre")}>Centre line</button></span>
    <span class="grow" />
    <span class="seg vbar"><For each={[["iso", "Iso"], ["plan", "Plan"], ["front", "Front"], ["side", "Side"]]}>{([k, l]) => <button title={`${l} view`} onClick={() => C.std(k)}>{l}</button>}</For><button title="Fit the model (F)" onClick={() => fitNow()}>Fit</button></span>
  </div>
);

/** The player (0.6.6, after Datum Mesh): play and pause the deformed shape (or the mode shown),
 *  back to the still shape, and the speed. It loops. */
const Player = () => {
  const playing = () => show().anim && (show().deformed || modeNo() !== null);
  return <div class="player3d">
    <button title="Back to the still shape" onClick={() => { setShowPart({ anim: false }); setModeNo(null); }}>⏮</button>
    <button class="pp" title={playing() ? "Pause" : "Play the deformed shape"} onClick={() => playing() ? setShowPart({ anim: false }) : setShowPart({ anim: true, deformed: true })}>{playing() ? "❚❚" : "▶"}</button>
    <span class="what">{modeNo() !== null ? `Mode ${results()?.modes?.[modeNo()!]?.n ?? ""}` : `Deformed · ${curCase()?.name ?? ""}`} · loop</span>
    <span class="seg"><For each={[0.5, 1, 2]}>{v => <button classList={{ on: speed() === v }} onClick={() => setSpeed(v)}>{v}×</button>}</For></span>
  </div>;
};

/** The movement's colours: none to the largest of the case. */
const MoveLegend = () => {
  const c = () => curCase();
  const top = () => { const x = c(); return x ? Math.max(0, ...x.disp.map(d => Math.hypot(d[0], d[1], d[2]))) : 0; };
  return <div class="legend3d"><b>Movement · {c()?.name}</b>
    <div class="lbar"><For each={[0, 0.2, 0.4, 0.6, 0.8]}>{v => <i style={{ background: ratioColour(v + 0.1) }}><small>{fmt("disp", top() * v)}</small></i>}</For><i style={{ background: ratioColour(1) }}><small>{fmt("disp", top())}</small></i></div>
    <span>Largest {fmt("disp", top())}</span></div>;
};

const Legend = () => {
  const c = () => curCase();
  const md = () => { const k = modeNo(); return k === null ? null : results()?.modes?.[k] ?? null; };
  const worst = () => { const x = c(); if (!x || x.worst === null) return null; return x.stresses[x.worst]; };
  return <div class="legend3d">
    <Show when={md()}>{m => <b>Mode {m().n} · {num(m().freq, 4)} Hz <button class="btn sm" onClick={() => setModeNo(null)}>Stop</button></b>}</Show>
    <Show when={!md()}>
    <b>{c()?.stresses.length ? `Stress ratio · ${c()!.name}` : "Highest stress ratio of any case"}</b>
    <div class="lbar"><For each={[0, 0.2, 0.4, 0.6, 0.8]}>{v => <i style={{ background: ratioColour(v + 0.1) }}><small>{num(v, 2)}</small></i>}</For><i style={{ background: ratioColour(1.5) }}><small>1.0</small></i><em>over 1</em></div>
    <span class="catrow lgrey"><i style={{ background: ratioColour(-1) }} />grey: not checked{(results()?.unchecked ?? []).length ? ` (${new Set(results()!.unchecked!.map(u => u.element)).size} not checked: see the summary)` : ""}</span>
    <Show when={c() && c()!.status === "not settled"}><span class="nvalid">NOT VALID: the supports did not settle in {c()!.name}</span></Show>
    <Show when={worst()}>{w => <span class="mono">Worst {num(w().ratio, 3)} at {results()!.geom.points[w().point]?.label}: {fmt("stress", w().stress)} / {fmt("stress", w().allow)}</span>}</Show>
    </Show>
    <Show when={show().deformed && c() && !md()}><span class="muted">Deformed × <input type="range" min="0" max="3" step="0.05" value={show().scale ? Math.log10(show().scale) / 3 + 0.5 : 0.5} onInput={e => setShowPart({ scale: Math.pow(10, (+e.currentTarget.value - 0.5) * 3) })} /> largest move {fmt("disp", Math.max(...c()!.disp.map(d => Math.hypot(d[0], d[1], d[2]))))}</span></Show>
  </div>;
};

export const bounds = (g: Geom): [V3, V3] => {
  const lo: V3 = [Infinity, Infinity, Infinity], hi: V3 = [-Infinity, -Infinity, -Infinity];
  for (const p of g.points) for (let i = 0; i < 3; i++) { lo[i] = Math.min(lo[i], p.p[i]); hi[i] = Math.max(hi[i], p.p[i]); }
  return [lo, hi];
};
const extent = (g: Geom) => { const [lo, hi] = bounds(g); return Math.max(0.5, Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2])); };

/** Sizes of the symbols at a node, as fractions of the pipe's outside diameter there (0.7.19): the
 *  node ball's radius (a little larger than the pipe), and on the centre line the rod's radius and
 *  the ball's (larger than the rod, so it shows and can be clicked, smaller than the pipe). */
const NODE_BALL = 0.62, CL_ROD = 0.12, CL_BALL = 0.4;
/** The supports' and nozzles' least sizes were set for a 6" line (radius 84 mm); on a smaller line
 *  they shrink with it (0.7.19: a 0.8 m beam and a 0.25 m shoe dwarfed a 1" line). */
const small = (r: number) => Math.min(1, r / 0.084);

/** A support's symbol, at the origin, sized s, for a pipe along t. */
/** A support drawn as it is built (0.7.5), in proportion to the pipe at its node: `r` the pipe's
 *  radius, `ro` its outside with insulation, `t` the pipe's direction. Rests, guides and line stops
 *  are a pipe shoe on a beam (with the guide's or stop's plates); an anchor is the shoe welded down
 *  with stiffeners; a restraint a strut from a clamp; a spring a spring can; a hanger a clamp, a rod
 *  and a spring can (or a constant-force housing) hung from a beam above. On a vertical pipe the
 *  shoe becomes a riser clamp with lugs. The sizes are for the picture only. */
/** Support shapes kept between builds by their sizes (a rack has hundreds of the same shoe). */
const supGeo = new Map<string, THREE.BufferGeometry>();
const sgeo = (key: string, make: () => THREE.BufferGeometry) => {
  let gg = supGeo.get(key);
  if (!gg) { if (supGeo.size > 400) { supGeo.forEach(x => x.dispose()); supGeo.clear(); } gg = make(); gg.userData.kept = true; supGeo.set(key, gg); }
  return gg;
};
const supportSymbol = (kind: Model["supports"][number]["kind"], r: number, ro: number, t: Vec, M: { sup: THREE.Material; beam: THREE.Material }, simple = false): THREE.Group => {
  const g = new THREE.Group(), sk = small(r);
  const f = (x: number) => x.toPrecision(5);
  const vertical = Math.abs(t[1]) > 0.9;
  // The local frame: x along the pipe, y up (square to the pipe), z across.
  const ex = unitv(t), ey = vertical ? [1, 0, 0] as Vec : unitv(sub([0, 1, 0], mul(ex, ex[1]))), ez = cross(ex, ey);
  const basis = new THREE.Matrix4().makeBasis(V(ex), V(ey), V(ez)), q = new THREE.Quaternion().setFromRotationMatrix(basis);
  const L = (v: Vec): Vec => addv(addv(mul(ex, v[0]), mul(ey, v[1])), mul(ez, v[2]));
  /** A box w (along) × h (up) × d (across), centred at local (x, y, z). */
  const box = (w: number, h: number, d: number, at: Vec, mat = M.sup) => { const m = new THREE.Mesh(sgeo(`b${f(w)},${f(h)},${f(d)}`, () => new THREE.BoxGeometry(w, h, d)), mat); m.position.copy(V(L(at))); m.quaternion.copy(q); g.add(m); return m; };
  /** A prism of a 2D outline (in the local y–z plane, or x–y with `across`) extruded `len`. */
  const prism = (pts: [number, number][], len: number, at: Vec, across = false, mat = M.beam) => {
    const geo = sgeo(`p${pts.length},${f(pts[0][0])},${f(pts[0][1])},${f(pts[2][0])},${f(pts[2][1])},${f(len)}`, () => { const sh = new THREE.Shape(pts.map(([a, b]) => new THREE.Vector2(a, b))), gx = new THREE.ExtrudeGeometry(sh, { depth: len, bevelEnabled: false }); gx.translate(0, 0, -len / 2); return gx; });
    // Outline x → local z (across) and y → up, extruded along the pipe; or x → along, extruded across.
    const m = new THREE.Mesh(geo, mat); m.position.copy(V(L(at)));
    const b = across ? new THREE.Matrix4().makeBasis(V(ex), V(ey), V(ez)) : new THREE.Matrix4().makeBasis(V(mul(ez, -1)), V(ey), V(ex));
    m.quaternion.setFromRotationMatrix(b); g.add(m); return m;
  };
  const cyl = (rad: number, h: number, at: Vec, dir: Vec, mat = M.sup, n = 20) => { const m = new THREE.Mesh(sgeo(`c${f(rad)},${f(h)},${n}`, () => new THREE.CylinderGeometry(rad, rad, h, n)), mat); m.position.copy(V(at)); m.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), V(unitv(dir))); g.add(m); return m; };
  /** A clamp band round the pipe (a ring with a square section). */
  const band = (w: number, at = 0) => {
    const ri = ro * 1.0, rb = ro + Math.max(r * 0.08, 0.006 * sk);
    const geo = sgeo(`l${f(ri)},${f(rb)},${f(w)}`, () => new THREE.LatheGeometry([new THREE.Vector2(ri, -w / 2), new THREE.Vector2(rb, -w / 2), new THREE.Vector2(rb, w / 2), new THREE.Vector2(ri, w / 2), new THREE.Vector2(ri, -w / 2)], 36));
    const m = new THREE.Mesh(geo, M.sup); m.position.copy(V(mul(ex, at))); m.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), V(ex)); g.add(m); return rb;
  };
  /** An I-beam across under (or over) the pipe, its top (or bottom) face at local height `y`. */
  const beam = (y: number, below = true) => {
    const D = Math.max(r * 1.3, 0.12 * sk), bf = D * 0.55, tf = D * 0.08, tw = D * 0.05, len = Math.max(ro * 5, 0.8 * sk);
    const c = below ? y - D / 2 : y + D / 2;
    if (simple) { box(bf, D, len, [0, c, 0], M.beam); return D; }
    const I: [number, number][] = [[-bf / 2, -D / 2], [bf / 2, -D / 2], [bf / 2, -D / 2 + tf], [tw / 2, -D / 2 + tf], [tw / 2, D / 2 - tf], [bf / 2, D / 2 - tf], [bf / 2, D / 2], [-bf / 2, D / 2], [-bf / 2, D / 2 - tf], [-tw / 2, D / 2 - tf], [-tw / 2, -D / 2 + tf], [-bf / 2, -D / 2 + tf]];
    prism(I, len, [0, c, 0], true);
    return D;
  };
  const tp = Math.max(r * 0.07, 0.006 * sk), Ls = Math.max(r * 2.4, 0.25 * sk), bw = Math.max(ro * 1.3, 0.14 * sk);
  /** A pipe shoe: the curved plate under the pipe, the web, the base plate; returns its base height. */
  const shoe = () => {
    const base = -(ro + Math.max(r * 0.35, 0.05 * sk)), tb = tp * 1.3;
    if (simple) { box(Ls, -base - r * 0.9, bw, [0, (base - r * 0.9) / 2, 0]); return base; }
    const arc: [number, number][] = [];
    for (let k = 0; k <= 16; k++) { const a = Math.PI * (1.25 + 0.5 * k / 16); arc.push([r * Math.cos(a), r * Math.sin(a)]); }
    for (let k = 16; k >= 0; k--) { const a = Math.PI * (1.25 + 0.5 * k / 16); arc.push([(r + tp) * Math.cos(a), (r + tp) * Math.sin(a)]); }
    prism(arc, Ls, [0, 0, 0], false, M.sup);
    const webTop = -(r + tp) * Math.cos(Math.PI * 0.25) * 0 - (r + tp);
    box(Ls, webTop - (base + tb) + tp, tp * 1.2, [0, (webTop + base + tb) / 2, 0]);
    box(Ls, tb, bw, [0, base + tb / 2, 0]);
    return base;
  };
  const vlugs = () => { const rb = band(Math.max(r * 0.6, 0.06 * sk)); for (const k of [-1, 1]) box(Math.max(r * 0.5, 0.05 * sk), tp * 1.5, Math.max(r * 0.9, 0.08 * sk), [0, 0, k * (rb + Math.max(r * 0.45, 0.04 * sk))]); return rb; };
  switch (kind.kind) {
    case "rest": case "guide": case "linestop": {
      if (vertical) { const rb = vlugs(); for (const k of [-1, 1]) box(Math.max(r * 0.9, 0.1 * sk), tp * 2, Math.max(r * 1.0, 0.1 * sk), [0, -tp * 1.8, k * (rb + Math.max(r * 0.45, 0.04 * sk))], M.beam); break; }
      const base = shoe();
      beam(base);
      if (kind.kind === "guide") for (const k of [-1, 1]) { box(Ls * 0.5, tp * 4, tp * 1.4, [0, base + tp * 2, k * (bw / 2 + tp * 1.6)]); box(Ls * 0.5, tp * 1.2, tp * 3, [0, base + tp * 0.6, k * (bw / 2 + tp * 3)]); }
      if (kind.kind === "linestop") for (const k of [-1, 1]) box(tp * 1.4, tp * 4, bw * 0.9, [k * (Ls / 2 + tp * 1.4), base + tp * 2, 0]);
      break;
    }
    case "anchor": {
      if (vertical) { const rb = vlugs(); for (const k of [-1, 1]) for (const j of [-1, 1]) box(tp * 1.2, Math.max(r * 0.6, 0.06 * sk), Math.max(r * 0.5, 0.05 * sk), [j * Math.max(r * 0.25, 0.03 * sk), -Math.max(r * 0.3, 0.03 * sk), k * (rb + Math.max(r * 0.25, 0.025 * sk))]); box(Math.max(r * 2.6, 0.3 * sk), tp * 2, Math.max(rb * 3.2, 0.4 * sk), [0, -Math.max(r * 0.6, 0.06 * sk) - tp, 0], M.beam); break; }
      const base = shoe();
      beam(base);
      // Stiffeners across the shoe at its ends and middle: welded down, it holds every way.
      for (const x of [-Ls / 2 + tp, 0, Ls / 2 - tp]) box(tp * 1.2, -base - r * 0.55, bw * 0.9, [x, (base - r * 0.55) / 2 + tp, 0]);
      break;
    }
    case "restraint": case "spring": {
      const d = unitv(kind.dir as Vec), along = Math.abs(d[0] * ex[0] + d[1] * ex[1] + d[2] * ex[2]) > 0.7;
      const rb = band(Math.max(r * 0.6, 0.06 * sk));
      const isSpring = kind.kind === "spring", Ln = Math.max(ro * 3, 0.45 * sk), rr = Math.max(r * 0.07, 0.01 * sk);
      if (isSpring && Math.abs(d[1]) > 0.9 && !vertical) {
        // A base-mounted spring can under the pipe, its load column up to a plate under the pipe.
        const base = -(ro + Math.max(r * 0.35, 0.05 * sk));
        box(Ls * 0.8, tp * 1.3, bw, [0, base + tp, 0]);
        const can = Math.max(r * 1.6, 0.18 * sk), cr = Math.max(r * 0.8, 0.08 * sk);
        cyl(rr * 1.6, Math.max(r * 0.4, 0.04 * sk), L([0, base - Math.max(r * 0.2, 0.02 * sk), 0]), ey);
        cyl(cr, can, L([0, base - Math.max(r * 0.4, 0.04 * sk) - can / 2, 0]), ey, M.sup, 28);
        box(cr * 2.6, tp * 1.5, cr * 2.6, [0, base - Math.max(r * 0.4, 0.04 * sk) - can - tp, 0], M.beam);
        break;
      }
      // A strut from the clamp outwards (two, beside the pipe, when it holds along the pipe).
      const away = mul(d, -1), offs: Vec[] = along ? [mul(ez, rb + rr * 3), mul(ez, -(rb + rr * 3))] : [mul(away, rb)];
      for (const o of offs) {
        const a0 = o, a1 = addv(o, mul(away, Ln));
        cyl(rr, Ln, mul(addv(a0, a1), 0.5), away, M.beam, 10);
        if (isSpring) cyl(Math.max(r * 0.55, 0.06 * sk), Ln * 0.35, mul(addv(a0, a1), 0.5), away, M.sup, 24);
        cyl(rr * 2.2, rr * 2.6, a0, away, M.sup, 10);
        const pl = new THREE.Mesh(new THREE.BoxGeometry(rr * 9, tp * 1.6, rr * 9), M.beam); pl.position.copy(V(a1)); pl.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), V(away)); g.add(pl);
      }
      break;
    }
    case "hanger": case "constant": {
      // Hung from a beam above: the clamp, the rod, the spring can or the constant-force housing.
      const up: Vec = [0, 1, 0], rb = vertical ? ro : band(Math.max(r * 0.6, 0.06 * sk));
      const rr = Math.max(r * 0.06, 0.008 * sk), gap = Math.max(ro * 1.2, 0.2 * sk), can = Math.max(r * 1.8, 0.22 * sk), cr = Math.max(r * 0.75, 0.08 * sk), top = rb + gap + can + gap * 0.6;
      if (!vertical) for (const k of [-1, 1]) box(Math.max(r * 0.25, 0.03 * sk), Math.max(r * 0.35, 0.04 * sk), tp * 1.2, [0, rb + Math.max(r * 0.15, 0.015 * sk), k * tp * 1.5]);
      cyl(rr, gap, mul(up, rb + gap / 2), up, M.beam, 8);
      if (kind.kind === "hanger") { cyl(cr, can, mul(up, rb + gap + can / 2), up, M.sup, 28); for (const y of [rb + gap, rb + gap + can]) cyl(cr * 1.12, tp * 1.4, mul(up, y), up, M.sup, 28); }
      else { const hb = new THREE.Mesh(new THREE.BoxGeometry(cr * 3, can, cr * 1.8), M.sup); hb.position.set(0, rb + gap + can / 2, 0); g.add(hb); }
      cyl(rr, gap * 0.6, mul(up, rb + gap + can + gap * 0.3), up, M.beam, 8);
      // The beam above, across the pipe.
      const D = Math.max(r * 1.3, 0.12 * sk), bf = D * 0.55, tf = D * 0.08, tw = D * 0.05, len = Math.max(ro * 5, 0.8 * sk);
      const I: [number, number][] = [[-bf / 2, -D / 2], [bf / 2, -D / 2], [bf / 2, -D / 2 + tf], [tw / 2, -D / 2 + tf], [tw / 2, D / 2 - tf], [bf / 2, D / 2 - tf], [bf / 2, D / 2], [-bf / 2, D / 2], [-bf / 2, D / 2 - tf], [-tw / 2, D / 2 - tf], [-tw / 2, -D / 2 + tf], [-bf / 2, -D / 2 + tf]];
      const sh = new THREE.Shape(I.map(([a, b]) => new THREE.Vector2(a, b))), geo = new THREE.ExtrudeGeometry(sh, { depth: len, bevelEnabled: false }); geo.translate(0, 0, -len / 2);
      const bm = new THREE.Mesh(geo, M.beam); bm.position.set(0, top + D / 2, 0);
      const across = vertical ? [0, 0, 1] as Vec : ez, alongH = unitv(cross([0, 1, 0], across));
      bm.quaternion.setFromRotationMatrix(new THREE.Matrix4().makeBasis(V(alongH), new THREE.Vector3(0, 1, 0), V(across))); g.add(bm);
      break;
    }
    case "rotspring": { const m = new THREE.Mesh(new THREE.TorusGeometry(ro * 1.4, Math.max(r * 0.08, 0.008 * sk), 8, 32), M.sup); m.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), V(unitv(kind.dir as Vec))); g.add(m); break; }
  }
  return g;
};

/** What the 3D view's right-click menu offers for what is under the pointer. */
const contextItems = (s: { kind: "node" | "support" | "nozzle" | "element"; id: number } | null): Item[] => {
  const m = model();
  if (!s || !m) return [{ label: "Fit the model", run: () => C.fit(), keys: "F" }, { label: "Analyze", run: () => C.analyze(), keys: "F5" }];
  if (s.kind === "node") return [
    { label: "Add a support", sub: SUPPORTS.map(([k, l]) => ({ label: l, run: () => C.support(k) })) },
    { label: "Nozzle point", run: () => C.nozzle() },
    { label: "Force or moment", run: () => C.load() },
  ];
  if (s.kind === "element") {
    const e = m.elements.find(x => x.id === s.id);
    return [
      { label: "Component", sub: COMPS.map(([k, l]) => ({ label: l, on: !!e && compKey(e.comp) === k, run: () => { if (e) act({ Set: { item: { Element: { ...e, comp: compFrom(k, e, m) } } } }); } })) },
      { label: "Insert a node (split)", run: () => C.split() },
      { label: "Add an element after it", run: () => C.addAfter(), keys: "Ctrl+Enter" },
      { label: "Expansion loop…", run: () => import("./tools").then(t => t.loopWizard()) },
      "-",
      { label: "Delete", run: () => C.del(), keys: "Del" },
    ];
  }
  return [{ label: "Delete", run: () => C.del(), keys: "Del" }];
};
