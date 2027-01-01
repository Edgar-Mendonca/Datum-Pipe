# Changelog

## 0.8.9 — 2027-01-01

A review release: everything added since 0.8.1 was reviewed independently, and what it found is fixed.

**Fixes to the pressure checks (0.8.8).**
- **High pressure wall (Chapter IX).** The equation of K304.1.2 is printed with a factor of 1.155 in the exponent in some editions of ASME B31.3 and without it in others. The factor is now a setting beside the Chapter IX option: 1.155 (the thicker wall, and the default) or 1. Check your code edition. Before, the factor was always 1, which could give a wall up to 10 % thinner than an edition with 1.155 asks for. The high pressure option now applies only under the process piping code.
- **Pressure test.** A test now passes only when every limit that applies was checked. If the yield strength is missing, or the longitudinal limit cannot be checked because the hydrotest case is off, the test reads INCOMPLETE, the status strip counts it as not checked, and the report is a draft. Before, it could read PASS. The rating limit applies only to a line with flanges or valves. ST/S is capped at 6.5 (para. 345.4.2(b)). A pneumatic test on a line with no internal design pressure no longer gets a false flag against an upper limit of 0 bar, and its test case is analysed empty instead of full of water.
- **External pressure.** Where the code check applies but was not made (no chart factors), the engine's own verdict is now incomplete, not a pass, so every part of the app reads it the same way.

**Compare With….** Now also compares the modes' support state, damping, missing mass, the wind direction and profile row by row, the spring table size by size, the response spectra and their direction factors, the harmonic load and the new factor. If two models differ in anything it does not list, it says so. Load patterns and seismic are named as everywhere else (F1–F9, SEIS).

**Examples.** Every example with a test pressure now includes the hydrotest case, so its pressure test is checked in full. The tank and header examples have example flange ratings on their valves (check yours against your flange data). The steam-jacketed example reads "Completed with exclusions" until you enter the external pressure chart factors from your code edition.

**Window.** Analyze › Analysis Settings now opens the model's settings. Before, it did nothing when the Inspector was closed or another page was showing.

**Behind the scenes.**
- A new check reads the window's and the shell's source and confirms that every command the window calls exists in the shell, is registered, and gets exactly the arguments it takes. It runs with the window checks and in CI.
- The solver's result types and its conditional supports (gaps, friction, soil and slip joints) are now in their own files. Every example's results are identical before and after.
- The basis says that a slip joint that sticks keeps its pressure thrust in the sleeve, so size anchors for thrust plus friction where the joint can slide.

## 0.8.8 — 2026-12-30

Pipe under external pressure, the pressure test, and thick-wall pipe. A new Results › Pressure tab and report section.

**External pressure.** Wherever a pipe has more pressure outside than in (vacuum, or the core of jacketed pipe with the jacket pressure outside, case by case), it is checked at its minimum wall:
- **Elastic collapse:** calculates using the von Mises equation for a cylinder between stiffeners (the lobe count is searched), or the long-tube result when no stiffener spacing is given. Ordinary supports are not stiffeners: enter the spacing of real stiffening rings on the pipe.
- **Collapse with yield and out-of-roundness:** calculates using the equations of DNV-ST-F101 (5.13–5.16), with your ovality (0.5 % to start), yield strength and design factor (3 to start). This is a screening, not a code allowable.
- **ASME B31.3 para. 304.1.3:** calculates using the equations of ASME VIII-1 UG-28(c) with the chart factors A and B you enter from your code edition for each pipe. Without them the code check reads "not checked", and the result reads incomplete, never a pass.

**Pressure test (para. 345).** For each line condition with a test pressure:
- the minimum, 1.5 P ST/S (hydrostatic) or 1.1 P (pneumatic), with the case and element that set it;
- the limits, each referred to the highest point with the water head below it taken off: the hoop yield at the bore, the longitudinal yield from the test case's own forces, and 1.5 × a flange's rating;
- for a pneumatic test, the upper end, the lesser of 1.33 P and 0.9 × the lowest limit;
- flags when the test pressure is below the minimum or above a limit, or when the minimum is above the limit. The test pressure you gave is never changed.

**Thick-wall pipe.** The minimum wall check now also asks for special consideration when P/(SE) > 0.385, as well as at t ≥ D/6. Such a wall reads "special consideration" instead of a plain fail, with the exact thick-cylinder (Lamé) stresses at the bore and outside: radial, hoop, axial, von Mises and Tresca. An option uses the high-pressure (Chapter IX) wall equation, with your Chapter IX allowables.

**Inputs.**
- **Materials:** a yield strength table, with its source. Typical values are filled in: check them against your material specification.
- **Pipes:** stiffener spacing, ovality and the UG-28 chart factors, with their source.
- **Analysis settings:** the external pressure design factor, the test kind, the test temperature and high-pressure service.

**Pre-flight check.** Warns when there is external pressure but no chart factors or yield, or a test pressure but no yield.

**Examples.** The test pressures of the L-bend, bellows, separator, steam, Z-bend and hinged examples were raised to meet 1.5 P ST/S.

Nine new benchmarks (60–68): collapse of three pipes, a published collapse example, the UG-28 arithmetic, two pressure test cases, three thick-cylinder cases and the high-pressure wall.

## 0.8.7 — 2026-12-29

Know what an import changed, and see what changed between two models.

**Import preview.** File › Import now shows what a .pcf file would make before anything is created:
- **Counts:** elbows and bends, tees, crosses and olets, reducers, valves, flanges, other in-line items, supports and open ends, in the file and in the model, with the rows that differ highlighted, and the pipe length in each.
- **Changes:** every change the import makes, grouped by kind, each with its line in the file: parts left out, parts read as another part, bores not taken exactly as given, ends joined across a small gap (with the distance), parts combined or split, eccentric reducers modelled as concentric, olets modelled as fabricated tees, bends with unequal tangents, rigid parts with no weight, a missing UNITS line. A file read exactly as given says "No changes".
- **Assumed:** what the file does not carry: the wall (Std) per size, the material, the line conditions and the kind of each support read from its name.

Import makes the model, and every change is also written to Messages, one line each. Cancel leaves the open model as it was.

**Compare With….** Analyze › Compare › Compare With… compares the open model with another .dpipe file. It is also on File › Export and in Tell Me.
- **Inputs:** every difference, largest first, in display units: elements (matched by their two nodes), supports (matched by node and tag, so a support that moved shows as moved), line conditions, pipes, materials and their allowables, settings, load cases, nozzles, point loads and the other items. Filter by kind or search.
- **Results:** both models are analysed. For each case with the same name: the highest stress ratio before and after and where, the points that changed between pass and fail, each support's and nozzle's largest load change, and the largest changes of movement. Cases in only one model are named, and if either model cannot be analysed the comparison says why.

The open model is never changed by a comparison.

## 0.8.6 — 2026-12-29

Deliverables for the civil team and the machinery vendor, and an Excel workbook.

**Support schedule.** A new Results tab and report section give the loads on the steel: each support's load on the pipe with the sign reversed, in global axes with Y up, so a load down on the steel is a negative FY. For each support, the cases with:
- the largest load down;
- the largest uplift;
- the largest horizontal load;
- the largest load along the pipe;
- the largest moment.

Each row gives all six components of that one case, so a row is one load that acts at once. Design Loads gives each component's own extreme, which must not be read as one load. Each row also gives the support's contact state (touching, open, lifted off) and friction (sticking or sliding, with its force). "Every case" lists them all.

**Equipment report.** A new Results tab and report section give each machine's nozzle loads case by case, signed in the machine's axes, with the governing case marked. For turbines and compressors they include the loads of all nozzles resolved at the reference nozzle. Each check in the governing case is listed with its allowable, its ratio and where the allowables came from (your inputs). Pass, fail or not checked comes with its reason.

**Excel workbook.** Output can save the results as an .xlsx workbook, written by the engine:
- **An Analysis sheet:** the model, its hash and the results' hash (match or not), the version, the date, the analysis status as the status strip shows it, and the draft reasons.
- **One sheet per table:** code stresses, displacements, support loads, the support schedule, design loads, nozzle loads and equipment checks.

Numbers are at full precision with units in the header. Text is always text, never a formula. The workbook is only written when the results match the open model. It is written with rust_xlsxwriter (MIT or Apache-2.0), recorded in NOTICE.

## 0.8.5 — 2026-12-29

Where the analysis stands, what to fix before it, and reports that say when they are not final.

**Status strip.** The status bar now shows the analysis at a glance: Draft (with how many problems to fix), Analyzing, Not solved, Stale, Completed (every check passes, or how many fail), Completed with exclusions (how many were not checked), or Not valid (a case that did not settle). Green, red and amber are used only for real check results, and "not checked" is grey, never green. Clicking it opens the results, or the pre-flight check when something is wrong.

**Pre-flight check.** The model checker is now a pre-flight check worked out by the engine, grouped into geometry, supports, materials and allowables, load cases, nozzles and equipment, and other. Problems that stop an analysis come first, in their own box. Each item about a node or element has a button that selects it in the 3D view and the table. New checks include:
- allowable, modulus or expansion tables ending below a line's temperature;
- a load case using a pattern with no loads;
- a pattern in no case;
- a nozzle with allowables and nothing holding it;
- equipment with none of its nozzles in the model.

**Reports marked draft, with the model's hash.** The printed report carries a DRAFT banner on its cover and a watermark on every page, with the reason, when:
- there are no results, or they are stale;
- they come from another version of the model;
- a case is not valid;
- checks were not made.

Failing checks alone do not make a draft: a final report can record a failure. The cover and the last line give the model's hash and the hash of the model the results came from, and say whether they match.

**Stale results.** Results now go stale only when an engineering input changes, not after renaming the model, editing its notes, title block, units or report. Undoing back to the analysed model makes them current again.

## 0.8.4 — 2026-12-29

Dynamics in the operating state, slip joints that stick or slide, and checks that do not depend on where the model is.

**Dynamics in the operating state.** The natural modes took every one-way rest and gapped support as touching, so a rest that lifts off in operation was wrongly stiff in the modes, the spectrum and the harmonic response. A new setting under Dynamics chooses the support state: installed (as before, the default) or as an operating case left them. Open supports then add nothing, and soil springs take the side that case pressed them to. Friction stays out. Results › Modes and the report say which state the modes are for, and how many supports were open.

**Slip joints that stick or slide.** A slip joint was solved as sliding, with a warning when it would stick. Now the contact solver decides: the joint sticks while the force through it is below its packing friction, and slides with the friction against its movement when above. Results › Expansion joints shows sticking or sliding in each case. Models with slip joints can see lower anchor loads in their cold cases (a sustained case can now stick against the pressure thrust).

**Checks that do not depend on scale or position.** The mechanism test is now relative to the model's own stiffness, so it gives the same answer whatever the units or the model's size. The equilibrium check takes moments about the middle of the model, not the origin, so a model far from the origin is judged the same. Equilibrium's moment totals now read about that point.

**Verification.** Five new benchmarks:
- 55: a cantilever with a tip rest, open or touching in the chosen state (free and propped cantilever frequencies).
- 56: a slip joint between anchors that sticks or slides by statics.
- 57: a slider on Coulomb friction between springs.
- 58: a beam with a mid-span spring against its closed-form frequency.
- 59: a model moved 1000 km giving the same results.

## 0.8.3 — 2026-12-29

Load patterns of your own, and contents per load case.

**Load patterns.** A point force or moment can now belong to a pattern of your own, F1 to F9, with a name (for example "F1 Anchor load"). Before, every point load acted with the weight. A pattern acts only in the load cases that tick it: OPE1 + F1, or F2 on its own with no weight. Loads in the usual pattern, W, still act with the weight in every case, so older files are unchanged. A warning says when a pattern's loads are in no load case. The Loads table and the Inspector set each load's pattern; Load Cases names the patterns and ticks them per case. The report lists each load's pattern.

**Contents per case.** Each load case's weight can be with the contents (as before), empty, or full of water. Before, every case had the one contents density, and only the hydrotest was full of water. So you can now add an empty sustained case, or a flooded one. The automatic cases are unchanged.

**Verification.** A new benchmark (54), checked by statics and beam theory: a pattern load acting only where ticked, alone with P/2 at each anchor and PL/8 at the ends, and the difference between operating, empty and flooded weight. Older files open with identical results; a test checks this.

## 0.8.2 — 2026-12-29

The first of the releases that finish what the audit left open.

**A nozzle's loads from its own connection.** A nozzle's loads were the sum of every support at its node, so a spring or a guide there counted as load on the equipment. Now they are the reactions of the equipment connection only: the anchor at the nozzle (on a flexible nozzle, its wall). With no anchor there, the rigid restraints stand for the equipment. Springs, hangers and constant-force supports carry the pipe and are never counted. A warning names the support taken and those left out, and a nozzle with only springs at its node is not checked. A new verification line: the nozzle's shear is the load less the spring's share (the old rule was 10 % out).

**A repaired file lists every change.** Opening a damaged or older file now names every item it left out or changed, and why. That covers supports, nozzles, loads, elements, nodes, pipes, materials, line conditions, settings, flanges, fluids, thermowells, vessels, relief valves, equipment and renumbered items, up to 20 lines of each kind and then a count. Messages lists them all and opens by itself.

**Linked thermowells in every operating case.** A thermowell at a node was checked with the first element there and operating case 1 only. Now it is checked for each element at the node and every operating case the model uses. The worst governs (a fail first, then the largest ratio to its limit), it passes only if every case passes, and Instruments lists every case with the governing one marked.

## 0.8.1 — 2026-12-28

The first of the instruments releases: fluid data for every module.

**Fluids.** Instruments has a Fluids tab: the fluids the instrument modules and the hydraulics will take their fluid from, saved with the model.
- **Water and steam**, calculated using the equations of IAPWS-IF97 (IAPWS R7-97(2012)): compressed liquid, steam, the dense region near the critical point (its density solved from the pressure), and high-temperature steam, from 0 °C to 2000 °C and up to 100 MPa; the saturation line both ways; and the viscosity of IAPWS R12-08 in its industrial form.
- **A liquid** from your data: density, viscosity, vapour pressure and critical pressure.
- **A gas** as an ideal gas with your compressibility factor: molar mass, k, Z and viscosity.

Each fluid's state at a pressure (absolute) and temperature is shown: phase, density, specific volume, viscosity, cp and k, speed of sound, enthalpy and entropy for water and steam, and the saturation pressure and temperature.

**Verification.** 80 new lines in Help › Verification: every computer-program verification value IAPWS publishes with IF97 (regions 1, 2, 3 and 5, the saturation line both ways, region 3's density back from its pressure) and with the 2008 viscosity. The coefficients were also checked against a separately written implementation over 3700 states (agreement to 1e-12).

New units: specific volume, specific enthalpy, specific heat and entropy, molar mass.

## 0.8.0 — 2026-12-28

Milestone: the qualified B31.3 scope. 0.7.27 to 0.7.30 (the basis of the analysis, your own SIF and flexibility factors, every operating case with the occasional loads, support loads at the hot modulus, spans divided for the dynamics, the validation report) were reviewed independently. No new features; what the review found is fixed:

- **A loop made in pipe that has your own factors** gave them to the four new bends, in place of the bends' higher calculated SIFs, so the bends were checked too lightly. Only the loop's last straight, which keeps the To node, has them now.
- **A component changed to another kind** (a pipe made a bend, a bend made a pipe) kept the factors given for the old one. They are cleared, and the new component starts from its calculated ones.
- **A jacketed bend's own factors** applied to the jacket's bend too; they are for the core you gave them on.
- **Support loads at the hot modulus** took their installed state from the first expansion range of the case, which in a reordered case list could be a range between two operating cases. They now always start from the installed state (SUS, or COLD with a cold spring).

The review also checked the dynamics on the divided spans against the same line divided by hand: frequencies within 0.05 %, spectrum loads within 0.1 %, harmonic within 0.5 %.

## 0.7.30 — 2026-12-28

The last step before 0.8.0: spans divided for the dynamics by the analysis itself, and a validation report.

**Spans divided for the dynamics.** The masses are lumped at the points, so a long span with no point inside it had no bending of its own in the natural modes, and 0.7.26 could only warn. Now the analysis divides such spans itself, for the dynamics only: into enough pieces (up to 16) that each piece bends faster than twice the frequencies needed (every mode asked for, the spectrum up to 33 Hz, the harmonic load's), with the span's mass spread over the new points, and finds the modes again. A span between two anchors, whose masses were all held, now has its modes. The spectrum and harmonic forces at a divided span's ends come from its end pieces, so the span's own inertia is in them. Results › Modes names the spans divided; the static analysis and your nodes are not changed. A new benchmark: a 12 m span between anchors against a beam fixed at both ends (0.8 %).

**The validation report.** Help › Verification › Save the validation report writes one printable document: what this version calculates, every benchmark solved just now against its independent reference, and what is not validated. It says plainly when a check fails.

## 0.7.29 — 2026-12-28

The third step towards 0.8.0: every operating case is checked with the occasional loads, and support loads are given at the hot modulus.

**Occasional loads with every operating case.** Wind, static seismic and relief valve thrust were added to operating case 1 only, so a hotter case 2, whose Sh is lower, was never checked with them. Now each operating case in use has its own (OPE2+WIN and OCC2 WIN, and so on; case 1's keep their names), each checked against k Sh at that case's temperature.

**Sustained with the hot supports, for every case.** With "Sustained, hot supports" on and one-way or gapped supports, there is a SUS-OPEn case for every operating case in use, at its pressure (case 1 only before).

**Support loads at the hot modulus.** The analysis uses the installed modulus, so thermal loads come out as stiff as the cold pipe. Under each operating case's support loads (Results and the report), a second table gives them at the hot modulus: the installed state's load plus the thermal part times Em/Ea, the modulus at the case's temperature over the installed one, of the pipe at the support. With one-way supports, gaps or friction it is an estimate, and the table says so.

## 0.7.28 — 2026-12-28

The second step towards 0.8.0: stress intensification and flexibility factors of your own.

**Your SIF and flexibility.** Each element's card has a box for its component's factors: the in-plane and out-of-plane SIFs, and for a bend its flexibility factor, with their source (a test, the fitting maker, your code edition's own rule). 0 keeps the calculated value; a factor is from 1 to 100. They apply to the bend, the tee at the element's To node, a reducer or flanged joint, or on plain pipe to the point at its To node (a branch fitting or a weld). The stresses use them (the sustained stress 0.75 times, at least 1, as for the calculated ones), a bend's stiffness uses your k, and the report's basis of the analysis lists each one with its source, or says that none was given. Inserting a node keeps them with the component.

**Verification.** A new line: the tee benchmark with your own SIFs, checked by hand.

## 0.7.27 — 2026-12-28

The first step towards 0.8.0, the qualified B31.3 scope: the report says what the results rest on.

**Basis of the analysis.** A new report section, from the engine: the code and the edition you give, the equations used for the sustained stress, the displacement stress range, occasional stresses, the stress intensification and flexibility factors, the minimum wall and the pressure options, and that every case uses the cold modulus. It says that the factors are the h-based expressions from Markl's fatigue tests, and that editions taking their factors from ASME B31J give other values, mostly at tees.

**Where the data came from.** Analysis settings has a Code edition field, and each material a Source of the allowable stresses. The report lists, for every material in use, where its allowables came from, or says that they are still the library's typical values (not a code's) or that no source was given. What was checked, and what was not, lists the same.

The library's material note now gives the last temperature its allowable table reaches (350 °C for carbon steel, not 371 °C).

## 0.7.26 — 2026-12-27

Dynamics and safety: the last of three releases that make every result say what it really is.

**Dynamics in the pipe's own axes.** The response spectrum and the harmonic response combined each force and moment in global axes and only then turned them into the pipe's axes, where unsigned values could cancel: a pipe at 45° pushed along itself showed no axial force. They are now combined in each pipe end's own axes, and a support's loads at a nozzle in the nozzle's axes.

**Spans too long for the dynamics.** The masses are lumped at the points, so a span with no point inside it has no bending of its own. When a span's own lowest bending is below the frequencies the analysis needs (the first mode, the spectrum up to 33 Hz, the harmonic load's), a warning names it and says how many parts to divide it into. The steam example's 6 m rack spans are divided in two (its static results are unchanged).

**A safer update.** An update is only installed with its release's own checksum list, matched to the installer's exact name; it downloads into a new folder of its own and is checked again just before it runs. (It installed without checking when a release had no checksum list.)

**Files.** A file repaired on opening opens unsaved and without its name, so saving asks for a new one and the original is kept. A wall that its mill tolerance and corrosion would use up, and two nozzles at one node, are refused.

**Outputs.** The spreadsheet keeps every digit the engine gave, writes values that are not numbers as words, and guards cells that start with a space before = + - @. The range factor f shown is the engine's own. The report says that branch reinforcement and the pressure ratings of fittings, flanges and valves are not checked.

## 0.7.25 — 2026-12-27

Stress at every point, every case: the second of three releases that make every result say what it really is.

**A span's own peak.** Code stresses were found at the ends of each element only, so a simply supported span modelled as one element showed nothing at mid-span, where its weight's moment is greatest. The forces inside every straight pipe are now found at seven points along it and carried through every range and combination; the highest sustained or occasional stress inside is reported, as "10–20 at 7500 mm", when it is above both ends'. Help › Verification: a 15 m span under 1000 N/m gives w L²/8 ÷ Z exactly, as one element or as ten.

**Every pair of operating cases.** With four or more operating cases only the hottest-to-coldest range was made; with imposed movements, several lines or one-way supports the largest range can lie between two others. The range between every pair is now made (up to 36).

**The sustained check at the hottest allowable.** SUS took Sh at case 1's temperature, so a hotter case at the same pressure was never checked against its own Sh. It now takes Sh at the hottest operating case at its pressure.

**Pressure elongation follows the pressure.** It was added to the thermal strain of the same case number, so a case with T1 and P2 took P1's growth and a pressure-only case none. It now follows each operating case's own pressure (and never enters a sustained check).

**Wind that changes with height.** Each element took its average pressure: the base force was right but the base moment of a tall vertical pipe came out up to a quarter low. Along a straight pipe the wind is now a load that changes with height, with the profile's own total and moment; Help › Verification now checks the exact statics, also with the whole height in one element (it had checked the averaging).

**Conflicting supports and combinations.** Two rigid supports holding one direction but asking for different imposed movements are refused (the last in the table won, silently). A combination's pressure takes its factors and rule (0.5 × SUS took the whole pressure), and a combination that loses a part when the load cases are built again says so.

## 0.7.24 — 2026-12-27

An honest PASS: the first of three releases that make every result say what it really is.

**Pass, fail, or not checked.** Every check now shows one of three results, and "not checked" (in grey, with the reason) is never shown or counted as a pass. A case partly checked shows INCOMPLETE. A FAIL anywhere still shows FAIL.

**Cases that are not valid.** When the one-way supports and friction of a case do not settle, the case and every range or combination built on it show NOT VALID, in amber, instead of PASS; the window no longer says its supports settled. A case solved with a light stiffness on open supports keeps its result with a "stabilized" mark.

**Allowables never past their table.** An allowable stress is no longer taken beyond the last temperature of its table (the last value was held, so 600 °C took the 350 °C value). Those points are not checked: the stress summary and the report list each element, why, and in which cases, and the 3D view draws them grey. A material with no allowables is listed the same way. A modulus or expansion table that ends below the model's temperature is warned about.

**Missing criteria are not passes.** Rotating equipment with no allowables, an allowable of 0, or none of its nozzles in the model; a thermowell with no fatigue limit, allowable or tip thickness, or outside its equations' range; and a nozzle with allowables but nothing holding the pipe there: each is NOT CHECKED, with the reason. A thermowell with no fatigue limit takes the strict frequency rule. Vacuum is warned about: the pipe's collapse under outside pressure is not checked.

**The message, the report and the spreadsheet.** The analysis message counts nozzle, equipment, flange, wall and vessel-nozzle failures each on its own, says what was not checked and which cases are not valid, and says "every check passes" only when that is so. The printed report gains a section with every warning from the analysis, and "What was checked, and what was not" counts only checks that ran in valid cases. The spreadsheet cannot be saved from out-of-date results, and labels a case that is not valid.

## 0.7.23 — 2026-12-26

The report builder.

**Your report, your way.** The stress report is made of named sections (the input, load cases, stress summary, highest stresses, support loads, design support loads, hangers, equipment, flanges, relief valves, soil, expansion joints, modes, nozzle loads, minimum wall, equilibrium, vessels, instruments and more). Results › Report Builder, the Print page and the Report page list them: tick each in or out and move it up or down. Sections number themselves in the order you choose.

**Full tables for the load cases you pick.** Tick load cases to add their movements at every point, their support loads and their code stresses at every point, over as many pages as they need.

**Contents, your notes, and what was checked.** A contents list (off unless you want it); your own notes as their own section; and "What was checked, and what was not": only the checks that actually ran on this model, with their counts and results (equilibrium, code stresses, minimum wall, nozzle loads with allowables, equipment, flanges, vessel nozzles, hangers, vessels, thermowells), and plainly what the report does not verify.

**Saved with the model.** The choices are kept in the model file, so the report prints the same next time; they undo like any edit, and they never put the results out of date.

## 0.7.22 — 2026-12-26

Modules and outputs: the last release of fixes from the audit. All 47 of its findings are now fixed.

**Vessel nozzles stay on their part.** A nozzle held its part's place in the list, so adding a shell course moved the gas outlet from the top head onto the new shell, and removing a part shifted or broke the rest. Adding, moving and removing parts now keep every nozzle on its own part; a part's nozzles go with it when it is removed, with a note.

**Vessel checks.** A wall no thicker than its corrosion allowance and under-tolerance is refused (it gave a negative MAWP). A horizontal drum's liquid head stops at its diameter. With the European rules the tables give their own test basis (1.25 and 1.43 × MAWP, Sy / 1.05). Piping loads on vessel nozzles are matched to their vessel by its place, not its name, so two vessels with one name no longer mix their results. Ring moments of inertia are in mm⁴ or in⁴.

**Spreadsheets.** The output file writes numbers with a plain minus sign and exponent, so a spreadsheet reads them as numbers (−12.5 opened as text).

**Feet and inches on the isometric.** Lengths are rounded to ⅛" before they are split into feet and inches, so 4'-0" is no longer written 3'-12", on the sheet and in the DXF and DWG.

**Thermowells.** A damping ratio of 0 is refused (it gave infinite stresses at resonance); a file without one opens with the typical 0.0005, with a note. A threaded well too short for the mounting factor's equation says so, where it failed with no reason.

**Verification and the report.** Help › Verification checks that every benchmark is there, up to the last, and no longer says the dynamic benchmarks are coming in 0.4. A report of a model with no piping no longer opens by naming a piping code.

## 0.7.21 — 2026-12-26

Import and the 3D view: the third release of fixes from the audit.

**Imported elbows that build.** An elbow's radius was worked out from the mean of its two tangents, so when a file rounded them differently by a tenth of a millimetre, one leg was too short for the bend and the whole model would not build or analyse. It now comes from the shorter tangent. The same fault stopped a skewed bend exported by Datum Pipe from coming back in.

**Every pipe size.** 22" and the sizes from 26" to 48" are read (a 30" header after a 2" branch came in as 2"). A bore written as the outside diameter, or matched to the nearest size, is named in the warnings, and so is one with no size; an inch file's bores are its nominal sizes (½" was missed).

**Supports, parts and gaps.** Support names are read by whole words, so a "STANCHION" or a "BRANCH SHOE" is no longer an anchor; springs and hangers come back as hangers for the analysis to size. Two parts over the same length (a flange and an instrument) are one rigid element with both weights, where the import stopped. Ends up to 6 mm apart are joined, with a warning, where a 1.6 mm gap cut the line in two. Co-ordinates in metres are read as metres; a cross keeps its second branch; pieces split at supports keep the file's order in the table.

**The 3D view on large models.** Zooming in close no longer cuts the pipe away. A click selects in about a third of the time: the selection no longer builds the scene and the model tree again. A click on a support's symbol selects the support (the node always won), and node numbers show on models of any size, the nearest first, without overlapping and not through pipe.

**Clearer checks.** Two bends at one node are refused with a message saying so (the analysis failed with a misleading one). A tee on a reducing run takes its stress intensification from the larger run pipe, whichever comes first in the table. A geometry error is no longer reported as an error in sizing the spring hangers.

## 0.7.20 — 2026-12-26

Edit without losing work: the second release of fixes from the audit.

**What you type is kept.** A value being typed was only sent when its field lost the focus, so Ctrl+S saved and F5 analysed the model without it, and a click on another row of the table lost it or wrote it to the other element. Every command that reads the model (save, analyse, undo, redo, print, export, open) now sends the field first and waits for it. The Inspector draws a fresh panel for each item, and the Pipes, Materials, Line conditions and Load cases dialogs keep their fields and the focus while you type: "9.53" no longer saved 9 mm. A value the model refuses goes back to the model's value, and a cell you typed in is sent before the table scrolls.

**Paste from a spreadsheet.** Rows are split on each tab, so an empty cell stays a column (From, To, blank, DY gave DX); "6,000" and "1,5" are read as numbers.

**Feet and inches.** 3'-6" and 3' 6 are 3.5 ft (they were 2.5 ft and 9 ft), −3'-6" is −3.5 ft, and .5 in and 1e+3 mm are read. In US units the Inspector shows lengths in feet, as the table does, and line conditions take typed units ("300 °F").

**Node edits keep what sits on the nodes.** Renumbering or renaming a node keeps relief valves, thermowells and the harmonic load (they were dropped), and a thermowell no longer blocks deleting or renaming its node: it stays, on its own. A node inserted in a valve keeps both parts a valve, its weight shared; an expansion joint or a reducer says to put the node next to it. A new nozzle on a node that has one keeps its links to the equipment and vessels. A mirrored copy mirrors springs and hinge pins and copies the loads.

**Saving and opening.** Saves are written whole (to a temporary file, then put in place), so a crash or a full disk can no longer leave a cut-off model. A damaged file loses only the damaged part: one support with a bad gap used to clear every support, nozzle, load and case. A file with a byte-order mark opens; an element without its From or To node is left out instead of joining node 10. Undoing back to the saved state no longer shows unsaved changes, and recovered work opens like any model.

## 0.7.19 — 2026-12-26

Trust the results: the first release of fixes from a full audit of the app.

**Guided rests with friction settle.** A rest and a guide at the same node, both with friction, never settled: each in turn took the direction along the pipe, and every case ended "did not settle after 200 solves: its results are not reliable". The supports with friction at one point now act as one contact, with their limits added. Sliding forces that swing back and forth are damped, the settling test is relative to the loads, and supports that keep changing state change one at a time. Over 1,240 random test models, the cases that did not settle went from 180 to 4, and the models that could not be analysed from 48 to 13.

**Results that are not the model's are never shown as current.** An edit made while a solve was running was marked up to date by that solve's answer, and a model opened during a solve showed the previous model's results. Every answer is now matched to the model it was asked for, and a solve asked for meanwhile runs straight after.

**Two nodes at one place stay apart.** A second line typed from the origin, or routed through another line's node, was joined to it with no warning and no tee. They are now analysed apart, with a warning to use one node number where the lines should meet.

**Combinations that drop signs, in the pipe's own axes.** SRSS, Scalar and Largest-in-size combinations put the forces together in global axes, so the torsion and bending, and the code stress, depended on which way the pipe ran (by up to 16 % at bends, either way). They now combine in each point's own axes; a combination of one case alone gives that case's stresses exactly (Help › Verification, benchmark 41).

**Node balls and symbols sized from the pipe.** On a large model the node balls, supports and load arrows were sized from the whole model, and hid small pipe completely. Each is now sized from the pipe at its own node.

**The printed report keeps every row.** A table longer than a page was cut off after the first page. Long tables now continue over as many pages as they need, with their headings repeated.

**Two checks that came out on the unsafe side.** A vessel whose shell does not end in a head took the wrong design length for external pressure (its allowable came out about four times too high), and the same length dropped its extra weight from the wind and seismic loads. A thermowell linked to a line with no contents density was checked at no load and passed. Both are fixed.

**A cold spring next to a bend** now pulls in all of its length (it was short by the part the bend takes).

## 0.7.18 — 2026-12-11

The isometric as DXF and DWG.

**Save as DXF and Save as DWG.** The Isometric tab and the buttons above the sheet save the whole isometric as a CAD drawing: every sheet side by side on an A3 frame with its title block, in millimetres, ready to open in any CAD program and finish there. The engine draws it, so it is the same drawing the window shows: pipes (rigid elements thicker), bends, valves, flanges, bellows, reducers, supports and nozzles, node numbers, dimensions, continuation notes, the north arrow, and the stress ratio and support load tags when they are switched on.

**Layers.** PIPE, COMPONENT, SUPPORT, DIMENSION, NODE, TAG, RATIO, NOTE, BORDER and TITLE, so a layer can be switched off or restyled in one go.

**Formats.** The DXF is release 12 (AC1009) text, the oldest and most widely read version. The DWG is written with the acadrust library (MPL-2.0). Both are read back by the tests: every entity on its layer, the title, the dimensions and the node numbers.

## 0.7.17 — 2026-12-11

The thermowell's full check.

**The equations of ASME PTC 19.3 TW.** A thermowell now calculates using the standard's published equations: the Strouhal number from the Reynolds number, the mounting factor for a welded or a threaded root, the stress concentration at the root and at a step, the acceptance rules for the frequency, and the shank's and the tip's pressure ratings. The natural frequency still comes from a beam model of the well's real shape, not the standard's fitted tables.

**Shear in the natural frequency.** The beam model now includes shear and rotary inertia (a Timoshenko beam). A short, thick well is less stiff than simple bending says: for the steam worked example simple bending gave a frequency 6 % too high, which is the unsafe side.

**The frequency rules.** Below 0.4 of the natural frequency; between 0.6 and 0.8 as well when the cyclic stress at the in-line resonance velocity is within the fatigue limit; below 0.8 for a light gas (Scruton number over 2.5, Reynolds number below 10⁵). Or your own limit, as before. The in-line resonance velocity and the stress there are shown.

**Stresses.** The cyclic stress combines the lift and the in-line drag, √(Sd² + Sl²), times the stress concentration, against the fatigue limit corrected by E/E_ref and the environment factor. The steady drag bending and the pressure's stresses are combined as a von Mises stress at the root (and a step) against 1.5 S.

**New inputs.** Mounting (welded or flanged with its fillet radius, threaded, or a stiffness as before), the fillet at a step, the tip's thickness, the sensor's density in the bore, E_ref and the environment factor.

**A graph of frequency over velocity.** The shedding frequency and twice it, from zero to 1.5 times the design velocity, against the natural frequency, the rule's limit and the band it rules out.

**Range of the equations.** Where a well's dimensions are outside the range the standard's equations cover, the check says so (a note, not a fail).

**Examples.** New: Thermowells: two worked examples (a tapered well in steam, a stepped well in hot water). The thermowells on their own and the steam line's TW-301 now use the full check; TW-103 is 230 mm long, so it still passes with the lower frequency.

**Older files** open with their old meaning: a stiffness mounting, your limit and your Strouhal number. Their results change a little, because the frequency now includes shear, the cyclic stress has its stress concentration, and the steady stress is now checked as a von Mises stress against 1.5 S.

**Fixed.** Opening a file showed the well picked in the last file; it now shows the first. The PASS and FAIL badges on the thermowell tabs stayed at "—" in the app, because they were drawn before the check arrived; they now follow it.

**Verified.** Benchmark 51 (20 rows): the beam's frequency with shear against the beam's own equations integrated along a short straight and a short tapered well (within 10⁻⁵ and 10⁻⁴), and the two worked examples against their published answers. These match to 0.1 % or better: the Reynolds and Strouhal numbers, the shedding frequency, the mounting factors, the fatigue limit, the steady stress and its limit, the pressure rating, the Scruton number and the bending factors G. These are within 2.5 %: the natural frequency (the standard fits it, the beam model finds it), the frequency ratio, the cyclic stress, and the in-line resonance velocity (the standard approximates it, the engine solves for it).

**Checked.** Fifteen new window checks; unit tests of the rules, the mounting factors and older files; the real app.

## 0.7.16 — 2026-12-10

Hinged, gimbal and slip joints.

**Three more kinds of expansion joint.** An expansion joint now has a kind: bellows (as before), hinged, gimbal or slip. Set it from Properties › Components (Hinged Joint, Gimbal Joint, Slip Joint), the element table, or the Inspector's Kind.

**Hinged and gimbal joints.** A hinged joint turns about its pin only, a gimbal joint about any axis across the pipe, each at its middle by the maker's angular rate; both are stiff in every other way, and their hardware carries the pressure thrust, so the anchors do not. The hinge pin points up by default (east on a vertical pipe), or along X, Y or Z.

**Slip joints.** A slip joint slides along its axis at its middle (axial rate 0: freely) and is stiff across and in bending. The pressure on its area pushes the pipe apart, and its packing's friction resists the sliding in the cases with temperature, in the direction it slides; the main anchors carry both. If the friction would hold it still, it says so.

**Results › Expansion joints.** Every joint's opening, offset and angle in each case, and a slip joint's friction, for the maker's movement limits; the report has them for every case.

**Examples.** Hinged joints in an offset (two hinged joints in a 7 m leg take two 20 m runs' growth) and a slip joint between anchors (25 kN of pressure thrust and 8 kN of friction on the anchors when hot).

**Verified.** Benchmark 50 (10 rows): a hinged joint's turn about its pin and none across it, the end movement from a force at its free end, a gimbal's turn about either axis, the hinges carrying the pressure thrust, a slip joint's thrust on its anchors, and with friction at 100 °C its anchor force, friction and closing, all by statics with the joint's rates at its middle.

**Checked.** Eleven new window checks; a test that a hinge pin along the pipe is refused and that older files' bellows open unchanged; the real app.

## 0.7.15 — 2026-12-10

The workspaces made visible: what Datum Pipe can do is now in plain sight on the first page and in the ribbon.

**New, by workspace.** File › Home's New cards are grouped as Piping (a piping model, a .pcf file, a buried line), Vessels (a vertical or a horizontal vessel), Instruments (a thermowell, with orifice plates, restriction orifices, relief valve sizing and control valve sizing shown as planned) and Checks (Verification). Each card opens its workspace ready to edit.

**Examples with filter chips.** All, Process piping, Other codes, Vessels, Instruments and Check by hand, with the search working inside a chip. A new example, Thermowells on their own: three wells without a piping model, one of them too close to resonance.

**What's new.** The update card shows this version's notes before any check for updates.

**Vessels and Instruments ribbon tabs.** Add a vessel or a thermowell, open the examples, and pick an instrument module from the ribbon. A workspace's tab opens its page, and a model tab takes you back to the model.

**The left bar.** Two labelled groups, Analysis and Modules, and it tightens on short windows so every icon shows, down to 1024 × 600. Tell Me finds the vessels and thermowells too.

**Checked.** Twenty-four new window checks; the real app.

## 0.7.14 — 2026-12-06

The response spectrum: missing mass and a spectrum for each direction.

**Missing mass.** A turned-on correction for the mass the modes found leave out: M r − Σ Γ M φ, shaken at the spectrum's rigid acceleration (its last row's) and solved statically, added to the modes' result by the square root of the sum of squares in each direction. A line whose modes take only part of its mass, or none of it along a straight run, now gets the rest at the rigid acceleration instead of losing it. The mass at a support's held point goes straight into the support and is not counted, as in the modes.

**A spectrum for each direction.** X, Y and Z can each have their own spectrum (often about two thirds of the horizontal one up and down), still times the direction's factor; the others use the common one.

**Where.** The model's Dynamics settings: Spectrum in X, Y, Z (the common spectrum or its own), and Missing-mass correction. The report states both.

**In the examples.** The steam rack's spectrum now acts up and down too, with its own spectrum, and with the correction: its ten modes take 85 % of the mass along the rack, 64 % across it and 31 % up and down.

**Verified.** Benchmark 49: benchmark 34's cantilever with one mode, a common 0.2 g and an own 0.5 g in Y: the base shear with the missing mass (the mode's 0.6131 m L and the rest of the free mass, by SRSS), the anchor's load along the pipe (the whole free mass at 0.2 g, exact), and without the correction benchmark 34's answer at the own spectrum and no load along the pipe. Every other benchmark unchanged. Engine tests for the settings and the file.

**Checked.** Six new window checks; the real app.

## 0.7.13 — 2026-12-06

Jacketed pipe.

**Jackets.** Properties › Jackets: each jacket is a pipe of the model, a material and line conditions (the heating or cooling medium's temperatures and pressures, and its density as the pipe's contents). Put one on straight pipe and bends in the element's Inspector (Jacket), or on every element at once.

**Two pipes on the same nodes.** The core and the jacket are analysed as two pipes joined at every node, as their closures and spacers hold them. When one grows more than the other, the one is stretched and the other squeezed. The jacket carries the insulation (the core's is left out), its medium fills the annulus only, and the supports, wind and soil act on it. Both are checked with the piping code's equations: the jacket's longitudinal pressure stress is that of the annulus, P (di² − dc²) / (Do² − di²), and its wall is checked under its own pressure ("jacket", "jacket bend"). Results list the jacket's points as "jacket"; the 3D view draws the jacket see-through round its core; the report lists the jackets. The .pcf file and the isometric draw the line once.

**Not checked.** The core's collapse under the jacket's pressure from outside, and the closures' own stresses: the report, the Jackets dialog and Help say so.

**Example.** A steam-jacketed sulphur line: 4" molten sulphur at 140 °C in a 6" steam jacket at 148 °C, with a warm-up case (jacket hot, core at 100 °C) that gives the largest forces between them.

**Verified.** Benchmark 48: a jacketed cantilever: the free end's growth by the stiffness-weighted strain, the axial force in the core and in the jacket, the anchor's load from both pipes, the product, the annulus and the insulation, and the core's and the jacket's pressure stresses. Engine tests for the jacket's rules, the twin segments, the file and the export.

**Checked.** Nine new window checks; the real app.

## 0.7.12 — 2026-12-04

Metric pipe sizes.

**DN 15 to DN 600.** Pipes › size has the metric sizes after the inch ones, with the metric outside diameters of steel tube (ISO 4200 and EN 10220, series 1): DN 65 is 76.1 mm where 2½" is 73.0, DN 150 is 168.3 mm, DN 450 is 457.0. The wall is a schedule of the inch size of the same DN ("DN 100 Sch 40", as metric pipe is often ordered) or your own ("DN 100 × 6.3"): type it, and the pipe keeps its DN. The metric standards' own wall series are not reproduced.

**Everywhere a size is used.** A DN size's long-radius bend is 1.5 times its inch size (DN 150: 228.6 mm, as the metric 3D elbow); the turbine and compressor nozzle criteria take its inch size; the .pcf file gives its bore as the DN.

**In the examples.** The buried hot water line is DN 200 Sch 40.

**Verified.** Benchmark 47: a DN 65 Sch 40 cantilever by beam theory on the 76.1 mm section, a DN 150 long-radius bend's radius, and the .pcf bore. Engine tests for the sizes, their walls and names.

**Checked.** Five new window checks; the real app.

## 0.7.11 — 2026-12-04

Spring hangers sized over every operating case.

**Every case.** A spring hanger's travel is now found in every operating case used, not only case 1, and the spring chosen must fit them all: its working range must take the hot load, the cold load C = H + k Δ₁ and its load in every case C − k Δ, with every case's load variation |k Δ| / H within your limit. A settlement, a start-up or an upset case can no longer push a spring past its range unseen. No size that fits every case: a constant-force support carrying H, with a warning that lists the travels.

**Cold spring.** The travel is measured from the installed state, which has the cold spring pulled in when there is one (it was measured from the unloaded shape).

**Results › Hangers** lists each case's travel and the spring's load in it, and marks the case that governs the variation. In the tank example the hanger is now checked in the settlement case too: 6.2 mm down, 1093 N, the same spring fits.

**Verified.** Benchmark 46: benchmark 18's riser and run with a second case at 100 °C: the travel by the riser's free growth, the spring chosen to fit both cases, its load in case 2 by the frame's flexibility (H + k (Δ₁ − Δ₂) / (1 + k f), exact), the governing case, and with a 5 mm cold spring in the riser the travel from the installed state. Every other benchmark unchanged. Engine tests for the choice over several cases.

**Also.** The load case tabs no longer show above the Hangers table, which is the same for every case.

**Checked.** Three new window checks; the real app.

## 0.7.10 — 2026-12-03

Up to nine operating cases.

**Nine operating conditions.** Each line can have up to nine operating temperatures and pressures (start-up, normal, upset, steam-out, standby…), and each anchor or restraint up to nine imposed movements. Line Conditions › Add an operating case shows one more (three to start); every case that is used is shown.

**The cases they make.** Each case used gets its OPE and EXP case, and a SUS case of its own where its pressure differs from case 1's. With two or three cases, the range between each pair is checked as before; with four or more, the range between the hottest and the coldest of them (the pairs would be up to 36 ranges).

**Your files.** A model saved by an earlier Datum Pipe opens as it was: its three cases, the others unused, and its hydrotest case kept (the hydrotest's number in a case's recipe moved from 4 to 10, past the operating cases; the file format is now 2). A model saved now opens only in this version or later.

**In the examples.** The boiler steam line has four: normal (300 °C, 40 bar), start-up (150 °C, 10 bar), upset (330 °C, 45 bar) and hot standby (100 °C, no pressure), with EXP3–4 between the hottest and the coldest.

**Verified.** Every benchmark gives exactly what it gave with three cases. Benchmark 45: the L-bend with cases 1, 4, 5 and 9 at 80, −20, 120 and 200 °C: each case's end loads by the hand flexibility method for its strain, the range between the hottest and the coldest by the method for the difference of their strains, and the ranges the cases make. An engine test opens a model saved with three cases and its hydrotest.

**Checked.** Six new window checks; the real app.

## 0.7.9 — 2026-12-03

The Instruments workspace, and thermowells.

**Instruments.** A new workspace on the left bar for the instruments in the line, each kind a module of its own: thermowells now; orifice plates, restriction orifices, relief valve sizing and control valve sizing are shown as planned.

**Thermowells.** A wake frequency and stress check by beam theory and the Strouhal relation:

- the vortex shedding frequency f_s = St V / B (B the tip diameter);
- the well's lowest natural frequency f_n from a beam model of its real shape (straight, tapered or stepped, hollow), with the sensor's mass at the tip, the fluid's added mass on the wetted part (Ca) and the mounting as a rotational spring;
- f_s / f_n against your limit (0.4 by default, which keeps the in-line resonance at 2 f_s below 0.8 f_n as well);
- the steady stress from the drag along the well (its largest, and where), the cyclic stress from the lift at f_s and the fluctuating drag at 2 f_s with their dynamic factors, and the hoop stress from the outside pressure by Lamé;
- the Reynolds and Scruton numbers for information, and notes when it fails, nears resonance, or reaches past the pipe's bore.

The coefficients (St, Cd, Cl, Cd′, Ca, ζ), the frequency limit, the allowable and the fatigue limit are your inputs, filled with typical values to check against your standard and material. A well stands on its own, or at a node of the piping, where it takes the line's pressure and fluid density and is drawn on the pipe in the 3D view. The report has a page for them.

**In the examples.** The steam line on a pipe rack has TW-301 at node 40: 140 mm, tapered 32 to 22 mm, in 30 m/s of steam: f_s 300 Hz, f_n 1099 Hz, ratio 0.273, it passes.

**Verified.** Benchmark 44 against beam theory: a straight well's natural frequency (the clamped-free beam), with a sensor at the tip and on a flexible mounting (each by its frequency equation, solved independently), wetted (the added-mass ratio), the shedding frequency, the steady drag stress (straight with a shielded length, and tapered), the cyclic lift stress with its dynamic factor, and Lamé's hoop stress. Engine tests: a stepped well's largest stress just past its step, and bad data refused.

**Checked.** Thirteen new window checks; the real app.

## 0.7.8 — 2026-11-28

The sustained case with the operating support states.

**Sustained, hot supports.** A one-way rest the heat lifts off carries nothing while the plant runs, so the weight it carried cold goes to the supports around it, and the sustained stress there rises. Tick Loads › Sustained, hot supports and, when the model has one-way rests or gapped supports, the cases include SUS-OPE1: weight and pressure, like SUS, solved with every one-way and gapped support as operating case 1 left it, and checked against Sh like SUS. A rest lifted off stays off; a gap that closed holds the pipe where it is; friction is left out (it comes from the thermal movement, which the sustained case does not have). SUS stays as it is, and the expansion range is still from it.

**Any case.** In Load Cases, the Range · supports column gives every sum case its own supports, or the supports as a case above it left them.

**In the examples.** The safety valve vent stack: hot, the stack's growth lifts the line off its rest; SUS-OPE1 shows the sustained ratio at 0.114 where SUS, with the rest touching, has 0.008.

**Verified.** Benchmark 43: a riser and a run whose rest lifts off at 250 °C; SUS-OPE1's support loads and worst sustained stress are those of the same model without that rest, solved on its own, and it balances.

**Checked.** Engine tests for the case, its checks and the delete; nine new window checks; the real app.

## 0.7.7 — 2026-11-28

Design support loads.

**Results › Design loads.** For each support, the largest and the smallest of each force and moment (FX, FY, FZ, MX, MY, MZ) over all the load cases, each with the case it comes from, and the largest resultant force and moment with theirs: the loads to design the steel and the foundations for, in one table for the civil team.

**Which cases.** The loads: sustained, operating (with and without the occasional loads), hydrotest and your combinations. Not the ranges (an expansion or occasional range is a difference between two states, not a load a support carries), nor the response spectrum's or the harmonic case's amplitudes, which have no signs: add the operating case to them in a combination to design for them. The table lists the cases it took.

**Everywhere it is needed.** In the printed report after the support loads, in Output (Design support loads, with each value's case), and in the Inspector's results for a support's node (its largest load and the case).

**Verified.** Benchmark 42 on the steam line: the cases taken are the seven loads, and the largest and smallest loads at a rest and the turbine's anchor, and their cases, are those found by going through the seven cases by hand.

**Security.** Two libraries the window's shell uses were updated for advisories published this week: url 2.5.9 and cookie 0.18.3.

**Checked.** Six new window checks; the real app.

## 0.7.6 — 2026-11-21

Load combinations.

**Combinations.** Load Cases › Add a combination: the results of cases above it, each times its factor, put together value by value (every movement, section force and support load) by a rule:

- **Algebraic**: the sum with signs. It balances like any case.
- **Scalar**: the sizes added.
- **SRSS**: the square root of the sum of the squares.
- **Largest in size** (with its sign), **Largest value** and **Smallest value**: envelopes of the cases.

**Checked as its kind says.** Sustained or occasional: the sustained expression on the combined section forces, with the highest pressure of its cases, against Sh or k Sh at the hottest of their temperatures. Expansion: the range expression against the allowable range. Operating: loads only. With a rule other than Algebraic each combined value is its own worst, so the stress is on the safe side, and equilibrium does not apply (the results say so).

**Kept.** Combinations stay when the recommended cases are built again (each case found by its name), and adding or changing one does not turn the automatic cases off; deleting a case takes it out of the combinations that use it.

**An example.** The steam line on a pipe rack has SUS+WIN: SUS and OCC WIN, sizes added, checked as occasional.

**Verified.** Benchmark 41: each rule worked out by hand from the cases it combines; OPE1 − SUS as an expansion combination gives EXP1's stresses; 1.0 SUS as sustained gives SUS's; an algebraic combination balances.

**Fixed.** Escape did not close a dialog once an edit had drawn its table again (the focus was lost).

**Checked.** Engine tests for keeping, checking and deleting combinations; ten new window checks; the real app.

## 0.7.5 — 2026-11-18

A better 3D model, part 3: the supports and the equipment, drawn as they are built.

**Rests, guides and line stops** are pipe shoes (the curved plate under the pipe, the web and the base plate, clear of the insulation) on a steel beam across the pipe; a guide adds its guide angles each side of the shoe, a line stop its stop plates before and after it. On an upright pipe, a riser clamp with lugs on short beams.

**Anchors** are the shoe welded down with stiffeners (on an upright pipe, a clamp with gussets on a plate). An anchor at an equipment nozzle is drawn as the nozzle.

**Restraints** are a strut with its clevis and base plate from a clamp round the pipe (two struts beside the pipe when it holds along the pipe). **Springs** are a spring can under the pipe, or in a strut. **Hangers** are a clamp, a rod and a spring can hung from a beam above; a constant-force support has its housing in place of the can.

**Equipment nozzles** are a flanged joint at the nozzle, the nozzle's neck and the equipment's body behind it, light and see-through (its shape is not in the model).

**Sized to the pipe** at each support, for the picture only. On very large models the shoes and beams are plain blocks, so the speed checks stay within their budgets (open 1441 elements with 1602 supports in about 1.7 s, an edit drawn again in about 0.9 s).

**The README's picture** is the new 3D model.

**Checked.** Two new window checks (every kind of support, level and upright; the flanged nozzle); the speed checks; the real app.

## 0.7.4 — 2026-11-18

A better 3D model, part 2: the fittings drawn as they look.

**Flanges.** A flanged joint is two flanges face to face with the gasket between them, the bolts through both and a nut on each end; welding-neck flanges have their tapered hubs, slip-on flanges a short collar.

**Valves.** A flanged gate valve: end flanges with their bolts, the body, the bonnet, the yoke, the stem and a red handwheel, upright (or sideways on a vertical line). Other rigid parts are a body between two flanges.

**Reducers, tees and bends.** A reducer has straight ends and a smooth shoulder; a welding tee is its forged body with a weld at each end; a fabricated branch shows the saddle weld where it meets the run, and a reinforced branch its curved pad. Each bend has a weld bead at both ends.

**Expansion joints.** The convolutions between two collars, and the tie rods with their lugs and nuts when the joint is tied.

**The proportions** are of the pipe's diameter, for the picture only: the analysis uses each element's length, weight and stiffness as before.

**A new example**, Cooling water header with branches: a welding tee, a reducer, a flanged joint, a reinforced branch and a gate valve in one line.

**Zoom to the pointer.** The mouse wheel zooms towards the pointer, as CAD programs do.

**Checked.** Three new window checks; the new example solves, balances in every case and goes out and back in through .pcf; the speed checks; the real app.

## 0.7.3 — 2026-11-18

A better 3D model, part 1: the light, the outlines, the floor and the view cube.

**Light.** The steel is lit as in a room: soft reflections that show the pipe's roundness, a key light from over your shoulder and a low sky light. Colours (stress ratio, movement, sizes) are less metallic so they read true.

**Outlines.** Every solid (pipe, bends, supports, nozzles, equipment) has a thin dark outline, and a fine line marks where one piece meets the next and where each bend starts and ends, as drawings show them. Insulation stays a see-through sleeve.

**The ground.** A soft shade from white at the top to light grey at the bottom (deep blue-grey in the Dark theme), and the floor grid after Datum Mesh's: large squares with small ones inside, sized to the zoom, centred under what you look at and fading out round it. The old grid is gone, and with it a wide grey band that the Linux build drew under the camera.

**The view cube.** At the top right of the 3D view, turning with the model; click a face to look from that side.

**Large models.** Over 600 pieces, the outlines and the room's reflections are left off: they cost the most to draw and show least from far off, and the speed checks stay within their budgets (open 1441 elements in 1.8 s, an edit drawn again in about 1 s).

**Checked.** Five new window checks; the real app; the Light and Dark themes.

## 0.7.2 — 2026-11-18

Speed: an edit redraws only what changed.

**One redraw per change.** An edit built the 3D view twice (once for the new model, again as its results went out of date) and a third time when the automatic analysis came back. Changes that arrive together now give one redraw.

**The pipe is kept between redraws.** The pipe's tubes and the node markers are kept from one redraw to the next: a change of colour, load case or selection makes none of them again, and an edit makes only the tubes it moved.

**Faster.** On the 1441-element speed check, an edit is drawn again, analysed and drawn with its results in about 0.85 s (it took 0.8 to 1.5 s, often over the 1.2 s budget); 0.3 s of that is the pause that waits for you to stop typing.

**Checked.** Two new window checks (one redraw per edit; no tube made again for a change of colour); the speed check; the real app.

## 0.7.1 — 2026-11-18

Fixes found in a full health check, before the next features.

**The view no longer turns dark by itself.** Since 0.6.4 the 3D view switched to a navy ground whenever results were coloured, and with Auto-analyze on that happened as soon as the model was finished. The view now follows the theme only: Light, Dark, or Auto (which follows Windows), set at the top right.

**A graphics card reset no longer leaves the view black.** After a driver update, sleep or a reset of the graphics, the view is drawn again; if the graphics do not come back by themselves within 3 seconds, the view is made again from nothing (noted in Messages).

**The analysis message says what fails.** It said "Highest stress ratio 0.494: 6 checks fail" when every code stress passed and the 6 were nozzle loads. Each kind of check is now counted on its own: "every code stress passes; 6 nozzle load checks fail."

**A message goes with its model.** The last model's message no longer stays over the next model you open.

**Fit keeps the model clear of the Inspector card.** The picture is centred in the part of the view the card leaves free, so the far end of the model is no longer hidden under it.

**Checked.** Seven new window checks; the real app.

## 0.7.0 — 2026-11-09

The new window, finished.

**The stage.** Since 0.6.1 the window has been rebuilt to the approved mock-ups, after Datum Mesh and the Datum family's design: the workflow bar down the left (no numbers; each finished step green), the model tree with counts, a filter and a Results tab, the Inspector as a card over the 3D view, the bar above the view (case, colour by any result or property, solid or centre line, the views), results on a dark ground with the legend as a card, a node's results in its card, Next Overstress, the player, graphs along the route, the bottom panel's tables (nodes, supports, loads), Paste from Excel, Messages and the solver log, File › Home with the examples in folders and a search, Check Model, and Output to a spreadsheet.

**Reviewed.** Every step with the full checks and in the real app; over sixty new UI checks. Help has a card for the window as a whole, and the README's picture is the new window.

**Fixed.** The load cases' Kind column was cut short ("Operatin").

**Next.** 0.8: load combinations, a sustained case with the operating support states, more operating cases, other pipe size standards and jacketed pipe.

## 0.6.8 — 2026-11-09

The new window, step 8: output to a spreadsheet.

**Output.** Results › Output writes the load cases and reports you tick (code stresses, movements, support loads, nozzle loads) to one spreadsheet file (CSV, which Excel opens), in the units shown, each report a block with its own heading row. Cells that would start like a formula are kept as text.

**Fixed.** A new, empty model's 3D view was black (since 0.6.4, the ground was set only once there was pipe to draw); it is light again, with a check that reads the view's colour. The Results ribbon had grown too wide and cut its labels; the new button is called Output.

## 0.6.7 — 2026-11-09

The new window, step 7: File › Home and the model checker.

**File › Home.** New has five tiles: a piping model, from a .pcf file, a pressure vessel, a buried line (with a soil ready) and Verification. The examples are in folders (Process piping, Other codes, Vessels, Check by hand) with a search across their names and descriptions; Roadmap is a wide link below them; recent models and the updates card are where they were.

**Check Model.** Analyze › Check Model lists in one place what is wrong or worth a look, each with Show to go to it: the geometry's errors and warnings, nothing holding the piping, free ends (fine for an open end; a relief valve's open end is not counted), materials without allowable stresses, the last analysis's failure or warnings, and results out of date.

**Fixed.** Analyze › Dynamics still showed Natural Frequencies and Response Spectrum as planned for 0.4, though both arrived in 0.4.1 and 0.4.3; they now open the dynamics settings. Loads › Uniform Load with nothing selected said it was coming "in this release"; it says to select an element.

## 0.6.6 — 2026-11-09

The new window, step 6: graphs.

**Graphs along the route.** The bottom panel has a Graphs tab: the stress ratio (with the allowable as a dashed line at 1) or the movement along the route in the case shown, piece by piece in the order of the elements with the nodes marked below, and the worst value labelled.

**Material curves.** The Materials dialog draws the modulus, the mean expansion and the allowable stress against temperature beside their tables, so a mistyped value stands out.

**Fixed.** The graph first drew the pieces in the analysis's own order, which puts bends last; it follows the route, with a check.

## 0.6.5 — 2026-11-09

The new window, step 5: results you can click, and the player.

**Click a node to read its results.** A node's card now has Results here: its movement east, up and south and in total, the stress and allowable at its pipe ends with the ratio and PASS or FAIL, the stress intensification factors, and the load on each support there, in the case shown (pick another in the bar above the view).

**Next Overstress.** Results › Next Overstress selects the next overstressed point, worst first, in its own case, and says which it is (1 of 6…); press again for the next.

**The player.** A bar over the results plays the deformed shape (or the mode shown) in a loop: play and pause, back to the still shape, and the speed (0.5, 1 or 2 times).

**Fixed.** The card covered the view buttons in the bar above the view; it now opens below the bar. The player's speed buttons were white on the dark ground.

## 0.6.4 — 2026-11-09

The new window, step 4: the bar above the view and colour by.

**The bar above the 3D view.** The load case the view shows, what the pipe is coloured by, Solid or Centre line, and the standard views and Fit now sit in one bar above the view (they were spread over the ribbon and the corner of the view).

**Colour by.** Stress ratio (as before), Movement (each piece by how far it moves in the case, with the largest), Pipe size, Material, Line conditions, Temperature (case 1, cold to hot) or Buried or not, each with its own legend; Plain draws steel grey. Property colours use the family's colour-blind-safe set.

**Results on a dark ground.** A result on the pipe (stress ratio or movement) is drawn on a dark ground with a faint grid, and its legend becomes a dark card in the view, so the colours stand out.

**Centre line.** The pipe can be drawn as its centre line, a thin rod, to see a dense model's route.

## 0.6.3 — 2026-11-09

The new window, step 3: tables and paste from Excel.

**Tables in the bottom panel.** Beside Elements, the panel has Nodes (every node's position east, up and south, and what is at it: supports, nozzles, loads), Supports (tag, kind, node, gap, friction and stiffness, typed into in place) and Loads (each point load's node, force and moment, typed into in place). A click on a row selects it in the 3D view and opens its card.

**Paste from Excel.** The Elements tab has Paste from Excel: copy rows from a spreadsheet and paste them, DX, DY, DZ in the shown length unit (each row continues from the last element) or From, To, DX, DY, DZ. The new elements take the last element's pipe, material and line conditions; headings and rows that are not numbers are left out and said in Messages. They are added as one edit, so one Undo takes them away.

**Fixed.** In the new Nodes table a node at a bend showed a point on the bend's arc instead of its corner; it shows the corner (the model's node), with a check.

## 0.6.2 — 2026-11-09

The new window, step 2: the model tree and the Inspector card.

**The model tree.** A tree beside the workflow bar lists everything in the model with its count: elements and nodes; pipes, materials and line conditions; supports, nozzles, equipment, point loads, wind and seismic, relief valves, soils, flange checks and load cases; dynamics, vessels and the settings. Elements, supports, nozzles and loads open into rows; a click on a row selects it, a click on a group opens its dialog. A filter box at the top leaves only the rows that match (a node, a tag, a kind). The tree's Results tab shows what was solved, each case's worst stress ratio and where, the equilibrium and minimum-wall checks and the lowest natural frequency, and the way to the tables and the report.

**The Inspector as a card.** The Inspector now opens as a card over the 3D view when you pick something, so the view keeps the window's width; × or Esc closes it. The model's own settings open from its name at the top of the tree.

## 0.6.1 — 2026-11-09

The new window, step 1: the workflow bar and Messages.

**The workflow bar.** The bar down the left now follows the work: Route, Pipes, Supports, Loads, Analyze, Results and Report, then Isometric and Vessels. Each step's icon turns green once it is done; a click opens its ribbon tab and view. The first two ribbon tabs are now called Route and Properties.

**Messages and the solver log.** The panel at the bottom has tabs: Elements (the table, as before), Messages and Solver log. Messages keeps everything the window tells you with its time: each edit, each analysis, every warning and note, so a pop-up that vanished can be read again; a count on the tab says how many warnings came in since you last looked. The solver log has a line for every solve: the cases, the equations, how long it took, and the cases where supports or soil needed several solves to settle.

**The title bar** says what the file is: its piping code, its units, how many elements and supports, and whether it is analysed or its results are out of date.

## 0.6.0 — 2026-11-02

More codes, complete.

**The stage.** Since 0.5.1: cold spring with its installed case; a choice of piping code (the process piping code, the power piping code or the European piping standard) with the occasional factor as an input; buried pipe on soil springs that yield at the soil's ultimate resistance; and the European rules for vessel cylinders, spheres, hemispherical heads and cones, with its test pressure. Two new examples show them: boiler steam to a header on the power piping code, and a buried hot water line.

**Reviewed.** Every step with the full checks: 108 benchmark checks, the unit tests by hand, the UI checks and the real app. The random-model test now also runs every piping code and cold springs, and the random vessels both sets of vessel rules.

**Fixed.** Insert Node on a pipe with a cold spring gave both new parts all of it, doubling the cut; it is now shared in proportion. The expansion loop wizard put the cold spring on its bends, which cannot have one, so the edit was refused; it now goes to the loop's last straight. Each has a test.

**Not yet.** The European rules for torispherical and ellipsoidal heads (they keep the default rules, and the results say so).

## 0.5.5 — 2026-11-02

European vessel rules.

**A choice of rules for each vessel.** The Vessels page has Rules for shells and heads: the default thin-shell rules (as before) or the European unfired pressure vessel standard (EN 13445-3). With the European rules, cylinders are calculated using its equation e = P Di / (2 f z − P), spheres and hemispherical heads e = P Di / (4 f z − P), and cones e = P Dk / ((2 f z − P) cos α), with the MAWP from the same equations; the hydrostatic test pressure is the larger of 1.25 Pd × f20/fd and 1.43 Pd, and the test's membrane stress is limited to the yield strength / 1.05. Torispherical and ellipsoidal heads keep the default rules for now, and the results say so. The design stress f is your input from the standard's rules for the material.

**Verification.** A new benchmark: the vertical separator V-101 by the European rules, its shell thickness, MAWP and test pressure by hand (108 checks), and a unit test of each equation.

**Also in this release: buried pipe (0.5.4).** Its own installer could not be published (the release service was down), so it comes with this one: soils for buried pipe under Loads › Soils, Buried in on each element, soil springs that yield at the soil's ultimate resistance, Results › Soil, and the example Buried hot water line. The notes are under 0.5.4 below.

## 0.5.4 — 2026-11-02

Buried pipe.

**Pipe in the ground.** Loads › Soils keeps the soils of the model: the depth to the pipe's centre line, unit weight, friction angle, cohesion, the pipe surface's friction and adhesion factors, and the movements at which the soil yields. Choose a soil for any element under Buried in in its Inspector. The analysis then puts soil springs at both ends of every buried segment for half its length: along the pipe, across it, and up and down. Each is elastic up to the soil's ultimate resistance and then yields at it, so a long hot line slides through the soil near its bends and ends and is held fully further in. The resistances come from classical soil mechanics: along, the friction of the earth pressure at rest; across, the Rankine passive and active pressures; up, the soil block above the pipe and the shear on its sides; down, the bearing capacity. You can give your own instead. The soil's force at every buried point, and where it has yielded, is in Results › Soil and counts in the equilibrium check; the soil's stiffness is in the natural modes; buried pipe has no wind; and the 3D view draws buried pipe earth-coloured. Take every soil value from the site's soil report.

**Example.** Buried hot water line: 8" at 90 °C, 60 m in sand rising at a bend to a pump-house wall; the soil yields at 21 of its 30 points when hot.

**Verification.** A new benchmark with two checks: a long buried pipe pushed sideways at its end against Hetényi's beam on an elastic foundation, and a long heated pipe's free end against the classical sliding-friction result F² / (2 EA f) (105 checks). The random-model test now also buries every other element on some models, and every case must still balance.

## 0.5.3 — 2026-11-02

European piping standard.

**A third piping code.** Analysis settings › Piping code now also offers the European piping standard (EN 13480-3). With it the stresses are calculated using its equations: the sustained stress σ1 = p Do / 4en + 0.75 i MA / Z (0.75 i at least 1), the sustained plus occasional stress against k fh (k your input, 1.2 filled in), and the displacement stress range σ3 = i MC / Z against fa = U (1.25 fc + 0.25 fh); with the liberal option, its alternative σ1 + σ3 ≤ fh + fa. The minimum wall uses its equation e = p Do / (2 f z + p). The material's allowable table is the design stress f, your input from the standard's rules for the material; check every factor against the edition you work to.

**Verification.** A new benchmark: a heated L-bend at 10 MPa with the European standard, its design thickness and the alternative range allowable at the anchor by hand (102 checks).

## 0.5.2 — 2026-11-02

Power piping code.

**A second piping code.** Analysis settings has a Piping code choice: the process piping code (ASME B31.3, as before and the default) or the power piping code (ASME B31.1). With the power piping code the stresses are calculated using its equations: the sustained stress P Do / 4t + 0.75 i M / Z (0.75 i at least 1, M the resultant moment with torsion; Datum Pipe also adds the axial force over the area, which the equation's older form leaves out), the occasional stress as the sustained stress plus that of the occasional loads, and the displacement stress range i Mc / Z, with one stress intensification factor at each point (the larger of the in- and out-of-plane values from the same flexibility characteristic). The minimum wall, hoop stress, allowable range and liberal allowance use the same forms in both codes. Allowables stay your inputs.

**Occasional factor.** The factor on the hot allowable for occasional loads is now an input next to the code: 1.33 is usual for process piping, 1.15 or 1.2 for power piping by how long the load acts. Choosing a code fills in its usual value; check it against your code edition. The results, help and report show the factor and name the code in use.

**Example.** Boiler steam to a header: 6" Sch 80 at 300 °C and 40 bar with wind, checked with the power piping code (sustained 0.42, range 0.33, wind 0.44 of their allowables).

**Verification.** A new benchmark: a cantilever with an arm, so the root carries both bending and torsion, under pressure, against the power piping sustained equation by hand, and the new example's equilibrium (100 checks).

## 0.5.1 — 2026-11-02

Cold spring.

**A pipe made short on purpose.** Straight pipe has a new input in the Inspector, Cold spring: the length it is made short by and pulled together at installation. It acts as an imposed shortening of that element. The load cases follow it: a new case COLD is the installed state with the cold spring pulled in (weight, pressure and the cold spring), so its support and nozzle loads are the cold loads; the operating, occasional and hydrotest cases include it; the sustained case does not (its stress is weight and pressure only); and the expansion range is taken from COLD, so the stress range is the same as without it, as the piping codes give no credit for cold spring in the range. The hot loads on anchors and nozzles go down, the cold ones up. Load Cases has a Cold spring column for your own cases; the report lists each element's cold spring.

**Verification.** A new benchmark: a straight pipe between anchors made 3 mm short, installed and hot, against Hooke's law (98 checks). A worked test checks on an L-bend that the hot reactions are those without the cold spring plus the installed ones, and that the stress range does not change.

## 0.5.0 — 2026-11-01

The dynamics stage, complete.

**Dynamics in Datum Pipe.** Since 0.4.1 the analysis can find the piping's natural frequencies and mode shapes, with the mass each mode moves, and draw each mode moving in the 3D view; put a response spectrum on the modes, combined by CQC and checked as an occasional load (OCC SPEC); and give the steady response to a force at a frequency with damping (HARM). The steam rack example shows all three.

**Reviewed.** Every dynamics step with the full checks: 96 benchmark checks (three for dynamics, each against classical theory), the unit tests, the UI checks and the real app. A new test checks that a harmonic load at 0 Hz gives the static deflection whatever the number of modes, that its response grows in step with the load, and that at resonance it stays finite and near 1/(2ζ) of the static; the random-model test now also runs modes, a spectrum and a harmonic load on a quarter of its 80 models.

**Fixed.** The printed report now has the dynamics inputs (modes, damping, spectrum, harmonic load), the natural modes table and HARM's support loads, which were missing.

## 0.4.4 — 2026-11-01

Harmonic response.

**A load at a frequency.** Under Dynamics in Analysis settings, Harmonic load takes a force and moment amplitude at one node and a frequency, for a pulsation or a machine's out-of-balance. With the natural modes found, the steady response is the static response plus each mode's dynamic part, u = K⁻¹F + Σ φ (φᵀF) [1/(ω² − Ω² + 2iζωΩ) − 1/ω²], with the damping ratio. The result is the case HARM: the amplitudes of the movements, section forces and support loads. Its values are amplitudes without signs, so equilibrium does not apply to it, and it is not stress-checked (judge its forces and movements against your own vibration limits). If no modes are asked for, a warning says the harmonic load needs them.

**Fixed.** Results › Summary showed an equilibrium figure for OCC SPEC; it now says not applicable, as the Equilibrium table does. A nozzle with allowables is not marked pass or fail in HARM, whose loads are amplitudes.

**Example.** The steam rack example has a 500 N sideways pulsation at the corner 60 at 12 Hz (example values): case HARM moves at most 0.37 mm.

**Verification.** A new benchmark: a heavy mass on a cantilever driven at half its natural frequency, against the one-degree-of-freedom amplitude (96 checks).

## 0.4.3 — 2026-11-01

Response spectrum.

**A spectrum on the modes.** Under Dynamics in Analysis settings, Response spectrum takes the acceleration (g) against frequency from the site's seismic study, a factor for X, Y and Z, and the damping ratio. With the natural modes found, each mode's response in each direction is φ Γ Sa(f) / ω², giving its displacements, section forces and support loads; the modes are combined by the complete quadratic combination (CQC) with the damping, the directions by the square root of the sum of squares. The result is the case OCC SPEC, checked as occasional: the sustained stress plus its stress, against 1.33 Sh; its support loads, nozzle loads and displacements are in the results like any case. A combined spectrum has no signs, so the equilibrium check says it does not apply to it.

**Example.** The steam rack example has a horizontal spectrum (example values) on its ten modes: OCC SPEC at 0.46 of its allowable.

**Verification.** A new benchmark: a cantilever's base shear in a flat spectrum with one mode, against the classical 0.6131 of its mass (95 checks).

## 0.4.2 — 2026-11-01

Modes in the 3D view.

**See each mode move.** Results › Modes has a Show button on every mode: the 3D view draws that mode's shape swinging about the still position, with the still centreline dashed, and the legend names the mode and its frequency with a Stop button that goes back to the load case. Colours by stress ratio are off while a mode is shown (a mode's size has no meaning, so it is drawn at a fixed share of the model).

**Help.** Natural modes has the steps.

## 0.4.1 — 2026-11-01

Natural frequencies and mode shapes: the first step of dynamics.

**Natural modes.** Set how many modes to find under Dynamics in Analysis settings and analyze: Results › Modes lists each mode's frequency and period, the share of the moving mass it carries in X, Y and Z, and the running totals. The modes use the analysis's own stiffness with the mass of the pipe, its contents, insulation, rigid parts and expansion joints lumped at the points; one-way rests and gaps are taken as touching and friction is left out. They are found by subspace iteration (one factorisation, the trial vectors kept mass-orthonormal, the small projected problem by Jacobi rotations): 20 modes of a 3 200-point rack take under two seconds.

**Example.** The steam rack example finds its ten lowest modes: the first at 1.38 Hz, the turbine leg swinging sideways.

**Verification.** A new benchmark: the first frequency of a cantilever and of a fixed-fixed span against beam theory, (λ²/2π) √(EI / m L⁴), within 0.6 % (94 checks); a worked test of the modes' order, mass fractions and orthogonality, and a speed gate.

**Roadmap.** Dynamics in small steps: 0.4.2 modes in the 3D view, 0.4.3 response spectrum, 0.4.4 harmonic response, 0.5.0 the milestone.

## 0.4.0 — 2026-11-01

The vessels stage, complete.

**Pressure vessels in Datum Pipe.** Since 0.3.1 the same app designs pressure vessels next to the piping: shells, heads and cones under internal pressure with the liquid's static head (MAWP, MAP, test pressure, weights); nozzles by area replacement; horizontal vessels on two saddles by Zick's method; vertical vessels on a skirt or legs in wind and seismic, with their anchor bolts and base ring; bolted flanges and covers; lifting lugs and trunnions; the piping's loads checked on the vessel's nozzles; and external pressure with stiffening rings. Two worked examples show it: the Vertical separator V-101 with its inlet line, and the Horizontal drum D-201 on saddles at full vacuum.

**Reviewed.** Every vessel step with the full checks: 92 benchmark checks (eight of them for vessels), the unit tests by hand, the UI checks and the real app. A new hardening test checks 200 random vessels of every shape, with nozzles, saddles or skirts or legs, flanges, lifting and vacuum: each is checked with every result a number, or refused with a reason, and every one round-trips through the file.

**Sources.** Every vessel equation is from the open literature or first principles (membrane theory, area replacement, Zick 1951, the bolted flange method of 1937, plate and beam theory, classical shell buckling), with the allowable stresses, joint efficiencies, gasket factors and yield strengths left as your inputs; Help › Sources lists each one.

**Next.** Dynamics (0.5), then more codes (0.6) and more options (0.7); the rest of the plant (hydraulics, valve sizing, tanks, nozzle stresses by our own shell model) waits in the roadmap.

## 0.3.8 — 2026-11-01

External pressure on vessels.

**Vacuum and external pressure.** A vessel takes an external design pressure (full vacuum is 1.013 bar outside), a design factor on collapse (3 by default) and stiffening rings on its shell (spacing and moment of inertia). From classical shell buckling, with no code charts: a cylinder between stiffeners collapses at 2.42 E (t/D)^2.5 / ((1 − ν²)^0.75 (L/D − 0.45 √(t/D))), never below the long-tube 2 E / (1 − ν²) (t/D)³, L the shell between the heads plus a third of each head's depth, or the ring spacing; heads are spheres of their crown radius (0.9 D for a 2:1 head) at 0.1875 E (t/R)², the classical result with a knockdown for imperfections; each is capped by yield and divided by the design factor. A ring needs a moment of inertia of at least the factor × pe R³ Ls / (3 E).

**Example.** D-201 is checked for full vacuum (the steam-out case) with rings every 3 m: the shell at 0.52 of its allowable, the rings at 0.92. Without the rings the 9.4 m shell would fail.

**Verification.** A new benchmark: D-201's allowable external pressure and its rings by hand (92 checks); a unit test of the collapse formulas.

## 0.3.7 — 2026-11-01

Vessels and piping together.

**The link.** A vessel nozzle can be linked to the piping model's nozzle point at its flange (the Piping column of the nozzles table). After the piping analysis, the nozzle's neck is checked under the piping loads of every case: the pressure's P d / 4t, the axial force and the bending on its corroded section, combined with torsion by the maximum shear stress, against 1.5 S. The loads in the nozzle's own axes are listed for the vessel engineer, who checks the local stresses in the vessel wall.

**Example.** V-101 now has its 8" inlet line: 2 m out from N1, 4 m down and 3 m along to an anchor, at 16 bar and 200 °C, with N1 moving 15 mm up and 2 mm out as the vessel grows. The piping and the vessel are in one model; N1's neck passes in every case.

**Fixed.** The 3D view kept each WebGL context when the Model view was left, so switching views many times could run the graphics out of memory and crash the window; it now releases the context and the scene's geometry each time.

**Verification.** A new benchmark: N1's neck stress in operation by hand from its piping loads, and the separator example's equilibrium (90 checks).

## 0.3.6 — 2026-11-01

Lifting lugs, trunnions and legs.

**Lifting.** Plate lifting lugs (number, thickness, width, hole height, metal round the hole, hole and pin diameters, base weld) lifted along a sling at an angle from vertical, and pipe trunnions (diameter, wall, arm), under the empty weight times an impact factor. The lugs are checked for tension across the hole, shear tear-out, pin bearing, tension and bending at the base, and the base fillet welds; the trunnions for bending and shear at the shell. Allowables are fractions of the yield: 0.6 in tension, 0.4 in shear and on the welds, 0.9 in bearing, 0.66 in bending.

**Legs.** A vertical vessel can stand on legs instead of a skirt: each leg carries the weight over the legs plus 4 M / (n D) from the overturning moment of the wind or seismic, checked against Euler buckling of a cantilever leg (K = 2) with a factor of 2 and 0.6 of the yield, with the base shear's bending in the leg and the two combined.

**Example.** V-101 has two 30 mm lifting lugs on its top head, lifted at 30° with an impact factor of 1.5: the highest ratio 0.31, on the base welds.

**Verification.** A new benchmark: V-101's lugs by hand (88 checks); a unit test of the legs.

## 0.3.5 — 2026-11-01

Bolted flanges and covers on vessels.

**The bolted flange method.** A vessel takes bolted flanges and covers at its design pressure: the gasket's effective width b and diameter G from its seating width, the operating bolt load Wm1 = H + Hp (the pressure's end force and the gasket compression m P) and the seating load Wm2 = π b G y, and the bolt area the larger needs against the bolts given. A ring flange (slip-on, lap joint) is checked by its tangential stress Y Mo / (t² B), from the moments of the end force, the face force and the gasket load about the bolt circle, in operation and at gasket seating; a blind cover by its thickness G √(0.3 P/S + 1.9 W hG/(S G³)), in operation and at seating. The gasket factors m and y, the dimensions and the allowables are your inputs. Hubbed weld-neck flanges are not calculated yet.

**Example.** V-101's manway has a bolted cover: 50 mm against 42.9 mm needed in operation and 46.3 mm at gasket seating.

**Fixed.** Picking a nozzle's pipe size in the Vessels view gave dimensions 40 times too small (the library's sizes are already in metres), and the nozzles' schedule boxes did not show their schedule. Both have UI checks now.

**Verification.** A new benchmark: V-101's cover by hand, its bolt load and its thickness in operation and at seating (86 checks); a unit test of the factor Y and a ring flange's moments.

## 0.3.4 — 2026-11-01

Vertical vessels: wind, seismic and the skirt.

**Loads on a vertical vessel.** Wind (the site's pressure or profile from Analysis settings, times the shape factor and the outside diameter grown by a factor for ladders, platforms and insulation) and static seismic (a coefficient times the mass at each height) give the shear and moment at every height, the vessel taken as a cantilever from its base. The larger of the two moments is used.

**The checks.** Each shell course at its bottom: pressure plus bending less weight in tension against S E, bending and weight in compression against min(S, 0.0625 E t / R), axial buckling with a knockdown. On a skirt: the skirt at its top and base (no pressure), the anchor bolts (4 M / (N × bolt circle) − empty weight / N, on their root area), the foundation bearing under the base ring (weight over its area plus the moment over its section modulus), and the base ring's thickness (its projection as a cantilever strip, l √(3 σ / S)).

**On the page.** For vertical vessels, a Wind, seismic and skirt section takes the shape factor, the diameter factor, the seismic coefficient, the base elevation, the modulus and the skirt, base ring and bolts; the skirt and base ring are drawn; a table gives every section, the bolts, the bearing and the ring.

**Example.** V-101 now stands on a 2.5 m skirt with twelve M30 anchor bolts, in a 1 kPa wind and 0.15 g of seismic: everything passes, the bolts at 18 MPa.

**Verification.** A new benchmark: V-101's wind and seismic base shears, its anchor bolt stress and base ring thickness by hand (83 checks).

## 0.3.3 — 2026-11-01

Horizontal vessels on saddles.

**Saddles.** A horizontal vessel can sit on two saddles: the distance from each tangent line to its saddle, the contact angle (120° to 180°), the saddle width, welded or not, and stiffening rings. The vessel is checked by Zick's method (1951): a beam on two saddles carrying the heavier of its operating weight and its weight full of water, with the shell at the design pressure, hot and corroded: the longitudinal stress at mid-span and at the saddles (with an unstiffened shell's effective section), the tangential shear in the shell (and in the heads when they stiffen the shell, the saddle within R/2 of the tangent line), the circumferential stress at the saddle horn and the compression at the bottom of the shell. The constants come from their closed forms in the contact angle; at 120° they are the familiar 0.107, 0.192, 1.171, 0.880, 0.760 and 0.0528. Allowables: S for the longitudinal stresses, 0.8 S for shear, 1.25 S at the horn, 0.5 Sy at the bottom.

**Small openings.** A nozzle with a finished opening up to 60.3 mm, or up to 88.9 mm in a wall up to 10 mm, needs no reinforcement calculation (its neck is still checked).

**On the page.** The saddles are drawn under the vessel; a Saddles table gives each stress, its allowable and ratio; the saddle data is under the nozzles for horizontal vessels. On a horizontal vessel a nozzle's angle 0 is on top and 180 underneath.

**Example.** A new worked example, Horizontal drum D-201: 2.4 m × 9 m, 10 bar and 150 °C, on two 120° saddles 600 mm from the tangent lines, with an inlet, an outlet and a vent: every check passes, the highest the mid-span longitudinal stress at 0.46.

**Verification.** A new benchmark: D-201's mid-span moment by statics, and its shear and horn stresses by hand with the published 120° constants (79 checks); a unit test of the constants against the published table.

## 0.3.2 — 2026-11-01

Vessel nozzles.

**Nozzles on vessels.** Each vessel takes nozzles: the part they are on and where, the neck (a pipe size and schedule, its wall counted at 87.5 %, or the diameter and wall of a rolled-plate neck), the outside weld leg, and a reinforcing pad.

**Reinforcement by area replacement.** The metal the opening removes, d × tr (tr the wall the part needs for its pressure with a joint efficiency of 1), must be made up within the reinforcement limit by the shell's excess thickness, the neck's, the welds and the pad (counted up to twice the opening). The neck must be at least the larger of its own pressure thickness and the smaller of the shell's need and 87.5 % of the standard-wall pipe, with corrosion. Large openings are flagged.

**On the page.** Nozzles are edited under the parts, drawn on the vessel, and checked in a Nozzles table with every area; a nozzle that fails turns red and fails the vessel.

**Example.** V-101 has its 8" inlet, 6" gas outlet, 4" liquid outlet and 20" manway, with pads: all pass.

**Verification.** A new benchmark: V-101's inlet by area replacement and its neck's minimum by hand (76 checks); a unit test of the rules (pad past the limit, the neck's minimum).

## 0.3.1 — 2026-11-01

Pressure vessels: shells and heads.

**A Vessels view.** Datum Pipe now designs pressure vessels in the same model as the piping. The new Vessels view (left bar) holds any number of vertical or horizontal vessels: each is its design data (pressure, temperature, allowable stresses hot and cold, yield strength, corrosion allowance, plate under-tolerance, liquid and its level, extra weight) and a row of parts from the bottom (or the left) to the top: 2:1 ellipsoidal, torispherical and hemispherical heads, cylindrical shell courses and cones.

**What it works out.** For every part: the pressure it carries (the design pressure plus the liquid's static head at its lowest point), the thickness that pressure needs and with the corrosion allowance, its MAWP hot and corroded, and its MAP new and cold. For the vessel: the MAWP at the top and the part that sets it, the MAP, the hydrotest pressure (1.3 × MAWP × S cold / S hot) with each part's membrane stress in the test against 0.9 of the yield, the volume, and the weights empty, operating and full of water. Thin-shell membrane equations: cylinder t = P R / (S E − 0.6 P), sphere t = P R / (2 S E − 0.2 P), 2:1 head t = P D / (2 S E − 0.2 P), torispherical head t = P L M / (2 S E − 0.2 P), cone t = P D / (2 cos α (S E − 0.6 P)). The allowable stresses, joint efficiencies and yield are your inputs.

**Drawing and report.** The vessel is drawn to scale with its tangent lines and liquid level; the report prints each vessel.

**Example.** A new worked example, Vertical separator V-101: 1800 mm inside diameter, 6000 mm between tangent lines, 2:1 heads, 16 bar at 200 °C: the shell needs 12.54 mm (15.54 mm with corrosion, 16 mm nominal) and sets the MAWP of 16.59 bar; test pressure 21.57 bar; 6.6 t empty, 11.2 t operating.

**Fixed.** After an edit, the results were not marked out of date when Analyze automatically was off (one of two internal edit hooks replaced the other).

**Verification.** A new benchmark: V-101's shell and head thicknesses, MAWP, test pressure and volume by hand (73 checks).

## 0.3.0 — 2026-11-01

The equipment and flanges stage, complete.

**Reviewed.** Everything in 0.2.1–0.2.9 (ease of use, speed, equipment nozzles, flange leakage, relief valve thrust, nozzle flexibility, expansion joints, wind by height and both directions, .pcf export) was reviewed with the full checks: every benchmark (68), every hand-worked case, every example solving and balancing, the UI checks, and the real app.

**Sources checked.** Every equation and value the app uses was checked against one rule: only what is published openly, or derived from first principles, with code tables left as your inputs. Help › Sources now shows the flange leakage equation's derivation from the statics of the gasket ring.

**Next.** Pressure vessels, in Datum Pipe: shells and heads, nozzles, saddles, vertical vessels, body flanges, lugs and legs, the piping link and external pressure, step by step to 0.4.0.

## 0.2.9 — 2026-11-01

Export a piping component file.

**File › Export › Export a piping component file** writes the model's geometry as a plain-text .pcf file for design tools: pipes, bends as elbows (their ends and corner), tees (run and branch ends at half the run's diameter from the centre), concentric reducers, valves and flanges with their weight, other rigid parts and expansion joints as miscellaneous components, and supports named by their kind. Coordinates are in millimetres with Z up. Materials, schedules, temperatures and pressures are not part of the file. It is also in the command search (Ctrl+K).

**Checked by reading it back.** Every worked example is exported and imported again with the same length of piping, bends, tees, valves, supports by kind and support positions; random models are exported and read back too.

**Help.** The Import topic is now Import and export.

## 0.2.8 — 2026-11-01

Wind by height, and occasional loads in both directions.

**Wind that changes with height.** Occasional loads › Wind by height takes the design wind pressure at a few elevations (Y) from the wind standard for the site. It is interpolated between them and held beyond them, and each element carries its average along its length. Without a profile, one pressure applies everywhere, as before.

**Both directions.** Tick Wind and seismic in both directions for OPE1−WIN and OCC −WIN (and the same for seismic): the loads reversed. With one-way rests, gaps and friction the reversed case can be worse: a rest that carries more load one way lifts off the other way. The load case editor has the reversed options too, and the report says what was used.

**Example.** The steam rack example checks its wind and seismic in both directions.

**Verification.** A new benchmark: a 10 m vertical cantilever under a wind profile, its base shear and moment by statics, and the reversed case (68 checks). A worked test shows a one-way rest lifting off under upward seismic and carrying more under downward.

## 0.2.7 — 2026-11-01

Expansion joints.

**A new component.** An element can be a bellows expansion joint, with the maker's spring rates: axial, lateral (a parallel offset with the ends kept parallel), angular and torsional (0 is rigid), its effective area, its weight, and whether it is tied. Datum Pipe makes it a short beam with these rates (EA = ka L, EI = kθ L, GJ = kt L, and the shear flexibility that gives the lateral rate); a lateral rate higher than 12 kθ / L² cannot be modelled that way and is flagged.

**Pressure thrust.** An untied joint cannot hold the pressure: the pressure on its effective area pushes the pipe apart at both its ends in every case with pressure (and the hydrotest), so the main anchors carry it. A tied joint's rods carry the thrust and hold its length.

**Where to find it.** Model › Components › Expansion Joint, or Expansion joint in the table's component column; the rates in the Inspector. The 3D view draws the convolutions (and the tie rods), the isometric a zigzag. The code stresses are checked on the pipe at the joint's ends, not on the bellows.

**Example.** A new worked example, Expansion joint between anchors: 8" steam at 200 °C and 10 bar, 24 m between main anchors, an untied joint in the middle: each main anchor carries 60 kN in operation, mostly the 45 kN pressure thrust.

**Verification.** A new benchmark: a joint's lateral and angular rates, and the pressure thrust shared between the pipe and the joint, by hand, and the new example's equilibrium (65 checks). A worked test covers tied and untied joints, the warning and the stress points.

## 0.2.6 — 2026-11-01

Vessel and tank nozzle flexibility.

**The wall gives at the nozzle.** A nozzle point now has the stiffness of the vessel or tank wall at the nozzle: axial (radial to the shell), shear, torsion, and bending in the longitudinal plane (the plane of the nozzle and the vessel's axis) and in the circumferential plane, with the vessel's axis (vertical by default). With any of them above 0, the anchor at the nozzle's node holds along the nozzle's own axes with these stiffnesses; 0 holds that direction rigidly. The equipment's growth given on the anchor still moves the nozzle, and the nozzle loads are reported as before.

**Your inputs.** The stiffnesses come from the vessel's or tank's maker, or your own calculation; Datum Pipe does not calculate them, and local stresses in the vessel wall are left to the vessel engineer, who gets the nozzle loads in the nozzle's axes.

**Example.** The tank outlet example's nozzle has the tank shell's flexibility (example values).

**Verification.** A new benchmark: a cantilever from a flexible nozzle, the extra tip deflection P L²/kθ + P/ks and the nozzle's rotation by hand, the anchor's moment by statics (61 checks). A worked test covers a skewed nozzle, the nozzle's growth through the flexible wall and a nozzle on a head.

**Roadmap.** 0.2.7 expansion joints, 0.2.8 wind that changes with height and seismic in both directions, 0.2.9 .pcf export, then the 0.3.0 review. Later stages gain load combinations, a sustained case with the operating support states, more operating cases, other pipe size standards and jacketed pipe.

## 0.2.5 — 2026-10-31

Relief valve thrust.

**The thrust at an open discharge.** Loads › Relief Valves puts a relief valve at the open end of its outlet pipe, with its relieving flow, temperature, ratio of specific heats k and molar mass. Datum Pipe calculates the reaction from the conservation of momentum, F = ṁ V + (P − Pa) A, with the gas leaving at sound speed: V = √(2kRT/((k+1)M)) and exit pressure P = (ṁ/A)√(2RT/(k(k+1)M)). This is the same result as the published open-discharge reaction equation of API RP 520 Part II. The force is multiplied by a dynamic load factor (2 by default; check it against your code edition). It pushes the pipe back along the pipe at the open end, or against a direction you give. The exit area is the pipe's bore unless you enter one.

**Load cases.** With relief valves, OPE1+RV (operating case 1 with the thrust) and OCC RV (the thrust's own effect) are added; OCC RV is checked as an occasional load, the sustained stress plus its stress against 1.33 Sh. The load case editor has a Relief thrust option.

**Results.** Results › Relief shows each valve's exit area, velocity, exit pressure, whether the exit is choked, and the thrust before and after the load factor; the report has it too. Where the exit is not choked the pressure term is 0 and the sound speed is kept, which overstates the thrust.

**Example.** A new worked example, Safety valve vent stack: 3 kg/s of steam at 200 °C up a 4" stack, a 3.6 kN thrust with the load factor, OCC RV at 0.14.

**Units.** Mass flows (kg/s, lb/h), flow areas (mm², in²) and velocities (m/s, ft/s).

**Verification.** A new benchmark: a relief valve on an L-shaped outlet, its thrust by hand and the anchor's force and moment by statics, and the new example's equilibrium (58 checks). A unit test checks the thrust against the published form in US units.

## 0.2.4 — 2026-10-31

Flange leakage.

**Equivalent pressure.** Loads › Flange Leakage gives a flange pair or a valve's flanged ends a gasket reaction diameter G and a pressure rating at temperature. Each operating and sustained case then checks the joint by the equivalent pressure method: the bending moment M and the axial force F at the joint act on the gasket like an extra pressure P_eq = 16M/(πG³) + 4F/(πG²), and the case's pressure plus P_eq must stay within the rating. Axial compression is counted like tension, on the safe side. The hydrotest is not checked here: it is judged against a test rating.

**Your inputs.** G and the rating come from your flange data; no standard's tables are reproduced.

**Results.** Results › Flanges shows the force, moment, pressure, P_eq, rating and ratio at the joint's most loaded end; the report has it for the operating case.

**Examples.** The pump discharge's gate valve is checked with example values (a 180 mm gasket diameter, a 40 bar rating): 0.84 in operation.

**Verification.** A new benchmark: a flange pair on a cantilever, its moment and axial force by statics and its equivalent pressure by hand (54 checks).

## 0.2.3 — 2026-10-31

Rotating equipment nozzle checks.

**Equipment.** Supports › Equipment Checks groups the nozzle points of a steam turbine, a compressor or a pump.

**Turbines and compressors** are checked against the criteria their standards publish as equations, in the standard's units (lb, ft·lb, inches):
- each nozzle: 3F + M ≤ 500·De;
- all nozzles, resolved at the reference (exhaust or discharge) nozzle: 2Fc + Mc ≤ 250·Dc, with Dc from the nozzles' combined area, and a limit on each component of the combined loads;
- a compressor with a multiplier on every allowable (typically 1.85).

**Pumps** are checked against the allowable loads of the pump standard's table, which you enter for each nozzle (components and resultants, with a multiplier of 1 or 2).

**Your inputs.** Every coefficient, the rules for large nozzles, the component limits, the multipliers and the pump table values are your inputs, filled with typical values: check them against the edition of the standard that applies. No standard's tables are reproduced.

**Results.** Results › Equipment lists each check with its value, allowable and ratio for the chosen case; the report has it for the operating case, and a case with a failing check no longer shows PASS.

**Examples.** The compressor (K-201, factor 1.85) passes; the steam line's turbine (T-301) fails the turbine criteria, as a stiff line near a turbine does: a starting point for adding flexibility.

**Verification.** A new benchmark: a steam turbine with two nozzle lines, its nozzle loads by statics and its criteria by hand (52 checks).

## 0.2.2 — 2026-10-31

Speed on large models. Measured on a rack line of 1441 elements and 1602 supports (one-way rests with friction, guides, line stops):

| | Before | Now |
| --- | --- | --- |
| Analysis (every case settled) | 16.6 s | 0.18 s |
| Opening the model in the window | 7.2 s | 1.8 s |
| One edit, drawn again | 2.4 s | 0.6–0.75 s |

The window figures are from a test browser drawing in software; a graphics card is faster.

**Analysis.** With more than 64 supports with friction, a sliding force is found from an estimate of the support's flexibility (from the stiffness at its node) instead of an extra solve per support; it settles to the same answer, and the exact method takes over if it has not settled in 40 solves. A test checks Coulomb's law at every support of a large rack.

**Element table.** Only the rows in view are drawn, so a table of thousands of elements opens and scrolls like a short one; a row selected elsewhere is scrolled into view.

**3D view.** Parts that share a colour are drawn as one object (a click still finds the element, node or support), straight pipe is drawn as a cylinder, and large models use fewer facets.

**Speed checks.** The engine's tests time the large rack (under 1 s), and `npm run perf:ui` times the window on it.

## 0.2.1 — 2026-10-31

Ease of use: the first step of the third stage.

**Where a model is free.** When the piping can move without resistance, Analyze names the node and the direction nothing holds ("at node 30, turning about X") and shows that node.

**Analyze automatically.** Every edit is analysed again a moment later, and a model is analysed when it opens, so the stress colours, tables and support loads follow what you type. It stays quiet unless something is wrong. File › Options turns it off.

**Values with units.** Any number field, and the element table, takes a value with its unit: 20 ft, 3' 6", 1 ft 6 in, 150 mm, 3.5 bar, 300 °F. A unit of the wrong kind is refused with the reason.

**Right-click in the 3D view.** A node offers its supports, a nozzle point and a load; an element its component, Insert Node, Add an Element After, the expansion loop and Delete; empty space Fit and Analyze. A click within a few pixels of a node picks the node.

**Roadmap.** The third stage (equipment and flanges) is split into 0.2.1–0.2.6, with 0.3.0 as its milestone (File › Roadmap).

## 0.2.0 — 2026-10-30

The milestone that closes the second stage: nonlinear supports, occasional loads, spring hangers and import (0.1.5–0.1.11), reviewed. No new features.

**Fixes from an independent review of the engine.**
- Two one-way or gapped supports touching on the same direction at one node now share its load equally, with a warning; each reported the whole load, so the equilibrium check failed.
- A bend whose radius is half its pipe's diameter or less is refused (its bend factor turned negative and the wall check passed); the wall check of such a bend fails.
- A spring hanger whose attachment moves in operating case 1 is sized on the pipe's movement relative to the attachment, so it carries its hot load in operation.
- Importing a piping component file joins an olet's branch to its run pipe (the run was not split there, leaving the branch unconnected).

Each with a regression test. The verification record (48 checks), the screenshots, the README and the site describe everything up to this release.

## 0.1.11 — 2026-10-30

Import of piping component files.

**Import.** File › Export › Import a piping component file opens a plain-text .pcf file from a design tool as a new model:
- pipes; elbows and bends at their corner, with the radius from their tangent length; tees and olets; concentric and eccentric reducers (as concentric); valves, flanges and other in-line items as rigid parts with their weight;
- supports as one-way rests, or anchors, guides and line stops when their name says so;
- millimetres or inches; coordinates turned from Z up to Datum Pipe's Y up;
- pipes at the library's nominal sizes with Std wall, and the default material and line conditions: set them for the line.

Anything it cannot read is listed when the model opens. A sample file is in `docs/examples/6-P-101.pcf`.

**Roadmap.** The public piping benchmark problems published by nuclear regulators are dynamic problems (natural frequencies and response spectra), so they move to 0.4 with dynamics, where they can be checked. The next release is 0.2.0, which closes this stage.

## 0.1.10 — 2026-10-30

Spring hanger selection.

**Spring hangers.** Supports › Spring Hanger puts a hanger on a node, and Analyze sizes it:
- the hot load H: the operating weight it carries with the pipe held level there;
- the travel Δ: its movement in operating case 1 with the hanger carrying H;
- the spring: the first size in the spring table whose working range takes both H and the cold load C = H + k Δ, with the load variation |k Δ| / H within the limit (25 % unless you change it).

Every load case is then solved with the chosen springs, each set to its cold load. A hanger no spring fits becomes a constant-force support carrying H, with a warning.

**Spring table.** Supports › Spring Table: the sizes hangers are chosen from, in order, with the load variation allowed. It starts with a generic table (three series with 25, 50 and 100 mm of working travel, twenty sizes each), not any maker's catalogue: replace it with your supplier's sizes.

**Results.** Results › Hangers lists each hanger's size, rate, hot load, travel, cold load, load variation and working range; the report has the same table.

**Examples.** The tank outlet's first support is a spring hanger sized by Analyze.

**Verification.** A new benchmark: a spring hanger on a heated riser and run, its hot load, travel, spring, cold load and load in operation by hand (48 checks).

## 0.1.9 — 2026-10-30

Wind and static seismic loads, and the occasional stress check.

**Wind.** A design wind pressure, a shape factor Cd and the direction the wind blows, in the Inspector's Occasional loads (or Loads › Wind). Each element carries q × Cd × D per metre, with D over its insulation and cladding, from the part of the wind that blows across it: wind along a pipe puts no load on it.

**Static seismic.** Factors of g along X, Y and Z (Loads › Static Seismic); each element carries its operating weight per metre times them.

**Load cases.** With wind, OPE1+WIN (operating case 1 with the wind) and OCC WIN (the wind's own effect, OPE1+WIN − OPE1) are added; the same for seismic. The Load Cases dialog has an Occasional column for your own cases.

**Occasional check.** An occasional case's stress at each point is the sustained stress plus the stress of the occasional loads (the same expression, without pressure), against 1.33 Sh.

**Your inputs.** The wind pressure and the seismic factors come from the standards for the site; Datum Pipe reproduces none of their tables. Help › Sources lists the new equations.

**Examples.** The steam line on the rack has 0.8 kPa of wind from the south and 0.15 g of static seismic sideways.

**Verification.** Three new benchmarks: wind on a cantilever (tip deflection and root moment), static seismic on a cantilever (root force and moment), and the occasional stress at its root (43 checks).

## 0.1.8 — 2026-10-30

Friction at rests and guides.

**Friction.** Rests, guides, line stops and restraints can have a friction coefficient μ (0.3 is typical for steel on steel, 0.1 for PTFE slide plates). It acts across the support's direction: a rest resists the pipe sliding horizontally, a guide resists it moving along the pipe.

**Sticking and sliding.** In each load case a support with friction holds the pipe while the force that needs is within μ × the load pressing the support; beyond that the pipe slides, and the support pushes back with exactly μ × its load against the movement, in whatever direction the pipe moves across it. A rest that lifts off has no friction. This is solved in the same iteration as one-way rests and gaps; sliding forces are found exactly from the support's own flexibility, one support after another, so supports at one node settle together.

**Results.** Support Loads shows each support with friction as sticking or sliding, with its friction force, which is part of the support's load and of the equilibrium check.

**Examples.** The steam line's rests and guides have μ = 0.3.

**Verification.** A new benchmark: friction at a heated rest, sliding (μ P, and the movement ε L − μ P L / EA) and sticking (E A ε) (38 checks).

## 0.1.7 — 2026-10-29

One-way rests and gaps.

**One-way rests.** A rest can let the pipe lift off: it pushes the pipe up but never pulls it down. New rests are one-way; the Inspector switches it. Rests in files from earlier versions stay two-way, so their results do not change.

**Gaps.** Rests, guides, line stops and restraints can have a gap: below the pipe for a rest, on each side for the others. The support takes no load until the pipe has moved across it.

**How it is solved.** With one-way rests or gaps, each load case is solved again until every such support has settled as touching or open: a touching support must push the pipe, not pull it, and an open one must not be passed. The expansion range is still the difference of the operating and sustained results. If only open gaps hold the piping in some direction, they keep a light stiffness (1 N/mm) so the case can be solved, with a warning.

**Results.** Support Loads shows each one-way or gapped support as touching, open or lifted off, with the pipe's movement and the gap, and how many solves the case took.

**Examples.** The examples' rests are one-way, and the steam line's guides have 3 mm gaps.

**Verification.** Two new benchmarks: a one-way rest under a cantilever (lifting off when pushed up, carrying the load when pushed down) and a gap closing at a cantilever's tip (34 checks).

## 0.1.6 — 2026-10-29

Windows now lists the publisher as Datum.

## 0.1.5 — 2026-10-29

Code check fixes, and where every equation comes from.

**Minimum wall.**
- A bend is also checked at its intrados, where the wall needs most metal: the design thickness uses the bend factor I = (4R/D − 1)/(4R/D − 2).
- A pressure design thickness of D/6 or more now fails, with a warning: the thin-wall equation does not apply there.
- A reducer is checked at both ends, each with its own pipe (diameter, wall, corrosion and mill tolerance); it was checked at its large end only.

**Tees.** The branch of a tee uses the effective section modulus Ze = π r₂² Ts, with Ts the lesser of the run's wall and ii × the branch's wall. Analysis Settings can turn it off for code editions that use the branch pipe's own section modulus.

**Pressure elongation.** Straight pipe can grow with its pressure in the operating cases (ε = (σL − ν σh)/E). Off unless you choose it in Analysis Settings; the sustained case never includes it.

**Shared supports.** Two rigid supports holding the same direction at one node now share its load equally, with a warning; the first one took it all.

**Sources.** Help › Sources lists every equation with where it is published in the open engineering literature: Barlow and Lamé, the membrane theory of a torus, von Kármán, Clark and Reissner, Markl, Rodabaugh and George, and beam theory. The README, NOTICE and report say that Datum Pipe contains none of the code's text, tables or figures and is not affiliated with or endorsed by ASME.

**Verification.** Three new benchmarks: a bend's wall at its intrados, pressure elongation between two anchors, and a tee branch's effective section modulus (29 checks).

## 0.1.4 — 2026-10-28

Polish: the build to start with. Every example analyzes, draws its isometric and prints its report.

**Fixes from an independent review of the engine.**
- An expansion range between two operating cases now takes the hot allowable Sh at the hotter of the two cases; it took the second case's even when the first was hotter, which was on the unsafe side.
- Guides and line stops at a tee act along the run; the branch was averaged into the pipe's direction, so a line stop could take loads across the pipe. At a corner, where there is no single direction, Datum Pipe now says so.
- A tee drawn as the end of its branch takes its stress intensification from the run pipe, and a tee without a straight run gets its plane from its legs (with a warning).
- Bends' stress intensification factors use the lowest operating pressure for the pressure correction (on the safe side in every case); their flexibility still uses the highest.
- A flexible anchor's stiffness applies to its three movements; its rotations are held.
- A reducer's small end uses its own pipe's corrosion allowance in the sustained stress.

**Isometric.** The sheet fills the window at the proportions of a landscape page, with its title block the same width.

**Report.** The title block's labels print in their boxes (they were pushed to the foot of the first page).

**Results.** Code stresses are listed in table order, element by element, with each bend after its straight part; Worst first still sorts them by ratio.

**Examples.** The turbine nozzle of the steam line points the right way (from the turbine into the pipe).

**Checked.** A final pass over every worked example: each one analyzes with its reactions balancing its loads, draws its isometric and prints a report of four to six pages. New screenshots for the README and the family site.

## 0.1.3 — 2026-10-28

Editing tools, smoother typing in the table, and a tidier report and isometric.

**Expansion loop wizard.** Select a straight element and choose Model › Expansion Loop: give the loop's width and height, sideways or upwards, and the element becomes a loop in its middle with four long-radius bends, drawn to scale before you make it.

**Copy and mirror a section.** Model › Copy Section copies a range of table rows, with their components and supports, onto any node; Mirror Section does the same mirrored across X, Y or Z.

**Typing in the table.** Tab and Enter keep the keyboard in the table after every edit (before, an edit rebuilt the rows and the cursor was lost), and Enter in the last row adds the element and stays there for the next one.

**Report and isometric.** Report pages keep their content inside the header and footer, headings print in plain type, the isometric shows one stress ratio tag per element (bends showed two), and the 3D view fits the model more closely.

**More checks.** Hand-worked cases for the hydrotest (the line full of water) and for an occasional case (checked against 1.33 Sh).

## 0.1.2 — 2026-10-28

Every component checked by hand, four more worked examples, the isometric drawing, and the results in the stress report.

**Components and supports, checked.** Tees, reducers, valves and flanged joints, springs, guides, line stops, skewed restraints, constant-force supports and imposed settlements each have a hand-worked case: a spring under a cantilever, a settling anchor, a valve's weight, a tapering reducer, a welding tee's intensification, a nozzle's loads in its own axes, the liberal allowable and the cycle factor.

**Isometric drawing.** The Isometric view draws the line as a 30° isometric: pipe lines and bends, valves, flanges, reducers, tees, support symbols, nozzles, node numbers, a dimension along every element (mm, or feet and inches), a north arrow, and tags with the highest stress ratio of each element or the support loads. Large models split across sheets with their joins marked. Print it with the report or save it as SVG.

**The stress report, complete.** After an analysis the printed report adds the stress summary of every case with its worst point, the highest sustained and expansion stresses, the support loads per case, the nozzle loads, the minimum wall, the equilibrium checks, and the isometric sheets, each with the title block.

**Deformed shape.** Results › Deformed Shape draws the pipe moved by the case's displacements, with a scale slider, and Animate moves it between installed and operating.

**Examples.** A pump discharge line with an expansion loop and nozzle loads, a compressor suction line with a spring hanger, a steam line on a pipe rack with guides and a line stop, and a tank outlet that settles: six worked examples in all, each solving with its reactions balancing its loads.

## 0.1.1 — 2026-10-28

The solver and the 3D view: Datum Pipe now analyzes the piping.

**3D view.** The piping drawn at its true diameter as you type: bends as arcs, insulation as a translucent sleeve, valves, flanges, reducers, tees, anchors, rests, guides, line stops, restraints, springs, constant-force supports and nozzles, with node numbers. Orbit, pan and zoom; Iso, Plan, Front and Side views (keys 1 to 4) and Fit (F). Click a pipe or a node to select it; the table and the Inspector follow.

**Analyze (F5).** Datum Pipe's own 3D pipe element solver: every element's stiffness from its exact flexibility (shear deformation included), bends with their flexibility factor, supports, imposed displacements, and every load case (sustained, operating, expansion range, hydrotest) solved together. An equilibrium check after every solve: the reactions are added up against the loads in every case.

**Results.** The model coloured by stress ratio with a legend, and tables per load case: a summary, code stresses with PASS or FAIL, displacements, forces and moments in the pipe's axes, support loads, nozzle loads, the minimum wall and the equilibrium check. Click a row to jump to the node.

**Verification.** Help › Verification solves 21 benchmark checks in front of you: a cantilever, a span under its own weight, heated L-bends, Z-bends and an expansion loop against the flexibility method by hand, a bend's end rotation, the minimum wall equation and the equilibrium of every example. Each matches its reference to within a millionth.

**Examples.** A simple L-bend and a Z-bend, ready to check by hand.

## 0.1.0 — 2026-10-28

The first release of Datum Pipe: the window, the element table and the model file.

**The window.** The Datum family window in the moss accent: the ribbon (Home, Model, Loads, Supports, Analyze, Results, Isometric, View, Help), Tell Me (Ctrl+K), the File page with the updates card, Options, light, dark and automatic themes, and a ? card beside every tool.

**Type the piping.** The element table: each row is a piece of pipe from a node to the next, with its lengths along X, Y (up) and Z. Type a length in the last row and an element appears, numbered on in steps of 10, with the pipe, material and line conditions of the row above. Bends, tees, reducers, valves and flanges go in the Component column.

**Pipe data.** Nominal pipe sizes ½" to 24" in every schedule; carbon steel, low-alloy steel, stainless steel 304 and 316 and duplex 2205 with modulus and expansion against temperature and their sources; typical allowable stresses, marked as your inputs to check against your code edition. Your own sizes and materials too.

**Supports, conditions and load cases.** Anchors, rests, guides, line stops, restraints in any direction, springs, constant-force supports and nozzle points; up to three operating temperatures and pressures and the hydrotest pressure; the load cases (sustained, operating, expansion range, hydrotest) built for you and editable.

**Files.** Models save and open as `.dpipe` files. A damaged file opens as far as possible and says what it left out; a recovery copy is kept while you work.

**Report.** File › Print shows the stress report's input pages (title block, pipes, materials, conditions, elements, supports, load cases) and prints them or saves them as PDF.

Next: the solver and the 3D view (0.1.1).
