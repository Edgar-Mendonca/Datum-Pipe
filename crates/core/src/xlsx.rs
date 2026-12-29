//! The results as an .xlsx workbook (0.8.6): a first sheet with the model, its hash, the version,
//! the date and the analysis status, then one sheet per table (code stresses, displacements,
//! support loads, the support schedule, design loads, nozzle loads, equipment checks). Each table's
//! first row is its header, with the units; every value is a number cell at full precision in the
//! units the model is shown in, and every text is a text cell: nothing is ever written as a
//! formula, so a name starting with = + - @ stays text.
//!
//! The sheets are built as plain data first (`sheets`), so what they hold is tested before the
//! workbook is written (`workbook`, with rust_xlsxwriter).

use crate::model::Model;
use crate::solve::{CaseResult, Results};
use crate::units;

/// A cell: text, a number (SI already converted to the display unit), or empty.
#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    T(String),
    N(f64),
    E,
}

#[derive(Clone, Debug)]
pub struct Sheet {
    pub name: String,
    /// Row 0 is the header.
    pub rows: Vec<Vec<Cell>>,
}

/// What the window adds: the analysis status as the status strip shows it, the draft reasons, the
/// date, the cases for the per-case tables and the tables chosen.
#[derive(Clone, Debug, Default, serde::Deserialize)]
#[serde(default)]
pub struct Info {
    pub status: String,
    pub why: Vec<String>,
    pub date: String,
    pub cases: Vec<u32>,
    /// "stress", "disp", "support", "schedule", "design", "nozzle", "equipment"; empty = all.
    pub sheets: Vec<String>,
}

pub const SHEETS: [(&str, &str, &str); 7] = [
    ("stress", "Code stresses", "The code stress at every checked point of the chosen cases, its allowable and ratio."),
    ("disp", "Displacements", "The movement and rotation of every node in the chosen cases."),
    ("support", "Support loads", "What each support puts on the pipe in the chosen cases (global axes, Y up): the steel carries the same the other way."),
    ("schedule", "Support schedule", "The loads on the steel (what the pipe puts on each support: the support loads with the sign reversed, global axes, Y up; FY negative is down) in every design case, and the governing cases: each listed with all six components of that one case."),
    ("design", "Design loads", "Each support's largest and smallest force and moment over the design cases, each from its own case (on the pipe, as in the support loads): not one load that acts at once."),
    ("nozzle", "Nozzle loads", "What the pipe puts on each nozzle in the chosen cases, in the nozzle's axes (a along it, b and c across)."),
    ("equipment", "Equipment checks", "Each machine's nozzle loads in the machine's axes (x along the shaft, y up, z across), signed, and every check with its allowable, ratio and result, in every case that checks it."),
];

struct U {
    t: Vec<units::Shown>,
}

impl U {
    fn row(&self, q: &str) -> Option<&units::Shown> {
        self.t.iter().find(|s| s.q == q)
    }
    fn n(&self, q: &str, v: f64) -> Cell {
        Cell::N(self.row(q).map_or(v, |s| v / s.factor - s.offset))
    }
    fn l(&self, q: &str) -> String {
        self.row(q).map_or(String::new(), |s| s.label.clone())
    }
    /// A header with its unit: "FX (kN)".
    fn h(&self, name: &str, q: &str) -> Cell {
        let l = self.l(q);
        Cell::T(if l.is_empty() { name.to_string() } else { format!("{name} ({l})") })
    }
}

fn t(s: impl Into<String>) -> Cell {
    Cell::T(s.into())
}
fn hs(names: &[&str]) -> Vec<Cell> {
    names.iter().map(|x| t(*x)).collect()
}

fn not_valid(c: &CaseResult) -> bool {
    c.status == "not settled"
}
fn verdict(c: &CaseResult, pass: Option<bool>) -> String {
    if not_valid(c) {
        "NOT VALID".into()
    } else {
        match pass { Some(true) => "PASS".into(), Some(false) => "FAIL".into(), None => String::new() }
    }
}
fn case_name(r: &Results, id: u32) -> String {
    r.cases.iter().find(|c| c.id == id).map_or(String::new(), |c| if not_valid(c) { format!("{} (NOT VALID)", c.name) } else { c.name.clone() })
}
const F6: [&str; 6] = ["FX", "FY", "FZ", "MX", "MY", "MZ"];
fn h6(u: &U) -> Vec<Cell> {
    F6.iter().enumerate().map(|(k, n)| u.h(n, if k < 3 { "force" } else { "moment" })).collect()
}
fn v6(u: &U, f: &[f64; 6]) -> Vec<Cell> {
    (0..6).map(|k| u.n(if k < 3 { "force" } else { "moment" }, f[k])).collect()
}

/// Every sheet of the workbook, as data.
pub fn sheets(m: &Model, r: &Results, info: &Info) -> Vec<Sheet> {
    let u = U { t: units::shown(m.units == "US") };
    let want = |k: &str| info.sheets.is_empty() || info.sheets.iter().any(|s| s == k);
    let chosen: Vec<&CaseResult> = if info.cases.is_empty() { r.cases.iter().collect() } else { r.cases.iter().filter(|c| info.cases.contains(&c.id)).collect() };
    let tag = |id: u32| m.supports.iter().find(|s| s.id == id).map_or(String::new(), |s| s.tag.clone());
    let kind = |id: u32| m.supports.iter().find(|s| s.id == id).map_or(String::new(), crate::schedule::kind_label);
    let zname = |id: u32| m.nozzles.iter().find(|z| z.id == id).map_or(String::new(), |z| z.name.clone());
    let el = |id: u32| m.elements.iter().find(|e| e.id == id).map_or(String::new(), |e| format!("{}–{}", e.from, e.to));
    let cn = |c: &CaseResult| if not_valid(c) { format!("{} (NOT VALID)", c.name) } else { c.name.clone() };
    let mut out = vec![];

    // The first sheet: what the workbook is of.
    let mut a = vec![hs(&["Item", "Value"])];
    let mut kv = |k: &str, v: Cell| a.push(vec![t(k), v]);
    kv("Model", t(m.name.clone()));
    if !m.project.project.is_empty() {
        kv("Project", t(m.project.project.clone()));
    }
    if !m.project.line.is_empty() {
        kv("Line", t(m.project.line.clone()));
    }
    let hash = crate::model::model_hash(m);
    kv("Model hash", t(hash.clone()));
    kv("Results calculated from model", t(if r.model_hash == hash { format!("{} (they match)", r.model_hash) } else { format!("{} (they do not match)", r.model_hash) }));
    kv("Datum Pipe", t(r.version));
    kv("Date", t(info.date.clone()));
    kv("Units", t(if m.units == "US" { "US (as the model is shown)" } else { "SI (as the model is shown)" }));
    kv("Analysis status", t(info.status.clone()));
    kv("Report", t(if info.why.is_empty() { "Not a draft".to_string() } else { "DRAFT".to_string() }));
    for w in &info.why {
        kv("Why it is a draft", t(w.clone()));
    }
    kv("Load cases in the per-case sheets", t(chosen.iter().map(|c| cn(c)).collect::<Vec<_>>().join(", ")));
    kv("Design cases (schedule, design loads)", t(r.schedule_cases.iter().map(|id| case_name(r, *id)).collect::<Vec<_>>().join(", ")));
    for c in chosen.iter().filter(|c| not_valid(c)) {
        kv("Not valid", t(format!("{}: the one-way and gapped supports and friction did not settle, so its results are not valid and none of its checks is a pass.", c.name)));
    }
    for (k, name, what) in SHEETS {
        if want(k) {
            kv(&format!("Sheet: {name}"), t(what));
        }
    }
    out.push(Sheet { name: "Analysis".into(), rows: a });

    if want("stress") {
        let mut s = vec![vec![t("Case"), t("Point"), t("Element"), u.h("Along", "coord"), u.h("Stress", "stress"), u.h("Allowable", "stress"), t("Ratio"), t("Result"), t("SIF in-plane"), t("SIF out-of-plane")]];
        for c in &chosen {
            for x in &c.stresses {
                let sg = &r.geom.segs[x.seg];
                let label = if x.end == 2 { format!("{}–{}", r.geom.points[sg.a].label, r.geom.points[sg.b].label) } else { r.geom.points[x.point].label.clone() };
                s.push(vec![t(cn(c)), t(label), t(el(sg.element)), u.n("coord", x.at), u.n("stress", x.stress), u.n("stress", x.allow), Cell::N(x.ratio), t(verdict(c, Some(x.pass))), Cell::N(x.ii), Cell::N(x.io)]);
            }
        }
        for x in &r.unchecked {
            s.push(vec![t(x.cases.join(", ")), t("NOT CHECKED"), t(el(x.element)), Cell::E, Cell::E, Cell::E, Cell::E, t(x.reason.clone())]);
        }
        out.push(Sheet { name: "Code stresses".into(), rows: s });
    }
    if want("disp") {
        let mut s = vec![vec![t("Case"), t("Node"), u.h("DX", "disp"), u.h("DY", "disp"), u.h("DZ", "disp"), u.h("RX", "rot"), u.h("RY", "rot"), u.h("RZ", "rot")]];
        let mut nodes: Vec<(&u32, &usize)> = r.geom.node_point.iter().collect();
        nodes.sort();
        for c in &chosen {
            for (n, &pt) in &nodes {
                let d = c.disp[pt];
                let mut row = vec![t(cn(c)), Cell::N(**n as f64)];
                row.extend((0..6).map(|k| u.n(if k < 3 { "disp" } else { "rot" }, d[k])));
                s.push(row);
            }
        }
        out.push(Sheet { name: "Displacements".into(), rows: s });
    }
    if want("support") {
        let mut h = hs(&["Case", "Support", "Node", "Kind"]);
        h.extend(h6(&u));
        let mut s = vec![h];
        for c in &chosen {
            for x in &c.reactions {
                let mut row = vec![t(cn(c)), t(tag(x.support)), Cell::N(x.node as f64), t(kind(x.support))];
                row.extend(v6(&u, &x.f));
                s.push(row);
            }
        }
        out.push(Sheet { name: "Support loads".into(), rows: s });
    }
    if want("schedule") {
        let mut h = vec![t("Support"), t("Node"), t("Kind"), u.h("X", "coord"), u.h("Y", "coord"), u.h("Z", "coord"), t("Pipe direction"), t("Listed as"), t("Case"), t("Governing value")];
        h.extend(F6.iter().enumerate().map(|(k, n)| u.h(&format!("{n} on the steel"), if k < 3 { "force" } else { "moment" })));
        h.extend([t("Contact"), u.h("Movement", "disp"), u.h("Gap", "disp"), t("Friction"), u.h("Friction force", "force"), t("μ")]);
        let mut s = vec![h];
        for x in &r.schedule {
            let axis = x.axis.map_or("not one direction (pipes meet at an angle)".to_string(), |a| format!("({:.4}, {:.4}, {:.4})", a[0], a[1], a[2]));
            let lines = x.governs.iter().map(|g| (governs_word(g.what), Some((g.what, g.value)), &g.load)).chain(x.loads.iter().map(|l| ("Case", None, l)));
            for (what, val, l) in lines {
                let mut row = vec![t(x.tag.clone()), Cell::N(x.node as f64), t(x.kind.clone()), u.n("coord", x.at[0]), u.n("coord", x.at[1]), u.n("coord", x.at[2]), t(axis.clone()), t(what), t(case_name(r, l.case))];
                row.push(val.map_or(Cell::E, |(w, v)| u.n(if w == "moment" { "moment" } else { "force" }, v)));
                row.extend(v6(&u, &l.f));
                row.push(t(l.contact));
                row.push(if l.contact.is_empty() { Cell::E } else { u.n("disp", l.movement) });
                row.push(if l.contact.is_empty() || l.gap <= 0.0 { Cell::E } else { u.n("disp", l.gap) });
                row.push(t(l.friction));
                row.push(if l.friction.is_empty() { Cell::E } else { u.n("force", l.friction_force) });
                row.push(if l.friction.is_empty() { Cell::E } else { Cell::N(l.mu) });
                s.push(row);
            }
        }
        out.push(Sheet { name: "Support schedule".into(), rows: s });
    }
    if want("design") {
        let mut s = vec![hs(&["Support", "Node", "Load", "Largest", "Case", "Smallest", "Case"])];
        for d in &r.design {
            for (k, n) in F6.iter().enumerate() {
                let q = if k < 3 { "force" } else { "moment" };
                s.push(vec![t(tag(d.support)), Cell::N(d.node as f64), u.h(n, q), u.n(q, d.max[k]), t(case_name(r, d.max_case[k])), u.n(q, d.min[k]), t(case_name(r, d.min_case[k]))]);
            }
            s.push(vec![t(tag(d.support)), Cell::N(d.node as f64), u.h("Resultant force", "force"), u.n("force", d.force), t(case_name(r, d.force_case)), Cell::E, Cell::E]);
            s.push(vec![t(tag(d.support)), Cell::N(d.node as f64), u.h("Resultant moment", "moment"), u.n("moment", d.moment), t(case_name(r, d.moment_case)), Cell::E, Cell::E]);
        }
        out.push(Sheet { name: "Design loads".into(), rows: s });
    }
    if want("nozzle") {
        let mut s = vec![vec![t("Case"), t("Nozzle"), t("Node"), u.h("Fa", "force"), u.h("Fb", "force"), u.h("Fc", "force"), u.h("Ma (torsion)", "moment"), u.h("Mb", "moment"), u.h("Mc", "moment"), u.h("Shear", "force"), u.h("Bending", "moment"), t("Ratio axial"), t("Ratio shear"), t("Ratio torsion"), t("Ratio bending"), t("Result")]];
        for c in &chosen {
            for z in &c.nozzles {
                let allows = m.nozzles.iter().find(|n| n.id == z.nozzle).is_some_and(|n| n.allow.iter().any(|v| *v > 0.0));
                let res = if z.pass.is_none() && allows && !(c.spectrum && c.kind == crate::model::CaseKind::Ope) && !not_valid(c) { "NOT CHECKED".to_string() } else { verdict(c, z.pass) };
                let mut row = vec![t(cn(c)), t(zname(z.nozzle)), Cell::N(z.node as f64)];
                row.extend(v6(&u, &z.local));
                row.extend([u.n("force", z.shear), u.n("moment", z.bending)]);
                row.extend(z.ratios.iter().map(|x| if *x > 0.0 { Cell::N(*x) } else { Cell::E }));
                row.push(t(res));
                s.push(row);
            }
        }
        out.push(Sheet { name: "Nozzle loads".into(), rows: s });
    }
    if want("equipment") {
        let mut h = hs(&["Equipment", "Kind", "Case", "Governs", "Row", "Nozzle", "Node"]);
        h.extend([u.h("X", "coord"), u.h("Y", "coord"), u.h("Z", "coord")]);
        h.extend(F6.iter().enumerate().map(|(k, n)| u.h(&format!("{n} machine axes"), if k < 3 { "force" } else { "moment" })));
        h.extend(hs(&["Axes", "Check", "Value", "Allowable", "Unit", "Ratio", "Result", "Source or reason"]));
        let mut s = vec![h];
        let width = s[0].len();
        for q in &r.machines {
            let kind = format!("{:?}", q.kind).to_lowercase();
            let overall = match q.pass { Some(true) => "PASS", Some(false) => "FAIL", None => "NOT CHECKED" };
            let mut row = vec![t(q.name.clone()), t(kind.clone()), t(case_name(r, q.governs)), t("governing case"), t("Machine")];
            row.extend(std::iter::repeat_n(Cell::E, 12));
            row.extend([Cell::E, Cell::E, Cell::E, Cell::E, if q.governs != 0 { Cell::N(q.ratio) } else { Cell::E }, t(overall), t(q.why.join(" "))]);
            s.push(row);
            for c in r.cases.iter().filter(|c| q.cases.contains(&c.id)) {
                let e = &c.equipment[q.index];
                let gov = if c.id == q.governs { "governs" } else { "" };
                let ax = e.axes;
                let axes = format!("x ({:.4}, {:.4}, {:.4}), y ({:.4}, {:.4}, {:.4}), z ({:.4}, {:.4}, {:.4})", ax[0][0], ax[0][1], ax[0][2], ax[1][0], ax[1][1], ax[1][2], ax[2][0], ax[2][1], ax[2][2]);
                for n in &e.nozzles {
                    let mut row = vec![t(q.name.clone()), t(kind.clone()), t(cn(c)), t(gov), t("Nozzle loads"), t(n.name.clone()), Cell::N(n.node as f64), u.n("coord", n.at[0]), u.n("coord", n.at[1]), u.n("coord", n.at[2])];
                    row.extend(v6(&u, &n.f));
                    row.extend([t(format!("nozzle axis ({:.4}, {:.4}, {:.4}); machine {axes}", n.axis[0], n.axis[1], n.axis[2])), Cell::E, Cell::E, Cell::E, Cell::E, Cell::N(n.ratio), Cell::E, Cell::E]);
                    s.push(row);
                }
                if let Some(k) = &e.combined {
                    let mut row = vec![t(q.name.clone()), t(kind.clone()), t(cn(c)), t(gov), t("All nozzles at the reference"), t(k.name.clone()), Cell::E, u.n("coord", k.at[0]), u.n("coord", k.at[1]), u.n("coord", k.at[2])];
                    row.extend(v6(&u, &k.f));
                    row.extend([t(format!("machine {axes}")), Cell::E, Cell::E, Cell::E, Cell::E, Cell::N(k.ratio), Cell::E, Cell::E]);
                    s.push(row);
                }
                for x in &e.rows {
                    let (unit, val, allow) = match x.unit {
                        "N" => (u.l("force"), u.n("force", x.value), u.n("force", x.allow)),
                        "N·m" => (u.l("moment"), u.n("moment", x.value), u.n("moment", x.allow)),
                        other => (other.to_string(), Cell::N(x.value), Cell::N(x.allow)),
                    };
                    let pass = if not_valid(c) { "NOT VALID" } else { match x.pass { Some(true) => "PASS", Some(false) => "FAIL", None => "NOT CHECKED" } };
                    let mut row = vec![t(q.name.clone()), t(kind.clone()), t(cn(c)), t(gov), t("Check"), t(if x.nozzle == 0 { "All nozzles".to_string() } else { zname(x.nozzle) }), Cell::E];
                    row.extend(std::iter::repeat_n(Cell::E, 10));
                    row.extend([t(x.what.clone()), val, allow, t(unit), Cell::N(x.ratio), t(pass), t(e.source.clone())]);
                    s.push(row);
                }
                for x in &e.missing {
                    let mut row = vec![t(q.name.clone()), t(kind.clone()), t(cn(c)), t(gov), t("Not checked")];
                    row.extend(std::iter::repeat_n(Cell::E, 12));
                    row.extend([Cell::E, Cell::E, Cell::E, Cell::E, Cell::E, t("NOT CHECKED"), t(x.clone())]);
                    s.push(row);
                }
            }
        }
        debug_assert!(s.iter().all(|r| r.len() == width));
        out.push(Sheet { name: "Equipment checks".into(), rows: s });
    }
    out
}

fn governs_word(w: &str) -> &'static str {
    match w {
        "down" => "Governs: largest load down",
        "uplift" => "Governs: largest uplift",
        "horizontal" => "Governs: largest horizontal load",
        "axial" => "Governs: largest load along the pipe",
        _ => "Governs: largest moment",
    }
}

/// The workbook's bytes: each sheet with its header row in bold and frozen, numbers as numbers and
/// text as text (never a formula).
pub fn workbook(sheets: &[Sheet]) -> Result<Vec<u8>, String> {
    use rust_xlsxwriter::{Format, Workbook};
    let e = |x: rust_xlsxwriter::XlsxError| format!("Could not write the workbook: {x}");
    let mut wb = Workbook::new();
    let bold = Format::new().set_bold();
    for s in sheets {
        let ws = wb.add_worksheet();
        ws.set_name(&s.name).map_err(e)?;
        for (i, row) in s.rows.iter().enumerate() {
            for (j, c) in row.iter().enumerate() {
                let (ri, cj) = (i as u32, j as u16);
                match c {
                    Cell::T(x) if i == 0 => ws.write_string_with_format(ri, cj, x, &bold).map(|_| ()),
                    Cell::T(x) => ws.write_string(ri, cj, x).map(|_| ()),
                    Cell::N(v) if v.is_finite() => ws.write_number(ri, cj, *v).map(|_| ()),
                    Cell::N(v) => ws.write_string(ri, cj, if v.is_nan() { "not a number" } else if *v > 0.0 { "infinite" } else { "−infinite" }).map(|_| ()),
                    Cell::E => Ok(()),
                }
                .map_err(e)?;
            }
        }
        ws.set_freeze_panes(1, 0).map_err(e)?;
        let cols = s.rows.iter().map(|r| r.len()).max().unwrap_or(0);
        for j in 0..cols {
            let w = s.rows.iter().take(200).filter_map(|r| match r.get(j) { Some(Cell::T(x)) => Some(x.chars().count().min(60) as f64), Some(Cell::N(_)) => Some(12.0), _ => None }).fold(8.0, f64::max);
            ws.set_column_width(j as u16, w + 1.0).map_err(e)?;
        }
    }
    wb.save_to_buffer().map_err(e)
}

/// The bytes as a data URL, for the window's save dialog.
pub fn data_url(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(bytes.len() * 4 / 3 + 80);
    s.push_str("data:application/vnd.openxmlformats-officedocument.spreadsheetml.sheet;base64,");
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            s.push(if k <= c.len() { A[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

/// The whole workbook for a model and its results.
pub fn export(m: &Model, r: &Results, info: &Info) -> Result<Vec<u8>, String> {
    workbook(&sheets(m, r, info))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn read(bytes: &[u8]) -> std::collections::HashMap<String, String> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip");
        (0..z.len()).map(|i| {
            let mut f = z.by_index(i).unwrap();
            let mut s = String::new();
            f.read_to_string(&mut s).unwrap();
            (f.name().unwrap().to_string(), s)
        }).collect()
    }

    #[test]
    fn the_steam_lines_workbook_holds_every_table() {
        let mut m = crate::examples::get("steam").unwrap();
        // A support tag that would be a formula if written as one.
        m.supports[0].tag = "=1+1".into();
        let r = crate::solve::analyze(&m).unwrap();
        let info = Info { status: "Completed · 3 checks fail".into(), why: vec!["a reason".into()], date: "2026-12-29 10:00".into(), ..Default::default() };
        let sh = sheets(&m, &r, &info);
        let names: Vec<&str> = sh.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Analysis", "Code stresses", "Displacements", "Support loads", "Support schedule", "Design loads", "Nozzle loads", "Equipment checks"]);
        // The first sheet: the model, its hash, the version, the date and the status.
        let a = &sh[0].rows;
        let val = |k: &str| a.iter().find(|r| r[0] == Cell::T(k.into())).map(|r| r[1].clone());
        assert_eq!(val("Model hash"), Some(Cell::T(crate::model::model_hash(&m))));
        assert!(matches!(val("Results calculated from model"), Some(Cell::T(x)) if x.contains("they match")));
        assert_eq!(val("Datum Pipe"), Some(Cell::T(env!("CARGO_PKG_VERSION").into())));
        assert_eq!(val("Analysis status"), Some(Cell::T("Completed · 3 checks fail".into())));
        assert_eq!(val("Report"), Some(Cell::T("DRAFT".into())));
        // Support loads: in the SI display unit, at full precision, the header with the unit.
        let si = units::shown(false);
        let force = si.iter().find(|s| s.q == "force").unwrap();
        let kn = force.factor;
        let sl = &sh[3].rows;
        assert_eq!(sl[0][4], Cell::T(format!("FX ({})", force.label)));
        let c0 = &r.cases[0];
        let x0 = c0.reactions.iter().find(|x| x.f[1].abs() > 1.0 && x.f[1].fract() != 0.0).unwrap();
        let row = sl.iter().find(|row| row[0] == Cell::T(c0.name.clone()) && row[2] == Cell::N(x0.node as f64)).unwrap();
        assert_eq!(row[5], Cell::N(x0.f[1] / kn));
        // The schedule's governing rows: the whole case's load on the steel, the reaction reversed.
        let sc = &sh[4].rows;
        let g = &r.schedule.iter().find(|x| !x.governs.is_empty()).unwrap();
        let gv = &g.governs[0];
        let row = sc.iter().find(|row| row[7] == Cell::T(governs_word(gv.what).into()) && row[1] == Cell::N(g.node as f64) && row[0] == Cell::T(g.tag.clone())).unwrap();
        let reac = r.cases.iter().find(|c| c.id == gv.load.case).unwrap().reactions.iter().find(|x| x.support == g.support).unwrap();
        assert_eq!(row[10], Cell::N((-reac.f[0] + 0.0) / kn));
        assert_eq!(row[11], Cell::N((-reac.f[1] + 0.0) / kn));
        // The equipment sheet: the turbine's governing case and its checks.
        let eq = &sh[7].rows;
        assert!(eq.iter().any(|r| r[3] == Cell::T("governing case".into()) && r[0] == Cell::T("T-301".into())));
        assert!(eq.iter().any(|r| r[4] == Cell::T("Check".into()) && matches!(&r[17], Cell::T(x) if x.contains("3F + 1M"))));

        // Written and read back: the sheets are in the workbook, the header row bold, numbers as
        // numbers at full precision and the "=1+1" tag as text (a shared string), never a formula.
        let bytes = workbook(&sh).unwrap();
        let parts = read(&bytes);
        let wbx = &parts["xl/workbook.xml"];
        assert!(names.iter().all(|n| wbx.contains(&format!("name=\"{n}\""))), "{wbx}");
        let all: String = parts.iter().filter(|(k, _)| k.starts_with("xl/worksheets/")).map(|(_, v)| v.as_str()).collect();
        assert!(!all.contains("<f>"), "a formula was written");
        assert!(parts["xl/sharedStrings.xml"].contains("=1+1"));
        let s4 = &parts["xl/worksheets/sheet4.xml"];
        assert!(s4.contains(&format!("<v>{}</v>", x0.f[1] / kn)), "the full-precision value is not in the sheet");
        assert!(data_url(&bytes).starts_with("data:application/vnd.openxmlformats-officedocument.spreadsheetml.sheet;base64,UEsD"));
    }

    #[test]
    fn chosen_sheets_and_us_units() {
        let mut m = crate::examples::get("lbend").unwrap();
        m.units = "US".into();
        let r = crate::solve::analyze(&m).unwrap();
        let id = r.cases[0].id;
        let sh = sheets(&m, &r, &Info { sheets: vec!["support".into()], cases: vec![id], ..Default::default() });
        assert_eq!(sh.len(), 2);
        assert_eq!(sh[1].rows[0][4], Cell::T("FX (lbf)".into()));
        assert!(sh[1].rows[1..].iter().all(|row| row[0] == Cell::T(r.cases[0].name.clone())));
        let x = &r.cases[0].reactions[0];
        assert_eq!(sh[1].rows[1][5], Cell::N(x.f[1] / units::shown(true).iter().find(|s| s.q == "force").unwrap().factor));
    }

    #[test]
    fn base64() {
        let d = |b: &[u8]| data_url(b).split_once(',').unwrap().1.to_string();
        assert_eq!(d(b""), "");
        assert_eq!(d(b"f"), "Zg==");
        assert_eq!(d(b"fo"), "Zm8=");
        assert_eq!(d(b"foo"), "Zm9v");
        assert_eq!(d(b"foobar"), "Zm9vYmFy");
    }
}
