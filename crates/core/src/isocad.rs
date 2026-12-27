//! The isometric as a CAD drawing (0.7.18): every sheet of `iso::draw` laid out on an A3 landscape
//! sheet (420 × 297 mm) with a border and the title block, side by side in one drawing, and written
//! as DXF (ASCII, R12 / AC1009, so it opens in any CAD program; the writer follows Datum Schema's)
//! or as DWG (through the acadrust library). The drawing is built once, as lines, circles and text
//! in sheet millimetres (y up), on one layer per kind: the same symbols, dimensions, node numbers
//! and tags the window draws.

use crate::iso::{self, Sheet, Sym, P2};
use crate::model::{CaseKind, Model};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write;

/// What to put on the drawing (the Isometric ribbon's Show and Sheets).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Opts {
    pub dims: bool,
    pub labels: bool,
    /// The highest stress ratio of each element over every checked case, and the support loads in
    /// the first operating case: both need an analysis, run for the drawing (left off if it fails).
    pub ratios: bool,
    pub loads: bool,
    pub per_sheet: usize,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { dims: true, labels: true, ratios: false, loads: false, per_sheet: 40 }
    }
}

/// A drawing primitive in sheet millimetres, y up. `color` is an AutoCAD colour index (256: the
/// layer's colour).
#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    Poly { pts: Vec<P2>, closed: bool, w: f64, layer: &'static str, color: i16 },
    Circle { c: P2, r: f64, layer: &'static str, color: i16 },
    /// `rot` in degrees counter-clockwise; `align` 0 left, 1 centre, 2 right; `mid` middle of the
    /// letters at `p` (else their baseline).
    Text { p: P2, h: f64, s: String, rot: f64, align: u8, mid: bool, layer: &'static str, color: i16 },
}

/// The layers and their colours.
pub const LAYERS: [(&str, i16); 10] = [("PIPE", 7), ("COMPONENT", 7), ("SUPPORT", 3), ("DIMENSION", 8), ("NODE", 3), ("TAG", 3), ("RATIO", 3), ("NOTE", 30), ("BORDER", 7), ("TITLE", 7)];

pub struct Drawing {
    pub prims: Vec<Prim>,
    /// The extents (mm): every sheet, side by side.
    pub w: f64,
    pub h: f64,
}

const PW: f64 = 420.0;
const PH: f64 = 297.0;
const GAP: f64 = 20.0;
/// Millimetres per pixel of the window's drawing: the symbols keep the window's proportions.
const U: f64 = 0.3;
/// The drawing area inside the border, above the title block (mm, from the sheet's top left).
const AREA: [f64; 4] = [10.0, 10.0, 400.0, 255.0];

/// A number as the window writes it (`num` in api.ts): `sig` significant figures, trailing zeros off.
pub fn num(v: f64, sig: usize) -> String {
    if !v.is_finite() {
        return if v > 0.0 { "∞".into() } else { "—".into() };
    }
    if v == 0.0 {
        return "0".into();
    }
    let a = v.abs();
    if !(1e-3..1e7).contains(&a) {
        let s = format!("{:.*e}", sig.saturating_sub(1), v);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let m = if m.contains('.') { m.trim_end_matches('0').trim_end_matches('.') } else { m };
        return format!("{m}e{e}").replace('-', "−");
    }
    let digits = sig.max((a + 1.0).log10().ceil() as usize);
    let r: f64 = format!("{:.*e}", digits - 1, v).parse().unwrap_or(v);
    format!("{r}").replace('-', "−")
}

/// A length as the drawing writes it: mm in SI, feet and inches (to ⅛") in US (`isoLen` in iso.tsx).
pub fn iso_len(m: f64, us: bool) -> String {
    if !us {
        return format!("{}", (m * 1000.0).round());
    }
    // Rounded to ⅛" first, then split into feet and inches (0.7.22: rounding the inches after the
    // feet wrote 4'-0" as 3'-12").
    let t8 = (m / 0.0254 * 8.0).round() as i64;
    let (ft, rest8) = (t8.div_euclid(96), t8.rem_euclid(96));
    let (whole, f8) = (rest8 / 8, rest8 % 8);
    let fr = match f8 {
        0 => String::new(),
        x if x % 2 == 1 => format!(" {x}/8"),
        x if x % 4 != 0 => format!(" {}/4", x / 2),
        _ => " 1/2".into(),
    };
    format!("{ft}'-{whole}{fr}\"")
}

/// One sheet's canvas: the window's pixel coordinates (y down) placed in sheet millimetres.
struct Canvas {
    out: Vec<Prim>,
    /// The canvas's top left in drawing millimetres (y up).
    o: P2,
}

impl Canvas {
    fn at(&self, q: P2) -> P2 {
        [self.o[0] + q[0] * U, self.o[1] - q[1] * U]
    }
    fn poly(&mut self, pts: &[P2], closed: bool, w_px: f64, layer: &'static str, color: i16) {
        let pts = pts.iter().map(|q| self.at(*q)).collect();
        self.out.push(Prim::Poly { pts, closed, w: w_px * U, layer, color });
    }
    fn circle(&mut self, c: P2, r_px: f64, layer: &'static str, color: i16) {
        let c = self.at(c);
        self.out.push(Prim::Circle { c, r: r_px * U, layer, color });
    }
    /// Text of the window's font size `size` (px): the letters' height is about 0.72 of it.
    #[allow(clippy::too_many_arguments)]
    fn text(&mut self, p: P2, size: f64, s: impl Into<String>, rot_svg: f64, align: u8, mid: bool, layer: &'static str, color: i16) {
        let p = self.at(p);
        self.out.push(Prim::Text { p, h: size * 0.72 * U, s: s.into(), rot: -rot_svg, align, mid, layer, color });
    }
}

/// The support and nozzle symbols, as the window draws them (`sym` in iso.tsx).
fn symbol(c: &mut Canvas, y: &Sym, p: P2) {
    let [x0, y0] = p;
    let a = y.along;
    let n = [-a[1], a[0]];
    let k = 9.0;
    let l = "SUPPORT";
    let line = |c: &mut Canvas, pts: &[P2]| c.poly(pts, false, 0.0, l, 256);
    match y.kind {
        "anchor" => {
            c.poly(&[[x0 - k, y0 - k], [x0 + k, y0 - k], [x0 + k, y0 + k], [x0 - k, y0 + k]], true, 0.0, l, 256);
            line(c, &[[x0 - k, y0 - k], [x0 + k, y0 + k]]);
            line(c, &[[x0 + k, y0 - k], [x0 - k, y0 + k]]);
        }
        "rest" => {
            line(c, &[[x0, y0 + 4.0], [x0 - 7.0, y0 + 16.0], [x0 + 7.0, y0 + 16.0], [x0, y0 + 4.0]]);
            line(c, &[[x0 - 11.0, y0 + 19.0], [x0 + 11.0, y0 + 19.0]]);
        }
        "guide" => {
            for sg in [-1.0, 1.0] {
                c.poly(&[[x0 + n[0] * 8.0 * sg - a[0] * 8.0, y0 + n[1] * 8.0 * sg - a[1] * 8.0], [x0 + n[0] * 8.0 * sg + a[0] * 8.0, y0 + n[1] * 8.0 * sg + a[1] * 8.0]], false, 0.0, l, 256);
            }
        }
        "linestop" => {
            for sg in [-1.0, 1.0] {
                c.poly(&[[x0 + a[0] * 6.0 * sg - n[0] * 9.0, y0 + a[1] * 6.0 * sg - n[1] * 9.0], [x0 + a[0] * 6.0 * sg + n[0] * 9.0, y0 + a[1] * 6.0 * sg + n[1] * 9.0]], false, 0.0, l, 256);
            }
        }
        "restraint" => {
            line(c, &[[x0, y0 - 14.0], [x0, y0 + 14.0]]);
            line(c, &[[x0 - 4.0, y0 - 9.0], [x0, y0 - 14.0], [x0 + 4.0, y0 - 9.0]]);
            line(c, &[[x0 - 4.0, y0 + 9.0], [x0, y0 + 14.0], [x0 + 4.0, y0 + 9.0]]);
        }
        "spring" => {
            line(c, &[[x0, y0 + 4.0], [x0 - 5.0, y0 + 7.0], [x0 + 5.0, y0 + 10.0], [x0 - 5.0, y0 + 13.0], [x0 + 5.0, y0 + 16.0], [x0, y0 + 19.0]]);
            line(c, &[[x0 - 9.0, y0 + 21.0], [x0 + 9.0, y0 + 21.0]]);
        }
        "rotspring" => c.circle([x0, y0], 11.0, l, 256),
        "constant" => {
            line(c, &[[x0, y0 - 4.0], [x0, y0 - 16.0]]);
            c.poly(&[[x0 - 8.0, y0 - 28.0], [x0 + 8.0, y0 - 28.0], [x0 + 8.0, y0 - 16.0], [x0 - 8.0, y0 - 16.0]], true, 0.0, l, 256);
        }
        "nozzle" => {
            let (cx, cy) = (x0 - a[0] * 30.0, y0 - a[1] * 30.0);
            c.poly(&[[cx - 16.0, cy - 12.0], [cx + 16.0, cy - 12.0], [cx + 16.0, cy + 12.0], [cx - 16.0, cy + 12.0]], true, 0.0, "COMPONENT", 30);
            c.text([cx, cy], 8.5, "NOZ", 0.0, 1, true, "COMPONENT", 30);
        }
        "tee" => {
            c.circle([x0, y0], 3.6, "COMPONENT", 256);
            c.circle([x0, y0], 1.8, "COMPONENT", 256);
        }
        _ => {}
    }
}

/// The text angle the window uses: along a→b, turned to read from the left or below.
fn angle(a: P2, b: P2) -> f64 {
    let mut t = (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees();
    if t > 90.0 {
        t -= 180.0;
    }
    if t < -90.0 {
        t += 180.0;
    }
    t
}

/// One sheet's drawing on its canvas `w` × `h` px.
#[allow(clippy::too_many_arguments)]
fn sheet(c: &mut Canvas, sh: &Sheet, w: f64, h: f64, us: bool, o: &Opts, ratios: &HashMap<u32, f64>, loads: &HashMap<u32, [f64; 3]>, force: (&str, f64)) {
    let pad = 70.0;
    let bw = (sh.bbox[2] - sh.bbox[0]).max(1e-6);
    let bh = (sh.bbox[3] - sh.bbox[1]).max(1e-6);
    let s = ((w - 2.0 * pad) / bw).min((h - 2.0 * pad) / bh);
    let ox = (w - bw * s) / 2.0 - sh.bbox[0] * s;
    let oy = (h - bh * s) / 2.0 - sh.bbox[1] * s;
    let x = |q: P2| -> P2 { [ox + q[0] * s, oy + q[1] * s] };
    // The north arrow: north is up and to the right.
    let (nx, ny) = (w - 46.0, 40.0);
    c.poly(&[[nx - 14.0, ny + 8.0], [nx + 14.0, ny - 8.0]], false, 0.0, "NOTE", 7);
    c.poly(&[[nx + 5.0, ny - 7.5], [nx + 14.0, ny - 8.0], [nx + 10.0, ny - 0.5]], false, 0.0, "NOTE", 7);
    c.text([nx + 18.0, ny - 8.0], 12.0, "N", 0.0, 0, false, "NOTE", 7);
    // One ratio tag an element: on its longest line on the sheet.
    let mut longest: HashMap<u32, (usize, f64)> = HashMap::new();
    for (i, l) in sh.lines.iter().enumerate() {
        let (a, b) = (l.pts[0], l.pts[l.pts.len() - 1]);
        let d = (b[0] - a[0]).hypot(b[1] - a[1]);
        if longest.get(&l.element).is_none_or(|x| d > x.1) {
            longest.insert(l.element, (i, d));
        }
    }
    for (li, l) in sh.lines.iter().enumerate() {
        let pts: Vec<P2> = l.pts.iter().map(|q| x(*q)).collect();
        let wpx = if l.kind == "rigid" { 4.5 } else { 2.4 };
        c.poly(&pts, false, wpx, "PIPE", 256);
        let i = (pts.len() - 1) / 2;
        let (a, b) = (pts[i], pts[(i + 1).min(pts.len() - 1)]);
        let dl = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-9);
        let t = [(b[0] - a[0]) / dl, (b[1] - a[1]) / dl];
        let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let n = [-t[1], t[0]];
        let pt = |u: f64, v: f64| -> P2 { [m[0] + t[0] * u + n[0] * v, m[1] + t[1] * u + n[1] * v] };
        match l.kind {
            "valve" => c.poly(&[pt(-10.0, 7.0), pt(10.0, -7.0), pt(10.0, 7.0), pt(-10.0, -7.0)], true, 0.0, "COMPONENT", 256),
            "flange" => {
                for q in [pts[0], pts[pts.len() - 1]] {
                    c.poly(&[[q[0] - n[0] * 8.0, q[1] - n[1] * 8.0], [q[0] + n[0] * 8.0, q[1] + n[1] * 8.0]], false, 0.6, "COMPONENT", 256);
                }
            }
            "bellows" => {
                let zz: Vec<P2> = [-9.0, -6.0, -3.0, 0.0, 3.0, 6.0, 9.0].iter().enumerate().map(|(k, u)| pt(*u, if k % 2 == 1 { 7.0 } else { -7.0 })).collect();
                c.poly(&zz, false, 0.0, "COMPONENT", 256);
            }
            "reducer" => c.poly(&[pt(-8.0, 7.0), pt(8.0, 4.0), pt(8.0, -4.0), pt(-8.0, -7.0)], true, 0.0, "COMPONENT", 256),
            _ => {}
        }
        if let (true, Some(r)) = (o.ratios, ratios.get(&l.element)) {
            if longest.get(&l.element).is_some_and(|x| x.0 == li) {
                let col = if *r > 1.0 { 1 } else { 3 };
                let q = [m[0] - n[0] * 16.0, m[1] - n[1] * 16.0];
                c.poly(&[[q[0] - 15.0, q[1] - 8.0], [q[0] + 15.0, q[1] - 8.0], [q[0] + 15.0, q[1] + 6.0], [q[0] - 15.0, q[1] + 6.0]], true, 0.0, "RATIO", col);
                c.text([q[0], q[1] + 3.0], 8.5, num(*r, 2), 0.0, 1, false, "RATIO", col);
            }
        }
    }
    if o.dims {
        for d in &sh.dims {
            let off = 20.0;
            let (a, b) = (x(d.a), x(d.b));
            if (b[0] - a[0]).hypot(b[1] - a[1]) < 16.0 {
                continue;
            }
            let a2 = [a[0] + d.off[0] * off, a[1] + d.off[1] * off];
            let b2 = [b[0] + d.off[0] * off, b[1] + d.off[1] * off];
            let e = |p: P2, k: f64| -> P2 { [p[0] + d.off[0] * k, p[1] + d.off[1] * k] };
            c.poly(&[e(a, 4.0), e(a2, 3.0)], false, 0.0, "DIMENSION", 256);
            c.poly(&[e(b, 4.0), e(b2, 3.0)], false, 0.0, "DIMENSION", 256);
            c.poly(&[a2, b2], false, 0.0, "DIMENSION", 256);
            c.circle(a2, 1.6, "DIMENSION", 256);
            c.circle(b2, 1.6, "DIMENSION", 256);
            let mid = [(a2[0] + b2[0]) / 2.0 + d.off[0] * 7.0, (a2[1] + b2[1]) / 2.0 + d.off[1] * 7.0];
            c.text(mid, 9.0, iso_len(d.length, us), angle(a2, b2), 1, true, "DIMENSION", 256);
        }
    }
    let op_case_note = |c: &mut Canvas, y: &Sym, p: P2| {
        if let (true, Some(f)) = (o.loads, loads.get(&y.id)) {
            let txt: Vec<String> = (0..3).filter(|k| f[*k].abs() > 1e-6).map(|k| format!("F{} {}", ["X", "Y", "Z"][k], num(f[k] / force.1, 3))).collect();
            if !txt.is_empty() {
                c.text([p[0] + 12.0, p[1] + 33.0], 8.0, format!("{} {}", txt.join(" "), force.0), 0.0, 0, false, "TAG", 8);
            }
        }
    };
    for y in &sh.syms {
        let p = x(y.p);
        symbol(c, y, p);
        if !y.tag.is_empty() && y.kind != "tee" {
            c.text([p[0] + 12.0, p[1] + 22.0], 8.5, y.tag.clone(), 0.0, 0, false, "TAG", 256);
        }
        if y.kind != "tee" && y.kind != "nozzle" {
            op_case_note(c, y, p);
        }
    }
    if o.labels {
        for l in &sh.labels {
            let p = x(l.p);
            c.text([p[0] + 6.0, p[1] - 6.0], 10.0, l.num.to_string(), 0.0, 0, false, "NODE", 256);
        }
    }
    for (nn, other) in &sh.cont {
        if let Some(l) = sh.labels.iter().find(|l| l.num == *nn) {
            let p = x(l.p);
            c.text([p[0] + 6.0, p[1] + 14.0], 8.5, format!("Continued on sheet {other}"), 0.0, 0, false, "NOTE", 256);
        }
    }
    c.text([14.0, h - 12.0], 8.5, format!("Dimensions in {}, node to node. Not to scale.", if us { "feet and inches" } else { "mm" }), 0.0, 0, false, "NOTE", 8);
}

/// The border and title block of sheet `n` of `of`, at `x0` (mm).
fn frame(out: &mut Vec<Prim>, m: &Model, x0: f64, n: usize, of: usize, date: &str) {
    let r = |out: &mut Vec<Prim>, a: P2, b: P2, layer: &'static str| out.push(Prim::Poly { pts: vec![[x0 + a[0], a[1]], [x0 + b[0], a[1]], [x0 + b[0], b[1]], [x0 + a[0], b[1]]], closed: true, w: 0.0, layer, color: 256 });
    r(out, [0.0, 0.0], [PW, PH], "BORDER");
    r(out, [10.0, 10.0], [PW - 10.0, PH - 10.0], "BORDER");
    // Two rows of 10 mm across the bottom, as the report's title block.
    let p = &m.project;
    let or = |s: &str| if s.trim().is_empty() { "-".to_string() } else { s.to_string() };
    let top = [("Project", or(if p.project.trim().is_empty() { &m.name } else { &p.project }), 2usize), ("Line", or(&p.line), 1), ("Calc number", or(&p.calc), 1), ("Revision", or(&p.rev), 1)];
    let bottom = [("Document", format!("Isometric, sheet {n} of {of}"), 1usize), ("By", or(&p.by), 1), ("Checked", or(&p.checked), 1), ("Date", or(date), 1), ("Datum Pipe", env!("CARGO_PKG_VERSION").to_string(), 1)];
    let cw = (PW - 20.0) / 5.0;
    for (row, y) in [(&top[..], 20.0), (&bottom[..], 10.0)] {
        let mut cx = 10.0;
        for (label, value, span) in row {
            let w = cw * *span as f64;
            r(out, [cx, y], [cx + w, y + 10.0], "TITLE");
            out.push(Prim::Text { p: [x0 + cx + 1.5, y + 6.8], h: 1.8, s: label.to_string(), rot: 0.0, align: 0, mid: false, layer: "TITLE", color: 8 });
            out.push(Prim::Text { p: [x0 + cx + 1.5, y + 2.2], h: 2.8, s: crate_clip(value, (w / 2.2) as usize), rot: 0.0, align: 0, mid: false, layer: "TITLE", color: 256 });
            cx += w;
        }
    }
}

fn crate_clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { s.chars().take(n.saturating_sub(1)).collect::<String>() + "…" }
}

/// The isometric drawing of the model: every sheet with its border and title block, side by side.
/// `date` is written in the title block as given.
pub fn drawing(m: &Model, o: &Opts, date: &str) -> Result<Drawing, String> {
    let isod = iso::draw(m, o.per_sheet)?;
    if isod.sheets.is_empty() {
        return Err("Nothing to draw yet: type the piping first.".into());
    }
    let us = m.units == "US";
    // Ratios and support loads from an analysis, when asked for and it runs.
    let (mut ratios, mut loads) = (HashMap::new(), HashMap::new());
    if o.ratios || o.loads {
        if let Ok(r) = crate::solve::analyze(m) {
            for cs in r.cases.iter().filter(|c| !c.stresses.is_empty()) {
                for st in &cs.stresses {
                    if let Some(seg) = r.geom.segs.get(st.seg) {
                        let e = ratios.entry(seg.element).or_insert(0.0f64);
                        *e = e.max(st.ratio);
                    }
                }
            }
            if let Some(c) = r.cases.iter().find(|c| c.kind == CaseKind::Ope).or(r.cases.first()) {
                for rx in &c.reactions {
                    loads.insert(rx.support, [rx.f[0], rx.f[1], rx.f[2]]);
                }
            }
        }
    }
    let force = crate::units::shown(us).into_iter().find(|s| s.q == "force").map_or(("N".to_string(), 1.0), |s| (s.label, s.factor));
    let mut out = vec![];
    let of = isod.sheets.len();
    let (w, h) = (AREA[2] / U, AREA[3] / U);
    for (k, sh) in isod.sheets.iter().enumerate() {
        let x0 = k as f64 * (PW + GAP);
        frame(&mut out, m, x0, sh.n, of, date);
        let mut c = Canvas { out: vec![], o: [x0 + AREA[0], PH - AREA[1]] };
        sheet(&mut c, sh, w, h, us, o, &ratios, &loads, (&force.0, force.1));
        out.extend(c.out);
    }
    Ok(Drawing { prims: out, w: of as f64 * (PW + GAP) - GAP, h: PH })
}

/// Text a DXF file can hold: no control characters; characters beyond ASCII as \U+XXXX.
fn clean(s: &str) -> String {
    let mut o = String::new();
    for ch in s.chars() {
        match ch {
            c if (c as u32) < 0x20 => o.push(' '),
            c if c.is_ascii() => o.push(c),
            c if (c as u32) <= 0xFFFF => {
                let _ = write!(o, "\\U+{:04X}", c as u32);
            }
            _ => o.push('?'),
        }
    }
    o
}

struct W(String);

impl W {
    fn g(&mut self, code: i32, v: impl std::fmt::Display) {
        let _ = write!(self.0, "{code:>3}\r\n{v}\r\n");
    }
    fn f(&mut self, code: i32, v: f64) {
        let r = (v * 1e4).round() / 1e4;
        self.g(code, if r == 0.0 { 0.0 } else { r });
    }
    fn xy(&mut self, c: i32, p: P2) {
        self.f(10 + c, p[0]);
        self.f(20 + c, p[1]);
    }
    fn head(&mut self, layer: &str, color: i16) {
        self.g(8, layer);
        if color != 256 {
            self.g(62, color);
        }
    }
}

/// The drawing as DXF (ASCII, R12 / AC1009, millimetres).
pub fn dxf(d: &Drawing) -> String {
    let mut w = W(String::with_capacity(1 << 16));
    w.g(0, "SECTION");
    w.g(2, "HEADER");
    w.g(9, "$ACADVER");
    w.g(1, "AC1009");
    w.g(9, "$INSUNITS");
    w.g(70, 4);
    w.g(9, "$EXTMIN");
    w.xy(0, [0.0, 0.0]);
    w.g(9, "$EXTMAX");
    w.xy(0, [d.w, d.h]);
    w.g(0, "ENDSEC");
    w.g(0, "SECTION");
    w.g(2, "TABLES");
    w.g(0, "TABLE");
    w.g(2, "LTYPE");
    w.g(70, 1);
    w.g(0, "LTYPE");
    w.g(2, "CONTINUOUS");
    w.g(70, 0);
    w.g(3, "Solid line");
    w.g(72, 65);
    w.g(73, 0);
    w.f(40, 0.0);
    w.g(0, "ENDTAB");
    w.g(0, "TABLE");
    w.g(2, "LAYER");
    w.g(70, LAYERS.len());
    for (name, color) in LAYERS {
        w.g(0, "LAYER");
        w.g(2, name);
        w.g(70, 0);
        w.g(62, color);
        w.g(6, "CONTINUOUS");
    }
    w.g(0, "ENDTAB");
    w.g(0, "TABLE");
    w.g(2, "STYLE");
    w.g(70, 1);
    w.g(0, "STYLE");
    w.g(2, "STANDARD");
    w.g(70, 0);
    w.f(40, 0.0);
    w.f(41, 1.0);
    w.f(50, 0.0);
    w.g(71, 0);
    w.f(42, 2.5);
    w.g(3, "txt");
    w.g(4, "");
    w.g(0, "ENDTAB");
    w.g(0, "ENDSEC");
    w.g(0, "SECTION");
    w.g(2, "ENTITIES");
    for p in &d.prims {
        match p {
            Prim::Poly { pts, closed, w: lw, layer, color } => {
                if pts.len() < 2 {
                    continue;
                }
                w.g(0, "POLYLINE");
                w.head(layer, *color);
                w.g(66, 1);
                w.xy(0, [0.0, 0.0]);
                w.g(70, if *closed { 1 } else { 0 });
                if *lw > 0.0 {
                    w.f(40, *lw);
                    w.f(41, *lw);
                }
                for q in pts {
                    w.g(0, "VERTEX");
                    w.head(layer, *color);
                    w.xy(0, *q);
                }
                w.g(0, "SEQEND");
                w.g(8, layer);
            }
            Prim::Circle { c, r, layer, color } => {
                w.g(0, "CIRCLE");
                w.head(layer, *color);
                w.xy(0, *c);
                w.f(40, *r);
            }
            Prim::Text { p, h, s, rot, align, mid, layer, color } => {
                w.g(0, "TEXT");
                w.head(layer, *color);
                w.xy(0, *p);
                w.f(40, *h);
                w.g(1, clean(s));
                if *rot != 0.0 {
                    w.f(50, rot.rem_euclid(360.0));
                }
                if *align != 0 || *mid {
                    w.g(72, *align.min(&2));
                    w.xy(1, *p);
                    if *mid {
                        w.g(73, 2);
                    }
                }
            }
        }
    }
    w.g(0, "ENDSEC");
    w.g(0, "EOF");
    w.0
}

/// The drawing as DWG (through acadrust: the version it writes, millimetres).
pub fn dwg(d: &Drawing) -> Result<Vec<u8>, String> {
    use acadrust::{CadDocument, Circle, Color, EntityType, Layer, LwPolyline, Text, Vector2, Vector3};
    use acadrust::entities::{TextHorizontalAlignment as H, TextVerticalAlignment as V};
    let mut doc = CadDocument::new();
    doc.header.insertion_units = 4;
    for (name, color) in LAYERS {
        doc.layers.add(Layer::with_color(name, Color::from_index(color))).map_err(|e| e.to_string())?;
    }
    let common = |c: &mut acadrust::entities::EntityCommon, layer: &str, color: i16| {
        c.layer = layer.to_string();
        c.color = Color::from_index(color);
    };
    for p in &d.prims {
        let e = match p {
            Prim::Poly { pts, closed, w, layer, color } => {
                if pts.len() < 2 {
                    continue;
                }
                let mut l = LwPolyline::from_points(pts.iter().map(|q| Vector2::new(q[0], q[1])).collect());
                l.is_closed = *closed;
                l.constant_width = *w;
                common(&mut l.common, layer, *color);
                EntityType::LwPolyline(l)
            }
            Prim::Circle { c, r, layer, color } => {
                let mut ci = Circle::from_coords(c[0], c[1], 0.0, *r);
                common(&mut ci.common, layer, *color);
                EntityType::Circle(ci)
            }
            Prim::Text { p, h, s, rot, align, mid, layer, color } => {
                let mut t = Text::with_value(s.clone(), Vector3::new(p[0], p[1], 0.0));
                t.height = *h;
                t.rotation = rot.to_radians();
                t.horizontal_alignment = match align { 1 => H::Center, 2 => H::Right, _ => H::Left };
                t.vertical_alignment = if *mid { V::Middle } else { V::Baseline };
                if *align != 0 || *mid {
                    t.alignment_point = Some(Vector3::new(p[0], p[1], 0.0));
                }
                common(&mut t.common, layer, *color);
                EntityType::Text(t)
            }
        };
        doc.add_entity(e).map_err(|e| e.to_string())?;
    }
    acadrust::DwgWriter::write_to_vec(&doc).map_err(|e| format!("The DWG could not be written: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_and_numbers_as_the_window_writes_them() {
        assert_eq!(iso_len(4.0, false), "4000");
        assert_eq!(iso_len(0.0254 * 30.5, true), "2'-6 1/2\"");
        assert_eq!(iso_len(0.0254 * 12.125, true), "1'-0 1/8\"");
        assert_eq!(iso_len(0.0254 * 12.75, true), "1'-0 3/4\"");
        // 0.7.22: never 12 inches (these were 3'-12" and 1'-12").
        assert_eq!(iso_len(1.219, true), "4'-0\"");
        assert_eq!(iso_len(0.6095, true), "2'-0\"");
        assert_eq!(num(0.29984, 2), "0.3");
        assert_eq!(num(1.234, 2), "1.2");
        assert_eq!(num(2121.388, 4), "2121");
        assert_eq!(num(-1500.0, 3), "−1500");
    }

    #[test]
    fn the_isometric_as_dxf_and_dwg() {
        let m = crate::examples::get("steam").unwrap();
        let o = Opts { ratios: true, loads: true, ..Default::default() };
        let d = drawing(&m, &o, "2026-12-11").unwrap();
        let sheets = iso::draw(&m, 40).unwrap().sheets.len();
        assert!((d.w - (sheets as f64 * (PW + GAP) - GAP)).abs() < 1e-9 && d.h == PH);
        // Everything inside the sheets.
        let inside = |q: &P2| q[0] >= -1e-9 && q[0] <= d.w + 1e-9 && q[1] >= -1e-9 && q[1] <= d.h + 1e-9;
        assert!(d.prims.iter().all(|p| match p { Prim::Poly { pts, .. } => pts.iter().all(inside), Prim::Circle { c, .. } | Prim::Text { p: c, .. } => inside(c) }));
        // A node number, a dimension, a support tag, a ratio, a load and the title block.
        let texts: Vec<(&str, &str)> = d.prims.iter().filter_map(|p| match p { Prim::Text { s, layer, .. } => Some((s.as_str(), *layer)), _ => None }).collect();
        assert!(texts.iter().any(|t| t == &("10", "NODE")) && texts.iter().any(|t| t.1 == "DIMENSION" && t.0 == "3000"), "{:?}", texts.iter().filter(|t| t.1 == "DIMENSION" || t.1 == "NODE").collect::<Vec<_>>());
        assert!(texts.iter().any(|t| t.1 == "RATIO") && texts.iter().any(|t| t.1 == "TAG" && t.0.starts_with("F")) && texts.iter().any(|t| t.0 == format!("Isometric, sheet 1 of {sheets}")));
        // Off: no dimensions, node numbers, ratios or loads.
        let bare = drawing(&m, &Opts { dims: false, labels: false, ..Default::default() }, "").unwrap();
        assert!(!bare.prims.iter().any(|p| matches!(p, Prim::Text { layer: "DIMENSION" | "NODE" | "RATIO", .. })));
        // The DXF reads back with every entity on its layer.
        let text = dxf(&d);
        assert!(text.starts_with("  0\r\nSECTION") && text.trim_end().ends_with("EOF") && text.contains("AC1009"));
        let back = acadrust::DxfReader::from_reader(std::io::Cursor::new(text.into_bytes())).unwrap().read().unwrap();
        let count = |doc: &acadrust::CadDocument, layer: &str| doc.entities().filter(|e| e.common().layer == layer).count();
        for (l, _) in LAYERS {
            let ours = d.prims.iter().filter(|p| match p { Prim::Poly { layer, .. } | Prim::Circle { layer, .. } | Prim::Text { layer, .. } => *layer == l }).count();
            assert_eq!(count(&back, l), ours, "layer {l}");
        }
        // The DWG reads back too: the same entities, the texts' words, the polylines' widths.
        let bytes = dwg(&d).unwrap();
        let back = acadrust::DwgReader::from_stream(std::io::Cursor::new(bytes)).read().unwrap();
        assert_eq!(back.entities().count(), d.prims.len());
        assert!(back.entities().any(|e| matches!(e, acadrust::EntityType::Text(t) if t.value == format!("Isometric, sheet 1 of {sheets}"))));
        assert!(back.entities().any(|e| matches!(e, acadrust::EntityType::LwPolyline(l) if (l.constant_width - 0.72).abs() < 1e-9 && l.common.layer == "PIPE")));
    }
}
