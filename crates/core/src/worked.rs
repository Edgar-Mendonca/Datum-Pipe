//! Hand-worked cases (FAMILY §11, trust in the results): one small model for each component and
//! support kind, with the expected values worked out by hand before running.
#![cfg(test)]

use crate::doc::{Doc, Item, Op};
use crate::elements::KAPPA;
use crate::examples::table;
use crate::model::{Comp, Load, Nozzle, Pipe, RigidKind, SupKind, Support, TeeKind, K0};
use crate::solve::{analyze, Results};

fn no_g(d: &mut Doc) {
    let mut s = d.m.settings.clone();
    s.g = 0.0;
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
}
fn sup(d: &mut Doc, node: u32, kind: SupKind) {
    d.apply(Op::Add { item: Item::Support(Support { node, kind, ..Default::default() }), after: None }).unwrap();
}
fn load(d: &mut Doc, node: u32, f: [f64; 3]) {
    d.apply(Op::Add { item: Item::Load(Load { node, f, m: [0.0; 3], ..Default::default() }), after: None }).unwrap();
}
fn comp(d: &mut Doc, to: u32, c: Comp) {
    let mut e = d.m.elements.iter().find(|e| e.to == to).unwrap().clone();
    e.comp = c;
    d.apply(Op::Set { item: Item::Element(e) }).unwrap();
}
fn case<'a>(r: &'a Results, n: &str) -> &'a crate::solve::CaseResult {
    r.cases.iter().find(|c| c.name == n).unwrap()
}
fn at(r: &Results, c: &str, node: u32) -> [f64; 6] {
    case(r, c).disp[r.geom.node_point[&node]]
}
fn react(r: &Results, c: &str, node: u32) -> [f64; 6] {
    let mut s = [0.0; 6];
    for x in case(r, c).reactions.iter().filter(|x| x.node == node) {
        for i in 0..6 {
            s[i] += x.f[i];
        }
    }
    s
}
/// 6" Sch 40 carbon steel: E at 21 °C, I, A, G.
fn props(d: &Doc) -> (f64, f64, f64, f64) {
    let p = &d.m.pipes[0];
    let e = crate::library::interp(&d.m.materials[0].e, d.m.settings.ambient);
    let id = p.od - 2.0 * p.wall;
    let pi = std::f64::consts::PI;
    (e, pi / 64.0 * (p.od.powi(4) - id.powi(4)), pi / 4.0 * (p.od.powi(2) - id.powi(2)), e / 2.6)
}
fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * b.abs().max(1e-30)
}

#[test]
fn a_spring_under_a_cantilever_tip() {
    // 3 m cantilever, spring k = 1e6 N/m under the tip, 10 kN down: δ = P / (k + 1/c), with the
    // cantilever's compliance c = L³/3EI + L/κGA.
    let mut d = table("spring", &[(10, 20, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Spring { dir: [0.0, 1.0, 0.0], k: 1e6 });
    load(&mut d, 20, [0.0, -10e3, 0.0]);
    let (e, i, a, g) = props(&d);
    let c = 27.0 / (3.0 * e * i) + 3.0 / (KAPPA * g * a);
    let want = -10e3 / (1e6 + 1.0 / c);
    let r = analyze(&d.m).unwrap();
    assert!(close(at(&r, "OPE1", 20)[1], want, 1e-10), "{} {want}", at(&r, "OPE1", 20)[1]);
    // The spring carries k δ.
    assert!(close(react(&r, "OPE1", 20)[1], -1e6 * want, 1e-9));
}

#[test]
fn an_imposed_settlement_between_anchors() {
    // 4 m between anchors, the far one settles 10 mm: F = 12 EI δ / (L³ (1 + Φ)), Φ = 12 EI / (κ G A L²).
    let mut d = table("settle", &[(10, 20, 4.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Anchor);
    let mut s = d.m.supports[1].clone();
    s.disp[0][1] = -0.010;
    d.apply(Op::Set { item: Item::Support(s) }).unwrap();
    let (e, i, a, g) = props(&d);
    let l = 4.0f64;
    let phi = 12.0 * e * i / (KAPPA * g * a * l * l);
    let f = 12.0 * e * i * 0.010 / (l.powi(3) * (1.0 + phi));
    let r = analyze(&d.m).unwrap();
    // The anchor pulls the pipe down with it.
    assert!(close(react(&r, "OPE1", 20)[1], -f, 1e-10), "{:?} {f}", react(&r, "OPE1", 20));
    assert!(close(at(&r, "OPE1", 20)[1], -0.010, 1e-12));
    // The sustained case does not see it; the expansion range does.
    assert!(react(&r, "SUS", 20)[1].abs() < 1e-6 && close(react(&r, "EXP1", 20)[1], -f, 1e-10));
}

#[test]
fn guides_line_stops_and_skewed_restraints_hold_only_their_direction() {
    // A cantilever along X with a force (1, 2, −1) kN at the tip, held there by one support.
    for (kind, free, held) in [
        (SupKind::Guide, [true, true, false], "Z"),
        (SupKind::Linestop, [false, true, true], "X"),
        (SupKind::Rest, [true, false, true], "Y"),
        (SupKind::Restraint { dir: [0.0, 1.0, 1.0] }, [true, true, true], "skew"),
    ] {
        let mut d = table("guide", &[(10, 20, 3.0, 0.0, 0.0)]);
        no_g(&mut d);
        sup(&mut d, 10, SupKind::Anchor);
        sup(&mut d, 20, kind.clone());
        load(&mut d, 20, [1e3, 2e3, -1e3]);
        let r = analyze(&d.m).unwrap();
        let u = at(&r, "OPE1", 20);
        for k in 0..3 {
            if free[k] {
                assert!(u[k].abs() > 1e-7, "{held}: direction {k} should move: {u:?}");
            } else {
                assert!(u[k].abs() < 1e-12, "{held}: direction {k} should be held: {u:?}");
            }
        }
        if held == "skew" {
            // Along (0, 1, 1)/√2 it hardly moves (a stiff spring), across it, it does.
            let along = (u[1] + u[2]) / 2f64.sqrt();
            assert!(along.abs() < 1e-6 * u[1].abs().max(1e-9) + 1e-9, "{u:?}");
        }
        assert!(case(&r, "OPE1").imbalance < 1e-9);
    }
}

#[test]
fn a_valve_and_a_constant_support_carry_their_weight() {
    // 6 m between anchors with a 200 kg valve in the middle (1 m long), empty pipe: the anchors carry
    // the pipe's weight over 5 m plus 200 kg, and the valve's 1 m of pipe metal is replaced by it.
    let mut d = table("valve", &[(10, 20, 2.5, 0.0, 0.0), (20, 30, 1.0, 0.0, 0.0), (30, 40, 2.5, 0.0, 0.0)]);
    comp(&mut d, 30, Comp::Rigid { rigid: RigidKind::Valve, mass: 200.0 });
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 40, SupKind::Anchor);
    let w = crate::solve::weight(&d.m, d.m.pipes[0].id, d.m.materials[0].rho, false);
    let want = w * 5.0 + 200.0 * 9.806_65;
    let r = analyze(&d.m).unwrap();
    let fy = react(&r, "SUS", 10)[1] + react(&r, "SUS", 40)[1];
    assert!(close(fy, want, 1e-12), "{fy} {want}");
    // A constant-force support of 1 kN at the valve takes 1 kN off the anchors in every weight case.
    sup(&mut d, 20, SupKind::Constant { load: 1000.0 });
    let r = analyze(&d.m).unwrap();
    let fy2 = react(&r, "SUS", 10)[1] + react(&r, "SUS", 40)[1];
    assert!(close(fy2, want - 1000.0, 1e-12) && close(react(&r, "SUS", 20)[1], 1000.0, 1e-12));
    assert!(react(&r, "EXP1", 20)[1].abs() < 1e-9);
}

#[test]
fn a_reducer_tapers_between_its_two_sizes() {
    // A 1 m concentric reducer 6" Sch 40 to 4" Sch 40, anchored at the big end, pulled at the small
    // end: the stretch is ∫ P / (E A(s)) ds with A from the diameter and wall varying linearly
    // (here by a 2000-step midpoint sum, independent of the element's Gauss points).
    let mut d = table("reducer", &[(10, 20, 1.0, 0.0, 0.0)]);
    no_g(&mut d);
    let small = Pipe::std(0, "4", "40");
    let o = d.apply(Op::Add { item: Item::Pipe(small.clone()), after: None }).unwrap();
    comp(&mut d, 20, Comp::Reducer { to: o[0] });
    sup(&mut d, 10, SupKind::Anchor);
    load(&mut d, 20, [10e3, 0.0, 0.0]);
    let (e, ..) = props(&d);
    let big = &d.m.pipes[0];
    let n = 2000;
    let mut stretch = 0.0;
    for k in 0..n {
        let s = (k as f64 + 0.5) / n as f64;
        let (od, t) = (big.od + (small.od - big.od) * s, big.wall + (small.wall - big.wall) * s);
        let a = std::f64::consts::PI / 4.0 * (od * od - (od - 2.0 * t).powi(2));
        stretch += 10e3 / (e * a) / n as f64;
    }
    let r = analyze(&d.m).unwrap();
    assert!(close(at(&r, "OPE1", 20)[0], stretch, 1e-6), "{} {stretch}", at(&r, "OPE1", 20)[0]);
    // Its SIF: a 25 mm taper over 1 m is a 0.7° cone, so i = 0.5 + 0.01 α √(D2/t2) is under 1: 1.0.
    let s = &case(&r, "SUS").stresses[0];
    assert!((s.ii - 1.0).abs() < 1e-12);
}

#[test]
fn a_welding_tee_intensifies_the_stresses_at_its_node() {
    // A tee at node 20: run 10–20–30 along X, branch 20–40 up; anchored at 10, 30 and 40; heated.
    let mut d = table("tee", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0), (20, 40, 0.0, 3.0, 0.0)]);
    comp(&mut d, 20, Comp::Tee { tee: TeeKind::Welding, pad: 0.0 });
    let mut c = d.m.conds[0].clone();
    c.t[0] = K0 + 200.0;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    for n in [10, 30, 40] {
        sup(&mut d, n, SupKind::Anchor);
    }
    let r = analyze(&d.m).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let p = &d.m.pipes[0];
    let sif = crate::code::tee(TeeKind::Welding, p.wall, p.od, 0.0);
    let pt = r.geom.node_point[&20];
    let at_tee: Vec<_> = case(&r, "EXP1").stresses.iter().filter(|s| s.point == pt).collect();
    assert_eq!(at_tee.len(), 3);
    assert!(at_tee.iter().all(|s| (s.ii - sif.ii).abs() < 1e-12 && (s.io - sif.io).abs() < 1e-12));
    // Away from the tee the pipe is plain (i = 1).
    assert!(case(&r, "EXP1").stresses.iter().filter(|s| s.point != pt).all(|s| s.ii == 1.0));
}

#[test]
fn a_nozzle_reports_the_anchor_load_in_its_own_axes() {
    // A pump nozzle at node 10 pointing up (+Y) into the pipe; 2 m up then 3 m along X to an anchor;
    // a 5 kN force along X at the corner. The nozzle carries the pipe's push: axial = the vertical
    // load on it, shear = the horizontal one.
    let mut d = table("nozzle", &[(10, 20, 0.0, 2.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 30, SupKind::Anchor);
    d.apply(Op::Add { item: Item::Nozzle(Nozzle { node: 10, name: "P-101 discharge".into(), axis: [0.0, 1.0, 0.0], allow: [1e9, 1e9, 1e9, 1e9], ..Default::default() }), after: None }).unwrap();
    load(&mut d, 20, [5e3, 0.0, 0.0]);
    let r = analyze(&d.m).unwrap();
    let c = case(&r, "OPE1");
    let z = &c.nozzles[0];
    let rx = react(&r, "OPE1", 10);
    assert!(close(z.local[0], -rx[1], 1e-12), "{:?} {rx:?}", z.local);
    assert!(close(z.shear, rx[0].hypot(rx[2]), 1e-12) && close(z.bending, rx[3].hypot(rx[5]), 1e-12));
    assert_eq!(z.pass, Some(true));
}

#[test]
fn a_nozzle_takes_the_anchor_load_and_not_a_spring_at_the_same_node() {
    // The same nozzle as above on a flexible wall (axial 2e6 N/m), with a spring (k = 1e6 N/m
    // along Y) also at node 10 and 5 kN down at the corner as well. Node 10 moves down by δ, the
    // wall takes 2e6 δ and the spring 1e6 δ: the nozzle's load is the anchor's (the wall's)
    // reaction alone, axial = −(the anchor's Y reaction), not the anchor's plus the spring's.
    let mut d = table("nozzle", &[(10, 20, 0.0, 2.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 10, SupKind::Spring { dir: [0.0, 1.0, 0.0], k: 1e6 });
    sup(&mut d, 30, SupKind::Anchor);
    d.apply(Op::Add { item: Item::Nozzle(Nozzle { node: 10, name: "P-101 discharge".into(), axis: [0.0, 1.0, 0.0], allow: [1e9, 1e9, 1e9, 1e9], stiff: [2e6, 0.0, 0.0, 0.0, 0.0], ..Default::default() }), after: None }).unwrap();
    load(&mut d, 20, [5e3, -5e3, 0.0]);
    let r = analyze(&d.m).unwrap();
    let c = case(&r, "OPE1");
    let anchor = d.m.supports.iter().find(|s| s.node == 10 && s.kind == SupKind::Anchor).unwrap().id;
    let ra = c.reactions.iter().find(|x| x.support == anchor).unwrap().f;
    let rs: f64 = c.reactions.iter().filter(|x| x.node == 10 && x.support != anchor).map(|x| x.f[1]).sum();
    // By hand: the wall and the spring see the same δ, so the spring's reaction is half the wall's.
    let dy = at(&r, "OPE1", 10)[1];
    assert!(dy < 0.0 && close(rs, -1e6 * dy, 1e-9) && close(ra[1], -2e6 * dy, 1e-9), "{dy} {rs} {ra:?}");
    let z = &c.nozzles[0];
    assert!(close(z.local[0], -ra[1], 1e-12), "{:?} {ra:?}", z.local);
    assert!(close(z.shear, ra[0].hypot(ra[2]), 1e-12));
    assert_eq!(z.pass, Some(true));
    assert!(r.warnings.iter().any(|w| w.contains("its loads are those of the anchor (support") && w.contains("The spring (support") && w.contains("carries the pipe and is not counted")), "{:?}", r.warnings);
}

#[test]
fn a_nozzle_with_only_a_spring_at_its_node_is_not_checked() {
    // A spring carries the pipe, not the equipment: with no anchor or rigid restraint at the nozzle,
    // the nozzle's loads are not checked (not 0 and passing).
    let mut d = table("nozzle", &[(10, 20, 0.0, 2.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Spring { dir: [0.0, 1.0, 0.0], k: 1e6 });
    sup(&mut d, 30, SupKind::Anchor);
    d.apply(Op::Add { item: Item::Nozzle(Nozzle { node: 10, name: "N1".into(), axis: [0.0, 1.0, 0.0], allow: [1e9, 1e9, 1e9, 1e9], ..Default::default() }), after: None }).unwrap();
    load(&mut d, 20, [0.0, -5e3, 0.0]);
    let r = analyze(&d.m).unwrap();
    let z = &case(&r, "OPE1").nozzles[0];
    assert_eq!(z.pass, None);
    assert!(z.local.iter().all(|v| *v == 0.0));
    assert!(r.warnings.iter().any(|w| w.contains("Nozzle N1") && w.contains("only the spring (support") && w.contains(" is there") && w.contains("not checked")), "{:?}", r.warnings);
}

#[test]
fn liberal_allowable_and_cycles() {
    // The Z-bend: the liberal allowable adds Sh − SL; 100 000 cycles lower f to 6 × 1e5^−0.2 = 0.6.
    let mut m = crate::examples::get("zbend").unwrap();
    let r = analyze(&m).unwrap();
    let basic = case(&r, "EXP1").stresses[0].allow;
    m.settings.liberal = true;
    let r = analyze(&m).unwrap();
    assert!(case(&r, "EXP1").stresses[0].allow > basic);
    m.settings.liberal = false;
    m.settings.cycles = 1e5;
    let r = analyze(&m).unwrap();
    assert!(close(case(&r, "EXP1").stresses[0].allow, basic * 6.0 * 1e5f64.powf(-0.2), 1e-12));
}

#[test]
fn the_hydrotest_fills_the_line_with_water() {
    // 6 m of 6" Sch 40 between anchors, empty in service; the hydrotest case carries the pipe and
    // its water: ρ_steel A_metal g + 1000 A_bore g per metre.
    let mut d = table("hydro", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 30, SupKind::Anchor);
    let mut s = d.m.settings.clone();
    s.hydro = true;
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
    assert!(d.m.cases.iter().any(|c| c.name == "HYD"));
    let p = &d.m.pipes[0];
    let pi = std::f64::consts::PI;
    let id = p.od - 2.0 * p.wall;
    let w = 9.806_65 * (d.m.materials[0].rho * pi / 4.0 * (p.od * p.od - id * id) + 1000.0 * pi / 4.0 * id * id);
    let r = analyze(&d.m).unwrap();
    let fy = react(&r, "HYD", 10)[1] + react(&r, "HYD", 30)[1];
    assert!(close(fy, 6.0 * w, 1e-12), "{fy} {}", 6.0 * w);
    // In service it is empty: less load.
    assert!(react(&r, "SUS", 10)[1] < react(&r, "HYD", 10)[1]);
}

#[test]
fn an_occasional_case_is_checked_against_a_third_more() {
    // A user's own OCC case (weight and pressure, no occasional loads yet in 0.1): its allowable is
    // 1.33 Sh and its stress the sustained stress.
    let mut m = crate::examples::get("lbend").unwrap();
    let mut cs = m.cases.clone();
    cs.push(crate::model::LoadCase { id: 0, name: "OCC".into(), kind: crate::model::CaseKind::Occ, recipe: crate::model::Recipe::Sum { w: true, fill: crate::model::Contents::Operating, pats: vec![], t: 0, d: 0, p: 1, wind: false, seis: false, relief: false, neg: false, cs: false }, states: 0 });
    let mut d = Doc::new(m.clone());
    d.apply(Op::SetCases { cases: cs }).unwrap();
    m = d.m;
    let r = analyze(&m).unwrap();
    let (sus, occ) = (case(&r, "SUS"), case(&r, "OCC"));
    for (a, b) in sus.stresses.iter().zip(&occ.stresses) {
        assert!(close(b.stress, a.stress, 1e-12) && close(b.allow, 1.33 * a.allow, 1e-12));
    }
}

#[test]
fn a_range_takes_sh_at_the_hotter_case() {
    // Found by review: EXP1–2 took Sh at case 2 even when case 1 was hotter. T1 = 300 °C, T2 = 100 °C
    // (inside the material's allowable table, which ends at 350 °C: past it nothing is checked).
    let mut m = crate::examples::get("zbend").unwrap();
    m.conds[0].t = crate::model::nine(&[K0 + 300.0, K0 + 100.0], K0 + 21.0);
    crate::cases::rebuild(&mut m);
    let r = analyze(&m).unwrap();
    let mat = &m.materials[0];
    let f = crate::code::range_factor(m.settings.cycles);
    let want = crate::code::allowable_range(f, crate::library::interp(&mat.allow, m.settings.ambient), crate::library::interp(&mat.allow, K0 + 300.0), None);
    assert!(close(case(&r, "EXP1–2").stresses[0].allow, want, 1e-12) && close(case(&r, "EXP1").stresses[0].allow, want, 1e-12));
}

#[test]
fn a_line_stop_at_a_tee_holds_the_run_only() {
    // Found by review: the axis at a tee averaged in the branch. Run 10–20–30 along X drawn towards
    // the tee from both ends, branch 20–40 along Z; a line stop at 20 must not take a Z load.
    let mut d = table("tee stop", &[(10, 20, 3.0, 0.0, 0.0), (30, 20, -3.0, 0.0, 0.0), (20, 40, 0.0, 0.0, 3.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 40, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Linestop);
    load(&mut d, 20, [0.0, 0.0, 1e3]);
    let r = analyze(&d.m).unwrap();
    let ls = case(&r, "OPE1").reactions.iter().find(|x| x.node == 20).unwrap().f;
    assert!(ls[2].abs() < 1e-9 && ls[1].abs() < 1e-9, "{ls:?}");
}

#[test]
fn a_tee_marked_on_its_branch_uses_the_run_size() {
    // Found by review: a 2" branch drawn into a 6" run took h from the 2" pipe.
    let mut d = table("tee branch", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
    let o = d.apply(Op::Add { item: Item::Pipe(Pipe::std(0, "2", "40")), after: None }).unwrap();
    let e = crate::model::Element { from: 40, to: 20, d: [0.0, 0.0, -2.0], pipe: o[0], material: d.m.materials[0].id, cond: d.m.conds[0].id, comp: Comp::Tee { tee: TeeKind::Welding, pad: 0.0 }, ..Default::default() };
    d.apply(Op::Add { item: Item::Element(e), after: None }).unwrap();
    let g = crate::geom::Geom::build(&d.m).unwrap();
    assert_eq!(g.tees[0].pipe, d.m.pipes[0].id);
    assert!((crate::mat::dot(g.tees[0].normal, [0.0, 1.0, 0.0]).abs() - 1.0).abs() < 1e-12, "{:?}", g.tees[0].normal);
}

#[test]
fn a_reducer_wall_is_checked_at_both_ends() {
    // 6" Sch 40 to 4" Sch 40 at 50 bar, the small end with its own 3 mm corrosion allowance: one
    // check per end, each with its own pipe.
    let mut d = table("reducer wall", &[(10, 20, 1.0, 0.0, 0.0)]);
    let mut small = Pipe::std(0, "4", "40");
    small.corrosion = 0.003;
    let o = d.apply(Op::Add { item: Item::Pipe(small.clone()), after: None }).unwrap();
    comp(&mut d, 20, Comp::Reducer { to: o[0] });
    let mut c = d.m.conds[0].clone();
    c.p[0] = 50e5;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    sup(&mut d, 10, SupKind::Anchor);
    let r = analyze(&d.m).unwrap();
    let ends: Vec<_> = r.walls.iter().filter(|w| w.case == 1).collect();
    assert_eq!(ends.len(), 2);
    let s = ends.iter().find(|w| w.at == "small end").unwrap();
    let big = ends.iter().find(|w| w.at == "large end").unwrap();
    assert!((s.od - small.od).abs() < 1e-12 && (big.od - d.m.pipes[0].od).abs() < 1e-12);
    // The small end: tm = t + 3 mm.
    assert!((s.t_min - s.t_design - 0.003).abs() < 1e-12);
}

#[test]
fn two_rigid_supports_in_one_direction_share_the_load() {
    // A rest and a vertical restraint both at node 20 of a cantilever: 10 kN down is shared 5 + 5,
    // with a warning; the total is the one support's.
    let mut d = table("shared", &[(10, 20, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Rest);
    load(&mut d, 20, [0.0, -10e3, 0.0]);
    let one = react(&analyze(&d.m).unwrap(), "OPE1", 20)[1];
    sup(&mut d, 20, SupKind::Restraint { dir: [0.0, 1.0, 0.0] });
    let r = analyze(&d.m).unwrap();
    let each: Vec<f64> = case(&r, "OPE1").reactions.iter().filter(|x| x.node == 20).map(|x| x.f[1]).collect();
    assert_eq!(each.len(), 2);
    assert!(close(each[0], one / 2.0, 1e-12) && close(each[1], one / 2.0, 1e-12), "{each:?} {one}");
    assert!(r.warnings.iter().any(|w| w.contains("node 20")));
    assert!(case(&r, "OPE1").imbalance < 1e-9);
}

#[test]
fn the_branch_section_modulus_can_be_turned_off() {
    // The same out-of-plane moment on a 2" branch: the stress scales by Z / Ze between the two.
    let build = |ze: bool| {
        let mut d = table("ze", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        s.branch_ze = ze;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let o = d.apply(Op::Add { item: Item::Pipe(Pipe::std(0, "2", "40")), after: None }).unwrap();
        let e = crate::model::Element { from: 20, to: 40, d: [0.0, 0.0, 2.0], pipe: o[0], material: d.m.materials[0].id, cond: d.m.conds[0].id, ..Default::default() };
        d.apply(Op::Add { item: Item::Element(e), after: None }).unwrap();
        comp(&mut d, 20, Comp::Tee { tee: TeeKind::Welding, pad: 0.0 });
        sup(&mut d, 10, SupKind::Anchor);
        sup(&mut d, 30, SupKind::Anchor);
        load(&mut d, 40, [0.0, 1e3, 0.0]);
        let r = analyze(&d.m).unwrap();
        let pt = r.geom.node_point[&20];
        let br = d.m.elements.iter().find(|e| e.to == 40).unwrap().id;
        let st = case(&r, "SUS").stresses.iter().find(|x| x.point == pt && r.geom.segs[x.seg].element == br).unwrap().stress;
        (st, d.m.pipes.clone())
    };
    let ((on, pipes), (off, _)) = (build(true), build(false));
    let (run, b) = (&pipes[0], &pipes[1]);
    let ii = crate::code::tee(TeeKind::Welding, run.wall, run.od, 0.0).ii;
    let ratio = crate::code::z(b.od, b.wall) / crate::code::branch_z(b.od, b.wall, run.wall, ii);
    assert!(close(on / off, ratio, 1e-9), "{} {ratio}", on / off);
}

#[test]
fn pressure_elongation_is_off_unless_chosen_and_stays_out_of_sustained() {
    let build = |on: bool| {
        let mut d = table("pe", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.pressure_elongation = on;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let mut c = d.m.conds[0].clone();
        c.p[0] = 50e5;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        sup(&mut d, 10, SupKind::Anchor);
        sup(&mut d, 30, SupKind::Anchor);
        analyze(&d.m).unwrap()
    };
    let (off, on) = (build(false), build(true));
    assert!(react(&off, "OPE1", 30)[0].abs() < 1e-6);
    assert!(react(&on, "OPE1", 30)[0] < -1e3);
    assert!(close(react(&on, "SUS", 30)[1], react(&off, "SUS", 30)[1], 1e-12));
    assert!(react(&on, "SUS", 30)[0].abs() < 1e-6);
}

#[test]
fn a_thick_wall_fails_with_a_warning() {
    // 2" Sch 40 at 1000 bar with 20 MPa allowed: t ≥ D/6.
    let mut d = table("thick", &[(10, 20, 1.0, 0.0, 0.0)]);
    let mut p = d.m.pipes[0].clone();
    let (od, wall) = crate::library::pipe("2", "40").unwrap();
    p.od = od;
    p.wall = wall;
    d.apply(Op::Set { item: Item::Pipe(p) }).unwrap();
    let mut c = d.m.conds[0].clone();
    c.p[0] = 1000e5;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    sup(&mut d, 10, SupKind::Anchor);
    let r = analyze(&d.m).unwrap();
    assert!(r.walls.iter().any(|w| w.thick && !w.pass));
    assert!(r.warnings.iter().any(|w| w.contains("D/6")));
}

#[test]
fn a_bend_wall_is_checked_at_its_intrados() {
    // An L with a long-radius bend at 20 at 50 bar: the bend has its own check with I > 1, and
    // needs more wall than the straight pipe.
    let mut d = table("bend wall", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 0.0, 3.0, 0.0)]);
    comp(&mut d, 20, Comp::Bend { bend: crate::model::BendKind::Long, r: 0.0 });
    let mut c = d.m.conds[0].clone();
    c.p[0] = 50e5;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    sup(&mut d, 10, SupKind::Anchor);
    let r = analyze(&d.m).unwrap();
    let e = d.m.elements[0].id;
    let pipe = r.walls.iter().find(|w| w.element == e && w.at == "pipe").unwrap();
    let bend = r.walls.iter().find(|w| w.element == e && w.at == "bend").unwrap();
    let rb = crate::geom::bend_radius(&d.m, crate::model::BendKind::Long, 0.0, d.m.pipes[0].id);
    assert!(close(bend.i, crate::code::bend_factor(rb, d.m.pipes[0].od).0, 1e-12));
    assert!(bend.i > 1.0 && bend.t_design > pipe.t_design);
}

fn sup_with(d: &mut Doc, node: u32, kind: SupKind, one_way: bool, gap: f64) {
    d.apply(Op::Add { item: Item::Support(Support { node, kind, one_way, gap, ..Default::default() }), after: None }).unwrap();
}

#[test]
fn a_hot_riser_lifts_the_pipe_off_its_rest() {
    // A 5 m riser anchored at the bottom (10), then 6 m along X to an anchor (30), with a one-way
    // rest in the middle (25). Cold, the rest carries weight; at 300 °C the riser grows about 18 mm
    // and lifts the pipe off the rest, which then carries nothing.
    let mut d = table("riser", &[(10, 20, 0.0, 5.0, 0.0), (20, 25, 3.0, 0.0, 0.0), (25, 30, 3.0, 0.0, 0.0)]);
    let mut c = d.m.conds[0].clone();
    c.t[0] = K0 + 300.0;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 30, SupKind::Anchor);
    sup_with(&mut d, 25, SupKind::Rest, true, 0.0);
    let r = analyze(&d.m).unwrap();
    let state = |c: &str| case(&r, c).contacts.iter().find(|x| x.node == 25).unwrap().clone();
    assert_eq!(state("SUS").state, "touching");
    assert!(react(&r, "SUS", 25)[1] > 0.0);
    let ope = state("OPE1");
    assert_eq!(ope.state, "lifted off");
    assert!(ope.movement > 0.005 && react(&r, "OPE1", 25)[1] == 0.0, "{ope:?}");
    assert!(case(&r, "OPE1").iterations >= 2);
    for c in &r.cases {
        assert!(c.imbalance < 1e-9, "{} {:e}", c.name, c.imbalance);
    }
    // The range is still OPE − SUS.
    let (o, s, e) = (react(&r, "OPE1", 25)[1], react(&r, "SUS", 25)[1], react(&r, "EXP1", 25)[1]);
    assert!(close(e, o - s, 1e-12));
}

#[test]
fn a_guide_gap_stays_open_under_a_small_push() {
    // 3 m cantilever, a Z restraint with a 50 mm gap at the tip, 1 kN along Z: the tip moves about
    // 3.8 mm, well inside the gap, so the restraint carries nothing.
    let mut d = table("gap open", &[(10, 20, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup_with(&mut d, 20, SupKind::Restraint { dir: [0.0, 0.0, 1.0] }, false, 0.05);
    load(&mut d, 20, [0.0, 0.0, 1e3]);
    let (e, i, a, g) = props(&d);
    let c = 27.0 / (3.0 * e * i) + 3.0 / (KAPPA * g * a);
    let r = analyze(&d.m).unwrap();
    assert!(close(at(&r, "OPE1", 20)[2], 1e3 * c, 1e-10));
    assert_eq!(case(&r, "OPE1").contacts[0].state, "open");
    assert_eq!(react(&r, "OPE1", 20)[2], 0.0);
}

#[test]
fn a_rest_from_an_older_file_still_holds_both_ways() {
    // Without one_way (files from before 0.1.7) a rest pulls the pipe down too.
    let mut d = table("two-way", &[(10, 20, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Rest);
    load(&mut d, 20, [0.0, 10e3, 0.0]);
    let r = analyze(&d.m).unwrap();
    assert!(close(react(&r, "OPE1", 20)[1], -10e3, 1e-9));
    assert!(case(&r, "OPE1").contacts.is_empty());
}

#[test]
fn gapped_guides_alone_still_solve() {
    // An L on rests: 10–20 along X, 20–30 along Z. A line stop at 10 (along X) and one at 30 (along Z)
    // leave the L free to turn about node 20 in plan, which only the gapped guides at 10 and 30
    // resist: while their gaps are open they keep a light stiffness so the case can be solved.
    let mut d = table("guides", &[(10, 20, 6.0, 0.0, 0.0), (20, 30, 0.0, 0.0, 6.0)]);
    for n in [10, 20, 30] {
        sup_with(&mut d, n, SupKind::Rest, true, 0.0);
    }
    sup(&mut d, 10, SupKind::Linestop);
    sup(&mut d, 30, SupKind::Linestop);
    sup_with(&mut d, 10, SupKind::Guide, false, 0.003);
    sup_with(&mut d, 30, SupKind::Guide, false, 0.003);
    let mut c = d.m.conds[0].clone();
    c.t[0] = K0 + 150.0;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    let r = analyze(&d.m).unwrap();
    assert!(r.warnings.iter().any(|w| w.contains("light stiffness")), "{:?}", r.warnings);
    for c in &r.cases {
        assert!(c.imbalance < 1e-9, "{} {:e}", c.name, c.imbalance);
    }
}

fn sup_mu(d: &mut Doc, node: u32, kind: SupKind, one_way: bool, mu: f64) {
    d.apply(Op::Add { item: Item::Support(Support { node, kind, one_way, mu, ..Default::default() }), after: None }).unwrap();
}

#[test]
fn friction_opposes_the_movement_in_the_plane_of_a_rest() {
    // 6 m along X, anchored at 10, a rest with μ = 0.3 at 20 carrying 10 kN, heated (the pipe grows
    // along X) and pushed 1 kN along Z: it slides along both, and the friction is μ N straight
    // against the movement across the rest.
    let mut d = table("2D friction", &[(10, 20, 6.0, 0.0, 0.0)]);
    no_g(&mut d);
    let mut c = d.m.conds[0].clone();
    c.t[0] = K0 + 200.0;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    sup(&mut d, 10, SupKind::Anchor);
    sup_mu(&mut d, 20, SupKind::Rest, true, 0.3);
    load(&mut d, 20, [0.0, -10e3, 1e3]);
    let r = analyze(&d.m).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let fr = &case(&r, "OPE1").friction[0];
    assert_eq!(fr.state, "sliding");
    assert!(close(fr.normal, 10e3, 1e-9) && close(crate::mat::norm(fr.force), 3e3, 1e-6), "{fr:?}");
    let u = at(&r, "OPE1", 20);
    let mv = crate::mat::unit([u[0], 0.0, u[2]]);
    assert!(crate::mat::dot(crate::mat::unit(fr.force), mv) < -1.0 + 1e-6, "{fr:?} {u:?}");
    assert!(case(&r, "OPE1").imbalance < 1e-9);
    // Cold, with the 1 kN within μ N, the rest holds it: sticking, with the load as friction.
    let sus = &case(&r, "SUS").friction[0];
    assert_eq!(sus.state, "sticking");
    assert!(close(sus.force[2], -1e3, 1e-9), "{sus:?}");
}

#[test]
fn a_lifted_rest_has_no_friction() {
    // Pushed up off a one-way rest with μ = 0.3 and pulled along X: no load on the rest, so no friction.
    let mut d = table("lifted", &[(10, 20, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup_mu(&mut d, 20, SupKind::Rest, true, 0.3);
    load(&mut d, 20, [1e3, 1e3, 0.0]);
    let r = analyze(&d.m).unwrap();
    let fr = &case(&r, "OPE1").friction[0];
    assert!(crate::mat::norm(fr.force) == 0.0 && fr.normal == 0.0, "{fr:?}");
    assert_eq!(react(&r, "OPE1", 20), [0.0; 6]);
}

#[test]
fn a_guide_pressed_sideways_resists_the_pipe_growing_along_it() {
    // A guide with μ = 0.4 at 20 on a pipe along X, pressed by 5 kN along Z, the rest at 20 taking
    // the vertical: the pipe grows along X and the guide's friction is 0.4 × 5 kN against it.
    let mut d = table("guide friction", &[(10, 20, 6.0, 0.0, 0.0)]);
    no_g(&mut d);
    let mut c = d.m.conds[0].clone();
    c.t[0] = K0 + 200.0;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Rest);
    sup_mu(&mut d, 20, SupKind::Guide, false, 0.4);
    load(&mut d, 20, [0.0, 0.0, 5e3]);
    let r = analyze(&d.m).unwrap();
    let fr = &case(&r, "OPE1").friction[0];
    assert_eq!(fr.state, "sliding");
    assert!(close(fr.normal, 5e3, 1e-9) && close(fr.force[0], -2e3, 1e-9) && fr.force[1].abs() < 1e-9, "{fr:?}");
    for c in &r.cases {
        assert!(c.imbalance < 1e-9, "{} {:e}", c.name, c.imbalance);
    }
}

#[test]
fn wind_acts_across_the_pipe_only_and_on_its_insulation() {
    // A 3 m cantilever along X: wind along X (down its axis) puts no load on it; wind along Z puts
    // q Cd D per metre, with D over 50 mm of insulation.
    let build = |dir: [f64; 3]| {
        let mut d = table("wind", &[(10, 20, 3.0, 0.0, 0.0)]);
        let mut p = d.m.pipes[0].clone();
        p.ins_t = 0.05;
        d.apply(Op::Set { item: Item::Pipe(p) }).unwrap();
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        s.wind_q = 800.0;
        s.wind_cd = 0.6;
        s.wind_dir = dir;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        sup(&mut d, 10, SupKind::Anchor);
        (analyze(&d.m).unwrap(), d.m.pipes[0].od)
    };
    let (r, _) = build([1.0, 0.0, 0.0]);
    assert!(react(&r, "OCC WIN", 10).iter().all(|v| v.abs() < 1e-9));
    let (r, od) = build([0.0, 0.0, -1.0]);
    assert!(close(react(&r, "OCC WIN", 10)[2], 800.0 * 0.6 * (od + 0.1) * 3.0, 1e-12));
    assert!(case(&r, "OCC WIN").stresses.iter().all(|s| (s.allow / case(&r, "SUS").stresses[0].allow - 1.33).abs() < 1e-12));
}

#[test]
fn occasional_cases_come_with_wind_or_seismic_only() {
    let mut m = crate::examples::get("lbend").unwrap();
    assert!(!m.cases.iter().any(|c| c.kind == crate::model::CaseKind::Occ));
    m.settings.wind_q = 500.0;
    m.settings.seis = [0.2, 0.0, 0.2];
    crate::cases::rebuild(&mut m);
    let names: Vec<&str> = m.cases.iter().map(|c| c.name.as_str()).collect();
    for n in ["OPE1+WIN", "OCC WIN", "OPE1+SEIS", "OCC SEIS"] {
        assert!(names.contains(&n), "{names:?}");
    }
    let r = analyze(&m).unwrap();
    for c in &r.cases {
        assert!(c.imbalance < 1e-9, "{} {:e}", c.name, c.imbalance);
    }
    // The occasional stress is never below the sustained one at the same point.
    for (o, s) in case(&r, "OCC SEIS").stresses.iter().zip(&case(&r, "SUS").stresses) {
        assert!(o.stress >= s.stress - 1e-6);
    }
}

#[test]
fn files_without_occasional_loads_still_open() {
    // A file written before 0.1.9: no wind or seismic settings, no wind/seis in the case recipes.
    let m = crate::examples::get("lbend").unwrap();
    let mut j: serde_json::Value = serde_json::from_str(&crate::model::to_json(&m)).unwrap();
    for k in ["wind_q", "wind_cd", "wind_dir", "seis"] {
        j["settings"].as_object_mut().unwrap().remove(k);
    }
    for c in j["cases"].as_array_mut().unwrap() {
        if let Some(r) = c["recipe"].as_object_mut() {
            r.remove("wind");
            r.remove("seis");
        }
    }
    let (back, _) = crate::model::from_json(&j.to_string()).unwrap();
    assert_eq!(back.settings.wind_q, 0.0);
    assert_eq!(back.cases, m.cases);
}

#[test]
fn choosing_a_spring_from_the_table() {
    use crate::model::SpringSize;
    let t = vec![
        SpringSize { name: "stiff".into(), k: 1e6, min: 5e3, max: 15e3 },
        SpringSize { name: "soft".into(), k: 1e5, min: 5e3, max: 15e3 },
    ];
    // 10 kN going up 5 mm: the stiff spring's variation is 50 %, the soft one's 5 %: C = 10.5 kN.
    let (i, cold) = crate::solve::choose_spring(&t, 10e3, &[0.005], 0.25).unwrap();
    assert_eq!(t[i].name, "soft");
    assert!(close(cold, 10.5e3, 1e-12));
    // Going down 5 mm the cold load is less than the hot: 9.5 kN.
    assert!(close(crate::solve::choose_spring(&t, 10e3, &[-0.005], 0.25).unwrap().1, 9.5e3, 1e-12));
    // Out of every range, or no weight: none.
    assert!(crate::solve::choose_spring(&t, 20e3, &[0.0], 0.25).is_none());
    assert!(crate::solve::choose_spring(&t, 0.0, &[0.0], 0.25).is_none());
    // Every operating case must fit (0.7.11): 10 kN with 5 mm up in case 1 and 60 mm down in case
    // 2 is too much variation for the soft spring (60 %) as for the stiff; with 20 mm down in case 2
    // the soft one fits, its load in case 2 C − k Δ₂ = 10.5 + 2 = 12.5 kN within its range.
    assert!(crate::solve::choose_spring(&t, 10e3, &[0.005, -0.06], 0.25).is_none());
    let (i, cold) = crate::solve::choose_spring(&t, 10e3, &[0.005, -0.02], 0.25).unwrap();
    assert!(t[i].name == "soft" && close(cold - t[i].k * -0.02, 12.5e3, 1e-12));
    // A case's load outside the range rules a size out though its variation is small.
    let narrow = vec![SpringSize { name: "narrow".into(), k: 1e5, min: 9e3, max: 11e3 }];
    assert!(crate::solve::choose_spring(&narrow, 10e3, &[0.005, -0.02], 0.25).is_none());
}

#[test]
fn a_hanger_that_no_spring_fits_becomes_a_constant_support() {
    // 3 m cantilever with a hanger at its tip carrying 2 MN: beyond the table, so a constant-force
    // support of the hot load, with a warning; in operation it carries exactly that load.
    let mut d = table("big hanger", &[(10, 20, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Hanger { k: 0.0, cold: 0.0 });
    load(&mut d, 20, [0.0, -2e6, 0.0]);
    let r = analyze(&d.m).unwrap();
    assert_eq!(r.hangers[0].size, "constant");
    assert!(r.warnings.iter().any(|w| w.contains("No spring in the table fits")), "{:?}", r.warnings);
    assert!(close(react(&r, "OPE1", 20)[1], 2e6, 1e-9));
}

#[test]
fn files_without_a_spring_table_get_the_generic_one() {
    let m = crate::examples::get("lbend").unwrap();
    let mut j: serde_json::Value = serde_json::from_str(&crate::model::to_json(&m)).unwrap();
    j["settings"].as_object_mut().unwrap().remove("springs");
    j["settings"].as_object_mut().unwrap().remove("variability");
    let (back, _) = crate::model::from_json(&j.to_string()).unwrap();
    assert_eq!(back.settings.springs.len(), 60);
    assert_eq!(back.settings.variability, 0.25);
}

#[test]
fn two_one_way_rests_at_a_node_share_the_load() {
    // Found by the 0.2.0 review: two touching one-way rests on one node each reported the whole
    // load (the balance was out by half). They share it, with a warning, as linear supports do.
    let mut d = table("two rests", &[(10, 20, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup_with(&mut d, 20, SupKind::Rest, true, 0.0);
    sup_with(&mut d, 20, SupKind::Rest, true, 0.0);
    load(&mut d, 20, [0.0, -10e3, 0.0]);
    let r = analyze(&d.m).unwrap();
    let each: Vec<f64> = case(&r, "OPE1").reactions.iter().filter(|x| x.node == 20).map(|x| x.f[1]).collect();
    assert_eq!(each.len(), 2);
    assert!(each.iter().all(|f| close(*f, 5e3, 1e-9)), "{each:?}");
    assert!(case(&r, "OPE1").imbalance < 1e-9);
    assert!(r.warnings.iter().any(|w| w.contains("node 20")), "{:?}", r.warnings);
}

#[test]
fn a_bend_too_tight_for_its_pipe_is_refused() {
    // Found by the 0.2.0 review: a custom radius of D/2 or less gave a negative bend factor and a
    // passing wall check. Such a bend is refused.
    let mut d = table("tight", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 0.0, 3.0, 0.0)]);
    let mut e = d.m.elements[0].clone();
    e.comp = Comp::Bend { bend: crate::model::BendKind::Custom, r: 0.06 };
    assert!(d.apply(Op::Set { item: Item::Element(e) }).is_err());
    // And the factor itself never gives a thinner wall than straight pipe needs.
    let (i, _) = crate::code::bend_factor(0.06, 0.168);
    assert!(!(i.is_finite() && i > 0.0) || i >= 1.0);
}

#[test]
fn a_hanger_on_a_moving_attachment_carries_its_hot_load() {
    // Found by the 0.2.0 review: a hanger whose attachment moves 10 mm up in case 1 was sized on
    // the pipe's absolute travel, so in operation it did not carry H.
    let mut d = table("moving hanger", &[(10, 20, 6.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    d.apply(Op::Add { item: Item::Support(Support { node: 20, kind: SupKind::Hanger { k: 0.0, cold: 0.0 }, disp: crate::model::nine(&[[0.0, 0.01, 0.0, 0.0, 0.0, 0.0]], [0.0; 6]), ..Default::default() }), after: None }).unwrap();
    load(&mut d, 20, [0.0, -5e3, 0.0]);
    let r = analyze(&d.m).unwrap();
    let h = &r.hangers[0];
    assert!(h.k > 0.0, "{h:?}");
    assert!(close(react(&r, "OPE1", 20)[1], h.hot, 1e-9), "{} {}", react(&r, "OPE1", 20)[1], h.hot);
    assert!(close(h.cold, h.hot + h.k * h.travel, 1e-12));
}

#[test]
fn a_free_model_says_where_it_is_free() {
    // A pipe along X anchored at 10 only along Y and Z by restraints: nothing holds it along X, and
    // it can turn. The message names a node and a direction to go to.
    let mut d = table("free", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
    sup(&mut d, 10, SupKind::Restraint { dir: [0.0, 1.0, 0.0] });
    sup(&mut d, 30, SupKind::Restraint { dir: [0.0, 1.0, 0.0] });
    sup(&mut d, 10, SupKind::Restraint { dir: [0.0, 0.0, 1.0] });
    sup(&mut d, 30, SupKind::Restraint { dir: [0.0, 0.0, 1.0] });
    let e = analyze(&d.m).unwrap_err();
    assert!(e.contains("without resistance at node ") && (e.contains("along X") || e.contains("turning about X")), "{e}");
    // With a line stop along X, it is the twist about the pipe that is free.
    sup(&mut d, 20, SupKind::Linestop);
    let e = analyze(&d.m).unwrap_err();
    assert!(e.contains("turning about X"), "{e}");
}

#[test]
fn friction_on_a_long_rack_settles_to_coulomb_s_law() {
    // 30 bays of rack (over 64 supports with friction, so the fast flexibility estimate is used):
    // every sliding support pushes exactly μ N against its movement, every sticking one stays within
    // μ N, and every case balances.
    let m = crate::examples::big(30);
    let r = analyze(&m).unwrap();
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    for c in r.cases.iter().filter(|c| !c.friction.is_empty()) {
        assert!(c.imbalance < 1e-9, "{} {:e}", c.name, c.imbalance);
        for f in &c.friction {
            let size = crate::mat::norm(f.force);
            match f.state {
                "sliding" => {
                    assert!(close(size, f.mu * f.normal, 1e-6), "{} {f:?}", c.name);
                    let pt = r.geom.node_point[&f.node];
                    let u = c.disp[pt];
                    let across = [u[0], 0.0, u[2]];
                    if crate::mat::norm(across) > 1e-9 {
                        assert!(crate::mat::dot(crate::mat::unit(f.force), crate::mat::unit(across)) < -1.0 + 1e-6, "{} {f:?} {u:?}", c.name);
                    }
                }
                "sticking" => assert!(size <= f.mu * f.normal * (1.0 + 1e-9) + 1e-9, "{} {f:?}", c.name),
                _ => {}
            }
        }
    }
}

#[test]
fn a_relief_valve_pushes_back_against_its_discharge() {
    // 2 m along X from an anchor, discharging along +Z (given) at the end: the thrust pushes the pipe
    // along −Z, so the anchor carries +Z and a moment about Y of F × 2 m. Only the cases with relief
    // carry it; it is an occasional range OCC RV.
    let mut d = table("rv", &[(10, 20, 2.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    let rv = crate::relief::Relief { node: 20, flow: 10.0, dir: [0.0, 0.0, 3.0], ..Default::default() };
    d.apply(Op::SetReliefs { list: vec![rv] }).unwrap();
    let names: Vec<&str> = d.m.cases.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"OPE1+RV") && names.contains(&"OCC RV"), "{names:?}");
    let r = analyze(&d.m).unwrap();
    let f = r.reliefs[0].thrust;
    assert!(f > 0.0 && r.reliefs[0].choked);
    assert!(close(r.reliefs[0].force[2], -f, 1e-12));
    let a = react(&r, "OPE1+RV", 10);
    assert!(close(a[2], f, 1e-9), "{a:?}");
    assert!(close(a[4].abs(), 2.0 * f, 1e-9), "{a:?}");
    assert!(react(&r, "OPE1", 10)[2].abs() < 1e-6 * f);
    assert!(close(react(&r, "OCC RV", 10)[2], f, 1e-9));
    assert!(r.cases.iter().all(|c| c.imbalance < 1e-9), "balance");
    // The default direction at the open end is along the pipe, out of it: the thrust is along −X.
    let rv = crate::relief::Relief { node: 20, flow: 10.0, ..Default::default() };
    d.apply(Op::SetReliefs { list: vec![rv] }).unwrap();
    let r = analyze(&d.m).unwrap();
    assert!(close(r.reliefs[0].force[0], -r.reliefs[0].thrust, 1e-12));
    assert!(close(react(&r, "OCC RV", 10)[0], r.reliefs[0].thrust, 1e-9));
}

#[test]
fn a_relief_valve_away_from_an_open_end_needs_a_direction_and_goes_with_its_node() {
    let mut d = table("rv", &[(10, 20, 2.0, 0.0, 0.0), (20, 30, 2.0, 0.0, 0.0)]);
    sup(&mut d, 10, SupKind::Anchor);
    let rv = crate::relief::Relief { node: 20, ..Default::default() };
    d.apply(Op::SetReliefs { list: vec![rv] }).unwrap();
    let e = analyze(&d.m).unwrap_err();
    assert!(e.contains("not an open end"), "{e}");
    // Damaged values are refused by the model check.
    let mut bad = d.m.clone();
    bad.reliefs[0].k = 0.5;
    assert!(bad.check().is_err());
    // A file with a damaged relief valve loads without it.
    let mut v: serde_json::Value = serde_json::from_str(&crate::model::to_json(&d.m)).unwrap();
    v["reliefs"][0]["flow"] = serde_json::json!(-1.0);
    let (m, warn) = crate::model::from_json(&v.to_string()).unwrap();
    assert!(m.reliefs.is_empty() && warn.iter().any(|w| w.contains("The relief valve PSV at node 20 was left out")), "{warn:?}");
    // Removing the node's elements removes the relief valve, and its cases.
    let last = d.m.elements.iter().find(|e| e.to == 30).unwrap().id;
    d.apply(Op::Delete { ids: vec![last] }).unwrap();
    let mid = d.m.elements[0].id;
    d.apply(Op::Delete { ids: vec![mid] }).unwrap();
    assert!(d.m.reliefs.is_empty());
    assert!(!d.m.cases.iter().any(|c| c.name.contains("RV")));
}

#[test]
fn a_flexible_nozzle_holds_along_its_own_axes_and_passes_on_its_growth() {
    // 3 m along X from a nozzle whose axis is skewed in the X–Z plane, with only an axial stiffness;
    // 10 kN pulling along the nozzle axis at the end: the pipe stretches by P L / EA along X's
    // share, and the nozzle by P / ka. The anchor's growth of 2 mm along Y in case 1 still arrives.
    let mut d = table("flex", &[(10, 20, 3.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    let a = [1.0, 0.0, 0.0];
    let ka = 2e7;
    d.apply(Op::Add { item: Item::Nozzle(Nozzle { node: 10, name: "N".into(), axis: a, stiff: [ka, 0.0, 0.0, 0.0, 0.0], ..Default::default() }), after: None }).unwrap();
    load(&mut d, 20, [10e3, 0.0, 0.0]);
    let r = analyze(&d.m).unwrap();
    let (e, _, ar, _) = props(&d);
    assert!(close(at(&r, "OPE1", 10)[0], 10e3 / ka, 1e-6), "{:?}", at(&r, "OPE1", 10));
    assert!(close(at(&r, "OPE1", 20)[0], 10e3 / ka + 10e3 * 3.0 / (e * ar), 1e-6));
    assert!(close(react(&r, "OPE1", 10)[0], -10e3, 1e-9));
    // A skewed axis: the same pull along it, with the rigid directions held exactly.
    let mut z = d.m.nozzles[0].clone();
    z.axis = [1.0, 0.0, 1.0];
    d.apply(Op::Set { item: Item::Nozzle(z.clone()) }).unwrap();
    let r = analyze(&d.m).unwrap();
    let u = at(&r, "OPE1", 10);
    let along = (u[0] + u[2]) / 2f64.sqrt();
    let across = (u[0] - u[2]) / 2f64.sqrt();
    assert!(close(along, 10e3 / 2f64.sqrt() / ka, 1e-3), "{u:?}");
    // Rigid skewed directions are springs of 1e12 N/m: a few nanometres give.
    assert!(across.abs() < 1e-7 && u[1].abs() < 1e-9, "{u:?}");
    // Growth of the equipment, given on the anchor, moves the nozzle through the flexible wall.
    let mut s = d.m.supports[0].clone();
    s.disp[0] = [0.0, 0.002, 0.0, 0.0, 0.0, 0.0];
    d.apply(Op::Set { item: Item::Support(s) }).unwrap();
    let r = analyze(&d.m).unwrap();
    assert!(close(at(&r, "OPE1", 10)[1], 0.002, 1e-9));
    // On a head (the axis along the vessel's): still solves, with all six directions held.
    z.axis = [0.0, 1.0, 0.0];
    z.stiff = [ka, ka, 1e6, 1e6, 1e6];
    d.apply(Op::Set { item: Item::Nozzle(z) }).unwrap();
    assert!(analyze(&d.m).is_ok());
    // Negative stiffness is refused.
    let mut bad = d.m.clone();
    bad.nozzles[0].stiff[1] = -1.0;
    assert!(bad.check().is_err());
}

#[test]
fn an_expansion_joint_tied_or_not_and_its_checks() {
    // 4 m of pipe, a 0.3 m joint, 4 m of pipe between anchors at 10 bar and 150 °C.
    let mk = |tied: bool, lateral: f64| {
        let mut d = table("ej", &[(10, 20, 4.0, 0.0, 0.0), (20, 21, 0.3, 0.0, 0.0), (21, 30, 4.0, 0.0, 0.0)]);
        no_g(&mut d);
        let mut c = d.m.conds[0].clone();
        c.p[0] = 1e6;
        c.t[0] = K0 + 150.0;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        let b = crate::model::Bellows { tied, lateral, ..Default::default() };
        comp(&mut d, 21, Comp::Bellows(b));
        sup(&mut d, 10, SupKind::Anchor);
        sup(&mut d, 30, SupKind::Anchor);
        (analyze(&d.m).unwrap(), d)
    };
    let (r, d) = mk(false, 1e6);
    let od = d.m.pipes[0].od;
    let pa = 1e6 * std::f64::consts::PI / 4.0 * od * od;
    // Untied: the anchors carry nearly the whole pressure thrust in SUS, and the joint takes the
    // thermal growth with only its spring force: far less than the pipe would push alone.
    assert!(close(-react(&r, "SUS", 30)[0], pa, 0.01), "{:?}", react(&r, "SUS", 30));
    let growth = react(&r, "EXP1", 30)[0].abs();
    assert!(growth < 2e5 * 0.02, "the joint's spring force only: {growth}");
    // No code stress on the joint itself; the pipe at its ends is checked.
    let joint = r.geom.segs.iter().position(|s| s.bellows.is_some()).unwrap();
    assert!(case(&r, "SUS").stresses.iter().all(|s| s.seg != joint));
    assert!(!case(&r, "SUS").stresses.is_empty());
    assert!(r.cases.iter().all(|c| c.imbalance < 1e-9));
    // Tied: no thrust on the anchors, and the joint no longer absorbs growth axially.
    let (r, _) = mk(true, 1e6);
    assert!(react(&r, "SUS", 30)[0].abs() < 1e-6 * pa, "{:?}", react(&r, "SUS", 30));
    assert!(react(&r, "EXP1", 30)[0].abs() > 1e5);
    // A lateral rate the angular rate cannot give is flagged.
    let (r, _) = mk(false, 1e9);
    assert!(r.warnings.iter().any(|w| w.contains("lateral rate")), "{:?}", r.warnings);
    // Damaged data is refused.
    let mut m = d.m.clone();
    let e = m.elements.iter_mut().find(|e| e.to == 21).unwrap();
    e.comp = Comp::Bellows(crate::model::Bellows { axial: -1.0, ..Default::default() });
    assert!(m.check().is_err());
}

#[test]
fn seismic_both_ways_matters_with_one_way_rests() {
    // 6 m from an anchor, a one-way rest at the end; 1.5 g of vertical seismic: upwards it lifts the
    // pipe off the rest (the rest carries nothing), downwards the rest carries the extra load.
    let mut d = table("both", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
    sup(&mut d, 10, SupKind::Anchor);
    d.apply(Op::Add { item: Item::Support(Support { node: 30, kind: SupKind::Rest, one_way: true, ..Default::default() }), after: None }).unwrap();
    let mut s = d.m.settings.clone();
    s.seis = [0.0, 1.5, 0.0];
    s.occ_both = true;
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
    let names: Vec<&str> = d.m.cases.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"OPE1−SEIS") && names.contains(&"OCC −SEIS"), "{names:?}");
    let r = analyze(&d.m).unwrap();
    let up = react(&r, "OPE1+SEIS", 30)[1];
    let down = react(&r, "OPE1−SEIS", 30)[1];
    let still = react(&r, "OPE1", 30)[1];
    assert!(up.abs() < 1e-6 * still, "lifted off: {up}");
    assert!(down > 2.0 * still, "more load downwards: {down} vs {still}");
    assert!(r.cases.iter().all(|c| c.imbalance < 1e-9));
    // A profile out of order is refused; a damaged one in a file is dropped.
    let mut bad = d.m.clone();
    bad.settings.wind_profile = vec![[10.0, 500.0], [0.0, 400.0]];
    assert!(bad.check().is_err());
    let mut v: serde_json::Value = serde_json::from_str(&crate::model::to_json(&bad)).unwrap();
    v["settings"]["wind_profile"] = serde_json::json!([[10.0, 500.0], [0.0, 400.0]]);
    let (m, _) = crate::model::from_json(&v.to_string()).unwrap();
    assert!(m.settings.wind_profile.is_empty());
    // The profile: interpolated, held beyond its ends.
    let st = crate::model::Settings { wind_profile: vec![[0.0, 400.0], [10.0, 600.0], [20.0, 700.0]], ..Default::default() };
    assert!(close(st.wind_at(5.0), 500.0, 1e-12) && close(st.wind_at(15.0), 650.0, 1e-12));
    assert!(close(st.wind_at(-3.0), 400.0, 1e-12) && close(st.wind_at(99.0), 700.0, 1e-12));
}

#[test]
fn modes_are_orthogonal_and_their_masses_add_up() {
    // A 3 m cantilever in 15 elements: 30 modes take nearly all the mass that moves sideways, the
    // shapes are M-orthonormal, and Γ² is the effective mass.
    let rows: Vec<(u32, u32, f64, f64, f64)> = (0..15u32).map(|i| (10 * (i + 1), 10 * (i + 2), 0.2, 0.0, 0.0)).collect();
    let mut d = table("modes", &rows);
    let mut s = d.m.settings.clone();
    s.modes = 30;
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
    sup(&mut d, 10, SupKind::Anchor);
    let r = analyze(&d.m).unwrap();
    assert_eq!(r.modes.len(), 30);
    assert!(r.modes.windows(2).all(|w| w[1].freq >= w[0].freq * (1.0 - 1e-9)), "lowest first");
    let fy: f64 = r.modes.iter().map(|m| m.mass_frac[1]).sum();
    let fz: f64 = r.modes.iter().map(|m| m.mass_frac[2]).sum();
    assert!(fy > 0.9 && fy <= 1.0 + 1e-9 && fz > 0.9, "{fy} {fz}");
    // Bending modes come in equal pairs (Y and Z) for a round pipe.
    assert!(close(r.modes[0].freq, r.modes[1].freq, 1e-6));
    // M-orthogonality of the first two shapes from the masses at the free points.
    let mass_at = |p: usize| -> f64 { r.geom.segs.iter().filter(|s| s.a == p || s.b == p).map(|s| s.length / 2.0).sum::<f64>() };
    let dotm = |a: usize, b: usize| -> f64 { (0..r.geom.points.len()).map(|p| mass_at(p) * (0..3).map(|k| r.modes[a].shape[p][k] * r.modes[b].shape[p][k]).sum::<f64>()).sum() };
    assert!(dotm(0, 1).abs() < 1e-6 * dotm(0, 0).abs(), "{} {}", dotm(0, 1), dotm(0, 0));
}

#[test]
fn harmonic_response_is_static_at_zero_frequency_linear_and_finite_at_resonance() {
    // A 3 m cantilever in 15 elements, 1 kN sideways at its tip. At 0 Hz the response is the static
    // deflection whatever the modes; it scales with the force; at the first natural frequency it is
    // finite (the damping holds it) and about 1/(2ζ) of the static, as for one degree of freedom.
    let rows: Vec<(u32, u32, f64, f64, f64)> = (0..15u32).map(|i| (10 * (i + 1), 10 * (i + 2), 0.2, 0.0, 0.0)).collect();
    let tip_at = |freq: f64, f: f64, modes: u32| -> (f64, f64) {
        let mut d = table("harmonic", &rows);
        sup(&mut d, 10, SupKind::Anchor);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        s.modes = modes;
        s.damping = 0.05;
        s.harmonic = Some(crate::model::Harmonic { node: 160, f: [0.0, f, 0.0], m: [0.0; 3], freq });
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let r = analyze(&d.m).unwrap();
        let h = r.cases.iter().find(|c| c.name == "HARM").expect("HARM");
        (h.disp[r.geom.node_point[&160]][1], r.modes[0].freq)
    };
    let (s2, f1) = tip_at(0.0, 1000.0, 2);
    let (s10, _) = tip_at(0.0, 1000.0, 10);
    assert!(close(s2, s10, 1e-9), "static part exact with any number of modes: {s2} {s10}");
    let (d2, _) = tip_at(0.0, 2000.0, 2);
    assert!(close(d2, 2.0 * s2, 1e-9));
    let (res, _) = tip_at(f1, 1000.0, 6);
    assert!(res.is_finite() && res > 5.0 * s2 && res < 12.0 * s2, "at resonance {res} vs static {s2}");
}

#[test]
fn cold_spring_changes_the_reactions_but_not_the_stress_range() {
    // An L-bend between anchors, heated; half the X leg's growth taken out by a cold spring. The
    // hot reactions are those without it plus the installed ones (superposition, weight off), the
    // expansion stress range is the same, and SUS has no cold spring in it.
    let build = |cold: f64| {
        let mut d = table("cs", &[(10, 20, 4.0, 0.0, 0.0), (20, 30, 0.0, 3.0, 0.0)]);
        no_g(&mut d);
        let mut c = d.m.conds[0].clone();
        c.t[0] = K0 + 200.0;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        sup(&mut d, 10, SupKind::Anchor);
        sup(&mut d, 30, SupKind::Anchor);
        let mut e = d.m.elements[0].clone();
        e.cold = cold;
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        analyze(&d.m).unwrap()
    };
    let (a, b) = (build(0.0), build(0.0045));
    let case = |r: &Results, n: &str| r.cases.iter().find(|c| c.name == n).unwrap_or_else(|| panic!("no case {n}")).clone();
    assert!(a.cases.iter().all(|c| c.name != "COLD") && b.cases.iter().any(|c| c.name == "COLD"));
    let r = |r: &Results, n: &str| case(r, n).reactions.iter().find(|x| x.node == 30).unwrap().f;
    let (ra, rb, rc) = (r(&a, "OPE1"), r(&b, "OPE1"), r(&b, "COLD"));
    for k in 0..6 {
        assert!((rb[k] - (ra[k] + rc[k])).abs() <= 1e-6 * ra[k].abs().max(1.0), "{k}: {} vs {} + {}", rb[k], ra[k], rc[k]);
    }
    assert!(rb[0].abs() < 0.8 * ra[0].abs(), "the cold spring lowers the hot X load");
    let worst = |r: &Results, n: &str| case(r, n).stresses.iter().map(|s| s.stress).fold(0.0, f64::max);
    assert!(close(worst(&a, "EXP1"), worst(&b, "EXP1"), 1e-9), "{} {}", worst(&a, "EXP1"), worst(&b, "EXP1"));
    assert!(close(worst(&a, "SUS"), worst(&b, "SUS"), 1e-9));
}

#[test]
fn a_cold_spring_next_to_a_bend_pulls_in_its_whole_length() {
    // 0.7.19: the pipe after a bend is shorter than node to node; the cold spring was spread over the
    // whole length, so it pulled in short by the part the bend takes. A cantilever from an anchor:
    // the cold spring moves the free end by all of it, along the pipe, with no stress.
    let mut d = table("cs bend", &[(10, 20, 4.0, 0.0, 0.0), (20, 30, 0.0, 3.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    let mut b = d.m.elements[0].clone();
    b.comp = Comp::Bend { bend: crate::model::BendKind::Long, r: 0.0 };
    d.apply(Op::Set { item: Item::Element(b) }).unwrap();
    let mut e = d.m.elements[1].clone();
    e.cold = 0.003;
    d.apply(Op::Set { item: Item::Element(e) }).unwrap();
    let r = analyze(&d.m).unwrap();
    let cold = r.cases.iter().find(|c| c.name == "COLD").expect("COLD");
    let tip = cold.disp[r.geom.node_point[&30]];
    assert!((tip[1] + 0.003).abs() < 1e-9 && tip[0].abs() < 1e-9, "{tip:?}");
}

#[test]
fn inserting_a_node_keeps_a_cold_spring_the_same() {
    // A straight pipe between anchors made 3 mm short: splitting it shares the cut in proportion
    // (the 0.6.0 review found both parts kept all of it), so the installed force is unchanged.
    let mut d = table("cs split", &[(10, 20, 6.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Anchor);
    let mut e = d.m.elements[0].clone();
    e.cold = 0.003;
    d.apply(Op::Set { item: Item::Element(e.clone()) }).unwrap();
    let force = |d: &Doc| analyze(&d.m).unwrap().cases.iter().find(|c| c.name == "COLD").unwrap().reactions.iter().find(|r| r.node == 10).unwrap().f[0];
    let before = force(&d);
    d.apply(Op::Split { id: e.id, at: 0.4 }).unwrap();
    let total: f64 = d.m.elements.iter().map(|e| e.cold).sum();
    assert!((total - 0.003).abs() < 1e-15, "{total}");
    assert!(close(force(&d), before, 1e-9), "{} {}", force(&d), before);
}

#[test]
fn an_expansion_loop_on_a_cold_sprung_pipe_keeps_it_on_a_straight() {
    let mut d = table("cs loop", &[(10, 20, 20.0, 0.0, 0.0)]);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Anchor);
    let mut e = d.m.elements[0].clone();
    e.cold = 0.004;
    d.apply(Op::Set { item: Item::Element(e.clone()) }).unwrap();
    d.apply(Op::Loop { id: e.id, width: 4.0, height: 3.0, up: false }).unwrap();
    assert!(d.m.check().is_ok(), "{:?}", d.m.check());
    let with: Vec<&crate::model::Element> = d.m.elements.iter().filter(|e| e.cold > 0.0).collect();
    assert_eq!(with.len(), 1);
    assert!(matches!(with[0].comp, Comp::Pipe) && (with[0].cold - 0.004).abs() < 1e-15);
}

#[test]
fn pasted_rows_arrive_as_one_batch_of_elements() {
    // Paste from Excel (0.6.3) sends one Batch of Adds, each with id 0, chained node to node.
    let mut d = table("paste", &[(10, 20, 6.0, 0.0, 0.0)]);
    let e = d.m.elements[0].clone();
    let add = |from: u32, to: u32, dx: f64, dz: f64| Op::Add { item: Item::Element(crate::model::Element { id: 0, from, to, d: [dx, 0.0, dz], ..e.clone() }), after: None };
    d.apply(Op::Batch(vec![add(20, 30, 6.0, 0.0), add(30, 40, 0.0, -3.0)])).unwrap();
    assert_eq!(d.m.elements.len(), 3);
    let ids: std::collections::HashSet<u32> = d.m.elements.iter().map(|x| x.id).collect();
    assert_eq!(ids.len(), 3, "each pasted element gets its own id");
    assert!(d.m.check().is_ok());
}

#[test]
fn a_geometry_error_with_hangers_is_not_called_a_hanger_error() {
    // 0.7.21: with a spring hanger in the model, a bend that does not fit was reported as "Sizing
    // the spring hangers: …".
    let mut d = table("h", &[(10, 20, 0.1, 0.0, 0.0), (20, 30, 0.0, 0.0, 3.0)]);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 30, SupKind::Hanger { k: 0.0, cold: 0.0 });
    let mut e = d.m.elements[0].clone();
    e.comp = Comp::Bend { bend: crate::model::BendKind::Long, r: 0.0 };
    d.apply(Op::Set { item: Item::Element(e) }).unwrap();
    let err = analyze(&d.m).unwrap_err();
    assert!(err.contains("bends need") && !err.contains("hangers"), "{err}");
}

#[test]
fn a_span_s_own_peak_is_checked_inside_one_element() {
    // 0.7.25: stresses were found at element ends only, so a simply supported span of one element
    // under a uniform load showed 0 at its pinned ends and nothing at mid-span. 15 m of 6" Sch 40
    // (no corrosion, no weight), 1000 N/m: M = w L² / 8 = 28 125 N·m at mid-span, σ = M / Z.
    let span = |n: usize| {
        let rows: Vec<(u32, u32, f64, f64, f64)> = (0..n).map(|k| (10 * (k as u32 + 1), 10 * (k as u32 + 2), 15.0 / n as f64, 0.0, 0.0)).collect();
        let mut d = table("span", &rows);
        no_g(&mut d);
        let last = 10 * (n as u32 + 1);
        for dir in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            sup(&mut d, 10, SupKind::Restraint { dir });
        }
        for dir in [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
            sup(&mut d, last, SupKind::Restraint { dir });
        }
        sup(&mut d, 10, SupKind::Rotspring { dir: [1.0, 0.0, 0.0], k: 1e6 });
        let mut p = d.m.pipes[0].clone();
        p.corrosion = 0.0;
        d.apply(Op::Set { item: Item::Pipe(p) }).unwrap();
        for e in d.m.elements.clone() {
            d.apply(Op::Set { item: Item::Element(crate::model::Element { extra: 1000.0, ..e }) }).unwrap();
        }
        let r = analyze(&d.m).unwrap();
        let sus = case(&r, "SUS");
        let top = sus.stresses.iter().cloned().max_by(|a, b| a.stress.total_cmp(&b.stress)).unwrap();
        (top, d.m.pipes[0].clone())
    };
    let (one, pipe) = span(1);
    let z = crate::code::z(pipe.od, pipe.wall);
    let want = 1000.0 * 15.0f64.powi(2) / 8.0 / z;
    assert!(close(one.stress, want, 1e-6), "one element: {} vs {want}", one.stress);
    // Reported inside the element, at mid-span.
    assert_eq!(one.end, 2);
    assert!(close(one.at, 7.5, 1e-12), "{}", one.at);
    // The same with the span cut in ten (the peak then falls on a node).
    let (ten, _) = span(10);
    assert!(close(ten.stress, want, 1e-6), "ten elements: {} vs {want}", ten.stress);
}

#[test]
fn every_pair_of_operating_cases_and_the_hottest_allowable() {
    // 0.7.25: with four operating cases only the hottest and the coldest range was made; an anchor
    // that moves 0, +20, −20 and 0 mm in cases 1–4 (temperatures rising) has its largest range
    // between cases 2 and 3.
    let mut d = table("pairs", &[(10, 20, 4.0, 0.0, 0.0), (20, 30, 0.0, 0.0, 3.0)]);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 30, SupKind::Anchor);
    let mut c = d.m.conds[0].clone();
    for (i, t) in [60.0, 80.0, 100.0, 120.0].iter().enumerate() {
        c.t[i] = K0 + t;
    }
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    let mut a = d.m.supports.iter().find(|s| s.node == 30).unwrap().clone();
    a.disp[1][0] = 0.020;
    a.disp[2][0] = -0.020;
    d.apply(Op::Set { item: Item::Support(a) }).unwrap();
    let r = analyze(&d.m).unwrap();
    let worst = |n: &str| case(&r, n).stresses.iter().map(|s| s.stress).fold(0.0, f64::max);
    let pairs: Vec<&str> = r.cases.iter().filter(|c| c.name.contains('–')).map(|c| c.name.as_str()).collect();
    assert_eq!(pairs.len(), 6, "{pairs:?}");
    let all_exp = r.cases.iter().filter(|c| c.kind == crate::model::CaseKind::Exp).map(|c| worst(&c.name)).fold(0.0, f64::max);
    assert!(close(worst("EXP2–3"), all_exp, 1e-12) && worst("EXP2–3") > 1.5 * worst("EXP1–4"), "{} {} {}", worst("EXP2–3"), worst("EXP1–4"), all_exp);

    // At one pressure, the sustained check takes Sh at the hottest operating case, whichever is case 1.
    let sus_allow = |t1: f64, t2: f64| {
        let mut m = crate::examples::get("zbend").unwrap();
        m.conds[0].t = crate::model::nine(&[K0 + t1, K0 + t2], K0 + 21.0);
        m.conds[0].p = crate::model::nine(&[10e5, 10e5], 0.0);
        crate::cases::rebuild(&mut m);
        let r = analyze(&m).unwrap();
        (case(&r, "SUS").stresses[0].allow, crate::library::interp(&m.materials[0].allow, K0 + 350.0))
    };
    let (a, want) = sus_allow(100.0, 350.0);
    let (b, _) = sus_allow(350.0, 100.0);
    assert!(close(a, want, 1e-12) && close(b, want, 1e-12), "{a} {b} {want}");
}

#[test]
fn pressure_growth_follows_the_case_s_pressure() {
    // 0.7.25: pressure elongation was added to the thermal strain of the same case number, so a
    // custom case with T1 and P2 took P1's growth and a pressure-only case none. 10 m of 6" Sch 40
    // between anchors, P1 = 10 MPa, P2 = 0, no weight, room temperature: the blocked force is
    // E A ε_p. A sustained case never takes it (primary stress only).
    let mut d = table("pressure", &[(10, 20, 10.0, 0.0, 0.0)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 20, SupKind::Anchor);
    let mut s = d.m.settings.clone();
    s.pressure_elongation = true;
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
    let mut c = d.m.conds[0].clone();
    c.t = crate::model::nine(&[K0 + 21.0, K0 + 21.0], K0 + 21.0);
    c.p = crate::model::nine(&[10e6, 0.0], 0.0);
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    let mut cases = d.m.cases.clone();
    let sum = |name: &str, t: u8, p: u8| crate::model::LoadCase { id: 0, name: name.into(), kind: crate::model::CaseKind::Ope, recipe: crate::model::Recipe::Sum { w: false, fill: crate::model::Contents::Operating, pats: vec![], t, d: 0, p, wind: false, seis: false, relief: false, neg: false, cs: false }, states: 0 };
    cases.extend([sum("P1 only", 0, 1), sum("T1 P2", 1, 2), sum("T2 P1", 2, 1)]);
    d.apply(Op::SetCases { cases }).unwrap();
    let r = analyze(&d.m).unwrap();
    let (pipe, mat) = (&d.m.pipes[0], &d.m.materials[0]);
    let e = crate::library::interp(&mat.e, d.m.settings.ambient);
    let a = std::f64::consts::PI / 4.0 * (pipe.od.powi(2) - (pipe.od - 2.0 * pipe.wall).powi(2));
    let want = e * a * crate::code::pressure_strain(10e6, pipe.od, pipe.wall, e, mat.nu);
    let fx = |n: &str| case(&r, n).reactions.iter().find(|x| x.node == 10).unwrap().f[0].abs();
    assert!(close(fx("OPE1"), want, 1e-9), "{} {want}", fx("OPE1"));
    assert!(close(fx("P1 only"), want, 1e-9) && close(fx("T2 P1"), want, 1e-9), "{} {}", fx("P1 only"), fx("T2 P1"));
    assert!(fx("T1 P2") < 1e-6 * want, "{}", fx("T1 P2"));
    assert!(fx("SUS") < 1e-6 * want, "{}", fx("SUS"));
}

#[test]
fn two_supports_asking_for_different_movements_are_refused() {
    // 0.7.25: two restraints along Y at one node, imposing +5 and −5 mm in case 1: the last in the
    // table won, and both reported the same load. Now refused, in either order; the same movement
    // twice is still fine.
    for order in [[0.005, -0.005], [-0.005, 0.005]] {
        let mut d = table("two", &[(10, 20, 3.0, 0.0, 0.0)]);
        sup(&mut d, 10, SupKind::Anchor);
        for v in order {
            let mut s = Support { node: 20, kind: SupKind::Restraint { dir: [0.0, 1.0, 0.0] }, ..Default::default() };
            s.disp[0][1] = v;
            d.apply(Op::Add { item: Item::Support(s), after: None }).unwrap();
        }
        let e = analyze(&d.m).unwrap_err();
        assert!(e.contains("Two supports at node 20") && e.contains("different imposed movements"), "{e}");
    }
    let mut d = table("same", &[(10, 20, 3.0, 0.0, 0.0)]);
    sup(&mut d, 10, SupKind::Anchor);
    for _ in 0..2 {
        let mut s = Support { node: 20, kind: SupKind::Restraint { dir: [0.0, 1.0, 0.0] }, ..Default::default() };
        s.disp[0][1] = 0.005;
        d.apply(Op::Add { item: Item::Support(s), after: None }).unwrap();
    }
    assert!(analyze(&d.m).is_ok());
}

#[test]
fn a_combination_s_pressure_takes_its_factors_and_a_lost_part_is_said() {
    // 0.7.25: a combination took the highest pressure of its cases whatever the factors, so
    // 0.5 × SUS was checked with the whole pressure. Weight off, so its stress is the pressure's.
    let mut m = crate::examples::get("zbend").unwrap();
    m.settings.g = 0.0;
    m.conds[0].p[0] = 20e5;
    crate::cases::rebuild(&mut m);
    let sus = m.cases.iter().find(|c| c.name == "SUS").unwrap().id;
    let mut d = Doc::new(m);
    let mut cases = d.m.cases.clone();
    for (name, f) in [("HALF", 0.5), ("WHOLE", 1.0)] {
        cases.push(crate::model::LoadCase { id: 0, name: name.into(), kind: crate::model::CaseKind::Sus, recipe: crate::model::Recipe::Combo { rule: crate::model::ComboRule::Algebraic, parts: vec![crate::model::ComboPart { case: sus, factor: f }] }, states: 0 });
    }
    d.apply(Op::SetCases { cases }).unwrap();
    let r = analyze(&d.m).unwrap();
    let s = |n: &str| case(&r, n).stresses[0].stress;
    assert!(close(s("WHOLE"), s("SUS"), 1e-12) && close(s("HALF"), 0.5 * s("SUS"), 1e-12), "{} {} {}", s("HALF"), s("WHOLE"), s("SUS"));

    // A combination of SUS and OCC WIN loses OCC WIN when the wind is taken off: it keeps SUS, and
    // the edit says so.
    let mut d = Doc::new(crate::examples::get("steam").unwrap());
    let (sus, win) = (d.m.cases.iter().find(|c| c.name == "SUS").unwrap().id, d.m.cases.iter().find(|c| c.name == "OCC WIN").unwrap().id);
    let mut cases = d.m.cases.clone();
    cases.push(crate::model::LoadCase { id: 0, name: "SUS+WIN mine".into(), kind: crate::model::CaseKind::Occ, recipe: crate::model::Recipe::Combo { rule: crate::model::ComboRule::Scalar, parts: vec![crate::model::ComboPart { case: sus, factor: 1.0 }, crate::model::ComboPart { case: win, factor: 1.0 }] }, states: 0 });
    d.apply(Op::SetCases { cases }).unwrap();
    let mut st = d.m.settings.clone();
    st.wind_q = 0.0;
    st.wind_profile.clear();
    d.apply(Op::SetSettings { s: st, units: d.m.units.clone() }).unwrap();
    assert!(d.notes.iter().any(|n| n.contains("SUS+WIN mine") && n.contains("OCC WIN")), "{:?}", d.notes);
    let kept = d.m.cases.iter().find(|c| c.name == "SUS+WIN mine").unwrap();
    assert!(matches!(&kept.recipe, crate::model::Recipe::Combo { parts, .. } if parts.len() == 1));
}

#[test]
fn harmonic_forces_are_taken_in_the_pipe_s_own_axes() {
    // 0.7.26: a harmonic case's amplitudes were taken component by component in global axes and
    // then turned into the pipe's axes: for a pipe at 45° pushed along itself (+707 N in X, −707 N
    // in Z) the axial force came out 0. Slowly (0.001 Hz), its amplitude is the force, 1000 N.
    let k = std::f64::consts::FRAC_1_SQRT_2;
    let mut d = table("skew", &[(10, 20, 3.0 * k, 0.0, -3.0 * k)]);
    no_g(&mut d);
    sup(&mut d, 10, SupKind::Anchor);
    let mut s = d.m.settings.clone();
    s.modes = 4;
    s.harmonic = Some(crate::model::Harmonic { node: 20, f: [1000.0 * k, 0.0, -1000.0 * k], m: [0.0; 3], freq: 0.001 });
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
    let r = analyze(&d.m).unwrap();
    let h = case(&r, "HARM");
    let axial = h.forces[0][0][0].abs();
    assert!(close(axial, 1000.0, 1e-3), "axial amplitude {axial}");
    // The anchor's load along the pipe is the same 1000 N in total.
    let f = h.reactions.iter().find(|x| x.node == 10).unwrap().f;
    assert!(close((f[0] * f[0] + f[2] * f[2]).sqrt(), 1000.0, 1e-3), "{f:?}");
}

#[test]
fn a_span_too_long_for_the_dynamics_is_named() {
    // 0.7.26: masses are lumped at the points, so a span with no point inside has no bending modes
    // of its own. 12 m of the steam example's 8" between anchors, with its spectrum (to 50 Hz, so
    // 33 Hz matters): its own lowest bending is ~3 Hz, so divide it into 4; once divided, no word.
    let steam = crate::examples::get("steam").unwrap();
    let build = |n: usize| {
        let rows: Vec<(u32, u32, f64, f64, f64)> = (0..n).map(|k| (10 * (k as u32 + 1), 10 * (k as u32 + 2), 12.0 / n as f64, 0.0, 0.0)).collect();
        let mut d = table("span", &rows);
        let p = steam.pipes[0].clone();
        d.apply(Op::Set { item: Item::Pipe(crate::model::Pipe { id: d.m.pipes[0].id, ..p }) }).unwrap();
        sup(&mut d, 10, SupKind::Anchor);
        sup(&mut d, 10 * (n as u32 + 1), SupKind::Anchor);
        let mut s = steam.settings.clone();
        s.wind_q = 0.0;
        s.wind_profile.clear();
        s.seis = [0.0; 3];
        s.harmonic = None;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        analyze(&d.m).unwrap()
    };
    // 0.7.30: the span is now divided for the dynamics by the analysis itself, so no warning, and
    // its first mode matches the span divided by hand into 16, which matches a beam fixed at both
    // ends, f = 22.373/(2π) √(EI/(m L⁴)) (m from the 16-piece model's moving mass, 15/16 of it).
    let one = build(1);
    assert!(!one.warnings.iter().any(|w| w.contains("Insert Node")), "{:?}", one.warnings);
    assert!(one.divided.len() == 1 && one.divided[0].1 >= 4, "{:?}", one.divided);
    let fine = build(16);
    assert!(fine.divided.is_empty());
    let sec = crate::elements::Section::new(steam.pipes[0].od, steam.pipes[0].wall);
    let e = crate::library::interp(&steam.materials[0].e, steam.settings.ambient);
    let ml = fine.mass[1] * 16.0 / 15.0 / 12.0;
    let exact = 22.373 / (2.0 * std::f64::consts::PI) * (e * sec.i / (ml * 12f64.powi(4))).sqrt();
    let (f1, f16) = (one.modes[0].freq, fine.modes[0].freq);
    assert!((f16 / exact - 1.0).abs() < 0.02, "16 pieces {f16} Hz against {exact} Hz");
    assert!((f1 / f16 - 1.0).abs() < 0.03, "divided by the analysis {f1} Hz against 16 pieces {f16} Hz");
}

#[test]
fn your_own_sif_and_flexibility_factor_replace_the_calculated_ones() {
    // 0.7.28: a bend's factors given by the user (from a test, with its source) are used in place
    // of the h-based ones: the stresses at the bend scale with the SIF, the flexibility changes the
    // forces, and the basis lists them with their source.
    let m0 = crate::examples::get("lbend").unwrap();
    let r0 = analyze(&m0).unwrap();
    let mut m = m0.clone();
    let bend = m.elements.iter().position(|e| matches!(e.comp, crate::model::Comp::Bend { .. })).unwrap();
    let calc = r0.sifs.iter().find(|s| s[0].h > 0.0 && s[0].k > 1.0).unwrap()[0];
    m.elements[bend].sif = Some(crate::model::SifOver { ii: 2.0 * calc.ii, io: 2.0 * calc.io, k: 0.0, source: "Test report T-1".into() });
    let r = analyze(&m).unwrap();
    let got = r.sifs.iter().find(|s| s[0].h > 0.0 && s[0].k > 1.0).unwrap()[0];
    assert!(close(got.ii, 2.0 * calc.ii, 1e-12) && close(got.io, 2.0 * calc.io, 1e-12) && close(got.k, calc.k, 1e-12), "{got:?} {calc:?}");
    // Same forces (k unchanged), so the bending part of the expansion stress at the bend doubles;
    // the axial and torsion parts do not, so the whole rises by a little less than twice.
    let top = |r: &crate::solve::Results| r.cases.iter().find(|c| c.name == "EXP1").unwrap().stresses.iter().filter(|s| s.ii > 1.0).map(|s| s.stress).fold(0.0, f64::max);
    assert!(top(&r) > 1.9 * top(&r0) && top(&r) <= 2.0 * top(&r0) * (1.0 + 1e-9), "{} {}", top(&r), top(&r0));
    assert!(r.basis.rows.iter().any(|x| x.topic == "Your own factors" && x.basis.contains("Test report T-1")), "{:?}", r.basis.rows);
    // A flexibility factor of 1: the bend is as stiff as straight pipe, so the reactions rise.
    m.elements[bend].sif = Some(crate::model::SifOver { k: 1.0, ..Default::default() });
    let r1 = analyze(&m).unwrap();
    let fx = |r: &crate::solve::Results| r.cases.iter().find(|c| c.name == "EXP1").unwrap().reactions.iter().map(|x| x.f[0].abs()).fold(0.0, f64::max);
    assert!(fx(&r1) > 1.05 * fx(&r0), "{} {}", fx(&r1), fx(&r0));
    assert!(r1.basis.notes.iter().any(|n| n.contains("no source given")));
    // Inserting a node in the bend's element: the factors stay with the bend, not the new point.
    let mut d = crate::doc::Doc::new(m.clone());
    let id = m.elements[bend].id;
    d.apply(Op::Split { id, at: 0.3 }).unwrap();
    let with: Vec<_> = d.m.elements.iter().filter(|e| e.sif.is_some()).collect();
    assert!(with.len() == 1 && matches!(with[0].comp, crate::model::Comp::Bend { .. }) && d.m.check().is_ok());
    // A flexibility factor on straight pipe, or a SIF under 1, is refused.
    let mut bad = m0.clone();
    let p = bad.elements.iter().position(|e| matches!(e.comp, crate::model::Comp::Pipe)).unwrap();
    bad.elements[p].sif = Some(crate::model::SifOver { k: 2.0, ..Default::default() });
    assert!(bad.check().unwrap_err().contains("for a bend"));
    bad.elements[p].sif = Some(crate::model::SifOver { ii: 0.5, ..Default::default() });
    assert!(bad.check().is_err());
}

#[test]
fn occasional_loads_with_every_operating_case_and_hot_modulus_support_loads() {
    // 0.7.29: with two operating cases (100 °C and 300 °C) and wind, the wind is checked with each,
    // each against k Sh at its own temperature (case 1 only before, so the hotter case 2 with its
    // lower Sh was never checked with the wind).
    let mut m = crate::examples::get("lbend").unwrap();
    m.conds[0].t = crate::model::nine(&[K0 + 100.0, K0 + 300.0], m.settings.ambient);
    m.settings.wind_q = 800.0;
    crate::cases::rebuild(&mut m);
    let r = analyze(&m).unwrap();
    let names: Vec<&str> = r.cases.iter().map(|c| c.name.as_str()).collect();
    assert!(["OPE1+WIN", "OCC WIN", "OPE2+WIN", "OCC2 WIN"].iter().all(|n| names.contains(n)), "{names:?}");
    let sh = |t: f64| crate::library::interp(&m.materials[0].allow, K0 + t);
    let allow = |n: &str| case(&r, n).stresses[0].allow;
    assert!(close(allow("OCC WIN"), 1.33 * sh(100.0), 1e-12) && close(allow("OCC2 WIN"), 1.33 * sh(300.0), 1e-12), "{} {}", allow("OCC WIN"), allow("OCC2 WIN"));
    // Hot modulus: with no weight the installed state carries nothing, so each operating support
    // load is the cold-modulus one times E(T)/E(21 °C).
    let mut m = crate::examples::get("lbend").unwrap();
    m.settings.g = 0.0;
    let r = analyze(&m).unwrap();
    let e = &m.materials[0].e;
    let ratio = crate::library::interp(e, m.conds[0].t[0]) / crate::library::interp(e, m.settings.ambient);
    let ope = case(&r, "OPE1");
    let h = r.hot.iter().find(|h| h.case == ope.id && h.node == 10).unwrap();
    let cold = ope.reactions.iter().find(|x| x.node == 10).unwrap().f;
    assert!(close(h.ratio, ratio, 1e-12) && ratio < 1.0);
    for k in 0..6 {
        assert!((h.f[k] - cold[k] * ratio).abs() <= 1e-9 * cold[k].abs().max(1.0), "{:?} {:?}", h.f, cold);
    }
}

#[test]
fn your_own_factors_stay_with_their_component() {
    // 0.8.0 review: a loop made in a pipe with a weld SIF at its To node gave that SIF to the four
    // new bends (in place of their higher calculated ones); a component changed to another kind
    // kept the factors given for the old one; a jacketed bend's factors went to the jacket too.
    use crate::model::{Comp, SifOver};
    let mut d = table("loop", &[(10, 20, 20.0, 0.0, 0.0)]);
    let mut e = d.m.elements[0].clone();
    e.sif = Some(SifOver { ii: 1.2, io: 1.2, k: 0.0, source: "weld".into() });
    d.apply(Op::Set { item: Item::Element(e.clone()) }).unwrap();
    d.apply(Op::Loop { id: e.id, width: 4.0, height: 3.0, up: false }).unwrap();
    let with: Vec<_> = d.m.elements.iter().filter(|x| x.sif.is_some()).collect();
    assert!(with.len() == 1 && matches!(with[0].comp, Comp::Pipe) && with[0].to == 20, "{:?}", d.m.elements.iter().map(|x| (x.from, x.to, x.sif.is_some())).collect::<Vec<_>>());
    // Made a bend: the weld's factors go.
    let mut p = with[0].clone();
    p.comp = Comp::Bend { bend: crate::model::BendKind::Long, r: 0.0 };
    let id = p.id;
    let _ = d.apply(Op::Set { item: Item::Element(p) });
    assert!(d.m.elements.iter().find(|x| x.id == id).is_none_or(|x| x.sif.is_none()));
    // A jacketed bend: k on the core only.
    let mut m = crate::examples::get("jacketed").unwrap();
    let b = m.elements.iter().position(|x| matches!(x.comp, Comp::Bend { .. }) && x.jacket != 0).unwrap();
    let r0 = analyze(&m).unwrap();
    m.elements[b].sif = Some(SifOver { k: 1.0, ..Default::default() });
    let r = analyze(&m).unwrap();
    let el = m.elements[b].id;
    let (mut core, mut jack) = (0, 0);
    for (i, s) in r.geom.segs.iter().enumerate() {
        if s.element == el && s.bend.is_some() {
            if s.jacket { jack += 1 } else { core += 1 }
            if s.jacket {
                assert!((r.sifs[i][0].k - r0.sifs[i][0].k).abs() < 1e-12 && r0.sifs[i][0].k > 1.0, "the jacket's bend kept its own k");
            } else {
                assert!((r.sifs[i][0].k - 1.0).abs() < 1e-12);
            }
        }
    }
    assert!(core > 0 && jack > 0, "{core} {jack}");
}

/// 6 m of 6" Sch 40 between two anchors with oil (800 kg/m³) inside and a 5 kN point load at
/// mid-span in load pattern 1, and three cases of your own: W + F1, F1 alone, and the sustained
/// case empty (0.8.3).
fn patterned() -> Doc {
    let mut d = table("patterns", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0)]);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 30, SupKind::Anchor);
    let mut p = d.m.pipes[0].clone();
    p.fluid_rho = 800.0;
    d.apply(Op::Set { item: Item::Pipe(p) }).unwrap();
    d.apply(Op::Add { item: Item::Load(Load { node: 20, f: [0.0, -5000.0, 0.0], pattern: 1, ..Default::default() }), after: None }).unwrap();
    use crate::model::{CaseKind, Contents, LoadCase, Recipe};
    let sum = |name: &str, kind: CaseKind, w: bool, fill: Contents, pats: Vec<u8>| LoadCase { id: 0, name: name.into(), kind, recipe: Recipe::Sum { w, fill, pats, t: 0, d: 0, p: 1, wind: false, seis: false, relief: false, neg: false, cs: false }, states: 0 };
    let mut cs = d.m.cases.clone();
    cs.push(sum("W+F1", CaseKind::Ope, true, Contents::Operating, vec![1]));
    cs.push(sum("F1", CaseKind::Ope, false, Contents::Operating, vec![1]));
    cs.push(sum("SUS EMPTY", CaseKind::Sus, true, Contents::Empty, vec![]));
    d.apply(Op::SetCases { cases: cs }).unwrap();
    d
}
fn fy(r: &Results, c: &str) -> f64 {
    react(r, c, 10)[1] + react(r, c, 30)[1]
}

#[test]
fn a_load_pattern_acts_only_in_the_cases_that_include_it() {
    // The 5 kN of pattern 1 is not in SUS or OPE1 (they have the weight's pattern 0 only); W + F1
    // carries 5 kN more than SUS, and F1 alone exactly 5 kN, half at each anchor by symmetry.
    let d = patterned();
    let r = analyze(&d.m).unwrap();
    let p = &d.m.pipes[0];
    let pi = std::f64::consts::PI;
    let id = p.od - 2.0 * p.wall;
    let w = 9.806_65 * (d.m.materials[0].rho * pi / 4.0 * (p.od * p.od - id * id) + 800.0 * pi / 4.0 * id * id);
    assert!(close(fy(&r, "SUS"), 6.0 * w, 1e-12) && close(fy(&r, "OPE1"), 6.0 * w, 1e-12), "{}", fy(&r, "SUS"));
    assert!(close(fy(&r, "W+F1") - fy(&r, "SUS"), 5000.0, 1e-9), "{}", fy(&r, "W+F1") - fy(&r, "SUS"));
    assert!(close(react(&r, "F1", 10)[1], 2500.0, 1e-9) && close(react(&r, "F1", 30)[1], 2500.0, 1e-9));
    // F1 alone: the fixed-end moments of a central load, P L / 8.
    assert!(close(react(&r, "F1", 10)[5].abs(), 5000.0 * 6.0 / 8.0, 1e-6), "{}", react(&r, "F1", 10)[5]);
    for c in &r.cases {
        assert!(c.imbalance < 1e-9, "{} {}", c.name, c.imbalance);
    }
    // A pattern no case includes is said.
    let mut m = d.m.clone();
    m.cases.retain(|c| !matches!(&c.recipe, crate::model::Recipe::Sum { pats, .. } if !pats.is_empty()));
    let r = analyze(&m).unwrap();
    assert!(r.warnings.iter().any(|w| w.contains("load pattern F1") && w.contains("no load case")), "{:?}", r.warnings);
}

#[test]
fn an_empty_case_carries_no_contents() {
    // The same pipe empty: the anchors carry less by exactly the oil, ρ (π/4) d_i² L g.
    let d = patterned();
    let r = analyze(&d.m).unwrap();
    let p = &d.m.pipes[0];
    let id = p.od - 2.0 * p.wall;
    let oil = 800.0 * std::f64::consts::PI / 4.0 * id * id * 6.0 * 9.806_65;
    assert!(close(fy(&r, "SUS") - fy(&r, "SUS EMPTY"), oil, 1e-9), "{} {oil}", fy(&r, "SUS") - fy(&r, "SUS EMPTY"));
    // Each anchor half of it, by symmetry.
    assert!(close(react(&r, "SUS", 10)[1] - react(&r, "SUS EMPTY", 10)[1], oil / 2.0, 1e-9));
}

#[test]
fn an_older_file_opens_with_the_same_results() {
    // A file saved before load patterns and contents per case: recipes with `water` true or false
    // and no patterns, loads without a pattern. It reads as the same model and solves the same.
    let mut m = crate::examples::get("pump").unwrap();
    m.settings.hydro = true;
    m.settings.auto_cases = true;
    let mut d = Doc::new(m);
    d.apply(Op::RecommendCases).unwrap();
    d.apply(Op::Add { item: Item::Load(Load { node: d.m.nodes[1].num, f: [0.0, -2000.0, 0.0], ..Default::default() }), after: None }).unwrap();
    let m = d.m.clone();
    assert!(m.cases.iter().any(|c| c.name == "HYD"));
    let mut v = serde_json::to_value(&m).unwrap();
    let mut waters = 0;
    for c in v["cases"].as_array_mut().unwrap() {
        let r = c["recipe"].as_object_mut().unwrap();
        if r.get("kind").and_then(|k| k.as_str()) == Some("sum") {
            let fill = r.remove("fill").unwrap();
            assert!(r.remove("pats").is_none());
            r.insert("water".into(), serde_json::Value::Bool(fill == "water"));
            waters += (fill == "water") as usize;
        }
    }
    assert_eq!(waters, 1);
    for l in v["loads"].as_array().unwrap() {
        assert!(l.get("pattern").is_none());
    }
    assert!(v.get("patterns").is_none());
    let old = serde_json::to_string(&v).unwrap();
    assert!(old.contains("\"water\":true") && !old.contains("\"fill\""));
    let (back, warn) = crate::model::from_json(&old).unwrap();
    assert!(warn.is_empty(), "{warn:?}");
    assert_eq!(back, m);
    let (a, b) = (analyze(&m).unwrap(), analyze(&back).unwrap());
    for (x, y) in a.cases.iter().zip(&b.cases) {
        assert_eq!(x.name, y.name);
        assert_eq!(x.reactions.iter().map(|q| q.f).collect::<Vec<_>>(), y.reactions.iter().map(|q| q.f).collect::<Vec<_>>());
    }
    // HYD is still full of water: more load than SUS.
    let hyd: f64 = b.cases.iter().find(|c| c.name == "HYD").unwrap().reactions.iter().map(|q| q.f[1]).sum();
    let sus: f64 = b.cases.iter().find(|c| c.name == "SUS").unwrap().reactions.iter().map(|q| q.f[1]).sum();
    assert!(hyd > sus);
    // Saved again, the case says what fills it.
    let text = crate::model::to_json(&back);
    assert!(text.contains("\"fill\": \"water\"") && !text.contains("\"water\": true") && !text.contains("\"water\": false"));
}

#[test]
fn a_damaged_pattern_is_repaired_and_said() {
    // A load in pattern 12 (there are 9) goes with the weight; a case with pattern 0 in its list
    // breaks the rules, so the cases are built again; the edit itself is refused.
    let mut d = patterned();
    let mut v = serde_json::to_value(&d.m).unwrap();
    v["loads"][0]["pattern"] = 12.into();
    let (m, warn) = crate::model::from_json(&v.to_string()).unwrap();
    assert_eq!(m.loads[0].pattern, 0);
    assert!(warn.iter().any(|w| w.contains("pattern 12")), "{warn:?}");
    let mut cs = d.m.cases.clone();
    if let crate::model::Recipe::Sum { pats, .. } = &mut cs.last_mut().unwrap().recipe {
        *pats = vec![0];
    }
    assert!(d.apply(Op::SetCases { cases: cs.clone() }).is_err());
    if let crate::model::Recipe::Sum { pats, .. } = &mut cs.last_mut().unwrap().recipe {
        *pats = vec![2, 2];
    }
    assert!(d.apply(Op::SetCases { cases: cs }).is_err());
    let mut l = d.m.loads[0].clone();
    l.pattern = 10;
    assert!(d.apply(Op::Set { item: Item::Load(l) }).is_err());
    assert!(d.apply(Op::SetPatterns { list: vec!["Anchor load".into()] }).is_ok());
    assert_eq!(d.m.pattern_name(1), "F1 Anchor load");
    assert_eq!(d.m.pattern_name(2), "F2");
    assert!(d.apply(Op::SetPatterns { list: vec![String::new(); 10] }).is_err());
}

/// A cantilever along X held across in Z at its tip, with a one-way rest under the tip (gap g).
fn cantilever_with_tip_rest(gap: f64, state: u8) -> Doc {
    let rows: Vec<(u32, u32, f64, f64, f64)> = (0..12).map(|i| (10 + 10 * i, 20 + 10 * i, 0.5, 0.0, 0.0)).collect();
    let mut d = table("tip rest", &rows);
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 130, SupKind::Restraint { dir: [0.0, 0.0, 1.0] });
    d.apply(Op::Add { item: Item::Support(Support { node: 130, kind: SupKind::Rest, one_way: true, gap, ..Default::default() }), after: None }).unwrap();
    let mut s = d.m.settings.clone();
    s.modes = 4;
    s.modal_state = state;
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
    d
}

#[test]
fn modes_in_an_operating_state_leave_the_open_supports_out() {
    // A 6 m cantilever sags about 31 mm under its weight: a rest 50 mm below its tip stays open in
    // OPE1, one with no gap touches. By hand the first frequency's ratio, propped to free, is
    // (3.926602 / 1.875104)² = 4.3851 (Euler–Bernoulli).
    let open = analyze(&cantilever_with_tip_rest(0.05, 1).m).unwrap();
    assert_eq!((open.modal_case.as_str(), open.modal_open), ("OPE1", 1));
    let touch = analyze(&cantilever_with_tip_rest(0.0, 1).m).unwrap();
    assert_eq!((touch.modal_case.as_str(), touch.modal_open), ("OPE1", 0));
    let inst = analyze(&cantilever_with_tip_rest(0.05, 0).m).unwrap();
    assert_eq!((inst.modal_case.as_str(), inst.modal_open), ("", 0));
    let ratio = touch.modes[0].freq / open.modes[0].freq;
    assert!(close(ratio, (3.926_602_312_048f64 / 1.875_104_068_712).powi(2), 0.02), "{ratio}");
    // Installed, the gapped rest is taken as touching: as the one with no gap.
    assert!(close(inst.modes[0].freq, touch.modes[0].freq, 1e-9));
    // The spectrum and the harmonic response use the same modes: a harmonic load at the free
    // cantilever's own frequency is far larger than at the propped one's.
    let mut d = cantilever_with_tip_rest(0.05, 1);
    let mut s = d.m.settings.clone();
    s.harmonic = Some(crate::model::Harmonic { node: 70, f: [0.0, 100.0, 0.0], m: [0.0; 3], freq: open.modes[0].freq });
    d.apply(Op::SetSettings { s: s.clone(), units: "SI".into() }).unwrap();
    let hot = analyze(&d.m).unwrap();
    s.modal_state = 0;
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
    let cold = analyze(&d.m).unwrap();
    let amp = |r: &Results| at(r, "HARM", 130)[1].abs();
    assert!(amp(&hot) > 20.0 * amp(&cold), "{} {}", amp(&hot), amp(&cold));
    // An operating case the model does not have: installed, with a warning.
    let mut d = cantilever_with_tip_rest(0.05, 3);
    let mut s = d.m.settings.clone();
    s.auto_cases = true;
    d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
    let r = analyze(&d.m).unwrap();
    assert!(r.modal_case.is_empty() && r.warnings.iter().any(|w| w.contains("operating case 3")), "{:?}", r.warnings);
    // An older file has no such setting: installed, as before.
    let mut v: serde_json::Value = serde_json::from_str(&crate::model::to_json(&cantilever_with_tip_rest(0.05, 1).m)).unwrap();
    v["settings"].as_object_mut().unwrap().remove("modal_state");
    let (m2, w) = crate::model::from_json(&v.to_string()).unwrap();
    assert!(w.is_empty() && m2.settings.modal_state == 0);
    // Out of range is refused.
    let mut d = cantilever_with_tip_rest(0.05, 0);
    let mut s = d.m.settings.clone();
    s.modal_state = 10;
    assert!(d.apply(Op::SetSettings { s, units: "SI".into() }).is_err());
}

/// 6 m of pipe, a slip joint of 0.3 m, 6 m, a second slip joint of 0.3 m, 6 m, between anchors
/// at 100 °C with no weight: the joints' packing friction f1 and f2.
fn two_slip_joints(f1: f64, f2: f64) -> (Doc, Results) {
    let mut d = table("two slips", &[(10, 20, 6.0, 0.0, 0.0), (20, 21, 0.3, 0.0, 0.0), (21, 30, 6.0, 0.0, 0.0), (30, 31, 0.3, 0.0, 0.0), (31, 40, 6.0, 0.0, 0.0)]);
    no_g(&mut d);
    let slip = |f: f64| Comp::Bellows(crate::model::Bellows { axial: 0.0, lateral: 0.0, angular: 0.0, torsion: 0.0, area: 0.0, tied: false, mass: 0.0, joint: crate::model::JointKind::Slip, pin: [0.0; 3], friction: f });
    comp(&mut d, 21, slip(f1));
    comp(&mut d, 31, slip(f2));
    let mut c = d.m.conds[0].clone();
    c.p = [0.0; crate::model::N_OPE];
    c.t[0] = K0 + 100.0;
    d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
    sup(&mut d, 10, SupKind::Anchor);
    sup(&mut d, 40, SupKind::Anchor);
    let r = analyze(&d.m).unwrap();
    (d, r)
}

#[test]
fn slip_joints_in_series_the_weaker_one_slides() {
    // Stuck, the line would push on its anchors with about E A α ΔT (about 690 kN for 6" at
    // 100 °C). With packing friction of 100 kN and 300 kN the force in the line can be no more than
    // the weaker one's friction: it slides, and the other then holds 100 kN, below its 300 kN, so
    // it sticks; the anchors carry 100 kN (plus the free-sliding joint's own millionth rate).
    // Swapped, the other one slides: the order does not matter.
    for (f1, f2, slides) in [(1e5, 3e5, 0usize), (3e5, 1e5, 1)] {
        let (d, r) = two_slip_joints(f1, f2);
        let c = case(&r, "OPE1");
        assert_eq!(c.status, "ok");
        let states: Vec<&str> = c.joints.iter().map(|j| j.state).collect();
        let mut want = vec!["sticking", "sticking"];
        want[slides] = "sliding";
        assert_eq!(states, want);
        let _ = &d;
        let push = -react(&r, "OPE1", 40)[0];
        assert!(close(push, 1e5, 1e-3), "{push}");
        assert!(close(c.joints[slides].friction, -1e5, 1e-9));
        // The stuck one holds the line's force (it is below its friction), resisting its closing.
        assert!(c.joints[1 - slides].friction < 0.0 && close(-c.joints[1 - slides].friction, push, 1e-6), "{:?}", c.joints);
        assert!(c.imbalance < 1e-9);
        // Cold and weightless, both stick with nothing to hold; ranges say no state.
        assert!(case(&r, "SUS").joints.iter().all(|j| j.state == "sticking" && j.friction.abs() < 1e-6));
        assert!(case(&r, "EXP1").joints.iter().all(|j| j.state.is_empty()));
    }
    // Both strong enough: both stick, and the line pushes on its anchors as one line would.
    let (_, r) = two_slip_joints(1e7, 1e7);
    assert!(case(&r, "OPE1").joints.iter().all(|j| j.state == "sticking"));
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}
