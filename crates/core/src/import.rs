//! Import of plain-text piping component files (.pcf): the component list design tools write for
//! a pipeline, each component with its end points and bore. Coordinates in the file have X east,
//! Y north and Z up; Datum Pipe has Y up and Z south, so (x, y, z) becomes (x, z, −y).
//!
//! What is read: pipes; elbows and bends (their corner point and the radius from the tangent
//! length); tees and olets (a tee at the centre point); reducers (concentric or eccentric, as
//! concentric); valves, flanges and other in-line items (rigid, with their weight); supports (a
//! rest unless the name says anchor, guide or stop). Anything else with end points is read as
//! pipe and listed in the warnings. Pipes are nominal sizes of the library at Std wall; materials,
//! conditions and supports are for the user to check.
//!
//! 0.8.7: the import also gives its reconciliation (`Reconcile`): the counts of each kind of part
//! in the file and in the model, the pipe length in each, every change from the file with its line,
//! and what the file does not carry. The window shows it as a preview before the model is made.

use crate::geom::bend_radius;
use crate::model::{BendKind, Comp, Element, Model, Node, Pipe, RigidKind, SupKind, Support, TeeKind};
use serde::Serialize;
use std::collections::HashMap;

type P3 = [f64; 3];

/// Nominal bore in millimetres → the nominal size (0.7.21: 22" and the sizes over 24" were missing,
/// so a 30" header took the size of the part before it).
const MM_NPS: &[(f64, &str)] = &[
    (15.0, "1/2"), (20.0, "3/4"), (25.0, "1"), (32.0, "1-1/4"), (40.0, "1-1/2"), (50.0, "2"), (65.0, "2-1/2"), (80.0, "3"), (90.0, "3-1/2"),
    (100.0, "4"), (125.0, "5"), (150.0, "6"), (200.0, "8"), (250.0, "10"), (300.0, "12"), (350.0, "14"), (400.0, "16"), (450.0, "18"), (500.0, "20"), (550.0, "22"), (600.0, "24"),
    (650.0, "26"), (700.0, "28"), (750.0, "30"), (800.0, "32"), (850.0, "34"), (900.0, "36"), (1000.0, "40"), (1050.0, "42"), (1200.0, "48"),
];

/// A size's outside diameter (m): the library's, or for the sizes over 24" the nominal size itself
/// (from 14" up the outside diameter is the size in inches).
fn od_of(nps: &str) -> f64 {
    crate::library::pipe(nps, "STD").map(|x| x.0).unwrap_or_else(|| crate::library::nps_inches(nps).unwrap_or(6.0) * 0.0254)
}

/// A file's bore → a nominal size, and how it was matched: 0 exactly (within 3 %), 1 as an outside
/// diameter (within 1 %), 2 the nearest size (within 15 %).
fn size_of(bore: f64, inch: bool) -> Option<(&'static str, u8)> {
    if !(bore > 0.0 && bore.is_finite()) {
        return None;
    }
    let mm = if inch { bore * 25.4 } else { bore };
    // In an inch file the bore is the nominal size in inches.
    let nominal = |x: &(f64, &str)| if inch { crate::library::nps_inches(x.1).unwrap_or(0.0) * 25.4 } else { x.0 };
    let near = |f: &dyn Fn(&(f64, &str)) -> f64, tol: f64| MM_NPS.iter().min_by(|a, b| (f(a) - mm).abs().total_cmp(&(f(b) - mm).abs())).filter(|x| (f(x) - mm).abs() <= tol * f(x)).map(|x| x.1);
    near(&nominal, 0.03).map(|n| (n, 0)).or_else(|| near(&|x| od_of(x.1) * 1000.0, 0.01).map(|n| (n, 1))).or_else(|| near(&nominal, 0.15).map(|n| (n, 2)))
}

/// A support's kind from its name and key: whole words, so "STANCHION" and "BRANCH SHOE" are not
/// anchors (0.7.21); springs and hangers come back as hangers to be sized.
fn support_kind(label: &str) -> SupKind {
    let words: Vec<&str> = label.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let any = |f: &dyn Fn(&str) -> bool| words.iter().any(|w| f(w));
    if any(&|w| matches!(w, "ANC" | "ANCH" | "ANCHOR" | "ANCHORED" | "ANCHORS")) {
        SupKind::Anchor
    } else if any(&|w| w.starts_with("SPRING") || w.starts_with("HANGER") || w == "CONSTANT" || w == "SPR" || w == "VS" || w == "CS") {
        SupKind::Hanger { k: 0.0, cold: 0.0 }
    } else if any(&|w| w.starts_with("GUI")) {
        SupKind::Guide
    } else if any(&|w| w.contains("STOP") || w.starts_with("LST")) {
        SupKind::Linestop
    } else {
        SupKind::Rest
    }
}

struct Component {
    kind: String,
    /// The file's line the component starts on (from 1).
    line: usize,
    attrs: Vec<(String, Vec<String>)>,
}

impl Component {
    fn all(&self, key: &str) -> Vec<&Vec<String>> {
        self.attrs.iter().filter(|a| a.0 == key).map(|a| &a.1).collect()
    }
    fn first(&self, key: &str) -> Option<&Vec<String>> {
        self.attrs.iter().find(|a| a.0 == key).map(|a| &a.1)
    }
    fn text(&self, key: &str) -> String {
        self.first(key).map(|v| v.join(" ")).unwrap_or_default()
    }
    /// "VALVE at line 12".
    fn at(&self) -> String {
        format!("{} at line {}", self.kind, self.line)
    }
}

/// One row of the import's counts (0.8.7): how many of one kind of part the file has and how many
/// the model has. `file` is None where the file has no count to set beside the model's (elements:
/// an elbow becomes two, a tee three, and a support inside a pipe splits it).
#[derive(Clone, Debug, Serialize)]
pub struct Count {
    pub what: &'static str,
    pub file: Option<usize>,
    pub model: usize,
    pub differs: bool,
}

/// One thing the import did that differs from the file, or that the file does not give (0.8.7):
/// its group ("Left out", "Sizes", …), the line of the file it is about (0: the whole file) and
/// what was done, in words.
#[derive(Clone, Debug, Serialize)]
pub struct Change {
    pub group: &'static str,
    pub line: usize,
    pub text: String,
}

/// The import's reconciliation (0.8.7): what was read against what was built, and every change.
/// `changes` are the differences from what the file says (parts left out or read as another part,
/// bores taken as a size, ends joined, parts combined or split, approximations); `assumed` is what
/// the file does not carry and the import filled in (wall thickness, material, conditions, the
/// support kinds read from their names).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Reconcile {
    pub components: usize,
    pub counts: Vec<Count>,
    /// The pipe's total centre-line length in the file and in the model (m).
    pub length_file: f64,
    pub length_model: f64,
    pub length_differs: bool,
    pub changes: Vec<Change>,
    pub assumed: Vec<Change>,
}

/// What the import made of the file, besides the model: everything it could not read as given.
pub struct Imported {
    pub model: Model,
    /// Every change and the missing supports, in words (`report.changes` and the supports note).
    pub warnings: Vec<String>,
    pub components: usize,
    pub report: Reconcile,
}

fn num(s: &str) -> Option<f64> {
    s.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn len(a: P3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn dot(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// "PIPE at line 5", or "lines 5, 9 and 12" for several.
fn at_lines(at: &[(String, usize)]) -> String {
    match at {
        [(k, l)] => format!("{k} at line {l}"),
        _ => {
            let ls: Vec<String> = at.iter().take(6).map(|x| x.1.to_string()).collect();
            let more = if at.len() > 6 { format!(" and {} more", at.len() - 6) } else { String::new() };
            format!("lines {}{more}", ls.join(", "))
        }
    }
}

/// A number as the file would write it: no trailing zeros.
fn short(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

const BENDS: &[&str] = &["ELBOW", "BEND", "PULLED-BEND"];
const OLETS: &[&str] = &["OLET", "WELDOLET", "SOCKOLET", "THREDOLET"];
fn is_tee(k: &str) -> bool {
    k == "TEE" || k.starts_with("TEE-") || k == "CROSS"
}
fn is_support(k: &str) -> bool {
    k.starts_with("SUPPORT")
}
fn is_other_rigid(k: &str) -> bool {
    k.starts_with("INSTRUMENT") || k.starts_with("FILTER") || k.starts_with("TRAP") || k.starts_with("MISC")
}

/// Read a piping component file into a new model, with its reconciliation.
pub fn pcf(text: &str) -> Result<Imported, String> {
    // ---------------------------------------------------------------- the lines
    let mut header: Vec<(String, Vec<String>)> = vec![];
    let mut comps: Vec<Component> = vec![];
    for (i, raw) in text.lines().enumerate() {
        if raw.trim().is_empty() {
            continue;
        }
        let indented = raw.starts_with(' ') || raw.starts_with('\t');
        let mut words = raw.split_whitespace().map(|w| w.to_string());
        let key = words.next().unwrap_or_default().to_uppercase();
        let rest: Vec<String> = words.collect();
        if indented {
            match comps.last_mut() {
                Some(c) => c.attrs.push((key, rest)),
                None => header.push((key, rest)),
            }
        } else if key.contains("UNITS") || key.ends_with("-FILES") || key == "PIPELINE-REFERENCE" || key.starts_with("PROJECT") || key.starts_with("AREA") || key.starts_with("DATE") || key.starts_with("REVISION") {
            header.push((key, rest));
        } else {
            comps.push(Component { kind: key, line: i + 1, attrs: vec![] });
        }
    }
    let head = |k: &str| header.iter().find(|h| h.0 == k).map(|h| h.1.join(" ").to_uppercase());
    let inch = |v: Option<String>| v.is_some_and(|s| s.starts_with("INCH"));
    // Millimetres, inches or metres (0.7.21: metres were read as millimetres).
    let (coord, cunit) = match head("UNITS-CO-ORDS") {
        Some(u) if u.starts_with("INCH") => (0.0254, "in"),
        Some(u) if u.starts_with("MET") || u == "M" => (1.0, "m"),
        _ => (0.001, "mm"),
    };
    let bore_in = inch(head("UNITS-BORE"));
    let lbs = head("UNITS-WEIGHT").is_some_and(|s| s.starts_with("LB"));
    let name = header.iter().find(|h| h.0 == "PIPELINE-REFERENCE").map(|h| h.1.join(" ")).filter(|s| !s.is_empty()).unwrap_or_else(|| "Imported piping".into());
    if !comps.iter().any(|c| c.first("END-POINT").is_some() || c.first("CENTRE-POINT").is_some() || c.first("CO-ORDS").is_some()) {
        return Err("This file has no piping components with coordinates: is it a piping component file (.pcf)?".into());
    }

    // ---------------------------------------------------------------- points, bores and nodes
    let mut changes: Vec<Change> = vec![];
    let mut assumed: Vec<Change> = vec![];
    let say = |v: &mut Vec<Change>, group: &'static str, line: usize, text: String| v.push(Change { group, line, text });
    if head("UNITS-CO-ORDS").is_none() {
        say(&mut changes, "Units", 0, "The file gives no UNITS-CO-ORDS line: coordinates read in millimetres.".into());
    }
    if head("UNITS-BORE").is_none() {
        say(&mut changes, "Units", 0, "The file gives no UNITS-BORE line: bores read in millimetres.".into());
    }
    if head("UNITS-WEIGHT").is_none() && comps.iter().any(|c| c.first("WEIGHT").is_some()) {
        say(&mut changes, "Units", 0, "The file gives no UNITS-WEIGHT line: weights read in kilograms.".into());
    }
    let point = |v: &[String]| -> Option<(P3, f64)> {
        let (x, y, z) = (num(v.first()?)?, num(v.get(1)?)?, num(v.get(2)?)?);
        let bore = v.get(3).and_then(|b| num(b)).unwrap_or(0.0);
        Some(([x * coord, z * coord, -y * coord], bore))
    };
    // A point in the file's own axes and units, for the messages.
    let fpt = |p: P3| format!("({}, {}, {}) {cunit}", short(p[0] / coord), short(-p[2] / coord), short(p[1] / coord));
    let mut nodes: Vec<P3> = vec![];
    let node_at = |p: P3, nodes: &mut Vec<P3>| -> usize {
        if let Some(i) = nodes.iter().position(|q| len(sub(*q, p)) < 1e-3) {
            return i;
        }
        nodes.push(p);
        nodes.len() - 1
    };
    // Each bore not taken as given, said once with every component it is on (in file order).
    let sizes: std::cell::RefCell<Vec<(String, Vec<(String, usize)>)>> = Default::default();
    let unit = if bore_in { "\"" } else { " mm" };
    let nominal_of = |n: &str| if bore_in { crate::library::nps_inches(n).unwrap_or(0.0) } else { MM_NPS.iter().find(|x| x.1 == n).map_or(0.0, |x| x.0) };
    // The size of a bore, or `fallback` (the size before it) when none matches; None: 6" is used.
    let nps_of = |bore: f64, c: &Component, fallback: Option<&'static str>| -> Option<&'static str> {
        let r = size_of(bore, bore_in);
        let b = short(bore);
        let fb = match fallback { Some(f) => format!("the size before it, {f}\", is used"), None => "no size comes before it, so 6\" is used".into() };
        let key = match r {
            Some((n, 0)) if (nominal_of(n) - bore).abs() > 1e-9 * bore.abs().max(1.0) => Some(format!("Bore {b}{unit} ({{at}}): taken as the nominal size {n}\" ({}{unit}).", short(nominal_of(n)))),
            Some((n, 1)) => Some(format!("Bore {b}{unit} ({{at}}): not a nominal size; read as an outside diameter: {n}\" ({:.1} mm).", od_of(n) * 1000.0)),
            Some((n, 2)) => Some(format!("Bore {b}{unit} ({{at}}): no size within 3 %: the nearest, {n}\" ({}{unit}), is used.", short(nominal_of(n)))),
            None if bore > 0.0 => Some(format!("Bore {b}{unit} ({{at}}): no pipe size matches it: {fb}.")),
            None => Some(format!("No bore given ({{at}}): {fb}.")),
            _ => None,
        };
        if let Some(k) = key {
            let mut s = sizes.borrow_mut();
            let at = (c.kind.clone(), c.line);
            match s.iter_mut().find(|x| x.0 == k) {
                Some(x) => if !x.1.contains(&at) { x.1.push(at) },
                None => s.push((k, vec![at])),
            }
        }
        r.map(|x| x.0).or(fallback)
    };

    // A straight piece between two nodes, with what sits on it and the component it came from.
    struct Piece {
        a: usize,
        b: usize,
        nps: Option<&'static str>,
        to_nps: Option<&'static str>,
        rigid: Option<(RigidKind, f64)>,
        src: usize,
    }
    let mut pieces: Vec<Piece> = vec![];
    let mut bends: Vec<(usize, f64, usize)> = vec![];
    let mut tees: Vec<(usize, TeeKind, usize)> = vec![];
    let mut sups: Vec<(usize, SupKind, String, usize)> = vec![];
    // Components with no coordinates, by kind (said once a kind).
    let mut unread: Vec<(String, Vec<(String, usize)>)> = vec![];
    let mut last_nps: Option<&'static str> = None;
    // The file's own counts: connection points (end and branch points) and the centre-line length.
    let mut ends_file: Vec<(P3, usize)> = vec![];
    let mut length_file = 0.0;
    for (ci, c) in comps.iter().enumerate() {
        let ends: Vec<(P3, f64)> = c.all("END-POINT").iter().filter_map(|v| point(v)).collect();
        let centre = c.first("CENTRE-POINT").and_then(|v| point(v));
        let branch = c.first("BRANCH1-POINT").and_then(|v| point(v));
        let branch2 = c.first("BRANCH2-POINT").and_then(|v| point(v));
        let weight = c.first("WEIGHT").and_then(|v| v.first()).and_then(|w| num(w)).map(|w| if lbs { w * 0.453_592_37 } else { w });
        let k = c.kind.as_str();
        if !is_support(k) {
            for p in ends.iter().chain(branch.iter()).chain(branch2.iter()) {
                match ends_file.iter_mut().find(|q| len(sub(q.0, p.0)) < 1e-3) {
                    Some(q) => q.1 += 1,
                    None => ends_file.push((p.0, 1)),
                }
            }
            length_file += match (ends.len(), centre) {
                (2, Some((cp, _))) if BENDS.contains(&k) || is_tee(k) => len(sub(cp, ends[0].0)) + len(sub(ends[1].0, cp)) + branch.iter().chain(branch2.iter()).map(|b| len(sub(b.0, cp))).sum::<f64>(),
                (2, _) => len(sub(ends[1].0, ends[0].0)),
                (_, Some((cp, _))) => branch.iter().chain(branch2.iter()).map(|b| len(sub(b.0, cp))).sum::<f64>() + ends.iter().map(|e| len(sub(e.0, cp))).sum::<f64>(),
                _ => 0.0,
            };
        }
        let mut nps = |b: f64| { let n = nps_of(b, c, last_nps); if n.is_some() { last_nps = n; } n };
        match k {
            _ if is_support(k) => {
                let Some((p, _)) = c.first("CO-ORDS").and_then(|v| point(v)) else {
                    say(&mut changes, "Left out", c.line, format!("{}: no coordinates that can be read: left out.", c.at()));
                    continue;
                };
                let label = format!("{} {}", c.text("SKEY"), c.text("NAME")).to_uppercase();
                let kind = support_kind(&label);
                let n = node_at(p, &mut nodes);
                sups.push((n, kind, c.text("NAME"), ci));
            }
            _ if BENDS.contains(&k) && ends.len() == 2 && centre.is_some() => {
                let corner = centre.unwrap().0;
                let (u, v) = (sub(corner, ends[0].0), sub(ends[1].0, corner));
                let (lu, lv) = (len(u), len(v));
                let cos = if lu * lv > 0.0 { dot(u, v) / (lu * lv) } else { 1.0 };
                let n0 = nps(ends[0].1);
                let (a, m, b) = (node_at(ends[0].0, &mut nodes), node_at(corner, &mut nodes), node_at(ends[1].0, &mut nodes));
                if cos > 0.9999 || lu < 1e-6 || lv < 1e-6 {
                    say(&mut changes, "Read as another part", c.line, format!("{}: its ends and centre point are in line: read as straight pipe.", c.at()));
                    pieces.push(Piece { a, b, nps: n0, to_nps: None, rigid: None, src: ci });
                } else {
                    // The radius from the shorter tangent (0.7.21: from their mean, a file's rounding left
                    // one leg too short for the bend, and the whole model would not build).
                    let half = 0.5 * cos.clamp(-1.0, 1.0).acos();
                    if (lu - lv).abs() > 1e-4 {
                        say(&mut changes, "Bends and tees", c.line, format!("{}: tangents of {} and {} {cunit}: the radius is taken from the shorter.", c.at(), short(lu / coord), short(lv / coord)));
                    }
                    bends.push((m, lu.min(lv) / half.tan(), ci));
                    pieces.push(Piece { a, b: m, nps: n0, to_nps: None, rigid: None, src: ci });
                    pieces.push(Piece { a: m, b, nps: n0, to_nps: None, rigid: None, src: ci });
                }
            }
            _ if is_tee(k) && ends.len() == 2 && centre.is_some() => {
                let ctr = centre.unwrap().0;
                let n0 = nps(ends[0].1);
                let m = node_at(ctr, &mut nodes);
                for e in &ends {
                    let a = node_at(e.0, &mut nodes);
                    pieces.push(Piece { a, b: m, nps: n0, to_nps: None, rigid: None, src: ci });
                }
                if let Some((bp, bb)) = branch {
                    let b = node_at(bp, &mut nodes);
                    pieces.push(Piece { a: m, b, nps: nps_of(bb, c, n0), to_nps: None, rigid: None, src: ci });
                } else {
                    say(&mut changes, "Bends and tees", c.line, format!("{}: no branch point: the tee is at its centre with no branch from it.", c.at()));
                }
                // A cross's second branch (0.7.21: it was left out without a word).
                if let Some((bp, bb)) = branch2 {
                    let b = node_at(bp, &mut nodes);
                    pieces.push(Piece { a: m, b, nps: nps_of(bb, c, n0), to_nps: None, rigid: None, src: ci });
                    say(&mut changes, "Bends and tees", c.line, format!("{}: read as a tee with both branches; check its stress intensification.", c.at()));
                }
                tees.push((m, if k == "TEE-SET-ON" { TeeKind::Fabricated } else { TeeKind::Welding }, ci));
            }
            _ if OLETS.contains(&k) && centre.is_some() && branch.is_some() => {
                let (ctr, (bp, bb)) = (centre.unwrap().0, branch.unwrap());
                let (m, b) = (node_at(ctr, &mut nodes), node_at(bp, &mut nodes));
                pieces.push(Piece { a: m, b, nps: nps_of(bb, c, last_nps), to_nps: None, rigid: None, src: ci });
                say(&mut changes, "Bends and tees", c.line, format!("{}: modelled as a fabricated tee; check its stress intensification.", c.at()));
                tees.push((m, TeeKind::Fabricated, ci));
            }
            _ if k.starts_with("REDUCER") && ends.len() == 2 => {
                let (a, b) = (node_at(ends[0].0, &mut nodes), node_at(ends[1].0, &mut nodes));
                let n0 = nps(ends[0].1);
                let n1 = nps_of(ends[1].1, c, None);
                if n1.is_some() {
                    last_nps = n1;
                }
                let to = n1.filter(|x| Some(*x) != n0);
                if to.is_none() {
                    say(&mut changes, "Reducers", c.line, format!("{}: both ends take the same size ({}\"): read as pipe.", c.at(), n0.unwrap_or("6")));
                } else if k.contains("ECC") {
                    say(&mut changes, "Reducers", c.line, format!("{}: an eccentric reducer, modelled as concentric (along the line between its ends).", c.at()));
                }
                pieces.push(Piece { a, b, nps: n0, to_nps: to, rigid: None, src: ci });
            }
            _ if ends.len() == 2 => {
                let (a, b) = (node_at(ends[0].0, &mut nodes), node_at(ends[1].0, &mut nodes));
                let n0 = nps(ends[0].1);
                let rigid = if k.starts_with("VALVE") {
                    Some(RigidKind::Valve)
                } else if k.starts_with("FLANGE") {
                    Some(RigidKind::Flange)
                } else if k.starts_with("PIPE") || matches!(k, "COUPLING" | "UNION" | "GASKET" | "WELD" | "BOLT") {
                    None
                } else if is_other_rigid(k) {
                    Some(RigidKind::Rigid)
                } else {
                    let why = if BENDS.contains(&k) { "an elbow with no centre point" } else if is_tee(k) || OLETS.contains(&k) { "a tee or olet with no centre or branch point" } else { "a component type the import does not know" };
                    say(&mut changes, "Read as another part", c.line, format!("{}: {why}, read as plain pipe between its two ends.", c.at()));
                    None
                };
                if rigid.is_some() && weight.is_none() {
                    say(&mut changes, "Weights", c.line, format!("{}: no weight given: a rigid part with no weight of its own.", c.at()));
                }
                pieces.push(Piece { a, b, nps: n0, to_nps: None, rigid: rigid.map(|r| (r, weight.unwrap_or(0.0))), src: ci });
            }
            _ if !ends.is_empty() || centre.is_some() => {
                let known = k.starts_with("PIPE") || k.starts_with("VALVE") || k.starts_with("FLANGE") || k.starts_with("REDUCER") || BENDS.contains(&k) || is_tee(k) || OLETS.contains(&k) || is_other_rigid(k);
                let why = if known { "not enough end, centre or branch points could be read" } else { "a component type the import does not know, without two end points" };
                say(&mut changes, "Left out", c.line, format!("{}: {why}: left out.", c.at()));
            }
            _ => match unread.iter_mut().find(|u| u.0 == c.kind) {
                Some(u) => u.1.push((c.kind.clone(), c.line)),
                None => unread.push((c.kind.clone(), vec![(c.kind.clone(), c.line)])),
            },
        }
    }
    for (k, at) in &unread {
        say(&mut changes, "Left out", at[0].1, format!("{k} ({}): no coordinates, not read.", at_lines(at).trim_start_matches(&format!("{k} at "))));
    }
    for (k, at) in sizes.borrow().iter() {
        say(&mut changes, "Sizes", at[0].1, k.replace("{at}", &at_lines(at)));
    }
    // Ends left a little apart by the file's rounding are joined (0.7.21: a gap of over 1 mm cut
    // the line in two without a word): an end that only one piece reaches, within 6 mm of another
    // point, is moved onto it.
    {
        let mut count = vec![0usize; nodes.len()];
        for p in &pieces {
            count[p.a] += 1;
            count[p.b] += 1;
        }
        let mut moved: HashMap<usize, usize> = HashMap::new();
        for i in 0..nodes.len() {
            if count[i] != 1 || moved.contains_key(&i) {
                continue;
            }
            let near = (0..nodes.len()).filter(|&j| j != i && count[j] > 0 && !moved.contains_key(&j)).map(|j| (j, len(sub(nodes[j], nodes[i])))).filter(|x| x.1 < 6e-3).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((j, d)) = near {
                let mine = pieces.iter().find(|p| p.a == i || p.b == i).map(|p| p.src);
                let other = pieces.iter().find(|p| p.a == j || p.b == j).map(|p| p.src);
                let (Some(mine), Some(other)) = (mine, other) else { continue };
                let (cm, co) = (&comps[mine], &comps[other]);
                say(&mut changes, "Joined", cm.line, format!("The end of {} at {} was moved {} mm to join {} at {}.", cm.at(), fpt(nodes[i]), short(d * 1e3), co.at(), fpt(nodes[j])));
                moved.insert(i, j);
            }
        }
        for p in &mut pieces {
            p.a = *moved.get(&p.a).unwrap_or(&p.a);
            p.b = *moved.get(&p.b).unwrap_or(&p.b);
        }
        for s in &mut sups {
            s.0 = *moved.get(&s.0).unwrap_or(&s.0);
        }
        for b in &mut bends {
            b.0 = *moved.get(&b.0).unwrap_or(&b.0);
        }
        for t in &mut tees {
            t.0 = *moved.get(&t.0).unwrap_or(&t.0);
        }
    }
    // Zero-length pieces (a gasket at one point) are dropped; supports and olets on a piece split it.
    pieces.retain(|p| {
        let keep = p.a != p.b && len(sub(nodes[p.b], nodes[p.a])) >= 1e-4;
        if !keep {
            let c = &comps[p.src];
            changes.push(Change { group: "Left out", line: c.line, text: format!("{}: no length (its ends are at one point): left out.", c.at()) });
        }
        keep
    });
    // Two parts on the same two points (a flange and an instrument over one length) are one
    // element, rigid with both weights (0.7.21: the import stopped on "two elements between nodes").
    let mut k = 0;
    while k < pieces.len() {
        let (a, b) = (pieces[k].a.min(pieces[k].b), pieces[k].a.max(pieces[k].b));
        if let Some(j) = (0..k).find(|&j| pieces[j].a.min(pieces[j].b) == a && pieces[j].a.max(pieces[j].b) == b) {
            let p = pieces.remove(k);
            let q = &mut pieces[j];
            q.rigid = match (q.rigid, p.rigid) {
                (Some((kq, wq)), Some((_, wp))) => Some((kq, wq + wp)),
                (None, Some(r)) => Some(r),
                (r, None) => r,
            };
            let (cq, cp) = (&comps[q.src], &comps[p.src]);
            let what = match q.rigid { Some((_, w)) => format!("one rigid element with both weights ({} kg)", short(w)), None => "one element".into() };
            changes.push(Change { group: "Combined", line: cp.line, text: format!("{} and {} lie between the same two points: {what}.", cq.at(), cp.at()) });
        } else {
            k += 1;
        }
    }
    let splits: Vec<usize> = sups.iter().map(|s| s.0).chain(tees.iter().map(|t| t.0)).collect();
    // A point inside a piece always splits it, even when another piece (an olet's branch) already
    // starts there (found by the 0.2.0 review: the branch was left unconnected).
    for (si, &n) in splits.iter().enumerate() {
        let touches = pieces.iter().any(|p| p.a == n || p.b == n);
        let q = nodes[n];
        if let Some(i) = pieces.iter().position(|p| {
            let (a, b) = (nodes[p.a], nodes[p.b]);
            let d = sub(b, a);
            let t = dot(sub(q, a), d) / dot(d, d);
            t > 1e-6 && t < 1.0 - 1e-6 && len(sub(q, [a[0] + d[0] * t, a[1] + d[1] * t, a[2] + d[2] * t])) < 1e-3 && p.to_nps.is_none()
        }) {
            // The two parts take the piece's place, so the table keeps the file's order (0.7.21).
            let p = pieces.remove(i);
            let share = len(sub(q, nodes[p.a])) / len(sub(nodes[p.b], nodes[p.a])).max(1e-12);
            if p.rigid.is_some() {
                let c = &comps[p.src];
                changes.push(Change { group: "Split", line: c.line, text: format!("{}: a support or branch at {} lies on it: two rigid elements, its weight shared by length.", c.at(), fpt(q)) });
            }
            pieces.insert(i, Piece { a: n, b: p.b, nps: p.nps, to_nps: None, rigid: p.rigid.map(|r| (r.0, r.1 * (1.0 - share))), src: p.src });
            pieces.insert(i, Piece { a: p.a, b: n, nps: p.nps, to_nps: None, rigid: p.rigid.map(|r| (r.0, r.1 * share)), src: p.src });
        } else if !touches {
            let c = &comps[if si < sups.len() { sups[si].3 } else { tees[si - sups.len()].2 }];
            changes.push(Change { group: "Left out", line: c.line, text: format!("{}: at {}, not on the piping: left out.", c.at(), fpt(q)) });
        }
    }
    if pieces.is_empty() {
        return Err("No piping could be read from this file.".into());
    }

    // ---------------------------------------------------------------- the model
    let mut m = Model::new();
    m.name = name.clone();
    m.notes = format!("Imported from a piping component file: {} components. Check the pipe schedules (Std wall), the material, the line conditions and the supports.", comps.len());
    m.elements.clear();
    m.nodes.clear();
    m.supports.clear();
    let mut next = m.next.max(m.max_id() + 1);
    let mut id = || { next += 1; next - 1 };
    // One pipe per nominal size, at Std wall.
    let base = m.pipes[0].clone();
    m.pipes.clear();
    let mut pipe_of: HashMap<&'static str, u32> = HashMap::new();
    let mut get_pipe = |nps: Option<&'static str>, m: &mut Model, id: &mut dyn FnMut() -> u32| -> u32 {
        let key = nps.unwrap_or("6");
        if let Some(&p) = pipe_of.get(key) {
            return p;
        }
        let pid = id();
        let mut p = Pipe::std(pid, key, "STD");
        if crate::library::pipe(key, "STD").is_none() {
            // Over 24": the outside diameter is the size, with the 3/8" standard wall.
            p.od = od_of(key);
            p.wall = 0.375 * 0.0254;
            p.name = format!("{key}\" Sch STD");
        }
        p.corrosion = base.corrosion;
        p.mill = base.mill;
        p.fluid_rho = base.fluid_rho;
        m.pipes.push(p);
        pipe_of.insert(key, pid);
        pid
    };
    let num_of = |i: usize| 10 * (i as u32 + 1);
    let (mat, cond) = (m.materials[0].id, m.conds[0].id);
    for p in &pieces {
        let pipe = get_pipe(p.nps, &mut m, &mut id);
        let comp = match (p.to_nps, p.rigid) {
            (Some(t), _) => Comp::Reducer { to: get_pipe(Some(t), &mut m, &mut id) },
            (None, Some((rigid, mass))) => Comp::Rigid { rigid, mass },
            _ => Comp::Pipe,
        };
        let d = sub(nodes[p.b], nodes[p.a]);
        m.elements.push(Element { id: id(), from: num_of(p.a), to: num_of(p.b), d, pipe, material: mat, cond, comp, ..Default::default() });
    }
    // Bends and tees go on an element ending at their node (turned round if need be).
    let mark = |n: usize, comp: Comp, m: &mut Model| -> bool {
        let num = num_of(n);
        let i = m.elements.iter().position(|e| e.to == num && e.comp == Comp::Pipe).or_else(|| m.elements.iter().position(|e| e.from == num && e.comp == Comp::Pipe));
        let Some(i) = i else { return false };
        let e = &mut m.elements[i];
        if e.from == num {
            std::mem::swap(&mut e.from, &mut e.to);
            e.d = [-e.d[0], -e.d[1], -e.d[2]];
        }
        e.comp = comp;
        true
    };
    for &(n, r, ci) in &bends {
        if !mark(n, Comp::Bend { bend: BendKind::Custom, r }, &mut m) {
            say(&mut changes, "Bends and tees", comps[ci].line, format!("{}: the bend at node {} could not be placed (no plain pipe ends there): left as straight pipe.", comps[ci].at(), num_of(n)));
        }
    }
    for &(n, kind, ci) in &tees {
        if !mark(n, Comp::Tee { tee: kind, pad: 0.0 }, &mut m) {
            say(&mut changes, "Bends and tees", comps[ci].line, format!("{}: the tee at node {} could not be placed (no plain pipe ends there): no tee there.", comps[ci].at(), num_of(n)));
        }
    }
    let used: std::collections::HashSet<u32> = m.elements.iter().flat_map(|e| [e.from, e.to]).collect();
    for (i, p) in nodes.iter().enumerate() {
        if used.contains(&num_of(i)) {
            m.nodes.push(Node { num: num_of(i), x: p[0], y: p[1], z: p[2] });
        }
    }
    // The support kinds read from their names, said once a kind.
    let mut kinds: Vec<(&'static str, Vec<String>)> = vec![];
    for (n, kind, tag, ci) in &sups {
        if used.contains(&num_of(*n)) {
            let one_way = *kind == SupKind::Rest;
            m.supports.push(Support { id: id(), node: num_of(*n), kind: kind.clone(), tag: tag.clone(), one_way, ..Default::default() });
            let w = match kind { SupKind::Anchor => "anchors", SupKind::Guide => "guides", SupKind::Linestop => "line stops", SupKind::Hanger { .. } => "spring hangers, to be sized by the analysis", _ => "one-way rests (the name gives no other kind)" };
            let t = if tag.is_empty() { format!("line {}", comps[*ci].line) } else { tag.clone() };
            match kinds.iter_mut().find(|x| x.0 == w) {
                Some(x) => x.1.push(t),
                None => kinds.push((w, vec![t])),
            }
        }
    }
    m.next = next;
    // Every bend needs room on both of its elements: report the ones that do not fit.
    for e in &m.elements {
        if let Comp::Bend { bend, r } = &e.comp {
            let r = bend_radius(&m, *bend, *r, e.pipe);
            if r <= 0.0 || !r.is_finite() {
                say(&mut changes, "Bends and tees", 0, format!("The bend at node {} has no usable radius.", e.to));
            }
        }
    }
    crate::cases::rebuild(&mut m);
    m.fix_ids();
    m.layout()?;
    m.check().map_err(|e| format!("The imported piping is not a valid model: {e}"))?;

    // ---------------------------------------------------------------- what the file does not give
    for p in &m.pipes {
        say(&mut assumed, "Not in the file", 0, format!("{}\" pipe: no schedule in the file, {} wall ({} mm) assumed.", p.nps, if crate::library::pipe(&p.nps, "STD").is_some() { "Std" } else { "3/8\"" }, short(p.wall * 1000.0)));
    }
    say(&mut assumed, "Not in the file", 0, format!("Material: {} for every element (the file's materials are not read).", m.materials[0].name));
    say(&mut assumed, "Not in the file", 0, format!("Line conditions: \"{}\" for every element, at the installed temperature and no pressure: set the temperatures and pressures.", m.conds[0].name));
    for (w, tags) in &kinds {
        let shown: Vec<&str> = tags.iter().take(8).map(|s| s.as_str()).collect();
        let more = if tags.len() > 8 { format!(" and {} more", tags.len() - 8) } else { String::new() };
        say(&mut assumed, "Supports", 0, format!("{} read as {w} from their names: {}{more}.", tags.len(), shown.join(", ")));
    }
    if m.supports.is_empty() {
        say(&mut assumed, "Supports", 0, "The file has no supports: add anchors and supports before analysing.".into());
    }

    // ---------------------------------------------------------------- the counts
    let fc = |f: &dyn Fn(&str) -> bool| comps.iter().filter(|c| f(&c.kind)).count();
    let mc = |f: &dyn Fn(&Comp) -> bool| m.elements.iter().filter(|e| f(&e.comp)).count();
    let row = |what: &'static str, file: usize, model: usize| Count { what, file: Some(file), model, differs: file != model };
    let mut touch: HashMap<u32, usize> = HashMap::new();
    for e in &m.elements {
        *touch.entry(e.from).or_default() += 1;
        *touch.entry(e.to).or_default() += 1;
    }
    let counts = vec![
        Count { what: "Elements", file: None, model: m.elements.len(), differs: false },
        row("Elbows and bends", fc(&|k| BENDS.contains(&k)), mc(&|c| matches!(c, Comp::Bend { .. }))),
        row("Tees, crosses and olets", fc(&|k| is_tee(k) || OLETS.contains(&k)), mc(&|c| matches!(c, Comp::Tee { .. }))),
        row("Reducers", fc(&|k| k.starts_with("REDUCER")), mc(&|c| matches!(c, Comp::Reducer { .. }))),
        row("Valves", fc(&|k| k.starts_with("VALVE")), mc(&|c| matches!(c, Comp::Rigid { rigid: RigidKind::Valve, .. }))),
        row("Flanges", fc(&|k| k.starts_with("FLANGE")), mc(&|c| matches!(c, Comp::Rigid { rigid: RigidKind::Flange, .. }))),
        row("Other in-line items", fc(&is_other_rigid), mc(&|c| matches!(c, Comp::Rigid { rigid: RigidKind::Rigid, .. }))),
        row("Supports", fc(&is_support), m.supports.len()),
        row("Open ends", ends_file.iter().filter(|e| e.1 == 1).count(), touch.values().filter(|&&n| n == 1).count()),
    ];
    let length_model: f64 = m.elements.iter().map(|e| len(e.d)).sum();
    changes.sort_by_key(|c| c.line);
    let mut warnings: Vec<String> = changes.iter().map(|c| c.text.clone()).collect();
    if m.supports.is_empty() {
        warnings.push("The file has no supports: add anchors and supports before analysing.".into());
    }
    let report = Reconcile { components: comps.len(), counts, length_file, length_model, length_differs: (length_file - length_model).abs() > 5e-4, changes, assumed };
    Ok(Imported { model: m, warnings, components: comps.len(), report })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small file as design tools write it: 6" line, east 3 m, an elbow turning north, a tee with
    /// a 4" branch up, a reducer to 4", a valve, and supports.
    const SAMPLE: &str = "UNITS-BORE MM
UNITS-CO-ORDS MM
UNITS-WEIGHT KGS
PIPELINE-REFERENCE 6-P-101
PIPE
    END-POINT 0.0 0.0 1000.0 150
    END-POINT 3000.0 0.0 1000.0 150
ELBOW
    END-POINT 3000.0 0.0 1000.0 150
    END-POINT 3228.6 228.6 1000.0 150
    CENTRE-POINT 3228.6 0.0 1000.0
    SKEY ELBW
PIPE
    END-POINT 3228.6 228.6 1000.0 150
    END-POINT 3228.6 2000.0 1000.0 150
TEE
    END-POINT 3228.6 2000.0 1000.0 150
    END-POINT 3228.6 2300.0 1000.0 150
    CENTRE-POINT 3228.6 2150.0 1000.0
    BRANCH1-POINT 3228.6 2150.0 1150.0 100
PIPE
    END-POINT 3228.6 2150.0 1150.0 100
    END-POINT 3228.6 2150.0 3000.0 100
REDUCER-CONCENTRIC
    END-POINT 3228.6 2300.0 1000.0 150
    END-POINT 3228.6 2450.0 1000.0 100
VALVE
    END-POINT 3228.6 2450.0 1000.0 100
    END-POINT 3228.6 2750.0 1000.0 100
    WEIGHT 45.0
SUPPORT
    CO-ORDS 0.0 0.0 1000.0 0
    NAME ANCHOR-1
SUPPORT
    CO-ORDS 1500.0 0.0 1000.0 0
    NAME PS-1
SUPPORT
    CO-ORDS 3228.6 2150.0 3000.0 0
    NAME ANC-2
SUPPORT
    CO-ORDS 3228.6 2750.0 1000.0 0
    NAME ANC-3
";

    #[test]
    fn a_small_file_reads_into_a_model_that_analyses() {
        let r = pcf(SAMPLE).unwrap();
        let m = &r.model;
        assert_eq!(m.name, "6-P-101");
        // Pipes: 6" and 4" Std.
        let mut sizes: Vec<&str> = m.pipes.iter().map(|p| p.nps.as_str()).collect();
        sizes.sort();
        assert_eq!(sizes, ["4", "6"]);
        // The elbow: R = tangent / tan(45°) = 228.6 mm, at the corner node, north is −Z.
        let bend = m.elements.iter().find(|e| matches!(e.comp, Comp::Bend { .. })).unwrap();
        assert!(matches!(bend.comp, Comp::Bend { bend: BendKind::Custom, r } if (r - 0.2286).abs() < 1e-9));
        let corner = m.nodes.iter().find(|n| n.num == bend.to).unwrap();
        assert!((corner.x - 3.2286).abs() < 1e-9 && (corner.y - 1.0).abs() < 1e-9 && corner.z.abs() < 1e-9);
        assert!(m.elements.iter().any(|e| matches!(e.comp, Comp::Tee { .. })));
        assert!(m.elements.iter().any(|e| matches!(e.comp, Comp::Reducer { .. })));
        assert!(m.elements.iter().any(|e| matches!(e.comp, Comp::Rigid { rigid: RigidKind::Valve, mass } if mass == 45.0)));
        // The rest splits the first pipe; anchors at the three ends.
        assert_eq!(m.supports.iter().filter(|s| s.kind == SupKind::Anchor).count(), 3);
        assert!(m.supports.iter().any(|s| s.kind == SupKind::Rest && s.tag == "PS-1" && s.one_way));
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        let res = crate::solve::analyze(m).unwrap();
        assert!(res.cases.iter().all(|c| c.imbalance < 1e-9));
    }

    #[test]
    fn damaged_files_never_crash_the_import() {
        // Every prefix of the sample, and the sample with each line damaged in turn: the import
        // gives a model or a reason, never a panic, and any model it gives passes the checks.
        let lines: Vec<&str> = SAMPLE.lines().collect();
        let mut tries: Vec<String> = (0..=lines.len()).map(|n| lines[..n].join("\n")).collect();
        for i in 0..lines.len() {
            for bad in ["", "    END-POINT nan 0 0 150", "    END-POINT 1e308 1e308 1e308 -5", "PIPE", "    CENTRE-POINT 0 0", "\u{feff}???"] {
                let mut l = lines.clone();
                l[i] = bad;
                tries.push(l.join("\n"));
            }
        }
        for t in &tries {
            if let Ok(r) = pcf(t) {
                assert!(r.model.check().is_ok());
            }
        }
    }

    #[test]
    fn an_olet_splits_its_run_pipe() {
        // Found by the 0.2.0 review: an olet's centre already had its branch piece, so the run pipe
        // was never split there and the branch was left unconnected.
        let f = "UNITS-BORE MM\nUNITS-CO-ORDS MM\nPIPE\n    END-POINT 0 0 0 150\n    END-POINT 6000 0 0 150\nOLET\n    CENTRE-POINT 3000 0 0\n    BRANCH1-POINT 3000 0 80 50\nPIPE\n    END-POINT 3000 0 80 50\n    END-POINT 3000 0 1080 50\nSUPPORT\n    CO-ORDS 0 0 0 0\n    NAME ANC-1\nSUPPORT\n    CO-ORDS 6000 0 0 0\n    NAME ANC-2\n";
        let r = pcf(f).unwrap();
        let m = &r.model;
        let tee = m.elements.iter().find(|e| matches!(e.comp, Comp::Tee { .. })).unwrap();
        // Three elements meet at the tee: the run split in two and the branch.
        assert_eq!(m.elements.iter().filter(|e| e.from == tee.to || e.to == tee.to).count(), 3, "{:?}", m.elements);
        let res = crate::solve::analyze(m).unwrap();
        assert!(res.cases.iter().all(|c| c.imbalance < 1e-9));
    }

    #[test]
    fn inches_unknown_parts_and_bad_files() {
        let f = "UNITS-CO-ORDS INCH\nUNITS-BORE INCH\nPIPE\n    END-POINT 0 0 0 6\n    END-POINT 120 0 0 6\nWIDGET\n    END-POINT 120 0 0 6\n    END-POINT 130 0 0 6\n";
        let r = pcf(f).unwrap();
        assert!((r.model.elements[0].d[0] - 3.048).abs() < 1e-12);
        assert_eq!(r.model.pipes[0].nps, "6");
        assert!(r.warnings.iter().any(|w| w.contains("WIDGET")));
        assert!(r.warnings.iter().any(|w| w.contains("no supports")));
        assert!(pcf("hello\nworld\n").is_err());
        assert!(pcf("").is_err());
    }

    /// 0.7.21: files as design tools round them (the audit's C5, M7, N5, N6).
    fn file(body: &str) -> String {
        format!("UNITS-BORE MM\nUNITS-CO-ORDS MM\n{body}SUPPORT\n    CO-ORDS 0 0 0 0\n    NAME ANC-1\n")
    }
    fn pipe(a: [f64; 3], b: [f64; 3], bore: f64) -> String {
        format!("PIPE\n    END-POINT {} {} {} {bore}\n    END-POINT {} {} {} {bore}\n", a[0], a[1], a[2], b[0], b[1], b[2])
    }

    #[test]
    fn an_elbow_with_rounded_tangents_builds_and_analyses() {
        // Tangents of 228.6 and 228.5 mm: the radius came from their mean, so the shorter leg was
        // too short for the bend and the model would not build.
        for (t1, t2, units) in [(228.6, 228.5, "MM"), (9.0, 9.0625, "INCH")] {
            let body = format!(
                "{}ELBOW\n    END-POINT 3000 0 0 150\n    END-POINT {} {} 0 150\n    CENTRE-POINT {} 0 0\n{}",
                pipe([0.0, 0.0, 0.0], [3000.0, 0.0, 0.0], 150.0),
                3000.0 + t1, t2, 3000.0 + t1,
                pipe([3000.0 + t1, t2, 0.0], [3000.0 + t1, 3000.0, 0.0], 150.0)
            );
            let text = if units == "INCH" { file(&body).replace("UNITS-BORE MM\nUNITS-CO-ORDS MM", "UNITS-BORE MM\nUNITS-CO-ORDS INCH") } else { file(&body) };
            let r = pcf(&text).unwrap_or_else(|e| panic!("{units}: {e}"));
            crate::geom::Geom::build(&r.model).unwrap_or_else(|e| panic!("{units}: {e}"));
        }
        // A skewed bend of our own, out to a file (0.1 mm) and back.
        let mut d = crate::examples::table("skew", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 1.7, 0.0, 2.3)]);
        let mut e = d.m.elements[0].clone();
        e.comp = Comp::Bend { bend: BendKind::Long, r: 0.0 };
        d.apply(crate::doc::Op::Set { item: crate::doc::Item::Element(e) }).unwrap();
        crate::examples::support(&mut d, 10, SupKind::Anchor, "A");
        let back = pcf(&crate::export::pcf(&d.m).unwrap()).unwrap();
        crate::geom::Geom::build(&back.model).expect("round trip builds");
    }

    #[test]
    fn every_size_is_read_or_said() {
        // A 30" header after a 2" branch, 22", an outside diameter given as the bore, and a bore
        // with no size.
        let body = [pipe([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], 50.0), pipe([1000.0, 0.0, 0.0], [2000.0, 0.0, 0.0], 750.0), pipe([2000.0, 0.0, 0.0], [3000.0, 0.0, 0.0], 550.0), pipe([3000.0, 0.0, 0.0], [4000.0, 0.0, 0.0], 60.3), pipe([4000.0, 0.0, 0.0], [5000.0, 0.0, 0.0], 12.7)].concat();
        let r = pcf(&file(&body)).unwrap();
        let size = |i: usize| { let p = r.model.pipe(r.model.elements[i].pipe).unwrap(); (p.nps.clone(), p.od) };
        assert_eq!(size(0).0, "2");
        assert_eq!(size(1), ("30".into(), 30.0 * 0.0254));
        assert_eq!(size(2).0, "22");
        assert_eq!(size(3).0, "2");
        assert!(r.warnings.iter().any(|w| w.contains("60.3 mm") && w.contains("outside diameter")), "{:?}", r.warnings);
        assert!(r.warnings.iter().any(|w| w.contains("12.7 mm")), "{:?}", r.warnings);
        // In an inch file the bore is the size: ½".
        let inch = pcf(&file(&pipe([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], 0.5)).replace("UNITS-BORE MM", "UNITS-BORE INCH")).unwrap();
        assert_eq!(inch.model.pipes[0].nps, "1/2");
    }

    #[test]
    fn supports_parts_gaps_units_and_order() {
        let body = [
            pipe([0.0, 0.0, 0.0], [2000.0, 0.0, 0.0], 150.0),
            // A flange and an instrument over the same length: one element, both weights.
            "FLANGE\n    END-POINT 2000 0 0 150\n    END-POINT 2100 0 0 150\n    WEIGHT 20\nINSTRUMENT\n    END-POINT 2000 0 0 150\n    END-POINT 2100 0 0 150\n    WEIGHT 5\n".to_string(),
            // A 1.6 mm gap.
            pipe([2101.6, 0.0, 0.0], [5000.0, 0.0, 0.0], 150.0),
            "SUPPORT\n    CO-ORDS 1000 0 0 0\n    NAME STANCHION-1\nSUPPORT\n    CO-ORDS 3000 0 0 0\n    NAME BRANCH SHOE\nSUPPORT\n    CO-ORDS 4000 0 0 0\n    NAME SPRING-7\nSUPPORT\n    CO-ORDS 5000 0 0 0\n    NAME ANCHOR-9\n".to_string(),
        ].concat();
        let r = pcf(&file(&body)).unwrap_or_else(|e| panic!("{e}"));
        let m = &r.model;
        assert!(m.elements.iter().any(|e| matches!(e.comp, Comp::Rigid { mass, .. } if (mass - 25.0).abs() < 1e-9)));
        assert!(r.warnings.iter().any(|w| w.contains("moved 1.6 mm")), "{:?}", r.warnings);
        let kind = |tag: &str| m.supports.iter().find(|s| s.tag == tag).map(|s| s.kind.clone());
        assert_eq!(kind("STANCHION-1"), Some(SupKind::Rest));
        assert_eq!(kind("BRANCH SHOE"), Some(SupKind::Rest));
        assert_eq!(kind("SPRING-7"), Some(SupKind::Hanger { k: 0.0, cold: 0.0 }));
        assert_eq!(kind("ANCHOR-9"), Some(SupKind::Anchor));
        // One connected line, in the file's order from 0 to 5 m.
        let xs: Vec<f64> = m.elements.iter().map(|e| m.nodes.iter().find(|n| n.num == e.from).unwrap().x).collect();
        assert!(xs.windows(2).all(|w| w[1] > w[0]), "{xs:?}");
        assert!(crate::solve::analyze(m).is_ok());
        // Metres.
        let metres = pcf(&file(&pipe([0.0, 0.0, 0.0], [3.0, 0.0, 0.0], 150.0)).replace("UNITS-CO-ORDS MM", "UNITS-CO-ORDS METRE")).unwrap();
        assert!((metres.model.elements[0].d[0] - 3.0).abs() < 1e-12);
    }

    #[test]
    fn a_cross_keeps_both_branches() {
        let body = [pipe([0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], 150.0), "CROSS\n    END-POINT 1000 0 0 150\n    END-POINT 1300 0 0 150\n    CENTRE-POINT 1150 0 0\n    BRANCH1-POINT 1150 150 0 100\n    BRANCH2-POINT 1150 -150 0 100\n".to_string()].concat();
        let r = pcf(&file(&body)).unwrap();
        let c = r.model.nodes.iter().find(|n| (n.x - 1.15).abs() < 1e-9).unwrap().num;
        assert_eq!(r.model.elements.iter().filter(|e| e.from == c || e.to == c).count(), 4);
        assert!(r.warnings.iter().any(|w| w.contains("CROSS")));
    }

    /// 0.8.7: the preview's counts as (what, file, model, differs).
    fn counts(r: &Reconcile) -> Vec<(&'static str, Option<usize>, usize, bool)> {
        r.counts.iter().map(|c| (c.what, c.file, c.model, c.differs)).collect()
    }

    #[test]
    fn a_clean_file_has_no_changes_and_its_counts_agree() {
        let r = pcf(SAMPLE).unwrap();
        let rep = &r.report;
        assert!(rep.changes.is_empty(), "{:?}", rep.changes);
        assert_eq!(rep.components, 11);
        assert_eq!(counts(rep), vec![
            ("Elements", None, r.model.elements.len(), false),
            ("Elbows and bends", Some(1), 1, false),
            ("Tees, crosses and olets", Some(1), 1, false),
            ("Reducers", Some(1), 1, false),
            ("Valves", Some(1), 1, false),
            ("Flanges", Some(0), 0, false),
            ("Other in-line items", Some(0), 0, false),
            ("Supports", Some(4), 4, false),
            ("Open ends", Some(3), 3, false),
        ]);
        // 3 + 2 × 0.2286 + 1.7714 + 0.3 (tee run) + 0.15 + 1.85 (branch) + 0.15 + 0.3 m.
        assert!((rep.length_file - 7.9786).abs() < 1e-9 && (rep.length_model - 7.9786).abs() < 1e-9 && !rep.length_differs, "{} {}", rep.length_file, rep.length_model);
        // What the file does not carry is said, apart from the changes.
        let a: Vec<&str> = rep.assumed.iter().map(|c| c.text.as_str()).collect();
        assert!(a.contains(&"6\" pipe: no schedule in the file, Std wall (7.11 mm) assumed.") && a.contains(&"4\" pipe: no schedule in the file, Std wall (6.02 mm) assumed."), "{a:?}");
        assert!(a.contains(&"3 read as anchors from their names: ANCHOR-1, ANC-2, ANC-3.") && a.contains(&"1 read as one-way rests (the name gives no other kind) from their names: PS-1."), "{a:?}");
    }

    #[test]
    fn every_change_the_import_makes_is_listed_with_its_line() {
        // An unknown component type, a bore that is an outside diameter, a 3.2 mm gap, and no schedule.
        let f = "UNITS-BORE MM\nUNITS-CO-ORDS MM\nUNITS-WEIGHT KGS\nPIPELINE-REFERENCE ODD-1\nPIPE\n    END-POINT 0 0 0 168.0\n    END-POINT 3000 0 0 168.0\nWIDGET\n    END-POINT 3000 0 0 150\n    END-POINT 3500 0 0 150\nPIPE\n    END-POINT 3503.2 0 0 150\n    END-POINT 6000 0 0 150\nSUPPORT\n    CO-ORDS 0 0 0 0\n    NAME ANC-1\nSUPPORT\n    CO-ORDS 6000 0 0 0\n    NAME ANC-2\n";
        let r = pcf(f).unwrap();
        let rep = &r.report;
        let ch: Vec<(&str, usize, &str)> = rep.changes.iter().map(|c| (c.group, c.line, c.text.as_str())).collect();
        assert_eq!(ch, vec![
            ("Sizes", 5, "Bore 168 mm (PIPE at line 5): not a nominal size; read as an outside diameter: 6\" (168.3 mm)."),
            ("Read as another part", 8, "WIDGET at line 8: a component type the import does not know, read as plain pipe between its two ends."),
            ("Joined", 8, "The end of WIDGET at line 8 at (3500, 0, 0) mm was moved 3.2 mm to join PIPE at line 11 at (3503.2, 0, 0) mm."),
        ]);
        assert_eq!(r.warnings, rep.changes.iter().map(|c| c.text.clone()).collect::<Vec<_>>());
        assert_eq!(counts(rep), vec![
            ("Elements", None, 3, false),
            ("Elbows and bends", Some(0), 0, false),
            ("Tees, crosses and olets", Some(0), 0, false),
            ("Reducers", Some(0), 0, false),
            ("Valves", Some(0), 0, false),
            ("Flanges", Some(0), 0, false),
            ("Other in-line items", Some(0), 0, false),
            ("Supports", Some(2), 2, false),
            // The gap's two ends are joined.
            ("Open ends", Some(4), 2, true),
        ]);
        assert!((rep.length_file - 5.9968).abs() < 1e-9 && (rep.length_model - 6.0).abs() < 1e-9 && rep.length_differs);
        let a: Vec<&str> = rep.assumed.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(a, vec![
            "6\" pipe: no schedule in the file, Std wall (7.11 mm) assumed.",
            "Material: Carbon steel, seamless pipe (A106 Gr B type) for every element (the file's materials are not read).",
            "Line conditions: \"Operating\" for every element, at the installed temperature and no pressure: set the temperatures and pressures.",
            "2 read as anchors from their names: ANC-1, ANC-2.",
        ]);
    }

    #[test]
    fn parts_left_out_combined_split_and_approximated_are_listed() {
        let body = [
            "PIPE\n    END-POINT 0 0 0 150\n    END-POINT 1000 0 0 150\n".to_string(),
            // A valve with no weight, with a support in its middle.
            "VALVE\n    END-POINT 1000 0 0 150\n    END-POINT 1400 0 0 150\n".to_string(),
            "SUPPORT\n    CO-ORDS 1200 0 0 0\n    NAME PS-2\n".to_string(),
            "GASKET\n    END-POINT 1400 0 0 150\n    END-POINT 1400 0 0 150\n".to_string(),
            "REDUCER-ECCENTRIC\n    END-POINT 1400 0 0 150\n    END-POINT 1600 0 0 100\n".to_string(),
            "PIPE\n    END-POINT 1600 0 0 100\n    END-POINT 3000 0 0 100\n".to_string(),
            // Only one end that can be read; a support with no coordinates; a block with none.
            "PIPE\n    END-POINT 3000 0 0 100\n    END-POINT x 0 0 100\n".to_string(),
            "SUPPORT\n    NAME LOST\n".to_string(),
            "MATERIALS\nITEM-CODE A\n    DESCRIPTION PIPE\nITEM-CODE B\n".to_string(),
        ].concat();
        let r = pcf(&file(&body)).unwrap();
        let t: Vec<&str> = r.report.changes.iter().map(|c| c.text.as_str()).collect();
        let has = |s: &str| t.iter().any(|x| x.contains(s));
        assert!(has("VALVE at line 6: no weight given"), "{t:?}");
        assert!(has("VALVE at line 6: a support or branch at (1200, 0, 0) mm lies on it: two rigid elements"), "{t:?}");
        assert!(has("GASKET at line 12: no length"), "{t:?}");
        assert!(has("REDUCER-ECCENTRIC at line 15: an eccentric reducer, modelled as concentric"), "{t:?}");
        assert!(has("PIPE at line 21: not enough end, centre or branch points could be read: left out."), "{t:?}");
        assert!(has("SUPPORT at line 24: no coordinates that can be read: left out."), "{t:?}");
        assert!(t.contains(&"MATERIALS (line 26): no coordinates, not read.") && t.contains(&"ITEM-CODE (lines 27, 29): no coordinates, not read."), "{t:?}");
        let c = counts(&r.report);
        assert!(c.contains(&("Valves", Some(1), 2, true)) && c.contains(&("Reducers", Some(1), 1, false)) && c.contains(&("Supports", Some(3), 2, true)), "{c:?}");
        // In file order.
        assert!(r.report.changes.windows(2).all(|w| w[0].line <= w[1].line));
    }
}
