//! Comparing two models (0.8.7): the open model (a) against another (b), as an engineer reads a
//! revision. Inputs: elements by their node pair, supports by node and tag, line conditions,
//! pipes and materials by name, the settings that change results, load cases by name, nozzles and
//! point loads. Results, when both models can be analysed: each support's and nozzle's largest
//! change of load (in the case where it changes most), each checked case's highest stress ratio
//! before and after, the points that went from pass to fail or back, and the largest movements.
//! Values are SI; each numeric field names its quantity so the window shows it in its units.

use crate::model::{Comp, Cond, Element, LoadCase, Material, Model, Pipe, Recipe, SupKind, Support, N_OPE};
use crate::solve::{self, Results};
use serde::Serialize;
use std::collections::HashMap;

/// One value that differs: numeric (`q` the quantity, `a` and `b` in SI; `at` a temperature for
/// a row of a material's table) or text (`ta`, `tb`). A side that has no value is None or "".
#[derive(Clone, Debug, Serialize)]
pub struct Field {
    pub name: String,
    pub q: Option<&'static str>,
    pub a: Option<f64>,
    pub b: Option<f64>,
    pub ta: String,
    pub tb: String,
    pub at: Option<f64>,
}

/// One input that differs: `change` is "added" (only in b), "removed" (only in a) or "changed";
/// `size` orders the list: 1 for an item added or removed or a text that changed, else the largest
/// relative change of its numbers.
#[derive(Clone, Debug, Serialize)]
pub struct InputDiff {
    pub group: &'static str,
    pub item: String,
    pub change: &'static str,
    pub fields: Vec<Field>,
    pub size: f64,
}

/// The largest change of one load: the case, the component (0–5: FX FY FZ MX MY MZ, or for a
/// nozzle its axes Fa Fb Fc Ma Mb Mc) and the values before and after.
#[derive(Clone, Debug, Serialize)]
pub struct Peak {
    pub case: String,
    pub comp: usize,
    pub a: f64,
    pub b: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LoadChange {
    pub item: String,
    pub node: u32,
    pub force: Option<Peak>,
    pub moment: Option<Peak>,
    /// Nozzles: the highest ratio to the allowables over the cases, and the checks, before and after.
    pub ratio_a: Option<f64>,
    pub ratio_b: Option<f64>,
    pub pass_a: Option<bool>,
    pub pass_b: Option<bool>,
}

/// A checked case's highest stress ratio before and after, and where.
#[derive(Clone, Debug, Serialize)]
pub struct CaseRatio {
    pub case: String,
    pub a: f64,
    pub b: f64,
    pub at_a: String,
    pub at_b: String,
}

/// A point whose code check went from pass to fail or back.
#[derive(Clone, Debug, Serialize)]
pub struct Flip {
    pub case: String,
    pub at: String,
    pub a: f64,
    pub b: f64,
    pub pass_b: bool,
}

/// A node's largest change of movement (translation, m) over the cases.
#[derive(Clone, Debug, Serialize)]
pub struct DispChange {
    pub node: u32,
    pub case: String,
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub change: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ResultDiff {
    /// Only the cases both models have (by name).
    pub cases: Vec<String>,
    pub ratios: Vec<CaseRatio>,
    pub flips: Vec<Flip>,
    /// Largest force change first.
    pub supports: Vec<LoadChange>,
    pub nozzles: Vec<LoadChange>,
    /// Largest first, at most 100 nodes.
    pub disp: Vec<DispChange>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Comparison {
    pub a: String,
    pub b: String,
    /// The other model's file name (the shell fills it in).
    pub file: String,
    /// Largest first.
    pub inputs: Vec<InputDiff>,
    pub results: Option<ResultDiff>,
    /// Why the results were not compared, or what of them was not.
    pub notes: Vec<String>,
}

// ---------------------------------------------------------------- fields

fn rel(a: f64, b: f64) -> f64 {
    let s = a.abs().max(b.abs());
    if s > 0.0 { (b - a).abs() / s } else { 0.0 }
}
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1e-12)
}

#[derive(Default)]
struct Fields(Vec<Field>);

impl Fields {
    fn num(&mut self, name: &str, q: &'static str, a: f64, b: f64) {
        if !same(a, b) {
            self.0.push(Field { name: name.into(), q: Some(q), a: Some(a), b: Some(b), ta: String::new(), tb: String::new(), at: None });
        }
    }
    fn text(&mut self, name: &str, a: impl Into<String>, b: impl Into<String>) {
        let (a, b) = (a.into(), b.into());
        if a != b {
            self.0.push(Field { name: name.into(), q: None, a: None, b: None, ta: a, tb: b, at: None });
        }
    }
    fn flag(&mut self, name: &str, a: bool, b: bool) {
        let w = |v: bool| if v { "on" } else { "off" };
        self.text(name, w(a), w(b));
    }
    /// A table against temperature (a material's E, α or allowables): each temperature where the
    /// two differ, or the table's length when the rows do not line up.
    fn table(&mut self, name: &str, q: &'static str, a: &[[f64; 2]], b: &[[f64; 2]]) {
        if a.len() != b.len() || a.iter().zip(b).any(|(x, y)| !same(x[0], y[0])) {
            if a != b {
                self.text(name, format!("{} rows", a.len()), format!("{} rows", b.len()));
            }
            return;
        }
        for (x, y) in a.iter().zip(b) {
            if !same(x[1], y[1]) {
                self.0.push(Field { name: name.into(), q: Some(q), a: Some(x[1]), b: Some(y[1]), ta: String::new(), tb: String::new(), at: Some(x[0]) });
            }
        }
    }
    /// Rows of (x, value) (a spectrum, a wind profile): each x where the values differ, named by
    /// `at(x)`, or the rows in words when they do not line up.
    fn rows(&mut self, name: &str, q: &'static str, a: &[[f64; 2]], b: &[[f64; 2]], at: impl Fn(f64) -> String, words: impl Fn(&[f64; 2]) -> String) {
        if a.len() != b.len() || a.iter().zip(b).any(|(x, y)| !same(x[0], y[0])) {
            let w = |r: &[[f64; 2]]| if r.is_empty() { "none".to_string() } else { r.iter().map(&words).collect::<Vec<_>>().join("; ") };
            if a != b {
                self.text(name, w(a), w(b));
            }
            return;
        }
        for (x, y) in a.iter().zip(b) {
            self.num(&format!("{name} at {}", at(x[0])), q, x[1], y[1]);
        }
    }
}

fn size_of(f: &[Field]) -> f64 {
    f.iter().map(|f| match (f.a, f.b) { (Some(a), Some(b)) => rel(a, b), _ => 1.0 }).fold(0.0, f64::max)
}

fn comp_text(m: &Model, c: &Comp) -> String {
    let pipe = |id: u32| m.pipe(id).map_or("?".into(), |p| p.name.clone());
    match c {
        Comp::Pipe => "pipe".into(),
        Comp::Bend { bend, r } => format!("bend ({:?}{})", bend, if *r > 0.0 { format!(", R {:.0} mm", r * 1000.0) } else { String::new() }).to_lowercase(),
        Comp::Tee { tee, pad } => format!("tee ({:?}{})", tee, if *pad > 0.0 { format!(", pad {:.1} mm", pad * 1000.0) } else { String::new() }).to_lowercase(),
        Comp::Reducer { to } => format!("reducer to {}", pipe(*to)),
        Comp::Rigid { rigid, mass } => format!("{:?}, {:.1} kg", rigid, mass).to_lowercase(),
        Comp::Bellows(b) => format!("{:?} expansion joint", b.joint).to_lowercase(),
    }
}

fn kind_text(k: &SupKind) -> String {
    match k {
        SupKind::Restraint { dir } => format!("restraint along ({}, {}, {})", dir[0], dir[1], dir[2]),
        SupKind::Spring { dir, k } => format!("spring along ({}, {}, {}), {:.0} N/mm", dir[0], dir[1], dir[2], k / 1000.0),
        SupKind::Rotspring { dir, k } => format!("rotational spring about ({}, {}, {}), {:.0} N·m/rad", dir[0], dir[1], dir[2], k),
        SupKind::Constant { load } => format!("constant-force support, {load:.0} N"),
        k => k.word().into(),
    }
}

/// A load pattern as the window names it: F1–F9 and the name given to it, if any.
fn pat_name(m: &Model, k: u8) -> String {
    match m.patterns.get(k as usize - 1).map(|n| n.trim()).filter(|n| !n.is_empty()) {
        Some(n) => format!("F{k} {n}"),
        None => format!("F{k}"),
    }
}

fn recipe_text(m: &Model, c: &LoadCase) -> String {
    let name = |id: u32| m.cases.iter().find(|x| x.id == id).map_or("?".to_string(), |x| x.name.clone());
    let kind = format!("{:?}", c.kind).to_uppercase();
    let r = match &c.recipe {
        Recipe::Sum { w, fill, pats, t, d, p, wind, seis, relief, neg, cs } => {
            let mut v: Vec<String> = vec![];
            // The window's words (Load Cases, the report): W, W (empty), W (full of water), the
            // patterns F1–F9, SEIS for the seismic load.
            if *w {
                v.push(match fill { crate::model::Contents::Operating => "W", crate::model::Contents::Empty => "W (empty)", crate::model::Contents::Water => "W (full of water)" }.into());
            }
            v.extend(pats.iter().map(|p| format!("F{p}")));
            if *t > 0 { v.push(format!("T{t}")); }
            if *d > 0 { v.push(format!("D{d}")); }
            if *p == crate::model::HYDRO_P { v.push("HP".into()); } else if *p > 0 { v.push(format!("P{p}")); }
            let s = if *neg { "−" } else { "" };
            if *wind { v.push(format!("{s}WIN")); }
            if *seis { v.push(format!("{s}SEIS")); }
            if *relief { v.push("RV".into()); }
            if *cs { v.push("CS".into()); }
            v.join(" + ")
        }
        Recipe::Range { a, b } => format!("{} − {}", name(*a), name(*b)),
        Recipe::Combo { rule, parts } => format!("{:?}: {}", rule, parts.iter().map(|p| format!("{}×{}", p.factor, name(p.case))).collect::<Vec<_>>().join(", ")),
    };
    let states = if c.states > 0 { format!("; supports as {} left them", name(c.states)) } else { String::new() };
    format!("{kind} {r}{states}")
}

/// Items of a list matched by a key, in a's order then b's new ones.
fn pair_by<'a, T, K: PartialEq>(a: &'a [T], b: &'a [T], key: impl Fn(&T) -> K) -> Vec<(Option<&'a T>, Option<&'a T>)> {
    let mut used = vec![false; b.len()];
    let mut out = vec![];
    for x in a {
        let k = key(x);
        match b.iter().enumerate().position(|(i, y)| !used[i] && key(y) == k) {
            Some(i) => { used[i] = true; out.push((Some(x), Some(&b[i]))); }
            None => out.push((Some(x), None)),
        }
    }
    out.extend(b.iter().enumerate().filter(|(i, _)| !used[*i]).map(|(_, y)| (None, Some(y))));
    out
}

/// Supports matched by node and tag, then by tag alone (a support that moved), then by node alone
/// (a support whose tag changed).
fn pair_supports<'a>(a: &'a [Support], b: &'a [Support]) -> Vec<(Option<&'a Support>, Option<&'a Support>)> {
    let mut ub = vec![false; b.len()];
    let mut pa: Vec<Option<usize>> = vec![None; a.len()];
    let passes: [&dyn Fn(&Support, &Support) -> bool; 3] = [&|x, y| x.node == y.node && x.tag == y.tag, &|x, y| !x.tag.is_empty() && x.tag == y.tag, &|x, y| x.node == y.node];
    for f in passes {
        for (i, x) in a.iter().enumerate() {
            if pa[i].is_some() { continue; }
            if let Some(j) = (0..b.len()).find(|&j| !ub[j] && f(x, &b[j])) {
                ub[j] = true;
                pa[i] = Some(j);
            }
        }
    }
    let mut out: Vec<_> = a.iter().zip(&pa).map(|(x, j)| (Some(x), j.map(|j| &b[j]))).collect();
    out.extend(b.iter().enumerate().filter(|(j, _)| !ub[*j]).map(|(_, y)| (None, Some(y))));
    out
}

fn sup_label(s: &Support) -> String {
    if s.tag.is_empty() { format!("{} at node {}", kind_text(&s.kind), s.node) } else { format!("{} (node {})", s.tag, s.node) }
}

fn push(out: &mut Vec<InputDiff>, group: &'static str, item: String, a: bool, b: bool, f: Fields) {
    let change = match (a, b) { (true, false) => "removed", (false, true) => "added", _ => "changed" };
    if change != "changed" || !f.0.is_empty() {
        let size = if change == "changed" { size_of(&f.0) } else { 1.0 };
        out.push(InputDiff { group, item, change, fields: f.0, size });
    }
}

fn elem_fields(ma: &Model, mb: &Model, x: &Element, y: &Element) -> Fields {
    let mut f = Fields::default();
    let flip = if x.from == y.to && x.to == y.from { -1.0 } else { 1.0 };
    for (k, n) in ["DX", "DY", "DZ"].iter().enumerate() {
        f.num(n, "coord", x.d[k], flip * y.d[k]);
    }
    let pn = |m: &Model, id: u32| m.pipe(id).map_or(String::new(), |p| p.name.clone());
    let mn = |m: &Model, id: u32| m.material(id).map_or(String::new(), |p| p.name.clone());
    let cn = |m: &Model, id: u32| m.conds.iter().find(|c| c.id == id).map_or(String::new(), |c| c.name.clone());
    f.text("Pipe", pn(ma, x.pipe), pn(mb, y.pipe));
    f.text("Material", mn(ma, x.material), mn(mb, y.material));
    f.text("Line conditions", cn(ma, x.cond), cn(mb, y.cond));
    f.text("Component", comp_text(ma, &x.comp), comp_text(mb, &y.comp));
    f.num("Extra load", "wlen", x.extra, y.extra);
    f.num("Cold spring", "disp", x.cold, y.cold);
    let so = |m: &Model, id: u32| if id == 0 { "none".to_string() } else { m.soils.iter().find(|s| s.id == id).map_or("?".into(), |s| s.name.clone()) };
    f.text("Soil", so(ma, x.soil), so(mb, y.soil));
    let ja = |m: &Model, id: u32| if id == 0 { "none".to_string() } else { m.jackets.iter().find(|s| s.id == id).map_or("?".into(), |s| s.name.clone()) };
    f.text("Jacket", ja(ma, x.jacket), ja(mb, y.jacket));
    let sif = |s: &Option<crate::model::SifOver>| s.as_ref().map_or("calculated".to_string(), |s| format!("ii {}, io {}, k {}", s.ii, s.io, s.k));
    f.text("SIF and flexibility", sif(&x.sif), sif(&y.sif));
    f
}

fn pipe_fields(x: &Pipe, y: &Pipe) -> Fields {
    let mut f = Fields::default();
    f.num("Outside diameter", "len", x.od, y.od);
    f.num("Wall", "len", x.wall, y.wall);
    f.num("Corrosion allowance", "len", x.corrosion, y.corrosion);
    f.num("Mill tolerance", "ratio", x.mill, y.mill);
    f.num("Insulation", "len", x.ins_t, y.ins_t);
    f.num("Insulation density", "density", x.ins_rho, y.ins_rho);
    f.num("Cladding", "len", x.clad_t, y.clad_t);
    f.num("Contents density", "density", x.fluid_rho, y.fluid_rho);
    f.num("Stiffener spacing", "coord", x.stiffener, y.stiffener);
    f.num("Ovality", "ratio", x.ovality, y.ovality);
    f.num("Fabrication factor", "ratio", x.alpha_f, y.alpha_f);
    f.num("Chart factor A", "ratio", x.ug28.a, y.ug28.a);
    f.num("Chart factor B", "stress", x.ug28.b, y.ug28.b);
    f.num("Chart modulus E", "modulus", x.ug28.e, y.ug28.e);
    f.flag("Left of the material curve", x.ug28.left, y.ug28.left);
    f
}

fn mat_fields(x: &Material, y: &Material) -> Fields {
    let mut f = Fields::default();
    f.num("Density", "density", x.rho, y.rho);
    f.num("Poisson's ratio", "ratio", x.nu, y.nu);
    f.table("Elastic modulus", "modulus", &x.e, &y.e);
    f.table("Expansion coefficient", "expansion", &x.alpha, &y.alpha);
    f.table("Allowable stress", "stress", &x.allow, &y.allow);
    f.table("Yield strength", "stress", &x.sy, &y.sy);
    f.num("Quality factor", "ratio", x.quality, y.quality);
    f.num("Weld strength factor", "ratio", x.weld, y.weld);
    f.num("Y coefficient", "ratio", x.y, y.y);
    f
}

fn cond_fields(x: &Cond, y: &Cond, n: usize) -> Fields {
    let mut f = Fields::default();
    for i in 0..n {
        f.num(&format!("T{}", i + 1), "temp", x.t[i], y.t[i]);
        f.num(&format!("P{}", i + 1), "press", x.p[i], y.p[i]);
    }
    f.num("Hydrotest pressure", "press", x.hydro, y.hydro);
    f
}

fn code_name(c: crate::code::PipingCode) -> &'static str {
    match c {
        crate::code::PipingCode::Process => "process piping (B31.3)",
        crate::code::PipingCode::Power => "power piping (B31.1)",
        crate::code::PipingCode::European => "EN 13480-3",
    }
}

fn inputs(a: &Model, b: &Model) -> Vec<InputDiff> {
    let mut out = vec![];
    // Elements by their node pair, either way round.
    let key = |e: &Element| (e.from.min(e.to), e.from.max(e.to));
    for (x, y) in pair_by(&a.elements, &b.elements, key) {
        let e = x.or(y).unwrap();
        let f = match (x, y) { (Some(x), Some(y)) => elem_fields(a, b, x, y), _ => Fields::default() };
        push(&mut out, "Elements", format!("Element {}–{}", e.from, e.to), x.is_some(), y.is_some(), f);
    }
    for (x, y) in pair_supports(&a.supports, &b.supports) {
        let mut f = Fields::default();
        if let (Some(x), Some(y)) = (x, y) {
            f.text("Node", x.node.to_string(), y.node.to_string());
            f.text("Tag", x.tag.clone(), y.tag.clone());
            f.text("Kind", kind_text(&x.kind), kind_text(&y.kind));
            f.num("Stiffness", "tstiff", x.k, y.k);
            f.flag("One-way", x.one_way, y.one_way);
            f.num("Gap", "disp", x.gap, y.gap);
            f.num("Friction coefficient", "ratio", x.mu, y.mu);
            for c in 0..N_OPE {
                for d in 0..6 {
                    f.num(&format!("Imposed {} in case {}", ["dx", "dy", "dz", "rx", "ry", "rz"][d], c + 1), if d < 3 { "disp" } else { "rot" }, x.disp[c][d], y.disp[c][d]);
                }
            }
        }
        let s = x.or(y).unwrap();
        let item = match (x, y) { (Some(x), Some(y)) if x.node != y.node => format!("{} (node {} → {})", if x.tag.is_empty() { kind_text(&x.kind) } else { x.tag.clone() }, x.node, y.node), _ => sup_label(s) };
        push(&mut out, "Supports", item, x.is_some(), y.is_some(), f);
    }
    let n = (a.settings.n_ope.max(b.settings.n_ope) as usize).clamp(1, N_OPE);
    for (x, y) in pair_by(&a.conds, &b.conds, |c| c.name.clone()) {
        let f = match (x, y) { (Some(x), Some(y)) => cond_fields(x, y, n), _ => Fields::default() };
        push(&mut out, "Line conditions", x.or(y).unwrap().name.clone(), x.is_some(), y.is_some(), f);
    }
    for (x, y) in pair_by(&a.pipes, &b.pipes, |p| p.name.clone()) {
        let f = match (x, y) { (Some(x), Some(y)) => pipe_fields(x, y), _ => Fields::default() };
        push(&mut out, "Pipes", x.or(y).unwrap().name.clone(), x.is_some(), y.is_some(), f);
    }
    for (x, y) in pair_by(&a.materials, &b.materials, |p| p.name.clone()) {
        let f = match (x, y) { (Some(x), Some(y)) => mat_fields(x, y), _ => Fields::default() };
        push(&mut out, "Materials and allowables", x.or(y).unwrap().name.clone(), x.is_some(), y.is_some(), f);
    }
    {
        let (x, y) = (&a.settings, &b.settings);
        let mut f = Fields::default();
        f.text("Code", code_name(x.code), code_name(y.code));
        f.text("Code edition", x.edition.clone(), y.edition.clone());
        f.num("Occasional factor", "ratio", x.occ_k, y.occ_k);
        f.num("Displacement cycles", "ratio", x.cycles, y.cycles);
        f.num("Installed temperature", "temp", x.ambient, y.ambient);
        f.num("Gravity", "ratio", x.g, y.g);
        f.flag("Liberal allowable range", x.liberal, y.liberal);
        f.flag("Pressure correction on bends", x.bend_pressure, y.bend_pressure);
        f.flag("Pressure elongation", x.pressure_elongation, y.pressure_elongation);
        f.flag("Branch section modulus Ze", x.branch_ze, y.branch_ze);
        f.flag("Sustained check with the operating supports", x.sus_ope, y.sus_ope);
        f.flag("Hydrotest case", x.hydro, y.hydro);
        f.text("Pressure test", format!("{:?}", x.test).to_lowercase(), format!("{:?}", y.test).to_lowercase());
        let tt = |t: f64| if t > 0.0 { format!("{:.1} °C", t - crate::model::K0) } else { "installed".into() };
        f.text("Test temperature", tt(x.test_t), tt(y.test_t));
        f.num("External pressure design factor", "ratio", x.ext_factor, y.ext_factor);
        f.flag("High pressure service (Chapter IX)", x.chapter9, y.chapter9);
        f.num("Chapter IX equation factor", "ratio", x.k9, y.k9);
        f.num("Operating cases", "ratio", x.n_ope as f64, y.n_ope as f64);
        f.num("Design wind pressure", "wpress", x.wind_q, y.wind_q);
        f.num("Wind shape factor", "ratio", x.wind_cd, y.wind_cd);
        for (k, d) in ["X", "Y", "Z"].iter().enumerate() {
            f.num(&format!("Wind direction {d}"), "ratio", x.wind_dir[k], y.wind_dir[k]);
        }
        f.rows("Wind profile", "wpress", &x.wind_profile, &y.wind_profile, |e| format!("elevation {e} m"), |r| format!("{} m: {} Pa", r[0], r[1]));
        for (k, d) in ["X", "Y", "Z"].iter().enumerate() {
            f.num(&format!("Seismic acceleration {d}"), "ratio", x.seis[k], y.seis[k]);
        }
        f.flag("Wind and seismic both ways", x.occ_both, y.occ_both);
        f.num("Load variation allowed on hangers", "ratio", x.variability, y.variability);
        // The spring table, size by size (by name), and its order (the order of preference).
        let names = |v: &[crate::model::SpringSize]| v.iter().map(|z| z.name.clone()).collect::<Vec<_>>().join(", ");
        for (p, q) in pair_by(&x.springs, &y.springs, |z| z.name.clone()) {
            let z = p.or(q).unwrap();
            match (p, q) {
                (Some(p), Some(q)) => {
                    f.num(&format!("Spring {}: rate", z.name), "tstiff", p.k, q.k);
                    f.num(&format!("Spring {}: smallest load", z.name), "force", p.min, q.min);
                    f.num(&format!("Spring {}: largest load", z.name), "force", p.max, q.max);
                }
                (p, _) => f.text(&format!("Spring {}", z.name), if p.is_some() { "in the table" } else { "none" }, if p.is_some() { "none" } else { "in the table" }),
            }
        }
        if x.springs.len() == y.springs.len() {
            f.text("Spring table order", names(&x.springs), names(&y.springs));
        }
        f.num("Natural modes", "ratio", x.modes as f64, y.modes as f64);
        let state = |k: u8| if k == 0 { "installed".to_string() } else { format!("as operating case {k} left them") };
        f.text("Support states of the modes", state(x.modal_state), state(y.modal_state));
        f.rows("Response spectrum", "ratio", &x.spectrum, &y.spectrum, |hz| format!("{hz} Hz (g)"), |r| format!("{} Hz: {} g", r[0], r[1]));
        for (k, d) in ["X", "Y", "Z"].iter().enumerate() {
            f.num(&format!("Spectrum factor {d}"), "ratio", x.rs_dir[k], y.rs_dir[k]);
            f.rows(&format!("Response spectrum of direction {d}"), "ratio", &x.dir_spectra[k], &y.dir_spectra[k], |hz| format!("{hz} Hz (g)"), |r| format!("{} Hz: {} g", r[0], r[1]));
        }
        f.num("Damping ratio", "ratio", x.damping, y.damping);
        f.flag("Missing-mass correction", x.missing_mass, y.missing_mass);
        match (&x.harmonic, &y.harmonic) {
            (Some(p), Some(q)) => {
                f.text("Harmonic load: node", p.node.to_string(), q.node.to_string());
                f.num("Harmonic load: frequency", "ratio", p.freq, q.freq);
                for k in 0..3 {
                    f.num(&format!("Harmonic load: F{}", ["X", "Y", "Z"][k]), "force", p.f[k], q.f[k]);
                    f.num(&format!("Harmonic load: M{}", ["X", "Y", "Z"][k]), "moment", p.m[k], q.m[k]);
                }
            }
            (p, q) => {
                let w = |h: &Option<crate::model::Harmonic>| h.as_ref().map_or("none".to_string(), |h| format!("at node {}, {} Hz", h.node, h.freq));
                f.text("Harmonic load", w(p), w(q));
            }
        }
        push(&mut out, "Settings", "Analysis settings".into(), true, true, f);
    }
    for (x, y) in pair_by(&a.cases, &b.cases, |c| c.name.clone()) {
        let mut f = Fields::default();
        if let (Some(x), Some(y)) = (x, y) {
            f.text("Recipe", recipe_text(a, x), recipe_text(b, y));
        }
        push(&mut out, "Load cases", x.or(y).unwrap().name.clone(), x.is_some(), y.is_some(), f);
    }
    for (x, y) in pair_by(&a.nozzles, &b.nozzles, |z| (z.node, z.name.clone())) {
        let mut f = Fields::default();
        if let (Some(x), Some(y)) = (x, y) {
            for k in 0..3 { f.num(&format!("Axis {}", ["X", "Y", "Z"][k]), "ratio", x.axis[k], y.axis[k]); }
            for (k, (n, q)) in [("Allowable axial force", "force"), ("Allowable shear", "force"), ("Allowable torsion", "moment"), ("Allowable bending", "moment")].iter().enumerate() {
                f.num(n, q, x.allow[k], y.allow[k]);
            }
            for (k, (n, q)) in [("Axial stiffness", "tstiff"), ("Shear stiffness", "tstiff"), ("Torsional stiffness", "rstiff"), ("Longitudinal bending stiffness", "rstiff"), ("Circumferential bending stiffness", "rstiff")].iter().enumerate() {
                f.num(n, q, x.stiff[k], y.stiff[k]);
            }
        }
        let z = x.or(y).unwrap();
        push(&mut out, "Nozzles", format!("{} (node {})", z.name, z.node), x.is_some(), y.is_some(), f);
    }
    for (x, y) in pair_by(&a.loads, &b.loads, |l| (l.node, l.pattern)) {
        let mut f = Fields::default();
        if let (Some(x), Some(y)) = (x, y) {
            for k in 0..3 {
                f.num(&format!("F{}", ["X", "Y", "Z"][k]), "force", x.f[k], y.f[k]);
                f.num(&format!("M{}", ["X", "Y", "Z"][k]), "moment", x.m[k], y.m[k]);
            }
        }
        let l = x.or(y).unwrap();
        push(&mut out, "Point loads", format!("Load at node {}{}", l.node, if l.pattern > 0 { format!(" (load pattern {})", pat_name(a, l.pattern)) } else { String::new() }), x.is_some(), y.is_some(), f);
    }
    // Other parts the analysis reads, compared as a whole.
    let whole = |name: &str, x: String, y: String, out: &mut Vec<InputDiff>| {
        if x != y {
            out.push(InputDiff { group: "Other items", item: name.into(), change: "changed", fields: vec![], size: 1.0 });
        }
    };
    whole("Equipment checks", js(&a.equipment), js(&b.equipment), &mut out);
    whole("Flange checks", js(&a.flanges), js(&b.flanges), &mut out);
    whole("Soils", js(&a.soils), js(&b.soils), &mut out);
    whole("Relief valves", js(&a.reliefs), js(&b.reliefs), &mut out);
    whole("Jackets", js(&a.jackets), js(&b.jackets), &mut out);
    whole("Vessels", js(&a.vessels), js(&b.vessels), &mut out);
    whole("Thermowells", js(&a.thermowells), js(&b.thermowells), &mut out);
    out.sort_by(|x, y| y.size.total_cmp(&x.size));
    out
}

fn js<T: Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

// ---------------------------------------------------------------- results

/// Where a stress point is: "Element 10–20 at 20".
fn place(m: &Model, r: &Results, s: &solve::Stress) -> (u32, u32, String) {
    let seg = &r.geom.segs[s.seg];
    let (f, t) = m.elements.iter().find(|e| e.id == seg.element).map_or((0, 0), |e| (e.from, e.to));
    let label = r.geom.points.get(s.point).map_or(String::new(), |p| p.label.clone());
    let label = if s.end == 2 { format!("{label} (along the pipe)") } else { label };
    (f.min(t), f.max(t), label)
}

fn peak(cases: &[(String, [f64; 6], [f64; 6])], comps: std::ops::Range<usize>) -> Option<Peak> {
    let mut best: Option<Peak> = None;
    for (c, a, b) in cases {
        for k in comps.clone() {
            let d = (b[k] - a[k]).abs();
            if d > 0.0 && best.as_ref().is_none_or(|p| d > (p.b - p.a).abs()) {
                best = Some(Peak { case: c.clone(), comp: k, a: a[k], b: b[k] });
            }
        }
    }
    best
}

fn results(ma: &Model, ra: &Results, mb: &Model, rb: &Results) -> ResultDiff {
    let mut out = ResultDiff::default();
    let pairs: Vec<(&solve::CaseResult, &solve::CaseResult)> = ra.cases.iter().filter_map(|x| rb.cases.iter().find(|y| y.name == x.name).map(|y| (x, y))).collect();
    out.cases = pairs.iter().map(|p| p.0.name.clone()).collect();
    for (x, y) in &pairs {
        // The highest ratio of each checked case, and the points that changed their check.
        if !x.stresses.is_empty() || !y.stresses.is_empty() {
            let top = |m: &Model, r: &Results, c: &solve::CaseResult| c.stresses.iter().max_by(|p, q| p.ratio.total_cmp(&q.ratio)).map_or((0.0, String::new()), |s| { let (f, t, l) = place(m, r, s); (s.ratio, format!("element {f}–{t} at {l}")) });
            let ((a, at_a), (b, at_b)) = (top(ma, ra, x), top(mb, rb, y));
            out.ratios.push(CaseRatio { case: x.name.clone(), a, b, at_a, at_b });
            let mut worst: HashMap<(u32, u32, String), (f64, bool)> = HashMap::new();
            for s in &x.stresses {
                let k = place(ma, ra, s);
                let e = worst.entry(k).or_insert((s.ratio, s.pass));
                if s.ratio > e.0 { *e = (s.ratio, s.pass); }
            }
            let mut seen: HashMap<(u32, u32, String), (f64, bool)> = HashMap::new();
            for s in &y.stresses {
                let k = place(mb, rb, s);
                let e = seen.entry(k).or_insert((s.ratio, s.pass));
                if s.ratio > e.0 { *e = (s.ratio, s.pass); }
            }
            for (k, (rb_, pb)) in &seen {
                if let Some((ra_, pa)) = worst.get(k) {
                    if pa != pb {
                        out.flips.push(Flip { case: x.name.clone(), at: format!("element {}–{} at {}", k.0, k.1, k.2), a: *ra_, b: *rb_, pass_b: *pb });
                    }
                }
            }
        }
    }
    out.flips.sort_by(|p, q| (q.b - q.a).abs().total_cmp(&(p.b - p.a).abs()).then(p.at.cmp(&q.at)));
    // Supports.
    for (x, y) in pair_supports(&ma.supports, &mb.supports) {
        let (Some(x), Some(y)) = (x, y) else { continue };
        let loads: Vec<(String, [f64; 6], [f64; 6])> = pairs.iter().filter_map(|(cx, cy)| {
            let fa = cx.reactions.iter().find(|r| r.support == x.id)?.f;
            let fb = cy.reactions.iter().find(|r| r.support == y.id)?.f;
            Some((cx.name.clone(), fa, fb))
        }).collect();
        let item = if x.node != y.node { format!("{} (node {} → {})", if x.tag.is_empty() { kind_text(&x.kind) } else { x.tag.clone() }, x.node, y.node) } else { sup_label(x) };
        out.supports.push(LoadChange { item, node: y.node, force: peak(&loads, 0..3), moment: peak(&loads, 3..6), ratio_a: None, ratio_b: None, pass_a: None, pass_b: None });
    }
    let dforce = |l: &LoadChange| l.force.as_ref().map_or(0.0, |p| (p.b - p.a).abs());
    out.supports.sort_by(|p, q| dforce(q).total_cmp(&dforce(p)));
    // Nozzles.
    for (x, y) in pair_by(&ma.nozzles, &mb.nozzles, |z| (z.node, z.name.clone())) {
        let (Some(x), Some(y)) = (x, y) else { continue };
        let mut loads = vec![];
        let (mut ra_, mut rb_, mut pa, mut pb): (Option<f64>, Option<f64>, Option<bool>, Option<bool>) = (None, None, None, None);
        let worse = |p: Option<bool>, q: Option<bool>| match (p, q) { (Some(false), _) | (_, Some(false)) => Some(false), (Some(true), _) | (_, Some(true)) => Some(true), _ => None };
        for (cx, cy) in &pairs {
            let (Some(na), Some(nb)) = (cx.nozzles.iter().find(|n| n.nozzle == x.id), cy.nozzles.iter().find(|n| n.nozzle == y.id)) else { continue };
            loads.push((cx.name.clone(), na.local, nb.local));
            let top = |r: &[f64; 4]| r.iter().cloned().fold(0.0, f64::max);
            ra_ = Some(ra_.unwrap_or(0.0).max(top(&na.ratios)));
            rb_ = Some(rb_.unwrap_or(0.0).max(top(&nb.ratios)));
            pa = worse(pa, na.pass);
            pb = worse(pb, nb.pass);
        }
        out.nozzles.push(LoadChange { item: format!("{} (node {})", x.name, x.node), node: x.node, force: peak(&loads, 0..3), moment: peak(&loads, 3..6), ratio_a: ra_, ratio_b: rb_, pass_a: pa, pass_b: pb });
    }
    out.nozzles.sort_by(|p, q| dforce(q).total_cmp(&dforce(p)));
    // Movements at the nodes both have.
    let nodes = |r: &Results| -> HashMap<u32, usize> { r.geom.points.iter().enumerate().filter_map(|(i, p)| p.node.filter(|n| p.label == n.to_string()).map(|n| (n, i))).collect() };
    let (na, nb) = (nodes(ra), nodes(rb));
    for (n, &ia) in &na {
        let Some(&ib) = nb.get(n) else { continue };
        let mut best: Option<DispChange> = None;
        for (cx, cy) in &pairs {
            let (Some(da), Some(db)) = (cx.disp.get(ia), cy.disp.get(ib)) else { continue };
            let (a, b) = ([da[0], da[1], da[2]], [db[0], db[1], db[2]]);
            let d = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
            if d > 1e-9 && best.as_ref().is_none_or(|x| d > x.change) {
                best = Some(DispChange { node: *n, case: cx.name.clone(), a, b, change: d });
            }
        }
        out.disp.extend(best);
    }
    out.disp.sort_by(|p, q| q.change.total_cmp(&p.change).then(p.node.cmp(&q.node)));
    out.disp.truncate(100);
    out
}

/// Compares the open model `a` with another model `b`: their inputs, and their results when both
/// can be analysed.
pub fn compare(a: &Model, b: &Model) -> Comparison {
    let mut c = Comparison { a: a.name.clone(), b: b.name.clone(), file: String::new(), inputs: inputs(a, b), results: None, notes: vec![] };
    let (ra, rb) = (solve::analyze(a), solve::analyze(b));
    match (&ra, &rb) {
        (Ok(ra), Ok(rb)) => {
            let r = results(a, ra, b, rb);
            let missing: Vec<&str> = ra.cases.iter().chain(rb.cases.iter()).map(|x| x.name.as_str()).filter(|n| !r.cases.iter().any(|c| c == n)).collect();
            if !missing.is_empty() {
                let mut m = missing.clone();
                m.dedup();
                c.notes.push(format!("Cases in one model only, not compared: {}.", m.join(", ")));
            }
            c.results = Some(r);
        }
        _ => {
            if let Err(e) = &ra { c.notes.push(format!("This model could not be analysed, so the results were not compared: {e}")); }
            if let Err(e) = &rb { c.notes.push(format!("The other model could not be analysed, so the results were not compared: {e}")); }
        }
    }
    // The safety net (0.8.9): the models differ in what the analysis reads, but no difference was
    // listed, so the list is not the whole story.
    if c.inputs.is_empty() && crate::model::model_hash(a) != crate::model::model_hash(b) {
        c.notes.push("The models differ in inputs this comparison does not list.".into());
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::{Item, Op};
    use crate::model::K0;

    fn hotter(m: &mut Model, t1: f64) {
        m.conds[0].t[0] = K0 + t1;
    }

    #[test]
    fn a_model_against_itself_has_no_differences() {
        let m = crate::examples::get("lbend").unwrap();
        let c = compare(&m, &m);
        assert!(c.inputs.is_empty(), "{:?}", c.inputs);
        let r = c.results.unwrap();
        assert!(r.flips.is_empty() && r.disp.is_empty());
        assert!(r.supports.iter().all(|s| s.force.is_none() && s.moment.is_none()));
        assert!(r.ratios.iter().all(|x| x.a == x.b));
    }

    #[test]
    fn a_hotter_l_bend_raises_the_anchor_loads_by_the_ratio_of_the_strains() {
        let a = crate::examples::get("lbend").unwrap();
        let mut b = a.clone();
        hotter(&mut b, 300.0);
        let c = compare(&a, &b);
        // Exactly one input differs: T1 of the line conditions, 200 → 300 °C.
        assert_eq!(c.inputs.len(), 1, "{:?}", c.inputs);
        let d = &c.inputs[0];
        assert_eq!((d.group, d.item.as_str(), d.change), ("Line conditions", "Hot gas 200 °C", "changed"));
        assert_eq!(d.fields.len(), 1);
        assert_eq!((d.fields[0].name.as_str(), d.fields[0].q, d.fields[0].a, d.fields[0].b), ("T1", Some("temp"), Some(K0 + 200.0), Some(K0 + 300.0)));
        // In the expansion range the loads are the thermal strain times the same stiffness (the
        // installed modulus), so each anchor's load grows by ε(300) / ε(200).
        let mat = &a.materials[0];
        let ratio = solve::strain(&mat.alpha, K0 + 300.0, a.settings.ambient) / solve::strain(&mat.alpha, K0 + 200.0, a.settings.ambient);
        let (ra, rb) = (solve::analyze(&a).unwrap(), solve::analyze(&b).unwrap());
        let exp = |r: &Results| r.cases.iter().find(|c| c.kind == crate::model::CaseKind::Exp).unwrap().reactions.clone();
        for (x, y) in exp(&ra).iter().zip(exp(&rb).iter()) {
            for k in 0..6 {
                assert!((y.f[k] - ratio * x.f[k]).abs() <= 1e-6 * x.f[k].abs().max(1.0), "{k}: {} vs {} × {}", y.f[k], ratio, x.f[k]);
            }
        }
        let r = c.results.unwrap();
        assert_eq!(r.supports.len(), 2);
        for s in &r.supports {
            let p = s.force.as_ref().unwrap();
            assert!(p.b.abs() > p.a.abs(), "{s:?}");
        }
        // The expansion stress rises by the same ratio and the allowable range does not rise with
        // the temperature, so the stress ratio rises by at least that; the movements grow.
        let e = r.ratios.iter().find(|x| x.case.starts_with("EXP")).unwrap();
        assert!(e.b / e.a >= ratio - 1e-9, "{} {} {ratio}", e.a, e.b);
        assert!(!r.disp.is_empty() && r.disp[0].change > 0.0);
    }

    #[test]
    fn a_moved_support_and_a_hotter_line_are_exactly_the_differences() {
        // 10 → 20 → 30 east, a bend at 30, north to 40; anchors at 10 and 40; a rest R-1 at 20, moved
        // to 30's side (node 25 between 20 and 30 in both models).
        let rows = [(10, 20, 2.0, 0.0, 0.0), (20, 25, 2.0, 0.0, 0.0), (25, 30, 2.0, 0.0, 0.0), (30, 40, 0.0, 0.0, -4.0)];
        let mut d = crate::examples::table("Rack", &rows);
        let mut e = d.m.elements.iter().find(|e| e.to == 30).unwrap().clone();
        e.comp = Comp::Bend { bend: crate::model::BendKind::Long, r: 0.0 };
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        let mut c0 = d.m.conds[0].clone();
        c0.t[0] = K0 + 150.0;
        d.apply(Op::Set { item: Item::Cond(c0) }).unwrap();
        crate::examples::support(&mut d, 10, SupKind::Anchor, "A-10");
        crate::examples::support(&mut d, 40, SupKind::Anchor, "A-40");
        crate::examples::support(&mut d, 20, SupKind::Rest, "R-1");
        let a = d.m.clone();
        let mut b = a.clone();
        b.supports.iter_mut().find(|s| s.tag == "R-1").unwrap().node = 25;
        hotter(&mut b, 250.0);
        let c = compare(&a, &b);
        let got: Vec<(&str, &str, &str, Vec<&str>)> = c.inputs.iter().map(|d| (d.group, d.item.as_str(), d.change, d.fields.iter().map(|f| f.name.as_str()).collect())).collect();
        assert_eq!(got.len(), 2, "{got:?}");
        assert!(got.contains(&("Supports", "R-1 (node 20 → 25)", "changed", vec!["Node"])), "{got:?}");
        assert!(got.contains(&("Line conditions", a.conds[0].name.as_str(), "changed", vec!["T1"])), "{got:?}");
        let r = c.results.unwrap();
        // The rest holds only vertically and the line is level, so the expansion loads at the
        // anchors are the planar ones, larger by the ratio of the strains.
        let mat = &a.materials[0];
        let ratio = solve::strain(&mat.alpha, K0 + 250.0, a.settings.ambient) / solve::strain(&mat.alpha, K0 + 150.0, a.settings.ambient);
        let (ra, rb) = (solve::analyze(&a).unwrap(), solve::analyze(&b).unwrap());
        let exp = |r: &Results, id: u32| r.cases.iter().find(|c| c.name == "EXP1").unwrap().reactions.iter().find(|x| x.support == id).unwrap().f;
        for s in a.supports.iter().filter(|s| s.kind == SupKind::Anchor) {
            let (x, y) = (exp(&ra, s.id), exp(&rb, s.id));
            for k in [0, 2, 4] {
                assert!((y[k] - ratio * x[k]).abs() <= 1e-6 * x[k].abs().max(1.0), "{k}: {} vs {}", y[k], ratio * x[k]);
            }
        }
        // The weight is the same, so in the sustained case what the rest gives up the anchors take.
        let rest = r.supports.iter().find(|s| s.item.starts_with("R-1")).unwrap();
        assert_eq!(rest.item, "R-1 (node 20 → 25)");
        let sus = |r: &Results, id: u32| r.cases.iter().find(|c| c.name == "SUS").unwrap().reactions.iter().find(|x| x.support == id).unwrap().f[1];
        let d = |id: u32| sus(&rb, id) - sus(&ra, id);
        let ids: Vec<u32> = a.supports.iter().map(|s| s.id).collect();
        assert!(d(ids[2]).abs() > 1.0 && (d(ids[0]) + d(ids[1]) + d(ids[2])).abs() < 1e-6 * d(ids[2]).abs(), "{} {} {}", d(ids[0]), d(ids[1]), d(ids[2]));
        assert!(rest.force.is_some());
    }

    #[test]
    fn added_removed_and_settings_differences() {
        let a = crate::examples::get("lbend").unwrap();
        let mut b = a.clone();
        b.settings.cycles = 20000.0;
        b.settings.edition = "2022".into();
        b.materials[0].allow[1][1] *= 0.9;
        b.supports.retain(|s| s.tag != "A-30");
        let c = compare(&a, &b);
        let find = |g: &str| c.inputs.iter().find(|d| d.group == g).unwrap();
        let s = find("Settings");
        assert_eq!(s.fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), vec!["Code edition", "Displacement cycles"]);
        let m = find("Materials and allowables");
        assert_eq!(m.fields.len(), 1);
        assert_eq!(m.fields[0].at, Some(a.materials[0].allow[1][0]));
        let r = find("Supports");
        assert_eq!((r.item.as_str(), r.change), ("A-30 (node 30)", "removed"));
        // Removed and added items come first.
        assert_eq!(c.inputs[0].size, 1.0);
        // One anchor still holds the line: both analyse, so the results are compared too.
        assert!(c.results.is_some() && c.notes.is_empty(), "{:?}", c.notes);
    }

    #[test]
    fn every_setting_the_analysis_reads_is_listed() {
        let a = crate::examples::get("lbend").unwrap();
        let edits: Vec<(&str, Box<dyn Fn(&mut Model)>)> = vec![
            ("Support states of the modes", Box::new(|m| m.settings.modal_state = 1)),
            ("Damping ratio", Box::new(|m| m.settings.damping = 0.03)),
            ("Missing-mass correction", Box::new(|m| m.settings.missing_mass = true)),
            ("Wind direction Z", Box::new(|m| m.settings.wind_dir = [0.0, 0.0, 1.0])),
            ("Spring table order", Box::new(|m| m.settings.springs.swap(0, 1))),
            ("Response spectrum", Box::new(|m| m.settings.spectrum = vec![[1.0, 0.2], [10.0, 0.5]])),
            ("Spectrum factor Y", Box::new(|m| m.settings.rs_dir[1] = 0.67)),
            ("Response spectrum of direction X", Box::new(|m| m.settings.dir_spectra[0] = vec![[1.0, 0.3]])),
            ("Harmonic load", Box::new(|m| m.settings.harmonic = Some(crate::model::Harmonic { node: 10, ..Default::default() }))),
            ("Chapter IX equation factor", Box::new(|m| m.settings.k9 = 1.0)),
            ("External pressure design factor", Box::new(|m| m.settings.ext_factor = 2.0)),
            ("Pressure test", Box::new(|m| m.settings.test = crate::pressure::TestKind::Pneumatic)),
            ("Test temperature", Box::new(|m| m.settings.test_t = K0 + 15.0)),
        ];
        for (want, f) in &edits {
            let mut b = a.clone();
            f(&mut b);
            let c = compare(&a, &b);
            let s = c.inputs.iter().find(|d| d.group == "Settings").unwrap_or_else(|| panic!("{want}: no settings difference"));
            assert!(s.fields.iter().any(|f| f.name == *want), "{want}: {:?}", s.fields);
            assert!(!c.notes.iter().any(|n| n.contains("does not list")), "{want}");
        }
        // A spring's rate and range, size by size; the spectrum and the harmonic load value by value.
        let mut b = a.clone();
        b.settings.springs[0].k *= 1.1;
        b.settings.springs[1].max *= 1.1;
        let c = compare(&a, &b);
        let names: Vec<String> = c.inputs[0].fields.iter().map(|f| f.name.clone()).collect();
        assert_eq!(names, vec![format!("Spring {}: rate", a.settings.springs[0].name), format!("Spring {}: largest load", a.settings.springs[1].name)]);
        let mut a2 = a.clone();
        a2.settings.spectrum = vec![[1.0, 0.2], [10.0, 0.5]];
        a2.settings.harmonic = Some(crate::model::Harmonic::default());
        let mut b = a2.clone();
        b.settings.spectrum[1][1] = 0.6;
        b.settings.harmonic.as_mut().unwrap().freq = 12.0;
        let c = compare(&a2, &b);
        let names: Vec<&str> = c.inputs[0].fields.iter().map(|f| f.name.as_str()).collect();
        assert!(names.contains(&"Response spectrum at 10 Hz (g)") && names.contains(&"Harmonic load: frequency"), "{names:?}");
    }

    #[test]
    fn inputs_it_does_not_list_are_said() {
        // A pattern's name is read by nothing the list compares: the hashes differ, so a note says
        // the list is not the whole story.
        let a = crate::examples::get("lbend").unwrap();
        let mut b = a.clone();
        b.patterns = vec!["Valve operator".into()];
        let c = compare(&a, &b);
        assert!(c.inputs.is_empty() && c.notes.iter().any(|n| n == "The models differ in inputs this comparison does not list."), "{:?} {:?}", c.inputs, c.notes);
        // The same model: no note.
        assert!(compare(&a, &a).notes.is_empty());
    }

    #[test]
    fn recipes_and_point_loads_are_named_as_the_window_names_them() {
        let mut a = crate::examples::get("lbend").unwrap();
        a.patterns = vec!["Valve".into()];
        a.loads.push(crate::model::Load { node: 20, pattern: 1, f: [0.0, -1000.0, 0.0], ..Default::default() });
        let mut b = a.clone();
        b.loads.last_mut().unwrap().f[1] = -2000.0;
        let sus = b.cases.iter_mut().find(|c| c.kind == crate::model::CaseKind::Sus).unwrap();
        if let Recipe::Sum { pats, seis, fill, .. } = &mut sus.recipe {
            pats.push(1);
            *seis = true;
            *fill = crate::model::Contents::Water;
        }
        let c = compare(&a, &b);
        let l = c.inputs.iter().find(|d| d.group == "Point loads").unwrap();
        assert_eq!(l.item, "Load at node 20 (load pattern F1 Valve)");
        let r = c.inputs.iter().find(|d| d.group == "Load cases").unwrap();
        let tb = &r.fields[0].tb;
        assert!(tb.contains("W (full of water)") && tb.contains("F1") && tb.contains("SEIS") && !tb.contains("L1") && !tb.contains(" U"), "{tb}");
    }
}
