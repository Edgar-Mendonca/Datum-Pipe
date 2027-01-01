//! The load cases: built automatically from the model (and editable), and what each one is made of.
//!
//! - SUS: weight and pressure (W + P1), checked against Sh at the hottest operating case at that
//!   pressure (0.7.25); SUSn for each other pressure.
//! - OPE1–9: weight, temperature, pressure and imposed displacements of each operating case used.
//! - EXP1–9: the range between each operating case and the installed state (OPE − SUS), checked
//!   against the allowable stress range; and the range between every pair of operating cases
//!   (0.7.25; up to 36).
//! - With a cold spring: COLD (W + P1 with the cold spring pulled in, the installed state's loads);
//!   the operating, occasional and hydrotest cases have it too, SUS does not, and EXP is OPE − COLD.
//! - HYD: weight full of water and the hydrotest pressure, when the settings ask for it (0.8.9:
//!   under a pneumatic test, the weight empty, the gas's weight neglected).
//! - With wind or static seismic in the settings: OPE1+WIN (OPE1 with the wind) and OCC WIN, the
//!   range OPE1+WIN − OPE1 (the wind's own effect), checked as occasional; the same for seismic,
//!   and for the relief valves' thrust (OPE1+RV, OCC RV). With the occasional loads in both
//!   directions, also OPE1−WIN and OCC −WIN (and the same for seismic). 0.7.29: the same with
//!   every other operating case used (OPE2+WIN, OCC2 WIN, …).
//! - SUS-OPEn (when asked, with one-way or gapped supports): the sustained case with the supports
//!   as operating case n left them, for every case used.

use crate::model::{CaseKind, Contents, LoadCase, Model, Recipe, HYDRO_P, N_OPE};
use std::collections::HashMap;

/// Which operating cases 1–9 the model uses: a temperature away from the installed one, a pressure,
/// or an imposed displacement.
pub fn used(m: &Model) -> [bool; N_OPE] {
    let mut u = [false; N_OPE];
    for i in 0..N_OPE {
        u[i] = m.conds.iter().any(|c| (c.t[i] - m.settings.ambient).abs() > 1e-6 || c.p[i] != 0.0) || m.supports.iter().any(|s| s.disp[i].iter().any(|v| *v != 0.0));
    }
    // Case 1 is always there, so a cold model still has its operating and sustained cases.
    u[0] = true;
    u
}

/// The recommended load cases for the model (ids are filled in by the caller).
pub fn recommend(m: &Model) -> Vec<LoadCase> {
    let u = used(m);
    let mut out = vec![];
    let mut id = 1_000_000;
    let mut push = |out: &mut Vec<LoadCase>, name: String, kind: CaseKind, recipe: Recipe| {
        id += 1;
        out.push(LoadCase { id, name, kind, recipe, states: 0 });
        id
    };
    // With a cold spring it is pulled in for every case but the sustained ones (their stress is
    // weight and pressure only), and the expansion ranges start from COLD, the installed state with it.
    let cs = m.elements.iter().any(|e| e.cold > 0.0);
    let mut ope = [0u32; N_OPE];
    for i in 0..N_OPE {
        if u[i] {
            let n = i as u8 + 1;
            ope[i] = push(&mut out, format!("OPE{n}"), CaseKind::Ope, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: n, d: n, p: n, wind: false, seis: false, relief: false, neg: false, cs });
        }
    }
    let sus = push(&mut out, "SUS".into(), CaseKind::Sus, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: 0, d: 0, p: 1, wind: false, seis: false, relief: false, neg: false, cs: false });
    // A sustained case for each other case whose pressures differ from case 1's.
    for i in 1..N_OPE {
        if u[i] && m.conds.iter().any(|c| c.p[i] != c.p[0]) {
            let n = i as u8 + 1;
            push(&mut out, format!("SUS{n}"), CaseKind::Sus, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: 0, d: 0, p: n, wind: false, seis: false, relief: false, neg: false, cs: false });
        }
    }
    // With one-way or gapped supports, and when asked: the sustained stress again with the supports
    // as operating case 1 left them (a rest lifted off by the heat carries nothing).
    // 0.7.29: for every operating case used, at its pressure (case 1 only before).
    if m.settings.sus_ope && m.supports.iter().any(|s| s.one_way || s.gap > 0.0) {
        for i in (0..N_OPE).filter(|&i| u[i]) {
            let n = i as u8 + 1;
            let k = push(&mut out, format!("SUS-OPE{n}"), CaseKind::Sus, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: 0, d: 0, p: n, wind: false, seis: false, relief: false, neg: false, cs: false });
            if let Some(c) = out.iter_mut().find(|c| c.id == k) {
                c.states = ope[i];
            }
        }
    }
    let base = if cs { push(&mut out, "COLD".into(), CaseKind::Ope, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: 0, d: 0, p: 1, wind: false, seis: false, relief: false, neg: false, cs: true }) } else { sus };
    for i in 0..N_OPE {
        if u[i] {
            push(&mut out, format!("EXP{}", i + 1), CaseKind::Exp, Recipe::Range { a: ope[i], b: base });
        }
    }
    // The range between every pair of operating cases (0.7.25: with four or more only the hottest
    // and the coldest were taken, but with imposed movements, several lines or one-way supports the
    // largest range can lie between two others; each range is a subtraction, up to 36 of them).
    for i in 0..N_OPE {
        for j in i + 1..N_OPE {
            if u[i] && u[j] {
                push(&mut out, format!("EXP{}–{}", i + 1, j + 1), CaseKind::Exp, Recipe::Range { a: ope[i], b: ope[j] });
            }
        }
    }
    // Occasional loads act with every operating case used (0.7.29: case 1 only, so a hotter case
    // 2 was never checked with them, against its own Sh): the case with them, and the range they
    // add. Case 1's keep their names (OPE1+WIN, OCC WIN); the others are OPEn+WIN and OCCn WIN.
    let s = &m.settings;
    for (on, tag, wind, seis, relief) in [(s.has_wind(), "WIN", true, false, false), (s.seis.iter().any(|v| *v != 0.0), "SEIS", false, true, false), (!m.reliefs.is_empty(), "RV", false, false, true)] {
        if !on {
            continue;
        }
        for i in (0..N_OPE).filter(|&i| u[i]) {
            let n = i as u8 + 1;
            let occ = if n == 1 { "OCC".to_string() } else { format!("OCC{n}") };
            let with = push(&mut out, format!("OPE{n}+{tag}"), CaseKind::Ope, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: n, d: n, p: n, wind, seis, relief, neg: false, cs });
            push(&mut out, format!("{occ} {tag}"), CaseKind::Occ, Recipe::Range { a: with, b: ope[i] });
            // Wind and seismic the other way too, when asked (one-way supports and friction make it differ).
            if s.occ_both && !relief {
                let with = push(&mut out, format!("OPE{n}−{tag}"), CaseKind::Ope, Recipe::Sum { w: true, fill: Contents::Operating, pats: vec![], t: n, d: n, p: n, wind, seis, relief, neg: true, cs });
                push(&mut out, format!("{occ} −{tag}"), CaseKind::Occ, Recipe::Range { a: with, b: ope[i] });
            }
        }
    }
    if m.settings.hydro {
        // A pneumatic test fills the line with gas, whose weight is neglected: the pipe empty.
        let fill = if m.settings.test == crate::pressure::TestKind::Pneumatic { Contents::Empty } else { Contents::Water };
        push(&mut out, "HYD".into(), CaseKind::Hyd, Recipe::Sum { w: true, fill, pats: vec![], t: 0, d: 0, p: HYDRO_P, wind: false, seis: false, relief: false, neg: false, cs });
    }
    out
}

/// Replaces the model's load cases with the recommended ones, keeping the ids of cases with the
/// same name so results and selections stay put.
/// Returns what changed in your combinations (0.7.25: a part whose case is no longer made was
/// dropped without a word).
pub fn rebuild(m: &mut Model) -> Vec<String> {
    let mut notes = vec![];
    let mut new = recommend(m);
    let old: std::collections::HashMap<String, u32> = m.cases.iter().map(|c| (c.name.clone(), c.id)).collect();
    let mut map = std::collections::HashMap::new();
    let mut next = m.next.max(m.max_id() + 1);
    let taken: std::collections::HashSet<u32> = m.elements.iter().map(|x| x.id).chain(m.pipes.iter().map(|x| x.id)).chain(m.materials.iter().map(|x| x.id)).chain(m.conds.iter().map(|x| x.id)).chain(m.supports.iter().map(|x| x.id)).chain(m.nozzles.iter().map(|x| x.id)).chain(m.loads.iter().map(|x| x.id)).collect();
    for c in &mut new {
        let id = match old.get(&c.name) {
            Some(&i) if !taken.contains(&i) => i,
            _ => {
                next += 1;
                next - 1
            }
        };
        map.insert(c.id, id);
        c.id = id;
    }
    for c in &mut new {
        if let Recipe::Range { a, b } = &mut c.recipe {
            *a = map[a];
            *b = map[b];
        }
        if c.states != 0 {
            c.states = map[&c.states];
        }
    }
    // Your combinations (0.7.6) are kept, after the cases: each part found again by its case's
    // name; a combination whose cases are all gone goes too.
    let by_name: HashMap<String, u32> = new.iter().map(|c| (c.name.clone(), c.id)).collect();
    let old_names: HashMap<u32, String> = m.cases.iter().map(|c| (c.id, c.name.clone())).collect();
    let mut kept: Vec<LoadCase> = vec![];
    for c in m.cases.iter().filter(|c| matches!(c.recipe, Recipe::Combo { .. })) {
        let Recipe::Combo { rule, parts } = &c.recipe else { continue };
        let mut lost = vec![];
        let parts: Vec<_> = parts.iter().filter_map(|p| {
            let name = old_names.get(&p.case)?;
            let found = by_name.get(name).copied().or_else(|| kept.iter().find(|k| &k.name == name).map(|k| k.id)).map(|case| crate::model::ComboPart { case, factor: p.factor });
            if found.is_none() {
                lost.push(name.clone());
            }
            found
        }).collect();
        if by_name.contains_key(&c.name) {
            continue;
        }
        if parts.is_empty() {
            notes.push(format!("The combination {} was removed: none of its cases ({}) is made any more.", c.name, lost.join(", ")));
            continue;
        }
        if !lost.is_empty() {
            notes.push(format!("The combination {} lost {} (no longer made): it now combines the rest. Check it in Load Cases.", c.name, lost.join(", ")));
        }
        let id = if taken.contains(&c.id) || new.iter().any(|x| x.id == c.id) {
            next += 1;
            next - 1
        } else {
            c.id
        };
        kept.push(LoadCase { id, name: c.name.clone(), kind: c.kind, recipe: Recipe::Combo { rule: *rule, parts }, states: 0 });
    }
    new.extend(kept);
    m.cases = new;
    m.next = next.max(m.max_id() + 1);
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::K0;

    #[test]
    fn the_hydrotest_case_is_empty_under_a_pneumatic_test() {
        let mut m = crate::examples::get("lbend").unwrap();
        m.settings.hydro = true;
        let fill = |m: &Model| recommend(m).into_iter().find(|c| c.kind == CaseKind::Hyd).map(|c| match c.recipe { Recipe::Sum { fill, p, .. } => (fill, p), _ => panic!() });
        assert_eq!(fill(&m), Some((Contents::Water, HYDRO_P)));
        m.settings.test = crate::pressure::TestKind::Pneumatic;
        assert_eq!(fill(&m), Some((Contents::Empty, HYDRO_P)));
        // And its weight is the empty pipe's: less than the water-filled one.
        rebuild(&mut m);
        let w = |m: &Model| crate::solve::analyze(m).unwrap().cases.iter().find(|c| c.kind == CaseKind::Hyd).unwrap().reactions.iter().map(|r| r.f[1]).sum::<f64>();
        let empty = w(&m);
        m.settings.test = crate::pressure::TestKind::Hydrostatic;
        rebuild(&mut m);
        assert!(w(&m).abs() > empty.abs() * 1.5, "{} {}", w(&m), empty);
    }

    #[test]
    fn cases_follow_the_operating_conditions() {
        let mut m = Model::new();
        let names = |m: &Model| m.cases.iter().map(|c| c.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&m), ["OPE1", "SUS", "EXP1"]);
        m.conds[0].t = crate::model::nine(&[K0 + 250.0, K0 + 120.0], K0 + 21.0);
        m.conds[0].p = crate::model::nine(&[10e5, 10e5], 0.0);
        m.settings.hydro = true;
        rebuild(&mut m);
        assert_eq!(names(&m), ["OPE1", "OPE2", "SUS", "EXP1", "EXP2", "EXP1–2", "HYD"]);
        let ids: Vec<u32> = m.cases.iter().map(|c| c.id).collect();
        rebuild(&mut m);
        assert_eq!(ids, m.cases.iter().map(|c| c.id).collect::<Vec<_>>(), "rebuilding keeps ids");
        assert!(m.check().is_ok(), "{:?}", m.check());
    }

    #[test]
    fn a_file_with_three_operating_cases_opens_with_nine() {
        // The tank example (case 2 settles) with its hydrotest, saved as format 1 would have it:
        // three entries per list and the hydrotest pressure as case 4.
        let mut m = crate::examples::get("tank").unwrap();
        m.settings.hydro = true;
        rebuild(&mut m);
        let mut v: serde_json::Value = serde_json::from_str(&crate::model::to_json(&m)).unwrap();
        v["format"] = 1.into();
        for c in v["conds"].as_array_mut().unwrap() {
            c["t"].as_array_mut().unwrap().truncate(3);
            c["p"].as_array_mut().unwrap().truncate(3);
        }
        for sp in v["supports"].as_array_mut().unwrap() {
            sp["disp"].as_array_mut().unwrap().truncate(3);
        }
        for c in v["cases"].as_array_mut().unwrap() {
            if c["recipe"]["p"] == crate::model::HYDRO_P {
                c["recipe"]["p"] = 4.into();
            }
        }
        let (back, w) = crate::model::from_json(&v.to_string()).unwrap();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(back, m);
        assert!(back.cases.iter().any(|c| c.name == "HYD" && matches!(c.recipe, Recipe::Sum { p: crate::model::HYDRO_P, .. })));
    }

    #[test]
    fn sustained_with_operating_states() {
        use crate::model::{SupKind, Support};
        let mut m = crate::examples::table("t", &[(10, 20, 1.0, 0.0, 0.0)]).m;
        m.conds[0].t[0] = K0 + 250.0;
        m.settings.sus_ope = true;
        rebuild(&mut m);
        // Only with one-way or gapped supports.
        assert!(!m.cases.iter().any(|c| c.name == "SUS-OPE1"));
        m.supports.push(Support { id: 500, node: m.nodes[0].num, kind: SupKind::Rest, one_way: true, ..Default::default() });
        m.next = m.next.max(501);
        rebuild(&mut m);
        let ope = m.cases.iter().find(|c| c.name == "OPE1").unwrap().id;
        let c = m.cases.iter().find(|c| c.name == "SUS-OPE1").expect("SUS-OPE1");
        assert_eq!((c.kind, c.states), (CaseKind::Sus, ope));
        assert!(m.check().is_ok(), "{:?}", m.check());
        // Rebuilt, it still points at OPE1; saved and read back the same.
        rebuild(&mut m);
        assert_eq!(m.cases.iter().find(|c| c.name == "SUS-OPE1").unwrap().states, m.cases.iter().find(|c| c.name == "OPE1").unwrap().id);
        let (back, w) = crate::model::from_json(&crate::model::to_json(&m)).unwrap();
        assert!(w.is_empty() && back == m);
        // States of a case below it, of a range, or on a range are refused.
        let mut bad = m.clone();
        let i = bad.cases.iter().position(|c| c.name == "OPE1").unwrap();
        bad.cases[i].states = bad.cases.iter().find(|c| c.name == "SUS").unwrap().id;
        assert!(bad.check().unwrap_err().contains("support states"));
        let mut bad = m.clone();
        let exp = bad.cases.iter().find(|c| c.name == "EXP1").unwrap().id;
        bad.cases.iter_mut().find(|c| c.name == "SUS-OPE1").unwrap().states = exp;
        assert!(bad.check().is_err());
        // Deleting OPE1 gives SUS-OPE1 its own states back.
        let mut d = crate::doc::Doc::new(m);
        d.m.settings.auto_cases = false;
        d.apply(crate::doc::Op::Delete { ids: vec![ope] }).unwrap();
        assert_eq!(d.m.cases.iter().find(|c| c.name == "SUS-OPE1").unwrap().states, 0);
    }

    #[test]
    fn combinations_are_kept_checked_and_cascaded() {
        use crate::model::{ComboPart, ComboRule};
        let mut m = Model::new();
        m.conds[0].t = crate::model::nine(&[K0 + 250.0, K0 + 120.0], K0 + 21.0);
        rebuild(&mut m);
        let id = |m: &Model, n: &str| m.cases.iter().find(|c| c.name == n).unwrap().id;
        let (sus, ope2) = (id(&m, "SUS"), id(&m, "OPE2"));
        let combo = LoadCase { id: 900, name: "SUS+OPE2".into(), kind: CaseKind::Ope, recipe: Recipe::Combo { rule: ComboRule::Scalar, parts: vec![ComboPart { case: sus, factor: 1.0 }, ComboPart { case: ope2, factor: 1.5 }] }, states: 0 };
        m.cases.push(combo.clone());
        m.next = m.next.max(901);
        assert!(m.check().is_ok(), "{:?}", m.check());
        // Rebuilding the recommended cases keeps the combination, its parts found by name.
        rebuild(&mut m);
        let c = m.cases.iter().find(|c| c.name == "SUS+OPE2").expect("kept");
        assert_eq!(c.recipe, Recipe::Combo { rule: ComboRule::Scalar, parts: vec![ComboPart { case: id(&m, "SUS"), factor: 1.0 }, ComboPart { case: id(&m, "OPE2"), factor: 1.5 }] });
        // OPE2 no longer used: the combination keeps SUS only.
        m.conds[0].t[1] = m.settings.ambient;
        rebuild(&mut m);
        let c = m.cases.iter().find(|c| c.name == "SUS+OPE2").expect("kept with SUS");
        assert!(matches!(&c.recipe, Recipe::Combo { parts, .. } if parts.len() == 1));
        assert!(m.check().is_ok(), "{:?}", m.check());
        // A combination before its cases, of itself, or with no cases is refused.
        let mut bad = m.clone();
        let c = bad.cases.pop().unwrap();
        bad.cases.insert(0, c);
        assert!(bad.check().unwrap_err().contains("must come after"));
        let mut bad = m.clone();
        if let Recipe::Combo { parts, .. } = &mut bad.cases.last_mut().unwrap().recipe { parts.clear(); }
        assert!(bad.check().is_err());
        // Saved and read back the same.
        let (back, w) = crate::model::from_json(&crate::model::to_json(&m)).unwrap();
        assert!(w.is_empty() && back == m);
        // Deleting the case it is made of takes the combination with it.
        let sus = id(&m, "SUS");
        let mut d = crate::doc::Doc::new(m);
        d.apply(crate::doc::Op::Delete { ids: vec![sus] }).unwrap();
        assert!(!d.m.cases.iter().any(|c| c.name == "SUS+OPE2"), "{:?}", d.m.cases);
        // Adding a combination keeps the cases built automatically; changing a case does not.
        let mut d = crate::doc::Doc::new(Model::new());
        assert!(d.m.settings.auto_cases);
        let mut cs = d.m.cases.clone();
        cs.push(LoadCase { id: 0, name: "2 SUS".into(), kind: CaseKind::Ope, recipe: Recipe::Combo { rule: ComboRule::Algebraic, parts: vec![ComboPart { case: id(&d.m, "SUS"), factor: 2.0 }] }, states: 0 });
        d.apply(crate::doc::Op::SetCases { cases: cs.clone() }).unwrap();
        assert!(d.m.settings.auto_cases && d.m.cases.iter().any(|c| c.name == "2 SUS" && c.id != 0));
        cs[0].name = "OPE".into();
        d.apply(crate::doc::Op::SetCases { cases: cs }).unwrap();
        assert!(!d.m.settings.auto_cases);
    }
}
