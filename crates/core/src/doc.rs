//! The open document: the model, its file, and undo/redo. The window sends edit operations; each
//! runs on a copy and is kept only if the result lays out and passes `Model::check`, so a failed
//! edit leaves the model exactly as it was (Plan's pattern: ops in, whole-model snapshots for undo).

use crate::model::{Cond, Element, Load, LoadCase, Material, Model, Nozzle, Pipe, Project, Settings, Support};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// One item of the model, for adding or replacing. A support carries nine cases' movements
/// (0.7.10), so its variant is the large one; an item is one edit at a time, not stored in bulk.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[allow(clippy::large_enum_variant)]
pub enum Item {
    Element(Element),
    Pipe(Pipe),
    Material(Material),
    Cond(Cond),
    Support(Support),
    Nozzle(Nozzle),
    Load(Load),
    Case(LoadCase),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum Op {
    /// Add an item; the model gives it a new id. An element is placed after the element `after`
    /// in the table (or at the end).
    Add { item: Item, after: Option<u32> },
    /// Replace the item that has the same id.
    Set { item: Item },
    /// Delete items by id. Deleting elements removes the nodes left without one, with the supports,
    /// nozzles and loads on them. A pipe, material or line conditions still in use is kept.
    Delete { ids: Vec<u32> },
    /// Move the first node of a connected piece (the others follow).
    SetStart { num: u32, p: [f64; 3] },
    /// Split an element at a fraction of its length with a new node.
    Split { id: u32, at: f64 },
    /// Number the nodes again in table order: start, start + step, …
    Renumber { start: u32, step: u32 },
    /// Turn a straight element into an expansion loop in its middle: out by `height` (sideways in
    /// the horizontal plane, or up when `up`), across by `width`, and back, with long-radius bends.
    Loop { id: u32, width: f64, height: f64, up: bool },
    /// Copy the elements `ids` (with their components and the supports on their nodes) and join the
    /// copy to node `at`, mirrored across the plane normal to axis 0, 1 or 2 (X, Y, Z) if given.
    Duplicate { ids: Vec<u32>, at: u32, mirror: Option<u8> },
    SetSettings { s: Settings, units: String },
    SetMeta { name: String, notes: String, project: Project },
    /// Replace the load cases (turns automatic cases off).
    SetCases { cases: Vec<LoadCase> },
    /// Replace the rotating equipment list.
    SetEquipment { list: Vec<crate::equip::Equipment> },
    /// Replace the flange leakage checks.
    SetFlanges { list: Vec<crate::flange::Flange> },
    /// Replace the relief valves.
    SetReliefs { list: Vec<crate::relief::Relief> },
    SetSoils { list: Vec<crate::soil::Soil> },
    /// Replace the jackets (0.7.13); elements whose jacket went are bare again.
    SetJackets { list: Vec<crate::model::Jacket> },
    /// Replace the pressure vessels.
    SetVessels { list: Vec<crate::vessel::Vessel> },
    /// Replace the thermowells (0.7.9).
    SetThermowells { list: Vec<crate::thermowell::Thermowell> },
    /// Replace the fluids (0.8.1); new ones (number 0) are numbered.
    SetFluids { list: Vec<crate::fluid::Fluid> },
    /// The names of the load patterns of your own, F1 first (0.8.3).
    SetPatterns { list: Vec<String> },
    /// The report builder's choices (0.7.23).
    SetReport { report: crate::model::ReportSetup },
    /// Build the recommended load cases again (turns automatic cases on).
    RecommendCases,
    Batch(Vec<Op>),
}

#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub m: Model,
    pub path: Option<String>,
    pub dirty: bool,
    /// What the last edit changed besides itself (0.7.25: a combination that lost a part when the
    /// load cases were built again), for the window to say.
    pub notes: Vec<String>,
    undo: Vec<Model>,
    redo: Vec<Model>,
    /// Each state's number, the states' on the undo and redo lists, and the one last saved or
    /// opened (0.7.20: undoing back to the saved state still showed unsaved changes).
    state: u64,
    states: u64,
    undo_n: Vec<u64>,
    redo_n: Vec<u64>,
    saved: Option<u64>,
}

const UNDO_LIMIT: usize = 200;

impl Doc {
    pub fn new(m: Model) -> Doc {
        Doc { m, saved: Some(0), ..Default::default() }
    }
    /// The model as it is now is the file's.
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.state);
        self.dirty = false;
    }
    /// The model as it is now is in no file (an import, a recovered model).
    pub fn mark_unsaved(&mut self) {
        self.saved = None;
        self.dirty = true;
    }
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Apply an edit. Returns the ids it created.
    pub fn apply(&mut self, op: Op) -> Result<Vec<u32>, String> {
        let mut m = self.m.clone();
        let mut created = vec![];
        exec(&mut m, op, &mut created)?;
        self.notes = finish(&mut m)?;
        if m == self.m {
            return Ok(created);
        }
        let old = std::mem::replace(&mut self.m, m);
        self.undo.push(old);
        self.undo_n.push(self.state);
        if self.undo.len() > UNDO_LIMIT {
            self.undo.remove(0);
            self.undo_n.remove(0);
        }
        self.redo.clear();
        self.redo_n.clear();
        self.states += 1;
        self.state = self.states;
        self.dirty = true;
        Ok(created)
    }

    pub fn undo(&mut self) -> bool {
        match self.undo.pop() {
            Some(m) => {
                self.redo.push(std::mem::replace(&mut self.m, m));
                self.redo_n.push(self.state);
                self.state = self.undo_n.pop().unwrap_or(0);
                self.dirty = self.saved != Some(self.state);
                true
            }
            None => false,
        }
    }

    pub fn redo(&mut self) -> bool {
        match self.redo.pop() {
            Some(m) => {
                self.undo.push(std::mem::replace(&mut self.m, m));
                self.undo_n.push(self.state);
                self.state = self.redo_n.pop().unwrap_or(0);
                self.dirty = self.saved != Some(self.state);
                true
            }
            None => false,
        }
    }
}

/// After every edit: lay the nodes out, drop what hangs on vanished nodes, rebuild automatic cases,
/// and check every rule.
fn finish(m: &mut Model) -> Result<Vec<String>, String> {
    let mut notes = vec![];
    m.layout()?;
    let nodes: HashSet<u32> = m.nodes.iter().map(|n| n.num).collect();
    m.supports.retain(|s| nodes.contains(&s.node));
    m.nozzles.retain(|s| nodes.contains(&s.node));
    m.loads.retain(|s| nodes.contains(&s.node));
    m.reliefs.retain(|s| nodes.contains(&s.node));
    if m.settings.harmonic.as_ref().is_some_and(|h| !nodes.contains(&h.node)) {
        m.settings.harmonic = None;
    }
    // A thermowell whose node went stays, on its own (0.7.20: it blocked the edit).
    for w in &mut m.thermowells {
        if w.node != 0 && !nodes.contains(&w.node) {
            w.node = 0;
        }
    }
    // Equipment, and vessel nozzles linked to the piping, keep only nozzles that are still there.
    let zs: HashSet<u32> = m.nozzles.iter().map(|z| z.id).collect();
    for e in &mut m.equipment {
        e.nozzles.retain(|id| zs.contains(id));
    }
    for v in &mut m.vessels {
        for z in &mut v.nozzles {
            if z.link != 0 && !zs.contains(&z.link) {
                z.link = 0;
            }
        }
    }
    // Flange checks keep only elements that are still there.
    let els: HashSet<u32> = m.elements.iter().map(|e| e.id).collect();
    m.flanges.retain(|f| els.contains(&f.element));
    if m.settings.auto_cases {
        notes = crate::cases::rebuild(m);
    }
    // The report keeps only load cases that are still there.
    let cs: HashSet<u32> = m.cases.iter().map(|c| c.id).collect();
    m.report.cases.retain(|id| cs.contains(id));
    m.next = m.next.max(m.max_id() + 1);
    m.check()?;
    Ok(notes)
}

/// Renames nodes everywhere something sits on one (0.7.20: Renumber and a rename in the table moved
/// supports, nozzles and loads only, so relief valves and the harmonic load were dropped and a
/// thermowell blocked the edit).
fn remap_nodes(m: &mut Model, map: &HashMap<u32, u32>) {
    let to = |n: &mut u32| {
        if let Some(&x) = map.get(n) {
            *n = x;
        }
    };
    for n in &mut m.nodes {
        to(&mut n.num);
    }
    for s in &mut m.supports {
        to(&mut s.node);
    }
    for s in &mut m.nozzles {
        to(&mut s.node);
    }
    for s in &mut m.loads {
        to(&mut s.node);
    }
    for r in &mut m.reliefs {
        to(&mut r.node);
    }
    for w in &mut m.thermowells {
        to(&mut w.node);
    }
    if let Some(h) = &mut m.settings.harmonic {
        to(&mut h.node);
    }
}

fn fresh(m: &mut Model) -> u32 {
    let id = m.next.max(m.max_id() + 1);
    m.next = id + 1;
    id
}

/// A node number not in use, near `want`.
pub fn free_num(m: &Model, want: u32) -> u32 {
    let used: HashSet<u32> = m.node_order().into_iter().collect();
    (want.max(1)..).find(|n| !used.contains(n)).unwrap_or(want)
}

fn exec(m: &mut Model, op: Op, created: &mut Vec<u32>) -> Result<(), String> {
    // Supports, nozzles and loads go on nodes that exist.
    let on = |m: &Model, n: u32| if m.node_order().contains(&n) { Ok(()) } else { Err(format!("There is no node {n} in the model.")) };
    match &op {
        Op::Add { item: Item::Support(x), .. } | Op::Set { item: Item::Support(x) } => on(m, x.node)?,
        Op::Add { item: Item::Nozzle(x), .. } | Op::Set { item: Item::Nozzle(x) } => on(m, x.node)?,
        Op::Add { item: Item::Load(x), .. } | Op::Set { item: Item::Load(x) } => on(m, x.node)?,
        _ => {}
    }
    match op {
        Op::Add { item, after } => {
            let id = fresh(m);
            created.push(id);
            match item {
                Item::Element(mut x) => {
                    x.id = id;
                    let at = after.and_then(|a| m.elements.iter().position(|e| e.id == a)).map(|i| i + 1).unwrap_or(m.elements.len());
                    m.elements.insert(at, x);
                }
                Item::Pipe(mut x) => {
                    x.id = id;
                    m.pipes.push(x);
                }
                Item::Material(mut x) => {
                    x.id = id;
                    m.materials.push(x);
                }
                Item::Cond(mut x) => {
                    x.id = id;
                    m.conds.push(x);
                }
                Item::Support(mut x) => {
                    x.id = id;
                    m.supports.push(x);
                }
                Item::Nozzle(mut x) => {
                    // One nozzle per node: a new one on a node that has one takes its place and its
                    // number, so equipment and vessel links to it hold (0.7.20: they were lost).
                    match m.nozzles.iter().position(|z| z.node == x.node) {
                        Some(k) => {
                            x.id = m.nozzles[k].id;
                            created.pop();
                            created.push(x.id);
                            m.nozzles[k] = x;
                        }
                        None => {
                            x.id = id;
                            m.nozzles.push(x);
                        }
                    }
                }
                Item::Load(mut x) => {
                    x.id = id;
                    m.loads.push(x);
                }
                Item::Case(mut x) => {
                    x.id = id;
                    m.cases.push(x);
                    m.settings.auto_cases = false;
                }
            }
        }
        Op::Set { item } => {
            fn put<T>(v: &mut [T], id: impl Fn(&T) -> u32, x: T) -> Result<(), String> {
                let want = id(&x);
                match v.iter_mut().find(|y| id(y) == want) {
                    Some(y) => {
                        *y = x;
                        Ok(())
                    }
                    None => Err("That item is no longer in the model.".into()),
                }
            }
            match item {
                Item::Element(x) => {
                    // Renaming a node in the table renames it in supports, nozzles and loads too,
                    // when no other element still uses the old number.
                    let old = m.elements.iter().find(|e| e.id == x.id).map(|e| (e.from, e.to));
                    // 0.8.0: your own factors belong to the component they were given for: a new kind
                    // of component (a pipe made a bend, say) starts from the calculated ones.
                    let mut x = x;
                    if let Some(prev) = m.elements.iter().find(|e| e.id == x.id) {
                        if std::mem::discriminant(&prev.comp) != std::mem::discriminant(&x.comp) && prev.sif == x.sif {
                            x.sif = None;
                        }
                    }
                    let (nf, nt) = (x.from, x.to);
                    put(&mut m.elements, |e| e.id, x)?;
                    if let Some((of, ot)) = old {
                        for (o, n) in [(of, nf), (ot, nt)] {
                            if o != n && !m.elements.iter().any(|e| e.from == o || e.to == o) {
                                remap_nodes(m, &HashMap::from([(o, n)]));
                            }
                        }
                    }
                }
                Item::Pipe(x) => put(&mut m.pipes, |e| e.id, x)?,
                Item::Material(x) => put(&mut m.materials, |e| e.id, x)?,
                Item::Cond(x) => put(&mut m.conds, |e| e.id, x)?,
                Item::Support(x) => put(&mut m.supports, |e| e.id, x)?,
                Item::Nozzle(x) => put(&mut m.nozzles, |e| e.id, x)?,
                Item::Load(x) => put(&mut m.loads, |e| e.id, x)?,
                Item::Case(x) => {
                    put(&mut m.cases, |e| e.id, x)?;
                    m.settings.auto_cases = false;
                }
            }
        }
        Op::Delete { ids } => {
            let ids: HashSet<u32> = ids.into_iter().collect();
            let in_use = |id: u32, m: &Model| m.elements.iter().any(|e| !ids.contains(&e.id) && (e.pipe == id || e.material == id || e.cond == id || matches!(e.comp, crate::model::Comp::Reducer { to } if to == id)));
            for id in &ids {
                let prop = m.pipes.iter().any(|x| x.id == *id) || m.materials.iter().any(|x| x.id == *id) || m.conds.iter().any(|x| x.id == *id);
                if prop && in_use(*id, m) {
                    return Err("That pipe, material or set of line conditions is still used by an element.".into());
                }
                if prop && m.jackets.iter().any(|j| j.pipe == *id || j.material == *id || j.cond == *id) {
                    return Err("That pipe, material or set of line conditions is still used by a jacket.".into());
                }
            }
            if m.cases.iter().any(|c| ids.contains(&c.id)) {
                m.settings.auto_cases = false;
            }
            m.elements.retain(|x| !ids.contains(&x.id));
            m.pipes.retain(|x| !ids.contains(&x.id));
            m.materials.retain(|x| !ids.contains(&x.id));
            m.conds.retain(|x| !ids.contains(&x.id));
            m.supports.retain(|x| !ids.contains(&x.id));
            m.nozzles.retain(|x| !ids.contains(&x.id));
            m.loads.retain(|x| !ids.contains(&x.id));
            // A range that used a deleted case goes with it.
            let mut gone: HashSet<u32> = ids.clone();
            loop {
                let before: Vec<u32> = m.cases.iter().map(|c| c.id).collect();
                m.cases.retain(|c| !gone.contains(&c.id) && !matches!(c.recipe, crate::model::Recipe::Range { a, b } if gone.contains(&a) || gone.contains(&b)));
                // A combination loses the deleted cases; with none left it goes too.
                for c in &mut m.cases {
                    if let crate::model::Recipe::Combo { parts, .. } = &mut c.recipe {
                        parts.retain(|p| !gone.contains(&p.case));
                    }
                }
                m.cases.retain(|c| !matches!(&c.recipe, crate::model::Recipe::Combo { parts, .. } if parts.is_empty()));
                // A case that took a deleted case's support states takes its own again.
                for c in &mut m.cases {
                    if gone.contains(&c.states) {
                        c.states = 0;
                    }
                }
                if m.cases.len() == before.len() {
                    break;
                }
                let left: HashSet<u32> = m.cases.iter().map(|c| c.id).collect();
                gone.extend(before.into_iter().filter(|i| !left.contains(i)));
            }
        }
        Op::SetStart { num, p } => {
            if !p.iter().all(|v| v.is_finite()) {
                return Err("The coordinates must be numbers.".into());
            }
            let roots = roots(m);
            if !roots.contains(&num) {
                return Err(format!("Node {num} is placed by its elements: change their DX, DY, DZ, or move the first node of its run."));
            }
            if let Some(n) = m.nodes.iter_mut().find(|n| n.num == num) {
                n.x = p[0];
                n.y = p[1];
                n.z = p[2];
            }
        }
        Op::Split { id, at } => {
            if !(at > 0.0 && at < 1.0) {
                return Err("The new node must be inside the element.".into());
            }
            let i = m.elements.iter().position(|e| e.id == id).ok_or("That element is no longer in the model.")?;
            let e = m.elements[i].clone();
            // 0.7.20: a valve or other rigid part stays rigid on both sides, its weight shared; a
            // joint or a reducer cannot be cut (the first part became plain pipe).
            use crate::model::Comp;
            let (ca, cb) = match &e.comp {
                Comp::Rigid { rigid, mass } => (Comp::Rigid { rigid: *rigid, mass: mass * at }, Comp::Rigid { rigid: *rigid, mass: mass * (1.0 - at) }),
                Comp::Bellows(_) => return Err("An expansion joint cannot take a node inside it: put the node on the pipe next to it.".into()),
                Comp::Reducer { .. } => return Err("A reducer cannot take a node inside it: put the node on the pipe next to it.".into()),
                // A bend or tee is at the To node: it stays with the second part.
                c => (Comp::Pipe, c.clone()),
            };
            let num = free_num(m, (e.from + (e.to.max(e.from) - e.to.min(e.from)) / 2).max(e.from.min(e.to) + 1));
            // A cold spring is shared in proportion, so the cut stays the same in total (found by the
            // 0.6.0 review: both parts kept all of it).
            // Your own factors (0.7.28) go with the component, at the To node; a rigid part keeps
            // them on both sides.
            let sa = if matches!(e.comp, Comp::Rigid { .. }) { e.sif.clone() } else { None };
            let a = Element { d: e.d.map(|v| v * at), to: num, comp: ca, cold: e.cold * at, sif: sa, ..e.clone() };
            let b = Element { id: fresh(m), from: num, d: e.d.map(|v| v * (1.0 - at)), cold: e.cold * (1.0 - at), comp: cb, ..e };
            created.push(b.id);
            m.elements[i] = a;
            m.elements.insert(i + 1, b);
        }
        Op::Renumber { start, step } => {
            if start == 0 || step == 0 {
                return Err("Node numbers start at 1 and step by at least 1.".into());
            }
            let order = m.node_order();
            let too_big = || "Those numbers would go past the largest node number: start lower or use a smaller step.".to_string();
            let map: HashMap<u32, u32> = order.iter().enumerate().map(|(i, n)| Ok((*n, step.checked_mul(i as u32).and_then(|x| x.checked_add(start)).ok_or_else(too_big)?))).collect::<Result<_, String>>()?;
            for e in &mut m.elements {
                e.from = map[&e.from];
                e.to = map[&e.to];
            }
            remap_nodes(m, &map);
            m.settings.step = step;
        }
        Op::Loop { id, width, height, up } => {
            let i = m.elements.iter().position(|e| e.id == id).ok_or("That element is no longer in the model.")?;
            let e = m.elements[i].clone();
            if !matches!(e.comp, crate::model::Comp::Pipe) {
                return Err("An expansion loop goes in a straight piece of pipe: choose an element with no component.".into());
            }
            let l = e.length();
            if !(width > 0.0 && height > 0.0 && width.is_finite() && height.is_finite()) {
                return Err("The loop needs a width and a height.".into());
            }
            let u = crate::mat::unit(e.d);
            let side = if up { [0.0, 1.0, 0.0] } else { crate::mat::unit(crate::mat::cross([0.0, 1.0, 0.0], u)) };
            if crate::mat::norm(side) < 0.5 || crate::mat::dot(side, u).abs() > 1e-6 {
                return Err("A loop sideways needs a horizontal pipe; a loop upwards needs a pipe that is not vertical.".into());
            }
            let rb = crate::geom::bend_radius(m, crate::model::BendKind::Long, 0.0, e.pipe);
            if width < 2.0 * rb + 1e-6 || height < 2.0 * rb + 1e-6 || l < width + 2.0 * rb + 1e-6 {
                return Err(format!("The loop does not fit: with {:.0} mm bends it needs a width and height of at least {:.0} mm, and an element longer than the width by {:.0} mm.", rb * 1000.0, 2000.0 * rb, 2000.0 * rb));
            }
            let a = (l - width) / 2.0;
            let step = m.settings.step.max(1);
            let mut nums = vec![];
            let mut want = e.from.min(e.to) + 1;
            for _ in 0..4 {
                let n = free_num(m, want);
                // Keep the four new numbers apart from each other too.
                let n = (n..).find(|x| !nums.contains(x) && !m.node_order().contains(x)).unwrap_or(n);
                nums.push(n);
                want = n + 1;
            }
            let _ = step;
            let legs: [(f64, [f64; 3]); 5] = [(a, u), (height, side), (width, u), (height, crate::mat::scale(side, -1.0)), (a, u)];
            let ends = [e.from, nums[0], nums[1], nums[2], nums[3], e.to];
            let mut new = vec![];
            for k in 0..5 {
                let d = crate::mat::scale(legs[k].1, legs[k].0);
                let comp = if k < 4 { crate::model::Comp::Bend { bend: crate::model::BendKind::Long, r: 0.0 } } else { crate::model::Comp::Pipe };
                let id = if k == 0 { e.id } else { fresh(m) };
                if k > 0 {
                    created.push(id);
                }
                // A cold spring goes to the loop's last straight (bends cannot have one), and so do your
                // own factors at the To node (0.8.0: they went to the new bends too, in place of
                // their higher calculated SIFs).
                new.push(Element { id, from: ends[k], to: ends[k + 1], d, comp, cold: if k == 4 { e.cold } else { 0.0 }, sif: if k == 4 { e.sif.clone() } else { None }, ..e.clone() });
            }
            m.elements.splice(i..=i, new);
        }
        Op::Duplicate { ids, at, mirror } => {
            if !m.node_order().contains(&at) {
                return Err(format!("There is no node {at} to join the copy to."));
            }
            let picked: Vec<Element> = m.elements.iter().filter(|e| ids.contains(&e.id)).cloned().collect();
            if picked.is_empty() {
                return Err("Choose the elements to copy.".into());
            }
            if mirror.is_some_and(|a| a > 2) {
                return Err("Mirror across X, Y or Z.".into());
            }
            // The section's first node joins `at`; the others get new numbers after the largest.
            let first = picked[0].from;
            let step = m.settings.step.max(1);
            let mut next = m.node_order().into_iter().max().unwrap_or(0);
            let mut map: HashMap<u32, u32> = HashMap::new();
            map.insert(first, at);
            let mut out = vec![];
            for e in &picked {
                for n in [e.from, e.to] {
                    map.entry(n).or_insert_with(|| {
                        next = (next / step + 1) * step;
                        next
                    });
                }
                let mut d = e.d;
                if let Some(ax) = mirror {
                    d[ax as usize] = -d[ax as usize];
                }
                // A hinged joint's pin is a direction too.
                let mut comp = e.comp.clone();
                if let (Some(ax), crate::model::Comp::Bellows(b)) = (mirror, &mut comp) {
                    b.pin[ax as usize] = -b.pin[ax as usize];
                }
                let id = fresh(m);
                created.push(id);
                out.push(Element { id, from: map[&e.from], to: map[&e.to], d, comp, ..e.clone() });
            }
            m.elements.extend(out);
            let sups: Vec<Support> = m.supports.iter().filter(|s| s.node != first && map.contains_key(&s.node)).cloned().collect();
            for mut s in sups {
                s.id = fresh(m);
                s.node = map[&s.node];
                // 0.7.20: every direction is mirrored (springs and rotational springs too, not only
                // restraints), and so are the loads.
                if let (Some(ax), crate::model::SupKind::Restraint { dir } | crate::model::SupKind::Spring { dir, .. } | crate::model::SupKind::Rotspring { dir, .. }) = (mirror, &mut s.kind) {
                    dir[ax as usize] = -dir[ax as usize];
                }
                created.push(s.id);
                m.supports.push(s);
            }
            let loads: Vec<crate::model::Load> = m.loads.iter().filter(|l| l.node != first && map.contains_key(&l.node)).cloned().collect();
            for mut l in loads {
                l.id = fresh(m);
                l.node = map[&l.node];
                if let Some(ax) = mirror {
                    // A force is mirrored; a moment is a turning, mirrored the other way.
                    let a = ax as usize;
                    l.f[a] = -l.f[a];
                    for k in 0..3 {
                        if k != a {
                            l.m[k] = -l.m[k];
                        }
                    }
                }
                created.push(l.id);
                m.loads.push(l);
            }
        }
        Op::SetSettings { s, units } => {
            if units != "SI" && units != "US" {
                return Err("Units are SI or US.".into());
            }
            m.settings = s;
            m.units = units;
        }
        Op::SetMeta { name, notes, project } => {
            m.name = if name.trim().is_empty() { "Untitled".into() } else { name };
            m.notes = notes;
            m.project = project;
        }
        Op::SetEquipment { list } => {
            m.equipment = list;
        }
        Op::SetFlanges { list } => {
            m.flanges = list;
        }
        Op::SetReliefs { list } => {
            m.reliefs = list;
        }
        Op::SetSoils { list } => {
            m.soils = list;
            // Elements in a soil that went are above ground again.
            let ids: Vec<u32> = m.soils.iter().map(|s| s.id).collect();
            for e in &mut m.elements {
                if !ids.contains(&e.soil) {
                    e.soil = 0;
                }
            }
        }
        Op::SetJackets { list } => {
            m.jackets = list;
            let ids: Vec<u32> = m.jackets.iter().map(|j| j.id).collect();
            for e in &mut m.elements {
                if !ids.contains(&e.jacket) {
                    e.jacket = 0;
                }
            }
        }
        Op::SetVessels { list } => {
            m.vessels = list;
        }
        Op::SetPatterns { list } => {
            m.patterns = list;
        }
        Op::SetReport { report } => {
            m.report = report;
        }
        Op::SetThermowells { list } => {
            m.thermowells = list;
        }
        Op::SetFluids { list } => {
            m.fluids = list;
            crate::fluid::number(&mut m.fluids);
        }
        Op::SetCases { cases } => {
            // Changing the cases themselves turns their automatic building off; adding, editing or
            // removing combinations (0.7.6) does not: they are kept when the cases are built again.
            let plain = |l: &[LoadCase]| l.iter().filter(|c| !matches!(c.recipe, crate::model::Recipe::Combo { .. })).cloned().collect::<Vec<_>>();
            if plain(&m.cases) != plain(&cases) {
                m.settings.auto_cases = false;
            }
            m.cases = cases;
            // New cases may come with id 0.
            let mut next = m.next.max(m.max_id() + 1);
            for c in &mut m.cases {
                if c.id == 0 {
                    c.id = next;
                    next += 1;
                }
            }
            m.next = next;
        }
        Op::RecommendCases => {
            m.settings.auto_cases = true;
        }
        Op::Batch(ops) => {
            for o in ops {
                exec(m, o, created)?;
            }
        }
    }
    Ok(())
}

/// The first node of each connected piece: the nodes whose coordinates are kept.
pub fn roots(m: &Model) -> Vec<u32> {
    let mut parent: HashMap<u32, u32> = HashMap::new();
    fn find(p: &mut HashMap<u32, u32>, x: u32) -> u32 {
        let mut r = x;
        while let Some(&q) = p.get(&r) {
            if q == r {
                break;
            }
            r = q;
        }
        p.insert(x, r);
        r
    }
    let order = m.node_order();
    for n in &order {
        parent.insert(*n, *n);
    }
    for e in &m.elements {
        let (a, b) = (find(&mut parent, e.from), find(&mut parent, e.to));
        if a != b {
            // Keep the earlier node as the root.
            let (ia, ib) = (order.iter().position(|x| *x == a), order.iter().position(|x| *x == b));
            if ia < ib {
                parent.insert(b, a);
            } else {
                parent.insert(a, b);
            }
        }
    }
    order.iter().copied().filter(|n| find(&mut parent, *n) == *n).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn el(from: u32, to: u32, d: [f64; 3]) -> Item {
        Item::Element(Element { from, to, d, pipe: 1, material: 2, cond: 3, ..Default::default() })
    }

    #[test]
    fn joint_kinds_pins_and_older_files() {
        use crate::model::{Bellows, Comp, JointKind};
        let mut d = crate::examples::table("Joints", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 0.4, 0.0, 0.0)]);
        let mut e = d.m.elements[1].clone();
        // A hinged joint's pin along the pipe is refused; across it is kept.
        e.comp = Comp::Bellows(Bellows { joint: JointKind::Hinged, pin: [1.0, 0.0, 0.0], ..Default::default() });
        assert!(d.apply(Op::Set { item: Item::Element(e.clone()) }).unwrap_err().contains("across the pipe"));
        e.comp = Comp::Bellows(Bellows { joint: JointKind::Hinged, pin: [0.0, 0.0, 1.0], ..Default::default() });
        d.apply(Op::Set { item: Item::Element(e.clone()) }).unwrap();
        assert_eq!(match d.m.elements[1].comp { Comp::Bellows(b) => b.pin_across([1.0, 0.0, 0.0]), _ => None }, Some([0.0, 0.0, 1.0]));
        // A negative friction is refused.
        e.comp = Comp::Bellows(Bellows { joint: JointKind::Slip, friction: -1.0, ..Default::default() });
        assert!(d.apply(Op::Set { item: Item::Element(e) }).is_err());
        // An older file's bellows (no kind, pin or friction) opens as a bellows.
        let mut v: serde_json::Value = serde_json::from_str(&crate::model::to_json(&d.m)).unwrap();
        let c = v["elements"][1]["comp"].as_object_mut().unwrap();
        for k in ["joint", "pin", "friction"] {
            c.remove(k);
        }
        let (m2, w) = crate::model::from_json(&v.to_string()).unwrap();
        assert!(w.is_empty());
        assert!(matches!(m2.elements[1].comp, Comp::Bellows(b) if b.joint == JointKind::Bellows && b.friction == 0.0));
    }

    #[test]
    fn own_spectra_and_missing_mass_settings() {
        let mut d = Doc::new(Model::new());
        let mut s = d.m.settings.clone();
        s.dir_spectra[2] = vec![[1.0, 0.3], [33.0, 0.1]];
        s.missing_mass = true;
        d.apply(Op::SetSettings { s: s.clone(), units: "SI".into() }).unwrap();
        // A file keeps them; a file without them (older) opens with none and no correction.
        let (m2, w) = crate::model::from_json(&crate::model::to_json(&d.m)).unwrap();
        assert!(w.is_empty() && m2.settings.dir_spectra == s.dir_spectra && m2.settings.missing_mass);
        let mut v: serde_json::Value = serde_json::from_str(&crate::model::to_json(&d.m)).unwrap();
        let st = v["settings"].as_object_mut().unwrap();
        st.remove("dir_spectra");
        st.remove("missing_mass");
        let (m3, w) = crate::model::from_json(&v.to_string()).unwrap();
        assert!(w.is_empty() && m3.settings.dir_spectra.iter().all(|x| x.is_empty()) && !m3.settings.missing_mass);
        // An own spectrum out of order, or with a negative acceleration, is refused.
        s.dir_spectra[0] = vec![[10.0, 0.3], [1.0, 0.1]];
        assert!(d.apply(Op::SetSettings { s: s.clone(), units: "SI".into() }).is_err());
        s.dir_spectra[0] = vec![[1.0, -0.3]];
        assert!(d.apply(Op::SetSettings { s, units: "SI".into() }).is_err());
    }

    #[test]
    fn a_table_lays_out_and_edits_undo() {
        let mut d = Doc::new(Model::new());
        d.apply(Op::Add { item: el(10, 20, [3.0, 0.0, 0.0]), after: None }).unwrap();
        d.apply(Op::Add { item: el(20, 30, [0.0, 0.0, -2.0]), after: None }).unwrap();
        let ids = d.apply(Op::Add { item: el(30, 40, [0.0, 4.0, 0.0]), after: None }).unwrap();
        let p = d.m.node(40).unwrap().p();
        assert_eq!(p, [3.0, 4.0, -2.0]);
        // A loop that does not close is refused and changes nothing.
        let before = d.m.clone();
        assert!(d.apply(Op::Add { item: el(40, 10, [0.0, 0.0, 1.0]), after: None }).is_err());
        assert_eq!(before, d.m);
        // Moving the start moves everything.
        d.apply(Op::SetStart { num: 10, p: [1.0, 1.0, 1.0] }).unwrap();
        assert_eq!(d.m.node(40).unwrap().p(), [4.0, 5.0, -1.0]);
        assert!(d.apply(Op::SetStart { num: 30, p: [0.0; 3] }).is_err());
        // Split, renumber, undo.
        d.apply(Op::Split { id: ids[0], at: 0.25 }).unwrap();
        assert_eq!(d.m.elements.len(), 4);
        let mid = d.m.elements[2].to;
        assert!((d.m.node(mid).unwrap().y - 2.0).abs() < 1e-12, "{:?}", d.m.nodes);
        d.apply(Op::Renumber { start: 100, step: 5 }).unwrap();
        assert_eq!(d.m.node_order(), vec![100, 105, 110, 115, 120]);
        assert!(d.undo() && d.undo());
        assert_eq!(d.m.node_order(), vec![10, 20, 30, 40]);
        // An expansion loop in the 3 m element 10–20: five elements, four bends, same end point.
        let mut d2 = Doc::new(Model::new());
        d2.apply(Op::Add { item: el(10, 20, [12.0, 0.0, 0.0]), after: None }).unwrap();
        let id = d2.m.elements[0].id;
        assert!(d2.apply(Op::Loop { id, width: 0.2, height: 3.0, up: false }).is_err());
        d2.apply(Op::Loop { id, width: 3.0, height: 2.5, up: false }).unwrap();
        assert_eq!(d2.m.elements.len(), 5);
        assert_eq!(d2.m.node(20).unwrap().p(), [12.0, 0.0, 0.0]);
        assert!(d2.m.nodes.iter().any(|n| (n.z.abs() - 2.5).abs() < 1e-12));
        assert!(crate::geom::Geom::build(&d2.m).unwrap().warnings.is_empty());
        // Copy it mirrored across X onto node 20: the copy runs back west.
        let ids: Vec<u32> = d2.m.elements.iter().map(|e| e.id).collect();
        d2.apply(Op::Duplicate { ids, at: 20, mirror: Some(0) }).unwrap();
        assert_eq!(d2.m.elements.len(), 10);
        let last = d2.m.elements.last().unwrap().to;
        assert!(d2.m.node(last).unwrap().x.abs() < 1e-9, "{:?}", d2.m.node(last));
        // Supports go with their node.
        d.apply(Op::Add { item: Item::Support(Support { node: 40, ..Default::default() }), after: None }).unwrap();
        let last = d.m.elements.last().unwrap().id;
        d.apply(Op::Delete { ids: vec![last] }).unwrap();
        assert!(d.m.supports.is_empty() && d.m.node(40).is_none());
        // A pipe in use cannot be deleted.
        assert!(d.apply(Op::Delete { ids: vec![1] }).is_err());
    }
}

/// 0.7.20: edits keep what sits on the nodes, components and links (the audit's M4–M6, N7–N10).
#[cfg(test)]
mod keep {
    use super::*;
    use crate::examples::get;
    use crate::model::{Comp, Element};

    fn doc(id: &str) -> Doc {
        Doc::new(get(id).expect("example"))
    }

    #[test]
    fn renumber_keeps_thermowells_reliefs_and_the_harmonic_load() {
        let mut d = doc("steam");
        let (w, h) = (d.m.thermowells[0].node, d.m.settings.harmonic.as_ref().unwrap().node);
        let order = d.m.node_order();
        d.apply(Op::Renumber { start: 100, step: 5 }).expect("renumber");
        let at = |n: u32| 100 + 5 * order.iter().position(|x| *x == n).unwrap() as u32;
        assert_eq!(d.m.thermowells[0].node, at(w));
        assert_eq!(d.m.settings.harmonic.as_ref().map(|x| x.node), Some(at(h)));
        let mut r = doc("relief");
        let (n, node) = (r.m.reliefs.len(), r.m.reliefs[0].node);
        let order = r.m.node_order();
        r.apply(Op::Renumber { start: 1, step: 1 }).expect("renumber");
        assert_eq!(r.m.reliefs.len(), n);
        assert_eq!(r.m.reliefs[0].node, 1 + order.iter().position(|x| *x == node).unwrap() as u32);
        // Numbers past the largest are refused, not wrapped (or a panic).
        assert!(r.apply(Op::Renumber { start: 1, step: u32::MAX / 2 }).is_err());
    }

    #[test]
    fn a_thermowell_does_not_block_editing_its_node() {
        let mut d = doc("steam");
        let w = d.m.thermowells[0].node;
        // Renaming the node in the table moves the well with it.
        let e = d.m.elements.iter().find(|e| e.to == w).unwrap().clone();
        let next = d.m.elements.iter().find(|x| x.from == w).cloned();
        let free = 9990;
        if next.is_none() {
            d.apply(Op::Set { item: Item::Element(Element { to: free, ..e.clone() }) }).expect("rename");
            assert_eq!(d.m.thermowells[0].node, free);
        }
        // Deleting every element at the node leaves the well on its own.
        let mut d = doc("steam");
        let ids: Vec<u32> = d.m.elements.iter().filter(|e| e.from == w || e.to == w).map(|e| e.id).collect();
        d.apply(Op::Delete { ids }).expect("delete");
        assert_eq!(d.m.thermowells[0].node, 0);
    }

    #[test]
    fn a_node_inside_a_valve_keeps_it_a_valve() {
        let mut d = doc("relief");
        let v = d.m.elements.iter().find(|e| matches!(e.comp, Comp::Rigid { .. })).unwrap().clone();
        let Comp::Rigid { mass, .. } = v.comp else { unreachable!() };
        d.apply(Op::Split { id: v.id, at: 0.25 }).expect("split");
        let parts: Vec<f64> = d.m.elements.iter().filter_map(|e| if let Comp::Rigid { mass, .. } = e.comp { Some(mass) } else { None }).collect();
        assert_eq!(parts.len(), 2);
        assert!((parts[0] - 0.25 * mass).abs() < 1e-9 && (parts[0] + parts[1] - mass).abs() < 1e-9, "{parts:?}");
        // A joint or a reducer is refused.
        let mut b = doc("bellows");
        let j = b.m.elements.iter().find(|e| matches!(e.comp, Comp::Bellows(_))).unwrap().id;
        assert!(b.apply(Op::Split { id: j, at: 0.5 }).is_err());
        let mut h = doc("header");
        let r = h.m.elements.iter().find(|e| matches!(e.comp, Comp::Reducer { .. })).unwrap().id;
        assert!(h.apply(Op::Split { id: r, at: 0.5 }).is_err());
    }

    #[test]
    fn a_new_nozzle_on_a_nozzle_node_keeps_its_links() {
        let mut d = doc("compressor");
        let z = d.m.nozzles[0].clone();
        assert!(d.m.equipment[0].nozzles.contains(&z.id));
        let made = d.apply(Op::Add { item: Item::Nozzle(crate::model::Nozzle { name: "new".into(), ..z.clone() }), after: None }).expect("nozzle");
        assert_eq!(made, vec![z.id]);
        assert!(d.m.nozzles.iter().any(|x| x.id == z.id && x.name == "new"));
        assert!(d.m.equipment[0].nozzles.contains(&z.id));
    }

    #[test]
    fn a_mirrored_copy_mirrors_springs_and_copies_loads() {
        let mut d = crate::examples::table("m", &[(10, 20, 3.0, 0.0, 0.0), (20, 30, 0.0, 0.0, 2.0)]);
        d.apply(Op::Add { item: Item::Support(Support { node: 30, kind: crate::model::SupKind::Spring { dir: [0.0, 0.0, 1.0], k: 1e5 }, ..Default::default() }), after: None }).unwrap();
        d.apply(Op::Add { item: Item::Load(crate::model::Load { node: 30, f: [0.0, 0.0, 500.0], m: [10.0, 0.0, 0.0], ..Default::default() }), after: None }).unwrap();
        let ids: Vec<u32> = d.m.elements.iter().map(|e| e.id).collect();
        d.apply(Op::Duplicate { ids, at: 30, mirror: Some(2) }).expect("copy");
        let springs: Vec<[f64; 3]> = d.m.supports.iter().filter_map(|s| if let crate::model::SupKind::Spring { dir, .. } = s.kind { Some(dir) } else { None }).collect();
        assert!(springs.contains(&[0.0, 0.0, 1.0]) && springs.contains(&[0.0, 0.0, -1.0]), "{springs:?}");
        assert_eq!(d.m.loads.len(), 2);
        let copy = d.m.loads.iter().find(|l| l.node != 30).unwrap();
        assert_eq!(copy.f, [0.0, 0.0, -500.0]);
        assert_eq!(copy.m, [-10.0, 0.0, 0.0]);
    }

    #[test]
    fn undo_back_to_the_saved_state_is_not_unsaved() {
        let mut d = doc("lbend");
        assert!(!d.dirty);
        let e = d.m.elements[0].clone();
        d.apply(Op::Set { item: Item::Element(Element { extra: 100.0, ..e.clone() }) }).unwrap();
        assert!(d.dirty);
        d.undo();
        assert!(!d.dirty);
        d.redo();
        assert!(d.dirty);
        d.mark_saved();
        d.undo();
        assert!(d.dirty);
        d.redo();
        assert!(!d.dirty);
        d.mark_unsaved();
        assert!(d.dirty);
    }

    #[test]
    fn damaged_files_lose_only_what_is_damaged() {
        let m = get("pump").unwrap();
        let (ns, nz) = (m.supports.len(), m.nozzles.len());
        let mut v = serde_json::to_value(&m).unwrap();
        v["supports"][0]["gap"] = serde_json::json!(-0.001);
        v["supports"][1]["mu"] = serde_json::json!(5.0);
        let (m2, warn) = crate::model::from_json(&format!("\u{feff}{v}")).expect("opens");
        assert_eq!((m2.supports.len(), m2.nozzles.len()), (ns, nz), "{warn:?}");
        assert!(m2.supports[0].gap == 0.0 && m2.supports[1].mu == 2.0);
        assert!(warn.iter().any(|w| w.contains("gap was damaged")));
        assert!(!warn.iter().any(|w| w.contains("load cases were damaged")), "{warn:?}");
        // An element without its From node is left out, not joined at node 10.
        let mut v = serde_json::to_value(&m).unwrap();
        v["elements"][2].as_object_mut().unwrap().remove("from");
        let (m3, warn) = crate::model::from_json(&v.to_string()).expect("opens");
        assert_eq!(m3.elements.len(), m.elements.len() - 1);
        assert!(warn.iter().any(|w| w.contains("no From or To node")));
    }
}

/// 0.7.23: the report builder's choices are kept with the model.
#[cfg(test)]
mod report_setup {
    use super::*;
    use crate::model::ReportSetup;

    #[test]
    fn the_report_setup_is_saved_undone_and_follows_the_cases() {
        let mut d = Doc::new(crate::examples::get("steam").unwrap());
        let ope = d.m.cases.iter().find(|c| c.name == "OPE1").unwrap().id;
        let r = ReportSetup { order: vec!["notes".into(), "input".into()], off: vec!["modes".into()], notes: "Checked for the 2027 turnaround.".into(), cases: vec![ope, 999_999] };
        d.apply(Op::SetReport { report: r.clone() }).unwrap();
        // A case that is not in the model is dropped; the rest is kept as given.
        assert_eq!(d.m.report.cases, vec![ope]);
        assert_eq!((d.m.report.order.clone(), d.m.report.off.clone(), d.m.report.notes.clone()), (r.order.clone(), r.off.clone(), r.notes.clone()));
        let (back, warn) = crate::model::from_json(&crate::model::to_json(&d.m)).unwrap();
        assert!(warn.is_empty(), "{warn:?}");
        assert_eq!(back.report, d.m.report);
        d.undo();
        assert_eq!(d.m.report, ReportSetup::default());
        // A file from before 0.7.23 has none, and opens with the usual report.
        let mut v = serde_json::to_value(crate::examples::get("steam").unwrap()).unwrap();
        v.as_object_mut().unwrap().remove("report");
        let (old, warn) = crate::model::from_json(&v.to_string()).unwrap();
        assert!(warn.is_empty() && old.report == ReportSetup::default());
    }
}
