//! FAMILY §11, the hardening standard: a failed edit leaves the model exactly as it was; random
//! models and random edits never panic and keep every rule; damaged files open as far as possible
//! or give a clear error; a speed gate on a large model.
#![cfg(test)]

use crate::doc::{Doc, Item, Op};
use crate::model::{self, Comp, Element, Model, SupKind, Support};

/// A small random generator (xorshift), so the tests need no extra crate and repeat exactly.
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn int(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
    pub fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// A random piping model: a run of elements along the axes with branches, supports and loads.
pub fn random_model(r: &mut Rng, n: usize) -> Model {
    let mut d = Doc::new(Model::new());
    let (p, m, c) = (d.m.pipes[0].id, d.m.materials[0].id, d.m.conds[0].id);
    let mut nums = vec![10u32];
    let mut next = 20u32;
    for _ in 0..n {
        let from = nums[r.int(nums.len() as u64) as usize];
        let axis = r.int(3) as usize;
        let mut dv = [0.0; 3];
        dv[axis] = (0.5 + 4.0 * r.f()) * if r.int(2) == 0 { 1.0 } else { -1.0 };
        let el = Element { from, to: next, d: dv, pipe: p, material: m, cond: c, comp: Comp::Pipe, ..Default::default() };
        if d.apply(Op::Add { item: Item::Element(el), after: None }).is_ok() {
            nums.push(next);
            next += 10;
        }
    }
    for _ in 0..(n / 3).max(1) {
        let node = nums[r.int(nums.len() as u64) as usize];
        let kind = match r.int(4) {
            0 => SupKind::Anchor,
            1 => SupKind::Rest,
            2 => SupKind::Guide,
            _ => SupKind::Restraint { dir: [r.f() - 0.5, r.f() - 0.5, r.f() - 0.5 + 1e-3] },
        };
        // Some rests one-way and some supports with a gap, so the iteration is tried on every shape.
        let (one_way, gap, mu) = (r.int(2) == 0, if r.int(4) == 0 { r.f() * 0.01 } else { 0.0 }, if r.int(3) == 0 { 0.1 + 0.3 * r.f() } else { 0.0 });
        let _ = d.apply(Op::Add { item: Item::Support(Support { node, kind, one_way, gap, mu, ..Default::default() }), after: None });
    }
    d.m
}

#[test]
fn failed_edits_change_nothing() {
    let mut r = Rng::new(7);
    let mut d = Doc::new(random_model(&mut r, 12));
    let before = d.m.clone();
    let bad = [
        Op::Add { item: Item::Element(Element { from: 10, to: 10, ..Default::default() }), after: None },
        Op::Add { item: Item::Element(Element { from: 10, to: 999, d: [f64::NAN, 0.0, 0.0], pipe: before.pipes[0].id, material: before.materials[0].id, cond: before.conds[0].id, ..Default::default() }), after: None },
        Op::Add { item: Item::Element(Element { from: 10, to: 998, d: [1.0, 0.0, 0.0], pipe: 4242, ..Default::default() }), after: None },
        Op::Delete { ids: vec![before.pipes[0].id] },
        Op::Add { item: Item::Support(Support { node: 4242, ..Default::default() }), after: None },
        Op::Renumber { start: 0, step: 10 },
        Op::Split { id: before.elements[0].id, at: 1.5 },
        Op::Batch(vec![Op::Renumber { start: 1, step: 1 }, Op::Delete { ids: vec![before.materials[0].id] }]),
    ];
    for op in bad {
        assert!(d.apply(op.clone()).is_err(), "{op:?} should fail");
        assert_eq!(d.m, before, "a failed {op:?} changed the model");
    }
}

#[test]
fn random_models_keep_their_rules_and_round_trip() {
    // Pipe lying on pipe (two elements leaving a node the same way) is not real piping: the file
    // reader may refuse it. Every other random model must read back.
    let overlaps = |m: &Model| {
        let out = |e: &Element, n: u32| { let l = e.length(); let s = if e.from == n { 1.0 } else { -1.0 }; e.d.map(|v| s * v / l) };
        m.nodes.iter().any(|n| {
            let at: Vec<&Element> = m.elements.iter().filter(|e| e.from == n.num || e.to == n.num).collect();
            at.iter().enumerate().any(|(i, a)| at[i + 1..].iter().any(|b| { let (u, v) = (out(a, n.num), out(b, n.num)); u[0] * v[0] + u[1] * v[1] + u[2] * v[2] > 0.999 }))
        })
    };
    let (mut read_back, mut real) = (0, 0);
    for seed in 0..60 {
        let mut r = Rng::new(seed);
        let m = random_model(&mut r, 3 + seed as usize % 25);
        m.check().unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        let (back, warn) = model::from_json(&model::to_json(&m)).unwrap();
        assert!(warn.is_empty(), "seed {seed}: {warn:?}");
        assert_eq!(back, m, "seed {seed}: the file does not round-trip");
        // A piping component file goes out and reads back (or explains), the same length of piping.
        let text = crate::export::pcf(&m).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        let back = crate::import::pcf(&text);
        if !overlaps(&m) {
            real += 1;
            assert!(back.is_ok(), "seed {seed}: {:?}", back.err());
        }
        if let Ok(r) = back {
            read_back += 1;
            let total = |m: &Model| m.elements.iter().map(|e| e.length()).sum::<f64>();
            assert!((total(&m) - total(&r.model)).abs() < 1e-3 * m.elements.len() as f64, "seed {seed}: {} vs {}", total(&m), total(&r.model));
        }
    }
    assert!(real >= 3 && read_back >= real, "{real} random models without overlaps, {read_back} read back");
}

#[test]
fn damaged_files_open_or_explain() {
    let mut r = Rng::new(99);
    let m = random_model(&mut r, 20);
    let text = model::to_json(&m);
    let bytes = text.as_bytes();
    for i in 0..400 {
        // Cut short, garbled bytes, swapped values.
        let mut b = bytes.to_vec();
        match i % 3 {
            0 => b.truncate((r.int(b.len() as u64)) as usize),
            1 => {
                for _ in 0..1 + r.int(6) {
                    let k = r.int(b.len() as u64) as usize;
                    b[k] = b"0-9.e,:[]{}\"x "[r.int(14) as usize];
                }
            }
            _ => {
                let s = String::from_utf8_lossy(&b).replace("\"from\": 10", "\"from\": 20").replace("\"pipe\": 1", "\"pipe\": -1").replace("\"next\":", "\"next\": -5, \"x\":");
                b = s.into_bytes();
            }
        }
        let s = String::from_utf8_lossy(&b);
        if let Ok((m2, _)) = model::from_json(&s) {
            m2.check().unwrap_or_else(|e| panic!("case {i}: a repaired file breaks a rule: {e}"));
        }
    }
    assert!(model::from_json("[1,2]").is_err() && model::from_json("{\"format\": 99}").is_err());
}

#[test]
fn speed_gate_on_a_large_model() {
    let t = std::time::Instant::now();
    let mut r = Rng::new(3);
    let m = random_model(&mut r, 600);
    let mut d = Doc::new(m);
    let id = d.m.elements[0].id;
    let e = d.m.elements[0].clone();
    for i in 0..50 {
        d.apply(Op::Set { item: Item::Element(Element { d: [1.0 + i as f64 * 0.01, e.d[1], e.d[2]], ..e.clone() }) }).unwrap();
    }
    let _ = id;
    let limit = if cfg!(debug_assertions) { 20.0 } else { 4.0 };
    assert!(t.elapsed().as_secs_f64() < limit, "{:?}", t.elapsed());
}

#[test]
fn random_models_solve_or_explain_and_always_balance() {
    let mut dynamic = 0;
    let mut buried = 0;
    for seed in 0..80 {
        let mut r = Rng::new(1000 + seed);
        let mut m = random_model(&mut r, 2 + seed as usize % 30);
        // Heat some of them and give a few bends.
        if seed % 2 == 0 {
            m.conds[0].t[0] = model::K0 + 150.0 + seed as f64;
            m.conds[0].p[0] = 5e5;
        }
        if seed % 5 == 0 {
            m.settings.wind_q = 500.0 + seed as f64;
            m.settings.wind_dir = [1.0, 0.0, 0.3];
            m.settings.seis = [0.2, -0.1, 0.15];
        }
        if seed % 3 == 0 {
            for e in m.elements.iter_mut().step_by(3) {
                e.comp = Comp::Bend { bend: model::BendKind::Short, r: 0.0 };
            }
        }
        // Every piping code, and a cold spring on some straight pipe.
        m.settings.code = [crate::code::PipingCode::Process, crate::code::PipingCode::Power, crate::code::PipingCode::European][seed as usize % 3];
        if seed % 4 == 2 {
            if let Some(e) = m.elements.iter_mut().find(|e| matches!(e.comp, Comp::Pipe) && e.length() > 0.1) {
                e.cold = 0.02 * e.length();
            }
        }
        // Buried pipe on some: a soil under every other element.
        if seed % 7 == 3 {
            m.soils = vec![crate::soil::Soil { id: 1, phi: 25.0 + seed as f64 % 10.0, c: if seed % 2 == 0 { 0.0 } else { 20e3 }, ..Default::default() }];
            for e in m.elements.iter_mut().step_by(2) {
                e.soil = 1;
            }
        }
        // And dynamics on some: modes, a spectrum and a harmonic load at a random node.
        if seed % 4 == 1 {
            m.settings.modes = 1 + seed as u32 % 8;
            m.settings.spectrum = vec![[1.0, 0.2], [10.0, 0.4], [33.0, 0.15]];
            m.settings.rs_dir = [1.0, 0.5, 1.0];
            let node = m.nodes[seed as usize % m.nodes.len()].num;
            m.settings.harmonic = Some(model::Harmonic { node, f: [100.0, 200.0, 0.0], m: [0.0, 0.0, 50.0], freq: 0.5 + seed as f64 / 4.0 });
        }
        crate::cases::rebuild(&mut m);
        match crate::solve::analyze(&m) {
            Ok(res) => {
                assert!(res.modes.iter().all(|x| x.freq.is_finite() && x.freq >= 0.0), "seed {seed}");
                dynamic += res.cases.iter().filter(|c| c.name == "HARM" || c.name == "OCC SPEC").count();
                buried += res.cases.iter().filter(|c| !c.soil.is_empty()).count();
                for c in &res.cases {
                    assert!(c.imbalance < 1e-6, "seed {seed}, case {}: imbalance {:e} {:?}", c.name, c.imbalance, res.warnings);
                    assert!(c.disp.iter().flatten().all(|v| v.is_finite()), "seed {seed}");
                    assert!(c.stresses.iter().all(|s| s.stress.is_finite() && s.stress >= 0.0), "seed {seed}");
                }
            }
            Err(e) => assert!(!e.is_empty()),
        }
    }
    assert!(dynamic >= 10, "only {dynamic} dynamic cases came out of the random models");
    assert!(buried >= 10, "only {buried} solved cases with soil came out of the random models");
}

#[test]
fn a_free_model_is_a_mechanism_not_a_crash() {
    let mut r = Rng::new(5);
    let mut m = random_model(&mut r, 6);
    m.supports.clear();
    let e = crate::solve::analyze(&m).unwrap_err();
    assert!(e.contains("without resistance"), "{e}");
    assert!(crate::solve::analyze(&Model::new()).is_err());
}

#[test]
fn speed_gate_on_a_large_analysis() {
    let mut r = Rng::new(11);
    let mut m = random_model(&mut r, 1500);
    m.conds[0].t[0] = model::K0 + 200.0;
    crate::cases::rebuild(&mut m);
    let n0 = m.elements[0].from;
    m.supports.push(Support { id: m.next, node: n0, ..Default::default() });
    m.next += 1;
    // A 3 km random chain held at one end is too floppy for sliding friction to be meaningful (the
    // solver's mechanism check trips on it): this gate times the solve, friction has its own below.
    m.supports.iter_mut().for_each(|s| s.mu = 0.0);
    let t = std::time::Instant::now();
    let res = crate::solve::analyze(&m).unwrap();
    let limit = if cfg!(debug_assertions) { 20.0 } else { 3.0 };
    assert!(t.elapsed().as_secs_f64() < limit, "{:?} for {} points", t.elapsed(), res.geom.points.len());
    let _ = SupKind::Anchor;
}

#[test]
fn speed_gate_with_friction() {
    // 300 random elements with one-way rests, gaps and friction, anchored at the start and heated:
    // the iteration must finish quickly and balance.
    let mut r = Rng::new(23);
    let mut m = random_model(&mut r, 300);
    m.conds[0].t[0] = model::K0 + 200.0;
    crate::cases::rebuild(&mut m);
    let n0 = m.elements[0].from;
    m.supports.push(Support { id: m.next, node: n0, ..Default::default() });
    m.next += 1;
    assert!(m.supports.iter().any(|s| s.mu > 0.0));
    let t = std::time::Instant::now();
    let res = crate::solve::analyze(&m).unwrap();
    assert!(res.cases.iter().all(|c| c.imbalance < 1e-6));
    let limit = if cfg!(debug_assertions) { 30.0 } else { 5.0 };
    assert!(t.elapsed().as_secs_f64() < limit, "{:?}", t.elapsed());
}

/// The model moved by `by` (every node), laid out again.
fn moved(m: &Model, by: [f64; 3]) -> Model {
    let mut m = m.clone();
    for n in &mut m.nodes {
        n.x += by[0];
        n.y += by[1];
        n.z += by[2];
    }
    m.layout().unwrap();
    m
}

#[test]
fn the_checks_do_not_depend_on_where_the_model_is() {
    // The same model 1000 km away: every case balances as closely (moments are taken about the
    // model's own centre), with the same support loads and the same contact states.
    for id in ["pump", "steam", "slip", "buried", "relief", "hinged"] {
        let m0 = crate::examples::get(id).unwrap();
        let m1 = moved(&m0, [1e6, 0.0, -1e6]);
        let (r0, r1) = (crate::solve::analyze(&m0).unwrap(), crate::solve::analyze(&m1).unwrap());
        assert_eq!(r0.cases.len(), r1.cases.len());
        let big = r0.cases.iter().flat_map(|c| c.reactions.iter().flat_map(|x| x.f.iter().map(|v| v.abs()))).fold(1.0, f64::max);
        for (a, b) in r0.cases.iter().zip(&r1.cases) {
            assert!(a.imbalance < 1e-9 && b.imbalance < 1e-9, "{id} {}: {:e} {:e}", a.name, a.imbalance, b.imbalance);
            assert!((a.imbalance - b.imbalance).abs() < 1e-9, "{id} {}", a.name);
            for (x, y) in a.reactions.iter().zip(&b.reactions) {
                assert!((0..6).all(|k| (x.f[k] - y.f[k]).abs() < 1e-6 * big), "{id} {}: {:?} {:?}", a.name, x.f, y.f);
            }
            assert_eq!(a.contacts.iter().map(|c| c.state).collect::<Vec<_>>(), b.contacts.iter().map(|c| c.state).collect::<Vec<_>>(), "{id} {}", a.name);
            // The moments are about the middle of the model, wherever it is.
            for d in 3..6 {
                assert!((a.applied[d] - b.applied[d]).abs() < 1e-6 * big * 100.0, "{id} {}", a.name);
            }
        }
        assert!((0..3).all(|d| (r1.moment_centre[d] - r0.moment_centre[d] - [1e6, 0.0, -1e6][d]).abs() < 1e-6));
    }
}

#[test]
fn a_mechanism_is_found_at_any_scale_and_only_then() {
    // The L-bend with every length (and the pipe's size) times 1000 and times 1/1000: it still
    // solves (no false mechanism) and balances; with its anchors made rests it is free to slide,
    // and that is found at every scale.
    for s in [1e-3, 1.0, 1e3] {
        let mut m = crate::examples::get("lbend").unwrap();
        for e in &mut m.elements {
            e.d = e.d.map(|v| v * s);
            // A long-radius bend's radius comes from the nominal size, which does not scale.
            if let Comp::Bend { .. } = e.comp {
                e.comp = Comp::Bend { bend: model::BendKind::Custom, r: 1.5 * 0.1524 * s };
            }
        }
        for p in &mut m.pipes {
            p.od *= s;
            p.wall *= s;
            p.corrosion *= s;
            p.ins_t *= s;
            p.clad_t *= s;
        }
        for n in &mut m.nodes {
            n.x *= s;
            n.y *= s;
            n.z *= s;
        }
        m.layout().unwrap();
        let r = crate::solve::analyze(&m).unwrap_or_else(|e| panic!("scale {s}: {e}"));
        assert!(r.cases.iter().all(|c| c.imbalance < 1e-9), "scale {s}");
        let mut free = m.clone();
        for sp in &mut free.supports {
            sp.kind = SupKind::Rest;
            sp.one_way = false;
        }
        let e = crate::solve::analyze(&free).unwrap_err();
        assert!(e.contains("without resistance"), "scale {s}: {e}");
    }
}

#[test]
fn every_example_solves_balances_and_has_no_warnings() {
    for e in crate::examples::list() {
        let m = crate::examples::get(e.id).unwrap();
        if m.elements.is_empty() {
            continue;
        }
        let r = crate::solve::analyze(&m).unwrap_or_else(|x| panic!("{}: {x}", e.id));
        assert!(r.warnings.is_empty(), "{}: {:?}", e.id, r.warnings);
        for c in &r.cases {
            assert!(c.imbalance < 1e-9, "{} {}: {:e}", e.id, c.name, c.imbalance);
        }
        let (back, w) = model::from_json(&model::to_json(&m)).unwrap();
        assert!(w.is_empty() && back == m, "{}", e.id);
    }
}



#[test]
fn speed_gate_on_a_large_rack_with_friction() {
    // 160 bays (about 1440 elements and 1600 supports, one-way rests with friction, guides, line
    // stops): the whole analysis, every case settled. Found in 0.2.2: it took 16 s before the
    // estimated flexibility.
    let m = crate::examples::big(160);
    let t = std::time::Instant::now();
    let r = crate::solve::analyze(&m).unwrap();
    let limit = if cfg!(debug_assertions) { 15.0 } else { 1.0 };
    assert!(t.elapsed().as_secs_f64() < limit, "{:?} for {} elements", t.elapsed(), m.elements.len());
    assert!(r.warnings.is_empty() && r.cases.iter().all(|c| c.imbalance < 1e-9));
}

#[test]
fn random_vessels_check_or_explain_and_round_trip() {
    use crate::vessel::{check, BodyFlange, Legs, Lifting, Part, PartKind, Saddles, Skirt, VNozzle, Vessel};
    let mut ok = 0;
    for seed in 0..200 {
        let mut r = Rng::new(5000 + seed);
        let d = 0.5 + 3.0 * r.f();
        let vertical = r.int(2) == 0;
        let head = |r: &mut Rng| match r.int(4) {
            0 => PartKind::Ellipsoidal,
            1 => PartKind::Hemispherical,
            2 => PartKind::Torispherical { crown: 0.8 + 0.2 * r.f(), knuckle: 0.06 + 0.1 * r.f() },
            _ => PartKind::Ellipsoidal,
        };
        let t = 0.004 + 0.04 * r.f();
        let mut parts = vec![Part { name: "H1".into(), kind: head(&mut r), d, len: 0.0, t, e: 0.7 + 0.3 * r.f() }];
        let mut dd = d;
        for k in 0..1 + r.int(3) {
            if r.int(4) == 0 {
                let d_end = dd * (0.6 + 0.3 * r.f());
                parts.push(Part { name: format!("C{k}"), kind: PartKind::Cone { d_end }, d: dd, len: (dd - d_end) / 2.0 / 0.4, t, e: 1.0 });
                dd = d_end;
            } else {
                parts.push(Part { name: format!("S{k}"), kind: PartKind::Cylinder, d: dd, len: 0.5 + 8.0 * r.f(), t, e: 0.85 });
            }
        }
        parts.push(Part { name: "H2".into(), kind: head(&mut r), d: dd, len: 0.0, t, e: 1.0 });
        let n = parts.len();
        let (od, wall) = crate::library::pipe("4", "80").unwrap();
        let nozzles = (0..r.int(3)).map(|k| VNozzle { name: format!("N{k}"), part: r.int(n as u64) as usize, pos: r.f(), angle: 90.0 * r.int(4) as f64, nps: "4".into(), od, t: wall, pipe: true, leg: 0.006, pad_od: if r.int(2) == 0 { 0.25 } else { 0.0 }, pad_t: 0.01, pad_leg: 0.006, proj: 0.2, link: 0 }).collect();
        let v = Vessel {
            name: format!("R{seed}"),
            vertical,
            p: 2e6 * r.f(),
            liquid: 1000.0 * r.f(),
            level: d * r.f(),
            parts,
            nozzles,
            saddles: (!vertical && r.int(2) == 0).then(|| Saddles { a: 0.2 + 0.5 * r.f(), theta: 120.0 + 60.0 * r.f(), b: 0.2, welded: r.int(2) == 0, rings: r.int(4) == 0 }),
            skirt: (vertical && r.int(3) == 0).then(Skirt::default),
            legs: None,
            seis: 0.3 * r.f(),
            flanges: if r.int(3) == 0 { vec![BodyFlange::default()] } else { vec![] },
            lifting: (r.int(2) == 0).then(Lifting::default),
            pe: if r.int(3) == 0 { 1e5 } else { 0.0 },
            ring_spacing: if r.int(2) == 0 { 2.0 } else { 0.0 },
            ring_i: 1e-6,
            ..Default::default()
        };
        let v = if vertical && v.skirt.is_none() && r.int(3) == 0 { Vessel { legs: Some(Legs::default()), ..v } } else { v };
        // Half of them by the European rules.
        let v = if seed % 2 == 0 { Vessel { rules: crate::vessel::Rules::European, ..v } } else { v };
        match check(&v) {
            Ok(res) => {
                ok += 1;
                let nums = res.parts.iter().flat_map(|p| [p.t_req, p.mawp, p.map, p.test_stress, p.volume, p.metal]).chain([res.mawp, res.map, res.test, res.volume, res.empty, res.operating])
                    .chain(res.nozzles.iter().flat_map(|z| [z.a_req, z.a_avail, z.t_neck_req]))
                    .chain(res.external.iter().flat_map(|x| [x.allow, x.elastic]))
                    .chain(res.saddles.iter().flat_map(|s| s.rows.iter().map(|x| x.stress)))
                    .chain(res.support.iter().flat_map(|s| s.sections.iter().flat_map(|x| [x.tension, x.compression])))
                    .chain(res.lifting.iter().chain(&res.legs).map(|x| x.value));
                for x in nums {
                    assert!(x.is_finite(), "seed {seed}: a result is not a number: {x}");
                }
            }
            Err(e) => assert!(!e.is_empty(), "seed {seed}"),
        }
        // In a model, it round-trips through the file.
        let mut m = Model::new();
        if v.check_data().is_ok() {
            m.vessels.push(v.clone());
            let (back, warn) = model::from_json(&model::to_json(&m)).unwrap();
            assert!(warn.is_empty(), "seed {seed}: {warn:?}");
            assert_eq!(back.vessels, m.vessels, "seed {seed}");
        }
    }
    assert!(ok >= 100, "only {ok} of 200 random vessels could be checked");
}

#[test]
fn speed_gate_for_natural_modes() {
    // The 160-bay rack (about 3 200 points): 20 modes in a few seconds. Its lowest modes are the
    // loops rocking about the line's axis, held only by the pipe's torsion between the end anchors
    // (rests and guides do not hold a pipe's rotation): about 2.4 Hz·bay / bays.
    let mut m = crate::examples::big(160);
    m.settings.modes = 20;
    let t = std::time::Instant::now();
    let r = crate::solve::analyze(&m).unwrap();
    let s = t.elapsed().as_secs_f64();
    assert_eq!(r.modes.len(), 20);
    assert!(r.modes[0].freq > 0.0 && r.modes.iter().all(|x| x.freq.is_finite()));
    eprintln!("modes: {s:.2} s, f1 {:.3} Hz", r.modes[0].freq);
    assert!(s < 30.0, "{s} s");
}

/// 0.7.19: supports with friction settle (the audit's rack line and random models).
#[cfg(test)]
mod friction_settles {
    use super::*;
    use crate::model::BendKind;

    #[test]
    fn a_rack_line_with_guided_rests_settles() {
        // Anchors at both ends; at nodes 20, 50 and 80 a one-way rest and a guide, both μ 0.3. Before
        // 0.7.19 the rest and the guide handed the direction along the pipe to each other on every
        // solve, and every case ended "did not settle".
        let mut d = Doc::new(Model::new());
        let (p, m, c) = (d.m.pipes[0].id, d.m.materials[0].id, d.m.conds[0].id);
        let bend = Comp::Bend { bend: BendKind::Long, r: 0.0 };
        let run: [(u32, [f64; 3], bool); 8] = [(20, [4.5, 0.0, 0.0], false), (30, [4.5, 0.0, 0.0], false), (40, [4.5, 0.0, 0.0], true), (50, [0.0, 0.0, 4.5], false), (60, [0.0, 0.0, 4.5], true), (70, [0.0, 2.0, 0.0], true), (80, [4.5, 0.0, 0.0], false), (90, [4.5, 0.0, 0.0], false)];
        for (to, dv, b) in run {
            let el = Element { from: to - 10, to, d: dv, pipe: p, material: m, cond: c, comp: if b { bend.clone() } else { Comp::Pipe }, ..Default::default() };
            d.apply(Op::Add { item: Item::Element(el), after: None }).expect("element");
        }
        d.m.conds[0].t[0] = 423.15;
        for n in [10, 90] {
            d.apply(Op::Add { item: Item::Support(Support { node: n, kind: SupKind::Anchor, ..Default::default() }), after: None }).expect("anchor");
        }
        for n in [20, 50, 80] {
            for kind in [SupKind::Rest, SupKind::Guide] {
                let one_way = kind == SupKind::Rest;
                d.apply(Op::Add { item: Item::Support(Support { node: n, kind, one_way, mu: 0.3, ..Default::default() }), after: None }).expect("support");
            }
        }
        let r = crate::solve::analyze(&d.m).expect("analyze");
        assert!(!r.warnings.iter().any(|w| w.contains("did not settle")), "{:?}", r.warnings);
        assert!(r.cases.iter().all(|c| c.imbalance < 1e-6), "{:?}", r.cases.iter().map(|c| c.imbalance).collect::<Vec<_>>());
        // The hot case slides: friction at the guided rests, each at most μ times its load.
        let hot = r.cases.iter().find(|c| c.friction.iter().any(|f| f.state == "sliding")).expect("sliding");
        for f in &hot.friction {
            let size = (f.force[0].powi(2) + f.force[1].powi(2) + f.force[2].powi(2)).sqrt();
            assert!(size <= f.mu * f.normal * (1.0 + 1e-4) + 1e-6, "{size} {} {}", f.mu, f.normal);
        }
    }

    #[test]
    fn random_models_with_friction_gaps_and_one_way_rests_settle() {
        // 120 random models (before 0.7.19, 8 of them had cases that ended "did not settle").
        let mut unsettled = vec![];
        for seed in 0..120u64 {
            let mut r = Rng::new(seed);
            let m = random_model(&mut r, [15, 30, 60][(seed % 3) as usize]);
            if let Ok(res) = crate::solve::analyze(&m) {
                if res.warnings.iter().any(|w| w.contains("did not settle")) {
                    unsettled.push(seed);
                }
                assert!(res.cases.iter().all(|c| c.imbalance < 1e-5), "seed {seed}");
            }
        }
        assert!(unsettled.is_empty(), "{unsettled:?}");
    }
}

/// 0.7.24: a check that could not be made, or a case whose solve is not valid, is never a pass.
#[cfg(test)]
mod honest {
    use super::*;

    #[test]
    fn a_case_that_does_not_settle_is_marked_and_its_ranges_too() {
        // One of the random models whose friction and one-way rests still do not settle.
        let m = random_model(&mut Rng::new(271), 120);
        let r = crate::solve::analyze(&m).expect("analyse");
        let bad: Vec<&str> = r.cases.iter().filter(|c| c.status == "not settled").map(|c| c.name.as_str()).collect();
        assert!(!bad.is_empty(), "{:?}", r.cases.iter().map(|c| (c.name.clone(), c.status)).collect::<Vec<_>>());
        assert!(r.warnings.iter().any(|w| w.contains("not valid")));
        // A range built on a case that did not settle is not valid either.
        for c in m.cases.iter().filter(|c| matches!(c.recipe, model::Recipe::Range { a, b } if bad.iter().any(|n| m.cases.iter().any(|x| (x.id == a || x.id == b) && &x.name == n)))) {
            assert_eq!(r.cases.iter().find(|x| x.id == c.id).unwrap().status, "not settled", "{}", c.name);
        }
        // Every case of a model that settles is "ok".
        let ok = crate::solve::analyze(&crate::examples::get("steam").unwrap()).unwrap();
        assert!(ok.cases.iter().all(|c| c.status == "ok"), "{:?}", ok.cases.iter().map(|c| (c.name.clone(), c.status)).collect::<Vec<_>>());
    }

    #[test]
    fn allowables_past_their_table_and_missing_ones_are_not_checked() {
        // The carbon steel's allowables end at 350 °C: at 400 °C they were held at the 350 °C value.
        let mut m = crate::examples::get("zbend").unwrap();
        m.conds[0].t[0] = model::K0 + 400.0;
        crate::cases::rebuild(&mut m);
        let r = crate::solve::analyze(&m).unwrap();
        let exp = r.cases.iter().find(|c| c.name == "EXP1").unwrap();
        assert!(exp.stresses.is_empty() && exp.unchecked > 0);
        assert!(r.unchecked.iter().any(|u| u.reason.contains("end at 350 °C") && u.cases.iter().any(|c| c == "EXP1")), "{:?}", r.unchecked);
        assert!(r.warnings.iter().any(|w| w.contains("were not checked")), "{:?}", r.warnings);
        // Past the expansion table too (it ends at 450 °C), the last value is used, with a warning.
        m.conds[0].t[0] = model::K0 + 500.0;
        let r = crate::solve::analyze(&m).unwrap();
        assert!(r.warnings.iter().any(|w| w.contains("expansion table ends at 450 °C")), "{:?}", r.warnings);
        // SUS takes Sh at the operating temperature too, so it is not checked either.
        assert!(r.cases.iter().find(|c| c.name == "SUS").unwrap().stresses.is_empty());
        // A material with no allowables: every element on it, in every checked case.
        let mut m = crate::examples::get("zbend").unwrap();
        m.materials[0].allow.clear();
        let r = crate::solve::analyze(&m).unwrap();
        assert_eq!(r.unchecked.len(), m.elements.len());
        assert!(r.cases.iter().all(|c| c.stresses.is_empty()));
    }

    #[test]
    fn a_nozzle_with_nothing_holding_it_and_vacuum_are_said() {
        let mut m = crate::examples::get("pump").unwrap();
        let z = m.nozzles[0].node;
        m.supports.retain(|s| s.node != z);
        m.supports.push(model::Support { id: 9999, node: m.elements.last().unwrap().to, kind: model::SupKind::Anchor, ..Default::default() });
        m.conds[0].p[1] = -0.5e5;
        crate::cases::rebuild(&mut m);
        let r = crate::solve::analyze(&m).unwrap();
        assert!(r.cases.iter().flat_map(|c| &c.nozzles).all(|n| n.pass.is_none()));
        assert!(r.warnings.iter().any(|w| w.contains("no anchor or support holds the pipe there")), "{:?}", r.warnings);
        assert!(r.warnings.iter().any(|w| w.contains("vacuum")), "{:?}", r.warnings);
    }

    #[test]
    fn a_repaired_file_names_every_item_it_changed() {
        // 0.8.2: a damaged file says, item by item, what was left out or changed, not only how many.
        let m = crate::examples::get("pump").unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&model::to_json(&m)).unwrap();
        let nz = m.nozzles[0].node;
        // A support on a node not in the model, with a tag.
        let mut sp = v["supports"][0].clone();
        sp["id"] = serde_json::json!(7001);
        sp["node"] = serde_json::json!(4040);
        sp["tag"] = serde_json::json!("S-10");
        v["supports"].as_array_mut().unwrap().push(sp);
        // A second nozzle at the same node.
        let mut z = v["nozzles"][0].clone();
        z["id"] = serde_json::json!(7002);
        z["name"] = serde_json::json!("N-2");
        v["nozzles"].as_array_mut().unwrap().push(z);
        // A load that cannot be read, and one on a missing node.
        v["loads"].as_array_mut().unwrap().push(serde_json::json!({"id": 7003, "node": "ten"}));
        v["loads"].as_array_mut().unwrap().push(serde_json::json!({"id": 7004, "node": 5050, "f": [1.0, 0.0, 0.0], "m": [0.0, 0.0, 0.0]}));
        // A thermowell from before damping was saved.
        let mut tw = serde_json::to_value(crate::thermowell::Thermowell { name: "TW-1".into(), ..Default::default() }).unwrap();
        tw["damping"] = serde_json::json!(0.0);
        v["thermowells"] = serde_json::json!([tw]);
        // A pipe whose corrosion allowance leaves no wall.
        v["pipes"][0]["corrosion"] = serde_json::json!(1.0);
        let (back, warn) = model::from_json(&v.to_string()).unwrap();
        back.check().unwrap();
        let has = |t: &str| warn.iter().any(|w| w.contains(t));
        assert!(has("The anchor S-10 at node 4040 was left out: node 4040 is not in the model."), "{warn:?}");
        assert!(has(&format!("The nozzle \"N-2\" at node {nz} was left out: another nozzle is at node {nz}.")), "{warn:?}");
        assert!(has("One of the loads (number 7003) could not be read and was left out."), "{warn:?}");
        assert!(has("The load at node 5050 was left out: node 5050 is not in the model."), "{warn:?}");
        assert!(has("The thermowell TW-1 had no damping ratio: 0.0005 is used."), "{warn:?}");
        assert!(has("its corrosion allowance was damaged or left no wall, so it is 0."), "{warn:?}");
        // One line for each, and nothing said only as a count.
        assert_eq!(warn.len(), 6, "{warn:?}");
        // A long list is said up to 20 lines, then counted.
        let mut v2: serde_json::Value = serde_json::from_str(&model::to_json(&m)).unwrap();
        for k in 0..25 {
            v2["loads"].as_array_mut().unwrap().push(serde_json::json!({"id": 8000 + k, "node": 6000 + k, "f": [1.0, 0.0, 0.0], "m": [0.0, 0.0, 0.0]}));
        }
        let (_, warn) = model::from_json(&v2.to_string()).unwrap();
        assert_eq!(warn.len(), 21, "{warn:?}");
        assert!(warn[19].contains("node 6019") && warn[20] == "… and 5 more like the line above.", "{warn:?}");
    }

    #[test]
    fn a_wall_used_up_and_two_nozzles_at_a_node_are_refused() {
        // 0.7.26: a wall whose mill tolerance and corrosion leave nothing was accepted, and a file
        // could hold two nozzles at one node, each taking the node's whole load.
        let mut m = crate::examples::get("pump").unwrap();
        m.pipes[0].corrosion = m.pipes[0].wall * 0.9;
        assert!(m.check().unwrap_err().contains("mill tolerance"));
        let mut m = crate::examples::get("pump").unwrap();
        let mut z = m.nozzles[0].clone();
        z.id = m.next;
        m.next += 1;
        m.nozzles.push(z);
        assert!(m.check().unwrap_err().contains("Two nozzles are at node"));
        // A file with two keeps the first.
        let (back, _) = crate::model::from_json(&crate::model::to_json(&m)).unwrap();
        assert_eq!(back.nozzles.len(), 1);
    }
}
