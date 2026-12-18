//! Where the conductor of an interruption point lands on its page: the first device
//! connection point reached from it along the wires.

use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Default)]
struct Graph {
    nodes: HashMap<(i64, i64), usize>,
    /// (next node, length in 1/100 mm)
    edges: Vec<Vec<(usize, u64)>>,
    /// Device connection points at a node: (symbol index, pin).
    targets: HashMap<usize, Vec<(usize, usize)>>,
}

impl Graph {
    fn node(&mut self, q: P) -> usize {
        let next = self.edges.len();
        let n = *self.nodes.entry(q.key()).or_insert(next);
        if n == next {
            self.edges.push(Vec::new());
        }
        n
    }

    fn link(&mut self, a: usize, b: usize, length: f32) {
        let length = (length * 100.0).round().max(0.0) as u64;
        self.edges[a].push((b, length));
        self.edges[b].push((a, length));
    }

    /// The nearest node with a device connection point (the first of them).
    fn nearest(&self, start: usize) -> Option<(usize, usize)> {
        let mut dist = vec![u64::MAX; self.edges.len()];
        let mut queue = BinaryHeap::from([(Reverse(0), start)]);
        dist[start] = 0;
        while let Some((Reverse(d), at)) = queue.pop() {
            if d != dist[at] {
                continue;
            }
            if let Some(t) = self.targets.get(&at).and_then(|t| t.iter().min()) {
                return Some(*t);
            }
            for &(next, len) in &self.edges[at] {
                if d + len < dist[next] {
                    dist[next] = d + len;
                    queue.push((Reverse(d + len), next));
                }
            }
        }
        None
    }
}

/// For every interruption point of a page (by symbol id), the device connection point
/// nearest to it along the conductor: terminals, plug pins and connection points of
/// devices end the way, junction symbols pass it on through their bridges, wires join
/// where they end or where another wire ends on them, as in the netlist. Points whose
/// conductor reaches no device are missing.
pub fn landings(prj: &Project, page_i: usize) -> HashMap<u64, PinRef> {
    let page = &prj.pages[page_i];
    let mut g = Graph::default();
    let mut ends = wire_ends(page);
    for j in page.junctions.iter().filter(|j| j.connects()) {
        ends.entry(j.pos.key()).or_insert((j.pos, 0));
    }
    let defs: Vec<_> = page.symbols.iter().map(|s| prj.symbol(&s.sym).filter(|d| !matches!(s.func(d), Func::Overview | Func::Graphic))).collect();
    for (s, def) in page.symbols.iter().zip(&defs) {
        let Some(def) = def else { continue };
        for i in (0..def.pins.len()).filter(|&i| def.pins[i].internal) {
            let q = def.pin_world(i, s.pos, s.rot, s.mirror);
            ends.entry(q.key()).or_insert((q, 0));
        }
    }
    let pins_only = device_points(prj, page);
    for w in &page.wires {
        let mut on: Vec<P> = ends.values().map(|(q, _)| *q).filter(|q| w.contact_inside(*q) && !pins_only.contains(&q.key())).collect();
        on.sort_by(|a, b| a.dist(w.a).total_cmp(&b.dist(w.a)));
        on.insert(0, w.a);
        on.push(w.b);
        for pair in on.windows(2) {
            let (a, b) = (g.node(pair[0]), g.node(pair[1]));
            let length = if w.bend.is_some() { w.drawn_points().windows(2).map(|s| s[0].dist(s[1])).sum() } else { pair[0].dist(pair[1]) };
            g.link(a, b, length);
        }
    }
    let mut starts = Vec::new();
    for (si, (s, def)) in page.symbols.iter().zip(&defs).enumerate() {
        let Some(def) = def else { continue };
        let nodes: Vec<usize> = (0..def.pins.len()).map(|i| g.node(def.pin_world(i, s.pos, s.rot, s.mirror))).collect();
        match def.func {
            Func::Interruption => starts.extend(nodes.first().map(|&n| (s.id, n))),
            Func::Junction => {
                for &(a, b) in &def.bridges {
                    g.link(nodes[a], nodes[b], 0.0);
                }
            }
            f if f.has_tag() => {
                for (i, &n) in nodes.iter().enumerate().filter(|(i, _)| !def.pins[*i].internal) {
                    g.targets.entry(n).or_default().push((si, i));
                }
            }
            _ => {}
        }
    }
    starts.into_iter().filter_map(|(id, n)| g.nearest(n).map(|(sym, pin)| (id, PinRef { page: page_i, sym, pin }))).collect()
}

#[cfg(test)]
mod tests;
