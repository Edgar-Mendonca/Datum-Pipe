// The pre-flight check (0.6.7 the model checker; grouped from 0.8.5): one list of what is wrong or
// worth a look before (and after) an analysis, each with the way to it. The checks of the model are
// the engine's (`preflight` in the shell's answer: geometry, supports, materials and allowables,
// load cases, nozzles and equipment, other); the window adds only what it alone knows: the last
// analysis's failure, whether the results are out of date, and the last analysis's warnings.
// Errors (the analysis would fail or not be valid) are listed first, on their own.
import { For, Show } from "solid-js";
import { IssueGroup } from "./api";
import { model, out, openDialog, closeDialog, setSel, setView } from "./store";
import { results, stale, solveError } from "./rstate";
import { Dialog } from "./ui";
import { setCardOpen } from "./tree";

export type Level = "error" | "warning" | "note";
export type Group = IssueGroup | "analysis";
export type Finding = { level: Level; group: Group; text: string; node?: number; element?: number };
export const GROUP_NAMES: [Group, string][] = [["geometry", "Geometry"], ["supports", "Supports"], ["materials", "Materials and allowables"], ["cases", "Load cases"], ["nozzles", "Nozzles and equipment"], ["other", "Other"], ["analysis", "The last analysis"]];

const nodeIn = (t: string) => +(/node (\d+)/.exec(t)?.[1] ?? NaN) || undefined;

export const findings = (): Finding[] => {
  const o = out(); if (!model() || !o) return [];
  const f: Finding[] = (o.preflight ?? []).map(i => ({ level: i.severity, group: i.group, text: i.text, node: i.node ?? undefined, element: i.element ?? undefined }));
  const err = solveError();
  if (err) f.push({ level: "error", group: "analysis", text: `The last analysis failed: ${err}`, node: nodeIn(err) });
  const r = results();
  if (r && stale()) f.push({ level: "note", group: "analysis", text: "The model changed since the last analysis: press F5 to analyze again." });
  if (r && !stale()) for (const w of r.warnings) f.push({ level: "warning", group: "analysis", text: w, node: nodeIn(w) });
  return f;
};

/** Go to what a finding is about: its element or node, selected in the 3D view and the table. */
export const showFinding = (x: Finding) => {
  if (x.element !== undefined) setSel({ kind: "element", id: x.element });
  else if (x.node !== undefined) setSel({ kind: "node", id: x.node });
  else return;
  setView("model"); setCardOpen(true);
};

const WORD: Record<Level, string> = { error: "Fix", warning: "Check", note: "Note" };
const Row = (p: { x: Finding }) => {
  const where = () => p.x.element !== undefined ? (() => { const e = model()?.elements.find(q => q.id === p.x.element); return e ? `Element ${e.from}–${e.to}` : ""; })() : p.x.node !== undefined ? `Node ${p.x.node}` : "";
  return <div class={`finding ${p.x.level}`} data-group={p.x.group}><i>{WORD[p.x.level]}</i><span>{p.x.text}</span>
    <Show when={where()}><button class="btn sm" title={`Select ${where().toLowerCase()} in the 3D view and the table`} onClick={() => { showFinding(p.x); closeDialog(); }}>{where()}</button></Show></div>;
};

export const checkModel = () => openDialog(() => {
  const list = () => findings();
  const critical = () => list().filter(x => x.level === "error");
  const rest = (g: Group) => list().filter(x => x.level !== "error" && x.group === g);
  return (
    <Dialog title="Pre-flight check" wide help="analyze">
      <Show when={list().length} fallback={<p class="okline">Nothing to report: every check passes.</p>}>
        <p class="muted">{critical().length} to fix, {list().filter(x => x.level === "warning").length} to check, {list().filter(x => x.level === "note").length} to note. A button beside an item selects what it is about.</p>
        <Show when={critical().length}><div class="pfcrit"><h4>Must be fixed: the analysis fails or its results are not valid</h4><div class="findings"><For each={critical()}>{x => <Row x={x} />}</For></div></div></Show>
        <For each={GROUP_NAMES.filter(([g]) => rest(g).length)}>{([g, name]) => <div class="pfgroup" data-g={g}><h4>{name}</h4><div class="findings"><For each={rest(g)}>{x => <Row x={x} />}</For></div></div>}</For>
      </Show>
    </Dialog>
  );
});
