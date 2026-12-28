<p align="center"><img src="docs/brand/datum-pipe-icon.svg" width="96" alt="Datum Pipe"></p>

<h1 align="center">Datum Pipe</h1>

<p align="center">Pipe stress analysis on the desktop: displacements, support loads, nozzle loads and code stresses, with an automatic isometric.</p>

<p align="center">
  <a href="https://github.com/Edgar-Mendonca/Datum-Pipe/releases"><img src="https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Pipe?include_prereleases&color=4D7C0F" alt="Release"></a>
  <a href="https://github.com/Edgar-Mendonca/Datum-Pipe/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Edgar-Mendonca/Datum-Pipe/ci.yml?label=CI" alt="CI"></a>
  <a href="https://github.com/Edgar-Mendonca/Datum-Pipe/releases"><img src="https://img.shields.io/github/downloads/Edgar-Mendonca/Datum-Pipe/total?color=4D7C0F" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT">
  <img src="https://img.shields.io/badge/platform-Windows%2010%2F11-0C1A2B" alt="Windows">
  <img src="https://img.shields.io/badge/Rust-engine-B7410E" alt="Rust">
  <img src="https://img.shields.io/badge/Tauri-2-24C8DB" alt="Tauri 2">
  <img src="https://img.shields.io/badge/SolidJS-window-2C4F7C" alt="SolidJS">
</p>

<p align="center">
  <a href="https://github.com/Edgar-Mendonca/Datum-Pipe/releases/latest"><img src="https://img.shields.io/badge/Download_for_Windows-4D7C0F?style=for-the-badge" alt="Download for Windows"></a>
  <a href="CHANGELOG.md"><img src="https://img.shields.io/badge/What's_new-0C1A2B?style=for-the-badge" alt="What's new"></a>
  <a href="docs/MEMORY.md"><img src="https://img.shields.io/badge/Memory_&_roadmap-5B6878?style=for-the-badge" alt="Memory and roadmap"></a>
</p>

![Datum Pipe: a cooling water header with a tee, a reducer, a flanged joint, a gate valve and a reinforced branch in 3D, on pipe shoes and beams, coloured by stress ratio, with the element table](docs/images/model-stress.png)

Route a piping system in a table, the way a stress engineer marks up an isometric (or import a piping component file); put on its supports, temperatures, pressures, wind and seismic loads; and Datum Pipe works out the displacements, support loads, equipment nozzle loads and code stresses, shows them on the 3D model and on an isometric drawing, and prints a stress report. It is for piping, stress, mechanical, process and plant engineers, consultants and students. It is free and open source (MIT), Windows first, installs in seconds and updates itself. More on the family site: [edgar-mendonca.github.io/Datum/apps/pipe](https://edgar-mendonca.github.io/Datum/apps/pipe).

> **Results must be checked by a qualified engineer.** Datum Pipe is a tool to help engineers. Before its results are used for design, fabrication or approval, a qualified engineer must check them against the edition of the code that applies to the project.

## What it does

- **A 3D model that looks like the plant** (0.7.3–0.7.5): steel lit as in a room with thin outlines; flanges with their bolts, gate valves with handwheels, reducers, tees with their welds and pads, bellows; rests, guides and line stops as pipe shoes on beams, anchors welded down, struts, spring cans and hangers; flanged nozzles on their equipment; a fading floor grid and a view cube.
- **A window built for the work** (0.7): a workflow bar down the left, the model tree with counts and a filter, the Inspector as a card over the 3D view, a bar above the view to colour the pipe by any result or property, a node's results when you click it, Next Overstress, a player, graphs along the route, node, support and load tables, Messages and the solver log, a model checker, and output of chosen cases and reports to a spreadsheet.
- **An element table that draws as you type**: From node, To node, DX, DY, DZ, pipe, material, line conditions and component, with values in any unit (20 ft, 150 mm). Node numbers step by 10; new rows copy the row above. Analysis runs again after every edit, and right-click menus in the 3D view add supports and change components.
- **Pipe data**: nominal sizes ½" to 24" in every schedule, metric sizes DN 15 to DN 600 (the metric outside diameters, with a schedule or your own wall), your own sizes, corrosion allowance, mill tolerance, insulation, cladding and contents; carbon, low-alloy, stainless 304 and 316 and duplex steels with modulus and expansion against temperature and their sources.
- **Components**: long and short radius bends or your own radius, welding, fabricated and reinforced tees, concentric reducers, valves and flanged joints with their weight, and bellows expansion joints with the maker's rates and their pressure thrust.
- **Supports**: anchors, one-way rests the pipe can lift off, guides, line stops, restraints in any direction (rests, guides, line stops and restraints with gaps and friction), springs, spring hangers sized from your spring table over every operating case, constant-force supports, nozzle points with the vessel or tank wall's flexibility, and imposed equipment movements.
- **Load cases built for you**: sustained, operating (up to nine operating conditions: start-up, normal, upset, steam-out…), expansion range and hydrotest, editable; wind (one pressure or by height), static seismic and relief valve thrust as occasional cases, wind and seismic in both directions if you choose; load combinations of any cases with factors, algebraic, scalar, SRSS or as an envelope, checked as sustained, occasional or expansion; and the sustained stress again with the supports as the heat left them (a rest lifted off carries nothing).
- **Code stresses**: by the process piping code, the power piping code or the European piping standard's equations: hoop stress and minimum wall, sustained longitudinal stress, the displacement stress range and occasional stress (with your occasional factor), PASS or FAIL at every point.
- **Expansion joints**: bellows with the maker's rates (tied or not), hinged and gimbal joints that turn at their pin and carry the pressure thrust, and slip joints with the pressure on their sleeve and their packing's friction; every joint's opening, offset and angle in each case, for the maker's limits.
- **Jacketed pipe**: a core inside a jacket with its own pipe, material and heating or cooling conditions, the two joined at every node so their different growth stretches the one and squeezes the other; both checked, the jacket's pressure on its annulus.
- **Cold spring and buried pipe**: straight pipe made short and pulled together at installation, with its installed case; buried pipe held by soil springs along it from the soil's properties, elastic then yielding, with the soil's load at every point.
- **Results**: displacements, forces and moments, support loads for the civil team and their design loads over every load case with the case that governs each, nozzle loads in the nozzle's axes, steam turbine, compressor and pump nozzle checks against their standards' published criteria (coefficients and pump table values are your inputs), flange leakage by the equivalent pressure method, and an equilibrium check after every solve.
- **Workspaces** (0.7.15): File › Home starts each workspace (Piping, Vessels, Instruments, Checks), with the examples under filter chips; Vessels and Instruments have their own ribbon tabs and a place on the left bar.
- **Instruments** (0.7.9): a workspace of instrument checks, each a module. Thermowells (the full check from 0.7.17) calculate using the equations of ASME PTC 19.3 TW: the vortex shedding frequency (St V / B, St from the Reynolds number) against the well's natural frequency from a beam model of its shape with shear (straight, tapered or stepped, with the sensor, the fluid's added mass and the mounting factor), the standard's acceptance rules and in-line resonance velocity, the cyclic stress with its stress concentration against the fatigue limit, the steady stress with pressure, and the shank's and tip's pressure ratings; a graph of frequency over velocity; on their own or at a node of the piping, drawn on the pipe. Coefficients, allowables and fatigue limits are your inputs (check against your code edition). Orifice plates, restriction orifices and valve sizing are planned. Start one from File › Home › New › Thermowell, or the Instruments ribbon tab.
- **Pressure vessels**: vertical and horizontal vessels with heads, shell courses and cones: thickness for pressure with the liquid's static head, MAWP and MAP, nozzle reinforcement by area replacement, horizontal vessels on two saddles by Zick's method, vertical vessels on a skirt in wind and seismic with their anchor bolts and base ring, bolted flanges and covers, lifting lugs, trunnions and legs, the piping's loads checked on the vessel's nozzles, and external pressure with stiffening rings, hydrotest pressure, volume and weights, drawn to scale and in the report.
- **Dynamics**: natural frequencies and mode shapes with the mass each mode moves, each mode animated in the 3D view; a response spectrum on the modes (CQC), with its own spectrum in any direction and the missing-mass correction, checked as an occasional load; a harmonic load at a frequency, with damping.
- **Isometric and report**: an automatic 30° isometric with dimensions, symbols and result tags (print, SVG, or DXF and DWG with layers from 0.7.18), and a printed stress report with the title block, input echo, stress summary, support and nozzle loads, the isometric and the equilibrium checks, built from the sections you choose (0.7.23: order, full tables for chosen load cases, your notes, and what was checked and what was not, saved with the model).
- **Import and export**: plain-text piping component files (.pcf) from design tools, as a new model, and the model's geometry back out as one; elements pasted from a spreadsheet; results out to a spreadsheet (CSV).
- **Editing tools**: an expansion loop wizard, copy and mirror a section, insert a node, renumber, undo and redo everything.
- **Verified**: Help › Verification solves benchmark problems with known answers in front of you: beam theory, heated L-bends, Z-bends and an expansion loop against the flexibility method by hand, a bend's flexibility, the minimum wall equation on straight pipe and at a bend's intrados, pressure elongation, a tee branch's effective section modulus, a one-way rest lifting off, a gap closing, friction sliding and sticking, wind and static seismic on a cantilever and the occasional stress, a spring hanger sized by hand, a steam turbine's nozzle criteria, a flange's equivalent pressure, a relief valve's thrust, and the equilibrium of every example.
- **Basis and validation** (0.8.0): the report says what the results rest on: the code edition you give, the equations used, where each material's allowable stresses came from (or that they are still typical values), and every SIF or flexibility factor you gave with its source. Occasional loads are checked with every operating case, support loads are also given at the hot modulus, long spans are divided for the natural modes, and Help › Verification saves a printable validation report.
- **Worked examples**: a pump discharge with an expansion loop, a compressor suction line, a steam line on a pipe rack (one-way rests, friction, gapped guides, wind and seismic), a tank outlet with settlement and a sized spring hanger, a safety valve vent stack, an expansion joint between anchors, a vertical separator with its inlet line and a horizontal drum on saddles at full vacuum, boiler steam to a header on the power piping code, a buried hot water line, a steam-jacketed sulphur line, and an L-bend and a Z-bend to check by hand.

| | |
| --- | --- |
| ![The isometric drawing with dimensions, supports and stress ratio tags](docs/images/isometric.png) | ![The code stresses table, PASS or FAIL at every point](docs/images/results.png) |
| The isometric, drawn from the table | Code stresses at every point |
| ![The printed stress report](docs/images/report.png) | |
| The stress report, ready to print or save as PDF | |

## About the code checks

Datum Pipe calculates stresses using the published equations of ASME B31.3 (Process Piping) or, when chosen, ASME B31.1 (Power Piping) or EN 13480-3 (Metallic industrial piping). It does not contain the text, tables or figures of the standard. It is not affiliated with or endorsed by ASME or CEN.

The equations come from openly published engineering work: Barlow's thin-wall pressure formula and Lamé's thick-cylinder solution, the membrane theory of a torus for the wall of a bend, von Kármán's and Clark and Reissner's theory of curved tubes, A. R. C. Markl's fatigue tests of piping components (1952), Rodabaugh and George's work on pressure in bends (1957), and standard beam theory. Help › Sources in the app lists each equation with its reference.

Some values are tabulated in the standard, such as allowable stresses. In Datum Pipe these are inputs you enter. They are pre-filled with typical values worked out from published minimum material strengths and are marked "check against your code edition".

ASME, B31.1 and B31.3 are trademarks of the American Society of Mechanical Engineers.
Product and file-format names are trademarks of their owners and are used only to describe file compatibility.

## Build it yourself

```bash
npm ci
npm run build:ui
cargo build -p datum-pipe --release
```

Checks: `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `npm run check:ui`, `npm run test:ui`, `cargo deny check`. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Part of the Datum family

Free, open-source desktop tools for engineers, scientists, researchers and analysts: [edgar-mendonca.github.io/Datum](https://edgar-mendonca.github.io/Datum). MIT licence; see [NOTICE](NOTICE) for third-party code and data.


## The apps

| | App | What it is for | Latest | |
| :---: | --- | --- | --- | --- |
| <img src="brand/datum-plan-icon.svg" width="56" alt=""> | **[Datum Plan](https://edgar-mendonca.github.io/Datum/apps/plan)** | Plan, schedule, track and report projects. For project managers, planners, engineers and contractors. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Plan?label=&color=0B5CAD)](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Plan/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Plan) |
| <img src="brand/datum-plot-icon.svg" width="56" alt=""> | **[Datum Plot](https://edgar-mendonca.github.io/Datum/apps/plot)** | Analyse data and make publication-ready graphs. For scientists, researchers, lab teams and students. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Plot?label=&color=0E8C7F)](https://github.com/Edgar-Mendonca/Datum-Plot/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Plot/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Plot) |
| <img src="brand/datum-atlas-icon.svg" width="56" alt=""> | **[Datum Atlas](https://edgar-mendonca.github.io/Datum/apps/atlas)** | Choose materials with property charts and selection indices. For design and materials engineers, and students. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Atlas?label=&color=6C4AB6)](https://github.com/Edgar-Mendonca/Datum-Atlas/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Atlas/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Atlas) |
| <img src="brand/datum-sim-icon.svg" width="56" alt=""> | **[Datum Sim](https://edgar-mendonca.github.io/Datum/apps/sim)** | Model and simulate dynamic systems: block diagrams, control and motors. For control, mechanical, electrical, process and mechatronics engineers. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Sim?label=&color=C2410C)](https://github.com/Edgar-Mendonca/Datum-Sim/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Sim/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Sim) |
| <img src="brand/datum-calc-icon.svg" width="56" alt=""> | **[Datum Calc](https://edgar-mendonca.github.io/Datum/apps/calc)** | Engineering calculations with real units, readable maths, checks and a printable calc sheet. For every engineer who writes calculations. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Calc?label=&color=A8650F)](https://github.com/Edgar-Mendonca/Datum-Calc/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Calc/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Calc) |
| <img src="brand/datum-mesh-icon.svg" width="56" alt=""> | **[Datum Mesh](https://edgar-mendonca.github.io/Datum/apps/mesh)** | Finite-element analysis: stresses, deflections and temperatures in parts and frames, with a verification report. For mechanical, structural and process engineers. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Mesh?label=&color=B83250)](https://github.com/Edgar-Mendonca/Datum-Mesh/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Mesh/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Mesh) |
| <img src="brand/datum-pipe-icon.svg" width="56" alt=""> | **[Datum Pipe](https://edgar-mendonca.github.io/Datum/apps/pipe)** | Pipe stress analysis: displacements, support and nozzle loads, code stresses and an automatic isometric. For piping, stress and plant engineers. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Pipe?label=&color=4D7C0F)](https://github.com/Edgar-Mendonca/Datum-Pipe/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Pipe/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Pipe) |
| <img src="brand/datum-schema-icon.svg" width="56" alt=""> | **[Datum Schema](https://edgar-mendonca.github.io/Datum/apps/schema)** | Intelligent P&IDs and process flow diagrams: draw, check and list. For process, piping and instrument engineers. | [![release](https://img.shields.io/github/v/release/Edgar-Mendonca/Datum-Schema?label=&color=9C1F84)](https://github.com/Edgar-Mendonca/Datum-Schema/releases/latest) | [Download](https://github.com/Edgar-Mendonca/Datum-Schema/releases/latest) · [Repo](https://github.com/Edgar-Mendonca/Datum-Schema) |

