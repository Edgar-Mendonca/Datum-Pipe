//! The support schedule for the civil and structural team, and the rotating equipment report
//! (0.8.6).
//!
//! The schedule gives, for each support, the loads on the steel: what the pipe puts on the support,
//! which is the support's load on the pipe (Results › Support Loads) with the sign reversed, in
//! global axes with Y up. A load down on the steel is a negative FY. For design it lists the
//! governing cases as whole cases: the case with the largest load down, the largest uplift, the
//! largest horizontal resultant, the largest load along the pipe and the largest moment, each with
//! all six components of that same case, so every vector listed acted at the same time. (The design
//! loads, by contrast, take each component's extreme from its own case.) Combinations that drop
//! signs are left out: their values are each one's own extreme, not loads that act together.
//!
//! The equipment report gathers each machine's checks over the load cases that check it: the case
//! that governs (the highest ratio), and each nozzle's own governing case.

use crate::equip::EquipKind;
use crate::geom::Geom;
use crate::mat::*;
use crate::model::{Model, SupKind, Support};
use crate::solve::CaseResult;
use serde::Serialize;

/// A support's load on the steel in one case, with its state there.
#[derive(Clone, Debug, Serialize)]
pub struct SteelLoad {
    pub case: u32,
    /// What the pipe puts on the support (N, N·m; global axes, Y up): the reaction on the pipe with
    /// the sign reversed. FY < 0 is a load down on the steel.
    pub f: [f64; 6],
    /// A one-way or gapped support's state: "touching", "open" or "lifted off" ("" for others), and
    /// the pipe's movement along the support relative to it, and the gap (m).
    pub contact: &'static str,
    pub movement: f64,
    pub gap: f64,
    /// A support with friction: "sticking" or "sliding" ("" when there is none or nothing to slide),
    /// the friction force (N; included in `f`) and μ.
    pub friction: &'static str,
    pub friction_force: f64,
    pub mu: f64,
    /// The case's solve did not settle: its loads are not valid.
    pub not_valid: bool,
}

/// One governing case of a support: what it governs, its value (N or N·m, positive) and the whole
/// case's load on the steel.
#[derive(Clone, Debug, Serialize)]
pub struct Governs {
    /// "down", "uplift", "horizontal", "axial" or "moment".
    pub what: &'static str,
    pub value: f64,
    pub load: SteelLoad,
}

#[derive(Clone, Debug, Serialize)]
pub struct ScheduleRow {
    pub support: u32,
    pub node: u32,
    pub tag: String,
    /// The kind in words ("Rest (one-way)", "Restraint Z").
    pub kind: String,
    /// Where it is (m).
    pub at: V,
    /// The pipe's direction there (for the load along the pipe); none where pipes meet at an angle
    /// (a corner or a tee) or no pipe reaches the node.
    pub axis: Option<V>,
    /// The load on the steel in every case of the schedule, in its order.
    pub loads: Vec<SteelLoad>,
    /// The governing cases, in the order down, uplift, horizontal, axial, moment; one is left out
    /// when no case has any such load.
    pub governs: Vec<Governs>,
}

/// The cases of the schedule: the design cases, less the combinations that drop signs.
pub fn schedule_cases(cases: &[CaseResult], design: &[u32]) -> Vec<u32> {
    design.iter().copied().filter(|id| cases.iter().any(|c| c.id == *id && !c.combined && !c.spectrum)).collect()
}

fn dir_word(d: [f64; 3]) -> String {
    let n = norm(d);
    if n < 1e-12 {
        return String::new();
    }
    let u = scale(d, 1.0 / n);
    match (0..3).find(|&i| (u[i].abs() - 1.0).abs() < 1e-9) {
        Some(i) => format!("{}{}", if u[i] < 0.0 { "−" } else { "" }, ["X", "Y", "Z"][i]),
        None => format!("({:.3}, {:.3}, {:.3})", u[0], u[1], u[2]),
    }
}

/// A support's kind in words, as the tables name it.
pub fn kind_label(s: &Support) -> String {
    let mut k = match &s.kind {
        SupKind::Restraint { dir } => format!("Restraint {}", dir_word(*dir)),
        SupKind::Spring { dir, .. } => format!("Spring {}", dir_word(*dir)),
        SupKind::Rotspring { dir, .. } => format!("Rotational spring {}", dir_word(*dir)),
        SupKind::Rest => "Rest (+Y)".into(),
        other => crate::model::cap(other.word()),
    };
    if s.one_way && matches!(s.kind, SupKind::Rest) {
        k.push_str(", one-way");
    }
    if s.gap > 0.0 {
        k.push_str(&format!(", gap {} mm", (s.gap * 1e6).round() / 1e3));
    }
    if s.mu > 0.0 {
        k.push_str(&format!(", μ {}", s.mu));
    }
    k
}

/// The pipe's direction at a point: the same direction for every pipe there, or none.
fn axis_at(g: &Geom, pt: usize) -> Option<V> {
    let dirs: Vec<V> = g.segs.iter().filter(|s| !s.jacket && (s.a == pt || s.b == pt)).map(|s| g.at(s, if s.a == pt { 0.0 } else { 1.0 }).1).collect();
    let first = *dirs.first()?;
    dirs.iter().all(|d| dot(*d, first).abs() > 1.0 - 1e-6).then_some(first)
}

/// The support schedule over the given cases (`schedule_cases`).
pub fn support_schedule(m: &Model, g: &Geom, cases: &[CaseResult], ids: &[u32]) -> Vec<ScheduleRow> {
    let used: Vec<&CaseResult> = ids.iter().filter_map(|id| cases.iter().find(|c| c.id == *id)).collect();
    m.supports.iter().filter_map(|sp| {
        let pt = *g.node_point.get(&sp.node)?;
        let axis = axis_at(g, pt);
        let loads: Vec<SteelLoad> = used.iter().filter_map(|c| {
            let r = c.reactions.iter().find(|x| x.support == sp.id)?;
            let ct = c.contacts.iter().find(|x| x.support == sp.id);
            let fr = c.friction.iter().find(|x| x.support == sp.id && x.state != "free");
            Some(SteelLoad {
                case: c.id,
                f: std::array::from_fn(|k| -r.f[k] + 0.0),
                contact: ct.map_or("", |x| x.state),
                movement: ct.map_or(0.0, |x| x.movement),
                gap: ct.map_or(0.0, |x| x.gap),
                friction: fr.map_or("", |x| x.state),
                friction_force: fr.map_or(0.0, |x| norm(x.force)),
                mu: fr.map_or(0.0, |x| x.mu),
                not_valid: c.status == "not settled",
            })
        }).collect();
        let size = loads.iter().map(|l| norm([l.f[0], l.f[1], l.f[2]]) + norm([l.f[3], l.f[4], l.f[5]])).fold(0.0, f64::max);
        let tol = 1e-9 * size + 1e-12;
        type Measure = fn(&SteelLoad, Option<V>) -> Option<f64>;
        let measures: [(&'static str, Measure); 5] = [
            ("down", |l, _| Some(-l.f[1])),
            ("uplift", |l, _| Some(l.f[1])),
            ("horizontal", |l, _| Some(l.f[0].hypot(l.f[2]))),
            ("axial", |l, a| a.map(|a| dot([l.f[0], l.f[1], l.f[2]], a).abs())),
            ("moment", |l, _| Some(norm([l.f[3], l.f[4], l.f[5]]))),
        ];
        let governs = measures.iter().filter_map(|&(what, f)| {
            // The first case with the largest value (a later case must be larger to take over).
            let mut best: Option<(f64, &SteelLoad)> = None;
            for l in &loads {
                if let Some(v) = f(l, axis).filter(|v| *v > tol) {
                    if best.is_none_or(|b| v > b.0) {
                        best = Some((v, l));
                    }
                }
            }
            best.map(|(value, l)| Governs { what, value, load: l.clone() })
        }).collect();
        Some(ScheduleRow { support: sp.id, node: sp.node, tag: sp.tag.clone(), kind: kind_label(sp), at: g.points[pt].p, axis, loads, governs })
    }).collect()
}

/// A nozzle's governing case in the equipment report.
#[derive(Clone, Debug, Serialize)]
pub struct NozzleGoverns {
    pub id: u32,
    pub name: String,
    pub node: u32,
    /// The case with its highest ratio (0: no case checks it), and that ratio.
    pub case: u32,
    pub ratio: f64,
}

/// One machine over the load cases that check it.
#[derive(Clone, Debug, Serialize)]
pub struct MachineReport {
    pub name: String,
    pub kind: EquipKind,
    /// Its place in each case's `equipment` list.
    pub index: usize,
    /// The cases that check it (the load cases that are sums), in order.
    pub cases: Vec<u32>,
    /// The case with the highest ratio of all its rows (0: none), and that ratio; cases that did not
    /// settle are left out of it.
    pub governs: u32,
    pub ratio: f64,
    pub nozzles: Vec<NozzleGoverns>,
    /// The combined loads' governing case (0: none or a pump).
    pub combined_case: u32,
    pub combined_ratio: f64,
    /// FAIL when any valid case fails; not checked (none) when a case could not be checked in full
    /// or did not settle; PASS only when every case was checked and passed.
    pub pass: Option<bool>,
    /// Why it is not checked in full (each reason once).
    pub why: Vec<String>,
}

/// The equipment report: each machine of the model over the cases that check it.
pub fn machines(m: &Model, cases: &[CaseResult]) -> Vec<MachineReport> {
    m.equipment.iter().enumerate().map(|(i, e)| {
        let used: Vec<&CaseResult> = cases.iter().filter(|c| c.equipment.len() > i).collect();
        let mut rep = MachineReport { name: e.name.clone(), kind: e.kind, index: i, cases: used.iter().map(|c| c.id).collect(), governs: 0, ratio: 0.0, nozzles: vec![], combined_case: 0, combined_ratio: 0.0, pass: None, why: vec![] };
        let valid: Vec<&&CaseResult> = used.iter().filter(|c| c.status != "not settled").collect();
        for c in &valid {
            let q = &c.equipment[i];
            if !q.rows.is_empty() && (rep.governs == 0 || q.ratio > rep.ratio) {
                (rep.governs, rep.ratio) = (c.id, q.ratio);
            }
            if let Some(k) = q.combined.as_ref().filter(|_| q.rows.iter().any(|r| r.nozzle == 0)) {
                if rep.combined_case == 0 || k.ratio > rep.combined_ratio {
                    (rep.combined_case, rep.combined_ratio) = (c.id, k.ratio);
                }
            }
            for n in &q.nozzles {
                let has = q.rows.iter().any(|r| r.nozzle == n.id);
                match rep.nozzles.iter_mut().find(|x| x.id == n.id) {
                    Some(x) => {
                        if has && (x.case == 0 || n.ratio > x.ratio) {
                            (x.case, x.ratio) = (c.id, n.ratio);
                        }
                    }
                    None => rep.nozzles.push(NozzleGoverns { id: n.id, name: n.name.clone(), node: n.node, case: if has { c.id } else { 0 }, ratio: if has { n.ratio } else { 0.0 } }),
                }
            }
        }
        let mut why: Vec<String> = vec![];
        let mut push = |s: String| {
            if !why.contains(&s) {
                why.push(s);
            }
        };
        if used.is_empty() {
            push(format!("{}: no load case checks it (equipment is checked in the cases that are loads, not in ranges).", e.name));
        }
        for c in &used {
            if c.status == "not settled" {
                push(format!("{} did not settle: its results are not valid.", c.name));
            }
            for x in &c.equipment[i].missing {
                push(x.clone());
            }
        }
        let fails = valid.iter().any(|c| c.equipment[i].pass == Some(false));
        let all = !used.is_empty() && used.iter().all(|c| c.status != "not settled" && c.equipment[i].pass.is_some());
        rep.pass = if fails { Some(false) } else if all { Some(true) } else { None };
        rep.why = why;
        rep
    }).collect()
}

#[cfg(test)]
mod tests {
    use crate::doc::{Doc, Item, Op};
    use crate::model::*;

    /// A 10 m straight line along X on two rests at its ends (nodes 10 and 30, the middle 20), no
    /// weight, and a point load at the middle of 10 kN down in pattern 1 and 4 kN up in pattern 2,
    /// with 2 kN along Z in both: case A = the 10 kN down, case B = the 4 kN up. Each rest carries
    /// half: in A each takes 5 kN down on its steel, in B each is pulled up by 2 kN; the 2 kN across
    /// the line is held by the guide at 10 (a rest holds only Y).
    fn two_supports() -> Doc {
        let mut d = crate::examples::table("Two rests", &[(10, 20, 5.0, 0.0, 0.0), (20, 30, 5.0, 0.0, 0.0)]);
        let mut s = d.m.settings.clone();
        s.g = 0.0;
        d.apply(Op::SetSettings { s, units: "SI".into() }).unwrap();
        let sup = |d: &mut Doc, node, kind, tag: &str| {
            d.apply(Op::Add { item: Item::Support(Support { node, kind, tag: tag.into(), ..Default::default() }), after: None }).unwrap();
        };
        sup(&mut d, 10, SupKind::Rest, "PS-1");
        sup(&mut d, 30, SupKind::Rest, "PS-2");
        sup(&mut d, 10, SupKind::Restraint { dir: [1.0, 0.0, 0.0] }, "LS-1");
        sup(&mut d, 10, SupKind::Restraint { dir: [0.0, 0.0, 1.0] }, "G-1");
        sup(&mut d, 30, SupKind::Restraint { dir: [0.0, 0.0, 1.0] }, "G-2");
        sup(&mut d, 10, SupKind::Rotspring { dir: [1.0, 0.0, 0.0], k: 1e9 }, "RX-1");
        // The torsion is held by RX-1; about Y and Z the rests and guides make the line a simple beam.
        for (pat, fy) in [(1u8, -10e3), (2, 4e3)] {
            d.apply(Op::Add { item: Item::Load(Load { node: 20, f: [0.0, fy, 2e3], m: [0.0; 3], pattern: pat, ..Default::default() }), after: None }).unwrap();
        }
        let sum = |pat: u8| Recipe::Sum { w: false, fill: Contents::Operating, pats: vec![pat], t: 0, d: 0, p: 0, wind: false, seis: false, relief: false, neg: false, cs: false };
        let cases = vec![
            LoadCase { id: 0, name: "A".into(), kind: CaseKind::Ope, recipe: sum(1), states: 0 },
            LoadCase { id: 0, name: "B".into(), kind: CaseKind::Ope, recipe: sum(2), states: 0 },
        ];
        d.apply(Op::SetCases { cases }).unwrap();
        d
    }

    #[test]
    fn the_schedule_lists_whole_cases_on_the_steel() {
        let d = two_supports();
        let r = crate::solve::analyze(&d.m).unwrap();
        let id = |n: &str| r.cases.iter().find(|c| c.name == n).unwrap().id;
        let (a, b) = (id("A"), id("B"));
        assert_eq!(r.schedule_cases, vec![a, b]);
        let row = |tag: &str| r.schedule.iter().find(|x| x.tag == tag).unwrap();
        let ps1 = row("PS-1");
        assert!(ps1.kind.starts_with("Rest") && ps1.node == 10 && ps1.at == [0.0; 3] && ps1.axis.is_some_and(|x| (x[0].abs() - 1.0).abs() < 1e-12));
        // The governing cases: down from A (5 kN), uplift from B (2 kN), each the whole case's load on
        // the steel: its reaction on the pipe with the sign reversed.
        let gov = |w: &str| ps1.governs.iter().find(|g| g.what == w);
        let down = gov("down").unwrap();
        let up = gov("uplift").unwrap();
        assert!(down.load.case == a && (down.value - 5e3).abs() < 1e-6 && (down.load.f[1] + 5e3).abs() < 1e-6, "{down:?}");
        assert!(up.load.case == b && (up.value - 2e3).abs() < 1e-6 && (up.load.f[1] - 2e3).abs() < 1e-6, "{up:?}");
        for g in [down, up] {
            let c = r.cases.iter().find(|c| c.id == g.load.case).unwrap();
            let x = c.reactions.iter().find(|x| x.support == ps1.support).unwrap();
            assert!((0..6).all(|k| (g.load.f[k] + x.f[k]).abs() < 1e-9), "{:?} vs {:?}", g.load.f, x.f);
        }
        // A rest holds only Y: no horizontal, axial or moment loads to govern.
        assert!(gov("horizontal").is_none() && gov("axial").is_none() && gov("moment").is_none(), "{:?}", ps1.governs);
        // The guide at 10 carries half the 2 kN across in both cases: the first case governs a tie.
        let g1 = row("G-1");
        let h = g1.governs.iter().find(|g| g.what == "horizontal").unwrap();
        assert!(h.load.case == a && (h.value - 1e3).abs() < 1e-6 && (h.load.f[2] - 1e3).abs() < 1e-6, "{h:?}");
        // Every case's load on the steel is in the schedule, in its order.
        assert!(ps1.loads.iter().map(|l| l.case).eq([a, b]));
    }

    #[test]
    fn a_one_way_rest_lifted_off_is_said_so() {
        // The same line and loads, anchored at 10, with a one-way rest with friction (μ 0.3) at 30:
        // case A presses it down, case B lifts the pipe off it.
        let mut d = two_supports();
        d.m.supports.clear();
        d.apply(Op::Add { item: Item::Support(Support { node: 10, kind: SupKind::Anchor, tag: "A-1".into(), ..Default::default() }), after: None }).unwrap();
        d.apply(Op::Add { item: Item::Support(Support { node: 30, kind: SupKind::Rest, tag: "PS-2".into(), one_way: true, mu: 0.3, ..Default::default() }), after: None }).unwrap();
        let r = crate::solve::analyze(&d.m).unwrap();
        let ps2 = r.schedule.iter().find(|x| x.tag == "PS-2").unwrap();
        assert!(ps2.kind.contains("one-way") && ps2.kind.contains("μ 0.3"), "{}", ps2.kind);
        let case = |n: &str| r.cases.iter().find(|c| c.name == n).unwrap().id;
        let b = ps2.loads.iter().find(|l| l.case == case("B")).unwrap();
        assert_eq!(b.contact, "lifted off");
        assert!(b.f.iter().all(|v| v.abs() < 1e-6), "{:?}", b.f);
        let a = ps2.loads.iter().find(|l| l.case == case("A")).unwrap();
        assert!(a.contact == "touching" && a.f[1] < 0.0 && !a.friction.is_empty() && a.mu == 0.3, "{a:?}");
        // The rest's friction is part of its load on the steel; no uplift on a rest that lifts off.
        assert!(a.friction_force > 0.0 && (a.f[0].hypot(a.f[2]) - a.friction_force).abs() < 1e-6 * a.friction_force.max(1.0), "{a:?}");
        assert!(ps2.governs.iter().all(|g| g.what != "uplift") && ps2.governs.iter().any(|g| g.what == "down" && g.load.case == case("A")));
    }

    #[test]
    fn the_equipment_report_names_the_governing_cases() {
        // The steam line's turbine and the compressor: the governing case is the case with the
        // highest ratio of every row, each nozzle's that of its own rows; the verdict follows the cases.
        for id in ["steam", "compressor"] {
            let m = crate::examples::get(id).unwrap();
            let r = crate::solve::analyze(&m).unwrap();
            assert_eq!(r.machines.len(), m.equipment.len());
            for q in &r.machines {
                let checks: Vec<_> = r.cases.iter().filter(|c| q.cases.contains(&c.id)).map(|c| (c.id, &c.equipment[q.index])).collect();
                assert!(!checks.is_empty() && checks.iter().all(|(_, e)| e.name == q.name));
                let top = checks.iter().map(|(_, e)| e.ratio).fold(0.0, f64::max);
                let gov = checks.iter().find(|(c, _)| *c == q.governs).unwrap().1;
                assert!(q.ratio == top && gov.ratio == top && top > 0.0, "{id}: {} {top}", q.ratio);
                for n in &q.nozzles {
                    let best = checks.iter().map(|(_, e)| e.nozzles.iter().find(|x| x.id == n.id).unwrap().ratio).fold(0.0, f64::max);
                    assert!(n.ratio == best && n.case != 0, "{id}: {n:?}");
                }
                let fails = checks.iter().any(|(_, e)| e.pass == Some(false));
                assert_eq!(q.pass == Some(false), fails);
                assert!(q.kind == crate::equip::EquipKind::Pump || q.combined_case != 0);
            }
        }
    }
}
