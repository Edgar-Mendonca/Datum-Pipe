// UI tests: the built window (ui/dist) in Chromium with the engine's real models and results
// (cargo run -p datum-core --example dump > tests_ui/fixture.json) behind a mocked Tauri bridge
// that records every call. Run: npm run test:ui (or npm run build:ui && node tests_ui/run.cjs).
const { chromium } = require("playwright");
const fs = require("fs"), http = require("http"), path = require("path");
const root = path.join(__dirname, "../ui/dist"), fix = JSON.parse(fs.readFileSync(path.join(__dirname, "fixture.json")));
const types = { ".js": "text/javascript", ".css": "text/css", ".svg": "image/svg+xml", ".woff2": "font/woff2", ".woff": "font/woff", ".html": "text/html" };
const srv = http.createServer((q, r) => {
  const f = path.join(root, q.url === "/" ? "index.html" : decodeURIComponent(q.url.split("?")[0]));
  fs.readFile(f, (e, b) => { if (e) { r.writeHead(404); return r.end(); } r.writeHead(200, { "content-type": types[path.extname(f)] ?? "application/octet-stream" }); r.end(b); });
});
let failed = 0;
const check = (name, ok, info = "") => { console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok ? "" : "  " + info}`); if (!ok) failed++; };
const shots = process.env.SHOTS;

(async () => {
  await new Promise(ok => srv.listen(0, ok));
  const url = `http://localhost:${srv.address().port}/`;
  const b = await chromium.launch(process.env.CHROMIUM ? { executablePath: process.env.CHROMIUM } : {});
  const p = await b.newPage({ viewport: { width: 1440, height: 900 } });
  const errors = [];
  p.on("pageerror", e => errors.push(e.message));
  p.on("console", m => { if (m.type() === "error") errors.push(m.text()); });
  await p.addInitScript(f => {
    const opts = { autosave: 0, beta: false, theme: "light", openLast: false, units: "SI", contours: "rainbow", labels: true, deform: 0, paper: "A4", landscape: false, company: "" };
    window.__cur = f.models.blank;
    const handlers = {};
    const m = { examples_list: f.examples_list, options: opts, startup_file: null, recovery: null, check_update: null, recent: [], version: "test", unit_table: f.unit_table, library: f.library, verification: f.verification ?? [], validation_report: f.validation_report ?? null, fluid_state: f.fluid_state ?? null,
      // 0.8.6: the shell writes the workbook from its own copy of the results; the mock gives a stub.
      export_xlsx: "data:application/vnd.openxmlformats-officedocument.spreadsheetml.sheet;base64,UEsDBA==" };
    window.__calls = [];
    window.__emit = (e, x) => (handlers[e] ?? []).forEach(h => h({ payload: x }));
    window.__TAURI__ = {
      core: {
        invoke: async (c, a) => {
          window.__calls.push([c, a]);
          if (c === "state") return window.__cur;
          if (c === "new_model") { window.__cur = f.models[a.example] ?? f.models.blank; return window.__cur; }
          // Every edit gives back a new copy of the model, as the shell does.
          // 0.7.20: an edit can be refused (`__reject(op)`) or answered later (`__applyDelay` ms).
          if (c === "apply") {
            if (window.__reject && window.__reject(a.op)) throw "Refused by the engine.";
            if (window.__applyDelay) await new Promise(ok => setTimeout(ok, window.__applyDelay));
            const nx = { ...JSON.parse(JSON.stringify(window.__cur)), dirty: true, undo: true, created: [999] };
            // 0.8.5: the engine's hash of the model changes with every edit of what the analysis reads
            // (not the title block and notes, nor the report's choices).
            if (!a.op.SetMeta && !a.op.SetReport) nx.hash = `e${(window.__edits = (window.__edits ?? 0) + 1)}`;
            if (a.op.SetSettings) { nx.m.units = a.op.SetSettings.units; nx.m.settings = a.op.SetSettings.s; }
            if (a.op.Add?.item?.Support) nx.m.supports.push({ ...a.op.Add.item.Support, id: 999 });
            if (a.op.SetReliefs) nx.m.reliefs = a.op.SetReliefs.list;
            if (a.op.SetVessels) nx.m.vessels = a.op.SetVessels.list;
            if (a.op.SetThermowells) nx.m.thermowells = a.op.SetThermowells.list;
            if (a.op.SetFluids) nx.m.fluids = a.op.SetFluids.list.map((x, k) => ({ ...x, id: x.id || k + 1 }));
            // 0.7.23: the report builder's choices; cases not in the model are dropped, as the engine does.
            if (a.op.SetReport) nx.m.report = { ...a.op.SetReport.report, cases: a.op.SetReport.report.cases.filter(id => nx.m.cases.some(c => c.id === id)) };
            if (a.op.SetJackets) nx.m.jackets = a.op.SetJackets.list;
            if (a.op.Set?.item?.Pipe) nx.m.pipes = nx.m.pipes.map(q => q.id === a.op.Set.item.Pipe.id ? a.op.Set.item.Pipe : q);
            // 0.8.3: load patterns' names, and a point load edited in place.
            if (a.op.SetPatterns) nx.m.patterns = a.op.SetPatterns.list;
            if (a.op.Set?.item?.Load) nx.m.loads = nx.m.loads.map(q => q.id === a.op.Set.item.Load.id ? a.op.Set.item.Load : q);
            if (a.op.SetCases) nx.m.cases = a.op.SetCases.cases.map((c, i) => ({ ...c, id: c.id || 8000 + i }));
            // 0.7.25: what an edit changed besides itself, as the engine says it.
            if (window.__applyNotes) { nx.warnings = window.__applyNotes; window.__applyNotes = null; }
            window.__cur = nx; return nx;
          }
          if (c === "history") return window.__cur;
          // Recovery after a crash, asked for by the test (kept over a reload).
          if (c === "recovery") return sessionStorage.getItem("__rec") ? { name: "L-bend", saved: "10:00" } : null;
          if (c === "recover") { sessionStorage.removeItem("__rec"); if (!a.keep) return null; window.__cur = { ...f.models.lbend, dirty: true }; return window.__cur; }
          const curKey = () => Object.keys(f.models).find(k => f.models[k].m.name === window.__cur.m.name) ?? "";
          // 0.7.19: the engine's answer can be made to come later (`__analyzeDelay` ms), for the model
          // as it was when the solve was asked for, as over the real bridge.
          if (c === "analyze") { const k = curKey(), h = window.__cur.hash; if (window.__analyzeDelay) await new Promise(ok => setTimeout(ok, window.__analyzeDelay)); const r0 = f.results?.[k]; if (r0) { const r = { ...JSON.parse(JSON.stringify(r0)), model_hash: h }; return window.__patchResults ? window.__patchResults(r) : r; } throw "The piping can move without resistance: add supports."; }
          // File › Open: the model named in `__openNext` (none: the dialog was cancelled).
          if (c === "open" && window.__openModel) { window.__cur = window.__openModel; window.__openModel = null; return window.__cur; }
          if (c === "open") { const k = window.__openNext; if (!k) return null; window.__cur = f.models[k]; return window.__cur; }
          if (c === "isometric") return f.iso?.[curKey()] ?? { sheets: [] };
          if (c === "vessel_check") return f.vessels?.[curKey()] ?? [];
          // A thermowell's check, from the engine's fixture for the example, or worked out from the
          // well's frequency ratio as the engine would (the mock has no engine) for ones added here.
          // 0.7.17: answered a little later, as over the real bridge (a badge drawn before the answer must follow it).
          if (c === "thermowell_check") { const r = (window.__cur.m.thermowells ?? []).map((w, i) => f.thermowells?.[curKey()]?.[i] ?? { name: w.name, node: w.node, pressure: w.pressure, rho_f: w.rho_f, reynolds: 0, st: w.st, fs: w.st * w.velocity / w.tip, fn_beam: 1000, hc: 1, fn_: 1000, ratio: w.st * w.velocity / w.tip / 1000, rule: "your limit", upper: w.limit, band: false, freq_pass: w.st * w.velocity / w.tip / 1000 <= w.limit, steady: 1e6, steady_at: 0, steady_root: 1e6, steady_step: 0, vm: 1e6, vm_at: 0, vm_allow: 1.5 * w.allow, cyclic_lift: 1e5, cyclic_drag: 1e4, amp_lift: 1, amp_drag: 1, kt_root: 2.2, kt_step: 0, cyclic: 2e5, cyclic_at: 0, fatigue_allow: w.fatigue, v_ir: 10, cyclic_ir: 1e6, hoop: 1e6, p_shank: 5e7, p_tip: 0, p_rating: 5e7, scruton: 1, allow: w.allow, fatigue: w.fatigue, pass: true, notes: [], scope: [], sweep: [[0, 0], [w.velocity * 1.5, w.st * w.velocity * 1.5 / w.tip]] }); const out = window.__patchTw ? window.__patchTw(JSON.parse(JSON.stringify(r))) : r; return new Promise(ok => setTimeout(() => ok(out), 40)); }
          // 0.8.7: the .pcf import's preview (`__pcfNext`: "odd" by default, "clean", or null for a
          // cancelled file dialog), the model it makes on Import, and the comparison with another file.
          if (c === "preview_pcf") { const k = window.__pcfNext === undefined ? "odd" : window.__pcfNext; return k ? JSON.parse(JSON.stringify(f.pcf_preview[k])) : null; }
          if (c === "import_pcf") { window.__cur = JSON.parse(JSON.stringify(f.pcf_import)); return window.__cur; }
          if (c === "compare_with") { if (window.__cmpNext === null) return null; const r = JSON.parse(JSON.stringify(f.comparison)); return window.__patchCompare ? window.__patchCompare(r) : r; }
          if (c in m) return m[c];
          return null;
        },
      },
      event: { listen: async (e, h) => { (handlers[e] ??= []).push(h); return () => {}; } },
    };
  }, fix);
  await p.goto(url);
  await p.waitForTimeout(900);
  const ops = () => p.evaluate(() => window.__calls.filter(c => c[0] === "apply").map(c => c[1].op));
  const lastOp = async () => (await ops()).slice(-1)[0];
  // The window's number format (api.ts num, 4 significant figures).
  const num4 = v => String(+v.toPrecision(Math.max(4, Math.ceil(Math.log10(Math.abs(v) + 1))))).replace("-", "−");
  const open = async id => {
    await p.evaluate(() => document.querySelector(".tabs .file").click()); await p.waitForTimeout(150);
    // 0.6.7: the blank model is the New tile "Piping model"; the examples are in folders below it.
    if (id === "blank") await p.click('.home .tile[data-new="blank"]'); else { const n = fix.examples_list.find(e => e.id === id).name; await p.click(`.home .tile:has(b:text-is("${n}"))`); }
    await p.waitForTimeout(250);
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(300); }
    await p.evaluate(i => { window.__curId = i; }, id);
    await p.waitForTimeout(200);
  };

  // 1. File page: every worked example, the moss sidebar, the update card.
  const tiles = await p.$$eval(".home .tile b", els => els.map(e => e.textContent));
  check("File page shows every worked example", fix.examples_list.filter(e => e.id !== "blank").every(e => tiles.includes(e.name)) && tiles.includes("Piping model"), JSON.stringify(tiles));
  { const t = (await p.textContent(".home")) ?? "";
    check("File › Home has the New tiles and the examples in folders", ["Piping model", "From a .pcf file", "Vertical vessel", "Horizontal vessel", "Buried line", "Thermowell", "Verification"].every(x => t.includes(x)) && ["Process piping", "Other codes", "Vessels", "Check by hand"].every(x => t.includes(x))); }
  await p.fill(".home .exsearch", "turbine"); await p.waitForTimeout(150);
  { const names = await p.$$eval(".home .tiles:not(.new) .tile b", els => els.map(e => e.textContent));
    check("searching the examples leaves the ones that match", names.length === 1 && names[0] === "Steam line on a pipe rack", JSON.stringify(names)); }
  await p.fill(".home .exsearch", ""); await p.waitForTimeout(100);
  check("File sidebar is the moss accent", (await p.$eval(".bs aside", el => getComputedStyle(el).backgroundColor)) === "rgb(77, 124, 15)");
  check("the update card names Datum Pipe", (await p.textContent(".card .brand")).includes("Datum Pipe"));
  if (shots) await p.screenshot({ path: `${shots}/file.png` });

  // 2. A blank model: ribbon tabs, the table's empty state, the Inspector shows the model.
  await open("blank");
  // File › Export › Import asks the shell to import a piping component file.
  await p.evaluate(() => document.querySelector(".tabs .file").click()); await p.waitForTimeout(150);
  await p.evaluate(() => [...document.querySelectorAll("button")].find(b => b.textContent.trim() === "Export")?.click());
  await p.waitForTimeout(150);
  await p.click('.tile:has(b:text-is("Import a piping component file"))'); await p.waitForTimeout(250);
  if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(250); }
  // 0.8.7: the import is previewed first, and Cancel makes nothing.
  check("File › Export › Import asks the shell for a preview, not the model", await p.evaluate(() => window.__calls.some(c => c[0] === "preview_pcf") && !window.__calls.some(c => c[0] === "import_pcf")));
  check("… and the preview opens", ((await p.textContent(".dlg header")) ?? "").includes("preview"));
  await p.click('.dlg footer button:has-text("Cancel")'); await p.waitForTimeout(150);
  check("Cancel on the preview makes nothing", !(await p.$(".dlg")) && await p.evaluate(() => !window.__calls.some(c => c[0] === "import_pcf") && window.__cur.m.name === "New piping model"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  check("ribbon tabs", JSON.stringify(await p.$$eval(".tabs > button:not(.file)", els => els.map(e => e.textContent))) === JSON.stringify(["Route", "Properties", "Loads", "Supports", "Analyze", "Results", "Isometric", "Vessels", "Instruments", "View", "Help"]));
  check("the table says where to start", (await p.textContent(".etable")).includes("Start here"));
  check("the Inspector shows the model's settings", (await p.textContent(".insp")).includes("Installed temperature"));
  await p.click('.insp label.chk:has-text("Pressure elongation") input'); await p.waitForTimeout(200);
  check("the pressure elongation setting sends one settings edit", (await lastOp())?.SetSettings?.s?.pressure_elongation === true);
  check("the Inspector has the occasional loads", (await p.textContent(".insp")).includes("Design wind pressure") && (await p.textContent(".insp")).includes("Static seismic"));
  await p.click('.insp label.chk:has-text("Branch section modulus") input'); await p.waitForTimeout(200);
  check("the branch section modulus setting sends one settings edit", (await lastOp())?.SetSettings?.s?.branch_ze === false);
  check("the installed temperature is shown in °C", (await p.textContent(".insp")).includes("°C"));

  // 3. Typing 3000 (mm) in DX adds an element of 3 m from node 10 to node 20.
  const dx = await p.$('.newrow input[placeholder="DX"]');
  await dx.fill("3000"); await dx.press("Tab"); await p.waitForTimeout(200);
  const add = await lastOp();
  check("typing DX in the last row adds an element", !!add?.Add?.item?.Element && add.Add.item.Element.from === 10 && add.Add.item.Element.to === 20 && Math.abs(add.Add.item.Element.d[0] - 3) < 1e-12, JSON.stringify(add));
  // Values can carry their units: 10 ft in a field shown in mm, and feet-and-inches.
  const dz = await p.$('.newrow input[placeholder="DZ"]');
  await dz.fill("10 ft"); await dz.press("Tab"); await p.waitForTimeout(200);
  check("a length typed in feet goes in as metres", Math.abs((await lastOp())?.Add?.item?.Element?.d?.[2] - 3.048) < 1e-12, JSON.stringify(await lastOp()));
  const dy0 = await p.$('.newrow input[placeholder="DY"]');
  await dy0.fill("3' 6\""); await dy0.press("Tab"); await p.waitForTimeout(200);
  check("feet and inches add up", Math.abs((await lastOp())?.Add?.item?.Element?.d?.[1] - 1.0668) < 1e-12, JSON.stringify(await lastOp()));
  const n0 = (await ops()).length;
  await dy0.fill("3 kg"); await dy0.press("Tab"); await p.waitForTimeout(200);
  check("a unit of the wrong kind is refused with a reason", (await ops()).length === n0 && (await p.textContent("#toast")).includes("not a unit of length"));

  // 4. Units: US sends SetSettings; Options shows the units in words.
  await p.click('.ribbon button[title="US: ft, in, lbf, psi"]'); await p.waitForTimeout(150);
  check("US units send one settings edit", (await lastOp())?.SetSettings?.units === "US");

  // 5. Supports need a node: with nothing selected a support explains what to do.
  await p.click('.tabs > button:text-is("Supports")');
  await p.click('.ribbon button[title="Anchor"]'); await p.waitForTimeout(150);
  check("a support with nothing selected says to pick a node", (await p.textContent("#toast")).includes("Select a node"));

  // 6. Property dialogs: pipes with library sizes, materials with typical allowables marked.
  await p.click('.tabs > button:text-is("Properties")');
  await p.click('.ribbon button[title="Pipes"]'); await p.waitForTimeout(300);
  check("the pipes dialog offers the library sizes", (await p.$$eval(".dlg select option", els => els.map(e => e.textContent))).includes('24"'));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click('.ribbon button[title="Materials"]'); await p.waitForTimeout(300);
  check("materials say allowables are inputs to check", (await p.textContent(".dlg")).includes("check them against your code edition"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);

  // 7. Load cases dialog lists the recommended cases.
  await p.click('.tabs > button:text-is("Loads")');
  await p.click('.ribbon button[title="Load Cases"]'); await p.waitForTimeout(300);
  const caseNames = await p.$$eval(".dlg .tbl.cases tbody tr td:first-child input", els => els.map(e => e.value));
  check("load cases: OPE1, SUS, EXP1", JSON.stringify(caseNames) === JSON.stringify(["OPE1", "SUS", "EXP1"]), JSON.stringify(caseNames));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);

  // 8. Print preview, report view, help cards, Tell Me, dark theme.
  await p.keyboard.press("Control+p"); await p.waitForTimeout(500);
  check("print preview shows a page", (await p.$$(".pprev .ppage")).length >= 1);
  check("the report says allowables are the user's inputs", (await p.textContent(".pprev")).includes("Allowable stresses are the user's inputs"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(200);
  await p.click('.side button[title="Report"]'); await p.waitForTimeout(200);
  check("the Report view shows the input echo", (await p.textContent(".rsheet")).includes("Line conditions"));
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(150);
  await p.click(".etable .help"); await p.waitForTimeout(150);
  check("the ? beside the table opens its card", (await p.textContent(".dlg")).includes("DX, DY or DZ"));
  await p.keyboard.press("Escape");
  await p.keyboard.press("Control+k"); await p.waitForTimeout(150);
  await p.keyboard.type("rest");
  check("Tell Me finds the rest support", (await p.textContent(".pal .pl")).includes("Rest"));
  await p.keyboard.press("Escape");
  await p.click(".theme"); await p.waitForTimeout(150);
  check("dark theme applies", await p.evaluate(() => document.documentElement.dataset.theme === "dark"));
  if (shots) await p.screenshot({ path: `${shots}/dark.png` });
  await p.click(".theme"); await p.click(".theme"); await p.waitForTimeout(100);

  // 9. The L-bend example: the 3D view draws it, the table lists it, Analyze shows results.
  await open("lbend");
  check("the table lists the L-bend's elements", (await p.$$(".egrid tbody tr:not(.newrow)")).length === fix.models.lbend.m.elements.length);
  check("the 3D view has a canvas", !!(await p.$(".v3d canvas")));
  // Right-click on empty space in the 3D view offers Fit and Analyze; Escape closes the menu.
  const cv = await (await p.$(".v3d canvas")).boundingBox();
  await p.mouse.click(cv.x + 12, cv.y + cv.height - 12, { button: "right" }); await p.waitForTimeout(200);
  check("right-clicking the 3D view opens a menu", ((await p.textContent(".menu").catch(() => "")) ?? "").includes("Fit the model"));
  await p.keyboard.press("Escape"); await p.mouse.click(cv.x + 12, cv.y + 12); await p.waitForTimeout(150);
  check("node numbers are drawn", (await p.$$eval(".nlabel", els => els.map(e => e.textContent))).includes("20"));
  // Typing across a row keeps the keyboard in the table after each edit (0.1.2: every row was rebuilt).
  const dy = await p.$('.egrid tbody tr:first-child td:nth-child(5) input');
  await dy.click(); await dy.fill("100"); await p.keyboard.press("Tab"); await p.waitForTimeout(300);
  check("Tab after an edit moves to the next cell and keeps the focus", await p.evaluate(() => { const a = document.activeElement; return !!a && a.closest("td")?.cellIndex === 5 && a.closest("tr")?.rowIndex === 1; }));
  await p.click('.egrid tbody tr:first-child td.rn'); await p.waitForTimeout(150);
  check("clicking a row selects the element", (await p.textContent(".insp header")).includes("Element"));
  if (shots) await p.screenshot({ path: `${shots}/lbend.png` });
  await p.keyboard.press("F5"); await p.waitForTimeout(500);
  check("Analyze reports the load cases and the equilibrium", (await p.textContent("#toast")).includes("Reactions balance the loads in every case"));
  check("the legend shows the stress ratio", !!(await p.$(".legend3d")));
  if (shots) await p.screenshot({ path: `${shots}/lbend-results.png` });
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
  const sumTxt = await p.textContent(".rtable");
  check("the summary lists SUS and EXP1 with their checks", sumTxt.includes("SUS") && sumTxt.includes("EXP1") && sumTxt.includes("PASS"));
  await p.click('.rtabs button:text-is("Support loads")'); await p.waitForTimeout(150);
  check("support loads list both anchors", (await p.$$(".rtable tbody tr")).length === 2);
  check("support loads show the state of one-way and gapped supports", (await p.textContent(".rtable thead")).includes("State"));
  await p.click('.rtabs button:text-is("Hangers")'); await p.waitForTimeout(150);
  check("the Hangers table says how to add one when there is none", (await p.textContent("body")).includes("Supports › Spring Hanger"));
  await p.click('.rtabs button:text-is("Equilibrium")'); await p.waitForTimeout(150);
  check("the equilibrium table ticks every case", (await p.$$eval(".rtable tbody tr td:last-child", els => els.every(e => e.textContent.includes("✓")))));
  await p.click('.rtabs button:text-is("Code stresses")'); await p.waitForTimeout(150);
  check("code stresses are shown in MPa", (await p.textContent(".rtable thead")).includes("MPa"));
  if (shots) await p.screenshot({ path: `${shots}/results.png` });
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(200);
  await p.click('.tabs > button:text-is("Help")');
  await p.click('.ribbon button[title="Verification"]'); await p.waitForTimeout(400);
  check("Help › Verification: every check passes", (await p.textContent(".dlg .verif")).includes(`${fix.verification.length} of ${fix.verification.length} checks pass`));
  // 0.7.30: the validation report, written by the engine, saved from Help › Verification.
  await p.click(".dlg .vreport"); await p.waitForTimeout(300);
  { const saved = await p.evaluate(() => window.__calls.filter(c => c[0] === "save_file").map(c => c[1]).pop());
    check("Help › Verification saves the validation report with every check", !!saved && /validation report\.html$/.test(saved.name) && saved.data.includes(`${fix.verification.length} of ${fix.verification.length} checks pass`) && saved.data.includes("Not validated"), saved?.name); }
  await p.keyboard.press("Escape");
  await p.click('.ribbon button[title="Where each equation is published"]'); await p.waitForTimeout(300);
  const src = await p.textContent(".dlg");
  check("Help › Sources lists where each equation is published", src.includes("not affiliated with or endorsed by ASME") && src.includes("Markl") && (await p.$$(".dlg .tbl tbody tr")).length >= 10);
  await p.keyboard.press("Escape");

  // The expansion loop wizard sends one Loop edit for the selected straight element.
  await p.click('.egrid tbody tr:nth-child(2) td.rn'); await p.waitForTimeout(150);
  await p.click('.tabs > button:text-is("Properties")');
  await p.click('.ribbon button[title="Turn the selected straight element into an expansion loop"]'); await p.waitForTimeout(250);
  check("the loop wizard draws the loop", !!(await p.$(".dlg .looppic path")));
  await p.click('.dlg .btn.pri'); await p.waitForTimeout(250);
  const lp = await lastOp();
  check("the loop wizard sends a Loop edit", !!lp?.Loop && lp.Loop.width > 0 && lp.Loop.height > 0, JSON.stringify(lp));
  await p.click('.ribbon button[title="Copy Section"]'); await p.waitForTimeout(250);
  await p.click('.dlg .btn.pri'); await p.waitForTimeout(250);
  check("copy a section sends a Duplicate edit", !!(await lastOp())?.Duplicate);
  // A new rest is one-way; its Inspector offers the one-way switch and the gap.
  await p.click('.egrid tbody tr:nth-child(2) td.rn'); await p.waitForTimeout(150);
  await p.click('.tabs > button:text-is("Supports")');
  await p.click('.ribbon button[title="Rest"]'); await p.waitForTimeout(250);
  const rest = (await lastOp())?.Add?.item?.Support;
  check("a new rest is one-way with no gap", rest?.kind?.kind === "rest" && rest.one_way === true && rest.gap === 0, JSON.stringify(rest));
  const ins = await p.textContent(".insp");
  check("the rest's Inspector offers one-way, the gap and friction", ins.includes("One-way: the pipe can lift off") && ins.includes("Gap below the pipe") && ins.includes("Friction coefficient"), ins.slice(0, 200));
  check("a new rest has no friction until it is given one", rest?.mu === 0);
  await p.click('.ribbon button[title="The springs hangers are chosen from, and the load variation allowed"]'); await p.waitForTimeout(300);
  check("the spring table lists the generic sizes and says to use the supplier's", (await p.$$(".dlg .tbl tbody tr")).length === 60 && (await p.textContent(".dlg")).includes("supplier"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.click('.tabs > button:text-is("Properties")');

  // US units: lengths in feet, stresses in psi, the isometric in feet and inches.
  await p.click('.tabs > button:text-is("Route")');
  await p.click('.ribbon button[title="US: ft, in, lbf, psi"]'); await p.waitForTimeout(300);
  check("US units: the L-bend's 6000 mm leg shows as 19.685 ft", (await p.textContent(".egrid tbody tr:first-child")).includes("19.685") && (await p.textContent(".etable header")).includes("ft"));
  await p.click('.ribbon button[title="SI: mm, N, MPa, bar"]'); await p.waitForTimeout(200);

  // 10. The pump example: deformed shape, nozzle loads, the report's results pages.
  await open("pump");
  await p.keyboard.press("F5"); await p.waitForTimeout(500);
  await p.click('.ribbon button[title="Deformed Shape"]'); await p.waitForTimeout(300);
  check("the deformed shape shows its scale", (await p.textContent(".legend3d")).includes("largest move"));
  if (shots) await p.screenshot({ path: `${shots}/pump-deformed.png` });
  await p.click('.ribbon button[title="Nozzle Loads"]'); await p.waitForTimeout(200);
  check("nozzle loads name the pump nozzle with a result", (await p.textContent(".rtable")).includes("P-101 discharge") && (await p.$$(".rtable .pass")).length >= 1);
  await p.click('.side button[title="Report"]'); await p.waitForTimeout(300);
  const rep = await p.textContent(".rsheet");
  check("the report has the stress summary, support and nozzle loads and the equilibrium", rep.includes("4. Stress summary") && rep.includes("3. Basis of the analysis") && /\d+\. Support loads/.test(rep) && /\d+\. Nozzle loads/.test(rep) && /\d+\. Equilibrium checks/.test(rep));
  // 0.7.23: the sections number themselves in print order.
  { const hs = await p.$$eval(".rsheet .preport h3", els => els.map(e => e.textContent));
    check("the report's sections are numbered 1, 2, 3 … in print order", hs.length >= 7 && hs.filter(h => /^\d+\. /.test(h)).every((h, i) => h.startsWith(`${i + 1}. `)), JSON.stringify(hs)); }
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(200);

  // 11. The isometric: lines, dimensions, symbols, tags; it prints with the report.
  await p.click('.side button[title="Isometric"]'); await p.waitForTimeout(400);
  check("the isometric draws every element's dimension", (await p.$$(".isosvg .dim")).length === fix.models.pump.m.elements.length);
  check("the isometric shows the stress ratio tags", (await p.textContent(".isosvg")).includes("0.") && (await p.textContent(".isosvg")).includes("P-101"));
  if (shots) await p.screenshot({ path: `${shots}/iso.png` });
  // 0.7.18: the isometric saves as DXF and DWG, drawn by the engine with the ribbon's choices.
  await p.click(".isopage .isodxf"); await p.waitForTimeout(150);
  await p.click(".isopage .isodwg"); await p.waitForTimeout(150);
  { const ex = await p.evaluate(() => window.__calls.filter(c => c[0] === "export_iso").map(c => c[1]));
    check("the isometric saves as DXF and as DWG with the Show and Sheets choices", ex.length === 2 && ex[0].kind === "dxf" && ex[1].kind === "dwg" && ex[0].opts.dims === true && typeof ex[0].opts.perSheet === "number" && /^\d{4}-\d\d-\d\d$/.test(ex[0].date), JSON.stringify(ex)); }
  await p.keyboard.press("Control+p"); await p.waitForTimeout(700);
  check("the printout includes the isometric sheet", (await p.$$(".pprev .isosvg")).length >= 1);
  if (shots) await p.screenshot({ path: `${shots}/print.png` });
  await p.keyboard.press("Escape"); await p.waitForTimeout(200);
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(200);

  // 12. Every example opens, analyzes, draws its isometric and prints its report.
  for (const ex of fix.examples_list.filter(e => e.id !== "blank" && fix.models[e.id].m.elements.length)) {
    await open(ex.id);
    await p.keyboard.press("F5"); await p.waitForTimeout(400);
    const ok = (await p.textContent("#toast")).includes("Reactions balance the loads in every case");
    await p.click('.side button[title="Isometric"]'); await p.waitForTimeout(300);
    const dims = (await p.$$(".isosvg .dim")).length;
    await p.keyboard.press("Control+p"); await p.waitForTimeout(700);
    const pages = (await p.$$(".pprev .ppage")).length;
    await p.keyboard.press("Escape"); await p.waitForTimeout(200);
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(150);
    check(`${ex.name}: analyzes, draws its isometric, prints ${pages} pages`, ok && dims > 0 && pages >= 3, `${ok} ${dims} ${pages}`);
  }

  // 13. Rotating equipment: the steam line's turbine in Results › Equipment, and the dialog.
  await open("steam");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
  await p.click('.rtabs button:text-is("Equipment")'); await p.waitForTimeout(200);
  await p.click('.ctabs button:has(b:text-is("OPE1"))'); await p.waitForTimeout(200);
  const eqText = await p.textContent(".results, body");
  check("Results › Equipment shows the turbine's criteria", eqText.includes("T-301") && eqText.includes("3F + 1M ≤ 500·De"), eqText.slice(0, 200));
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(150);
  await p.click('.tabs > button:text-is("Supports")');
  await p.click('.ribbon button[title^="Group nozzles into pumps"]'); await p.waitForTimeout(300);
  check("the equipment dialog lists the turbine and its criteria", ((await p.textContent(".dlg")) ?? "").includes("All nozzles resolved at") && (await p.$$(".dlg .eqcard")).length === 1);
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);

  // 14. Flange leakage: the pump's valve flanges in Results › Flanges, and the dialog.
  await open("pump");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
  await p.click('.rtabs button:text-is("Flanges")'); await p.waitForTimeout(200);
  await p.click('.ctabs button:has(b:text-is("OPE1"))'); await p.waitForTimeout(200);
  check("Results › Flanges shows the valve's equivalent pressure", (await p.$$(".rtable tbody tr")).length === 1 && (await p.textContent(".rtable thead")).includes("P_eq"));
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(150);
  await p.click('.tabs > button:text-is("Loads")');
  await p.click('.ribbon button[title^="Check flanged joints"]'); await p.waitForTimeout(300);
  check("the flange dialog lists the valve with its gasket and rating", (await p.$$(".dlg .tbl tbody tr")).length === 1 && ((await p.textContent(".dlg")) ?? "").includes("16M/(πG³)"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);

  // 15. Relief valve thrust: the vent stack's thrust in Results › Relief, its cases, and the dialog.
  await open("relief");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
  await p.click('.rtabs button:text-is("Relief")'); await p.waitForTimeout(200);
  check("Results › Relief shows the valve's thrust", (await p.$$(".rtable tbody tr")).length === 1 && ((await p.textContent(".rtable tbody")) ?? "").includes("PSV-1"));
  await p.click('.rtabs button:text-is("Code stresses")'); await p.waitForTimeout(200);
  check("the relief cases OPE1+RV and OCC RV are there", (await p.$$('.ctabs button:has(b:text-is("OCC RV"))')).length === 1 && (await p.$$('.ctabs button:has(b:text-is("OPE1+RV"))')).length === 1);
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(150);
  await p.click('.tabs > button:text-is("Loads")');
  await p.click('.ribbon button[title^="Relief valves discharging"]'); await p.waitForTimeout(300);
  check("the relief dialog lists the valve at its open end", (await p.$$(".dlg .tbl tbody tr")).length === 1 && ((await p.textContent(".dlg")) ?? "").includes("DLF"));
  await p.click('.dlg button:text-is("Add a relief valve")'); await p.waitForTimeout(300);
  check("adding a relief valve adds a row", (await p.$$(".dlg .tbl tbody tr")).length === 2);
  await p.click('.dlg .tbl tbody tr:nth-child(2) button.x'); await p.waitForTimeout(300);
  check("removing it takes the row away", (await p.$$(".dlg .tbl tbody tr")).length === 1);
  await p.click('.dlg button:text-is("Close")'); await p.waitForTimeout(150);
  check("the relief dialog closes", (await p.$$(".dlg")).length === 0);

  // 16. Nozzle flexibility: the tank outlet's wall stiffness in the nozzle's Inspector.
  await open("tank");
  await p.click('.egrid tbody tr:nth-child(1) td.rn'); await p.waitForTimeout(150);
  await p.click('.insp button:text-is("Node 10")'); await p.waitForTimeout(150);
  await p.click('.insp button.ti:has-text("TK-401 outlet")'); await p.waitForTimeout(150);
  const insp = (await p.textContent(".insp")) ?? "";
  const vals = await p.$$eval(".insp input", xs => xs.map(x => x.value));
  check("the nozzle Inspector has the wall flexibility with the example's stiffness", insp.includes("Wall flexibility") && insp.includes("Bending, circ.") && vals.includes("35000"), vals.join(","));

  // Cold spring: a field on straight pipe (not on bends), sent as the element's cut, and a column in Load Cases.
  await open("lbend");
  await p.click('.egrid tbody tr:nth-child(2) td.rn'); await p.waitForTimeout(150);
  check("straight pipe offers a cold spring", ((await p.textContent(".insp")) ?? "").includes("Cold spring"));
  await p.fill('.insp .iprow:has(label:has-text("Cold spring")) input', "3"); await p.press('.insp .iprow:has(label:has-text("Cold spring")) input', "Tab"); await p.waitForTimeout(200);
  { const op = await lastOp(); const el = op?.Set?.item?.Element;
    check("the cold spring is sent in metres", !!el && Math.abs(el.cold - 0.003) < 1e-9, JSON.stringify(op)); }
  await p.click('.egrid tbody tr:nth-child(1) td.rn'); await p.waitForTimeout(150);
  check("a bend does not offer a cold spring", !((await p.textContent(".insp")) ?? "").includes("Cold spring"));
  await p.click('.tabs > button:text-is("Loads")');
  await p.click('.ribbon button[title="Load Cases"]'); await p.waitForTimeout(300);
  check("load cases have a cold spring column", ((await p.textContent(".dlg .tbl.cases thead")) ?? "").includes("Cold spring") && (await p.$$(".dlg .tbl.cases input.cs")).length >= 2);
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);

  // Power piping: the example uses the power piping code, its factor shows in the checks, and the code can be changed.
  await open("power");
  check("Analysis settings show the power piping code and k 1.2", (await p.inputValue("#pcode")) === "b31.1" && (await p.inputValue("#occk")) === "1.2");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
  await p.click('.rtabs button:text-is("Summary")'); await p.waitForTimeout(200);
  check("the occasional check reads ≤ 1.2 Sh", ((await p.textContent('.rtable tr:has(b:text-is("OCC WIN"))')) ?? "").includes("≤ 1.2 Sh"));
  await p.click('.side button[title="Report"]'); await p.waitForTimeout(300);
  check("the report names the power piping code", ((await p.textContent(".preport")) ?? "").includes("the power piping code (ASME B31.1)"));
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(200);
  await open("power");
  await p.selectOption("#pcode", "en13480"); await p.waitForTimeout(200);
  { const op = await lastOp(); check("choosing the European piping standard sends it with k 1.2", op?.SetSettings?.s?.code === "en13480" && op?.SetSettings?.s?.occ_k === 1.2); }
  await open("power");
  await p.selectOption("#pcode", "b31.3"); await p.waitForTimeout(200);
  { const op = await lastOp(); check("choosing the process piping code sends it with k 1.33", op?.SetSettings?.s?.code === "b31.3" && op?.SetSettings?.s?.occ_k === 1.33, JSON.stringify(op?.SetSettings?.s?.code)); }

  // Buried pipe: the element's soil, the Soils dialog, Results › Soil and the report.
  await open("buried");
  await p.click('.egrid tbody tr:nth-child(1) td.rn'); await p.waitForTimeout(150);
  check("a buried element shows its soil", (await p.inputValue("#soilsel")) === "1");
  await p.click('.insp button:text-is("Soils")'); await p.waitForTimeout(300);
  { const vals = await p.$$eval(".dlg .tbl input", xs => xs.map(x => x.value));
    check("the Soils dialog lists the sand at 1500 mm, 18 kN/m³, 32°", vals.includes("Medium dense sand") && vals.includes("1500") && vals.includes("18") && vals.includes("32"), vals.slice(0, 8).join(",")); }
  await p.click('.dlg button:text-is("Add a soil")'); await p.waitForTimeout(200);
  { const op = await lastOp(); check("adding a soil sends a second soil with its own number", op?.SetSoils?.list?.length === 2 && op.SetSoils.list[1].id === 2); }
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await open("buried");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
  await p.click('.rtabs button:text-is("Soil")'); await p.waitForTimeout(200);
  check("Results › Soil lists the buried points and where the soil yielded", (await p.$$(".rtable tbody tr")).length >= 20 && ((await p.textContent(".rtable")) ?? "").includes("yielded"));
  await p.click('.side button[title="Report"]'); await p.waitForTimeout(300);
  { const rep = (await p.textContent(".preport")) ?? "";
    check("the report has the soils and the soil loads", rep.includes("Soils (buried pipe)") && rep.includes("Soil loads on buried pipe")); }
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(200);

  // 17. Expansion joints: the example's joint in the Inspector, analysed, and on the isometric.
  await open("bellows");
  await p.click('.egrid tbody tr:nth-child(3) td.rn'); await p.waitForTimeout(150);
  const bi = (await p.textContent(".insp")) ?? "";
  check("the expansion joint's Inspector has its rates and the tied box", bi.includes("Axial rate") && bi.includes("Lateral rate") && bi.includes("Tied"));
  check("the table names the component", ((await p.textContent(".egrid")) ?? "").includes("Expansion joint"));
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.side button[title="Isometric"]'); await p.waitForTimeout(300);
  check("the isometric draws", (await p.$$(".isosvg path")).length > 5);
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(150);

  // 18. Wind by height and both directions: the Inspector's profile editor and the checkbox.
  await open("blank");
  await p.click('.insp button:text-is("Wind by height")'); await p.waitForTimeout(200);
  const prof = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.SetSettings).map(c => c[1].op.SetSettings.s.wind_profile).pop());
  check("Wind by height starts a profile of two rows", Array.isArray(prof) && prof.length === 2 && prof[1][0] > prof[0][0], JSON.stringify(prof));
  check("the profile table shows", (await p.$$('.insp .tbl tbody tr')).length === 2);
  await p.click('.insp label.chk:has-text("both directions") input'); await p.waitForTimeout(200);
  const both = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.SetSettings).map(c => c[1].op.SetSettings.s.occ_both).pop());
  check("the both-directions box sets the option", both === true);

  // 19. Export a piping component file from File › Export.
  await open("lbend");
  await p.click('button.file'); await p.waitForTimeout(250);
  await p.click('.bs aside button:has-text("Export")'); await p.waitForTimeout(200);
  await p.click('button.tile:has-text("Export a piping component file")'); await p.waitForTimeout(300);
  check("Export a piping component file asks the engine for the file", await p.evaluate(() => window.__calls.some(c => c[0] === "export_pcf")));

  // 20. Vessels: the separator example's vessel, its drawing and results; a new vessel; the report.
  await open("separator");
  await p.click('.side button[title="Vessels"]'); await p.waitForTimeout(300);
  const vt = (await p.textContent(".vpage")) ?? "";
  check("the Vessels view shows V-101 with its MAWP and test pressure", vt.includes("V-101") && vt.includes("MAWP at the top") && vt.includes("Hydrotest pressure"));
  check("the vessel is drawn", (await p.$$(".vdraw path")).length >= 2);
  check("every part has a result row", (await p.$$(".vtables table:first-of-type tbody tr")).length === 3);
  check("the vessel offers the European rules, default first", (await p.inputValue("#vrules")) === "default" && ((await p.textContent("#vrules")) ?? "").includes("EN 13445-3"));
  await p.selectOption("#vrules", "en13445"); await p.waitForTimeout(200);
  { const op = await lastOp(); check("choosing the European rules sends them", op?.SetVessels?.list?.[0]?.rules === "en13445", JSON.stringify(op?.SetVessels?.list?.[0]?.rules)); }
  // 0.7.22: the tables name the European test basis; adding a shell course keeps every nozzle on
  // its own part (they held the part's place in the list, so the gas outlet moved onto the new shell).
  { const t = (await p.textContent(".vtables")) ?? "";
    const heads = await p.$$eval(".vtables th", h => h.map(x => x.textContent));
    check("with the European rules the tables give their test basis", heads.includes("Sy / 1.05") && !heads.includes("0.9 Sy") && t.includes("1.43 × MAWP"), JSON.stringify(heads.slice(0, 12)));
    const v0 = fix.models.separator.m.vessels[0], partOf = (v, z) => v.parts[z.part]?.name;
    await p.click('.vpage button:has-text("Add a shell course")'); await p.waitForTimeout(200);
    const v1 = (await lastOp())?.SetVessels?.list?.[0];
    check("adding a shell course keeps each nozzle on its own part", v1 && v1.parts.length === v0.parts.length + 1 && v0.nozzles.every((z, k) => partOf(v1, v1.nozzles[k]) === partOf(v0, z)), JSON.stringify(v1?.nozzles?.map(z => [z.name, partOf(v1, z)])));
    // The rings' moment of inertia is typed in the unit table's unit (it was m⁴ in SI and US).
    const ringRow = await p.$('.vpage .iprow:has(label:has-text("Ring moment of inertia"))');
    check("the ring moment of inertia is in mm⁴", ringRow && ((await ringRow.textContent()) ?? "").includes("mm⁴") && !((await ringRow.textContent()) ?? "").includes("m⁴)"), ringRow ? await ringRow.textContent() : "no row");
    await p.keyboard.press("Control+z"); await p.waitForTimeout(200); }
  check("every nozzle has a reinforcement row, all passing", (await p.$$(".vtables table:nth-of-type(2) tbody tr")).length === 4 && (await p.$$(".vtables table:nth-of-type(2) .fail")).length === 0);
  check("the nozzles are drawn", (await p.$$(".vdraw g path")).length >= 8);
  check("the nozzle editor lists them with their sizes", (await p.$$(".vleft table:nth-of-type(2) tbody tr")).length === 4);
  check("the shell governs", ((await p.textContent(".vsum")) ?? "").includes("set by Shell"));
  check("V-101 shows wind, seismic, the skirt, bolts and base ring", vt.includes("Wind, seismic and the skirt") && vt.includes("Anchor bolts") && vt.includes("Base ring thickness") && vt.includes("Skirt (base)"));
  check("the skirt editor shows for a vertical vessel", vt.includes("On a skirt") && vt.includes("Bolt circle"));
  const scheds = await p.$$eval(".vleft table:nth-of-type(2) tbody tr td:nth-child(5) select:nth-of-type(2)", xs => xs.map(x => x.value));
  check("each nozzle's schedule box shows its own schedule", scheds[0] === "80" && scheds[2] === "160", scheds.join(","));
  // Picking a size sends the library's dimensions (in metres) unchanged.
  await p.selectOption(".vleft table:nth-of-type(2) tbody tr:nth-child(1) td:nth-child(5) select >> nth=0", "6"); await p.waitForTimeout(250);
  const nn = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.SetVessels).map(c => c[1].op.SetVessels.list[0].nozzles[0]).pop());
  check("picking a nozzle size sends its outside diameter in metres", Math.abs(nn.od - 0.168275) < 1e-6 && nn.t > 0.005 && nn.t < 0.02, JSON.stringify(nn));
  await p.keyboard.press("F5"); await p.waitForTimeout(500);
  check("V-101's inlet line loads are checked on N1's neck", ((await p.textContent(".vpage")) ?? "").includes("Piping loads on the nozzles") && ((await p.textContent(".vpage")) ?? "").includes("N1 inlet"));
  check("V-101's lifting lugs are checked", ((await p.textContent(".vpage")) ?? "").includes("Lug: tension across the hole") && ((await p.textContent(".vpage")) ?? "").includes("Lifting lugs and trunnions"));
  check("V-101's manway cover is checked by the bolted flange method", vt.includes("Bolted flanges and covers") && vt.includes("M1 cover (cover, thickness)"));
  await p.click('.vpage h1 button:has-text("Add a horizontal vessel")'); await p.waitForTimeout(300);
  const nv = await p.evaluate(() => window.__calls.filter(c => c[0] === "apply" && c[1].op.SetVessels).map(c => c[1].op.SetVessels.list).pop());
  check("Add a horizontal vessel adds one with two heads and a shell", Array.isArray(nv) && nv.length === 2 && nv[1].vertical === false && nv[1].parts.length === 3, JSON.stringify(nv?.[1]?.parts?.map(x => x.kind)));
  await p.click('.side button[title="Report"]'); await p.waitForTimeout(400);
  check("the report has the vessel", ((await p.textContent(".page")) ?? "").includes("Vessel V-101"));
  // Saddles: the drum example's saddle stresses and drawing.
  await open("drum");
  await p.click('.side button[title="Vessels"]'); await p.waitForTimeout(300);
  const dt = (await p.textContent(".vpage")) ?? "";
  check("the drum shows its saddle stresses by Zick's method", dt.includes("Saddles") && dt.includes("saddle horn") && dt.includes("Tangential shear"));
  check("the saddle editor shows for a horizontal vessel", dt.includes("On two saddles") && dt.includes("Contact angle"));
  check("the drum is checked for full vacuum with its rings", dt.includes("External pressure (") && dt.includes("Stiffening rings"));
  check("the drum passes", ((await p.textContent(".vpage .ctabs")) ?? "").includes("PASS"));
  // Results go out of date after an edit even with Analyze automatically off (a hook was lost before 0.3.1).
  await open("lbend");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.side button[title="Vessels"]'); await p.waitForTimeout(200);
  await p.click('.vpage h1 button:has-text("Add a vertical vessel")');
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(60);
  check("an edit marks the results out of date (every edit hook runs)", ((await p.textContent(".page")) ?? "").includes("The model changed since this analysis"));

  // Switching views many times releases the 3D view's GPU context each time (it ran out before 0.3.7).
  await open("pump");
  for (let k = 0; k < 30; k++) { await p.click('.side button[title="Isometric"]'); await p.waitForTimeout(40); await p.click('.side button[title="Route"]'); await p.waitForTimeout(60); }
  check("the 3D view survives 30 view switches", !!(await p.$(".v3d canvas, canvas")));

  // Natural modes: the setting, and the Modes tab (the steam rack's fixture is analysed with modes).
  await open("steam");
  check("Analysis settings offer the natural modes", ((await p.textContent(".insp")) ?? "").includes("Natural modes to find"));
  // 0.8.9: Analyze › Analysis Settings opens the model's card even with the Inspector closed and
  // another page showing (it only cleared the selection before).
  { await p.click(".insp header .x").catch(() => {}); await p.waitForTimeout(100);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(200);
    const shut = !(await p.$(".insp"));
    await p.click('.tabs > button:text-is("Analyze")'); await p.waitForTimeout(100);
    await p.click('.ribbon button:has-text("Analysis Settings")'); await p.waitForTimeout(250);
    check("Analysis Settings opens the model's settings in the Inspector from a closed card on another page", shut && ((await p.textContent(".insp header b")) ?? "") === "Model" && ((await p.textContent(".insp")) ?? "").includes("Natural modes to find")); }
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
  await p.click('.rtabs button:text-is("Modes")'); await p.waitForTimeout(200);
  check("Results › Modes lists the steam rack's modes", (await p.$$(".rtable tbody tr")).length >= 5 && ((await p.textContent(".rtable thead")) ?? "").includes("Frequency"));
  // 0.8.4: the modes say which support state they are for.
  check("Results › Modes says the modes are for the installed state", ((await p.textContent(".mstate")) ?? "").includes("installed: every one-way rest and gapped support taken as touching"), await p.textContent(".mstate").catch(() => ""));
  await p.click('.rtable tbody tr:nth-child(1) button:text-is("Show")'); await p.waitForTimeout(400);
  check("Show draws mode 1 moving in the 3D view, with Stop", ((await p.textContent(".legend3d")) ?? "").includes("Mode 1") && !!(await p.$('.legend3d button:text-is("Stop")')));
  await p.click('.legend3d button:text-is("Stop")'); await p.waitForTimeout(200);
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
  await p.click('.rtabs button:text-is("Code stresses")'); await p.waitForTimeout(200);
  check("the steam rack has the response spectrum case OCC SPEC", (await p.$$('.ctabs button:has(b:text-is("OCC SPEC"))')).length === 1);
  check("the harmonic case is not judged pass or fail (its loads are amplitudes)", !(await p.$('.ctabs button:has(b:text-is("HARM")) .pass, .ctabs button:has(b:text-is("HARM")) .fail')));
  check("the steam rack has the harmonic case HARM", (await p.$$('.ctabs button:has(b:text-is("HARM"))')).length === 1);
  await p.click('.rtabs button:text-is("Summary")'); await p.waitForTimeout(200);
  check("the summary's equilibrium says it does not apply to OCC SPEC and HARM", ((await p.textContent('.rtable tr:has(b:text-is("HARM"))')) ?? "").includes("not applicable") && ((await p.textContent('.rtable tr:has(b:text-is("OCC SPEC"))')) ?? "").includes("not applicable"));
  await p.click('.rtabs button:text-is("Equilibrium")'); await p.waitForTimeout(200);
  check("equilibrium says it does not apply to the combined spectrum", ((await p.textContent(".rtable")) ?? "").includes("not applicable (combined)"));
  check("equilibrium says HARM's values are amplitudes", ((await p.textContent('.rtable tr:has(td:text-is("HARM"))')) ?? "").includes("not applicable (amplitudes)"));
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(200);
  check("Stop goes back to the load case", !((await p.textContent(".legend3d")) ?? "").includes("Mode 1"));
  await p.click('.side button[title="Report"]'); await p.waitForTimeout(300);
  { const rep = (await p.textContent(".preport")) ?? "";
    check("the report has the dynamics input, the modes and HARM's support loads", rep.includes("Dynamics: 10 natural modes") && rep.includes("harmonic load at node 60") && rep.includes("Natural modes") && /\d+\. Support loads/.test(rep) && rep.includes("HARM, amplitudes") && !(await p.$('.preport button:text-is("Show")'))); }
  check("the report says the modes' supports are as installed, friction left out", ((await p.textContent(".preport")) ?? "").includes("supports in the modes as installed (all touching), friction left out") && ((await p.textContent(".preport")) ?? "").includes("Support state: installed"));
  // 0.8.4: the support state of the modes: a setting, and what the results say for an operating case.
  await open("steam");
  check("Dynamics offers the support state of the modes, installed for the steam rack", (await p.$eval(".insp select.modalstate", e => e.value).catch(() => "")) === "0" && (await p.$$eval(".insp select.modalstate option", os => os.map(o => o.textContent))).includes("As operating case 1 left them"));
  await p.selectOption(".insp select.modalstate", "1"); await p.waitForTimeout(250);
  check("choosing operating case 1 for the modes sends it", (await lastOp())?.SetSettings?.s?.modal_state === 1, JSON.stringify((await lastOp())?.SetSettings?.s?.modal_state));
  check("… and the choice shows", (await p.$eval(".insp select.modalstate", e => e.value)) === "1");
  await p.evaluate(() => { window.__patchResults = r => { r.modal_case = "OPE1"; r.modal_open = 2; return r; }; });
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
  await p.click('.rtabs button:text-is("Modes")'); await p.waitForTimeout(200);
  check("Results › Modes says the modes are for OPE1's supports, with the open ones left out", ((await p.textContent(".mstate")) ?? "").includes("as OPE1 left them: 2 open ones add nothing"), await p.textContent(".mstate").catch(() => ""));
  await p.click('.rtabs button:text-is("Summary")'); await p.waitForTimeout(200);
  await p.click('.side button[title="Report"]'); await p.waitForTimeout(300);
  { const rep = (await p.textContent(".preport")) ?? ""; check("the report says the modes are for operating case 1's supports", rep.includes("supports in the modes as operating case 1 left them") && rep.includes("as OPE1 left them: 2 open ones add nothing")); }
  await p.evaluate(() => { window.__patchResults = null; });
  await p.click('.side button[title="Route"]'); await p.waitForTimeout(200);
  // The harmonic load's editor: shown for the steam rack, a node that does not exist is refused, removable.
  await open("steam");
  check("Dynamics shows the steam rack's harmonic load", !!(await p.$("#harm-node")) && (await p.inputValue("#harm-node")) === "60");
  await p.fill("#harm-node", "999"); await p.press("#harm-node", "Tab"); await p.waitForTimeout(150);
  check("a harmonic load at a missing node is refused", (await p.inputValue("#harm-node")) === "60");
  await p.click('button:text-is("Remove the harmonic load")'); await p.waitForTimeout(200);
  check("the harmonic load can be removed and added back", !(await p.$("#harm-node")) && !!(await p.$('button:text-is("Harmonic load")')));
  await p.click('button:text-is("Harmonic load")'); await p.waitForTimeout(200);
  check("adding a harmonic load opens its editor", !!(await p.$("#harm-node")));

  // 0.6.1: the workflow bar (no numbers), the title bar's facts, Messages and the solver log.
  await open("steam");
  { const steps = await p.$$eval(".flow button", els => els.map(e => e.textContent.trim()));
    check("the workflow bar has the steps in order, without numbers", JSON.stringify(steps) === JSON.stringify(["Route", "Pipes", "Supports", "Loads", "Analyze", "Results", "Isometric", "Report", "Vessels", "Instruments"]) && !steps.some(t => /[0-9]/.test(t)), JSON.stringify(steps)); }
  check("finished steps are marked done", (await p.$$(".flow button.done")).length >= 3);
  check("the title bar says what the file is", ((await p.textContent(".top .title .facts")) ?? "").includes(`B31.3 · SI · ${fix.models.steam.m.elements.length} elements`));
  await p.click('.flow button[title="Supports"]'); await p.waitForTimeout(150);
  check("a step opens its ribbon tab", (await p.textContent(".tabs > button.on")) === "Supports");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.flow button[title="Route"]'); await p.waitForTimeout(200);
  await p.click('.ptabs button:has-text("Messages")'); await p.waitForTimeout(150);
  check("Messages keeps the solve with its time", ((await p.textContent(".msgs")) ?? "").includes("Analyzed") && !!(await p.$(".msgs time")));
  await p.click('.ptabs button:has-text("Solver log")'); await p.waitForTimeout(150);
  check("the solver log has a line for the solve", ((await p.textContent(".slog")) ?? "").includes("equations"));
  await p.click('.ptabs button:has-text("Elements")'); await p.waitForTimeout(150);
  check("the Elements tab brings the table back", !!(await p.$(".egrid")));

  // 0.6.2: the model tree (counts, rows, filter, results tab) and the Inspector as a card over the view.
  await open("steam");
  { const t = (await p.textContent(".tree")) ?? "";
    check("the tree lists the model with counts", t.includes("Elements") && t.includes("Supports") && t.includes("Load cases") && t.includes("Settings")); }
  check("the supports are listed under their group", (await p.$$(".tree .ti.k")).length >= 9);
  await p.click('.tree .ti.k:has-text("LS-20")'); await p.waitForTimeout(150);
  check("a tree row selects its support and its card opens over the view", ((await p.textContent(".ipop .insp header")) ?? "").includes("Support") && !!(await p.$(".vwrap .ipop")));
  await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  check("Esc closes the card", !(await p.$(".ipop")));
  await p.click(".tree .troot"); await p.waitForTimeout(150);
  check("the model's name opens its settings card", ((await p.textContent(".ipop .insp")) ?? "").includes("Installed temperature"));
  await p.fill(".tree .tf input", "LS-20"); await p.waitForTimeout(150);
  check("the filter leaves only the rows that match", (await p.$$(".tree .ti.k")).length === 1);
  await p.fill(".tree .tf input", ""); await p.waitForTimeout(100);
  await p.click('.tree .ti:has-text("Load cases")'); await p.waitForTimeout(250);
  check("a group opens its dialog", !!(await p.$('.dlg .tbl.cases')));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.tree .ttabs button:has-text("Results")'); await p.waitForTimeout(150);
  { const t = (await p.textContent(".tree")) ?? "";
    check("the Results tab lists each case's worst ratio and the checks", t.includes("EXP1") && t.includes("Equilibrium") && t.includes("balanced")); }
  await p.click('.tree .ttabs button:has-text("Model")'); await p.waitForTimeout(100);

  // 0.6.3: the node, support and load tables, and Paste from Excel.
  await open("steam");
  await p.click('.ptabs button:has-text("Nodes")'); await p.waitForTimeout(150);
  { const rows = await p.$$eval(".ptable tbody tr", trs => trs.map(t => t.textContent));
    check("the Nodes tab lists every node with its position and what is there", rows.length === fix.models.steam.m.nodes.length && rows.some(r => r.includes("20") && r.includes("6000") && r.includes("LS-20")), rows.slice(0, 3).join(" | ")); }
  { const n50 = await p.$$eval(".ptable tbody tr", trs => trs.map(t => [...t.querySelectorAll("td")].map(td => td.textContent)).find(c => c[0] === "50"));
    check("a node at a bend shows the bend's corner, not a point on its arc", !!n50 && n50[1] === "24000" && n50[2] === "0", JSON.stringify(n50)); }
  await p.click('.ptabs button:has-text("Supports")'); await p.waitForTimeout(150);
  check("the Supports tab lists the nine supports", (await p.$$(".ptable tbody tr")).length === 9);
  await p.fill('.ptable tbody tr:nth-child(1) td:nth-child(1) input', "S-10A"); await p.press('.ptable tbody tr:nth-child(1) td:nth-child(1) input', "Tab"); await p.waitForTimeout(150);
  { const op = await lastOp(); check("a tag typed in the table is sent", op?.Set?.item?.Support?.tag === "S-10A", JSON.stringify(op)); }
  await p.click('.ptabs button:has-text("Loads")'); await p.waitForTimeout(150);
  check("the Loads tab says how to add one when there are none", ((await p.textContent(".pbody")) ?? "").includes("No point loads"));
  await p.click('.ptabs button:has-text("Elements")'); await p.waitForTimeout(150);
  await p.click('.etable header button:has-text("Paste from Excel")'); await p.waitForTimeout(200);
  await p.fill(".dlg textarea.paste", "DX\tDY\tDZ\n6000\t0\t0\n0 0 -3000\n"); await p.waitForTimeout(100);
  check("the paste dialog counts the rows it understood", ((await p.textContent(".dlg")) ?? "").includes("2 elements to add, 1 row left out"));
  await p.click('.dlg button:has-text("Add the elements")'); await p.waitForTimeout(250);
  { const op = await lastOp(); const adds = op?.Batch ?? [];
    check("pasted rows are added as elements from the last node, in metres", adds.length === 2 && adds[0].Add.item.Element.from === 70 && Math.abs(adds[0].Add.item.Element.d[0] - 6) < 1e-9 && adds[1].Add.item.Element.from === adds[0].Add.item.Element.to && Math.abs(adds[1].Add.item.Element.d[2] + 3) < 1e-9, JSON.stringify(op).slice(0, 300)); }

  // 0.6.4: the bar above the view: case, colour by, solid or centre line, views; the dark results view.
  await open("buried");
  check("the bar above the view has the case, colour by, draw and the views", !!(await p.$(".ctxbar .cbpick")) && !!(await p.$(".ctxbar .casepick")) && ((await p.textContent(".ctxbar")) ?? "").includes("Centre line") && !!(await p.$('.ctxbar button:text-is("Iso")')));
  await p.selectOption(".ctxbar .cbpick", "soil"); await p.waitForTimeout(250);
  { const t = (await p.textContent(".legend3d")) ?? "";
    check("colour by buried lists the soil and above ground", t.includes("Buried in Medium dense sand") && t.includes("Above ground"), t); }
  await p.selectOption(".ctxbar .cbpick", "size"); await p.waitForTimeout(250);
  check("colour by pipe size names the size", ((await p.textContent(".legend3d")) ?? "").includes('DN 200 Sch 40'));
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.selectOption(".ctxbar .cbpick", "ratio"); await p.waitForTimeout(250);
  check("results keep the theme's light ground (0.7.1: the view went dark by itself)", !(await p.$eval(".v3d", e => e.classList.contains("dark"))));
  await p.selectOption(".ctxbar .casepick", { label: "SUS" }); await p.waitForTimeout(250);
  check("the case picked above the view is the case shown", ((await p.textContent(".legend3d")) ?? "").includes("SUS"));
  await p.selectOption(".ctxbar .cbpick", "move"); await p.waitForTimeout(250);
  check("colour by movement gives the largest movement", ((await p.textContent(".legend3d")) ?? "").includes("Largest"));
  await p.click('.ctxbar button:text-is("Centre line")'); await p.waitForTimeout(200);
  check("centre line is chosen", await p.$eval('.ctxbar button:text-is("Centre line")', e => e.classList.contains("on")));
  await p.click('.ctxbar button:text-is("Solid")'); await p.waitForTimeout(150);
  await p.selectOption(".ctxbar .cbpick", "ratio"); await p.waitForTimeout(150);

  // 0.6.5: a node's card shows its results; Next Overstress; 0.6.6: the player.
  await open("steam");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.ptabs button:has-text("Nodes")'); await p.waitForTimeout(150);
  await p.click('.ptable tbody tr:has(td:text-is("50"))'); await p.waitForTimeout(200);
  { const t = (await p.textContent(".ipop .insp")) ?? "";
    check("a node's card shows its results in the case shown", t.includes("Results here") && t.includes("Movement X, Y, Z") && t.includes("Stress / allowable"), t.slice(0, 200)); }
  await p.click('.tabs > button:text-is("Results")'); await p.waitForTimeout(150);
  await p.click('.ribbon button[title="Select the next overstressed point, worst first"]'); await p.waitForTimeout(250);
  { const s1 = await p.evaluate(() => document.querySelector(".status")?.textContent ?? "");
    check("Next Overstress selects an overstressed node and says which", /Node \d+/.test(s1), s1); }
  check("the player sits over the results", !!(await p.$(".player3d")));
  await p.click('.player3d button.pp'); await p.waitForTimeout(200);
  check("Play plays the deformed shape", ((await p.textContent(".player3d")) ?? "").includes("❚❚"));
  await p.click('.player3d .seg button:text-is("2×")'); await p.waitForTimeout(100);
  check("the speed can be chosen", await p.$eval('.player3d .seg button:text-is("2×")', e => e.classList.contains("on")));
  await p.click('.player3d button[title="Back to the still shape"]'); await p.waitForTimeout(150);
  check("back to the still shape stops it", ((await p.textContent(".player3d")) ?? "").includes("▶"));
  await p.click('.player3d .seg button:text-is("1×")'); await p.waitForTimeout(100);

  // 0.6.6: graphs along the route, and the material curves.
  await open("steam");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.ptabs button:has-text("Graphs")'); await p.waitForTimeout(200);
  { const t = (await p.textContent(".graphs")) ?? "";
    check("the Graphs tab draws the stress ratio along the route with its worst", !!(await p.$(".gsvg polyline.ln")) && t.includes("Stress ratio along the route") && t.includes("worst"), t.slice(0, 160)); }
  { const ticks = await p.$$eval(".gsvg text.tk:not(.r)", els => els.map(e => e.textContent));
    check("the graph follows the route: the nodes in the order of the elements", JSON.stringify(ticks) === JSON.stringify(["10", "15", "20", "25", "30", "35", "40", "45", "50", "55", "60", "65", "70"]), JSON.stringify(ticks)); }
  await p.click('.graphs .seg button:text-is("Movement")'); await p.waitForTimeout(150);
  check("and the movement", ((await p.textContent(".graphs")) ?? "").includes("largest"));
  await p.click('.ptabs button:has-text("Elements")'); await p.waitForTimeout(100);
  await p.click('.tree .ti:has-text("Materials")'); await p.waitForTimeout(250);
  check("the Materials dialog draws E, α, S and the yield against temperature", (await p.$$(".dlg .mcurve")).length === 4);
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);

  // 0.6.7: the model checker, and the Dynamics buttons that were left planned.
  await open("steam");
  await p.click('.tabs > button:text-is("Analyze")'); await p.waitForTimeout(100);
  check("the Dynamics buttons are live (they said planned for 0.4)", !(await p.$('.ribbon button[title*="planned for 0.4"]')) && !!(await p.$('.ribbon button:has-text("Natural Frequencies"):not([disabled])')));
  await p.click('.ribbon button:has-text("Check Model")'); await p.waitForTimeout(250);
  check("Check Model on the steam rack has nothing to fix", ((await p.textContent(".dlg")) ?? "").match(/Nothing to report|0 to fix/) !== null, (await p.textContent(".dlg")) ?? "");
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);
  await open("relief");
  await p.click('.tabs > button:text-is("Analyze")'); await p.waitForTimeout(100);
  await p.click('.ribbon button:has-text("Check Model")'); await p.waitForTimeout(250);
  check("an open end with a relief valve is not called a free end", !((await p.textContent(".dlg")) ?? "").includes("free end"), (await p.textContent(".dlg")) ?? "");
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);

  // 0.6.8: output: the chosen cases and reports as one spreadsheet file.
  await open("steam");
  await p.keyboard.press("F5"); await p.waitForTimeout(400);
  await p.click('.tabs > button:text-is("Results")'); await p.waitForTimeout(150);
  await p.click('.ribbon button[title^="Chosen cases and reports"]'); await p.waitForTimeout(250);
  check("the output dialog lists the cases and the reports", (await p.$$(".dlg .outgrid input[type=checkbox]")).length >= 13 + 4);
  await p.click('.dlg button:has-text("None")'); await p.waitForTimeout(80);
  await p.click('.dlg .outgrid label:has-text("EXP1") input'); await p.waitForTimeout(80);
  await p.click('.dlg button:has-text("Save as a spreadsheet")'); await p.waitForTimeout(250);
  { const data = await p.evaluate(() => window.__calls.filter(c => c[0] === "save_file").map(c => c[1]).pop());
    const csv = data?.data ?? "";
    check("the file has the chosen case's stresses and support loads, with units", (data?.name ?? "").endsWith(".csv") && csv.includes("Code stresses") && csv.includes("Stress (MPa)") && csv.includes("EXP1") && !csv.includes("SUS,") && csv.includes("Support loads") && csv.includes("LS-20"), csv.slice(0, 300));
    check("… its numbers as a spreadsheet reads them (a plain minus sign)", !csv.includes("−") && /,-\d/.test(csv), (csv.match(/.{0,20}−.{0,10}/) ?? [""])[0]); }
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);

  // Found in the real app (0.6.8): an empty model's 3D view was black.
  await open("blank"); await p.waitForTimeout(300);
  { const px = await p.evaluate(() => { const c = document.querySelector(".v3d canvas"); if (!c) return null; const t = document.createElement("canvas"); t.width = c.width; t.height = c.height; const x = t.getContext("2d"); x.drawImage(c, 0, 0); return Array.from(x.getImageData(5, 5, 1, 1).data); });
    check("an empty model's 3D view has the light ground", !!px && px[0] > 200 && px[1] > 200 && px[2] > 200, JSON.stringify(px)); }

  // 0.7.0: the window's help card, from the ? beside the tree's tabs.
  await open("steam");
  await p.click(".tree .ttabs .help"); await p.waitForTimeout(200);
  check("the ? beside the tree explains the window", ((await p.textContent("body")) ?? "").includes("workflow bar: Route, Pipes, Supports"));
  await p.keyboard.press("Escape"); await p.waitForTimeout(100);

  // 0.7.1: the view follows the theme only; the message names what fails; it goes with its model;
  // Fit keeps the model clear of the card; the view survives a graphics card reset.
  { const corner = () => p.evaluate(() => { const c = document.querySelector(".v3d canvas"); if (!c) return null; const t = document.createElement("canvas"); t.width = c.width; t.height = c.height; const x = t.getContext("2d"); x.drawImage(c, 0, 0); return Array.from(x.getImageData(5, 5, 1, 1).data); });
    await open("steam"); await p.keyboard.press("F5"); await p.waitForTimeout(500);
    const px = await corner();
    check("an analysed model is drawn on the light ground", !!px && px[0] > 230 && px[1] > 230 && px[2] > 230, JSON.stringify(px));
    const t = (await p.textContent("#toast")) ?? "";
    check("the analysis message tells equipment checks apart from code stresses", t.includes("every code stress passes; 7 equipment checks fail"), t);
    await open("power"); await p.waitForTimeout(200);
    check("the message goes when another model opens", !((await p.$("#toast")) && ((await p.textContent("#toast")) ?? "").includes("equipment checks")));
    await p.click('.ctxbar button:text-is("Fit")'); await p.waitForTimeout(200);
    const clear = await p.evaluate(() => { const card = document.querySelector(".ipop > *")?.getBoundingClientRect(); const ls = [...document.querySelectorAll(".v3d .nlabel")].filter(e => e.style.display !== "none").map(e => e.getBoundingClientRect()); return { cardL: card?.left ?? 1e9, maxR: Math.max(...ls.map(r => r.left)), n: ls.length }; });
    check("Fit keeps every node clear of the Inspector card", clear.n > 0 && clear.maxR < clear.cardL, JSON.stringify(clear));
    await p.evaluate(() => { const c = document.querySelector(".v3d canvas"); const gl = c.getContext("webgl2") || c.getContext("webgl"); window.__lose = gl.getExtension("WEBGL_lose_context"); window.__lose.loseContext(); });
    await p.waitForTimeout(300);
    await p.evaluate(() => window.__lose.restoreContext()); await p.waitForTimeout(500);
    const px2 = await corner();
    check("the view is drawn again after the graphics card comes back", !!px2 && px2[0] > 230, JSON.stringify(px2));
    await p.evaluate(() => { const c = document.querySelector(".v3d canvas"); window.__old = c; (c.getContext("webgl2") || c.getContext("webgl")).getExtension("WEBGL_lose_context").loseContext(); });
    await p.waitForTimeout(3600);
    const fresh = await p.evaluate(() => { const c = document.querySelector(".v3d canvas"); return !!c && c !== window.__old && !(c.getContext("webgl2") || c.getContext("webgl")).isContextLost(); });
    check("a view whose graphics never come back is made again", fresh);
    check("the view made again shows the model", ((await p.$$(".v3d .nlabel")).length) > 0); }

  // 0.7.2: an edit builds the 3D scene once; a change of colour makes no tube again.
  { const st = () => p.$eval(".v3d", e => ({ b: +(e.dataset.builds ?? 0), m: +(e.dataset.made ?? -1) }));
    await open("steam"); await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.status .vsc button[title="Model"]'); await p.waitForTimeout(150);
    const s0 = await st();
    await p.selectOption(".ctxbar .cbpick", "size"); await p.waitForTimeout(200);
    const s1 = await st();
    check("a change of colour builds once and makes no tube again", s1.b === s0.b + 1 && s1.m === 0, JSON.stringify([s0, s1]));
    const cell = await p.$('.egrid tbody tr:first-child td:nth-child(4) input');
    await cell.fill("6100"); await cell.press("Tab"); await p.waitForTimeout(150);
    const s2 = await st();
    check("an edit builds the scene once (it built it twice: the model, then its results going out of date)", s2.b === s1.b + 1, JSON.stringify([s1, s2]));
    await p.selectOption(".ctxbar .cbpick", "ratio"); await p.waitForTimeout(400); }

  // 0.7.3: the look: outlines round the solids, a shaded ground, the view cube.
  { await open("compressor"); await p.waitForTimeout(400);
    check("every solid is outlined", +(await p.$eval(".v3d", e => e.dataset.outlined ?? "0")) > 3);
    const px = await p.evaluate(() => { const c = document.querySelector(".v3d canvas"); const t = document.createElement("canvas"); t.width = c.width; t.height = c.height; const x = t.getContext("2d"); x.drawImage(c, 0, 0); return [Array.from(x.getImageData(3, 3, 1, 1).data), Array.from(x.getImageData(3, c.height - 3, 1, 1).data)]; });
    check("the ground shades from white at the top to a little darker at the bottom", px[0][0] > 245 && px[1][0] < px[0][0] - 10, JSON.stringify(px));
    const faces = async () => p.$$eval(".v3d .cube g", gs => gs.filter(g => g.style.display !== "none").map(g => g.dataset.face).sort().join(","));
    check("the view cube shows three faces from the iso view", (await faces()).split(",").length === 3, await faces());
    await p.click('.v3d .cube g[data-face="Top"]'); await p.waitForTimeout(250);
    check("a click on the cube's top looks straight down", (await faces()) === "Top", await faces());
    await p.click('.ctxbar button:text-is("Iso")'); await p.waitForTimeout(200);
    await p.click('.v3d .cube g[data-face="Front"]'); await p.waitForTimeout(250);
    check("a click on its front looks from the front", (await faces()) === "Front", await faces());
    await p.click('.ctxbar button:text-is("Iso")'); await p.waitForTimeout(200); }

  // 0.7.4: fittings drawn as they look: the header example has one of each.
  { await open("header"); await p.waitForTimeout(400);
    const parts = JSON.parse(await p.$eval(".v3d", e => e.dataset.parts ?? "{}"));
    check("the header shows a welding tee, a reinforced branch, a reducer, a flanged joint and a valve", parts["tee-welding"] === 1 && parts["tee-reinforced"] === 1 && parts.reducer === 1 && parts.flange === 1 && parts.valve === 1, JSON.stringify(parts));
    await open("bellows"); await p.waitForTimeout(400);
    check("the expansion joint is drawn", JSON.parse(await p.$eval(".v3d", e => e.dataset.parts ?? "{}")).bellows === 1);
    await p.click('.ctxbar button:text-is("Centre line")'); await p.waitForTimeout(250);
    check("the centre line view draws no fittings", Object.keys(JSON.parse(await p.$eval(".v3d", e => e.dataset.parts ?? "{}"))).filter(k => !k.startsWith("support-") && k !== "nozzle").length === 0, await p.$eval(".v3d", e => e.dataset.parts));
    await p.click('.ctxbar button:text-is("Solid")'); await p.waitForTimeout(150); }

  // 0.7.5: every kind of support is drawn as built, on horizontal and vertical pipe.
  { await open("pump"); await p.waitForTimeout(300);
    const list = [[60, { kind: "rest" }], [60, { kind: "guide" }], [60, { kind: "linestop" }], [85, { kind: "restraint", dir: [1, 0, 0] }], [85, { kind: "restraint", dir: [0, 0, 1] }],
      [110, { kind: "spring", dir: [0, 1, 0], k: 1e6 }], [110, { kind: "spring", dir: [1, 0, 0], k: 1e6 }], [70, { kind: "hanger", k: 0, cold: 0 }], [100, { kind: "constant", load: 1000 }], [120, { kind: "rotspring", dir: [1, 0, 0], k: 1e6 }],
      [40, { kind: "rest" }], [40, { kind: "guide" }], [30, { kind: "anchor" }], [40, { kind: "hanger", k: 0, cold: 0 }], [120, { kind: "anchor" }]];
    await p.evaluate(l => { window.__cur = JSON.parse(JSON.stringify(window.__cur)); window.__cur.m.supports = l.map(([node, kind], i) => ({ id: 500 + i, node, kind, tag: "", one_way: false, gap: 0, mu: 0, disp: [[0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0], [0, 0, 0, 0, 0, 0]] })); }, list);
    const cell = await p.$('.egrid tbody tr:first-child td:nth-child(5) input'); await cell.fill("0.61"); await cell.press("Tab"); await p.waitForTimeout(400);
    const parts = JSON.parse(await p.$eval(".v3d", e => e.dataset.parts ?? "{}"));
    const n = Object.entries(parts).filter(([k]) => k.startsWith("support-")).reduce((a, [, v]) => a + v, 0);
    check("every kind of support is drawn (rests, guides, stops, restraints, springs, hangers, constant, anchors; level and upright)", n === list.length && ["rest", "guide", "linestop", "restraint", "spring", "hanger", "constant", "rotspring", "anchor"].every(k => parts[`support-${k}`] > 0), JSON.stringify(parts));
    check("the pump's nozzle is drawn flanged to its equipment", parts.nozzle === 1); }

  // 0.7.6: load combinations: the steam example's SUS+WIN, a new one from the dialog, its rule and
  // factors, and a combination's results.
  { await open("steam"); await p.waitForTimeout(300);
    await p.click('.tabs > button:text-is("Loads")');
    await p.click('.ribbon button[title="Load Cases"]'); await p.waitForTimeout(300);
    const t = (await p.textContent(".dlg .tbl.cases")) ?? "";
    check("the steam example has the combination SUS+WIN, scalar of SUS and OCC WIN", t.includes("Scalar of SUS, OCC WIN") && (await p.$$(".dlg tr.combo")).length === 1, t.slice(-300));
    await p.click('.dlg button:has-text("Add a combination")'); await p.waitForTimeout(300);
    const op = await lastOp(); const nc = op?.SetCases?.cases?.at(-1);
    check("Add a combination adds one, made of cases above it", nc?.recipe?.kind === "combo" && nc.recipe.parts.length >= 1 && op.SetCases.cases.slice(0, -1).some(c => c.id === nc.recipe.parts[0].case), JSON.stringify(nc));
    const rows = await p.$$(".dlg tr.combo");
    check("the new combination has its own row with a rule and its cases", rows.length === 2 && !!(await rows[1].$("select.rule")) && (await rows[1].$$(".part")).length >= 1);
    await (await rows[1].$("select.rule")).selectOption("srss"); await p.waitForTimeout(250);
    check("the rule is sent", (await lastOp())?.SetCases?.cases?.at(-1)?.recipe?.rule === "srss");
    { const f = await (await p.$$(".dlg tr.combo"))[1].$("input.fac"); await f.fill("1.5"); await f.press("Tab"); await p.waitForTimeout(250); }
    check("a factor is sent", (await lastOp())?.SetCases?.cases?.at(-1)?.recipe?.parts?.[0]?.factor === 1.5);
    await (await (await p.$$(".dlg tr.combo"))[1].$('button:has-text("+ case")')).click(); await p.waitForTimeout(250);
    check("+ case adds a case to it", ((await lastOp())?.SetCases?.cases?.at(-1)?.recipe?.parts?.length ?? 0) >= 2);
    const names = await p.$$eval(".dlg .tbl.cases tbody tr td:first-child input", els => els.map(e => e.value));
    const opts = await (await p.$$(".dlg tr.combo"))[1].$$eval(".part select option", os => os.map(o => o.textContent));
    check("a combination offers only the cases above it", !opts.includes(names.at(-1)) && opts.includes("SUS"), JSON.stringify(opts));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    check("Escape closes the dialog after an edit drew its table again (the focus was lost)", !(await p.$(".dlg")));
    await open("steam"); await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    const body = (await p.textContent("body")) ?? "";
    check("the combination's results are listed, its equilibrium not applicable", body.includes("SUS+WIN") && body.includes("not applicable")); }

  // 0.7.7: design support loads: the tab, each value with its case, the report and the spreadsheet.
  { await open("steam"); await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    await p.click('.rtabs button:text-is("Design loads")'); await p.waitForTimeout(300);
    const rows = await p.$$(".tbl.design tbody tr");
    const t = (await p.textContent(".tbl.design")) ?? "";
    check("Design loads lists each support twice (largest, smallest)", rows.length === 2 * fix.results.steam.design.length && t.includes("largest") && t.includes("smallest"), String(rows.length));
    check("each design value shows the case it comes from", t.includes("SUS+WIN") && t.includes("OPE1+SEIS"), t.slice(0, 200));
    check("the design loads leave out the ranges", !(await p.$$eval(".tbl.design small.dcase", els => els.some(e => /^(EXP|OCC )/.test(e.textContent)))));
    check("no case tabs over the design loads (they cover every load case)", !(await p.$(".ctabs")));
    await p.click('.ribbon button:has-text("Output")'); await p.waitForTimeout(250);
    await p.click('.dlg button:has-text("None")'); await p.waitForTimeout(80);
    await p.click('.dlg .outgrid label:has-text("SUS") input'); await p.waitForTimeout(80);
    await p.click('.dlg .outgrid label:has-text("Design support loads") input'); await p.waitForTimeout(80);
    await p.click('.dlg button:has-text("Save as a spreadsheet")'); await p.waitForTimeout(250);
    { const csv = (await p.evaluate(() => window.__calls.filter(c => c[0] === "save_file").map(c => c[1]).pop()))?.data ?? "";
      check("the spreadsheet has the design support loads with their cases", csv.includes("Design support loads") && csv.includes("Resultant force") && csv.includes("SUS+WIN"), csv.slice(-300)); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click('.side button[title="Report"]').catch(() => {}); await p.waitForTimeout(400);
    check("the report has the design support loads", ((await p.textContent("body")) ?? "").includes("Design support loads"));
    await p.click('.side button[title="Route"]').catch(() => {}); await p.waitForTimeout(200); }

  // 0.8.6: the support schedule (loads on the steel, governing cases as whole cases), the equipment
  // report, and the Excel workbook from the shell.
  { await open("steam"); await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    await p.click('.rtabs button:text-is("Support schedule")'); await p.waitForTimeout(300);
    const sch = fix.results.steam.schedule, rs = fix.results.steam;
    check("0.8.6: the support schedule has a heading row for each support, with its tag, node, kind and coordinates", (await p.$$(".tbl.schedule tr.shead")).length === sch.length && ((await p.textContent(".tbl.schedule tr.shead")) ?? "").includes(`node ${sch[0].node}`) && ((await p.textContent(".tbl.schedule tr.shead")) ?? "").includes(sch[0].kind), String((await p.$$(".tbl.schedule tr.shead")).length));
    check("… a governing row for each governing case the engine found", (await p.$$(".tbl.schedule tr.gov")).length === sch.reduce((n, x) => n + x.governs.length, 0));
    check("… no case tabs over it (it covers every load case)", !(await p.$(".ctabs")));
    // A rest's load down: on the steel FY is negative, the support's load on the pipe reversed, and
    // every component is from that one case.
    { const x = sch.find(x => x.governs.some(g => g.what === "down")), g = x.governs.find(g => g.what === "down");
      const reac = rs.cases.find(c => c.id === g.load.case).reactions.find(y => y.support === x.support);
      const cells = await p.$$eval(`.tbl.schedule tr.shead[data-support="${x.support}"] ~ tr.gov[data-what="down"]`, rows => [...rows[0].querySelectorAll("td")].map(td => td.textContent));
      const cname = rs.cases.find(c => c.id === g.load.case).name;
      check("… the largest load down is one whole case, its reaction with the sign reversed (FY negative on the steel)", cells[0] === "Largest load down" && cells[1] === cname && g.load.f[1] < 0 && cells[4].startsWith("−") && reac.f.every((f, k) => Math.abs(f + g.load.f[k]) < 1e-9), JSON.stringify(cells)); }
    await p.click(".ibtns input.schevery"); await p.waitForTimeout(200);
    check("… Every case lists the load on the steel in every design case", (await p.$$(".tbl.schedule tr.lo")).length === sch.reduce((n, x) => n + x.loads.length, 0) && sch[0].loads.length === rs.schedule_cases.length);
    // The equipment report: the turbine over every case that checks it, the governing case marked.
    await p.click('.rtabs button:text-is("Equipment report")'); await p.waitForTimeout(300);
    { const q = rs.machines.find(m => m.name === "T-301"), gname = rs.cases.find(c => c.id === q.governs).name;
      const t = (await p.textContent('.machine[data-name="T-301"]')) ?? "";
      check("0.8.6: the equipment report gives the turbine's governing case and ratio", t.includes(`Governing case: ${gname}`) && t.includes("Machine axes") && t.includes("Allowables: Your inputs"), t.slice(0, 300));
      const noz = await p.$$('.machine[data-name="T-301"] .mach tr.shead[data-nozzle]');
      check("… each nozzle with its node, coordinates and axis, case by case", noz.length === q.nozzles.length && ((await noz[0].textContent()) ?? "").includes("nozzle axis") && (await p.$$('.machine[data-name="T-301"] .mach tbody tr[data-case]')).length >= q.cases.length * q.nozzles.length);
      check("… the governing cases marked, the combined loads at the reference, and the governing case's checks", (await p.$$('.machine[data-name="T-301"] .mach tr.gov')).length >= 1 && t.includes("All nozzles resolved at") && ((await p.textContent('.machine[data-name="T-301"] .mchecks')) ?? "").includes("3F + 1M ≤ 500·De")); }
    // The report's sections.
    await p.click('.side button[title="Report"]').catch(() => {}); await p.waitForTimeout(400);
    { const hs = await p.$$eval(".rsheet .preport h3", els => els.map(e => e.textContent));
      check("0.8.6: the report has the support schedule and the equipment report", hs.some(h => /^\d+\. Support schedule$/.test(h)) && hs.some(h => /^\d+\. Rotating equipment$/.test(h)) && !!(await p.$(".rsheet .tbl.schedule tr.gov")) && !!(await p.$(".rsheet .machine")), JSON.stringify(hs)); }
    // Output: the schedule and the equipment checks in the CSV, and the workbook from the shell.
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    await p.click('.ribbon button:has-text("Output")'); await p.waitForTimeout(250);
    await p.click('.dlg button:has-text("None")'); await p.waitForTimeout(80);
    await p.click('.dlg .outgrid label:has-text("OPE1") input'); await p.waitForTimeout(80);
    await p.click('.dlg .outgrid label:has-text("Support schedule") input'); await p.waitForTimeout(80);
    await p.click('.dlg .outgrid label:has-text("Equipment checks") input'); await p.waitForTimeout(80);
    await p.click('.dlg button:has-text("Save as a spreadsheet")'); await p.waitForTimeout(250);
    { const csv = (await p.evaluate(() => window.__calls.filter(c => c[0] === "save_file").map(c => c[1]).pop()))?.data ?? "";
      check("… the CSV has the support schedule's governing cases and the equipment checks", csv.includes("Support schedule (the loads on the steel") && csv.includes("Governs: largest load down") && csv.includes("Equipment checks (") && csv.includes("T-301") && csv.includes("governs"), csv.slice(0, 300)); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click('.ribbon button:has-text("Output")'); await p.waitForTimeout(250);
    const strip = ((await p.textContent(".status .astate")) ?? "").trim();
    await p.click('.dlg button:has-text("None")'); await p.waitForTimeout(80);
    await p.click('.dlg .outgrid label:has-text("OPE1") input'); await p.waitForTimeout(80);
    await p.click('.dlg .outgrid label:has-text("Support schedule") input'); await p.waitForTimeout(80);
    await p.click('.dlg button.xlsx'); await p.waitForTimeout(300);
    { const ask = await p.evaluate(() => window.__calls.filter(c => c[0] === "export_xlsx").map(c => c[1]).pop());
      const saved = await p.evaluate(() => window.__calls.filter(c => c[0] === "save_file").map(c => c[1]).pop());
      const ope1 = rs.cases.find(c => c.name === "OPE1").id;
      check("0.8.6: the workbook is asked of the shell with the status shown, the draft reasons, the cases and the reports chosen", !!ask && ask.info.status === strip && Array.isArray(ask.info.why) && JSON.stringify(ask.info.cases) === JSON.stringify([ope1]) && ask.info.sheets.includes("schedule") && ask.info.sheets.includes("stress"), JSON.stringify(ask) + " | " + strip);
      check("… and saved as an .xlsx file with the save dialog", saved?.name?.endsWith("results.xlsx") && saved.data.startsWith("data:application/vnd.openxmlformats-officedocument.spreadsheetml.sheet;base64,"), JSON.stringify(saved)?.slice(0, 200)); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click('.side button[title="Route"]').catch(() => {}); await p.waitForTimeout(200); }

  // 0.7.8: the sustained case with the hot supports: the option, the vent stack's SUS-OPE1, the
  // supports column in Load Cases, and the results.
  { await open("pump"); await p.waitForTimeout(200);
    await p.click('.tabs > button:text-is("Loads")'); await p.waitForTimeout(100);
    await p.click(".ribbon input.susope"); await p.waitForTimeout(250);
    check("the ribbon's 'Sustained, hot supports' turns the option on", (await lastOp())?.SetSettings?.s?.sus_ope === true, JSON.stringify((await lastOp())?.SetSettings?.s?.sus_ope));
    await open("relief"); await p.waitForTimeout(300);
    await p.click('.tabs > button:text-is("Loads")'); await p.waitForTimeout(100);
    check("the option shows on for the vent stack", await p.$eval(".ribbon input.susope", e => e.checked));
    await p.click('.ribbon button[title="Load Cases"]'); await p.waitForTimeout(300);
    const t = (await p.textContent(".dlg .tbl.cases")) ?? "";
    check("the vent stack has SUS-OPE1, solved with the supports as OPE1 left them", t.includes("supports as OPE1 left them"), t.slice(0, 300));
    const sel = await p.$$eval(".dlg .tbl.cases select.states", els => els.map(e => e.options[e.selectedIndex].text));
    check("each sum case has its supports: its own, or as a case above it", sel.includes("As OPE1") && sel[0] === "Own supports", JSON.stringify(sel));
    { const opts = await p.$$eval(".dlg .tbl.cases select.states", els => els.map(e => [...e.options].map(o => o.text))); check("only sum cases above it are offered", opts[0].length === 1 && !opts.flat().some(o => /EXP|OCC/.test(o)), JSON.stringify(opts)); }
    const ss = await p.$$(".dlg .tbl.cases select.states");
    await ss[1].selectOption({ label: "As OPE1" }); await p.waitForTimeout(250);
    { const cs = (await lastOp())?.SetCases?.cases ?? []; check("choosing the supports sends them", cs[1]?.states === cs[0]?.id && cs[0]?.name === "OPE1", JSON.stringify(cs.slice(0, 2))); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await open("relief"); await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    await p.click('.rtabs button:text-is("Summary")'); await p.waitForTimeout(200);
    const body = (await p.textContent(".rtable")) ?? "";
    check("SUS-OPE1 is checked against Sh in the results", body.includes("SUS-OPE1") && /SUS-OPE1Sustained/.test(body.replace(/\s+/g, "")), body.slice(0, 300));
    await p.click('.rtabs button:text-is("Support loads")'); await p.waitForTimeout(200);
    await p.click('.ctabs button:has-text("SUS-OPE1")'); await p.waitForTimeout(200);
    check("SUS-OPE1's support loads show the rest lifted off", ((await p.textContent(".rtable")) ?? "").includes("lifted off"));
    await p.click('.side button[title="Route"]').catch(() => {}); await p.waitForTimeout(200); }

  // 0.7.9: the Instruments workspace and its first module, thermowells.
  { await open("steam"); await p.waitForTimeout(300);
    check("the 3D view draws the thermowell on the pipe at its node", JSON.parse(await p.$eval(".v3d", e => e.dataset.parts ?? "{}")).thermowell === 1);
    check("the tree counts the instruments", ((await p.textContent(".tree")) ?? "").includes("Instruments"));
    await p.click('.side button[title="Instruments"]'); await p.waitForTimeout(400);
    check("Instruments opens with its modules, the planned ones shown but not usable", !!(await p.$('.modtabs button:has-text("Thermowells")')) && (await p.$$(".modtabs button[disabled]")).length === 4);
    const t = (await p.textContent(".ipage")) ?? "";
    { const r = await p.$$eval(".twres tr", trs => trs.map(t => [...t.children].map(c => c.textContent))); const fr = r.find(x => x[0] === "Frequency ratio f_s / f_n");
      check("the steam line's TW-301 is at node 40, checked: f_s/f_n 0.3 by the rules, PASS", t.includes("TW-301") && t.includes("node 40") && fr?.[1] === "0.3" && /below 0\.4/.test(fr?.[2] ?? "") && t.includes("PASS"), JSON.stringify(fr)); }
    check("the well is drawn from the side, with the flow", !!(await p.$("svg.twdraw polygon")));
    check("linked, it takes the line's pressure and fluid density", t.includes("Pressure and fluid density from the line at node 40"));
    // 0.8.2: a linked well is checked in every operating case, for each element at its node.
    { const fc = fix.thermowells?.steam?.[0]?.cases ?? [], rows = await p.$$eval(".twcases tbody tr", trs => trs.map(t => t.textContent ?? ""));
      check("a linked well lists its check in every operating case and element at its node, the governing one marked", fc.length >= 2 && rows.length === fc.length && rows.filter(r => r.includes("governs")).length === 1 && ((await p.textContent(".twgov")) ?? "").includes(`Case ${fix.thermowells.steam[0].case} on element`), JSON.stringify(rows)); }
    await open("pump"); await p.waitForTimeout(200);
    await p.click('.side button[title="Instruments"]'); await p.waitForTimeout(300);
    await p.click('.ipage .emptypage button:has-text("Add a thermowell")'); await p.waitForTimeout(300);
    { const l = (await lastOp())?.SetThermowells?.list ?? []; check("Add a thermowell adds a tapered well welded in, on the full check", l.length === 1 && l[0].shape === "tapered" && l[0].mount === "welded" && l[0].st_auto === true && l[0].rule === "ptc" && l[0].tip_t === 0.0064 && l[0].rho_s === 2700, JSON.stringify(l[0])); }
    await p.waitForTimeout(200);
    { const f = await p.$('.ipage .iprow:has(label:text-is("Velocity")) input'); await f.fill("35"); await f.press("Tab"); await p.waitForTimeout(250); }
    check("the velocity is sent in SI", Math.abs(((await lastOp())?.SetThermowells?.list?.[0]?.velocity ?? 0) - 35) < 1e-9);
    await p.selectOption(".ipage select.twnode", "60"); await p.waitForTimeout(250);
    check("a well can be put at a node", (await lastOp())?.SetThermowells?.list?.[0]?.node === 60);
    await p.selectOption(".ipage select.twshape", "stepped"); await p.waitForTimeout(250);
    check("a stepped well asks for its step", !!(await p.$('.ipage .iprow:has(label:text-is("Step from the root"))')));
    await open("steam"); await p.waitForTimeout(300);
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(500);
    check("the report has the thermowells", ((await p.textContent("body")) ?? "").includes("Wake frequency and stress check using the equations of ASME PTC 19.3 TW"));
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(200); }

  // 0.7.10: up to nine operating cases: the boiler line's four, adding one, the cases they make.
  { await open("pump"); await p.waitForTimeout(200);
    await p.click('.tabs > button:text-is("Loads")'); await p.waitForTimeout(100);
    await p.click('.ribbon button[title="Line Conditions"]'); await p.waitForTimeout(300);
    check("a model shows three operating cases to start", (await p.$$(".dlg .ptbl.conds tbody tr")).length === 3 + 1);
    await p.click(".dlg button.addope"); await p.waitForTimeout(250);
    check("Add an operating case shows a fourth", (await lastOp())?.SetSettings?.s?.n_ope === 4 && (await p.$$(".dlg .ptbl.conds tbody tr")).length === 4 + 1, String((await lastOp())?.SetSettings?.s?.n_ope));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await open("power"); await p.waitForTimeout(300);
    await p.click('.tabs > button:text-is("Loads")'); await p.waitForTimeout(100);
    await p.click('.ribbon button[title="Line Conditions"]'); await p.waitForTimeout(300);
    const rows = await p.$$eval(".dlg .ptbl.conds tbody tr", trs => trs.map(t => [t.querySelector("td")?.textContent, t.querySelector("input")?.value]));
    check("the boiler line's four cases are shown, case 4 at 100 °C", rows.length === 5 && rows[3][0] === "Case 4" && rows[3][1] === "100", JSON.stringify(rows));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.click('.ribbon button[title="Load Cases"]'); await p.waitForTimeout(300);
    const names = await p.$$eval(".dlg .tbl.cases tbody tr td:first-child input", els => els.map(e => e.value));
    // 0.7.25: every pair of operating cases (it was the hottest to the coldest alone).
    check("four cases make OPE1–4, EXP1–4 and the range between every pair", ["OPE4", "EXP4", "EXP1–2", "EXP1–3", "EXP1–4", "EXP2–3", "EXP2–4", "EXP3–4"].every(n => names.includes(n)), JSON.stringify(names));
    const popts = await p.$$eval(".dlg .tbl.cases tbody tr:first-child td:nth-child(7) select option", os => os.map(o => [o.value, o.textContent]));
    check("a case's pressure is one of the four, or the hydrotest", popts.map(o => o[0]).join(",") === "0,1,2,3,4,10" && popts.at(-1)[1] === "Hydrotest", JSON.stringify(popts));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(400);
    check("the report lists T1–T4 and P1–P4", await p.evaluate(() => [...document.querySelectorAll("th")].some(t => t.textContent === "T4") && [...document.querySelectorAll("th")].some(t => t.textContent === "P4")));
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(200); }

  // 0.7.11: spring hangers sized over every operating case: the tank's hanger in both its cases.
  { await open("tank"); await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    await p.click('.rtabs button:text-is("Hangers")'); await p.waitForTimeout(300);
    const cells = await p.$$eval(".tbl.hangers td.bycase span", els => els.map(e => [e.textContent, e.classList.contains("gov")]));
    const h = fix.results.tank.hangers[0];
    check("the tank's hanger shows its travel and load in both cases", cells.length === 2 && cells[0][0].startsWith("OPE1:") && cells[1][0].startsWith("OPE2:"), JSON.stringify(cells));
    check("the case that governs the variation is marked (case 2, the settlement)", h.governs === 2 && cells[1][1] === true && cells[0][1] === false, JSON.stringify([h.governs, cells]));
    check("each case's load is the cold load less k times its travel", h.cases.every(c => Math.abs(c.load - (h.cold - h.k * c.travel)) < 1e-6 * h.cold));
    await p.click('.side button[title="Route"]').catch(() => {}); await p.waitForTimeout(200); }

  // 0.7.12: metric sizes in the Pipes dialog.
  { await open("pump"); await p.waitForTimeout(200);
    await p.click('.tabs > button:text-is("Properties")'); await p.waitForTimeout(100);
    await p.click('.ribbon button[title="Pipes"]'); await p.waitForTimeout(300);
    const groups = await p.$$eval(".dlg select.psize optgroup", gs => gs.map(g => [g.label, g.children.length]));
    check("the size list has the inch sizes and the 21 metric ones", JSON.stringify(groups) === JSON.stringify([["Inch (NPS)", 21], ["Metric (DN)", 21]]), JSON.stringify(groups));
    await p.selectOption(".dlg select.psize", "DN65"); await p.waitForTimeout(250);
    { const q = (await lastOp())?.Set?.item?.Pipe; check("DN 65 is 76.1 mm with its inch size's Sch 40 wall", q?.nps === "DN65" && Math.abs(q.od - 0.0761) < 1e-12 && q.sched === "40" && Math.abs(q.wall - 0.203 * 0.0254) < 1e-12 && q.name === "DN 65 Sch 40", JSON.stringify(q)); }
    await p.waitForTimeout(150);
    check("a metric size offers your own wall with its schedules", (await p.$$eval(".dlg select.psched option", os => os.map(o => o.textContent))).some(t => t === "Own wall"));
    await p.selectOption(".dlg select.psched", ""); await p.waitForTimeout(250);
    { const q = (await lastOp())?.Set?.item?.Pipe; check("own wall keeps DN 65", q?.nps === "DN65" && q.sched === "" && q.name.startsWith("DN 65 × "), JSON.stringify(q)); }
    await p.waitForTimeout(150);
    { const f = await p.$('.dlg .iprow:has(label:text-is("Nominal wall")) input'); await f.fill("6.3"); await f.press("Tab"); await p.waitForTimeout(250); }
    { const q = (await lastOp())?.Set?.item?.Pipe; check("a wall typed for a metric size keeps it: DN 65 × 6.3", q?.nps === "DN65" && Math.abs(q.wall - 0.0063) < 1e-12 && q.name === "DN 65 × 6.3", JSON.stringify(q)); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(150); }

  // 0.7.13: jacketed pipe: the Jackets dialog, the element's jacket, the jacket's stresses.
  { await open("jacketed"); await p.waitForTimeout(200);
    await p.click('.egrid tbody tr:nth-child(2) td.rn'); await p.waitForTimeout(150);
    check("a jacketed element shows its jacket in the Inspector", (await p.inputValue("#jacketsel")) === "1");
    await p.click('.insp button:text-is("Jackets")'); await p.waitForTimeout(300);
    { const t = (await p.textContent(".dlg .tbl")) ?? "";
      check("the Jackets dialog lists the steam jacket on every element", t.includes("10–20, 20–30, 30–40, 40–50") && (await p.$$(".dlg .tbl tbody tr")).length === 1, t.slice(0, 200)); }
    await p.click('.dlg button:text-is("Add a jacket")'); await p.waitForTimeout(250);
    { const l = (await lastOp())?.SetJackets?.list ?? []; check("Add a jacket sends a second jacket with its own number and a pipe wider than the core", l.length === 2 && l[1].id === 2 && l[1].pipe === fix.models.jacketed.m.pipes[1].id, JSON.stringify(l[1])); }
    await p.click('.dlg .tbl tbody tr:nth-child(2) button:text-is("On every element")'); await p.waitForTimeout(250);
    { const b = (await lastOp())?.Batch ?? []; check("On every element puts the jacket on each straight pipe and bend in one step", b.length === 4 && b.every(o => o.Set?.item?.Element?.jacket === 2), JSON.stringify(b).slice(0, 200)); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await open("jacketed");
    await p.click('.tabs > button:text-is("Properties")'); await p.waitForTimeout(100);
    check("Properties has a Jackets button", !!(await p.$('.ribbon button:has-text("Jackets")')));
    check("the model tree counts the jackets", ((await p.textContent("body")) ?? "").includes("Jackets"));
    await p.keyboard.press("F5"); await p.waitForTimeout(400);
    await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
    await p.click('.rtabs button:text-is("Code stresses")'); await p.waitForTimeout(200);
    await p.click('.ctabs button:has(b:text-is("SUS"))'); await p.waitForTimeout(200);
    { const t = (await p.textContent(".rtable")) ?? ""; check("the code stresses list the jacket's points as jacket", t.includes("10–20 jacket") && t.includes("40–50 jacket"), t.slice(0, 200)); }
    await p.click('.rtabs button:text-is("Minimum wall")'); await p.waitForTimeout(200);
    check("the minimum wall checks the jacket and its bend", ((await p.textContent(".rtable")) ?? "").includes("jacket bend"));
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(300);
    check("the report lists the jackets", ((await p.textContent(".preport")) ?? "").includes("Jackets (jacketed pipe)"));
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(200); }

  // 0.7.14: the spectrum's own spectra by direction and the missing-mass correction.
  { await open("steam"); await p.waitForTimeout(250);
    check("the steam rack's spectrum has the missing-mass correction on", await p.isChecked("#missingmass"));
    check("its Y direction has its own spectrum of five rows", (await p.inputValue(".insp select.ownsel-Y")) === "own" && (await p.$$(".insp table.own-Y tbody tr")).length === 5);
    check("X and Z use the common spectrum", (await p.inputValue(".insp select.ownsel-X")) === "common" && (await p.inputValue(".insp select.ownsel-Z")) === "common");
    await p.selectOption(".insp select.ownsel-X", "own"); await p.waitForTimeout(250);
    { const s = (await lastOp())?.SetSettings?.s; check("an own spectrum in X starts as a copy of the common one", JSON.stringify(s?.dir_spectra?.[0]) === JSON.stringify(s?.spectrum) && s?.dir_spectra?.[1]?.length === 5, JSON.stringify(s?.dir_spectra)); }
    await p.uncheck("#missingmass"); await p.waitForTimeout(250);
    check("the correction can be turned off", (await lastOp())?.SetSettings?.s?.missing_mass === false);
    await open("steam");
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(300);
    { const rep = (await p.textContent(".preport")) ?? ""; check("the report states the own spectrum in Y and the missing-mass correction", rep.includes("in Y its own spectrum") && rep.includes("with the missing-mass correction")); }
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(200); }

  // 0.7.15: the workspaces made visible: Home's New by workspace, the examples' chips, this
  // version's notes, the Vessels and Instruments ribbon tabs, and a left bar that fits.
  { await p.evaluate(() => document.querySelector(".tabs .file").click()); await p.waitForTimeout(300);
    const groups = await p.$$eval(".home .ngrp", els => els.map(e => e.dataset.group));
    check("Home's New cards are grouped by workspace", JSON.stringify(groups) === JSON.stringify(["Piping", "Vessels", "Instruments", "Checks"]), JSON.stringify(groups));
    const planned = await p.$$eval('.home .ngrp[data-group="Instruments"] .tile[disabled]', els => els.map(e => e.querySelector("b").textContent));
    check("the planned instrument modules are shown on Home, dimmed and not usable", planned.length === 4 && planned.includes("Orifice plates") && planned.includes("Control valve sizing"), JSON.stringify(planned));
    const chips = await p.$$eval(".home .chips button", els => els.map(e => e.textContent));
    check("the examples have filter chips as in Datum Plot", JSON.stringify(chips) === JSON.stringify(["All", "Process piping", "Other codes", "Vessels", "Instruments", "Check by hand"]), JSON.stringify(chips));
    await p.click('.home .chips button[data-chip="Instruments"]'); await p.waitForTimeout(150);
    { const ids = await p.$$eval(".home .tile[data-ex]", els => els.map(e => e.dataset.ex)); check("the Instruments chip shows the thermowell examples, the steam rack's too", JSON.stringify(ids.sort()) === JSON.stringify(["steam", "thermowells", "twworked"]), JSON.stringify(ids)); }
    await p.click('.home .chips button[data-chip="Vessels"]'); await p.waitForTimeout(150);
    { const ids = await p.$$eval(".home .tile[data-ex]", els => els.map(e => e.dataset.ex)); check("the Vessels chip shows the vessel examples", JSON.stringify(ids.sort()) === JSON.stringify(["drum", "separator"]), JSON.stringify(ids)); }
    await p.fill(".home .exsearch", "drum"); await p.waitForTimeout(100);
    check("search works within a chip", (await p.$$(".home .tile[data-ex]")).length === 1);
    await p.fill(".home .exsearch", ""); await p.click('.home .chips button[data-chip="All"]'); await p.waitForTimeout(150);
    check("the All chip shows every example again", (await p.$$(".home .tile[data-ex]")).length === fix.examples_list.length - 1);
    { const n = (await p.textContent(".card .notes[data-notes=this]")) ?? ""; check("the update card shows what's new in this version before any check", /What's new in \d+\.\d+\.\d+/.test(n) && n.length > 200, n.slice(0, 80)); }
    await p.click('.home .tile[data-new="thermowell"]'); await p.waitForTimeout(500);
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(400); }
    check("Home's Thermowell card opens Instruments", !!(await p.$(".ipage")) && !(await p.$(".bs")));
    { const l = (await lastOp())?.SetThermowells?.list ?? []; check("… with a thermowell added", l.length === 1 && l[0].shape === "tapered", JSON.stringify(l).slice(0, 80)); }
    check("… and the Instruments ribbon tab open", (await p.textContent(".tabs button.on")) === "Instruments");
    check("the Instruments tab has every module, the planned ones not usable", (await p.$$('.ribbon .rb[disabled]')).length === 4 && !!(await p.$('.ribbon .rb[title="Thermowells"]')));
    await p.click('.ribbon .rb[title^="A tapered well"]'); await p.waitForTimeout(300);
    check("the ribbon's Add Thermowell adds a well", ((await lastOp())?.SetThermowells?.list ?? []).length === 2);
    await p.click('.tabs button[data-tab="vessels"]'); await p.waitForTimeout(300);
    check("the Vessels tab opens the Vessels page", !!(await p.$(".vpage:not(.ipage)")));
    await p.click('.ribbon .rb[title^="A horizontal vessel"]'); await p.waitForTimeout(300);
    { const l = (await lastOp())?.SetVessels?.list ?? []; check("the ribbon adds a horizontal vessel", l.length === 1 && l[0].vertical === false); }
    await p.click('.tabs button[data-tab="supports"]'); await p.waitForTimeout(300);
    check("a model tab from a workspace goes back to the model", !(await p.$(".vpage")) && !!(await p.$(".v3d")));
    await p.click('.side button[title="Instruments"]'); await p.waitForTimeout(300);
    check("the left bar's Instruments shows its ribbon tab", (await p.textContent(".tabs button.on")) === "Instruments");
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(300);
    check("leaving a workspace leaves its tab", (await p.textContent(".tabs button.on")) === "Route");
    await open("thermowells"); await p.waitForTimeout(300);
    check("the thermowells example opens on Instruments with its three wells", !!(await p.$(".ipage")) && (await p.$$(".ipage .ctabs button")).length === 3);
    const labels = await p.$$eval(".flow .fgrp", els => els.map(e => e.textContent));
    check("the left bar is in two labelled groups", JSON.stringify(labels) === JSON.stringify(["Analysis", "Modules"]), JSON.stringify(labels));
    for (const [w, h] of [[1366, 768], [1280, 720], [1024, 600]]) {
      await p.setViewportSize({ width: w, height: h }); await p.waitForTimeout(250);
      const r = await p.$eval(".flow", nav => { const last = [...nav.querySelectorAll("button")].pop().getBoundingClientRect(), b = nav.getBoundingClientRect(); return { fits: last.bottom <= b.bottom + 0.5, over: nav.scrollHeight - nav.clientHeight }; });
      check(`every left-bar icon shows at ${w}×${h}`, r.fits && r.over <= 0, JSON.stringify(r));
    }
    await p.setViewportSize({ width: 1440, height: 900 }); await p.waitForTimeout(200);
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150);
    await p.keyboard.type("thermowell");
    check("Tell Me finds Add a thermowell", ((await p.textContent(".pal .pl")) ?? "").includes("Add a thermowell"));
    await p.keyboard.press("Escape");
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(200); }

  // 0.7.17: the thermowell's full check.
  { await open("twworked"); await p.waitForTimeout(400);
    check("the worked thermowells open on Instruments with both wells, both passing", !!(await p.$(".ipage")) && (await p.$$(".ipage .ctabs button")).length === 2 && (await p.$$(".ipage .ctabs .pass")).length === 2);
    check("a file opened shows its first well, not the last file's choice", ((await p.textContent(".ipage .ctabs button.on")) ?? "").includes("TW-S"));
    const rows = async () => Object.fromEntries(await p.$$eval(".twres tr", trs => trs.map(t => [t.children[0]?.textContent, [...t.children].slice(1).map(c => c.textContent)])));
    { const r = await rows();
      check("TW-S: St from the Reynolds number, the welded mounting factor, f_n with it", r["Strouhal number"]?.[0] === "0.22" && /from the Reynolds/.test(r["Strouhal number"]?.[1] ?? "") && /H_c 0\.7746/.test(r["Natural frequency, beam model (with shear)"]?.[1] ?? "") && r["Natural frequency f_n"]?.[0] === "2121 Hz", JSON.stringify([r["Strouhal number"], r["Natural frequency, beam model (with shear)"], r["Natural frequency f_n"]]));
      check("TW-S: the cyclic stress with K_t 2.2 against the fatigue limit E/E_ref S_f", /K_t 2\.2 at the root/.test(r["Cyclic stress K_t √(Sd² + Sl²)"]?.[1] ?? "") && /fatigue limit 19\.41 MPa/.test(r["Cyclic stress K_t √(Sd² + Sl²)"]?.[1] ?? ""), JSON.stringify(r["Cyclic stress K_t √(Sd² + Sl²)"]));
      check("TW-S: the steady von Mises stress against 1.5 S, and the pressure ratings", /1\.5 S 204\.8 MPa/.test(r["Steady von Mises stress with the pressure"]?.[1] ?? "") && r["Pressure rating (shank · tip)"]?.[0] === "647.4 bar", JSON.stringify([r["Steady von Mises stress with the pressure"], r["Pressure rating (shank · tip)"]]));
      check("TW-S: the in-line resonance velocity is shown", !!r["In-line resonance velocity (2 f_s = f_n)"]?.[0]?.includes("m/s")); }
    check("the graph shows f_s over velocity against f_n and the limit", !!(await p.$("svg.twgraph path.fsline")) && ((await p.textContent("svg.twgraph")) ?? "").includes("0.4 f_n"));
    await p.click('.ipage .ctabs button:has-text("TW-W")'); await p.waitForTimeout(250);
    { const r = await rows();
      check("TW-W: stepped and threaded: K_t 2.3 at the root and the step's own", /K_t 2\.3 at the root, 1\.23 at the step/.test(r["Cyclic stress K_t √(Sd² + Sl²)"]?.[1] ?? "") && /H_c 0\.8948/.test(r["Natural frequency, beam model (with shear)"]?.[1] ?? ""), JSON.stringify(r["Cyclic stress K_t √(Sd² + Sl²)"])); }
    check("the inputs show the mounting, the fillet at the step and the tip's thickness", (await p.inputValue(".ipage select.twmount")) === "threaded" && !!(await p.$('.ipage .iprow:has(label:text-is("Fillet radius at the step"))')) && !!(await p.$('.ipage .iprow:has(label:text-is("Tip thickness (0 = not checked)"))')));
    await p.selectOption(".ipage select.twmount", "welded"); await p.waitForTimeout(250);
    check("a welded root asks for its fillet", (await lastOp())?.SetThermowells?.list?.[1]?.mount === "welded" && !!(await p.$('.ipage .iprow:has(label:text-is("Fillet radius at the root"))')));
    await p.selectOption(".ipage select.twst", "fixed"); await p.waitForTimeout(250);
    check("a fixed Strouhal number shows its field", (await lastOp())?.SetThermowells?.list?.[1]?.st_auto === false && !!(await p.$('.ipage .iprow:has(label:text-is("Strouhal number St"))')));
    await p.selectOption(".ipage select.twrule", "limit"); await p.waitForTimeout(250);
    check("your own frequency limit shows its field", (await lastOp())?.SetThermowells?.list?.[1]?.rule === "limit" && !!(await p.$('.ipage .iprow:has(label:text-is("Limit on f_s / f_n"))')));
    await open("twworked"); await p.waitForTimeout(300);
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(400);
    { const t = (await p.textContent(".preport")) ?? ""; check("the report has the full check: the limit, the von Mises stress, the fatigue limit, the pressure rating", t.includes("ASME PTC 19.3 TW") && t.includes("Steady VM") && t.includes("Fatigue limit") && t.includes("P rating") && (await p.$$(".preport .twrep tbody tr")).length === 2); }
    await p.click('.side button[title="Help"]').catch(() => {}); await p.waitForTimeout(100);
    check("Help › Verification has the worked thermowells", (fix.verification ?? []).filter(r => r.bench === 51).length >= 20 && (fix.verification ?? []).filter(r => r.bench === 51).every(r => r.pass));
    await p.click('.side button[title="Route"]').catch(() => {}); await p.waitForTimeout(200); }

  // 0.7.16: hinged, gimbal and slip joints.
  { await open("hinged"); await p.waitForTimeout(400);
    { const parts = JSON.parse(await p.$eval(".v3d", e => e.dataset.parts ?? "{}")); check("the hinged joints are drawn with their hinges", parts.hinge === 2 && parts.bellows === 2, JSON.stringify(parts)); }
    await p.click('.side button[title="Pipes"]'); await p.waitForTimeout(200);
    check("Properties has the hinged, gimbal and slip joints", !!(await p.$('.ribbon .rb[title^="Hinged Joint"]')) && !!(await p.$('.ribbon .rb[title^="Gimbal Joint"]')) && !!(await p.$('.ribbon .rb[title^="Slip Joint"]')));
    const row = (await p.$$eval(".egrid tbody tr:not(.newrow)", trs => trs.map(t => [...t.querySelectorAll("select")].map(x => x.value).join(" ")))).findIndex(t => t.includes("bellows:hinged"));
    check("the table names the hinged joint", row >= 0);
    await p.click(`.egrid tbody tr:nth-child(${row + 1}) td.rn`); await p.waitForTimeout(200);
    check("the Inspector shows the joint's kind and its pin", (await p.inputValue(".insp select.jointkind")) === "hinged" && (await p.inputValue(".insp select.jointpin")) === "y");
    await p.selectOption(".insp select.jointpin", "z"); await p.waitForTimeout(200);
    check("the pin's direction can be changed", JSON.stringify((await lastOp())?.Set?.item?.Element?.comp?.pin) === "[0,0,1]");
    await p.selectOption(".insp select.jointkind", "slip"); await p.waitForTimeout(200);
    { const c = (await lastOp())?.Set?.item?.Element?.comp; check("changing the kind to slip gives a slip joint with example friction", c?.kind === "bellows" && c?.joint === "slip" && c?.friction === 5000 && c?.axial === 0, JSON.stringify(c)); }
    await p.click('.ribbon .rb[title="Gimbal Joint"]'); await p.waitForTimeout(200);
    { const c = (await lastOp())?.Set?.item?.Element?.comp; check("the ribbon's Gimbal Joint sets the selected element", c?.joint === "gimbal" && c?.angular === 3e4, JSON.stringify(c)); }
    await open("slip"); await p.waitForTimeout(400);
    check("the slip joint is drawn as a sleeve", JSON.parse(await p.$eval(".v3d", e => e.dataset.parts ?? "{}")).slip === 1);
    await p.keyboard.press("F5"); await p.waitForTimeout(600);
    await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
    await p.click('.rtabs button:text-is("Expansion joints")'); await p.waitForTimeout(200);
    { const t = (await p.textContent(".jtable")) ?? ""; check("Results › Expansion joints lists the slip joint's travel and friction", t.includes("Slip") && t.includes("40–41") && (await p.$$(".jtable tbody tr")).length === 1, t.slice(0, 200)); }
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(400);
    check("the report has the joint movements in every case", ((await p.textContent(".preport")) ?? "").includes("Expansion joint movements") && (await p.$$(".preport .jtable tbody tr")).length >= 3);
    { const fr = await p.$$eval(".preport .jtable tbody tr", trs => trs.map(t => [...t.children].map(c => c.textContent))); const ope = fr.find(r => r[0] === "OPE1"); check("… with the slip joint's friction resisting its closing when hot", !!ope && /^[−-]8/.test(ope[ope.length - 2] ?? ""), JSON.stringify(ope));
      // 0.8.4: whether it sticks or slides, case by case (hot, it slides; ranges have no state).
      check("… sliding when hot", ope?.[ope.length - 1] === "sliding", JSON.stringify(ope));
      const exp = fr.find(r => r[0] === "EXP1"); check("… and no state in a range", exp?.[exp.length - 1] === "—", JSON.stringify(exp)); }
    await p.evaluate(() => { window.__patchResults = r => { for (const c of r.cases) for (const j of c.joints ?? []) if (c.name === "OPE1") { j.state = "sticking"; j.friction = -1234; } return r; }; });
    await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
    await p.click('.rtabs button:text-is("Expansion joints")'); await p.waitForTimeout(200);
    await p.click('.ctabs button:has(b:text-is("OPE1"))'); await p.waitForTimeout(200);
    { const t = (await p.textContent(".jtable tbody")) ?? ""; check("Results › Expansion joints says a slip joint that sticks", t.includes("sticking") && ((await p.textContent(".jtable thead")) ?? "").includes("Slip") && ((await p.textContent(".page")) ?? "").includes("sticks while the force its sleeve holds is below its packing friction"), t); }
    await p.evaluate(() => { window.__patchResults = null; });
    await p.click('.rtabs button:text-is("Equilibrium")'); await p.waitForTimeout(200);
    check("equilibrium says its moments are about the middle of the model", ((await p.textContent(".page")) ?? "").includes("Moments are about the middle of the model (") && !((await p.textContent(".page")) ?? "").includes("about the origin"));
    await p.click('.rtabs button:text-is("Summary")'); await p.waitForTimeout(200);
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(200); }

  // 0.7.19: a solve's answer is only shown for the model it was asked for. An edit made while a
  // solve runs leaves the results out of date and is solved after it (the answer marked the edited
  // model's results up to date, and the edit's own solve was dropped).
  { await open("lbend"); await p.waitForTimeout(800);
    await p.evaluate(() => { window.__analyzeDelay = 1500; });
    const dx = async v => { const c = (await (await p.$$(".egrid tbody tr:not(.spacer):not(.newrow)"))[0].$$("td input"))[2]; await c.fill(v); await c.press("Enter"); };
    await dx("7000"); await p.waitForTimeout(900);
    await dx("8000"); await p.waitForTimeout(1100);
    check("an edit during a solve: the solve's answer leaves the results out of date", !!(await p.$(".stalebar3d")));
    await p.waitForTimeout(2200);
    const calls = await p.evaluate(() => window.__calls.map(c => c[0]));
    check("… and the model is solved again after the edit", calls.lastIndexOf("analyze") > calls.lastIndexOf("apply") && !(await p.$(".stalebar3d")) && !!(await p.$(".legend3d")), calls.slice(-8).join(" "));
    // A model opened while the previous one is being solved: that answer is not shown on it, and
    // the model opened is solved.
    await open("pump"); await p.waitForTimeout(500);
    const n0 = await p.evaluate(() => window.__calls.length);
    await open("lbend"); await p.waitForTimeout(600);
    check("a model opened during a solve does not show the previous model's results", !(await p.$(".legend3d")));
    await p.waitForTimeout(3000);
    const after = await p.evaluate(n => window.__calls.slice(n).map(c => c[0]), n0);
    const worst = (await p.textContent(".legend3d").catch(() => "")) ?? "";
    check("… and it is solved and shows its own results", after.lastIndexOf("analyze") > after.indexOf("new_model") && worst.includes("Worst 0.304"), `${after.join(" ")} | ${worst}`);
    await p.evaluate(() => { window.__analyzeDelay = 0; }); }

  // 0.7.19: the symbols at a node are sized from the pipe there, not from the model's extent (on a
  // large plant model the node balls were many times the pipe and hid it).
  { const ball = async () => (await p.$eval(".v3d", e => e.dataset.nodeBall ?? "")).split(",").map(Number);
    await open("pump"); await p.waitForTimeout(400);
    const [lo, hi] = await ball();
    check("the node balls are sized from the pipe at the node (a small model)", lo >= 0.5 && hi <= 1, `${lo} ${hi}`);
    await p.evaluate(() => { window.__openNext = "big"; }); await p.keyboard.press("Control+o"); await p.waitForTimeout(400);
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(300); }
    await p.evaluate(() => { window.__openNext = null; });
    await p.waitForFunction(n => (document.querySelector(".etable header")?.textContent ?? "").includes(`${n} elements`), fix.models.big.m.elements.length, { timeout: 30000 }); await p.waitForTimeout(1500);
    const [blo, bhi] = await ball();
    check("… and on a model 6 km across", blo >= 0.5 && bhi <= 1, `${blo} ${bhi}`);
    if (shots) await p.screenshot({ path: `${shots}/big3d.png` });
    // 0.7.19: the printed report splits long tables over pages (the page cut them off after its
    // first page), and nothing on a page runs off it at the bottom or the side.
    await p.keyboard.press("F5"); await p.waitForTimeout(2500);
    await p.keyboard.press("Control+p");
    await p.waitForFunction(() => document.querySelectorAll(".pprev .ppage").length > 0, null, { timeout: 60000 }); await p.waitForTimeout(4000);
    const pr = await p.$$eval(".pprev .ppage", ps => ({ n: ps.length, over: ps.map((x, i) => [x, x.querySelector(".pbody"), i]).filter(([x, b]) => x.scrollHeight > x.clientHeight || x.scrollWidth > x.clientWidth || (b && (b.scrollHeight > b.clientHeight || b.scrollWidth > b.clientWidth))).map(a => a[2]),
      rows: [...document.querySelectorAll(".pprev .ppage table")].filter(t => /^Elements( \(continued\))?$/.test(t.previousElementSibling?.textContent ?? "")).reduce((a, t) => a + t.querySelectorAll("tbody tr").length, 0),
      cont: [...document.querySelectorAll(".pprev .ppage h4")].filter(h => h.textContent === "Elements (continued)").length }));
    check(`the printed report's ${pr.n} pages: nothing runs off a page`, pr.over.length === 0, JSON.stringify(pr.over.slice(0, 10)));
    check("… every element is printed, the table continued over pages under its heading", pr.rows === fix.models.big.m.elements.length && pr.cont > 3, `${pr.rows} of ${fix.models.big.m.elements.length}, ${pr.cont} continued`);
    await p.keyboard.press("Escape"); await p.waitForTimeout(300); }

  // 0.7.21: the 3D view. A click on a support's symbol picks the support (a node within 14 px won,
  // even behind pipe, so a support on its node could never be picked); the node ball still picks the
  // node. On a large model: zooming in does not cut the pipe away (the near plane was set by Fit
  // alone), a selection builds neither the scene nor the tree again, and the node numbers show
  // without overlapping (none showed above 400 nodes).
  { const v3 = (f, a) => p.$eval(".v3d", (e, [f, a]) => e.__v3d ? new Function("v", "a", f)(e.__v3d, a) : null, [f.toString().replace(/^[^{]*{|}$/g, ""), a]);
    await open("steam"); await p.waitForTimeout(500);
    await p.click('.side button[title="Model"]').catch(() => {}); await p.waitForTimeout(150);
    // A rest on a pipe that runs east-west, seen from the front, close up.
    const tgt = await p.evaluate(() => { const { m, geom: g } = window.__cur; for (const sp of m.supports) { if (sp.kind.kind !== "rest" || m.supports.filter(x => x.node === sp.node).length > 1) continue; const pi = g.node_point[String(sp.node)]; const sg = g.segs.find(s => (s.a === pi || s.b === pi) && s.shape.kind === "straight"); if (!sg) continue; const a = g.points[sg.a].p, b = g.points[sg.b].p; if (Math.abs(a[1] - b[1]) + Math.abs(a[2] - b[2]) > 1e-6) continue; const od = m.pipes.find(q => q.id === sg.pipe).od; return { id: sp.id, node: sp.node, p: g.points[pi].p, od }; } return null; });
    await v3(`const [q, od] = a; v.controls.target.set(q[0], q[1], q[2]); v.camera.up.set(0, 1, 0); v.camera.position.set(q[0], q[1] + od * 8, q[2] + od * 60); v.controls.update();`, [tgt.p, tgt.od]); await p.waitForTimeout(300);
    const below = await v3(`return v.toPage(a[0][0], a[0][1] - a[1] * 1.1, a[0][2])`, [tgt.p, tgt.od]);
    if (below) await p.mouse.click(below[0], below[1]); await p.waitForTimeout(250);
    check("a click on a support's symbol selects the support", (await p.$eval(".v3d", e => e.dataset.sel)) === `support:${tgt.id}`, `${await p.$eval(".v3d", e => e.dataset.sel)} (support ${tgt.id} at node ${tgt.node})`);
    check("… the tree marks its row", ((await p.textContent(".tree .ti.k.sel").catch(() => "")) ?? "").includes(`node ${tgt.node}`));
    const at = await v3(`return v.toPage(a[0], a[1], a[2])`, tgt.p);
    if (at) await p.mouse.click(at[0], at[1]); await p.waitForTimeout(250);
    check("… and a click on its node's ball selects the node", (await p.$eval(".v3d", e => e.dataset.sel)) === `node:${tgt.node}`, await p.$eval(".v3d", e => e.dataset.sel));
    check("… drawn in the selection's colour", +(await p.$eval(".v3d", e => e.dataset.selTris)) > 0);
    // The large model.
    await p.evaluate(() => { window.__openNext = "big"; }); await p.keyboard.press("Control+o"); await p.waitForTimeout(400);
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(300); }
    await p.evaluate(() => { window.__openNext = null; });
    await p.waitForFunction(n => (document.querySelector(".etable header")?.textContent ?? "").includes(`${n} elements`), fix.models.big.m.elements.length, { timeout: 30000 }); await p.waitForTimeout(1500);
    // The numbers seen whole: some show, none overlaps another.
    const lab = async () => p.$$eval(".v3d .nlabel", els => { const r = els.filter(e => e.style.display !== "none").map(e => e.getBoundingClientRect()); let over = 0; for (let i = 0; i < r.length; i++) for (let j = i + 1; j < r.length; j++) if (r[i].left < r[j].right && r[j].left < r[i].right && r[i].top < r[j].bottom && r[j].top < r[i].bottom) over++; return { n: r.length, over }; });
    const l0 = await lab();
    check(`a model with ${fix.models.big.m.nodes.length} nodes shows node numbers (${l0.n}), none overlapping another`, l0.n >= 10 && l0.over === 0, JSON.stringify(l0));
    // A selection: no build of the scene, the tree's rows kept (only the marked one changes).
    const b0 = await p.$eval(".v3d", e => +e.dataset.builds);
    await p.evaluate(() => { document.querySelectorAll(".tree .ti.k").forEach(e => { e.__kept = 1; }); });
    await p.click(".egrid tbody tr:not(.spacer):nth-child(5) td.rn"); await p.waitForTimeout(300);
    await p.click(".tree .ti.k >> nth=3"); await p.waitForTimeout(300);
    const cv = await (await p.$(".v3d canvas")).boundingBox(); await p.mouse.click(cv.x + cv.width / 2, cv.y + cv.height / 2); await p.waitForTimeout(300);
    const kept = await p.evaluate(() => { const r = [...document.querySelectorAll(".tree .ti.k")]; return { n: r.length, kept: r.filter(e => e.__kept).length }; });
    check("a selection on the large model builds the 3D scene no more", (await p.$eval(".v3d", e => +e.dataset.builds)) === b0, `${b0} → ${await p.$eval(".v3d", e => e.dataset.builds)}`);
    check("… nor the tree's rows", kept.n > 100 && kept.kept === kept.n, JSON.stringify(kept));
    // Close to a pipe (2 m away on a model 6 km across): the near plane is well inside that.
    const mid = await p.evaluate(() => { const g = window.__cur.geom, sg = g.segs[Math.floor(g.segs.length / 2)], a = g.points[sg.a].p, b = g.points[sg.b].p; return [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2]; });
    await v3(`v.controls.target.set(a[0], a[1], a[2]); v.camera.position.set(a[0] + 1.2, a[1] + 1.0, a[2] + 1.2); v.controls.update();`, mid); await p.waitForTimeout(300);
    const near = +(await p.$eval(".v3d", e => e.dataset.near ?? "1e9"));
    check(`zoomed in to 2 m from a pipe, the near plane is well inside (${near.toPrecision(3)} m)`, near < 0.05, String(near));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100); }

  // 0.7.20: edit without losing work.
  const rowsE = () => p.$$(".egrid tbody tr:not(.spacer):not(.newrow)");
  const since = async n => (await ops()).slice(n);
  const elOps = o => o.filter(x => x.Set?.item?.Element).map(x => x.Set.item.Element);
  // M10: a value typed in the Inspector goes to its element when another row is clicked, and an
  // unchanged value is not sent to the next element.
  { await open("lbend");
    await (await rowsE())[0].click({ position: { x: 10, y: 10 } }); await p.waitForTimeout(200);
    let n = (await ops()).length;
    await (await p.$$(".insp .v3 input"))[2].fill("777");
    await (await rowsE())[1].click({ position: { x: 10, y: 10 } }); await p.waitForTimeout(300);
    let o = elOps(await since(n));
    check("a value typed in the Inspector is kept when another row is clicked", o.length === 1 && o[0].id === 7 && Math.abs(o[0].d[2] - 0.777) < 1e-12, JSON.stringify(o));
    n = (await ops()).length;
    const ins = await p.$$(".insp .v3 input");
    check("… and the Inspector then shows the row clicked", (await ins[2].inputValue()) === "-4000", await ins[2].inputValue());
    await ins[1].click(); await (await rowsE())[0].click({ position: { x: 10, y: 10 } }); await p.waitForTimeout(300);
    check("… an unchanged field sends nothing to the next element", (await since(n)).length === 0, JSON.stringify(await since(n)));
    await ins[0].fill("1234").catch(() => {}); await p.waitForTimeout(100);
    // The panel is drawn again for each item: the old inputs are gone.
    check("… each element has its own panel (no input rebound to another element)", !(await ins[0].evaluate(e => e.isConnected)));
  }
  // M11: Ctrl+S and F5 keep the value being typed.
  { await open("lbend");
    const c = (await (await rowsE())[0].$$("td input"))[2];
    await c.fill("7000"); await p.keyboard.press("Control+s"); await p.waitForTimeout(300);
    let calls = await p.evaluate(() => window.__calls.filter(x => ["save", "apply", "analyze"].includes(x[0])).map(x => [x[0], x[1]?.op?.Set?.item?.Element?.d?.[0]]));
    let i = calls.map(x => x[0]).lastIndexOf("save");
    check("Ctrl+S saves the value being typed (sent before the save)", i > 0 && calls[i - 1][0] === "apply" && calls[i - 1][1] === 7, JSON.stringify(calls.slice(-3)));
    await c.fill("7500"); await p.keyboard.press("F5"); await p.waitForTimeout(400);
    calls = await p.evaluate(() => window.__calls.filter(x => ["save", "apply", "analyze"].includes(x[0])).map(x => [x[0], x[1]?.op?.Set?.item?.Element?.d?.[0]]));
    i = calls.map(x => x[0]).lastIndexOf("analyze");
    check("F5 analyses the value being typed (sent before the solve)", i > 0 && calls.slice(0, i).some(x => x[0] === "apply" && x[1] === 7.5) && calls.map(x => x[0]).lastIndexOf("apply") < i, JSON.stringify(calls.slice(-3)));
  }
  // M12: Paste from Excel keeps empty cells and numbers with commas.
  { await open("lbend");
    await p.click('.etable header button:has-text("Paste from Excel")'); await p.waitForTimeout(200);
    await p.fill(".dlg textarea.paste", "From\tTo\tDX\tDY\tDZ\n30\t40\t\t3000\t\n\t4000\t\n6,000\t0\t0\n1,5\t0\t2\n"); await p.waitForTimeout(100);
    check("pasted rows: empty cells are kept and commas read as in the number", ((await p.textContent(".dlg")) ?? "").includes("4 elements to add, 1 row left out"), (await p.textContent(".dlg .bd")) ?? "");
    await p.click('.dlg button:has-text("Add the elements")'); await p.waitForTimeout(250);
    const d = ((await lastOp())?.Batch ?? []).map(x => x.Add.item.Element);
    const near = (a, b) => a.every((x, k) => Math.abs(x - b[k]) < 1e-12);
    check("… From 30 To 40 with DY 3000, then DY 4000, DX 6000 and DX 1.5 mm", d.length === 4 && d[0].from === 30 && d[0].to === 40 && near(d[0].d, [0, 3, 0]) && near(d[1].d, [0, 4, 0]) && near(d[2].d, [6, 0, 0]) && near(d[3].d, [0.0015, 0, 0.002]), JSON.stringify(d.map(x => [x.from, x.to, x.d])));
  }
  // M13: the Pipes, Line conditions and Load cases dialogs keep the focus across edits.
  { await open("lbend");
    await p.evaluate(() => { window.__applyDelay = 60; });
    await p.click('.tabs > button:text-is("Properties")');
    await p.click('.ribbon button[title="Pipes"]'); await p.waitForTimeout(300);
    let n = (await ops()).length;
    await p.click('.dlg .iprow:has(label:has-text("Outside diameter")) input'); await p.fill('.dlg .iprow:has(label:has-text("Outside diameter")) input', "200"); await p.keyboard.press("Tab");
    await p.keyboard.type("9.53", { delay: 40 }); await p.waitForTimeout(200); await p.keyboard.press("Tab"); await p.waitForTimeout(300);
    let o = (await since(n)).map(x => x.Set?.item?.Pipe).filter(Boolean);
    check("Pipes: typing on into the next field while an edit is answered keeps every digit", o.length === 2 && o[1].wall === 0.00953 && o[1].od === 0.2, JSON.stringify(o.map(x => [x.od, x.wall])));
    check("… and the focus stays in the dialog", await p.evaluate(() => !!document.activeElement?.closest(".dlg")));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.click('.ribbon button[title="Line Conditions"]'); await p.waitForTimeout(300);
    n = (await ops()).length;
    const t1 = '.dlg table.conds tbody tr:first-child td:nth-child(2) input';
    await p.click(t1); await p.fill(t1, "300"); await p.keyboard.press("Tab");
    await p.keyboard.type("12", { delay: 40 }); await p.waitForTimeout(200); await p.keyboard.press("Tab"); await p.waitForTimeout(300);
    o = (await since(n)).map(x => x.Set?.item?.Cond).filter(Boolean);
    check("Line conditions: a temperature then a pressure typed on are both sent", o.length === 2 && Math.abs(o[0].t[0] - 573.15) < 1e-9 && Math.abs(o[1].p[0] - 1.2e6) < 1e-6, JSON.stringify(o.map(x => [x.t[0], x.p[0]])));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__applyDelay = 0; });
    await p.click('.tabs > button:text-is("Analyze")'); await p.click('.ribbon button[title="Load Cases"]'); await p.waitForTimeout(300);
    await p.fill(".dlg table.cases tbody tr:first-child td:first-child input", "OPE-A"); await p.keyboard.press("Tab"); await p.waitForTimeout(300);
    check("Load cases: after a case is renamed the focus moves on in its row", (await lastOp())?.SetCases?.cases?.[0]?.name === "OPE-A" && await p.evaluate(() => document.activeElement?.tagName === "SELECT" && !!document.activeElement.closest(".dlg table.cases tbody tr:first-child")));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
  }
  // M14: feet and inches as people write them.
  { await open("blank");
    const typeDX = async v => { const c = await p.$('.newrow input[placeholder="DX"]'); await c.fill(v); await c.press("Tab"); await p.waitForTimeout(150); return (await lastOp())?.Add?.item?.Element?.d?.[0]; };
    const want = [["3'-6\"", 1.0668], ["3' 6", 1.0668], ["-3'-6\"", -1.0668], ["3ft-6in", 1.0668], [".5 in", 0.0127], ["1e+3 mm", 1]];
    for (const [t, v] of want) { const got = await typeDX(t); check(`“${t}” is read as ${v} m`, Math.abs(got - v) < 1e-12, String(got)); }
  }
  // N11: a refused edit shows the model's value again.
  { await open("lbend");
    await p.evaluate(() => { window.__reject = op => !!op.Set?.item?.Element; });
    const c = (await (await rowsE())[0].$$("td input"))[2];
    await c.fill("9999"); await c.press("Tab"); await p.waitForTimeout(300);
    check("a refused table edit shows the model's value again", (await c.inputValue()) === "6000", await c.inputValue());
    await (await rowsE())[0].click({ position: { x: 10, y: 10 } }); await p.waitForTimeout(200);
    const f = '.insp .iprow:has(label:has-text("Extra uniform load")) input';
    await p.fill(f, "250"); await p.press(f, "Enter"); await p.waitForTimeout(300);
    check("… and so does a refused Inspector edit", (await p.inputValue(f)) === "0", await p.inputValue(f));
    await p.evaluate(() => { window.__reject = null; }); }
  // N13: US units: the Inspector's lengths in feet as the table; conditions take typed units.
  { await open("lbend");
    await p.click('.tabs > button:text-is("Route")'); await p.click('.ribbon button[title="US: ft, in, lbf, psi"]'); await p.waitForTimeout(200);
    await (await rowsE())[0].click({ position: { x: 10, y: 10 } }); await p.waitForTimeout(200);
    check("US units: the Inspector's element length is in feet, as the table", (await (await p.$$(".insp .v3 input"))[0].inputValue()) === "19.685" && (await p.textContent('.insp .iprow:has(label:has-text("DX, DY, DZ")) .unit')) === "ft");
    await p.click('.insp .ibtns button:has-text("Node 10")'); await p.waitForTimeout(200);
    check("… and the start point too", (await p.textContent('.insp .iprow:has(label:has-text("Start point")) .unit').catch(() => "")) === "ft");
    await p.click('.tabs > button:text-is("Properties")'); await p.click('.ribbon button[title="Line Conditions"]'); await p.waitForTimeout(300);
    const t1 = '.dlg table.conds tbody tr:first-child td:nth-child(2) input';
    await p.fill(t1, "300 °F"); await p.press(t1, "Tab"); await p.waitForTimeout(200);
    check("Line conditions take a temperature with its unit (300 °F)", Math.abs(((await lastOp())?.Set?.item?.Cond?.t?.[0] ?? 0) - 422.0388888888889) < 1e-6, JSON.stringify(await lastOp()));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.click('.tabs > button:text-is("Route")'); await p.click('.ribbon button[title="SI: mm, N, MPa, bar"]'); await p.waitForTimeout(200); }
  // N14: the new row's start node does not outlive its node or the model.
  { await open("lbend");
    const fromIn = '.newrow td:nth-child(2) input';
    await p.fill(fromIn, "20"); await p.press(fromIn, "Tab"); await p.waitForTimeout(100);
    check("the new row starts from the node typed", (await p.inputValue(fromIn)) === "20");
    await open("pump");
    check("… and from the new model's last node once another is opened", (await p.inputValue(fromIn)) === "120", await p.inputValue(fromIn));
    await p.fill(fromIn, "110"); await p.press(fromIn, "Tab"); await p.waitForTimeout(100);
    await p.evaluate(() => { const m = JSON.parse(JSON.stringify(window.__cur)); m.m.elements = m.m.elements.slice(0, 5); m.m.nodes = m.m.nodes.filter(n => n.num <= 60); m.undo = true; window.__cur = m; document.activeElement?.blur(); });
    await p.keyboard.press("Control+z"); await p.waitForTimeout(200);
    check("… and from the last node when its node is undone away", (await p.inputValue(fromIn)) === "60", await p.inputValue(fromIn)); }
  // N12: text typed in a table cell is sent before a scroll draws its row for another element.
  { await p.evaluate(() => { window.__openNext = "big"; }); await p.keyboard.press("Control+o"); await p.waitForTimeout(400);
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(300); }
    await p.evaluate(() => { window.__openNext = null; });
    await p.waitForFunction(n => (document.querySelector(".etable header")?.textContent ?? "").includes(`${n} elements`), fix.models.big.m.elements.length, { timeout: 30000 }); await p.waitForTimeout(800);
    const n = (await ops()).length;
    const cell = (await (await rowsE())[2].$$("td input"))[2];
    await cell.fill("4321"); await p.mouse.move(400, 760); await p.mouse.wheel(0, 2000); await p.waitForTimeout(400);
    const o = elOps(await since(n));
    check("a cell typed in is sent to its element when the table scrolls", o.length === 1 && o[0].id === fix.models.big.m.elements[2].id && Math.abs(o[0].d[0] - 4.321) < 1e-12, JSON.stringify(o.map(x => [x.id, x.d])));
    check("… and the row now drawn in its place shows its own value", (await cell.inputValue()) !== "4321", await cell.inputValue()); }
  // 0.7.23: the report builder: the sections in or out, their order and numbering, your notes, the
  // full tables of the cases chosen, the contents, the choices from the file, and what was checked.
  { await open("pump");
    await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(300);
    const heads = () => p.$$eval(".rsheet .preport h3", els => els.map(e => e.textContent));
    await p.click(".rbdet summary"); await p.waitForTimeout(150);
    const keys = await p.$$eval(".rbdet .rbrow", els => els.map(e => e.dataset.k));
    check("the report builder lists the sections, the title first", keys.length === 27 && keys[0] === "cover" && ["contents", "input", "cases", "summary", "stresses", "supports", "schedule", "nozzles", "walls", "pressure", "equilibrium", "tables", "vessels", "instruments", "warnings", "checked", "notes"].every(k => keys.includes(k)), JSON.stringify(keys));
    check("… the title cannot be left out, the contents are out at first", await p.isDisabled('.rbdet .rbrow[data-k="cover"] input') && !(await p.isChecked('.rbdet .rbrow[data-k="contents"] input')) && !(await heads()).includes("Contents"));
    const h0 = await heads();
    check("… and the usual report has what was checked", h0.some(h => /^\d+\. What was checked, and what was not$/.test(h)) && h0.some(h => /^\d+\. Nozzle loads$/.test(h)), JSON.stringify(h0));
    await p.click('.rbdet .rbrow[data-k="nozzles"] input'); await p.waitForTimeout(300);
    { const o = await lastOp(), r = o?.SetReport?.report;
      check("unticking a section sends SetReport with it left out (and the whole order)", !!r && r.off.includes("nozzles") && r.off.includes("contents") && r.order[0] === "cover" && r.order.length === 27, JSON.stringify(o)); }
    { const hs = await heads();
      check("… and the Report page leaves it out, the rest numbered again", !hs.some(h => h.includes("Nozzle loads")) && hs.filter(h => /^\d+\. /.test(h)).every((h, i) => h.startsWith(`${i + 1}. `)), JSON.stringify(hs)); }
    check("… a report choice leaves the results up to date", !((await p.textContent(".rsheet")) ?? "").includes("Analyze the model (F5)"));
    await p.click('.rbdet .rbrow[data-k="cases"] button[title="Earlier in the report"]'); await p.waitForTimeout(300);
    { const hs = await heads(); check("moving a section up changes the order and the numbering", hs[0] === "1. Load cases" && hs[1] === "2. Input", JSON.stringify(hs.slice(0, 3)));
      check("… and sends the new order", JSON.stringify((await lastOp())?.SetReport?.report?.order?.slice(0, 4)) === JSON.stringify(["cover", "contents", "cases", "input"])); }
    await p.fill(".rbdet textarea", "Checked for the 2027 turnaround."); await p.$eval(".rbdet textarea", e => e.blur()); await p.waitForTimeout(300);
    check("your notes are sent and printed as their own section", (await lastOp())?.SetReport?.report?.notes === "Checked for the 2027 turnaround." && (await heads()).some(h => /^\d+\. Your notes$/.test(h)) && ((await p.textContent(".rsheet .rbnote")) ?? "").includes("2027 turnaround"));
    await p.click('.rbdet .rbrow[data-k="contents"] input'); await p.waitForTimeout(300);
    { const hs = await heads(), items = await p.$$eval(".rsheet .rcontents li", els => els.map(e => e.textContent));
      check("ticking the contents lists the sections as numbered", hs.includes("Contents") && items.length >= 5 && JSON.stringify(items) === JSON.stringify(hs.filter(h => /^\d+\. /.test(h))), JSON.stringify(items)); }
    const sus = fix.results.pump.cases.find(c => c.name === "SUS");
    await p.evaluate(() => [...document.querySelectorAll(".rbdet .rbcases label")].find(l => l.textContent === "SUS").querySelector("input").click()); await p.waitForTimeout(400);
    check("choosing a case sends its id", JSON.stringify((await lastOp())?.SetReport?.report?.cases) === JSON.stringify([sus.id]));
    { const n = t => p.$$eval(`.rsheet .rfull[data-t="${t}"] tbody tr`, els => els.length);
      const [d, s, st] = [await n("disp"), await n("supports"), await n("stress")];
      check("… and adds its full tables: a movement at every point, every support, every stress point", (await heads()).some(h => /^\d+\. Results for the chosen load cases$/.test(h)) && d === sus.disp.length && s === sus.reactions.length && st === sus.stresses.length && d > 0, `${d}/${sus.disp.length} ${s}/${sus.reactions.length} ${st}/${sus.stresses.length}`); }
    // What was checked: only what ran (the pump has a nozzle with allowables and its equipment checks).
    { const ran = (await p.textContent(".rsheet .rchecked .ran")) ?? "", not = (await p.textContent(".rsheet .rchecked .notran")) ?? "";
      check("what was checked lists the equilibrium, the code stresses and the pump's nozzle", ran.includes("Equilibrium") && ran.includes("Code stresses") && ran.includes(`SUS (${fix.results.pump.cases.find(c => c.name === "SUS").stresses.length} points`) && ran.includes("Nozzle loads") && not.includes("OPE1, HYD: loads only") && not.includes("your inputs"), ran + " | " + not); }
    // The printout: the same sections, in the same order; the builder under "The report's sections".
    await p.keyboard.press("Control+p"); await p.waitForTimeout(400);
    await p.waitForFunction(() => document.querySelectorAll(".pprev .ppage").length > 1, null, { timeout: 30000 }); await p.waitForTimeout(1500);
    { const t = await p.$$eval(".pprev .ppage", ps => ps.map(x => x.textContent).join(" "));
      const rows = await p.$$eval('.pprev .ppage .rfull[data-t="stress"] tbody tr', els => els.length);
      if (shots) await p.screenshot({ path: `${shots}/report-builder.png` });
      check("the Print page has the builder under the report's sections", (await p.textContent(".pset")).includes("The report's sections") && (await p.$$(".pset .rbuild .rbrow")).length === 27);
      check("… and the printout follows it: no nozzle loads, the cases before the input, the notes, every stress row", !/\d+\. Nozzle loads/.test(t) && t.indexOf("1. Load cases") >= 0 && t.indexOf("1. Load cases") < t.indexOf("2. Input") && t.includes("2027 turnaround") && rows === sus.stresses.length, `${t.indexOf("1. Load cases")} ${t.indexOf("2. Input")} ${rows}`); }
    await p.click('.pset .rbrow[data-k="checked"] input'); await p.waitForTimeout(1500);
    check("unticking a section on the Print page takes it out of the printout", !(await p.$$eval(".pprev .ppage", ps => ps.map(x => x.textContent).join(" "))).includes("What was checked, and what was not") && (await lastOp())?.SetReport?.report?.off.includes("checked"));
    await p.keyboard.press("Escape"); await p.waitForTimeout(200);
    // Results › Report Builder opens the Print page with the builder; so does Tell Me.
    await p.click('.tabs button:text-is("Results")'); await p.waitForTimeout(150);
    await p.click('.ribbon button[title^="The report\'s sections: which print"]'); await p.waitForTimeout(500);
    check("Results › Report Builder opens Print with the report's sections", !!(await p.$(".pset .rbuild")));
    await p.keyboard.press("Escape"); await p.waitForTimeout(200);
    // A model with no nozzles does not claim nozzle checks (the Z-bend: 0.8.9 gave the header a
    // flange check).
    await open("zbend");
    await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(300);
    { const ran = (await p.textContent(".rsheet .rchecked .ran")) ?? "";
      check("what was checked does not claim checks that did not run (no nozzles, no equipment, no flanges)", ran.includes("Equilibrium") && !/nozzle/i.test(ran) && !ran.includes("Rotating equipment") && !ran.includes("Flange") && !ran.includes("Thermowell") && !ran.includes("Vessel"), ran); }
    // The choices come with the file: a model saved with its report opens with that order.
    await p.evaluate(m => { window.__openModel = { ...m, m: { ...m.m, report: { order: ["notes", "checked", "input"], off: [], notes: "From the file.", cases: [] } } }; }, fix.models.lbend);
    await p.keyboard.press("Control+o"); await p.waitForTimeout(400);
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(300); }
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(400);
    { const hs = await heads(); check("a model's report choices from its file show on open", hs[0] === "1. Your notes" && hs[1] === "2. What was checked, and what was not" && hs[2] === "3. Input" && hs[3] === "4. Load cases" && ((await p.textContent(".rsheet .rbnote")) ?? "") === "From the file.", JSON.stringify(hs)); }
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(150); }
  // 0.8.2: a repaired file lists every change in Messages, one line each, not one long toast.
  { const said = ["The anchor S-10 at node 4040 was left out: node 4040 is not in the model.", "The thermowell TW-1 had no damping ratio: 0.0005 is used.", "Element 30–40 was left out: it has no length.", "Save it under a new name: the original file is kept as it was."];
    await p.click('.ptabs button:has-text("Elements")'); await p.waitForTimeout(100);
    await p.evaluate(([m, w]) => { window.__openModel = { ...m, dirty: true, path: null, warnings: w }; }, [fix.models.lbend, said]);
    await p.keyboard.press("Control+o"); await p.waitForTimeout(400);
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(300); }
    const toast = (await p.textContent("#toast").catch(() => "")) ?? "";
    check("a repaired file's toast says how many changes and where they are", toast.includes("Opened with 3 repairs") && toast.includes("Messages") && !toast.includes("S-10"), toast);
    const lines = await p.$$eval(".msgs .msg span", els => els.map(e => e.textContent ?? ""));
    const msgs = (await p.textContent(".msgs").catch(() => "")) ?? "";
    check("Messages opens and lists every change of a repaired file, one line each", said.every(w => lines.some(l => l === w)) && msgs.includes("3 things differ"), JSON.stringify(lines.slice(-6))); }
  // N14: work recovered after a crash opens as a model does (selection, results and solve).
  { await p.evaluate(() => sessionStorage.setItem("__rec", "1"));
    await p.reload(); await p.waitForTimeout(900);
    check("the recovery dialog is offered", !!(await p.$('.dlg header:has-text("Recover unsaved work?")')));
    await p.click('.dlg button:has-text("Recover")'); await p.waitForTimeout(1200);
    const calls = await p.evaluate(() => window.__calls.map(c => c[0]));
    check("recovered work is solved and shown as a model opened is", calls.lastIndexOf("analyze") > calls.lastIndexOf("recover") && !!(await p.$(".legend3d")), calls.slice(-5).join(" ")); }


  // 0.8.2: a nozzle with a spring at its node too: the engine says which support it took as the
  // equipment connection, and the window keeps that line in Messages, by the node it names.
  { const said = "Nozzle P-101 discharge at node 10: its loads are those of the anchor (support 3) (the equipment connection). The spring (support 9) at the same node carries the pipe and is not counted in the nozzle's loads.";
    await p.evaluate(w => { window.__patchResults = r => { r.warnings = [...r.warnings, w]; return r; }; }, said);
    await open("pump"); await p.keyboard.press("F5"); await p.waitForTimeout(600);
    await p.click('.ptabs button:has-text("Messages")'); await p.waitForTimeout(150);
    const lines = await p.$$eval(".msgs .msg span", els => els.map(e => e.textContent ?? ""));
    check("which support a nozzle's loads are taken from is said in Messages, as a line of its own", lines.includes(said) && !lines.some(l => l !== said && l.includes("is not counted in the nozzle")), JSON.stringify(lines.slice(-4)));
    await p.click('.ptabs button:has-text("Elements")'); await p.waitForTimeout(100);
    await p.evaluate(() => { window.__patchResults = null; }); }
  // 0.7.24, an honest pass: a check that could not be made shows NOT CHECKED, a case whose solve did
  // not settle NOT VALID, never PASS. The engine's answer is changed in the page for this: the pump's
  // SUS does not settle, two points of EXP1 are not checked (an element past its allowables' table),
  // its nozzle is not held (not checked) and a machine on it has no allowables.
  { const pr = fix.results.pump, pm = fix.models.pump.m;
    const sus = pr.cases.find(c => c.kind === "sus"), exp = pr.cases.find(c => c.kind === "exp"), ope = pr.cases.find(c => c.kind === "ope");
    const el = pm.elements[0];
    await p.evaluate(([sid, eid, oid, elid]) => {
      window.__patchResults = r => {
        r.cases.find(c => c.id === sid).status = "not settled";
        r.cases.find(c => c.kind === "hyd").status = "stabilized";
        const e = r.cases.find(c => c.id === eid); e.unchecked = 2;
        r.unchecked = [{ element: elid, reason: "the allowable stresses of Test steel end at 350 °C, and this case is at 600 °C", cases: [e.name] }];
        const o = r.cases.find(c => c.id === oid);
        o.nozzles.forEach(z => { z.pass = null; });
        o.equipment = [{ name: "P-TEST", kind: "pump", rows: [], pass: null, missing: ["P-TEST: no allowable loads for nozzle P-101 discharge."] }];
        r.warnings = [...r.warnings, "In case SUS the supports did not settle (test warning).", "The code stresses of 1 element were not checked (test warning)."];
        return r;
      };
    }, [sus.id, exp.id, ope.id, el.id]);
    await open("pump"); await p.keyboard.press("F5"); await p.waitForTimeout(600);
    const msg = (await p.textContent("#toast")) ?? "";
    check("0.7.24: the solve message never says every check passes when something is not checked or not valid", !msg.includes("every check passes") && msg.includes("not checked: the code stresses of 1 element") && msg.includes("1 nozzle load") && msg.includes("equipment P-TEST") && msg.includes("not valid (the supports did not settle): SUS"), msg);
    await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
    await p.click('.rtabs button:text-is("Summary")'); await p.waitForTimeout(150);
    const cell = id => p.$eval(`.sumtable tr[data-case="${id}"] td:nth-child(8)`, e => e.textContent);
    const [bs, be, bo] = [await cell(sus.id), await cell(exp.id), await cell(ope.id)];
    // OPE1's flange passes, but its nozzle and machine could not be checked: incomplete, not a pass.
    check("… the summary: a case not settled is NOT VALID, one with checks not made INCOMPLETE, none PASS", bs.includes("NOT VALID") && be.includes("INCOMPLETE") && bo.includes("INCOMPLETE") && ![bs, be, bo].some(x => x.includes("PASS")), `${bs} | ${be} | ${bo}`);
    const hyd = pr.cases.find(c => c.kind === "hyd"), bh = await cell(hyd.id);
    check("… a stabilized case keeps its result, with a caution mark", bh.includes("stabilized") && !bh.includes("NOT VALID") && !!(await p.$(`.sumtable tr[data-case="${hyd.id}"] .caution[title*="light stiffness"]`)), bh);
    const unc = (await p.textContent(".rtable .uncheck")) ?? "";
    check("… the summary lists the element not checked (From–To), why, in which case, and the case not valid", unc.includes(`${el.from}–${el.to}`) && unc.includes("end at 350 °C") && unc.includes(exp.name) && unc.includes("SUS: the one-way and gapped supports and friction did not settle") && unc.includes("HYD: stabilized"), unc);
    await p.click('.rtabs button:text-is("Code stresses")'); await p.waitForTimeout(150);
    const tabs = await p.$$eval(".ctabs button", bs => bs.map(b => b.textContent));
    check("… the case tabs carry the same badges", tabs.some(t => t.startsWith("SUS") && t.includes("NOT VALID")) && tabs.some(t => t.startsWith(exp.name) && t.includes("INCOMPLETE")) && !tabs.some(t => (t.startsWith("SUS") || t.startsWith(exp.name) || t.startsWith(ope.name)) && t.includes("PASS")), JSON.stringify(tabs));
    await p.click(`.ctabs button:has-text("SUS")`); await p.waitForTimeout(150);
    { const t = (await p.textContent(".rtable")) ?? "";
      check("… a not-valid case's stress rows say NOT VALID, never PASS", t.includes("did not settle") && (await p.$$(".rtable tbody .nvalid")).length === sus.stresses.length && !(await p.$(".rtable tbody .pass")), t.slice(0, 200)); }
    await p.click('.rtabs button:text-is("Support loads")'); await p.waitForTimeout(150);
    check("… its support loads do not say the supports settled", !((await p.textContent(".rtable")) ?? "").includes("the supports settled after"));
    await p.click('.rtabs button:text-is("Nozzle loads")'); await p.waitForTimeout(150);
    await p.click(`.ctabs button:has-text("${ope.name}")`); await p.waitForTimeout(150);
    check("… a nozzle with allowables that could not be checked is NOT CHECKED", !!(await p.$(".rtable tbody .nchk")) && !(await p.$(".rtable tbody .pass")));
    await p.click('.rtabs button:text-is("Equipment")'); await p.waitForTimeout(150);
    { const t = (await p.textContent(".rtable")) ?? "";
      check("… equipment that could not be checked is NOT CHECKED, with what is missing", t.includes("P-TEST") && t.includes("NOT CHECKED") && t.includes("no allowable loads for nozzle") && !t.includes("PASS"), t.slice(0, 300)); }
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(300);
    await p.click('.tree .ttabs button:has-text("Results")'); await p.waitForTimeout(150);
    { const t = (await p.textContent(".tree")) ?? "";
      check("… the tree's Results tab names the case not valid and the element not checked", t.includes("Not valid") && t.includes("Not checked") && t.includes("1 element") && t.includes("not valid"), t); }
    await p.click('.tree .ttabs button:has-text("Model")'); await p.waitForTimeout(100);
    check("… the 3D legend says grey is not checked", ((await p.textContent(".legend3d")) ?? "").includes("grey: not checked"));
    // The report: the warnings, and what was not checked, by name; the not-valid case's tables say so.
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(400);
    { const t = (await p.textContent(".rsheet")) ?? "", not = (await p.textContent(".rsheet .rchecked .notran")) ?? "", ran = (await p.textContent(".rsheet .rchecked .ran")) ?? "";
      const hs = await p.$$eval(".rsheet .preport h3", els => els.map(e => e.textContent));
      check("… the report prints the engine's warnings in their own section", hs.some(h => /^\d+\. Warnings from the analysis$/.test(h)) && ((await p.textContent(".rsheet .rwarn")) ?? "").includes("did not settle (test warning)"), JSON.stringify(hs));
      check("… what was not checked: the case not valid, the element, the nozzle, the machine", not.includes("Not valid: SUS") && not.includes(`element ${el.from}–${el.to} not checked`) && not.includes("Nozzle loads of") && not.includes("Rotating equipment P-TEST not checked") && !ran.includes("Rotating equipment") && !ran.includes("SUS (") && ran.includes("2 not checked"), not + " | " + ran);
      check("… the not-valid case's tables carry it in their heading", t.includes("Highest sustained stresses (SUS (not valid))") && ((await p.textContent(".rsheet .uncheck")) ?? "").includes(`${el.from}–${el.to}`)); }
    // The spreadsheet: a not-valid case says so on every row; out-of-date results cannot be saved.
    await p.click('.tabs > button:text-is("Results")'); await p.waitForTimeout(150);
    await p.click('.ribbon button[title^="Chosen cases and reports"]'); await p.waitForTimeout(250);
    await p.click('.dlg button:has-text("All")'); await p.waitForTimeout(80);
    await p.click('.dlg button:has-text("Save as a spreadsheet")'); await p.waitForTimeout(250);
    { const csv = (await p.evaluate(() => window.__calls.filter(c => c[0] === "save_file").map(c => c[1]).pop()))?.data ?? "";
      const susRows = csv.split("\r\n").filter(l => l.startsWith("SUS"));
      check("… the spreadsheet marks every row of the not-valid case and lists what was not checked", csv.includes("NOT VALID: SUS") && susRows.length > 0 && susRows.every(l => l.startsWith("SUS (NOT VALID)")) && !susRows.some(l => l.includes("PASS")) && csv.includes("NOT CHECKED: element"), susRows.slice(0, 2).join(" / ")); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(200);
    // The edit's own solve is held back, so the results stay out of date while the dialog is open.
    await p.evaluate(() => { window.__patchResults = null; window.__analyzeDelay = 4000; });
    await p.click('.side button[title="Vessels"]'); await p.waitForTimeout(200);
    await p.click('.vpage h1 button:has-text("Add a vertical vessel")'); await p.waitForTimeout(150);
    await p.evaluate(() => window.__calls.push(["mark"]));
    await p.click('.tabs > button:text-is("Results")'); await p.waitForTimeout(150);
    await p.click('.ribbon button[title^="Chosen cases and reports"]'); await p.waitForTimeout(250);
    { const btn = await p.$('.dlg footer .btn.pri');
      const off = btn ? await btn.isDisabled() : false, why = btn ? await btn.getAttribute("title") : "", said = (await p.textContent(".dlg")) ?? "";
      await p.$eval(".dlg footer .btn.pri", b => b.click()); await p.waitForTimeout(200);
      const saved = await p.evaluate(() => { const i = window.__calls.findIndex(c => c[0] === "mark"); return window.__calls.slice(i).some(c => c[0] === "save_file"); });
      check("… results out of date cannot be saved as a spreadsheet: the button is off, with the reason", off && (why ?? "").includes("out of date") && said.includes("cannot be saved") && !saved, `${off} ${why} ${saved}`); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    check("… and Escape still closes the dialog", !(await p.$(".dlg .outgrid")));
    await p.evaluate(() => { window.__analyzeDelay = 0; }); await p.waitForTimeout(4200);
    // 0.8.2: case 2 governs (a higher pressure): it is marked in the cases, named, and in the report.
    await p.evaluate(() => { window.__patchTw = l => { if (l[0]) { const c = (k, pr, u, pass) => ({ case: k, from: 30, to: 40, cond: "Steam", t: 573.15 + 20 * k, pressure: pr, rho_f: 10, ratio: 0.3, vm: 1e7 * k, p_rating: 1.5e7, util: u, pass }); l[0].case = 2; l[0].from = 30; l[0].to = 40; l[0].pass = false; l[0].cases = [c(1, 2e6, 0.6, true), c(2, 2e7, 1.33, false)]; } return l; }; });
    await open("steam"); await p.waitForTimeout(300);
    await p.click('.side button[title="Instruments"]'); await p.waitForTimeout(400);
    { const rows = await p.$$eval(".twcases tbody tr", trs => trs.map(t => [t.className, ...[...t.children].map(c => c.textContent ?? "")]));
      const g = rows.find(r => r[0].includes("gov"));
      check("… the governing case 2 is marked, with its pressure and a FAIL, and case 1 passes", rows.length === 2 && g?.[1] === "2 · governs" && g?.[2] === "30–40" && (g?.[5] ?? "").includes("20") && (g?.[9] ?? "").includes("FAIL") && (rows[0][9] ?? "").includes("PASS") && ((await p.textContent(".twgov")) ?? "").includes("Case 2 on element 30–40 governs"), JSON.stringify(rows)); }
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(400);
    { const dlg = await p.$('.dlg header'); if (dlg) { await p.keyboard.press("Escape"); await p.waitForTimeout(150); } }
    check("… and the report's thermowell table names the governing case", ((await p.textContent(".rsheet .twrep").catch(() => "")) ?? "").includes("node 40, case 2 governs"));
    await p.evaluate(() => { window.__patchTw = null; });
    // A thermowell whose check could not be made in full (no fatigue limit): NOT CHECKED, with why.
    await p.evaluate(() => { window.__patchTw = l => { if (l[0]) { l[0].pass = null; l[0].missing = ["No fatigue limit: the cyclic stress is not checked."]; } return l; }; });
    await open("thermowells"); await p.waitForTimeout(300);
    await p.click('.side button[title="Instruments"]'); await p.waitForTimeout(400);
    { const tabs = await p.$$eval(".ipage .ctabs button", bs => bs.map(b => b.textContent)), t = (await p.textContent(".ipage .vright")) ?? "";
      check("… a thermowell not checked shows NOT CHECKED on its tab and its result, with what is missing", (tabs[0] ?? "").includes("NOT CHECKED") && !(tabs[0] ?? "").includes("PASS") && t.includes("No fatigue limit") && /Result.*NOT CHECKED/.test(t), JSON.stringify(tabs)); }
    await p.click('.side button[title="Report"]'); await p.waitForTimeout(400);
    { const not = (await p.textContent(".rsheet .rchecked .notran")) ?? "", rep = (await p.textContent(".rsheet .twrep")) ?? "";
      check("… and the report lists it as not checked, not a pass", not.includes("not checked: No fatigue limit") && rep.includes("NOT CHECKED"), not); }
    await p.evaluate(() => { window.__patchTw = null; });
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(150); }

  // 0.7.25: a stress found inside a straight pipe (a span's own peak) is named by where it is, not
  // by a node; and a note from an edit (a combination that lost a part) is said as itself.
  { const pr = fix.results.pump, sus = pr.cases.find(c => c.kind === "sus");
    await p.evaluate(([sid]) => {
      window.__patchResults = r => {
        const c = r.cases.find(x => x.id === sid), s0 = c.stresses[0];
        c.stresses.push({ ...s0, end: 2, at: 2.5, stress: s0.allow * 0.99, ratio: 0.99, pass: true });
        c.worst = c.stresses.length - 1;
        return r;
      };
    }, [sus.id]);
    await open("pump"); await p.waitForTimeout(700);
    const seg = pr.geom.segs[sus.stresses[0].seg], la = pr.geom.points[seg.a].label, lb = pr.geom.points[seg.b].label;
    await p.click('.tabs > button:text-is("Results")'); await p.waitForTimeout(150);
    await p.click('.side button[title="Results"]'); await p.waitForTimeout(300);
    await p.click('.page button:text-is("Summary")').catch(() => {}); await p.waitForTimeout(200);
    const txt = (await p.textContent(".page")) ?? "";
    check("a stress inside a straight pipe is named by where it is", txt.includes(`${la}–${lb} at 2500`), `${la}–${lb} | ` + txt.slice(250, 1400));
    await p.evaluate(() => { window.__patchResults = null; window.__applyNotes = ["The combination SUS+WIN mine lost OCC WIN (no longer made): it now combines the rest. Check it in Load Cases."]; });
    await p.click('.side button[title="Route"]'); await p.waitForTimeout(200);
    const cell = await p.$('.egrid tbody tr:first-child td:nth-child(4) input'); await cell.fill("3100"); await cell.press("Tab"); await p.waitForTimeout(400);
    const toast = (await p.textContent("#toast").catch(() => "")) ?? "";
    check("a note from an edit is said as itself, not as a repair", toast.includes("lost OCC WIN") && !toast.includes("Opened with repairs"), toast); }

  // 0.7.26: the spreadsheet keeps every digit; the range factor shown is the engine's; the report
  // says branch reinforcement and fitting ratings are not checked.
  { await open("pump"); await p.waitForTimeout(700);
    await p.click('.tabs > button:text-is("Results")'); await p.waitForTimeout(150);
    await p.click('.ribbon button[title^="Chosen cases and reports"]'); await p.waitForTimeout(250);
    await p.click('.dlg button:has-text("None")'); await p.waitForTimeout(80);
    await p.click('.dlg .outgrid label:has-text("EXP1") input'); await p.waitForTimeout(80);
    await p.click('.dlg button:has-text("Save as a spreadsheet")'); await p.waitForTimeout(250);
    const csv = (await p.evaluate(() => window.__calls.filter(c => c[0] === "save_file").map(c => c[1]).pop()))?.data ?? "";
    const long = csv.split(/[,\r\n]/).filter(x => /^-?\d+\.\d+$/.test(x) && x.replace(/[-.]/g, "").replace(/^0+/, "").length > 6);
    check("the spreadsheet keeps every digit the engine gave", long.length > 0, csv.slice(0, 200));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.keyboard.press("Control+p"); await p.waitForFunction(() => document.querySelectorAll(".pprev .ppage").length > 0, null, { timeout: 30000 }); await p.waitForTimeout(1500);
    const rep = (await p.textContent(".pprev")) ?? "";
    const f = fix.results.pump.range_factor;
    check("the report's range factor f is the engine's, and fitting checks are said not to be done", f > 0 && rep.includes(`f = ${String(+f.toPrecision(3))}`) && rep.includes("Branch reinforcement at tees"), `f ${f}`);
    await p.keyboard.press("Escape"); await p.waitForTimeout(200); }

  // 0.7.27: the report's basis of the analysis comes from the engine: the edition (not stated),
  // the equations, and where each material's allowables came from.
  { await open("lbend"); await p.waitForTimeout(700);
    await p.keyboard.press("Control+p"); await p.waitForFunction(() => document.querySelectorAll(".pprev .ppage").length > 0, null, { timeout: 30000 }); await p.waitForTimeout(1500);
    const rep = (await p.textContent(".pprev")) ?? "";
    const b = fix.results.lbend.basis;
    check("the report has the engine's basis: edition, equations and the allowables' source", !!b && rep.includes("Basis of the analysis") && rep.includes("edition not stated") && rep.includes("Stress intensification and flexibility") && rep.includes("typical values from the library") && rep.includes("The code edition was not stated"), rep.slice(0, 120));
    await p.keyboard.press("Escape"); await p.waitForTimeout(200); }

  // 0.7.28: your own SIFs on the element's card: typed values and the source are sent as the
  // element's sif; a SIF under 1 is refused.
  { await open("lbend"); await p.waitForTimeout(700);
    const b = fix.models.lbend.m.elements.find(e => e.comp.kind === "bend");
    const at = fix.models.lbend.m.elements.indexOf(b) + 1;
    await p.click(`.egrid tbody tr:nth-child(${at}) td.rn`); await p.waitForTimeout(300);
    await p.fill(".sifii", "2.5"); await p.press(".sifii", "Tab"); await p.waitForTimeout(300);
    const o1 = await lastOp();
    await p.fill(".sifsrc", "Test report"); await p.press(".sifsrc", "Tab"); await p.waitForTimeout(300);
    const o2 = await lastOp();
    await p.fill(".sifk", "0.5"); await p.press(".sifk", "Tab"); await p.waitForTimeout(300);
    const toastText = (await p.textContent("body")) ?? "";
    check("your own SIF and its source go to the bend's element; a factor under 1 is refused", o1?.Set?.item?.Element?.sif?.ii === 2.5 && o2?.Set?.item?.Element?.sif?.source === "Test report" && !!(await p.$(".sifk")) && toastText.includes("from 1 to 100"), JSON.stringify([o1?.Set?.item?.Element?.sif, o2?.Set?.item?.Element?.sif])); }

  // 0.7.29: the operating support loads at the hot modulus, from the engine, under the case's own.
  { await open("lbend"); await p.waitForTimeout(700);
    const h = (fix.results.lbend.hot ?? [])[0];
    const ope = fix.results.lbend.cases.find(c => c.id === h?.case);
    await p.keyboard.press("Control+p"); await p.waitForFunction(() => document.querySelectorAll(".pprev .ppage").length > 0, null, { timeout: 30000 }); await p.waitForTimeout(1500);
    const txt = (await p.$$eval(".pprev .hottbl", els => els.map(e => e.textContent).join(" | "))) ?? "";
    const head = (await p.textContent(".pprev")) ?? "";
    check("support loads show the operating case at the hot modulus with Em/Ea", !!h && h.ratio < 1 && head.includes(`${ope?.name} at the hot modulus`) && txt.includes(String(+h.ratio.toPrecision(4))), txt.slice(0, 160));
    await p.keyboard.press("Escape"); await p.waitForTimeout(200); }

  // 0.7.30: spans divided for the dynamics are named on the Modes page (from the engine's list).
  { await open("steam"); await p.waitForTimeout(500);
    const el = fix.models.steam.m.elements[0];
    await p.evaluate(id => { window.__patchResults = r => { r.divided = [[id, 4]]; return r; }; }, el.id);
    await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]'); await p.waitForTimeout(200);
    await p.click('.rtabs button:text-is("Modes")'); await p.waitForTimeout(200);
    const t = (await p.textContent(".mdivided").catch(() => "")) ?? "";
    check("Results › Modes names the spans divided for the dynamics", t.includes(`${el.from}–${el.to} into 4`), t);
    await p.evaluate(() => { window.__patchResults = null; }); }

  // 0.8.1: Instruments › Fluids: water and steam added to the model; its state from the engine.
  { await open("blank"); await p.waitForTimeout(400);
    await p.click('.side button[title="Instruments"]'); await p.waitForTimeout(300);
    await p.click('.modtabs button:text-is("Fluids")'); await p.waitForTimeout(200);
    await p.click(".fadd"); await p.waitForTimeout(400);
    const o = await lastOp();
    const txt = (await p.textContent(".fstate").catch(() => "")) ?? "";
    const st = fix.fluid_state;
    check("Instruments › Fluids adds water and steam and shows the engine's state", o?.SetFluids?.list?.[0]?.kind === "water" && txt.includes(st.phase) && txt.includes(String(Math.round(st.rho))), txt.slice(0, 120)); }

  // 0.8.3: load patterns of your own and contents per case: name a pattern, tick it in a case,
  // choose a case's contents, and put a point load in the pattern.
  { await open("lbend"); await p.waitForTimeout(300);
    const node = fix.models.lbend.m.nodes[1].num;
    await p.evaluate(n => { window.__cur = JSON.parse(JSON.stringify(window.__cur)); window.__cur.m.loads = [{ id: 777, node: n, f: [0, -1000, 0], m: [0, 0, 0] }]; }, node);
    await p.click('.tabs > button:text-is("Loads")'); await p.waitForTimeout(100);
    await p.click('.ribbon button[title="Load Cases"]'); await p.waitForTimeout(300);
    check("Load Cases has the load patterns, none yet", ((await p.textContent(".dlg .patterns")) ?? "").includes("No patterns of your own yet") && ((await p.textContent(".dlg .tbl.cases thead")) ?? "").includes("Patterns"));
    { const fills = await p.$$eval(".dlg .tbl.cases select.contents", els => els.map(e => [...e.options].map(o => o.textContent)));
      check("each sum case offers W, W empty and W full of water", fills.length >= 2 && fills.every(o => o.join("|") === "—|W|W empty|W full of water"), JSON.stringify(fills)); }
    await p.click(".dlg .addpat"); await p.waitForTimeout(250);
    check("Add a pattern sends the patterns' names, F1 new", JSON.stringify((await lastOp())?.SetPatterns?.list) === JSON.stringify([""]), JSON.stringify(await lastOp()));
    await p.fill(".dlg input.patname", "Anchor load"); await p.press(".dlg input.patname", "Tab"); await p.waitForTimeout(250);
    check("a pattern's name is sent", JSON.stringify((await lastOp())?.SetPatterns?.list) === JSON.stringify(["Anchor load"]), JSON.stringify(await lastOp()));
    const nsum = fix.models.lbend.m.cases.filter(c => c.recipe.kind === "sum").length;
    check("every sum case has a tick for F1", (await p.$$(".dlg .tbl.cases input.pat1")).length === nsum, String(nsum));
    await (await p.$$(".dlg .tbl.cases input.pat1"))[0].click(); await p.waitForTimeout(250);
    { const c0 = (await lastOp())?.SetCases?.cases?.[0]; check("ticking F1 puts the pattern in the case", JSON.stringify(c0?.recipe?.pats) === "[1]" && c0?.recipe?.w === true, JSON.stringify(c0?.recipe)); }
    check("the case says it is made of the weight and F1", ((await p.textContent(".dlg .tbl.cases tbody tr:first-child")) ?? "").includes("W + F1"));
    await (await p.$$(".dlg .tbl.cases select.contents"))[0].selectOption("empty"); await p.waitForTimeout(250);
    { const c0 = (await lastOp())?.SetCases?.cases?.[0]; check("choosing W empty sends the contents", c0?.recipe?.fill === "empty" && c0?.recipe?.w === true && JSON.stringify(c0?.recipe?.pats) === "[1]", JSON.stringify(c0?.recipe)); }
    check("the case says it is empty", ((await p.textContent(".dlg .tbl.cases tbody tr:first-child")) ?? "").includes("W (empty) + F1"));
    await (await p.$$(".dlg .tbl.cases select.contents"))[0].selectOption("water"); await p.waitForTimeout(250);
    check("choosing W full of water sends it", (await lastOp())?.SetCases?.cases?.[0]?.recipe?.fill === "water");
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.click('.ptabs button:has-text("Loads")'); await p.waitForTimeout(150);
    check("the Loads table has a pattern column, the load with the weight", ((await p.textContent(".ptable thead")) ?? "").includes("Pattern") && (await p.$eval(".ptable select.pat", e => e.value)) === "0");
    check("the pattern list names F1", (await p.$$eval(".ptable select.pat option", os => os.map(o => o.textContent))).includes("F1 Anchor load"));
    await p.selectOption(".ptable select.pat", "1"); await p.waitForTimeout(250);
    check("choosing F1 for the load sends it", (await lastOp())?.Set?.item?.Load?.pattern === 1 && (await lastOp())?.Set?.item?.Load?.id === 777, JSON.stringify(await lastOp()));
    await p.click(".ptable tbody tr"); await p.waitForTimeout(200);
    check("the Inspector says the load acts only in the cases with its pattern", ((await p.textContent(".insp")) ?? "").includes("in load pattern F1 Anchor load") && (await p.$eval(".insp select.pat", e => e.value)) === "1");
    await p.click('.ptabs button:has-text("Elements")'); await p.waitForTimeout(100); }

  // 0.8.5: the analysis status strip, the grouped pre-flight check, and the report's draft mark and hashes.
  { const modelCard = async () => { await p.click('.status .vsc button[title="Model"]'); await p.waitForTimeout(100); if (await p.$('.ttabs button:text-is("Model")')) await p.click('.ttabs button:text-is("Model")'); await p.waitForTimeout(100); await p.click(".tree .troot"); await p.waitForTimeout(150); };
    const st = () => p.evaluate(() => { const e = document.querySelector(".status .astate"); return e ? { k: e.dataset.state, t: e.textContent, c: getComputedStyle(e).color } : null; });
    check("the engine gives every model its hash, and its results the same hash", /^[0-9a-f]{12}$/.test(fix.models.lbend.hash ?? "") && fix.results.lbend.model_hash === fix.models.lbend.hash && fix.models.steam.hash !== fix.models.lbend.hash);
    check("the engine's pre-flight check comes with the model", Array.isArray(fix.models.lbend.preflight) && fix.models.blank.preflight?.[0]?.severity === "note");
    await open("blank"); await p.waitForTimeout(200);
    check("a model with no piping says so in the strip", (await st())?.k === "empty", JSON.stringify(await st()));
    // 0.8.9: the pump, whose pressure test has every limit that applies checked (its hydrotest
    // case is on); the L-bend's test is incomplete without it.
    await open("pump"); await p.waitForTimeout(200);
    await p.evaluate(() => { window.__analyzeDelay = 1500; });
    await p.keyboard.press("F5"); await p.waitForTimeout(150);
    { const s1 = await st(); check("while it solves the strip says Analyzing", s1?.k === "running" && s1.t.includes("Analyzing"), JSON.stringify(s1)); }
    await p.waitForTimeout(1900);
    { const s1 = await st(); check("a clean analysis: Completed, in green", s1?.k === "done" && s1.t.includes("Completed") && s1.c === "rgb(31, 122, 77)", JSON.stringify(s1)); }
    // An edit: Stale until the quiet analysis after it answers.
    await modelCard(); await p.click('.insp label.chk:has-text("Pressure elongation") input');
    await p.waitForTimeout(150);
    { const s1 = await st(); check("an edit makes the strip Stale (grey, not a pass colour)", s1?.k === "stale" && s1.c !== "rgb(31, 122, 77)", JSON.stringify(s1)); }
    await p.setViewportSize({ width: 1440, height: 900 });
    await p.keyboard.press("Control+p"); await p.waitForTimeout(600);
    { const t = (await p.textContent(".pprev")) ?? "";
      check("a report with results out of date is marked DRAFT, with why", t.includes("DRAFT") && t.includes("Not for issue") && t.includes("changed since the last analysis") && !!(await p.$(".pprev .pwater")), t.slice(0, 300)); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(200);
    await p.waitForTimeout(2200);
    { const s1 = await st(); check("the quiet analysis after the edit brings it back to Completed", s1?.k === "done", JSON.stringify(s1)); }
    await p.evaluate(() => { window.__analyzeDelay = 0; });
    await p.keyboard.press("Control+p"); await p.waitForTimeout(600);
    { const t = (await p.textContent(".pprev")) ?? "", h = await p.evaluate(() => window.__cur.hash);
      check("an up-to-date clean report is not a draft and gives the hashes, matching", !t.includes("DRAFT") && !(await p.$(".pprev .pwater")) && t.includes(`Model ${h} · results calculated from model ${h} (they match)`), t.slice(0, 400)); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(200);
    // A title block edit leaves the results up to date: the engine's hash says nothing the analysis reads changed.
    await modelCard();
    await p.fill('.insp .iprow:has(label:text-is("Project")) input', "Unit 5 revamp"); await p.press('.insp .iprow:has(label:text-is("Project")) input', "Tab"); await p.waitForTimeout(150);
    check("a title block edit sends one edit and leaves the results up to date", !!(await lastOp())?.SetMeta && (await st())?.k === "done", JSON.stringify(await st()));
    // Clicking the strip goes to the results' summary.
    await p.click(".status .astate"); await p.waitForTimeout(200);
    check("clicking Completed opens the Results summary", !!(await p.$(".page.results")) && (await p.$eval(".rtabs button.on", e => e.textContent)) === "Summary");
    await p.click('.side button[title="Model"]').catch(() => {}); await p.waitForTimeout(150);
    // Patched results: an element not checked, a case not valid, a failing stress.
    const solveWith = async f => { await p.evaluate(src => { window.__patchResults = eval(src); }, f); await p.keyboard.press("F5"); await p.waitForTimeout(400); await p.evaluate(() => { window.__patchResults = null; }); };
    await solveWith(`r => { r.unchecked = [{ element: r.geom.segs[0].element, reason: "no allowable stresses", cases: [r.cases.find(c => c.stresses.length).name] }]; r.cases.find(c => c.stresses.length).unchecked = 2; return r; }`);
    { const s1 = await st(); check("an element not checked: Completed with exclusions, grey", s1?.k === "excluded" && s1.t.includes("exclusions") && s1.t.includes("1 not checked") && s1.c !== "rgb(31, 122, 77)", JSON.stringify(s1)); }
    await p.keyboard.press("Control+p"); await p.waitForTimeout(600);
    { const t = (await p.textContent(".pprev")) ?? ""; check("a report with checks not made is a DRAFT and says which", t.includes("DRAFT") && t.includes("not checked: the code stresses of 1 element"), t.slice(0, 300)); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(200);
    await solveWith(`r => { r.cases[0].status = "not settled"; return r; }`);
    { const s1 = await st(); check("a case that did not settle: Not valid, amber", s1?.k === "notvalid" && s1.t.includes("Not valid") && s1.c === "rgb(138, 90, 0)", JSON.stringify(s1)); }
    await solveWith(`r => { const c = r.cases.find(c => c.stresses.length); c.stresses[0].pass = false; c.stresses[0].ratio = 1.2; return r; }`);
    { const s1 = await st(); check("a failing check: Completed with the failures counted, red", s1?.k === "fail" && s1.t.includes("1 check fail") && s1.c === "rgb(155, 44, 44)", JSON.stringify(s1)); }
    await p.keyboard.press("Control+p"); await p.waitForTimeout(600);
    check("failing checks alone do not make the report a draft", !((await p.textContent(".pprev")) ?? "").includes("DRAFT"));
    await p.keyboard.press("Escape"); await p.waitForTimeout(200);
    // The pre-flight check: the engine's issues, grouped, critical ones first, each with a way to its node or element.
    const el = fix.models.lbend.m.elements[1];
    await p.evaluate(e => { window.__cur = JSON.parse(JSON.stringify(window.__cur)); window.__cur.preflight = [
      { group: "materials", severity: "warning", text: "Carbon steel has no allowable stresses: the code stresses of its 2 elements are not checked.", node: null, element: e.id },
      { group: "supports", severity: "note", text: `Node ${e.to} is a free end: nothing holds it there.`, node: e.to, element: null },
      { group: "geometry", severity: "error", text: "The loop through node 20 does not close.", node: 20, element: null },
      { group: "cases", severity: "warning", text: "OPE1 includes the load pattern F2, which has no loads: it adds nothing.", node: null, element: null }]; }, el);
    await modelCard(); await p.click('.insp label.chk:has-text("Pressure elongation") input');
    await p.waitForTimeout(100);
    await p.evaluate(() => { window.__analyzeDelay = 5000; });
    { const s1 = await st(); check("before the analysis answers, the strip counts what the pre-flight check says to fix", s1?.k === "stale" || s1?.k === "running", JSON.stringify(s1)); }
    await p.click('.tabs > button:text-is("Analyze")'); await p.waitForTimeout(100);
    await p.click('.ribbon button:has-text("Check Model")'); await p.waitForTimeout(250);
    { const t = (await p.textContent(".dlg")) ?? "";
      const groups = await p.$$eval(".dlg .pfgroup h4", hs => hs.map(h => h.textContent));
      check("the pre-flight check puts what must be fixed first, on its own", ((await p.textContent(".dlg .pfcrit")) ?? "").includes("does not close") && t.indexOf("Must be fixed") < t.indexOf("Materials and allowables"), t.slice(0, 300));
      check("… and groups the rest in order", JSON.stringify(groups.slice(0, 3)) === JSON.stringify(["Supports", "Materials and allowables", "Load cases"]), JSON.stringify(groups));
      check("… each item about a node or element has a button to it", ((await p.textContent('.dlg .pfgroup[data-g="materials"]')) ?? "").includes(`Element ${el.from}–${el.to}`) && ((await p.textContent('.dlg .pfgroup[data-g="supports"]')) ?? "").includes(`Node ${el.to}`)); }
    await p.click('.dlg .pfgroup[data-g="materials"] button.btn'); await p.waitForTimeout(250);
    check("the button selects the element in the table and closes the list", !(await p.$(".dlg")) && (await p.$$eval(".egrid tbody tr.on input", is => is.map(i => i.value))).includes(String(el.to)) && ((await p.textContent(".ipop .insp header")) ?? "").includes("Element"), (await p.textContent(".ipop .insp header").catch(() => "")) ?? "");
    await p.click('.ribbon button:has-text("Check Model")'); await p.waitForTimeout(250);
    await p.click('.dlg .pfgroup[data-g="supports"] button.btn'); await p.waitForTimeout(250);
    check("a node's button selects the node", ((await p.textContent(".ipop .insp header")) ?? "").includes("Node"), (await p.textContent(".ipop .insp header").catch(() => "")) ?? "");
    await p.waitForTimeout(5200);
    await p.evaluate(() => { window.__analyzeDelay = 0; });
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    // A model whose analysis fails: Not solved, and the strip opens the pre-flight check with the failure.
    await p.evaluate(() => { window.__patchResults = () => { throw "The piping can move without resistance at node 20, along X: nothing holds it there."; }; });
    await p.keyboard.press("F5"); await p.waitForTimeout(400);
    await p.evaluate(() => { window.__patchResults = null; });
    { const s1 = await st(); check("an analysis that fails: Not solved", s1?.k === "failed" && s1.t.includes("Not solved"), JSON.stringify(s1)); }
    await p.click(".status .astate"); await p.waitForTimeout(250);
    check("clicking Not solved opens the pre-flight check with the failure", ((await p.textContent(".dlg")) ?? "").includes("The last analysis failed") && ((await p.textContent(".dlg header")) ?? "").includes("Pre-flight check"));
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    // A model just opened, before its analysis: Draft, with what the pre-flight check says to fix.
    await p.evaluate(() => { const o = JSON.parse(JSON.stringify(window.__cur)); o.dirty = false; o.m.name = "Opened"; o.preflight = [{ group: "supports", severity: "error", text: "Nothing holds the piping.", node: null, element: null }]; window.__openModel = o; window.__analyzeDelay = 3000; });
    await p.keyboard.press("Control+o"); await p.waitForTimeout(60);
    if (await p.$('.dlg header:has-text("Save changes?")')) await p.click('.dlg button:has-text("Don\'t save")');
    await p.waitForTimeout(80);
    { const s1 = await st(); check("a model not yet analysed: Draft, with the problems to fix counted", s1?.k === "draft" && s1.t.includes("Draft · 1 to fix"), JSON.stringify(s1)); }
    await p.waitForTimeout(3400); await p.evaluate(() => { window.__analyzeDelay = 0; }); }

  // 0.8.7: the .pcf import's preview, every change reconciled; then comparing two models.
  { await open("lbend");
    const preview = async () => {
      await p.evaluate(() => document.querySelector(".tabs .file").click()); await p.waitForTimeout(150);
      await p.evaluate(() => [...document.querySelectorAll("button")].find(b => b.textContent.trim() === "Export")?.click()); await p.waitForTimeout(150);
      await p.click('.tile:has(b:text-is("Import a piping component file"))'); await p.waitForTimeout(300);
    };
    await p.evaluate(() => { window.__pcfNext = "odd"; });
    await preview();
    const rows = await p.$$eval(".ipreview .icounts tbody tr", trs => trs.map(t => ({ w: t.dataset.what, d: t.classList.contains("differs"), c: [...t.querySelectorAll("td")].map(td => td.textContent) })));
    const row = w => rows.find(r => r.w === w);
    check("the preview counts each kind of part in the file and the model", JSON.stringify(row("Reducers")?.c) === JSON.stringify(["Reducers", "1", "1"]) && JSON.stringify(row("Supports")?.c) === JSON.stringify(["Supports", "2", "2"]) && row("Elements")?.c[1] === "–", JSON.stringify(rows));
    check("… and highlights exactly the rows that differ (open ends and the length, from the joined gap)", JSON.stringify(rows.filter(r => r.d).map(r => r.w)) === JSON.stringify(["Open ends", "length"]), JSON.stringify(rows.filter(r => r.d)));
    check("… with the lengths in the display units", (row("length")?.c[1] ?? "").includes("mm"), JSON.stringify(row("length")));
    const groups = await p.$$eval(".ipreview .pfgroup h4", hs => hs.map(h => h.textContent));
    check("every change is listed, grouped by kind", JSON.stringify(groups) === JSON.stringify(["Sizes (1)", "Read as another part (1)", "Joined (1)", "Reducers (1)"]), JSON.stringify(groups));
    const ch = await p.$$eval(".ipreview .pfgroup .finding", fs => fs.map(f => f.textContent));
    check("… each with its line in the file", ch.some(t => t.startsWith("Line 5") && t.includes("Bore 168 mm") && t.includes("6\" (168.3 mm)")) && ch.some(t => t.startsWith("Line 8") && t.includes("WIDGET")) && ch.some(t => t.includes("moved 3.2 mm")) && ch.some(t => t.startsWith("Line 14") && t.includes("modelled as concentric")), JSON.stringify(ch));
    check("… and what the file does not carry, apart", ((await p.textContent(".ipreview .assumed")) ?? "").includes("no schedule in the file, Std wall"));
    check("nothing is made while the preview is open", await p.evaluate(() => !window.__calls.some(c => c[0] === "import_pcf") && window.__cur.m.name === "A simple L-bend"));
    if (shots) await p.screenshot({ path: `${shots}/import-preview.png` });
    await p.click('.dlg footer button:has-text("Import")'); await p.waitForTimeout(400);
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(300); }
    check("Import makes the model", await p.evaluate(() => window.__calls.some(c => c[0] === "import_pcf")) && !(await p.$(".dlg")) && (await p.$$(".egrid tbody tr:not(.newrow)")).length === fix.pcf_import.m.elements.length);
    await p.click('.ptabs button:has-text("Messages")'); await p.waitForTimeout(150);
    check("… says how many changes it made", ((await p.textContent(".msgs")) ?? "").includes("with 4 changes from the file"));
    check("… and Messages keeps every change, one line each", ((await p.textContent(".msgs")) ?? "").includes("WIDGET at line 8") && ((await p.textContent(".msgs")) ?? "").includes("moved 3.2 mm"));
    await p.click('.ptabs button:has-text("Elements")'); await p.waitForTimeout(150);
    await p.evaluate(() => { window.__pcfNext = "clean"; });
    await preview();
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(300); }
    check("a clean file: the preview says there are no changes", ((await p.textContent(".ipreview")) ?? "").includes("No changes: every component was read as the file gives it") && (await p.$$(".ipreview tr.differs")).length === 0 && (await p.$$(".ipreview .pfgroup")).length === 0);
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    const n0 = await p.evaluate(() => window.__calls.length);
    await p.evaluate(() => { window.__pcfNext = null; });
    if (!(await p.$('.tile:has(b:text-is("Import a piping component file"))'))) await preview(); else { await p.click('.tile:has(b:text-is("Import a piping component file"))'); await p.waitForTimeout(250); }
    if (await p.$('.dlg header:has-text("Save changes?")')) { await p.click('.dlg button:has-text("Don\'t save")'); await p.waitForTimeout(300); }
    check("a cancelled file dialog opens no preview", !(await p.$(".dlg")) && await p.evaluate(n => window.__calls.slice(n).some(c => c[0] === "preview_pcf"), n0));
    await p.evaluate(() => { window.__pcfNext = undefined; });
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);

    // Comparing the open model with another file.
    await open("lbend");
    const ops0 = (await ops()).length;
    await p.click('.tabs > button:text-is("Analyze")'); await p.waitForTimeout(100);
    await p.click('.ribbon button:has-text("Compare With")'); await p.waitForTimeout(300);
    check("Compare With… asks the engine to compare with the file chosen", await p.evaluate(() => window.__calls.some(c => c[0] === "compare_with")) && ((await p.textContent(".dlg header")) ?? "").includes("L-bend hot.dpipe"));
    const inRows = async () => p.$$eval(".cmpinputs tbody tr", trs => trs.map(t => t.textContent));
    check("the input differences are listed largest first", (await inRows()).length === fix.comparison.inputs.length && (await inRows())[0].includes("A-30"), JSON.stringify(await inRows()));
    await p.click('.cmpgroups button[data-g="Line conditions"]'); await p.waitForTimeout(100);
    { const r = await inRows(); check("a kind's chip filters them, each value in the display units", r.length === 1 && r[0].includes("T1: 200 °C → 300 °C"), JSON.stringify(r)); }
    await p.click('.cmpgroups button:has-text("All")'); await p.fill(".cmpsearch", "cycles"); await p.waitForTimeout(100);
    { const r = await inRows(); check("… and the search finds a setting", r.length === 1 && r[0].includes("Displacement cycles: 7000 → "), JSON.stringify(r)); }
    await p.click('.cmp .dtabs button[data-tab="results"]'); await p.waitForTimeout(150);
    { const ratios = await p.$$eval(".cmpratios tbody tr", trs => trs.map(t => t.dataset.case));
      check("the results: each checked case's highest stress ratio before and after", JSON.stringify(ratios) === JSON.stringify(fix.comparison.results.ratios.map(r => r.case)), JSON.stringify(ratios));
      const sup = await p.$$eval(".cmploads tbody tr[data-item]", trs => trs.map(t => t.dataset.item));
      check("… the support loads, largest change first", JSON.stringify(sup) === JSON.stringify(fix.comparison.results.supports.map(s => s.item)), JSON.stringify(sup));
      const first = (await p.textContent(".cmploads tbody tr")) ?? "";
      check("… each with its case, part and change in the display units", first.includes("OPE1") && first.includes("FX") && first.includes("+") && first.includes(" N"), first);
      check("… and no point that changed between pass and fail", !!(await p.$(".cmpnoflip"))); }
    if (shots) await p.screenshot({ path: `${shots}/compare.png` });
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.evaluate(() => { window.__patchCompare = r => { r.results.flips = [{ case: "EXP1", at: "element 10–20 at 20", a: 0.9, b: 1.2, pass_b: false }]; r.inputs = []; r.notes = ["Cases in one model only, not compared: HYD."]; return r; }; });
    await p.click('.ribbon button:has-text("Compare With")'); await p.waitForTimeout(300);
    check("no input differences: said in words, with the engine's notes", ((await p.textContent(".cmp")) ?? "").includes("No input differs") && ((await p.textContent(".cmpnotes")) ?? "").includes("HYD"));
    await p.click('.cmp .dtabs button[data-tab="results"]'); await p.waitForTimeout(150);
    check("a point that now fails is listed and marked", ((await p.textContent(".cmpflips")) ?? "").includes("element 10–20 at 20") && !!(await p.$(".cmpflips td.bad")));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100);
    await p.evaluate(() => { window.__patchCompare = null; });
    check("comparing changes nothing in the open model", (await ops()).length === ops0);
    await open("blank");
    await p.click('.tabs > button:text-is("Analyze")'); await p.waitForTimeout(100);
    const c0 = await p.evaluate(() => window.__calls.filter(c => c[0] === "compare_with").length);
    await p.click('.ribbon button:has-text("Compare With")'); await p.waitForTimeout(200);
    check("an empty model is not compared, and says why", ((await p.textContent("#toast")) ?? "").includes("Open or make a model first") && await p.evaluate(n => window.__calls.filter(c => c[0] === "compare_with").length === n, c0));
    await p.keyboard.press("Control+k"); await p.waitForTimeout(150); await p.keyboard.type("compare");
    check("Tell Me finds Compare with another model", ((await p.textContent(".pal .pl")) ?? "").includes("Compare with another model"));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100); }

  // 0.8.8: the pressure checks: external pressure on a jacket's core and during the jacket's test,
  // the pressure test of each line condition, thick walls, and their inputs in Pipes, Materials and
  // the analysis settings.
  { await open("jacketed"); await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    await p.click('.rtabs button:text-is("Summary")'); await p.waitForTimeout(200);
    const rj = fix.results.jacketed.pressure;
    check("0.8.8: the summary has an external pressure line, incomplete (not a pass) while the code check is not made", !!(await p.$("tr.psum-ext")) && ((await p.textContent("tr.psum-ext")) ?? "").includes("INCOMPLETE"), (await p.textContent("tr.psum-ext")) ?? "none");
    check("… and the status strip says the code check was not made, never every check passes", (await p.getAttribute(".astate", "data-state")) === "excluded" && ((await p.getAttribute(".astate", "title")) ?? "").includes("external pressure checks"), (await p.getAttribute(".astate", "title")) ?? "");
    await p.click('.rtabs button:text-is("Pressure")'); await p.waitForTimeout(300);
    const rows = await p.$$(".prtab.ext tbody tr");
    check("… the Pressure tab lists every external pressure check the engine made", rj.external.length > 0 && rows.length === rj.external.length, `${rows.length} of ${rj.external.length}`);
    { const x = rj.external.find(x => x.case === 2), t = (await p.textContent(`.prtab.ext tbody tr:nth-child(${rj.external.indexOf(x) + 1})`)) ?? "";
      check("… the core under its jacket in case 2: 3.5 bar, the collapse pressures in bar, its lobes", t.includes("core") && t.includes("3.5") && t.includes(`(${x.n})`) && t.includes(String(Math.round(x.p_cr / 1e5))), t); }
    check("… the code check reads not checked (grey) without the chart factors, with the reason", (await p.$$eval(".prtab.ext td.pcode span.nchk", els => els.length)) === rj.external.length && ((await p.textContent(".pnocode")) ?? "").includes("chart factors"));
    check("0.8.9: a row whose screening passed but whose code check was not made reads INCOMPLETE, never PASS", rj.external.some(x => x.pass === null && x.screen_pass === true) && (await p.$$eval(".prtab.ext td.pres", els => els.map(e => e.textContent))).every((t, i) => rj.external[i].pass !== null || rj.external[i].screen_pass === null || (t.includes("INCOMPLETE") && !t.includes("PASS"))));
    check("… with the reason as its tooltip", ((await p.getAttribute(".prtab.ext td.pres span.nchk", "title")) ?? "").includes("code check was not made"));
    check("… the jacket's test on the empty core is listed", ((await p.textContent(".prtab.ext")) ?? "").includes("jacket test") && rj.external.some(x => x.case === 0));
    check("… no case tabs over it", !(await p.$(".ctabs")));
    check("… each line condition with a test pressure has its test", (await p.$$(".ptest")).length === rj.tests.length && rj.tests.length > 0 && ((await p.textContent(".ptest")) ?? "").includes("Minimum 1.5 P ST/S"));
    // The pump example has the hydrotest case, so the longitudinal limit comes from it.
    await open("pump"); await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    await p.click('.rtabs button:text-is("Pressure")'); await p.waitForTimeout(300);
    { const t0 = fix.results.pump.pressure.tests[0], t = (await p.textContent(".ptest")) ?? "";
      check("… the pump's test: given, minimum, the hoop and longitudinal limits from the engine, in bar", t0.long_cap !== null && t0.hoop_cap !== null && t.includes(num4(t0.given / 1e5)) && t.includes(num4(t0.required / 1e5)) && t.includes(num4(t0.hoop_cap / 1e5)) && t.includes(num4(t0.long_cap / 1e5)), t.slice(0, 400));
      check("… a limit not checked says so (no flange rating on the line, or one given)", t0.rating_cap !== null || t.includes("NOT CHECKED")); }
    // 0.8.9: the L-bend's 16 bar test with the hydrotest case turned off (the example has it; the
    // fixture's lbend_nohyd is that model, opened by File › Open): the longitudinal limit is not
    // checked, so the test reads INCOMPLETE (not PASS), with the reason as its tooltip; the rating
    // limit does not apply (no flanges or valves) and says so; the strip counts it as not checked
    // and the report is a draft.
    await p.evaluate(() => { window.__openNext = "lbend_nohyd"; }); await p.keyboard.press("Control+o"); await p.waitForTimeout(400);
    await p.evaluate(() => { window.__openNext = null; });
    await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    { const t0 = fix.results.lbend_nohyd.pressure.tests[0];
      check("0.8.9: the engine leaves the L-bend's test incomplete (hydrotest case off)", t0.pass === null && t0.flags.length === 0 && t0.not_checked.length === 1 && t0.not_checked[0].includes("hydrotest case") && (t0.info ?? []).some(x => x.includes("no rated components")), JSON.stringify(t0.not_checked));
      await p.click('.rtabs button:text-is("Summary")'); await p.waitForTimeout(200);
      { const t = (await p.textContent("tr.psum-test")) ?? "";
        check("… the summary's pressure test line reads INCOMPLETE, not PASS", t.includes("INCOMPLETE") && !t.includes("PASS"), t); }
      check("… the status strip: completed with exclusions, naming the pressure test", (await p.getAttribute(".astate", "data-state")) === "excluded" && ((await p.textContent(".astate")) ?? "").includes("Completed with exclusions") && ((await p.getAttribute(".astate", "title")) ?? "").includes("pressure test limits of 1 line condition"), (await p.getAttribute(".astate", "title")) ?? "");
      await p.click('.rtabs button:text-is("Pressure")'); await p.waitForTimeout(300);
      const h = (await p.textContent(".ptest h4")) ?? "";
      check("… the test's badge reads INCOMPLETE", h.includes("INCOMPLETE") && !h.includes("PASS"), h);
      check("… with what was not checked as its tooltip", ((await p.getAttribute(".ptest h4 span.nchk", "title")) ?? "").includes("hydrotest case"));
      { const t = (await p.textContent(".ptest")) ?? "";
        check("… the rating limit reads not applicable, said as information", t.includes("not applicable") && ((await p.textContent(".ptest .pinfo")) ?? "").includes("no rated components on this line"), t.slice(0, 600)); }
      await p.click('.side button[title="Report"]').catch(() => {}); await p.waitForTimeout(400);
      check("… and the report is a draft, saying why", ((await p.textContent(".rdraft")) ?? "").includes("pressure test limits"), (await p.textContent(".rdraft")) ?? "none"); }
    // With the hydrotest case on every limit that applies is checked: PASS (the engine's result).
    await p.evaluate(() => { window.__patchResults = r => { for (const t of r.pressure?.tests ?? []) { t.not_checked = []; t.pass = true; t.long_cap = 3e7; t.long_at = "10–20 at 10"; } return r; }; });
    await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    await p.click('.rtabs button:text-is("Pressure")'); await p.waitForTimeout(300);
    { const h = (await p.textContent(".ptest h4")) ?? "";
      check("… and a test with every limit checked reads PASS", h.includes("PASS") && !h.includes("INCOMPLETE"), h); }
    await p.evaluate(() => { window.__patchResults = null; });
    // A thick wall (the engine's result patched in): special consideration with Lamé's stresses.
    await open("lbend");
    await p.evaluate(() => { window.__patchResults = r => { const w = r.walls[0]; if (w) { w.thick = true; w.pass = false; w.special = "P/(SE) > 0.385"; w.lame = [{ r: 0.07, radial: -5e7, hoop: 1.2e8, axial: 3.5e7, vm: 1.47e8, tresca: 1.7e8 }, { r: 0.084, radial: 0, hoop: 7e7, axial: 3.5e7, vm: 6.1e7, tresca: 7e7 }]; } return r; }; });
    await p.keyboard.press("F5"); await p.waitForTimeout(500);
    await p.click('.side button[title="Results"]').catch(() => {}); await p.waitForTimeout(300);
    await p.click('.rtabs button:text-is("Minimum wall")'); await p.waitForTimeout(200);
    check("… a thick wall reads special consideration, not a plain fail", ((await p.textContent(".rtable")) ?? "").includes("SPECIAL CONSIDERATION") && ((await p.textContent(".rtable")) ?? "").includes("P/(SE) > 0.385"));
    await p.click('.rtabs button:text-is("Pressure")'); await p.waitForTimeout(200);
    { const t = (await p.textContent(".pthick")) ?? "";
      check("… with Lamé's stresses at the bore and outside in MPa", t.includes("bore") && t.includes("outside") && t.includes("120") && t.includes("147"), t); }
    check("… and the status strip counts it as not checked, never a pass", ((await p.getAttribute(".astate", "title")) ?? "").includes("special consideration") && (await p.getAttribute(".astate", "data-state")) !== "done", (await p.getAttribute(".astate", "title")) ?? "");
    await p.click('.side button[title="Report"]').catch(() => {}); await p.waitForTimeout(400);
    { const hs = await p.$$eval(".rsheet .preport h3", els => els.map(e => e.textContent));
      check("… the report has the pressure section", hs.some(h => /^\d+\. External pressure, pressure test and thick wall$/.test(h)), JSON.stringify(hs)); }
    await p.evaluate(() => { window.__patchResults = null; });
    // The inputs: the pipe's stiffeners and chart factors, the yield's source, and the settings.
    await p.click('.side button[title="Route"]').catch(() => {}); await p.waitForTimeout(200);
    await p.click('.tabs > button:text-is("Properties")'); await p.waitForTimeout(100);
    await p.click('.ribbon button[title="Pipes"]'); await p.waitForTimeout(300);
    { const f = await p.$(".dlg input.pug-a"); await f.fill("0.0002"); await f.press("Tab"); await p.waitForTimeout(250); }
    { const q = (await lastOp())?.Set?.item?.Pipe; check("0.8.8: Pipes sends the chart factor A", q?.ug28?.a === 0.0002 && q.ug28.b === 0, JSON.stringify(q?.ug28)); }
    { const f = await p.$('.dlg .iprow:has(label:has-text("Stiffener spacing")) input'); await f.fill("3000"); await f.press("Tab"); await p.waitForTimeout(250); }
    { const q = (await lastOp())?.Set?.item?.Pipe; check("… and the stiffener spacing in m", Math.abs((q?.stiffener ?? 0) - 3) < 1e-12, JSON.stringify(q)); }
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await p.click('.ribbon button[title="Materials"]'); await p.waitForTimeout(300);
    check("… Materials has the yield table, filled in", (await p.$$(".dlg .myield .ptbl tbody tr")).length > 1 && ((await p.textContent(".dlg")) ?? "").includes("check them against your material specification"));
    { const f = await p.$(".dlg input.msysrc"); await f.fill("Mill certificate 123"); await f.press("Tab"); await p.waitForTimeout(250); }
    check("… and sends its source", (await lastOp())?.Set?.item?.Material?.sy_source === "Mill certificate 123");
    await p.keyboard.press("Escape"); await p.waitForTimeout(150);
    await open("lbend");
    // The model's settings: the tree's root opens them in the Inspector card.
    await p.click(".tree .troot"); await p.waitForTimeout(200);
    { const f = await p.$("#extfs"); await f.fill("2.5"); await f.press("Tab"); await p.waitForTimeout(250); }
    check("… Analysis settings send the external pressure design factor", (await lastOp())?.SetSettings?.s?.ext_factor === 2.5);
    await p.selectOption("#testkind", "pneumatic"); await p.waitForTimeout(250);
    check("… the kind of test", (await lastOp())?.SetSettings?.s?.test === "pneumatic");
    await p.click("#testamb"); await p.waitForTimeout(250);
    check("… a test temperature of its own (from the installed one)", ((await lastOp())?.SetSettings?.s?.test_t ?? 0) > 0 && !!(await p.$('.insp .iprow:has(label:has-text("Test temperature")) input')));
    await p.click("#chapter9"); await p.waitForTimeout(250);
    check("… and high pressure service", (await lastOp())?.SetSettings?.s?.chapter9 === true);
    check("0.8.9: the Chapter IX equation factor reads 1.155 by default", (await p.$eval("#k9", e => e.value)) === "1.155");
    await p.selectOption("#k9", "1"); await p.waitForTimeout(250);
    check("… and sends 1 when chosen (check your code edition)", (await lastOp())?.SetSettings?.s?.k9 === 1 && ((await p.textContent(".insp")) ?? "").includes("check your code edition"));
    await p.selectOption("#pcode", "b31.1"); await p.waitForTimeout(300);
    check("… high pressure service and its factor are offered only under the process piping code", !(await p.$("#chapter9")) && !(await p.$("#k9")));
    await p.selectOption("#pcode", "b31.3"); await p.waitForTimeout(300);
    check("… and come back with it", !!(await p.$("#chapter9")) && !!(await p.$("#k9")));
    await p.click('.insp h4:has-text("Pressure") button.help'); await p.waitForTimeout(200);
    check("… with a help card", ((await p.textContent(".dlg")) ?? "").includes("Results › Pressure"));
    await p.keyboard.press("Escape"); await p.waitForTimeout(100); }

  check("no errors in the page", errors.length === 0, errors.join(" | "));
  await b.close(); srv.close();
  console.log(failed ? `\n${failed} UI check(s) failed` : "\nAll UI checks passed");
  process.exit(failed ? 1 : 0);
})().catch(e => { console.error(e); process.exit(1); });
