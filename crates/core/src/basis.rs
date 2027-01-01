//! The basis of an analysis (0.7.27): the code and edition it was calculated for, the equations it
//! used for each check, and where each material's data came from, so the report can say plainly
//! what the results rest on and what was not verified.

use crate::code::PipingCode;
use crate::model::{Material, Model};
use serde::Serialize;

/// One line of the basis: a topic and what the analysis used for it.
#[derive(Clone, Debug, Serialize)]
pub struct Row {
    pub topic: String,
    pub basis: String,
}

/// Where one material's data came from.
#[derive(Clone, Debug, Serialize)]
pub struct MatBasis {
    pub material: u32,
    pub name: String,
    /// The allowable stresses: the source the user gave, or what they are when none was given.
    pub allow: String,
    /// The allowables are the library's typical values, unchanged (not a code's tabulated values).
    pub typical: bool,
    /// The modulus, expansion and density (the material's own note).
    pub other: String,
    /// 0.8.8: where the yield strengths came from ("" = none given).
    pub yield_src: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Basis {
    /// The code, as the report names it, and the edition the user entered ("" = not stated).
    pub code: String,
    pub edition: String,
    pub rows: Vec<Row>,
    pub materials: Vec<MatBasis>,
    /// What the basis leaves unverified, in plain words.
    pub notes: Vec<String>,
}

fn row(topic: &str, basis: impl Into<String>) -> Row {
    Row { topic: topic.into(), basis: basis.into() }
}

/// The library's material of the same name, if this one's allowables are still its typical ones.
fn typical(x: &Material) -> bool {
    crate::library::materials().iter().any(|l| {
        l.name == x.name && l.allow.len() == x.allow.len() && l.allow.iter().zip(&x.allow).all(|(a, b)| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() <= 1e-6 * a[1].abs().max(1.0))
    })
}

pub fn basis(m: &Model) -> Basis {
    let s = &m.settings;
    let code = match s.code {
        PipingCode::Process => "the process piping code (ASME B31.3)",
        PipingCode::Power => "the power piping code (ASME B31.1)",
        PipingCode::European => "the European piping standard (EN 13480-3)",
    };
    let edition = s.edition.trim().to_string();
    let mut rows = vec![row("Code", format!("{code}{}", if edition.is_empty() { ", edition not stated".to_string() } else { format!(", {edition} (as entered)") }))];
    let (sus, range) = match s.code {
        PipingCode::Process => (
            "SL = √((|Fa|/Ap + Sb + Sp)² + (2 St)²), Sb = √((Ii Mi)² + (Io Mo)²)/Z, Ii = 0.75 ii and Io = 0.75 io (at least 1), on the wall less corrosion, against Sh",
            "SE = √((|Fa|/Ap + Sb)² + (2 St)²), Sb = √((ii Mi)² + (io Mo)²)/Z, on the nominal wall",
        ),
        PipingCode::Power | PipingCode::European => (
            "SL = P Do/(4 tn) + |Fa|/A + 0.75 i M/Z (0.75 i at least 1, M with torsion), on the wall less corrosion, against Sh",
            "SE = i Mc/Z (Mc the moment range with torsion), on the nominal wall",
        ),
    };
    rows.push(row("Sustained stress", sus));
    rows.push(row("Displacement stress range", format!("{range}, against SA = f (1.25 Sc + 0.25 Sh){} with f = 6 N^−0.2 (0.15 to 1)", if s.liberal { " plus the unused sustained allowable (liberal)" } else { "" })));
    rows.push(row("Occasional stress", format!("the sustained stress plus the occasional case's, against {} Sh", s.occ_k)));
    rows.push(row(
        "Stress intensification and flexibility",
        "bends h = T R/r², k = 1.65/h, ii = 0.9/h^⅔, io = 0.75/h^⅔; tees by their h, io = 0.9/h^⅔, ii = 0.75 io + 0.25 (each at least 1); reducers 0.5 + 0.01 α √(D2/t2), 1 to 2. These are the h-based expressions from Markl's fatigue tests; editions that take their factors from ASME B31J give other values, mostly at tees",
    ));
    // 0.7.28: your own factors, each with its source.
    let mut own_notes = vec![];
    let own: Vec<String> = m
        .elements
        .iter()
        .filter_map(|e| {
            let o = e.sif.as_ref()?;
            let what = match e.comp {
                crate::model::Comp::Bend { .. } => format!("bend at {}", e.to),
                crate::model::Comp::Tee { .. } => format!("tee at {}", e.to),
                crate::model::Comp::Pipe => format!("point {}", e.to),
                _ => format!("{}–{}", e.from, e.to),
            };
            let v = |l: &str, x: f64| if x > 0.0 { Some(format!("{l} {x}")) } else { None };
            let vals: Vec<String> = [v("ii", o.ii), v("io", o.io), v("k", o.k)].into_iter().flatten().collect();
            if o.source.trim().is_empty() {
                own_notes.push(format!("Your factors at the {what} have no source given."));
            }
            Some(format!("{what}: {} ({})", if vals.is_empty() { "calculated".into() } else { vals.join(", ") }, if o.source.trim().is_empty() { "source not stated".to_string() } else { o.source.trim().to_string() }))
        })
        .collect();
    if !own.is_empty() {
        rows.push(row("Your own factors", format!("{}; they replace the calculated ones there", own.join("; "))));
    }
    rows.push(row(
        "Minimum wall",
        match s.code {
            PipingCode::European => "e = p Do/(2 f z + p), on the wall less mill tolerance and corrosion",
            _ => "t = P D/(2 (S E W + P Y)) (bends with the factor I), on the wall less mill tolerance and corrosion",
        },
    ));
    if s.chapter9 && s.code == PipingCode::Process {
        rows.push(row("High pressure service", format!("Chapter IX: t = D/2 (1 − e^(−k P/S)) with k = {} (K304.1.2 eq. 34a, no outside allowance; check the factor against your code edition), plus corrosion, over (1 − mill), with your own allowables for high pressure service; the stress shown is k P / ln(D/(D − 2T)); bends' intrados not checked", s.k9)));
    } else if s.code == PipingCode::Process {
        rows.push(row("Thick wall", "t ≥ D/6 or P/(S E) > 0.385 (para. 304.1.2(b)): special consideration, not a pass; Lamé's stresses at the bore and outside of the minimum wall (closed ends) are given"));
    }
    let ext = crate::pressure::external(m);
    if !ext.is_empty() {
        rows.push(row("External pressure", format!("vacuum and a jacket's pressure on its core, at the minimum wall: elastic collapse by the von Mises equation between stiffeners (the long tube without), collapse with yield and ovality by the DNV-ST-F101 equations divided by {} (a screening, not a code allowable); the code check of para. 304.1.3 by UG-28(c) only with your chart factors", s.ext_factor)));
    }
    let tests = s.code == PipingCode::Process && m.conds.iter().any(|c| c.hydro > 0.0 && m.elements.iter().any(|e| e.cond == c.id || m.jackets.iter().any(|j| j.id == e.jacket && j.cond == c.id)));
    if tests {
        rows.push(row("Pressure test", format!("{}, at {}: the minimum {} and the limits of para. 345.2.1(a) (hoop yield at the bore by Lamé, the longitudinal yield in the hydrotest case, 1.5 × a flange rating), the given pressure taken at the line's highest point{}", if s.test == crate::pressure::TestKind::Pneumatic { "pneumatic" } else { "hydrostatic" }, if s.test_t > 0.0 { format!("{:.0} °C", s.test_t - crate::model::K0) } else { "the installed temperature".into() }, if s.test == crate::pressure::TestKind::Pneumatic { "1.1 P, the upper limit the lesser of 1.33 P and 0.9 × those limits" } else { "1.5 P ST/S" }, if s.test == crate::pressure::TestKind::Pneumatic { "" } else { " with the water's static head below it" })));
    }
    rows.push(row(
        "Pressure in the stresses",
        format!("bend pressure correction {}; pressure elongation {}", if s.bend_pressure { "on" } else { "off" }, if s.pressure_elongation { "on (operating cases)" } else { "off" }),
    ));
    if m.elements.iter().any(|e| matches!(&e.comp, crate::model::Comp::Bellows(b) if b.joint == crate::model::JointKind::Slip)) {
        rows.push(row("Slip joints", "each slides along its axis against its packing friction, or sticks while the force through it is within that friction; the pressure on its area pushes the pipe apart. A slip joint that sticks carries its pressure thrust in the sleeve, so the anchors see none of it while it sticks; size anchors for thrust plus friction where the joint can slide."));
    }
    rows.push(row("Branch section modulus", if s.branch_ze { "effective, Ze = π r₂² Ts" } else { "of the branch pipe" }));
    if s.modes > 0 {
        let state = if s.modal_state > 0 { format!("one-way supports and gaps as operating case {} left them (open ones add nothing)", s.modal_state) } else { "one-way supports and gaps taken as touching (installed)".to_string() };
        rows.push(row("Natural modes", format!("lumped masses at the points (no rotary inertia), spans too long for the frequencies needed divided for the dynamics only; {state}; friction left out (at supports and in slip joints)")));
    }
    rows.push(row("Elastic modulus", "the installed modulus for every case; the operating support loads are also given at the hot modulus (the thermal part times Em/Ea of the pipe at the support)"));

    let used: std::collections::HashSet<u32> = m.elements.iter().map(|e| e.material).chain(m.jackets.iter().map(|j| j.material)).collect();
    let mut notes = vec![];
    notes.extend(own_notes);
    if edition.is_empty() {
        notes.push("The code edition was not stated (Analysis settings): check the equations above against the edition that applies to the project.".to_string());
    }
    let materials: Vec<MatBasis> = m
        .materials
        .iter()
        .filter(|x| used.contains(&x.id))
        .map(|x| {
            let src = x.allow_source.trim();
            let typ = src.is_empty() && typical(x);
            let allow = if !src.is_empty() {
                format!("{src} (as entered)")
            } else if typ {
                "typical values from the library, min(Su/3, 2Sy/3) of typical strengths: not a code's tabulated values".to_string()
            } else {
                "entered by the user, source not stated".to_string()
            };
            if typ {
                notes.push(format!("The allowable stresses of {} are the library's typical values, not the code's: enter those of your code edition and their source.", x.name));
            } else if src.is_empty() {
                notes.push(format!("The source of the allowable stresses of {} was not stated.", x.name));
            }
            let yield_src = if x.sy.is_empty() { String::new() } else if x.sy_source.trim().is_empty() { "source not stated".into() } else { x.sy_source.trim().to_string() };
            if (tests || !ext.is_empty()) && x.sy.is_empty() {
                notes.push(format!("{} has no yield strength: the checks that need it (external pressure collapse, the test's yield limits) are not made.", x.name));
            } else if (tests || !ext.is_empty()) && x.sy_source.trim() == crate::library::YIELD_SOURCE {
                notes.push(format!("The yield strengths of {} are the library's typical values: enter those of your material specification.", x.name));
            }
            MatBasis { material: x.id, name: x.name.clone(), allow, typical: typ, other: x.source.clone(), yield_src }
        })
        .collect();
    Basis { code: code.into(), edition, rows, materials, notes }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_basis_says_the_edition_and_where_the_allowables_came_from() {
        let mut m = crate::examples::get("lbend").unwrap();
        let b = basis(&m);
        assert!(b.edition.is_empty() && b.notes.iter().any(|n| n.contains("edition was not stated")));
        assert!(b.materials.len() == 1 && b.materials[0].typical, "{:?}", b.materials);
        assert!(b.rows.iter().any(|r| r.topic == "Elastic modulus"));
        // An edition and an edited table: no longer "typical", the source "not stated".
        m.settings.edition = "2022".into();
        m.materials[0].allow[0][1] += 1e6;
        let b = basis(&m);
        assert!(b.rows[0].basis.contains("2022 (as entered)") && !b.notes.iter().any(|n| n.contains("edition")));
        assert!(!b.materials[0].typical && b.materials[0].allow.contains("not stated"));
        // A source given: said as entered, and no note.
        m.materials[0].allow_source = "Owner's table MT-1".into();
        let b = basis(&m);
        assert!(b.materials[0].allow.starts_with("Owner's table MT-1") && b.notes.iter().all(|n| n.contains("yield")), "{:?}", b.notes);
        // 0.8.8: the L-bend has a test pressure, so its typical yields are said, and a source of
        // your own silences that; no yield at all says what is not made.
        assert!(b.rows.iter().any(|r| r.topic == "Pressure test") && b.notes.iter().any(|n| n.contains("typical values")));
        m.materials[0].sy_source = "Mill certificate".into();
        let b = basis(&m);
        assert!(b.notes.is_empty() && b.materials[0].yield_src == "Mill certificate", "{:?}", b.notes);
        m.materials[0].sy.clear();
        assert!(basis(&m).notes.iter().any(|n| n.contains("no yield strength")));
        // 0.8.9: a model with a slip joint says how its thrust reaches the anchors.
        assert!(!b.rows.iter().any(|r| r.topic == "Slip joints"));
        let s = basis(&crate::examples::get("slip").unwrap());
        assert!(s.rows.iter().any(|r| r.topic == "Slip joints" && r.basis.contains("the anchors see none of it while it sticks") && r.basis.contains("thrust plus friction")));
    }
}
