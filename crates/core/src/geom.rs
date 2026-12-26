//! The analysis geometry: the element table turned into points and segments as the solver, the 3D
//! view and the isometric see them. A bend at a node trims the two straight elements meeting there
//! by its tangent length R·tan(θ/2) and puts in an arc from its near point to its far point, with a
//! point in its middle (which stands for the bend's node: supports and loads there act at the
//! middle of the bend).

use crate::library;
use crate::mat::*;
use crate::model::{BendKind, Comp, Model, RigidKind, TeeKind};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize)]
pub struct Point {
    pub p: V,
    /// What the tables call it: "30", or "30 near" / "30 far" on a bend.
    pub label: String,
    /// The model node this point stands for.
    pub node: Option<u32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Shape {
    Straight,
    /// An arc about `centre` through `angle` (rad), in the plane with normal `normal`
    /// (start × end direction); radius `r`.
    Arc { centre: V, normal: V, r: f64, angle: f64 },
}

#[derive(Clone, Debug, Serialize)]
pub struct Seg {
    pub a: usize,
    pub b: usize,
    pub shape: Shape,
    /// The element this segment is part of.
    pub element: u32,
    /// The pipe at its start and end (the same except on a reducer).
    pub pipe: u32,
    pub pipe_b: u32,
    pub material: u32,
    pub cond: u32,
    /// Rigid (valve, flange, rigid part), with its weight (kg) spread along it.
    pub rigid: Option<(RigidKind, f64)>,
    /// An expansion joint along it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bellows: Option<crate::model::Bellows>,
    /// The bend's flexibility characteristic is for this element's bend (node).
    pub bend: Option<u32>,
    pub extra: f64,
    pub length: f64,
    /// The jacket of a jacketed element (0.7.13): it lies on the same points as the core's segment,
    /// with the jacket's pipe, material and line conditions.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub jacket: bool,
}

/// A tee at a node: where its stress intensification applies.
#[derive(Clone, Debug, Serialize)]
pub struct Tee {
    pub node: u32,
    pub point: usize,
    pub kind: TeeKind,
    pub pad: f64,
    /// The pipe of the run (for the flexibility characteristic).
    pub pipe: u32,
    /// The plane of the tee (normal), for in-plane and out-of-plane moments.
    pub normal: V,
    /// The branch: the element that is not part of the straight run, and its pipe (none when the
    /// tee has no straight run through it).
    pub branch: Option<(u32, u32)>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Geom {
    pub points: Vec<Point>,
    pub segs: Vec<Seg>,
    pub tees: Vec<Tee>,
    /// Each model node's point.
    pub node_point: HashMap<u32, usize>,
    pub warnings: Vec<String>,
}

/// A bend's radius: 1.5 × NPS (long radius), 1.0 × NPS (short), or the given one; your own sizes
/// use the outside diameter for NPS.
pub fn bend_radius(m: &Model, kind: BendKind, r: f64, pipe: u32) -> f64 {
    let p = m.pipe(pipe);
    let nps = p.and_then(|p| library::nps_inches(&p.nps)).map(|n| n * 0.0254).unwrap_or_else(|| p.map_or(0.15, |p| p.od));
    match kind {
        BendKind::Long => 1.5 * nps,
        BendKind::Short => nps,
        BendKind::Custom => r,
    }
}

impl Geom {
    pub fn build(m: &Model) -> Result<Geom, String> {
        let mut g = Geom::default();
        let pos: HashMap<u32, V> = m.nodes.iter().map(|n| (n.num, n.p())).collect();
        // Incident elements at each node: (element index, the direction leaving the node).
        let mut at: HashMap<u32, Vec<(usize, V)>> = HashMap::new();
        for (i, e) in m.elements.iter().enumerate() {
            let u = unit(e.d);
            at.entry(e.from).or_default().push((i, u));
            at.entry(e.to).or_default().push((i, scale(u, -1.0)));
        }
        // Bends: trims at each end of each element, and the arcs to add.
        let mut trim = vec![[0.0f64; 2]; m.elements.len()];
        struct Arc {
            node: u32,
            e: usize,
            n: V,
            f: V,
            c: V,
            mid: V,
            normal: V,
            r: f64,
            angle: f64,
        }
        let mut arcs: Vec<Arc> = vec![];
        for (i, e) in m.elements.iter().enumerate() {
            let Comp::Bend { bend, r } = e.comp else { continue };
            let b = e.to;
            let others: Vec<&(usize, V)> = at.get(&b).map(|v| v.iter().filter(|x| x.0 != i).collect()).unwrap_or_default();
            if others.len() != 1 {
                g.warnings.push(if others.is_empty() { format!("The bend at node {b} has no element after it yet; it is left out.") } else { format!("The bend at node {b} has {} elements after it; a bend joins exactly two. It is left out.", others.len()) });
                continue;
            }
            let (j, u2) = *others[0];
            let u1 = unit(e.d);
            let cos = dot(u1, u2).clamp(-1.0, 1.0);
            let theta = cos.acos();
            if theta < 1e-4 {
                g.warnings.push(format!("The bend at node {b} is in a straight line; it is left out."));
                continue;
            }
            if theta > std::f64::consts::PI - 1e-3 {
                return Err(format!("The bend at node {b} turns the pipe back on itself."));
            }
            let rad = bend_radius(m, bend, r, e.pipe);
            let lt = rad * (theta / 2.0).tan();
            trim[i][1] += lt;
            // The next element is trimmed at the end that touches node b.
            if m.elements[j].from == b { trim[j][0] += lt } else { trim[j][1] += lt }
            let pb = pos[&b];
            let n = sub(pb, scale(u1, lt));
            let f = add(pb, scale(u2, lt));
            let inward = unit(sub(u2, scale(u1, dot(u2, u1))));
            let c = add(n, scale(inward, rad));
            let mid = add(c, scale(unit(sub(pb, c)), rad));
            arcs.push(Arc { node: b, e: i, n, f, c, mid, normal: unit(cross(u1, u2)), r: rad, angle: theta });
        }
        // Points, shared where they coincide; but two different nodes at one place stay apart (0.7.19:
        // they were joined, so two lines that only touch were analysed as one, with no tee).
        let mut key: HashMap<[i64; 3], usize> = HashMap::new();
        let mut clash: Vec<(u32, u32)> = vec![];
        let mut point = |g: &mut Geom, p: V, label: String, node: Option<u32>| -> usize {
            let k = [(p[0] * 1e7).round() as i64, (p[1] * 1e7).round() as i64, (p[2] * 1e7).round() as i64];
            if let Some(&i) = key.get(&k) {
                if let (Some(a), Some(b)) = (g.points[i].node, node) {
                    if a != b {
                        clash.push((a, b));
                        g.points.push(Point { p, label, node });
                        return g.points.len() - 1;
                    }
                }
                if node.is_some() && g.points[i].node.is_none() {
                    g.points[i].node = node;
                    g.points[i].label = label;
                }
                return i;
            }
            g.points.push(Point { p, label, node });
            key.insert(k, g.points.len() - 1);
            g.points.len() - 1
        };
        let bent: HashMap<u32, usize> = arcs.iter().enumerate().map(|(k, a)| (a.node, k)).collect();
        let mut mids = vec![0usize; arcs.len()];
        for (k, a) in arcs.iter().enumerate() {
            mids[k] = point(&mut g, a.mid, a.node.to_string(), Some(a.node));
            g.node_point.insert(a.node, mids[k]);
        }
        for n in &m.nodes {
            if !bent.contains_key(&n.num) {
                let i = point(&mut g, n.p(), n.num.to_string(), Some(n.num));
                g.node_point.insert(n.num, i);
            }
        }
        for (i, e) in m.elements.iter().enumerate() {
            let l = e.length();
            let u = unit(e.d);
            let [t0, t1] = trim[i];
            if t0 + t1 > l + 1e-9 {
                return Err(format!("Element {}–{} is {:.0} mm long, but its bends need {:.0} mm of it. Make it longer or use a smaller bend radius.", e.from, e.to, l * 1000.0, (t0 + t1) * 1000.0));
            }
            let pa = add(pos[&e.from], scale(u, t0));
            let pb = sub(pos[&e.to], scale(u, t1));
            let la = if t0 > 0.0 { format!("{} far", e.from) } else { e.from.to_string() };
            let lb = if t1 > 0.0 { format!("{} near", e.to) } else { e.to.to_string() };
            let a = if t0 > 0.0 { point(&mut g, pa, la, None) } else { g.node_point[&e.from] };
            let b = if t1 > 0.0 { point(&mut g, pb, lb, None) } else { g.node_point[&e.to] };
            let len = l - t0 - t1;
            if len > 1e-9 && a != b {
                let (pipe_b, rigid) = match &e.comp {
                    Comp::Reducer { to } => (*to, None),
                    Comp::Rigid { rigid, mass } => (e.pipe, Some((*rigid, *mass))),
                    _ => (e.pipe, None),
                };
                let bellows = if let Comp::Bellows(x) = &e.comp { Some(*x) } else { None };
                g.segs.push(Seg { a, b, shape: Shape::Straight, element: e.id, pipe: e.pipe, pipe_b, material: e.material, cond: e.cond, rigid, bellows, bend: None, extra: e.extra, length: len, jacket: false });
            }
        }
        // Arcs: near → middle → far, on the element whose To node the bend is at.
        for (k, a) in arcs.iter().enumerate() {
            let e = &m.elements[a.e];
            let lab = a.node;
            let pn = point(&mut g, a.n, format!("{lab} near"), None);
            let pf = point(&mut g, a.f, format!("{lab} far"), None);
            for (x, y) in [(pn, mids[k]), (mids[k], pf)] {
                g.segs.push(Seg { a: x, b: y, shape: Shape::Arc { centre: a.c, normal: a.normal, r: a.r, angle: a.angle / 2.0 }, element: e.id, pipe: e.pipe, pipe_b: e.pipe, material: e.material, cond: e.cond, rigid: None, bellows: None, bend: Some(lab), extra: e.extra, length: a.r * a.angle / 2.0, jacket: false });
            }
        }
        // Jackets (0.7.13): a twin of each segment of a jacketed element, on the same points (the
        // extra load stays on the core).
        let n = g.segs.len();
        for i in 0..n {
            let s = &g.segs[i];
            let Some(j) = m.elements.iter().find(|e| e.id == s.element).filter(|e| e.jacket != 0).and_then(|e| m.jackets.iter().find(|j| j.id == e.jacket)) else { continue };
            let twin = Seg { pipe: j.pipe, pipe_b: j.pipe, material: j.material, cond: j.cond, extra: 0.0, jacket: true, ..s.clone() };
            g.segs.push(twin);
        }
        for (a, b) in std::mem::take(&mut clash) {
            g.warnings.push(format!("Nodes {a} and {b} are at the same point but are not the same node: they are analysed apart, not joined. If the lines should meet there, use one node number."));
        }
        // Tees: at the To node of an element marked with one; three or more elements meet there.
        for e in &m.elements {
            let Comp::Tee { tee, pad } = e.comp else { continue };
            let list = at.get(&e.to).cloned().unwrap_or_default();
            if list.len() < 3 {
                g.warnings.push(format!("The tee at node {} has {} elements meeting there; it needs three.", e.to, list.len()));
            }
            // The run: two directions that are opposite; the plane holds the branch too. The run's pipe
            // sets the SIF (found by review: a tee marked on the branch took the branch's size).
            let mut normal = None;
            let mut run_pipe = e.pipe;
            let mut branch = None;
            'find: for (x, ux) in &list {
                for (y, uy) in &list {
                    if x < y && dot(*ux, *uy) < -0.99 {
                        // A reducing run takes the larger of its two pipes at the tee (0.7.21: it took
                        // whichever came first in the table).
                        let at_tee = |i: usize| { let el = &m.elements[i]; match el.comp { Comp::Reducer { to } if el.to == e.to => to, _ => el.pipe } };
                        let od = |p: u32| m.pipe(p).map_or(0.0, |q| q.od);
                        let (px, py) = (at_tee(*x), at_tee(*y));
                        run_pipe = if od(py) > od(px) { py } else { px };
                        if let Some((zi, ub)) = list.iter().find(|(z, _)| z != x && z != y) {
                            branch = Some((m.elements[*zi].id, m.elements[*zi].pipe));
                            let n = cross(*ux, *ub);
                            if norm(n) > 1e-6 {
                                normal = Some(unit(n));
                            }
                        }
                        break 'find;
                    }
                }
            }
            let normal = match normal {
                Some(n) => n,
                None => {
                    // No straight run through it (a lateral, or a corner): the plane of its first two legs.
                    let n = list.iter().flat_map(|(_, a)| list.iter().map(move |(_, b)| cross(*a, *b))).find(|n| norm(*n) > 1e-6).map(unit);
                    if list.len() >= 3 {
                        g.warnings.push(format!("The tee at node {} has no straight run through it: its in-plane direction is taken from its first two legs.", e.to));
                    }
                    n.unwrap_or([0.0, 1.0, 0.0])
                }
            };
            let point = g.node_point[&e.to];
            g.tees.push(Tee { node: e.to, point, kind: tee, pad, pipe: run_pipe, normal, branch });
        }
        Ok(g)
    }

    /// The position along a segment at fraction `s` (0 at a, 1 at b), and the direction there.
    pub fn at(&self, seg: &Seg, s: f64) -> (V, V) {
        let (pa, pb) = (self.points[seg.a].p, self.points[seg.b].p);
        match seg.shape {
            Shape::Straight => (add(pa, scale(sub(pb, pa), s)), unit(sub(pb, pa))),
            Shape::Arc { centre, normal, r, angle } => {
                let ra = unit(sub(pa, centre));
                let tan0 = cross(normal, ra);
                let phi = angle * s;
                let rp = add(scale(ra, phi.cos()), scale(tan0, phi.sin()));
                (add(centre, scale(rp, r)), unit(cross(normal, rp)))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Comp;

    #[test]
    fn a_reducing_run_and_two_bends_at_a_node() {
        use crate::doc::{Item, Op};
        use crate::model::{Element, Pipe, TeeKind};
        // A tee at 20 on a run that reduces from 8" (10–20) to 6" (20–30), with a 4" branch: the
        // run's size is the 8", whichever run element is first in the table (0.7.21).
        for order in [false, true] {
            let mut d = crate::examples::table("t", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 3.0, 0.0, 0.0), (20, 40, 0.0, 2.0, 0.0)]);
            let six = d.m.pipes[0].id;
            d.apply(Op::Add { item: Item::Pipe(Pipe::std(0, "8", "40")), after: None }).unwrap();
            let eight = d.m.pipes.last().unwrap().id;
            let mut a = d.m.elements[0].clone();
            a.pipe = eight;
            a.comp = Comp::Tee { tee: TeeKind::Welding, pad: 0.0 };
            d.apply(Op::Set { item: Item::Element(a) }).unwrap();
            if order {
                let b = d.m.elements[1].clone();
                d.apply(Op::Delete { ids: vec![b.id] }).unwrap();
                d.apply(Op::Add { item: Item::Element(Element { id: 0, ..b }), after: None }).unwrap();
                d.m.elements.rotate_right(1);
            }
            let g = Geom::build(&d.m).unwrap();
            assert_eq!(g.tees[0].pipe, eight, "order {order}: {}", if g.tees[0].pipe == six { "6\"" } else { "?" });
        }
        // A second bend at a node is refused with a clear message (0.7.21).
        let mut d = crate::examples::table("b", &[(10, 20, 3.0, 0.0, 0.0), (30, 20, 0.0, 0.0, -3.0)]);
        let mut a = d.m.elements[0].clone();
        a.comp = Comp::Bend { bend: BendKind::Long, r: 0.0 };
        d.apply(Op::Set { item: Item::Element(a) }).unwrap();
        let mut b = d.m.elements[1].clone();
        b.comp = Comp::Bend { bend: BendKind::Long, r: 0.0 };
        let e = d.apply(Op::Set { item: Item::Element(b) }).unwrap_err();
        assert!(e.contains("Two elements put a bend at node 20"), "{e}");
    }

    #[test]
    fn two_nodes_at_one_place_are_not_joined() {
        use crate::doc::{Item, Op};
        use crate::model::Element;
        // 0.7.19: a second line typed from the origin (node 30 on node 10's place, 40 on 20's) was
        // joined to the first through the shared points, with no warning.
        let mut d = crate::examples::table("two", &[(10, 20, 3.0, 0.0, 0.0)]);
        let e0 = d.m.elements[0].clone();
        d.apply(Op::Add { item: Item::Element(Element { id: 0, from: 30, to: 40, ..e0 }), after: None }).unwrap();
        let g = Geom::build(&d.m).unwrap();
        assert_ne!(g.node_point[&10], g.node_point[&30]);
        assert_ne!(g.node_point[&20], g.node_point[&40]);
        assert!(g.warnings.iter().any(|w| w.contains("Nodes 10 and 30")), "{:?}", g.warnings);
        // The same node reached twice (a loop closing on itself) is still one point.
        let one = crate::examples::table("L", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 0.0, 2.0, 0.0)]);
        let g1 = Geom::build(&one.m).unwrap();
        assert!(g1.warnings.is_empty() && g1.points.len() == 3);
    }

    #[test]
    fn jacketed_pipe() {
        use crate::doc::{Item, Op};
        use crate::model::{Element, Jacket, Pipe};
        // An L of 4" with a bend at 20, in a 6" jacket on both elements.
        let mut d = crate::examples::table("L", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 0.0, 2.0, 0.0)]);
        let core = Pipe::std(d.m.pipes[0].id, "4", "40");
        d.apply(Op::Set { item: Item::Pipe(core) }).unwrap();
        let mut e = d.m.elements[0].clone();
        e.comp = Comp::Bend { bend: BendKind::Long, r: 0.0 };
        d.apply(Op::Set { item: Item::Element(e) }).unwrap();
        let bare = Geom::build(&d.m).unwrap();
        let pcf_bare = crate::export::pcf(&d.m).unwrap();
        d.apply(Op::Add { item: Item::Pipe(Pipe::std(0, "6", "40")), after: None }).unwrap();
        let jp = d.m.pipes.last().unwrap().id;
        let (mat, cond) = (d.m.materials[0].id, d.m.conds[0].id);
        d.apply(Op::SetJackets { list: vec![Jacket { id: 1, name: "J".into(), pipe: jp, material: mat, cond }] }).unwrap();
        for e in d.m.elements.clone() {
            d.apply(Op::Set { item: Item::Element(Element { jacket: 1, ..e }) }).unwrap();
        }
        // Every segment has a twin on the same points, with the jacket's pipe; the arcs keep the
        // core's radius.
        let g = Geom::build(&d.m).unwrap();
        assert_eq!(g.segs.len(), 2 * bare.segs.len());
        assert_eq!(g.points.len(), bare.points.len());
        for (a, b) in bare.segs.iter().zip(&g.segs[bare.segs.len()..]) {
            assert!(b.jacket && b.a == a.a && b.b == a.b && b.pipe == jp && b.element == a.element && (b.length - a.length).abs() < 1e-15);
        }
        // The .pcf file and the isometric draw the line once.
        assert_eq!(crate::export::pcf(&d.m).unwrap(), pcf_bare);
        // The jacket's wall is checked under its own pressure.
        let mut c = d.m.conds[0].clone();
        c.p[0] = 10e5;
        d.apply(Op::Set { item: Item::Cond(c) }).unwrap();
        crate::examples::support(&mut d, 10, crate::model::SupKind::Anchor, "A");
        let r = crate::solve::analyze(&d.m).unwrap();
        assert!(r.walls.iter().any(|w| w.at == "jacket") && r.walls.iter().any(|w| w.at == "jacket bend"));
        assert!(r.warnings.is_empty(), "{:?}", r.warnings);
        // A file keeps the jackets.
        let (m2, warn) = crate::model::from_json(&crate::model::to_json(&d.m)).unwrap();
        assert!(warn.is_empty() && m2.jackets == d.m.jackets && m2.elements.iter().all(|e| e.jacket == 1));
        // Refused: a pipe a jacket uses deleted; a jacket narrower inside than the core; a jacket
        // on a tee or with a cold spring.
        assert!(d.apply(Op::Delete { ids: vec![jp] }).is_err());
        let mut narrow = d.m.jackets.clone();
        narrow[0].pipe = d.m.pipes[0].id;
        assert!(d.apply(Op::SetJackets { list: narrow }).is_err());
        let mut e = d.m.elements[1].clone();
        e.comp = Comp::Tee { tee: crate::model::TeeKind::Welding, pad: 0.0 };
        assert!(d.apply(Op::Set { item: Item::Element(e) }).is_err());
        let mut e = d.m.elements[1].clone();
        e.cold = 0.01;
        assert!(d.apply(Op::Set { item: Item::Element(e) }).is_err());
        // Without the jacket the elements are bare again.
        d.apply(Op::SetJackets { list: vec![] }).unwrap();
        assert!(d.m.elements.iter().all(|e| e.jacket == 0));
        // A file whose jacket went missing opens with bare pipe.
        let mut v: serde_json::Value = serde_json::from_str(&crate::model::to_json(&m2)).unwrap();
        v.as_object_mut().unwrap().remove("jackets");
        let text = v.to_string();
        let (m3, warn) = crate::model::from_json(&text).unwrap();
        assert!(m3.elements.iter().all(|e| e.jacket == 0) && warn.iter().any(|w| w.contains("bare pipe")), "{warn:?}");
    }

    #[test]
    fn a_bend_becomes_an_arc() {
        // An L: 10 → 20 along X 3 m, 20 → 30 along Y 2 m, a long-radius bend at 20 (6": R = 228.6 mm).
        let mut d = crate::examples::table("L", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 0.0, 2.0, 0.0)]);
        let mut e = d.m.elements[0].clone();
        e.comp = Comp::Bend { bend: BendKind::Long, r: 0.0 };
        d.apply(crate::doc::Op::Set { item: crate::doc::Item::Element(e) }).unwrap();
        let g = Geom::build(&d.m).unwrap();
        let r = 0.2286;
        assert_eq!(g.segs.len(), 4);
        let near = g.points.iter().find(|p| p.label == "20 near").unwrap();
        assert!((near.p[0] - (3.0 - r)).abs() < 1e-12);
        let mid = &g.points[g.node_point[&20]];
        // The middle of a 90° arc is r(1 − 1/√2) from the corner along both legs.
        let off = r * (1.0 - 0.5f64.sqrt());
        assert!((mid.p[0] - (3.0 - off)).abs() < 1e-12 && (mid.p[1] - off).abs() < 1e-12, "{:?}", mid.p);
        let arc = g.segs.iter().find(|s| matches!(s.shape, Shape::Arc { .. })).unwrap();
        let (p1, t1) = g.at(arc, 1.0);
        assert!(dist(p1, mid.p) < 1e-12 && (dot(t1, unit([1.0, 1.0, 0.0])) - 1.0).abs() < 1e-12);
        let total: f64 = g.segs.iter().map(|s| s.length).sum();
        assert!((total - (5.0 - 2.0 * r + r * std::f64::consts::FRAC_PI_2)).abs() < 1e-12);
    }
}
