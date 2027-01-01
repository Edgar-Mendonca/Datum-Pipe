//! The pre-flight check: what is wrong with the model, or worth a look, before it is analysed.
//! Each issue says which group it is in (geometry, supports, materials and allowables, load
//! cases, nozzles and equipment, other), how serious it is, and the node or element it is about,
//! so the window can go there. An error makes the analysis fail or its results invalid; a warning
//! leaves something unchecked or doubtful; a note is worth knowing.

use crate::cases;
use crate::geom::Geom;
use crate::model::{CaseKind, Model, Recipe, SupKind, HYDRO_P, K0, N_OPE};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Issue {
    /// "geometry", "supports", "materials", "cases", "nozzles" or "other".
    pub group: &'static str,
    /// "error" (the analysis fails or is not valid), "warning" or "note".
    pub severity: &'static str,
    pub text: String,
    /// The node it is about (its number), if any.
    pub node: Option<u32>,
    /// The element it is about (its id), if any.
    pub element: Option<u32>,
}

/// The groups in the order they are listed.
pub const GROUPS: [&str; 6] = ["geometry", "supports", "materials", "cases", "nozzles", "other"];

fn issue(group: &'static str, severity: &'static str, text: String) -> Issue {
    Issue { group, severity, text, node: None, element: None }
}

/// The first "node N" a message names.
fn node_in(text: &str) -> Option<u32> {
    let i = text.find("node ")?;
    let digits: String = text[i + 5..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// The pre-flight check of a model (builds its geometry).
pub fn preflight(m: &Model) -> Vec<Issue> {
    preflight_with(m, &Geom::build(m))
}

/// The pre-flight check with the geometry already built (or its error), as the shell has it.
pub fn preflight_with(m: &Model, geom: &Result<Geom, String>) -> Vec<Issue> {
    let mut out = vec![];
    if m.elements.is_empty() {
        out.push(issue("geometry", "note", "The model has no elements yet: type the first one in the table.".into()));
        return out;
    }
    let c_of = |k: f64| format!("{:.0} °C", k - K0);
    let el_name = |id: u32| m.elements.iter().find(|e| e.id == id).map_or(String::new(), |e| format!("{}–{}", e.from, e.to));

    // ---- geometry
    match geom {
        Err(e) => out.push(Issue { node: node_in(e), ..issue("geometry", "error", e.clone()) }),
        Ok(g) => {
            for w in &g.warnings {
                out.push(Issue { node: node_in(w), ..issue("geometry", "warning", w.clone()) });
            }
        }
    }

    // ---- supports
    let buried = m.elements.iter().any(|e| e.soil > 0);
    if m.supports.is_empty() && !buried {
        out.push(issue("supports", "error", "Nothing holds the piping: add an anchor or supports (a nozzle point holds the pipe only with an anchor at its node).".into()));
    }
    let mut ends: HashMap<u32, usize> = HashMap::new();
    for e in &m.elements {
        *ends.entry(e.from).or_default() += 1;
        *ends.entry(e.to).or_default() += 1;
    }
    let held = |n: u32| m.supports.iter().any(|s| s.node == n) || m.nozzles.iter().any(|z| z.node == n) || m.reliefs.iter().any(|r| r.node == n);
    for nd in m.node_order() {
        if ends.get(&nd) == Some(&1) && !held(nd) {
            out.push(Issue { node: Some(nd), ..issue("supports", "note", format!("Node {nd} is a free end: nothing holds it there. Fine for an open end; otherwise add a support or a nozzle point.")) });
        }
    }

    // ---- materials and allowables
    let used = cases::used(m);
    for mat in &m.materials {
        let els: Vec<_> = m.elements.iter().filter(|e| e.material == mat.id).collect();
        let Some(first) = els.first() else { continue };
        if mat.allow.is_empty() {
            out.push(Issue { element: Some(first.id), ..issue("materials", "warning", format!("{} has no allowable stresses: the code stresses of its {} {} are not checked.", mat.name, els.len(), if els.len() == 1 { "element" } else { "elements" })) });
        }
        // The hottest temperature each element of this material reaches, in a case that is used.
        let hottest = els.iter().filter_map(|e| {
            let c = m.cond(e.cond)?;
            let t = (0..N_OPE).filter(|&i| used[i]).map(|i| c.t[i]).fold(m.settings.ambient, f64::max);
            Some((e.id, t))
        }).fold(None, |a: Option<(u32, f64)>, x| if a.is_none_or(|a| x.1 > a.1) { Some(x) } else { a });
        let Some((at, t)) = hottest else { continue };
        if let Some(hi) = mat.allow.last().map(|r| r[0]) {
            if t > hi + 1e-6 {
                out.push(Issue { element: Some(at), ..issue("materials", "warning", format!("The allowable stresses of {} end at {}, but element {} runs at {}: its code stresses there are not checked. Extend the table.", mat.name, c_of(hi), el_name(at), c_of(t))) });
            }
        }
        for (what, tab) in [("elastic modulus", &mat.e), ("expansion", &mat.alpha)] {
            if let Some(hi) = tab.last().map(|r| r[0]) {
                if t > hi + 1e-6 {
                    out.push(Issue { element: Some(at), ..issue("materials", "warning", format!("The {what} table of {} ends at {}, but element {} runs at {}: the last value would be used. Extend the table.", mat.name, c_of(hi), el_name(at), c_of(t))) });
                }
            }
        }
    }

    // ---- load cases
    if m.cases.is_empty() {
        out.push(issue("cases", "error", "There are no load cases: nothing would be analysed. Rebuild the recommended cases (Loads › Load Cases).".into()));
    }
    let pat_used = |k: u8| m.loads.iter().any(|l| l.pattern == k);
    let hydro_any = m.conds.iter().any(|c| c.hydro > 0.0);
    for c in &m.cases {
        let Recipe::Sum { t, p, pats, wind, seis, relief, .. } = &c.recipe else { continue };
        for k in pats {
            if !pat_used(*k) {
                out.push(issue("cases", "warning", format!("{} includes the load pattern {}, which has no loads: it adds nothing.", c.name, m.pattern_name(*k))));
            }
        }
        if *wind && !m.settings.has_wind() {
            out.push(issue("cases", "warning", format!("{} includes the wind, but the design wind pressure is 0: it adds nothing.", c.name)));
        }
        if *seis && m.settings.seis.iter().all(|a| *a == 0.0) {
            out.push(issue("cases", "warning", format!("{} includes the static seismic load, but its accelerations are 0: it adds nothing.", c.name)));
        }
        if *relief && m.reliefs.is_empty() {
            out.push(issue("cases", "warning", format!("{} includes the relief valves' thrust, but there are no relief valves.", c.name)));
        }
        if (1..=N_OPE as u8).contains(t) && !used[*t as usize - 1] {
            out.push(issue("cases", "note", format!("{} uses operating case {t}, which no line uses (its temperature is the installed one and its pressure 0).", c.name)));
        }
        if (c.kind == CaseKind::Hyd || *p == HYDRO_P) && !hydro_any {
            out.push(issue("cases", "note", format!("{} is the hydrotest, but no line has a hydrotest pressure.", c.name)));
        }
    }
    for k in 1..=crate::model::N_PAT {
        if pat_used(k) && !m.cases.iter().any(|c| matches!(&c.recipe, Recipe::Sum { pats, .. } if pats.contains(&k))) {
            let l = m.loads.iter().find(|l| l.pattern == k).map(|l| l.node);
            out.push(Issue { node: l, ..issue("cases", "note", format!("The load pattern {} has loads, but no load case includes it: they are not analysed.", m.pattern_name(k))) });
        }
    }

    // ---- nozzles and equipment
    for z in &m.nozzles {
        let anchors = m.supports.iter().any(|s| s.node == z.node && s.kind == SupKind::Anchor);
        let holders = match geom {
            Ok(g) => g.node_point.get(&z.node).map_or(0, |&pt| crate::solve::nozzle_holders(m, g, pt).0.len()),
            Err(_) => m.supports.iter().filter(|s| s.node == z.node && matches!(s.kind, SupKind::Anchor | SupKind::Rest | SupKind::Guide | SupKind::Linestop | SupKind::Restraint { .. })).count(),
        };
        if z.allow.iter().any(|v| *v > 0.0) && holders == 0 {
            out.push(Issue { node: Some(z.node), ..issue("nozzles", "warning", format!("Nozzle {} has allowable loads, but no anchor or rigid support holds the pipe at node {}: its loads are not checked. Add an anchor there.", z.name, z.node)) });
        }
        if z.flexible() && !anchors {
            out.push(Issue { node: Some(z.node), ..issue("nozzles", "warning", format!("Nozzle {} has a flexible wall, but there is no anchor at node {}: its flexibility is used only with an anchor there.", z.name, z.node)) });
        }
    }
    for e in &m.equipment {
        let mine: Vec<_> = m.nozzles.iter().filter(|z| e.nozzles.contains(&z.id)).collect();
        if mine.is_empty() {
            out.push(issue("nozzles", "warning", format!("Equipment {}: none of its nozzles is in the model, so it is not checked.", e.name)));
        }
        if e.kind == crate::equip::EquipKind::Pump {
            for z in &mine {
                let given = e.pump.iter().find(|p| p.nozzle == z.id).is_some_and(|a| a.f.iter().chain(&a.m).chain([&a.fr, &a.mr]).any(|v| *v > 0.0));
                if !given {
                    out.push(Issue { node: Some(z.node), ..issue("nozzles", "warning", format!("Equipment {}: no allowable loads for nozzle {}, so it is not checked there.", e.name, z.name)) });
                }
            }
        }
    }

    // ---- other
    // 0.8.8: external pressure is checked; the code check needs the chart factors, and the
    // collapse and the test's limits need a yield.
    let ext = crate::pressure::external(m);
    let mut said = std::collections::HashSet::new();
    for x in &ext {
        let Some(e) = m.elements.iter().find(|e| e.id == x.element) else { continue };
        if x.code_allow.is_none() && x.code_why.contains("chart factors from your code edition") && said.insert(("code", e.pipe)) {
            let pn = m.pipe(e.pipe).map_or(String::new(), |p| p.name.clone());
            out.push(Issue { element: Some(e.id), ..issue("other", "warning", format!("Element {} is under external pressure ({:.3} bar in {}), but {pn} has no chart factors A and B from your code edition: the code check (para. 304.1.3) is not made, only the collapse screening. Give them in Pipes.", el_name(e.id), x.dp / 1e5, if x.case == 0 { "the jacket's test".into() } else { format!("case {}", x.case) })) });
        }
        if x.pc.is_none() && said.insert(("yield", e.material)) {
            let mn = m.material(e.material).map_or(String::new(), |q| q.name.clone());
            out.push(Issue { element: Some(e.id), ..issue("materials", "warning", format!("Element {} is under external pressure, but {mn} has no yield strength at {}: its collapse screening is not made. Give the yield in Materials.", el_name(e.id), c_of(x.temp))) });
        }
    }
    for c in m.conds.iter().filter(|c| c.hydro > 0.0) {
        for mat in &m.materials {
            if mat.sy.is_empty() && m.elements.iter().any(|e| (e.cond == c.id && e.material == mat.id) || m.jackets.iter().any(|j| j.id == e.jacket && e.jacket != 0 && j.cond == c.id && j.material == mat.id)) && said.insert(("test", mat.id)) {
                let at = m.elements.iter().find(|e| e.material == mat.id).map(|e| e.id);
                out.push(Issue { element: at, ..issue("materials", "warning", format!("{} has a test pressure, but {} has no yield strength: the test's yield limits are not checked. Give the yield in Materials.", c.name, mat.name)) });
            }
        }
    }
    // 0.8.9: Chapter IX is the process piping code's; under another code it is ignored.
    if m.settings.chapter9 && m.settings.code != crate::code::PipingCode::Process {
        out.push(issue("other", "note", "High pressure service (Chapter IX) is set, but it belongs to the process piping code: it is ignored under the code chosen, whose own wall equation is used.".into()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::examples;
    use crate::model::{Load, Nozzle, Support};

    fn find<'a>(l: &'a [Issue], s: &str) -> Option<&'a Issue> {
        l.iter().find(|i| i.text.contains(s))
    }

    #[test]
    fn every_example_has_no_errors() {
        for e in examples::list() {
            let m = examples::get(e.id).unwrap();
            let l = preflight(&m);
            assert!(l.iter().all(|i| i.severity != "error"), "{}: {:?}", e.id, l);
            assert!(l.iter().all(|i| GROUPS.contains(&i.group) && ["error", "warning", "note"].contains(&i.severity)));
        }
    }

    #[test]
    fn nothing_holding_is_an_error_and_free_ends_name_their_node() {
        let mut m = examples::get("lbend").unwrap();
        m.supports.clear();
        let l = preflight(&m);
        let i = find(&l, "Nothing holds the piping").unwrap();
        assert_eq!((i.group, i.severity), ("supports", "error"));
        let free: Vec<_> = l.iter().filter(|i| i.text.contains("free end")).collect();
        assert!(!free.is_empty() && free.iter().all(|i| i.node.is_some() && i.group == "supports"));
    }

    #[test]
    fn materials_without_allowables_or_past_their_tables() {
        let mut m = examples::get("lbend").unwrap();
        let mid = m.elements[0].material;
        let mat = m.materials.iter_mut().find(|x| x.id == mid).unwrap();
        mat.allow.clear();
        let l = preflight(&m);
        let i = find(&l, "has no allowable stresses").unwrap();
        assert_eq!((i.group, i.severity, i.element), ("materials", "warning", Some(m.elements.iter().find(|e| e.material == mid).unwrap().id)));
        // A table that ends below a line temperature.
        let mut m = examples::get("lbend").unwrap();
        let mat = m.materials.iter_mut().find(|x| x.id == mid).unwrap();
        mat.allow = vec![[K0 + 20.0, 138e6], [K0 + 50.0, 138e6]];
        mat.e.truncate(1);
        let cid = m.elements[0].cond;
        m.conds.iter_mut().find(|c| c.id == cid).unwrap().t[0] = K0 + 200.0;
        let l = preflight(&m);
        let i = find(&l, "allowable stresses of").unwrap();
        assert!(i.text.contains("end at 50 °C") && i.text.contains("200 °C") && i.element.is_some(), "{i:?}");
        assert!(find(&l, "elastic modulus table").is_some(), "{l:?}");
    }

    #[test]
    fn load_cases_with_patterns_without_loads_and_loads_in_no_case() {
        let mut m = examples::get("lbend").unwrap();
        if let Recipe::Sum { pats, .. } = &mut m.cases[0].recipe {
            pats.push(2);
        }
        m.loads.push(Load { id: 900, node: m.elements[0].to, f: [0.0, -10.0, 0.0], m: [0.0; 3], pattern: 3 });
        let l = preflight(&m);
        let i = find(&l, "pattern F2, which has no loads").unwrap();
        assert_eq!((i.group, i.severity), ("cases", "warning"));
        let i = find(&l, "pattern F3 has loads, but no load case").unwrap();
        assert_eq!((i.severity, i.node), ("note", Some(m.elements[0].to)));
        m.cases.clear();
        assert_eq!(find(&preflight(&m), "no load cases").unwrap().severity, "error");
    }

    #[test]
    fn a_nozzle_with_allowables_and_nothing_holding_it() {
        let mut m = examples::get("lbend").unwrap();
        let n = m.elements[0].to;
        m.supports.retain(|s| s.node != n);
        m.nozzles.push(Nozzle { id: 901, node: n, name: "N1".into(), allow: [1000.0, 0.0, 0.0, 0.0], ..Nozzle::default() });
        let l = preflight(&m);
        let i = find(&l, "Nozzle N1 has allowable loads").unwrap();
        assert_eq!((i.group, i.severity, i.node), ("nozzles", "warning", Some(n)));
        m.supports.push(Support { id: 902, node: n, ..Support::default() });
        assert!(find(&preflight(&m), "Nozzle N1 has allowable loads").is_none());
    }

    #[test]
    fn external_pressure_without_chart_factors_and_a_test_without_a_yield() {
        let mut m = examples::get("lbend").unwrap();
        let cid = m.elements[0].cond;
        m.conds.iter_mut().find(|c| c.id == cid).unwrap().p[0] = -0.9e5;
        let l = preflight(&m);
        let i = find(&l, "no chart factors A and B").unwrap();
        assert_eq!((i.group, i.severity), ("other", "warning"));
        assert!(i.element.is_some() && i.text.contains("0.900 bar"));
        assert!(find(&l, "collapse screening is not made").is_none());
        // Chart factors given: no warning; no yield: the screening's and the test's warnings.
        let pid = m.elements[0].pipe;
        m.pipes.iter_mut().find(|p| p.id == pid).unwrap().ug28.b = 50e6;
        let mid = m.elements[0].material;
        m.materials.iter_mut().find(|x| x.id == mid).unwrap().sy.clear();
        m.conds.iter_mut().find(|c| c.id == cid).unwrap().hydro = 30e5;
        let l = preflight(&m);
        assert!(find(&l, "no chart factors").is_none());
        assert_eq!(find(&l, "collapse screening is not made").unwrap().group, "materials");
        assert_eq!(find(&l, "test's yield limits are not checked").unwrap().severity, "warning");
    }

    #[test]
    fn chapter_nine_under_another_code_is_ignored_with_a_note() {
        // A 6" Sch 40 line at 600 bar with Chapter IX set: under the process piping code its walls
        // are by eq. 34a; under the power piping code they are not, and the pre-flight says why.
        let mut m = examples::get("lbend").unwrap();
        let cid = m.elements[0].cond;
        m.conds.iter_mut().find(|c| c.id == cid).unwrap().p[0] = 600e5;
        m.settings.chapter9 = true;
        assert!(find(&preflight(&m), "Chapter IX").is_none());
        let r = crate::solve::analyze(&m).unwrap();
        assert!(!r.walls.is_empty() && r.walls.iter().filter(|w| w.at == "pipe").all(|w| w.chapter9));
        assert!(crate::basis::basis(&m).rows.iter().any(|r| r.topic == "High pressure service" && r.basis.contains("k = 1.155") && r.basis.contains("e^(−k P/S)")));
        m.settings.code = crate::code::PipingCode::Power;
        let l = preflight(&m);
        let i = find(&l, "Chapter IX").unwrap();
        assert_eq!((i.group, i.severity), ("other", "note"));
        assert!(i.text.contains("ignored"));
        let r = crate::solve::analyze(&m).unwrap();
        assert!(!r.walls.is_empty() && r.walls.iter().all(|w| !w.chapter9));
        assert!(!crate::basis::basis(&m).rows.iter().any(|r| r.topic == "High pressure service"));
    }

    #[test]
    fn a_geometry_error_is_critical() {
        let m = examples::get("lbend").unwrap();
        let l = preflight_with(&m, &Err("The loop through node 30 does not close.".into()));
        let i = &l[0];
        assert_eq!((i.group, i.severity, i.node), ("geometry", "error", Some(30)));
        assert_eq!(preflight(&Model::new())[0].severity, "note");
    }
}
