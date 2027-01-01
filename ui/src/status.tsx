// The analysis status strip (0.8.5): the state of the analysis at a glance, in the status bar.
// Draft (never analysed), Stale (the model changed since), Running, Not solved, and after a solve:
// Completed (every check that applies ran and passed), Completed with exclusions (some checks could
// not be made: never a pass), Not valid (a case did not settle) and the failures counted. Red, amber
// and green are for check results only; what was not checked is grey. The counts are the results'
// own (`tally`, as the message after a solve), so the strip and the message never disagree.
import { Show } from "solid-js";
import { Results } from "./api";
import { model, out, setView, setTab, setPtab } from "./store";
import { results, stale, solving, solveError, tally } from "./rstate";
import { twChecks } from "./instruments";
import { setTableKind } from "./results";
import { checkModel } from "./checker";
import { setDraftInfo, Draft } from "./report";

export type StateKind = "empty" | "draft" | "running" | "stale" | "failed" | "notvalid" | "fail" | "excluded" | "done";
export type AState = { k: StateKind; label: string; why: string; go: () => void };

const plural = (n: number, one: string, many = one + "s") => `${n} ${n === 1 ? one : many}`;
const toSummary = () => { setTableKind("summary"); setView("results"); setTab("results"); };
const toMessages = () => { setView("model"); setPtab("messages"); };

/** The counts a finished analysis comes to, with the thermowells' checks that ran with it. */
export const outcome = (r: Results) => {
  const t = tally(r), tw = twChecks();
  const fails = t.fails + t.bad.length + tw.filter(c => c.pass === false).length;
  const excluded = t.els + t.nzs + t.eqs.length + t.spec + t.extNot + t.testNot + tw.filter(c => c.pass === null).length;
  return { ...t, fails, excluded, twFails: tw.filter(c => c.pass === false).length, twNot: tw.filter(c => c.pass === null).length };
};

/** Why a finished analysis is not a clean pass, in words (empty: it is). */
export const outcomeWhy = (r: Results): string[] => {
  const o = outcome(r), why: string[] = [];
  if (o.nv.length) why.push(`${plural(o.nv.length, "load case")} did not settle (${o.nv.map(c => c.name).join(", ")}): not valid`);
  if (o.fails) why.push(`${plural(o.fails, "check")} fail`);
  if (o.excluded) why.push(`not checked: ${[o.els ? `the code stresses of ${plural(o.els, "element")}` : "", o.nzs ? plural(o.nzs, "nozzle load") : "", o.eqs.length ? `equipment ${o.eqs.join(", ")}` : "", o.spec ? `the wall of ${plural(o.spec, "element")} (special consideration needed)` : "", o.extNot ? `the external pressure checks at ${plural(o.extNot, "place")}` : "", o.testNot ? `the pressure test limits of ${plural(o.testNot, "line condition")}` : "", o.twNot ? plural(o.twNot, "thermowell") : ""].filter(Boolean).join(", ")}`);
  return why;
};

export const analysisState = (): AState => {
  const m = model(), r = results(), pf = out()?.preflight ?? [];
  const fix = pf.filter(i => i.severity === "error").length;
  if (!m || !m.elements.length) return { k: "empty", label: "No piping", why: "Type the piping in the element table to analyze it.", go: checkModel };
  if (solving()) return { k: "running", label: "Analyzing…", why: "Every load case is being solved.", go: toMessages };
  if (!r && solveError()) return { k: "failed", label: "Not solved", why: `The last analysis failed: ${solveError()}`, go: checkModel };
  if (!r) return { k: "draft", label: fix ? `Draft · ${fix} to fix` : "Draft · not analysed", why: fix ? `The pre-flight check found ${plural(fix, "problem")} to fix before an analysis. Click to see them.` : "Not analysed yet: press F5.", go: checkModel };
  if (stale()) return { k: "stale", label: "Stale · analyze again", why: "The model changed since the last analysis: its results are not the model's. Press F5.", go: checkModel };
  const o = outcome(r), why = outcomeWhy(r);
  const warn = r.warnings.length ? ` · ${plural(r.warnings.length, "warning")}` : "";
  if (o.nv.length) return { k: "notvalid", label: `Not valid · ${plural(o.nv.length, "case")} did not settle${o.fails ? ` · ${o.fails} fail` : ""}`, why: why.join("; ") + ".", go: toSummary };
  if (o.fails) return { k: "fail", label: `Completed · ${plural(o.fails, "check")} fail${o.excluded ? ` · ${o.excluded} not checked` : ""}`, why: why.join("; ") + ".", go: toSummary };
  if (o.excluded) return { k: "excluded", label: `Completed with exclusions · ${o.excluded} not checked`, why: why.join("; ") + ". What was not checked is not a pass.", go: toSummary };
  return { k: "done", label: `Completed · every check passes${warn}`, why: `Every check that applies ran and passed${r.warnings.length ? `; the analysis gave ${plural(r.warnings.length, "warning")} (Results)` : ""}.`, go: toSummary };
};

export const StatusStrip = () => {
  const s = () => analysisState();
  return <Show when={out()}><button class={`astate a-${s().k}`} data-state={s().k} title={s().why} onClick={() => s().go()}><i />{s().label}</button></Show>;
};

/** Whether the printed report is a draft, and why (0.8.5): no results, results out of date or of
 *  another model, a case not valid, or checks that could not be made. Failing checks alone do not
 *  make a draft: a report may record a failure. A model with no piping has no analysis to wait for. */
export const draftNow = (): Draft => {
  const m = model(), r = results(), h = out()?.hash ?? "";
  if (!m || !m.elements.length) return { draft: false, why: [], model: h, results: null };
  const why: string[] = [];
  if (solving()) why.push("an analysis is running");
  if (!r) why.push(solveError() ? "the last analysis failed, so there are no results" : "the model has not been analysed, so there are no results");
  else if (stale()) why.push("the model changed since the last analysis, so the results are not the model's");
  else if (r.model_hash && h && r.model_hash !== h) why.push("the results were calculated from a different model (the hashes differ)");
  else {
    const o = outcome(r);
    if (o.nv.length) why.push(`${o.nv.map(c => c.name).join(", ")} did not settle, so ${o.nv.length === 1 ? "its" : "their"} results are not valid`);
    if (o.excluded) why.push(outcomeWhy(r).find(x => x.startsWith("not checked")) ?? "some checks could not be made");
  }
  return { draft: why.length > 0, why, model: h, results: r?.model_hash ?? null };
};
setDraftInfo(draftNow);
