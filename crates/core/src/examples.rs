//! The worked examples (File › Examples), built in code so they always match the engine.

use crate::doc::{Doc, Item, Op};
use crate::model::{BendKind, Comp, Element, Model, Nozzle, Pipe, RigidKind, Support, SupKind, TeeKind, K0};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Example {
    pub id: &'static str,
    pub name: &'static str,
    pub what: &'static str,
}

pub fn list() -> Vec<Example> {
    vec![
        Example { id: "blank", name: "New piping model", what: "An empty model: type the first element in the table." },
        Example { id: "pump", name: "Pump discharge with an expansion loop", what: "6\" hot water from a pump nozzle to a header, an expansion loop, rests and a guide; nozzle loads checked." },
        Example { id: "compressor", name: "Compressor suction to a header", what: "8\" suction line from a header down to a compressor nozzle, a spring hanger, nozzle loads in the nozzle's axes." },
        Example { id: "steam", name: "Steam line on a pipe rack", what: "8\" insulated steam at 250 °C along a rack: rests, guides and a line stop, then down to a turbine." },
        Example { id: "tank", name: "Tank outlet with settlement", what: "10\" tank outlet with a valve; the tank settles 12 mm (case 2) and the nozzle grows when hot." },
        Example { id: "relief", name: "Safety valve vent stack", what: "4\" steam safety valve on a header, discharging up a vent stack to the open air: the valve's thrust as an occasional load." },
        Example { id: "bellows", name: "Expansion joint between anchors", what: "8\" steam in a straight run with an untied bellows: guides each side, and main anchors that take the pressure thrust." },
        Example { id: "hinged", name: "Hinged joints in an offset", what: "8\" hot water at 150 °C between two main anchors 40 m apart: two hinged joints in a 7 m offset leg take both runs' growth, and the hinges carry the pressure thrust." },
        Example { id: "slip", name: "Slip joint between anchors", what: "6\" hot water at 120 °C, 40 m between main anchors with a slip joint in the middle: the pressure on its sleeve and its packing's friction go to the anchors." },
        Example { id: "jacketed", name: "Steam-jacketed sulphur line", what: "4\" molten sulphur at 140 °C in a 6\" steam jacket at 148 °C: the core and jacket grow differently, and the jacket is hot before the sulphur flows (case 2)." },
        Example { id: "thermowells", name: "Thermowells on their own", what: "Three wells checked without a piping model: a tapered well in cooling water, a long straight well in fast water that fails, and a stepped well in gas behind a shielded nozzle." },
        Example { id: "twworked", name: "Thermowells: two worked examples", what: "A tapered well in steam and a stepped well in hot water, the cases Help › Verification checks against their published answers." },
        Example { id: "separator", name: "Vertical separator V-101", what: "A pressure vessel: 1.8 m two-phase separator with 2:1 heads at 16 bar and 200 °C; shell and head thickness, MAWP, test pressure and weights." },
        Example { id: "drum", name: "Horizontal drum D-201 on saddles", what: "A pressure vessel: 2.4 m horizontal drum on two 120° saddles; shell and heads, nozzles, and the saddle stresses by Zick's method." },
        Example { id: "power", name: "Boiler steam to a header (power piping)", what: "6\" Sch 80 steam at 300 °C and 40 bar, checked with the power piping code's equations: three bends and a rest between the boiler outlet and a header, and wind." },
        Example { id: "buried", name: "Buried hot water line", what: "DN 200 hot water at 90 °C buried 1.5 m deep in sand for 60 m, rising at a bend to an anchored pump-house wall: the soil holds it, and it slides at the bend." },
        Example { id: "header", name: "Cooling water header with branches", what: "10\" cooling water header with a welding tee, a reducer to 8\", a flanged joint and a reinforced branch; a 6\" branch with a gate valve. Every kind of fitting in one line." },
        Example { id: "lbend", name: "A simple L-bend", what: "6\" carbon steel at 200 °C between two anchors, with a long-radius bend. Check it by hand." },
        Example { id: "zbend", name: "A Z-bend", what: "6\" carbon steel at 250 °C: two bends between two anchors, the classic hand-check case." },
    ]
}

/// An example with a test pressure on a process piping line includes the hydrotest case (0.8.9),
/// so its pressure test is checked in full (the longitudinal limit needs that case) and the
/// example opens with every check made.
pub fn get(id: &str) -> Option<Model> {
    let m = build(id)?;
    if m.settings.hydro || m.settings.code != crate::code::PipingCode::Process || !m.conds.iter().any(|c| c.hydro > 0.0) {
        return Some(m);
    }
    let mut d = Doc::new(m);
    let mut st = d.m.settings.clone();
    st.hydro = true;
    d.apply(Op::SetSettings { s: st, units: d.m.units.clone() }).expect("hydrotest case");
    Some(d.m)
}

fn build(id: &str) -> Option<Model> {
    match id {
        "blank" => Some(Model::new()),
        "pump" => Some(pump()),
        "compressor" => Some(compressor()),
        "steam" => Some(steam()),
        "tank" => Some(tank()),
        "relief" => Some(relief()),
        "bellows" => Some(bellows()),
        "separator" => Some(separator()),
        "drum" => Some(drum()),
        "header" => Some(header()),
        "lbend" => Some(lbend()),
        "zbend" => Some(zbend()),
        "power" => Some(power()),
        "buried" => Some(buried()),
        "jacketed" => Some(jacketed()),
        "hinged" => Some(hinged()),
        "slip" => Some(slip()),
        "thermowells" => Some(thermowells()),
        "twworked" => Some(twworked()),
        _ => None,
    }
}

/// Builds a model from rows of (from, to, dx, dy, dz) in metres, all with the first pipe,
/// material and line conditions.
pub fn table(name: &str, rows: &[(u32, u32, f64, f64, f64)]) -> Doc {
    let mut m = Model::new();
    m.name = name.into();
    let (p, mat, c) = (m.pipes[0].id, m.materials[0].id, m.conds[0].id);
    let mut d = Doc::new(m);
    for &(from, to, dx, dy, dz) in rows {
        d.apply(Op::Add { item: Item::Element(Element { from, to, d: [dx, dy, dz], pipe: p, material: mat, cond: c, ..Default::default() }), after: None }).expect("example row");
    }
    d
}

fn bend(d: &mut Doc, at: u32) {
    let mut e = d.m.elements.iter().find(|e| e.to == at).expect("bend element").clone();
    e.comp = Comp::Bend { bend: BendKind::Long, r: 0.0 };
    d.apply(Op::Set { item: Item::Element(e) }).expect("bend");
}
pub(crate) fn support(d: &mut Doc, node: u32, kind: SupKind, tag: &str) {
    // Rests are one-way, as new rests are in the window.
    let one_way = kind == SupKind::Rest;
    d.apply(Op::Add { item: Item::Support(Support { node, kind, tag: tag.into(), one_way, ..Default::default() }), after: None }).expect("support");
}
fn conditions(d: &mut Doc, name: &str, t: [f64; 3], p: [f64; 3], hydro: f64) {
    let mut c = d.m.conds[0].clone();
    c.name = name.into();
    // Cases 1–3 as given; 4–9 unused (the installed temperature, no pressure).
    c.t = [d.m.settings.ambient; crate::model::N_OPE];
    c.p = [0.0; crate::model::N_OPE];
    for i in 0..3 {
        c.t[i] = K0 + t[i];
        c.p[i] = p[i] * 1e5;
    }
    c.hydro = hydro * 1e5;
    d.apply(Op::Set { item: Item::Cond(c) }).expect("conditions");
}
fn meta(d: &mut Doc, name: &str, line: &str, notes: &str) {
    let mut pr = d.m.project.clone();
    pr.project = "Datum Pipe worked examples".into();
    pr.line = line.into();
    pr.calc = format!("EX-{line}");
    pr.rev = "A".into();
    d.apply(Op::SetMeta { name: name.into(), notes: notes.into(), project: pr }).expect("meta");
}

fn relief() -> Model {
    // The valve on the header nozzle (anchored), a short riser, 1.5 m east to a rest under the bend,
    // then 3 m up to the open end, guided halfway.
    let mut d = table("Safety valve vent stack", &[(10, 20, 0.0, 0.6, 0.0), (20, 25, 0.0, 0.3, 0.0), (25, 30, 1.5, 0.0, 0.0), (30, 35, 0.0, 1.5, 0.0), (35, 40, 0.0, 1.5, 0.0)]);
    pipe(&mut d, "4", "40", 0.0, 0.0);
    rigid(&mut d, 20, RigidKind::Valve, 120.0);
    bends(&mut d, &[25, 30]);
    conditions(&mut d, "Steam vent 200 °C", [200.0, 21.0, 21.0], [0.0, 0.0, 0.0], 0.0);
    support(&mut d, 10, SupKind::Anchor, "PSV-1 inlet");
    support(&mut d, 30, SupKind::Rest, "S-30");
    support(&mut d, 35, SupKind::Guide, "G-35");
    // Example values: 3 kg/s of steam (k 1.3, 18.015 kg/kmol) relieving at 200 °C, out of the
    // stack's open end; the bore of the 4" pipe is the exit; a dynamic load factor of 2.
    let rv = crate::relief::Relief { name: "PSV-1".into(), node: 40, flow: 3.0, k: 1.3, temp: K0 + 200.0, mw: 18.015, ..Default::default() };
    d.apply(Op::SetReliefs { list: vec![rv] }).expect("relief valve");
    // The stack's growth lifts the pipe off the rest S-30 when hot: check the sustained stress with
    // it lifted off too (SUS-OPE1, 0.7.8).
    let mut st = d.m.settings.clone();
    st.sus_ope = true;
    d.apply(Op::SetSettings { s: st, units: "SI".into() }).expect("sustained with hot supports");
    meta(&mut d, "Safety valve vent stack", "4\"-SV-01", "A safety valve on a steam header, its 4\" Sch 40 outlet running east and then up a 3 m vent stack to the open air. When the valve lifts, the steam leaving the stack pushes it back down: 3 kg/s at 200 °C (example values) with a dynamic load factor of 2. OPE1+RV adds the thrust to the hot operating case; OCC RV checks the sustained stress plus the thrust's own stress against 1.33 Sh. Hot, the stack's growth lifts the line off the rest S-30: SUS-OPE1 checks the sustained stress with it lifted off.");
    d.m
}

fn bellows() -> Model {
    // 24 m between main anchors with an untied bellows in the middle, two guides each side.
    let mut d = table("Expansion joint between anchors", &[(10, 20, 6.0, 0.0, 0.0), (20, 30, 5.6, 0.0, 0.0), (30, 31, 0.4, 0.0, 0.0), (31, 40, 6.0, 0.0, 0.0), (40, 50, 6.0, 0.0, 0.0)]);
    pipe(&mut d, "8", "40", 0.075, 12.0);
    conditions(&mut d, "Steam 200 °C", [200.0, 21.0, 21.0], [10.0, 0.0, 0.0], 16.0);
    // Example values for an 8" single bellows: take yours from the maker.
    let b = crate::model::Bellows { axial: 3e5, lateral: 1.5e6, angular: 6e4, torsion: 0.0, area: 0.045, tied: false, mass: 45.0, ..Default::default() };
    let mut e = d.m.elements.iter().find(|e| e.to == 31).expect("joint").clone();
    e.comp = Comp::Bellows(b);
    d.apply(Op::Set { item: Item::Element(e) }).expect("bellows");
    support(&mut d, 10, SupKind::Anchor, "MA-10");
    support(&mut d, 50, SupKind::Anchor, "MA-50");
    for n in [20, 30, 31, 40] {
        support(&mut d, n, SupKind::Rest, &format!("S-{n}"));
        support(&mut d, n, SupKind::Guide, &format!("G-{n}"));
    }
    meta(&mut d, "Expansion joint between anchors", "8\"-ST-201", "8\" Sch 40 insulated steam at 200 °C and 10 bar, 24 m straight between main anchors, with an untied bellows expansion joint in the middle (example rates and an effective area of 0.045 m²) and guides each side of it. The joint takes the thermal growth with a small spring force, but the pressure on its effective area (45 kN at 10 bar) pushes the pipe apart: the main anchors carry that thrust in every case with pressure.");
    d.m
}

/// Two hinged joints in an offset (0.7.16): both 20 m runs grow towards the leg between them, which
/// moves sideways on its two hinges (pins up). The hinges carry the pressure thrust.
fn hinged() -> Model {
    let mut d = table("Hinged joints in an offset", &[(10, 20, 10.0, 0.0, 0.0), (20, 30, 10.0, 0.0, 0.0), (30, 31, 0.0, 0.0, 1.0), (31, 32, 0.0, 0.0, 0.5), (32, 33, 0.0, 0.0, 4.0), (33, 34, 0.0, 0.0, 0.5), (34, 40, 0.0, 0.0, 1.0), (40, 50, 10.0, 0.0, 0.0), (50, 60, 10.0, 0.0, 0.0)]);
    pipe(&mut d, "8", "40", 0.05, 920.0);
    bends(&mut d, &[30, 40]);
    conditions(&mut d, "Hot water 150 °C", [150.0, 21.0, 21.0], [12.0, 0.0, 0.0], 19.5);
    // Example values for an 8" hinged joint: take yours from the maker.
    for at in [32, 34] {
        let b = crate::model::Bellows { angular: 4e4, mass: 90.0, joint: crate::model::JointKind::Hinged, pin: [0.0, 1.0, 0.0], ..Default::default() };
        let mut e = d.m.elements.iter().find(|e| e.to == at).expect("joint").clone();
        e.comp = Comp::Bellows(b);
        d.apply(Op::Set { item: Item::Element(e) }).expect("hinged joint");
    }
    support(&mut d, 10, SupKind::Anchor, "MA-10");
    support(&mut d, 60, SupKind::Anchor, "MA-60");
    for n in [20, 31, 33, 50] {
        support(&mut d, n, SupKind::Rest, &format!("S-{n}"));
    }
    support(&mut d, 20, SupKind::Guide, "G-20");
    support(&mut d, 50, SupKind::Guide, "G-50");
    meta(&mut d, "Hinged joints in an offset", "8\"-HW-401", "8\" Sch 40 hot water at 150 °C and 12 bar, two 20 m runs between main anchors MA-10 and MA-60, joined by a 7 m offset leg with a hinged joint near each end (pins up, example angular rate 40 kN·m/rad). Hot, the runs grow about 50 mm each towards the leg, which moves sideways on its hinges. The hinges carry the pressure thrust, so the anchors carry only the hinges' and the pipe's small bending loads. Results › Expansion joints gives each joint's angle for the maker's limits.");
    d.m
}

/// A slip joint between main anchors (0.7.16): it slides as the line grows, the pressure on its
/// sleeve pushes the anchors apart, and its packing's friction adds to them when it moves.
fn slip() -> Model {
    let mut d = table("Slip joint between anchors", &[(10, 20, 6.0, 0.0, 0.0), (20, 30, 6.0, 0.0, 0.0), (30, 40, 7.7, 0.0, 0.0), (40, 41, 0.6, 0.0, 0.0), (41, 50, 7.7, 0.0, 0.0), (50, 60, 6.0, 0.0, 0.0), (60, 70, 6.0, 0.0, 0.0)]);
    pipe(&mut d, "6", "40", 0.05, 940.0);
    conditions(&mut d, "Hot water 120 °C", [120.0, 21.0, 21.0], [10.0, 0.0, 0.0], 15.0);
    // Example values for a 6" slip joint: sleeve area 0.025 m², packing friction 8 kN.
    let b = crate::model::Bellows { axial: 0.0, area: 0.025, mass: 70.0, joint: crate::model::JointKind::Slip, friction: 8000.0, ..Default::default() };
    let mut e = d.m.elements.iter().find(|e| e.to == 41).expect("joint").clone();
    e.comp = Comp::Bellows(b);
    d.apply(Op::Set { item: Item::Element(e) }).expect("slip joint");
    support(&mut d, 10, SupKind::Anchor, "MA-10");
    support(&mut d, 70, SupKind::Anchor, "MA-70");
    for n in [20, 30, 40, 41, 50, 60] {
        support(&mut d, n, SupKind::Rest, &format!("S-{n}"));
    }
    for n in [30, 40, 41, 50] {
        support(&mut d, n, SupKind::Guide, &format!("G-{n}"));
    }
    meta(&mut d, "Slip joint between anchors", "6\"-HW-501", "6\" Sch 40 hot water at 120 °C and 10 bar, 40 m straight between main anchors MA-10 and MA-70, with a slip joint in the middle (example sleeve area 0.025 m² and packing friction 8 kN) and guides each side of it. The joint slides as the line grows, so the pipe stays nearly unstressed; but the pressure on the sleeve (25 kN at 10 bar) and, hot, the packing's friction both go to the main anchors. Results › Expansion joints gives the joint's travel and friction in each case.");
    d.m
}

/// A vertical two-phase separator: the vessel worked example (example values throughout: the
/// allowable stresses, joint efficiencies and yield strength are to be checked against the code
/// edition and the material certificate).
fn separator() -> Model {
    use crate::vessel::{Part, PartKind, VNozzle, Vessel};
    // The inlet line: 8" Sch 80 from N1's flange, 2 m out, 4 m down, 3 m along to an anchor, at the
    // vessel's 16 bar and 200 °C. N1 moves with the vessel when hot: 2 mm out, 15 mm up (the shell
    // and skirt growing from the base, 7 m below).
    let mut d = table("Vertical separator V-101", &[(10, 20, 2.0, 0.0, 0.0), (20, 30, 0.0, -4.0, 0.0), (30, 40, 3.0, 0.0, 0.0)]);
    pipe(&mut d, "8", "80", 0.0, 850.0);
    bends(&mut d, &[20, 30]);
    conditions(&mut d, "Separator inlet 200 °C", [200.0, 21.0, 21.0], [16.0, 0.0, 0.0], 25.0);
    support(&mut d, 10, SupKind::Anchor, "V-101 N1");
    displace(&mut d, 10, 0, [0.002, 0.015, 0.0, 0.0, 0.0, 0.0]);
    support(&mut d, 30, SupKind::Rest, "S-30");
    support(&mut d, 40, SupKind::Anchor, "A-40");
    nozzle(&mut d, 10, "V-101 N1", [1.0, 0.0, 0.0], [0.0; 4]);
    let n1 = d.m.nozzles[0].id;
    let noz = |name: &str, part: usize, pos: f64, angle: f64, nps: &str, sch: &str, leg: f64, pad: (f64, f64, f64)| {
        let (od, t) = crate::library::pipe(nps, sch).expect("nozzle size");
        VNozzle { name: name.into(), part, pos, angle, nps: nps.into(), od, t, pipe: true, leg, pad_od: pad.0, pad_t: pad.1, pad_leg: pad.2, proj: 0.25, link: 0 }
    };
    let head = |name: &str| Part { name: name.into(), kind: PartKind::Ellipsoidal, d: 1.8, len: 0.0, t: 0.016, e: 1.0 };
    let v = Vessel {
        name: "V-101".into(),
        vertical: true,
        p: 16e5,
        temp: K0 + 200.0,
        s: 138e6,
        s_cold: 138e6,
        sy: 260e6,
        corrosion: 0.003,
        under: 0.0,
        rho: 7850.0,
        liquid: 850.0,
        level: 1.8,
        extra: 1500.0,
        parts: vec![head("Bottom head"), Part { name: "Shell".into(), kind: PartKind::Cylinder, d: 1.8, len: 6.0, t: 0.016, e: 0.85 }, head("Top head")],
        nozzles: vec![
            VNozzle { link: n1, ..noz("N1 inlet", 1, 4.5, 0.0, "8", "80", 0.010, (0.38, 0.016, 0.010)) },
            noz("N2 gas outlet", 2, 0.0, 0.0, "6", "80", 0.008, (0.3, 0.016, 0.008)),
            noz("N3 liquid outlet", 0, 0.0, 0.0, "4", "160", 0.008, (0.18, 0.016, 0.008)),
            // The manway's neck is rolled from 16 mm plate (no pipe under-tolerance).
            VNozzle { name: "M1 manway".into(), part: 1, pos: 1.2, angle: 180.0, nps: String::new(), od: 0.54, t: 0.016, pipe: false, leg: 0.012, pad_od: 0.84, pad_t: 0.016, pad_leg: 0.012, proj: 0.3, link: 0 },
        ],
        saddles: None,
        // On a 2.5 m skirt with a base ring and twelve M30 anchor bolts (root diameter 26.2 mm),
        // in a 1 kPa wind and 0.15 g of static seismic (example values).
        skirt: Some(crate::vessel::Skirt { h: 2.5, t: 0.012, ring_od: 2.25, ring_id: 1.55, ring_t: 0.03, bolts: 12, bolt_d: 0.0262, bc: 2.05, bolt_s: 140e6, bearing: 7e6 }),
        seis: 0.15,
        // The manway's bolted cover (example dimensions and gasket factors: take yours from the
        // flange standard and the gasket maker).
        flanges: vec![crate::vessel::BodyFlange { name: "M1 cover".into(), ..Default::default() }],
        // Two 30 mm lifting lugs on the top head, lifted at 30° from vertical with an impact factor of 1.5.
        lifting: Some(crate::vessel::Lifting::default()),
        ..Default::default()
    };
    let mut st = d.m.settings.clone();
    st.wind_q = 1000.0;
    d.apply(Op::SetSettings { s: st, units: "SI".into() }).expect("wind");
    d.apply(Op::SetVessels { list: vec![v] }).expect("vessel");
    meta(&mut d, "Vertical separator V-101", "V-101", "A vertical two-phase separator: 1800 mm inside diameter, 6000 mm between tangent lines, 2:1 semi-ellipsoidal heads, an 8\" inlet, 6\" gas and 4\" liquid outlets and a 20\" manway with reinforcing pads; 16 bar and 200 °C, 3 mm corrosion allowance; carbon steel plate with an allowable stress of 138 MPa hot and cold and a yield of 260 MPa (example values); shell joint efficiency 0.85 (spot radiography), seamless heads 1.0. The liquid (850 kg/m³) stands 1.8 m above the bottom tangent line in operation; internals and platforms add 1500 kg. It stands on a 2.5 m skirt with a base ring and twelve M30 anchor bolts, in a 1 kPa wind (Analysis settings) and 0.15 g of static seismic. Open the Vessels view for the thicknesses, the MAWP, the test pressure and the weights. The 8\" inlet line is modelled too: its loads on N1 (a nozzle point in the piping) are checked on N1's neck.");
    d.m
}

/// A horizontal drum on two saddles: the second vessel example (example values throughout).
fn drum() -> Model {
    use crate::vessel::{Part, PartKind, Saddles, VNozzle, Vessel};
    let mut d = Doc::new(Model::new());
    let head = |name: &str| Part { name: name.into(), kind: PartKind::Ellipsoidal, d: 2.4, len: 0.0, t: 0.014, e: 1.0 };
    let noz = |name: &str, part: usize, pos: f64, angle: f64, nps: &str, sch: &str, pad: (f64, f64)| {
        let (od, t) = crate::library::pipe(nps, sch).expect("nozzle size");
        VNozzle { name: name.into(), part, pos, angle, nps: nps.into(), od, t, pipe: true, leg: 0.008, pad_od: pad.0, pad_t: pad.1, pad_leg: if pad.0 > 0.0 { 0.008 } else { 0.0 }, proj: 0.25, link: 0 }
    };
    let v = Vessel {
        name: "D-201".into(),
        vertical: false,
        p: 10e5,
        temp: K0 + 150.0,
        s: 138e6,
        s_cold: 138e6,
        sy: 260e6,
        corrosion: 0.003,
        under: 0.0,
        rho: 7850.0,
        liquid: 1000.0,
        level: 1.6,
        extra: 1000.0,
        parts: vec![head("Left head"), Part { name: "Shell".into(), kind: PartKind::Cylinder, d: 2.4, len: 9.0, t: 0.014, e: 0.85 }, head("Right head")],
        nozzles: vec![noz("N1 inlet", 1, 1.5, 0.0, "8", "80", (0.38, 0.014)), noz("N2 outlet", 1, 7.5, 180.0, "6", "80", (0.3, 0.014)), noz("N3 vent", 2, 0.0, 0.0, "2", "160", (0.0, 0.0))],
        saddles: Some(Saddles { a: 0.6, theta: 120.0, b: 0.3, welded: true, rings: false }),
        // Full vacuum when it is drained hot (the steam-out case), with rings every 3 m.
        pe: 1.0e5,
        ring_spacing: 3.0,
        ring_i: 3.0e-6,
        ..Default::default()
    };
    d.apply(Op::SetVessels { list: vec![v] }).expect("vessel");
    meta(&mut d, "Horizontal drum D-201 on saddles", "D-201", "A horizontal drum: 2400 mm inside diameter, 9000 mm between tangent lines, 2:1 semi-ellipsoidal heads, 14 mm plate; 10 bar and 150 °C, 3 mm corrosion allowance; allowable stress 138 MPa, yield 260 MPa (example values); shell joint efficiency 0.85, seamless heads. Two 120° saddles 300 mm wide, welded, 600 mm from the tangent lines (within R/2, so the heads stiffen the shell there). Liquid 1.6 m deep in operation; the saddles carry the heavier of the operating weight and the weight full of water. Open the Vessels view for the shell, heads, nozzles and the saddle stresses by Zick's method.");
    d.m
}

fn lbend() -> Model {
    let mut d = table("A simple L-bend", &[(10, 20, 6.0, 0.0, 0.0), (20, 30, 0.0, 0.0, -4.0)]);
    bend(&mut d, 20);
    conditions(&mut d, "Hot gas 200 °C", [200.0, 21.0, 21.0], [10.0, 0.0, 0.0], 16.0);
    support(&mut d, 10, SupKind::Anchor, "A-10");
    support(&mut d, 30, SupKind::Anchor, "A-30");
    meta(&mut d, "A simple L-bend", "L-BEND", "6\" Sch 40 carbon steel, 6 m east then 4 m north with a long-radius bend, anchored at both ends; 200 °C and 10 bar. The thermal end forces can be checked by hand with the guided-cantilever or elastic centre method.");
    d.m
}

/// Power piping: boiler steam up from an outlet and along to a header, checked with the power
/// piping code's equations (occasional factor 1.2 for the wind).
fn power() -> Model {
    let mut d = table("Boiler steam to a header", &[
        (10, 20, 0.0, 4.0, 0.0), (20, 30, 5.0, 0.0, 0.0), (30, 40, 5.0, 0.0, 0.0), (40, 50, 0.0, 0.0, -4.0), (50, 60, 3.0, 0.0, 0.0),
    ]);
    pipe(&mut d, "6", "80", 0.08, 15.0);
    bends(&mut d, &[20, 40, 50]);
    conditions(&mut d, "Steam 300 °C", [300.0, 150.0, 330.0], [40.0, 10.0, 45.0], 60.0);
    // Four operating conditions (0.7.10): normal, start-up, upset, and hot standby without pressure.
    let mut c = d.m.conds[0].clone();
    c.t[3] = K0 + 100.0;
    d.apply(Op::Set { item: Item::Cond(c) }).expect("standby");
    support(&mut d, 10, SupKind::Anchor, "Boiler outlet");
    support(&mut d, 30, SupKind::Rest, "S-30");
    support(&mut d, 60, SupKind::Anchor, "Header");
    let mut st = d.m.settings.clone();
    st.code = crate::code::PipingCode::Power;
    st.occ_k = 1.2;
    st.wind_q = 700.0;
    st.wind_dir = [0.0, 0.0, -1.0];
    d.apply(Op::SetSettings { s: st, units: "SI".into() }).expect("power piping settings");
    meta(&mut d, "Boiler steam to a header", "6\"-MS-101", "6\" Sch 80 carbon steel steam at 300 °C and 40 bar with 80 mm of insulation, from a boiler outlet (anchor) up 4 m and along to a header (anchor), with a rest at 30 and a design wind of 0.7 kPa. Checked with the power piping code's equations: sustained P Do/4t + 0.75 i M/Z, occasional against 1.2 Sh, range i Mc/Z. Four operating cases: 1 normal (300 °C, 40 bar), 2 start-up (150 °C, 10 bar), 3 upset (330 °C, 45 bar) and 4 hot standby (100 °C, no pressure); with four, the range between the hottest (3) and the coldest (4) is checked too.");
    d.m
}

/// Buried pipe: a hot water line in sand, rising at a bend to an anchor in a pump-house wall.
fn buried() -> Model {
    let mut rows: Vec<(u32, u32, f64, f64, f64)> = (0..12u32).map(|k| (10 * (k + 1), 10 * (k + 2), 5.0, 0.0, 0.0)).collect();
    rows.push((130, 140, 0.0, 0.0, 6.0));
    rows.push((140, 150, 0.0, 1.5, 0.0));
    let mut d = table("Buried hot water line", &rows);
    pipe(&mut d, "DN200", "40", 0.0, 1000.0);
    bends(&mut d, &[130, 140]);
    conditions(&mut d, "Hot water 90 °C", [90.0, 21.0, 21.0], [10.0, 0.0, 0.0], 15.0);
    support(&mut d, 10, SupKind::Anchor, "Buried anchor block");
    support(&mut d, 150, SupKind::Anchor, "Pump-house wall");
    d.apply(Op::SetSoils { list: vec![crate::soil::Soil { id: 1, name: "Medium dense sand".into(), depth: 1.5, gamma: 18_000.0, phi: 32.0, ..Default::default() }] }).expect("soil");
    for e in d.m.elements.clone() {
        if e.to <= 140 {
            d.apply(Op::Set { item: Item::Element(Element { soil: 1, ..e }) }).expect("buried");
        }
    }
    meta(&mut d, "Buried hot water line", "DN200-HW-501", "DN 200 Sch 40 (219.1 mm, a metric size) carbon steel hot water at 90 °C and 10 bar, buried 1.5 m deep (to the centre line) in medium dense sand (γ 18 kN/m³, φ 32°) for 60 m east from an anchor block, then a bend and 6 m south to a bend that rises 1.5 m out of the ground to an anchor in the pump-house wall. The soil holds the line along its length; near the bends it yields and the pipe slides through it. Soil values are examples: take yours from the soil report.");
    d.m
}

/// A steam-jacketed molten sulphur line (0.7.13): a 4" core in a 6" jacket all along, an L between
/// Thermowells on their own (0.7.15; the full check 0.7.17): the Instruments workspace without a
/// piping model. Three wells, none at a node, so each has its own flow and pressure.
fn thermowells() -> Model {
    use crate::thermowell::{Mount, Thermowell, WellShape};
    let mut d = Doc::new(Model::new());
    meta(&mut d, "Thermowells on their own", "TW", "Three thermowells checked on their own, without a piping model (Instruments), by the full check: the Strouhal number from the Reynolds number, the acceptance rules of ASME PTC 19.3 TW, the mounting factor and the stress concentration at the root, the sensor in the bore and the tip's pressure rating. TW-101: a tapered well welded into a flange, in cooling water at 3 m/s, well clear of resonance. TW-102: a long straight threaded well in water at 4 m/s: its natural frequency is too close to the vortex shedding frequency, so it fails; try it shorter or tapered. TW-103: a stepped well in natural gas at 12 m/s with 50 mm of it shielded in the nozzle. Every coefficient and limit is an input with a typical value: check against your standard.");
    let full = Thermowell { st_auto: true, rule: crate::thermowell::FreqRule::Ptc, mount: Mount::Welded, fillet: 0.003, tip_t: 0.0064, rho_s: 2700.0, e_ref: 195e9, ..Default::default() };
    let wells = vec![
        Thermowell { name: "TW-101".into(), shape: WellShape::Tapered, length: 0.2, root: 0.032, tip: 0.022, bore: 0.0066, velocity: 3.0, rho_f: 998.0, visc: 1e-3, pressure: 6e5, ..full.clone() },
        Thermowell { name: "TW-102".into(), shape: WellShape::Straight, length: 0.4, root: 0.022, tip: 0.022, bore: 0.0066, mount: Mount::Threaded, velocity: 4.0, rho_f: 998.0, visc: 1e-3, pressure: 6e5, ..full.clone() },
        Thermowell { name: "TW-103".into(), shape: WellShape::Stepped, length: 0.23, root: 0.032, tip: 0.019, bore: 0.0066, step: 0.1, fillet_step: 0.003, shield: 0.05, sensor: 0.05, velocity: 12.0, rho_f: 45.0, visc: 1.2e-5, pressure: 60e5, ..full },
    ];
    d.apply(Op::SetThermowells { list: wells }).expect("thermowells");
    d.m
}

/// Two worked thermowells (0.7.17), the cases Help › Verification checks against their published
/// answers: a tapered well welded in, in steam; a stepped well threaded in, in hot water.
fn twworked() -> Model {
    use crate::thermowell::{FreqRule, Mount, Thermowell, WellShape};
    let (psi, inch) = (6894.757293168, 0.0254);
    let mut d = Doc::new(Model::new());
    meta(&mut d, "Thermowells: two worked examples", "TW", "The two thermowells that Help › Verification checks against their published answers. TW-S: a tapered well welded in, in superheated steam at 90 m/s and 16 bar (the ASME PTC 19.3 TW example problem, in SI). TW-W: a stepped well threaded in, in hot water at 10 m/s. The natural frequency comes from the beam model (with shear), within a few per cent of the standard's fitted equation; everything else follows the standard's equations.");
    let wells = vec![
        Thermowell { name: "TW-S".into(), shape: WellShape::Tapered, length: 4.06 * inch, root: 1.5 * inch, tip: 1.0 * inch, bore: 0.26 * inch, tip_t: 0.188 * inch, e: 27.5e6 * psi, e_ref: 29.3e6 * psi, allow: 19.8e3 * psi, fatigue: 3.0e3 * psi, rho_m: 0.284 * 27679.9047102, rho_s: 169.0 * 16.01846337396, mount: Mount::Welded, velocity: 295.0 * 0.3048, rho_f: 0.499 * 16.01846337396, visc: 0.0171e-3, pressure: 235.0 * psi, st_auto: true, rule: FreqRule::Ptc, ..Default::default() },
        Thermowell { name: "TW-W".into(), shape: WellShape::Stepped, length: 0.19, root: 0.0222, tip: 0.0127, bore: 0.0066, step: 0.19 - 0.0635, tip_t: 0.0048, fillet_step: 0.0032, e: 191e9, e_ref: 195e9, allow: 122e6, fatigue: 37.2e6, rho_m: 8000.0, rho_s: 2700.0, mount: Mount::Threaded, velocity: 10.0, rho_f: 968.8, visc: 0.3334e-3, pressure: 0.4e6, st_auto: true, rule: FreqRule::Ptc, ..Default::default() },
    ];
    d.apply(Op::SetThermowells { list: wells }).expect("thermowells");
    d.m
}

/// two anchors on rests. Case 1 runs both hot; case 2 is warming up: the jacket hot before the
/// sulphur flows, the core at 100 °C.
fn jacketed() -> Model {
    let mut d = table("Steam-jacketed sulphur line", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 6.0, 0.0, 0.0), (30, 40, 0.0, 0.0, 4.0), (40, 50, 0.0, 0.0, 6.0)]);
    pipe(&mut d, "4", "40", 0.0, 1780.0);
    bends(&mut d, &[30]);
    conditions(&mut d, "Molten sulphur", [140.0, 100.0, 21.0], [4.0, 0.0, 0.0], 6.0);
    // The jacket: 6" Sch 40 with 50 mm of insulation, its own steam conditions (no condensate
    // counted in the annulus).
    let mut jp = Pipe::std(0, "6", "40");
    jp.name = "6\" Sch 40 jacket".into();
    jp.ins_t = 0.05;
    jp.ins_rho = 150.0;
    jp.clad_t = 0.0007;
    jp.clad_rho = 2700.0;
    jp.corrosion = 0.0015;
    d.apply(Op::Add { item: Item::Pipe(jp), after: None }).expect("jacket pipe");
    let jp = d.m.pipes.last().expect("jacket pipe").id;
    let mut c = d.m.conds[0].clone();
    c.id = 0;
    c.name = "Jacket steam 3.5 bar".into();
    c.t[0] = K0 + 148.0;
    c.t[1] = K0 + 148.0;
    c.p[0] = 3.5e5;
    c.p[1] = 3.5e5;
    c.hydro = 5.3e5;
    d.apply(Op::Add { item: Item::Cond(c), after: None }).expect("jacket conditions");
    let jc = d.m.conds.last().expect("jacket conditions").id;
    let mat = d.m.materials[0].id;
    d.apply(Op::SetJackets { list: vec![crate::model::Jacket { id: 1, name: "6\" steam jacket".into(), pipe: jp, material: mat, cond: jc }] }).expect("jacket");
    for e in d.m.elements.clone() {
        d.apply(Op::Set { item: Item::Element(Element { jacket: 1, ..e }) }).expect("jacketed");
    }
    support(&mut d, 10, SupKind::Anchor, "P-601 outlet");
    support(&mut d, 20, SupKind::Rest, "S-20");
    support(&mut d, 40, SupKind::Rest, "S-40");
    support(&mut d, 50, SupKind::Anchor, "A-50");
    meta(&mut d, "Steam-jacketed sulphur line", "4\"-SU-601", "4\" Sch 40 carbon steel molten sulphur (1780 kg/m³) at 140 °C and 4 bar inside a 6\" Sch 40 steam jacket at 3.5 bar and 148 °C, insulated 50 mm, all along: 9 m east from a pump outlet, a long-radius bend and 10 m south to an anchor, on two rests. Core and jacket are joined at every node (closures and spacers), so they grow together and the one pulls on the other. Case 1 runs both hot; case 2 is warming up before the sulphur flows, the jacket at 148 °C and the core at 100 °C: the biggest difference between them, and the largest forces. A core heated from cold by its jacket in one step would be overstressed at the bend: warm it up slowly.");
    d.m
}

/// A cooling water header with every kind of fitting: a welding tee, a reducer, a flanged joint,
/// a reinforced branch and a gate valve on a branch.
fn header() -> Model {
    let mut d = table("Cooling water header with branches", &[
        (10, 20, 4.0, 0.0, 0.0), (20, 30, 4.0, 0.0, 0.0), (30, 40, 4.0, 0.0, 0.0), (40, 50, 0.8, 0.0, 0.0), (50, 55, 0.3, 0.0, 0.0),
        (55, 60, 3.7, 0.0, 0.0), (60, 70, 4.0, 0.0, 0.0),
        (30, 100, 0.0, 0.0, 3.0), (100, 105, 0.0, 0.0, 0.45), (105, 110, 0.0, 0.0, 2.5), (110, 120, 0.0, -1.5, 0.0),
        (60, 200, 0.0, 2.0, 0.0), (200, 210, 0.0, 0.0, -3.0),
    ]);
    pipe(&mut d, "10", "40", 0.0, 1000.0);
    let mut ids = vec![];
    for nps in ["8", "6"] {
        let p = Pipe { fluid_rho: 1000.0, corrosion: 0.0015, ..Pipe::std(0, nps, "40") };
        ids.push(d.apply(Op::Add { item: Item::Pipe(p), after: None }).expect("pipe")[0]);
    }
    let (p8, p6) = (ids[0], ids[1]);
    for e in d.m.elements.clone() {
        let pipe = if e.from >= 100 || e.to >= 100 { p6 } else if e.from >= 50 { p8 } else { continue };
        d.apply(Op::Set { item: Item::Element(Element { pipe, ..e }) }).expect("branch pipe");
    }
    let mut set = |to: u32, comp: Comp| {
        let e = d.m.elements.iter().find(|e| e.to == to).expect("element").clone();
        d.apply(Op::Set { item: Item::Element(Element { comp, ..e }) }).expect("fitting");
    };
    set(30, Comp::Tee { tee: TeeKind::Welding, pad: 0.0 });
    set(50, Comp::Reducer { to: p8 });
    set(55, Comp::Rigid { rigid: RigidKind::Flange, mass: 70.0 });
    set(60, Comp::Tee { tee: TeeKind::Reinforced, pad: 0.008 });
    set(105, Comp::Rigid { rigid: RigidKind::Valve, mass: 95.0 });
    bends(&mut d, &[110, 200]);
    conditions(&mut d, "Cooling water 40 °C", [40.0, 21.0, 21.0], [6.0, 0.0, 0.0], 9.0);
    support(&mut d, 10, SupKind::Anchor, "Pump header");
    support(&mut d, 20, SupKind::Rest, "S-20");
    support(&mut d, 40, SupKind::Rest, "S-40");
    support(&mut d, 40, SupKind::Guide, "G-40");
    support(&mut d, 60, SupKind::Rest, "S-60");
    support(&mut d, 70, SupKind::Anchor, "Header end");
    support(&mut d, 105, SupKind::Rest, "S-105");
    support(&mut d, 120, SupKind::Anchor, "E-301 inlet");
    support(&mut d, 210, SupKind::Anchor, "E-302 inlet");
    // The valve checked for leakage (example values, 0.8.9: a 200 mm gasket reaction diameter and a
    // 20 bar rating at temperature; take yours from your flange data). Its rating also bounds the
    // pressure test (1.5 × it).
    let valve = d.m.elements.iter().find(|e| matches!(e.comp, Comp::Rigid { rigid: RigidKind::Valve, .. })).expect("valve").id;
    d.apply(Op::SetFlanges { list: vec![crate::flange::Flange { element: valve, gasket: 0.2, rating: 20e5 }] }).expect("flange check");
    meta(&mut d, "Cooling water header with branches", "10\"-CW-401", "10\" Sch 40 carbon steel cooling water at 40 °C and 6 bar from a pump header (anchor) east along a sleeper: a welding tee at 30 with a 6\" branch south through a gate valve and down to exchanger E-301; a concentric reducer to 8\" at 40–50, a flanged joint, a reinforced branch tee at 60 with a 6\" branch up and north to exchanger E-302, and the header end anchored at 70.");
    d.m
}

fn zbend() -> Model {
    let mut d = table("A Z-bend", &[(10, 20, 4.0, 0.0, 0.0), (20, 30, 0.0, 0.0, -3.0), (30, 40, 4.0, 0.0, 0.0)]);
    bend(&mut d, 20);
    bend(&mut d, 30);
    conditions(&mut d, "Hot oil 250 °C", [250.0, 21.0, 21.0], [12.0, 0.0, 0.0], 19.5);
    support(&mut d, 10, SupKind::Anchor, "A-10");
    support(&mut d, 40, SupKind::Anchor, "A-40");
    meta(&mut d, "A Z-bend", "Z-BEND", "6\" Sch 40 carbon steel: 4 m east, 3 m north, 4 m east, with two long-radius bends, anchored at both ends; 250 °C and 12 bar.");
    d.m
}

fn bends(d: &mut Doc, at: &[u32]) {
    for n in at {
        bend(d, *n);
    }
}
fn pipe(d: &mut Doc, nps: &str, sched: &str, ins: f64, fluid: f64) {
    let mut p = Pipe::std(d.m.pipes[0].id, nps, sched);
    p.ins_t = ins;
    p.ins_rho = if ins > 0.0 { 150.0 } else { 0.0 };
    p.clad_t = if ins > 0.0 { 0.0007 } else { 0.0 };
    p.clad_rho = if ins > 0.0 { 2700.0 } else { 0.0 };
    p.fluid_rho = fluid;
    p.corrosion = 0.0015;
    d.apply(Op::Set { item: Item::Pipe(p) }).expect("pipe");
}
fn rigid(d: &mut Doc, to: u32, kind: RigidKind, mass: f64) {
    let mut e = d.m.elements.iter().find(|e| e.to == to).expect("rigid element").clone();
    e.comp = Comp::Rigid { rigid: kind, mass };
    d.apply(Op::Set { item: Item::Element(e) }).expect("rigid");
}
fn nozzle(d: &mut Doc, node: u32, name: &str, axis: [f64; 3], allow: [f64; 4]) {
    d.apply(Op::Add { item: Item::Nozzle(Nozzle { node, name: name.into(), axis, allow, ..Default::default() }), after: None }).expect("nozzle");
}
/// The machine a nozzle belongs to, checked against the published criteria.
fn machine(d: &mut Doc, name: &str, kind: crate::equip::EquipKind, factor: f64, shaft: [f64; 3]) {
    let nozzles: Vec<u32> = d.m.nozzles.iter().map(|z| z.id).collect();
    let e = crate::equip::Equipment { name: name.into(), kind, nozzles: nozzles.clone(), reference: nozzles[0], shaft, factor, ..Default::default() };
    d.apply(Op::SetEquipment { list: vec![e] }).expect("equipment");
}
fn displace(d: &mut Doc, node: u32, case: usize, v: [f64; 6]) {
    let mut s = d.m.supports.iter().find(|s| s.node == node).expect("support").clone();
    s.disp[case] = v;
    d.apply(Op::Set { item: Item::Support(s) }).expect("displacement");
}

/// Example 1, pump discharge: up from the pump nozzle, a check valve and a gate valve, east along a sleeper
/// with an expansion loop to the header anchor.
fn pump() -> Model {
    let mut d = table("Pump discharge with an expansion loop", &[
        (10, 20, 0.0, 0.6, 0.0), (20, 30, 0.0, 0.5, 0.0), (30, 40, 0.0, 0.6, 0.0), (40, 50, 0.0, 1.0, 0.0),
        (50, 60, 5.0, 0.0, 0.0), (60, 70, 5.0, 0.0, 0.0), (70, 80, 0.0, 0.0, -5.0), (80, 85, 2.0, 0.0, 0.0), (85, 90, 2.0, 0.0, 0.0),
        (90, 100, 0.0, 0.0, 5.0), (100, 110, 5.0, 0.0, 0.0), (110, 120, 5.0, 0.0, 0.0),
    ]);
    pipe(&mut d, "6", "40", 0.0, 900.0);
    rigid(&mut d, 30, RigidKind::Valve, 120.0);
    bends(&mut d, &[50, 70, 80, 90, 100]);
    conditions(&mut d, "Hot water 150 °C", [150.0, 21.0, 21.0], [20.0, 0.0, 0.0], 30.0);
    support(&mut d, 10, SupKind::Anchor, "P-101");
    displace(&mut d, 10, 0, [0.0, 0.0012, 0.0, 0.0, 0.0, 0.0]);
    nozzle(&mut d, 10, "P-101 discharge", [0.0, 1.0, 0.0], [12000.0, 9000.0, 6000.0, 8000.0]);
    support(&mut d, 60, SupKind::Rest, "S-60");
    support(&mut d, 110, SupKind::Rest, "S-110");
    support(&mut d, 85, SupKind::Rest, "S-85");
    support(&mut d, 110, SupKind::Guide, "G-110");
    support(&mut d, 120, SupKind::Anchor, "A-120 header");
    let mut st = d.m.settings.clone();
    st.hydro = true;
    d.apply(Op::SetSettings { s: st, units: "SI".into() }).expect("hydrotest");
    // The valve's flanged ends checked for leakage (example values: a 180 mm gasket reaction
    // diameter and a 40 bar rating at temperature; take yours from your flange data).
    let valve = d.m.elements.iter().find(|e| matches!(e.comp, Comp::Rigid { .. })).expect("valve").id;
    d.apply(Op::SetFlanges { list: vec![crate::flange::Flange { element: valve, gasket: 0.18, rating: 40e5 }] }).expect("flange check");
    meta(&mut d, "Pump discharge with an expansion loop", "6\"-HW-101", "6\" Sch 40 carbon steel, hot water at 150 °C and 20 bar, from the pump discharge nozzle (which grows 1.2 mm upwards when hot) up through a gate valve, then east with an expansion loop to an anchor at the header. The nozzle loads are checked against allowables entered for the pump; the valve's flanges are checked for leakage (example gasket diameter and rating); the hydrotest case (30 bar, full of water) gives the support loads during the test.");
    d.m
}

/// Example 2, compressor suction: from an anchor at the header, across and down to the compressor's top
/// nozzle, with a spring hanger on the vertical run.
fn compressor() -> Model {
    let mut d = table("Compressor suction to a header", &[
        (10, 20, 0.0, 2.5, 0.0), (20, 30, 4.0, 0.0, 0.0), (30, 35, 0.0, 0.0, -3.0), (35, 40, 0.0, 0.0, -3.0), (40, 50, 0.0, 3.0, 0.0), (50, 60, 3.0, 0.0, 0.0),
    ]);
    pipe(&mut d, "8", "40", 0.0, 8.0);
    bends(&mut d, &[20, 30, 40, 50]);
    conditions(&mut d, "Suction gas 95 °C", [95.0, -10.0, 21.0], [8.0, 8.0, 0.0], 12.0);
    support(&mut d, 10, SupKind::Anchor, "K-201");
    displace(&mut d, 10, 0, [0.0, 0.0008, 0.0, 0.0, 0.0, 0.0]);
    nozzle(&mut d, 10, "K-201 suction", [0.0, 1.0, 0.0], [6000.0, 4500.0, 3000.0, 4000.0]);
    machine(&mut d, "K-201", crate::equip::EquipKind::Compressor, 1.85, [1.0, 0.0, 0.0]);
    support(&mut d, 30, SupKind::Spring { dir: [0.0, 1.0, 0.0], k: 175e3 }, "SH-30");
    support(&mut d, 35, SupKind::Rest, "S-35");
    support(&mut d, 60, SupKind::Anchor, "A-60 header");
    meta(&mut d, "Compressor suction to a header", "8\"-PG-201", "8\" Sch 40 carbon steel suction gas: case 1 runs at 95 °C, case 2 at −10 °C (a cold start), both at 8 bar. The compressor nozzle grows 0.8 mm up when hot. A spring hanger at node 30 and a rest at 35 carry the weight; the nozzle loads are reported in the nozzle's axes.");
    d.m
}

/// Example 3, steam on a pipe rack: east along the rack on rests with guides, held axially by a line stop
/// at 20, then down and north to a turbine inlet; the drop and the north leg take the growth.
fn steam() -> Model {
    let mut d = table("Steam line on a pipe rack", &[
        (10, 20, 6.0, 0.0, 0.0), (20, 30, 6.0, 0.0, 0.0), (30, 40, 6.0, 0.0, 0.0), (40, 50, 6.0, 0.0, 0.0),
        (50, 60, 0.0, -6.0, 0.0), (60, 65, 0.0, 0.0, -3.0), (65, 70, 0.0, 0.0, -3.0),
    ]);
    pipe(&mut d, "8", "40", 0.075, 12.0);
    bends(&mut d, &[50, 60]);
    conditions(&mut d, "Steam 250 °C", [250.0, 21.0, 21.0], [15.0, 0.0, 0.0], 24.5);
    for n in [10, 20, 30, 40] {
        support(&mut d, n, SupKind::Rest, &format!("S-{n}"));
    }
    support(&mut d, 10, SupKind::Guide, "G-10");
    support(&mut d, 30, SupKind::Guide, "G-30");
    // The guides have 3 mm of clearance on each side, as rack guides usually do, and the rack's
    // rests and guides have steel-on-steel friction (μ = 0.3).
    for g in d.m.supports.iter().filter(|s| s.kind == SupKind::Guide).cloned().collect::<Vec<_>>() {
        d.apply(Op::Set { item: Item::Support(Support { gap: 0.003, mu: 0.3, ..g }) }).expect("guide gap");
    }
    for g in d.m.supports.iter().filter(|s| s.kind == SupKind::Rest).cloned().collect::<Vec<_>>() {
        d.apply(Op::Set { item: Item::Support(Support { mu: 0.3, ..g }) }).expect("rest friction");
    }
    support(&mut d, 65, SupKind::Rest, "S-65");
    support(&mut d, 20, SupKind::Linestop, "LS-20");
    support(&mut d, 70, SupKind::Anchor, "T-301 inlet");
    displace(&mut d, 70, 0, [0.0, 0.002, 0.0, 0.0, 0.0, 0.0]);
    // Outdoors on the rack: a design wind of 0.8 kPa across it (from the south) and 0.15 g of static
    // seismic sideways, each checked as an occasional case.
    let mut st = d.m.settings.clone();
    st.wind_q = 800.0;
    st.wind_cd = 0.7;
    st.wind_dir = [0.0, 0.0, -1.0];
    st.seis = [0.15, 0.0, 0.15];
    // Both directions: with one-way rests, gapped guides and friction, the reversed loads differ.
    st.occ_both = true;
    // And its ten lowest natural modes, in a response spectrum (example values: take yours from the
    // site's seismic study) acting horizontally, 5 % damping.
    st.modes = 10;
    st.spectrum = vec![[0.5, 0.08], [2.0, 0.35], [10.0, 0.35], [33.0, 0.12], [50.0, 0.12]];
    st.rs_dir = [1.0, 1.0, 1.0];
    // Up and down its own spectrum, about two thirds of the horizontal (0.7.14), and the missing-mass
    // correction for the mass the ten modes leave out.
    st.dir_spectra[1] = vec![[0.5, 0.05], [2.0, 0.23], [10.0, 0.23], [33.0, 0.08], [50.0, 0.08]];
    st.missing_mass = true;
    // A pulsating 500 N sideways at the corner 60 at 12 Hz (an example value), as case HARM.
    st.harmonic = Some(crate::model::Harmonic { node: 60, f: [500.0, 0.0, 0.0], m: [0.0; 3], freq: 12.0 });
    d.apply(Op::SetSettings { s: st, units: "SI".into() }).expect("occasional loads");
    // A thermowell (0.7.9) at node 40, linked to the line: its pressure and steam density come from
    // there; 30 m/s of steam. Example values: the allowable and fatigue limit are yours to check.
    let tw = crate::thermowell::Thermowell { name: "TW-301".into(), node: 40, shape: crate::thermowell::WellShape::Tapered, length: 0.14, root: 0.032, tip: 0.022, bore: 0.0066, sensor: 0.05, velocity: 30.0, rho_f: 12.0, visc: 1.8e-5, e: 186e9, e_ref: 195e9, tip_t: 0.0064, rho_s: 2700.0, fillet: 0.003, mount: crate::thermowell::Mount::Welded, st_auto: true, rule: crate::thermowell::FreqRule::Ptc, ..Default::default() };
    d.apply(Op::SetThermowells { list: vec![tw] }).expect("thermowell");
    // A load combination (0.7.6): the sustained loads and the wind's own effect, sizes added,
    // checked as occasional.
    let (sus, win) = (d.m.cases.iter().find(|c| c.name == "SUS").expect("SUS").id, d.m.cases.iter().find(|c| c.name == "OCC WIN").expect("OCC WIN").id);
    let mut cs = d.m.cases.clone();
    cs.push(crate::model::LoadCase { id: 0, name: "SUS+WIN".into(), kind: crate::model::CaseKind::Occ, recipe: crate::model::Recipe::Combo { rule: crate::model::ComboRule::Scalar, parts: vec![crate::model::ComboPart { case: sus, factor: 1.0 }, crate::model::ComboPart { case: win, factor: 1.0 }] }, states: 0 });
    d.apply(Op::SetCases { cases: cs }).expect("combination");
    nozzle(&mut d, 70, "T-301 inlet", [0.0, 0.0, -1.0], [12000.0, 9000.0, 12000.0, 12000.0]);
    machine(&mut d, "T-301", crate::equip::EquipKind::Turbine, 1.0, [1.0, 0.0, 0.0]);
    meta(&mut d, "Steam line on a pipe rack", "8\"-ST-301", "8\" Sch 40 carbon steel, steam at 250 °C and 15 bar, 75 mm of insulation with aluminium cladding. 24 m along a pipe rack on one-way rests with friction (μ 0.3), with guides (3 mm gaps) at 10 and 30 and a line stop at 20 that holds the line along its axis, then 6 m down and 6 m north (on a rest at 65) to a turbine inlet that grows 2 mm up when hot. The turbine's nozzle fails the turbine criteria (Results › Equipment): the line is too stiff near it, so try a loop or a spring near the turbine. Wind (0.8 kPa from the south) and 0.15 g of static seismic are checked as occasional cases, in both directions, and a response spectrum (OCC SPEC) across and along the rack with about two thirds of it up and down, with the missing-mass correction for the mass the ten modes leave out. Instruments has the thermowell TW-301 at node 40 in 30 m/s of steam.");
    // 0.7.26: the rack's 6 m spans divided in two for the dynamics (each span's own lowest bending,
    // about 13 Hz, was below the spectrum's range): the masses are lumped at the points, so a span
    // needs a point inside it for its own modes. The static results do not change.
    for (a, b) in [(10, 20), (20, 30), (30, 40), (40, 50), (50, 60)] {
        let id = d.m.elements.iter().find(|e| e.from == a && e.to == b).expect("span").id;
        d.apply(Op::Split { id, at: 0.5 }).expect("divide");
    }
    d.m
}

/// Example 4, tank outlet: from the tank's nozzle, a valve, then to a pump suction header; the tank settles.
fn tank() -> Model {
    let mut d = table("Tank outlet with settlement", &[
        (10, 20, 1.0, 0.0, 0.0), (20, 30, 0.7, 0.0, 0.0), (30, 40, 3.0, 0.0, 0.0), (40, 50, 0.0, 0.0, -3.0), (50, 60, 0.0, 0.0, -3.0), (60, 70, 6.0, 0.0, 0.0),
    ]);
    pipe(&mut d, "10", "STD", 0.0, 870.0);
    rigid(&mut d, 30, RigidKind::Valve, 260.0);
    bends(&mut d, &[40, 60]);
    conditions(&mut d, "Crude 65 °C", [65.0, 21.0, 21.0], [3.0, 0.0, 0.0], 6.0);
    support(&mut d, 10, SupKind::Anchor, "TK-401");
    // Case 1: the shell nozzle moves out 1 mm and up 0.5 mm when warm. Case 2: the tank settles 12 mm.
    displace(&mut d, 10, 0, [-0.001, 0.0005, 0.0, 0.0, 0.0, 0.0]);
    displace(&mut d, 10, 1, [0.0, -0.012, 0.0, 0.0, 0.0, 0.0]);
    nozzle(&mut d, 10, "TK-401 outlet", [1.0, 0.0, 0.0], [20000.0, 15000.0, 20000.0, 25000.0]);
    // The tank shell gives at the nozzle (example values; take yours from the tank's maker or your
    // own calculation): 35 kN/mm radially, 60 MN·m/rad in longitudinal and 120 MN·m/rad in
    // circumferential bending; rigid in shear and torsion. The tank's axis is vertical.
    let mut z = d.m.nozzles[0].clone();
    z.stiff = [3.5e7, 0.0, 0.0, 6e7, 1.2e8];
    d.apply(Op::Set { item: Item::Nozzle(z) }).expect("nozzle stiffness");
    // A spring near the tank so the settlement does not hang the line off the nozzle.
    support(&mut d, 40, SupKind::Hanger { k: 0.0, cold: 0.0 }, "SH-40");
    support(&mut d, 50, SupKind::Rest, "S-50");
    support(&mut d, 70, SupKind::Anchor, "A-70");
    // The valve's flanged ends checked for leakage (example values, 0.8.9: a 320 mm gasket reaction
    // diameter and a 20 bar rating at temperature; take yours from your flange data). The rating
    // also bounds the pressure test (1.5 × it).
    let valve = d.m.elements.iter().find(|e| matches!(e.comp, Comp::Rigid { .. })).expect("valve").id;
    d.apply(Op::SetFlanges { list: vec![crate::flange::Flange { element: valve, gasket: 0.32, rating: 20e5 }] }).expect("flange check");
    meta(&mut d, "Tank outlet with settlement", "10\"-CR-401", "10\" Std carbon steel crude oil at 65 °C from a tank shell nozzle, through a gate valve, round two bends to an anchor. Case 2 is the tank settling 12 mm: a displacement range the piping must take without overloading the nozzle, which is why the first support is a spring hanger, sized by Analyze from the spring table. The tank shell's flexibility at the nozzle is included (example stiffnesses).");
    d.m
}

/// A large model for speed checks (not in the File page's list): a rack line of `loops` bays, each
/// 36 m straight in 6 m elements on one-way rests (friction 0.3) with a guide every other rest,
/// then an expansion loop 4 m up, 3 m across and 4 m down with long-radius bends; a line stop in
/// each bay; anchors at both ends; 8" Sch 40 steam at 250 °C. About 10 elements per bay.
pub fn big(loops: usize) -> Model {
    let mut m = Model::new();
    m.name = format!("Speed check: {loops} bays");
    m.elements.clear();
    m.nodes.clear();
    m.supports.clear();
    m.pipes[0] = crate::model::Pipe { id: m.pipes[0].id, ..crate::model::Pipe::std(m.pipes[0].id, "8", "40") };
    m.conds[0].t[0] = K0 + 250.0;
    m.conds[0].p[0] = 15e5;
    let (pipe, mat, cond) = (m.pipes[0].id, m.materials[0].id, m.conds[0].id);
    let mut next = m.next.max(m.max_id() + 1);
    let mut id = || { next += 1; next - 1 };
    let mut node = 10u32;
    let add = |m: &mut Model, d: [f64; 3], comp: Comp, node: &mut u32| {
        let e = Element { id: 0, from: *node, to: *node + 10, d, pipe, material: mat, cond, comp, ..Default::default() };
        m.elements.push(e);
        *node += 10;
    };
    let mut sups: Vec<(u32, SupKind, f64, bool)> = vec![(10, SupKind::Anchor, 0.0, false)];
    for _ in 0..loops {
        for k in 0..6 {
            let at = node;
            sups.push((at, SupKind::Rest, 0.3, true));
            if k % 2 == 1 {
                sups.push((at, SupKind::Guide, 0.0, false));
            }
            if k == 3 {
                sups.push((at, SupKind::Linestop, 0.0, false));
            }
            let last = k == 5;
            add(&mut m, [6.0, 0.0, 0.0], if last { Comp::Bend { bend: BendKind::Long, r: 0.0 } } else { Comp::Pipe }, &mut node);
        }
        add(&mut m, [0.0, 4.0, 0.0], Comp::Bend { bend: BendKind::Long, r: 0.0 }, &mut node);
        add(&mut m, [3.0, 0.0, 0.0], Comp::Bend { bend: BendKind::Long, r: 0.0 }, &mut node);
        add(&mut m, [0.0, -4.0, 0.0], Comp::Bend { bend: BendKind::Long, r: 0.0 }, &mut node);
    }
    add(&mut m, [6.0, 0.0, 0.0], Comp::Pipe, &mut node);
    sups.push((node, SupKind::Anchor, 0.0, false));
    for e in &mut m.elements {
        e.id = id();
    }
    for (n, kind, mu, one_way) in sups {
        m.supports.push(Support { id: id(), node: n, kind, mu, one_way, ..Default::default() });
    }
    m.nodes = vec![crate::model::Node { num: 10, x: 0.0, y: 0.0, z: 0.0 }];
    m.next = next;
    crate::cases::rebuild(&mut m);
    m.fix_ids();
    m.layout().expect("big model layout");
    m.check().expect("big model");
    m
}
