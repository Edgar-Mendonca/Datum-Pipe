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

use crate::geom::bend_radius;
use crate::model::{BendKind, Comp, Element, Model, Node, Pipe, RigidKind, SupKind, Support, TeeKind};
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
}

/// What the import made of the file, besides the model: everything it could not read as given.
pub struct Imported {
    pub model: Model,
    pub warnings: Vec<String>,
    pub components: usize,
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

/// Read a piping component file into a new model.
pub fn pcf(text: &str) -> Result<Imported, String> {
    // ---------------------------------------------------------------- the lines
    let mut header: Vec<(String, Vec<String>)> = vec![];
    let mut comps: Vec<Component> = vec![];
    for raw in text.lines() {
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
            comps.push(Component { kind: key, attrs: vec![] });
        }
    }
    let head = |k: &str| header.iter().find(|h| h.0 == k).map(|h| h.1.join(" ").to_uppercase());
    let inch = |v: Option<String>| v.is_some_and(|s| s.starts_with("INCH"));
    // Millimetres, inches or metres (0.7.21: metres were read as millimetres).
    let coord = match head("UNITS-CO-ORDS") {
        Some(u) if u.starts_with("INCH") => 0.0254,
        Some(u) if u.starts_with("MET") || u == "M" => 1.0,
        _ => 0.001,
    };
    let bore_in = inch(head("UNITS-BORE"));
    let lbs = head("UNITS-WEIGHT").is_some_and(|s| s.starts_with("LB"));
    let name = header.iter().find(|h| h.0 == "PIPELINE-REFERENCE").map(|h| h.1.join(" ")).filter(|s| !s.is_empty()).unwrap_or_else(|| "Imported piping".into());
    if !comps.iter().any(|c| c.first("END-POINT").is_some() || c.first("CENTRE-POINT").is_some() || c.first("CO-ORDS").is_some()) {
        return Err("This file has no piping components with coordinates: is it a piping component file (.pcf)?".into());
    }

    // ---------------------------------------------------------------- points, bores and nodes
    let mut warnings: Vec<String> = vec![];
    let point = |v: &[String]| -> Option<(P3, f64)> {
        let (x, y, z) = (num(v.first()?)?, num(v.get(1)?)?, num(v.get(2)?)?);
        let bore = v.get(3).and_then(|b| num(b)).unwrap_or(0.0);
        Some(([x * coord, z * coord, -y * coord], bore))
    };
    let mut nodes: Vec<P3> = vec![];
    let node_at = |p: P3, nodes: &mut Vec<P3>| -> usize {
        if let Some(i) = nodes.iter().position(|q| len(sub(*q, p)) < 1e-3) {
            return i;
        }
        nodes.push(p);
        nodes.len() - 1
    };
    // Bores read as an outside diameter or the nearest size, and bores with no size: said once each.
    let guessed: std::cell::RefCell<std::collections::BTreeMap<String, String>> = Default::default();
    let unmatched: std::cell::RefCell<std::collections::BTreeSet<String>> = Default::default();
    let unit = if bore_in { "\"" } else { " mm" };
    let nps_of = |bore: f64| -> Option<&'static str> {
        let r = size_of(bore, bore_in);
        match r {
            Some((n, 1)) => { guessed.borrow_mut().insert(format!("{bore}{unit}"), format!("{n}\" (read as its outside diameter)")); }
            Some((n, 2)) => { guessed.borrow_mut().insert(format!("{bore}{unit}"), format!("{n}\" (the nearest size)")); }
            None if bore > 0.0 => { unmatched.borrow_mut().insert(format!("{bore}{unit}")); }
            _ => {}
        }
        r.map(|x| x.0)
    };

    // A straight piece between two nodes, with what sits on it.
    struct Piece {
        a: usize,
        b: usize,
        nps: Option<&'static str>,
        to_nps: Option<&'static str>,
        rigid: Option<(RigidKind, f64)>,
    }
    let mut pieces: Vec<Piece> = vec![];
    let mut bends: Vec<(usize, f64)> = vec![];
    let mut tees: Vec<(usize, TeeKind)> = vec![];
    let mut sups: Vec<(usize, SupKind, String)> = vec![];
    let mut crosses = 0usize;
    let mut unknown: HashMap<String, usize> = HashMap::new();
    let mut last_nps: Option<&'static str> = None;
    for c in &comps {
        let ends: Vec<(P3, f64)> = c.all("END-POINT").iter().filter_map(|v| point(v)).collect();
        let centre = c.first("CENTRE-POINT").and_then(|v| point(v));
        let branch = c.first("BRANCH1-POINT").and_then(|v| point(v));
        let weight = c.first("WEIGHT").and_then(|v| v.first()).and_then(|w| num(w)).map(|w| if lbs { w * 0.453_592_37 } else { w }).unwrap_or(0.0);
        let mut nps = |b: f64| { let n = nps_of(b).or(last_nps); if n.is_some() { last_nps = n; } n };
        let k = c.kind.as_str();
        match k {
            _ if k == "SUPPORT" || k.starts_with("SUPPORT") => {
                let Some((p, _)) = c.first("CO-ORDS").and_then(|v| point(v)) else { continue };
                let label = format!("{} {}", c.text("SKEY"), c.text("NAME")).to_uppercase();
                let kind = support_kind(&label);
                let n = node_at(p, &mut nodes);
                sups.push((n, kind, c.text("NAME")));
            }
            "ELBOW" | "BEND" | "PULLED-BEND" if ends.len() == 2 && centre.is_some() => {
                let corner = centre.unwrap().0;
                let (u, v) = (sub(corner, ends[0].0), sub(ends[1].0, corner));
                let (lu, lv) = (len(u), len(v));
                let cos = if lu * lv > 0.0 { dot(u, v) / (lu * lv) } else { 1.0 };
                let n0 = nps(ends[0].1);
                let (a, m, b) = (node_at(ends[0].0, &mut nodes), node_at(corner, &mut nodes), node_at(ends[1].0, &mut nodes));
                if cos > 0.9999 || lu < 1e-6 || lv < 1e-6 {
                    pieces.push(Piece { a, b, nps: n0, to_nps: None, rigid: None });
                } else {
                    // The radius from the shorter tangent (0.7.21: from their mean, a file's rounding left
                    // one leg too short for the bend, and the whole model would not build).
                    let half = 0.5 * cos.clamp(-1.0, 1.0).acos();
                    bends.push((m, lu.min(lv) / half.tan()));
                    pieces.push(Piece { a, b: m, nps: n0, to_nps: None, rigid: None });
                    pieces.push(Piece { a: m, b, nps: n0, to_nps: None, rigid: None });
                }
            }
            _ if (k == "TEE" || k.starts_with("TEE-") || k == "CROSS") && ends.len() == 2 && centre.is_some() => {
                let ctr = centre.unwrap().0;
                let n0 = nps(ends[0].1);
                let m = node_at(ctr, &mut nodes);
                for e in &ends {
                    let a = node_at(e.0, &mut nodes);
                    pieces.push(Piece { a, b: m, nps: n0, to_nps: None, rigid: None });
                }
                if let Some((bp, bb)) = branch {
                    let b = node_at(bp, &mut nodes);
                    pieces.push(Piece { a: m, b, nps: nps_of(bb).or(n0), to_nps: None, rigid: None });
                }
                // A cross's second branch (0.7.21: it was left out without a word).
                if let Some((bp, bb)) = c.first("BRANCH2-POINT").and_then(|v| point(v)) {
                    let b = node_at(bp, &mut nodes);
                    pieces.push(Piece { a: m, b, nps: nps_of(bb).or(n0), to_nps: None, rigid: None });
                    crosses += 1;
                }
                tees.push((m, if k == "TEE-SET-ON" { TeeKind::Fabricated } else { TeeKind::Welding }));
            }
            "OLET" | "WELDOLET" | "SOCKOLET" | "THREDOLET" if centre.is_some() && branch.is_some() => {
                let (ctr, (bp, bb)) = (centre.unwrap().0, branch.unwrap());
                let (m, b) = (node_at(ctr, &mut nodes), node_at(bp, &mut nodes));
                pieces.push(Piece { a: m, b, nps: nps_of(bb).or(last_nps), to_nps: None, rigid: None });
                tees.push((m, TeeKind::Fabricated));
            }
            _ if k.starts_with("REDUCER") && ends.len() == 2 => {
                let (a, b) = (node_at(ends[0].0, &mut nodes), node_at(ends[1].0, &mut nodes));
                let n0 = nps(ends[0].1);
                let n1 = nps_of(ends[1].1);
                if n1.is_some() {
                    last_nps = n1;
                }
                pieces.push(Piece { a, b, nps: n0, to_nps: n1.filter(|x| Some(*x) != n0), rigid: None });
            }
            _ if ends.len() == 2 => {
                let (a, b) = (node_at(ends[0].0, &mut nodes), node_at(ends[1].0, &mut nodes));
                let n0 = nps(ends[0].1);
                let rigid = if k.starts_with("VALVE") {
                    Some((RigidKind::Valve, weight))
                } else if k.starts_with("FLANGE") {
                    Some((RigidKind::Flange, weight))
                } else if k.starts_with("PIPE") || matches!(k, "COUPLING" | "UNION" | "GASKET" | "WELD" | "BOLT") {
                    None
                } else if k.starts_with("INSTRUMENT") || k.starts_with("FILTER") || k.starts_with("TRAP") || k.starts_with("MISC") {
                    Some((RigidKind::Rigid, weight))
                } else {
                    *unknown.entry(c.kind.clone()).or_default() += 1;
                    None
                };
                pieces.push(Piece { a, b, nps: n0, to_nps: None, rigid });
            }
            _ if !ends.is_empty() || centre.is_some() => {
                *unknown.entry(c.kind.clone()).or_default() += 1;
            }
            _ => {}
        }
    }
    for (k, n) in &unknown {
        warnings.push(format!("{n} × {k}: read as plain pipe where it has two ends, otherwise left out."));
    }
    if crosses > 0 {
        warnings.push(format!("{crosses} × CROSS: read as a tee with both branches; check its stress intensification."));
    }
    for (b, n) in guessed.borrow().iter() {
        warnings.push(format!("The bore {b} is not a nominal size: {n} is used."));
    }
    if !unmatched.borrow().is_empty() {
        warnings.push(format!("No pipe size matches the bores {}: those parts take the size before them.", unmatched.borrow().iter().cloned().collect::<Vec<_>>().join(", ")));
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
                warnings.push(format!("Two ends {:.1} mm apart at ({:.0}, {:.0}, {:.0}) mm were joined.", d * 1e3, nodes[j][0] * 1e3, nodes[j][1] * 1e3, nodes[j][2] * 1e3));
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
    pieces.retain(|p| p.a != p.b && len(sub(nodes[p.b], nodes[p.a])) >= 1e-4);
    // Two parts on the same two points (a flange and an instrument over one length) are one
    // element, rigid with both weights (0.7.21: the import stopped on "two elements between nodes").
    let mut doubled = 0;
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
            doubled += 1;
        } else {
            k += 1;
        }
    }
    if doubled > 0 {
        warnings.push(format!("{doubled} parts lay over another part between the same two points: each pair is one element, with both weights."));
    }
    let splits: Vec<usize> = sups.iter().map(|s| s.0).chain(tees.iter().map(|t| t.0)).collect();
    // A point inside a piece always splits it, even when another piece (an olet's branch) already
    // starts there (found by the 0.2.0 review: the branch was left unconnected).
    for &n in &splits {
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
            pieces.insert(i, Piece { a: n, b: p.b, nps: p.nps, to_nps: None, rigid: p.rigid.map(|r| (r.0, r.1 * (1.0 - share))) });
            pieces.insert(i, Piece { a: p.a, b: n, nps: p.nps, to_nps: None, rigid: p.rigid.map(|r| (r.0, r.1 * share)) });
        } else if !touches {
            warnings.push(format!("A support or branch at ({:.0}, {:.0}, {:.0}) mm is not on the piping: left out.", q[0] * 1e3, q[1] * 1e3, q[2] * 1e3));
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
    if pieces.iter().any(|p| p.nps.is_none()) {
        warnings.push("Some components had no bore that matches a library size: they use 6\" Std.".into());
    }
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
    for &(n, r) in &bends {
        if !mark(n, Comp::Bend { bend: BendKind::Custom, r }, &mut m) {
            warnings.push(format!("The bend at node {} could not be placed.", num_of(n)));
        }
    }
    for &(n, kind) in &tees {
        if !mark(n, Comp::Tee { tee: kind, pad: 0.0 }, &mut m) {
            warnings.push(format!("The tee at node {} could not be placed.", num_of(n)));
        }
    }
    let used: std::collections::HashSet<u32> = m.elements.iter().flat_map(|e| [e.from, e.to]).collect();
    for (i, p) in nodes.iter().enumerate() {
        if used.contains(&num_of(i)) {
            m.nodes.push(Node { num: num_of(i), x: p[0], y: p[1], z: p[2] });
        }
    }
    for (n, kind, tag) in &sups {
        if used.contains(&num_of(*n)) {
            let one_way = *kind == SupKind::Rest;
            m.supports.push(Support { id: id(), node: num_of(*n), kind: kind.clone(), tag: tag.clone(), one_way, ..Default::default() });
        }
    }
    m.next = next;
    // Every bend needs room on both of its elements: report the ones that do not fit.
    for e in &m.elements {
        if let Comp::Bend { bend, r } = &e.comp {
            let r = bend_radius(&m, *bend, *r, e.pipe);
            if r <= 0.0 || !r.is_finite() {
                warnings.push(format!("The bend at node {} has no usable radius.", e.to));
            }
        }
    }
    crate::cases::rebuild(&mut m);
    m.fix_ids();
    m.layout()?;
    m.check().map_err(|e| format!("The imported piping is not a valid model: {e}"))?;
    if m.supports.is_empty() {
        warnings.push("The file has no supports: add anchors and supports before analysing.".into());
    }
    Ok(Imported { model: m, warnings, components: comps.len() })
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
        assert!(r.warnings.iter().any(|w| w.contains("1.6 mm apart")), "{:?}", r.warnings);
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
}
