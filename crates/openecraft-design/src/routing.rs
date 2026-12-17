//! Routing of connections: orthogonal paths on the grid around symbols and other
//! wires, and automatic connections between connection points facing each other.

use crate::cabledef;
use crate::conndef;
use crate::geom::{dist_to_segment, on_segment_interior, p, P, R, GRID};
use crate::ops;
use crate::symlib::Symbols;
use crate::symbols::Func;
use crate::model::*;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap, HashSet};

/// Points closer than this touch.
const TOUCH: f32 = 0.01;

/// Connection points of the symbols on a page with their outward direction, and the
/// free arms of its connection symbols (T-junctions, corners) as points facing their
/// direction.
fn pins(symbols: &Symbols, page: &Page) -> Vec<(u64, P, P)> {
    let mut v: Vec<(u64, P, P)> = crate::netlist::junctions::free_arms(page).into_iter().map(|(id, q, d)| (id, q, d.vector())).collect();
    for s in &page.symbols {
        let Some(def) = symbols.get(&s.sym) else { continue };
        if def.func == Func::Graphic {
            continue;
        }
        let r = s.bounds(&def);
        let c = r.center();
        for i in 0..def.pins.len() {
            if def.pins[i].internal {continue;}
            let q = def.pin_world(i, s.pos, s.rot, s.mirror);
            if def.pin_directions.contains_key(&i) {
                let mask=def.pin_connection_directions(i,s.rot,s.mirror);
                if mask==0 {v.push((s.id,q,p(0.,0.)));}
                for (bit,dir) in [(1,p(0.,-1.)),(2,p(1.,0.)),(4,p(0.,1.)),(8,p(-1.,0.))] {
                    if mask&bit!=0 {v.push((s.id,q,dir));}
                }
                continue;
            }
            // Towards the nearest edge of the symbol (a corner up or down): the outer
            // poles of a wide contact face up and down like the middle one.
            let d = q - c;
            let to_edge = |v: f32, lo: f32, hi: f32| (v - lo).min(hi - v);
            let vertical = d.y.abs() >= 1e-3 && to_edge(q.y, r.min.y, r.max.y) <= to_edge(q.x, r.min.x, r.max.x) + 1e-3;
            let dir = if d.x.abs() < 1e-3 && d.y.abs() < 1e-3 {
                p(0.0, 0.0)
            } else if vertical {
                p(0.0, d.y.signum())
            } else {
                p(d.x.signum(), 0.0)
            };
            v.push((s.id, q, dir));
        }
    }
    v
}

/// A connection point is in use when a wire ends there or another pin touches it. The
/// arm of a connection symbol is in use when a wire leaves it in its direction.
fn pin_used(symbols:&Symbols,page: &Page, all: &[(u64, P, P)], sym: u64, q: P, dir: P) -> bool {
    if page.junctions.iter().any(|j| j.id == sym) {
        return page.wires.iter().any(|w| {
            let other = if w.a.same(q) { Some(w.b) } else if w.b.same(q) { Some(w.a) } else { None };
            let parallel = |d: P| (d.x * dir.y - d.y * dir.x).abs() < 0.01;
            other.is_some_and(|o| parallel(o - q) && (o.x - q.x) * dir.x + (o.y - q.y) * dir.y > 0.0) || (on_segment_interior(q, w.a, w.b) && parallel(w.b - w.a))
        }) || all.iter().any(|(id, o, _)| *id != sym && o.same(q));
    }
    let side_contact=page.symbols.iter().find(|s|s.id==sym).is_some_and(|s|symbols.get(&s.sym).is_some_and(|d|!s.func(&d).has_tag()));
    page.wires.iter().any(|w| w.a.same(q) || w.b.same(q) || (side_contact || !w.requires_explicit_junctions(page)) && on_segment_interior(q, w.a, w.b))
        || all.iter().any(|(id, o, _)| *id != sym && o.same(q))
}

/// Can a wire run from `a` to `b` without touching anything but its end points? A
/// pin end must not lie on a wire; a connection symbol may sit on a wire running
/// through it (a T-junction on a rail).
fn clear(symbols: &Symbols, page: &Page, all: &[(u64, P, P)], a: P, b: P, ends: [u64; 2]) -> bool {
    let junction = |id: u64| page.junctions.iter().any(|j| j.id == id);
    let blocked = page.wires.iter().any(|w| {
        let d = w.b - w.a;
        let route = b - a;
        let along = (d.x * route.y - d.y * route.x).abs() < 0.01;
        [(a, ends[0]), (b, ends[1])].into_iter().any(|(q, id)| on_segment_interior(q, w.a, w.b) && (along || !(junction(id) || w.requires_explicit_junctions(page))))
    });
    !blocked && unobstructed(symbols, page, all, a, b, &ends)
}

/// Is the way from `a` to `b` free of connection points, wire ends and symbols other
/// than `ends`? Its end points may lie on wires.
fn unobstructed(symbols: &Symbols, page: &Page, all: &[(u64, P, P)], a: P, b: P, ends: &[u64]) -> bool {
    let inner = |q: P| on_segment_interior(q, a, b);
    if all.iter().any(|(_, q, _)| inner(*q)) || page.wires.iter().any(|w| inner(w.a) || inner(w.b)) {
        return false;
    }
    for s in page.symbols.iter().filter(|s| !ends.contains(&s.id)) {
        let Some(def) = symbols.get(&s.sym) else { continue };
        if def.func == Func::Graphic {
            continue;
        }
        let r = s.bounds(&def);
        let mid = p((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        // Axis aligned segment against the box.
        let seg = R::from_points(a, b);
        let overlaps = seg.min.x <= r.max.x && seg.max.x >= r.min.x && seg.min.y <= r.max.y && seg.max.y >= r.min.y;
        if overlaps || r.contains(mid) {
            return false;
        }
    }
    true
}

/// Wires that connect free connection points of the selected symbols (and free arms
/// of the selected connection symbols) with free connection points or arms lying
/// straight ahead and facing them.
pub fn autoconnect(symbols: &Symbols, page: &Page, sel: &BTreeSet<u64>, max_len: f32) -> Vec<(P, P)> {
    autoconnect_to(symbols, page, sel, None, max_len)
}

/// [`autoconnect`] with the other ends at the items `targets` only (`None`: any item of
/// the page).
pub fn autoconnect_to(symbols: &Symbols, page: &Page, sel: &BTreeSet<u64>, targets: Option<&BTreeSet<u64>>, max_len: f32) -> Vec<(P, P)> {
    let all = pins(symbols, page);
    let mut out: Vec<(P, P)> = Vec::new();
    // (position, direction) of the points wired already.
    let mut taken: Vec<(P, P)> = Vec::new();
    let is_taken = |taken: &[(P, P)], q: P, dir: P| taken.iter().any(|(t, td)| t.same(q) && (*td == dir || td.len() == 0.0));
    for (sym, q, dir) in all.iter().filter(|(id, _, _)| sel.contains(id)) {
        if dir.len() == 0.0 || is_taken(&taken, *q, *dir) || pin_used(symbols,page, &all, *sym, *q, *dir) {
            continue;
        }
        let mut best: Option<(f32, u64, P, P)> = None;
        for (osym, o, odir) in &all {
            if osym == sym || targets.is_some_and(|t| !t.contains(osym)) || !(odir.x == -dir.x && odir.y == -dir.y) || is_taken(&taken, *o, *odir) {
                continue;
            }
            let d = *o - *q;
            let along = d.x * dir.x + d.y * dir.y;
            let across = (d.x * dir.y - d.y * dir.x).abs();
            if across > 0.01 || along <= 0.01 || along > max_len || best.is_some_and(|b| b.0 <= along) {
                continue;
            }
            if pin_used(symbols,page, &all, *osym, *o, *odir) {
                continue;
            }
            best = Some((along, *osym, *o, *odir));
        }
        let Some((_, osym, o, odir)) = best else { continue };
        let is_arm = |id: u64| page.junctions.iter().any(|j| j.id == id);
        // A pin gets one wire; the arms of a connection symbol share its point.
        if clear(symbols, page, &all, *q, o, [*sym, osym]) && (is_arm(*sym) || !out.iter().any(|(a, b)| dist_to_segment(*q, *a, *b) < 0.01)) {
            out.push((*q, o));
            // A symbol's pin is taken as a whole, an arm only in its direction.
            let whole = |id: u64, d: P| if is_arm(id) { d } else { p(0.0, 0.0) };
            taken.push((*q, whole(*sym, *dir)));
            taken.push((o, whole(osym, odir)));
        }
    }
    out
}

/// How far auto-connect reaches from a connection point.
pub const AUTOCONNECT_REACH: f32 = 400.0;

/// The wires [`autoconnect`] would draw for `inst` once placed on `page`.
pub fn autoconnect_placed(symbols: &Symbols, page: &Page, inst: SymbolInst) -> Vec<(P, P)> {
    let mut page = page.clone();
    let sel = BTreeSet::from([inst.id]);
    page.symbols.push(inst);
    autoconnect(symbols, &page, &sel, AUTOCONNECT_REACH)
}

/// Adds the wires found by [`autoconnect`]. Returns their number.
pub fn apply_autoconnect(prj: &mut Project, page: usize, sel: &BTreeSet<u64>) -> usize {
    apply_autoconnect_to(prj, page, sel, None).len()
}

/// Adds the wires found by [`autoconnect_to`]. Returns their ids.
pub fn apply_autoconnect_to(prj: &mut Project, page: usize, sel: &BTreeSet<u64>, targets: Option<&BTreeSet<u64>>) -> Vec<u64> {
    let segs = autoconnect_to(&prj.symbol_table(), &prj.pages[page], sel, targets, AUTOCONNECT_REACH);
    let mut ids = Vec::new();
    for (a, b) in segs {
        let id = prj.new_id();
        prj.pages[page].wires.push(Wire { id, a, b, ..Default::default() });
        ids.push(id);
    }
    ids
}

/// Inserts the symbols of `ids` put onto a straight wire into it: a wire running across
/// two of a symbol's connection points that face along it is cut there, its pieces end
/// at the two points and the piece between them goes. A wire that something else
/// connects to between the two points stays as it is. The added piece keeps the
/// properties of the wire, not its number, cable core or labels; the wire keeps only a
/// number set by hand. Returns the number of wires cut.
pub fn insert_into_wires(prj: &mut Project, page: usize, ids: &BTreeSet<u64>) -> usize {
    let symbols = prj.symbol_table();
    let pg = &prj.pages[page];
    let all = pins(&symbols, pg);
    let mut cuts: Vec<(u64, P, P)> = Vec::new();
    let mut added_to: Vec<(u64, u64)> = Vec::new();
    for s in pg.symbols.iter().filter(|s| ids.contains(&s.id)) {
        let own: Vec<(P, P)> = all.iter().filter(|(id, _, _)| *id == s.id).map(|&(_, q, d)| (q, d)).collect();
        let faces = |q: P, to: P| own.iter().any(|&(o, d)| o.same(q) && (to - q).x * d.x + (to - q).y * d.y > TOUCH);
        for w in pg.wires.iter().filter(|w| w.bend.is_none() && !ids.contains(&w.id)) {
            if cuts.iter().any(|c| c.0 == w.id) {
                continue;
            }
            let mut on: Vec<P> = own.iter().map(|(q, _)| *q).filter(|q| q.same(w.a) || q.same(w.b) || w.contact_inside(*q)).collect();
            if !on.iter().any(|q| w.contact_inside(*q)) {
                continue;
            }
            on.sort_by(|x, y| w.a.dist(*x).total_cmp(&w.a.dist(*y)));
            let (first, last) = (on[0], on[on.len() - 1]);
            let open = |q: P, end: P| q.same(end) || faces(q, end);
            if first.same(last) || !open(first, w.a) || !open(last, w.b) {
                continue;
            }
            let between = |q: P| on_segment_interior(q, first, last);
            let busy = pg.wires.iter().any(|o| o.id != w.id && (between(o.a) || between(o.b)))
                || pg.junctions.iter().any(|j| between(j.pos))
                || all.iter().any(|&(id, q, _)| id != s.id && between(q));
            if !busy {
                cuts.push((w.id, first, last));
            }
        }
    }
    for &(id, first, last) in &cuts {
        let Some(w) = prj.pages[page].wires.iter().find(|w| w.id == id).cloned() else { continue };
        let mut pieces = [(w.a, first), (last, w.b)].into_iter().filter(|(a, b)| !a.same(*b));
        if let Some(kept) = prj.pages[page].wires.iter_mut().find(|x| x.id == id) {
            (kept.a, kept.b) = pieces.next().unwrap_or((w.a, first));
        }
        if let Some((a, b)) = pieces.next() {
            let nid = prj.new_id();
            let added = Wire {
                id: nid,
                a,
                b,
                labels: Vec::new(),
                cable: String::new(),
                cable_ref: Default::default(),
                core: String::new(),
                core_offset: None,
                cable_offset: None,
                ..w
            };
            prj.pages[page].wires.push(added);
            added_to.push((id, nid));
        }
    }
    // A new connection: automatic numbering gives it its number, the point placed for an
    // automatic one goes. A point placed by hand stays where it is, on the piece there (not on a
    // wire crossing it); one under the symbol keeps its line and is an orphan.
    let pg = &mut prj.pages[page];
    pg.conn_defs.retain(|c| !(c.hidden && !c.fixed && cuts.iter().any(|cut| cut.0 == c.line)));
    for c in pg.conn_defs.iter_mut().filter(|c| !c.hidden && cuts.iter().any(|cut| cut.0 == c.line)) {
        let of = c.line;
        let pieces: Vec<Wire> = pg.wires.iter().filter(|w| w.id == of || added_to.contains(&(of, w.id))).cloned().collect();
        c.bind(&pieces);
    }
    // One placed for a number set by hand stays with the kept piece, wherever the cut is.
    for c in pg.conn_defs.iter_mut().filter(|c| c.hidden && cuts.iter().any(|cut| cut.0 == c.line)) {
        if let Some(w) = pg.wires.iter().find(|w| w.id == c.line) {
            (c.t, c.pos) = (0.5, w.at_share(0.5));
        }
    }
    // The number goes with the point placed by hand that gives it: the kept piece is the new
    // connection then.
    for &(of, new) in &added_to {
        let gone: Vec<String> = pg.conn_defs.iter().filter(|c| !c.hidden && c.line == new && !c.number.is_empty()).map(|c| c.number.clone()).collect();
        pg.conn_defs.retain(|c| !(c.hidden && c.line == of && gone.contains(&c.number)));
    }
    cuts.len()
}

/// The wires [`autoconnect`] would draw for the connection symbol `j` once placed on
/// `page`.
pub fn autoconnect_junction(symbols: &Symbols, page: &Page, j: &Junction) -> Vec<(P, P)> {
    let mut page = page.clone();
    // An id no item has: the symbol is not on the page yet.
    page.junctions.push(Junction { id: u64::MAX, ..j.clone() });
    autoconnect(symbols, &page, &BTreeSet::from([u64::MAX]), AUTOCONNECT_REACH)
}

/// A T-junction or a corner placed as `j`, turned so that its arms take the wires
/// already at its point and, with `connect`, the most connection points facing its
/// free arms ([`autoconnect`]). It stays as it is where no turn takes the wires, and
/// among turns that connect as many; crossings and bridges stay as they are.
pub fn orient_junction(symbols: &Symbols, page: &Page, j: Junction, connect: bool) -> Junction {
    let Some(have) = crate::netlist::junctions::arms(page, j.pos) else { return j };
    let mut turns = vec![j.clone()];
    for _ in 0..3 {
        let mut c = turns.last().cloned().unwrap_or_default();
        match c.kind {
            // The stem turns; the source and the order of the targets stay as chosen.
            JunctionKind::Tee => c.dir = c.dir.turned(),
            JunctionKind::Corner => c.turn(),
            JunctionKind::Crossing | JunctionKind::Bridge => return j,
        }
        turns.push(c);
    }
    let mut trial = page.clone();
    trial.junctions.push(Junction { id: u64::MAX, ..j.clone() });
    let mut best: Option<(usize, Junction)> = None;
    for c in turns.into_iter().filter(|c| have.iter().all(|d| c.arms().contains(d))) {
        let mut n = 0;
        if connect {
            if let Some(last) = trial.junctions.last_mut() {
                *last = Junction { id: u64::MAX, ..c.clone() };
            }
            n = autoconnect(symbols, &trial, &BTreeSet::from([u64::MAX]), AUTOCONNECT_REACH).len();
        }
        if best.as_ref().is_none_or(|(m, _)| n > *m) {
            best = Some((n, c));
        }
    }
    best.map_or(j, |(_, c)| c)
}

/// A connection definition point on a wire: where it is and how far along the wire,
/// as a share of its length.
struct HeldPoint {
    id: u64,
    pos: P,
    wire: u64,
    along: f32,
}

/// A cable definition line: its ends, the wires it crosses and how far it reaches
/// past the first and the last of them.
struct HeldLine {
    id: u64,
    a: P,
    b: P,
    wires: Vec<u64>,
    past: (f32, f32),
}

/// A connection symbol that does not move by itself: the wire ends (wire id, is end
/// `a`) at its point, which it follows.
struct HeldJunction {
    id: u64,
    ends: Vec<(u64, bool)>,
}

/// A page before items move: its wires and the points, lines and connection symbols
/// on them that do not move by themselves, which stay on their wires.
pub struct Before {
    wires: Vec<Wire>,
    points: Vec<HeldPoint>,
    lines: Vec<HeldLine>,
    junctions: Vec<HeldJunction>,
}

impl Before {
    pub fn of(page: &Page, sel: &BTreeSet<u64>) -> Before {
        let free = page.conn_defs.iter().filter(|c| !sel.contains(&c.id));
        // A point is held on its line; one that is not (not bound yet) by the wire under it.
        // The share comes from the wire as it is now: edits that stretch a wire leave `t` behind.
        let points = free.filter_map(|c| {
            let w = conndef::wire_of(page, c)?;
            Some(HeldPoint { id: c.id, pos: c.pos, wire: w.id, along: w.share_at(c.pos) })
        });
        let lines = page.cable_defs.iter().filter(|c| !sel.contains(&c.id)).filter_map(|c| {
            let wires = cabledef::crossed_wires(page, c.a, c.b);
            let dir = (c.b - c.a) * (1.0 / c.a.dist(c.b).max(TOUCH));
            let (first, last) = reach(page.wires.iter().filter(|w| wires.contains(&w.id)), c.a, dir)?;
            Some(HeldLine { id: c.id, a: c.a, b: c.b, wires, past: (first, c.a.dist(c.b) - last) })
        });
        let junctions = page.junctions.iter().filter(|j| !sel.contains(&j.id)).map(|j| {
            let ends = page.wires.iter().flat_map(|w| [(w.id, true, w.a), (w.id, false, w.b)]).filter(|(_, _, q)| q.same(j.pos)).map(|(id, is_a, _)| (id, is_a));
            HeldJunction { id: j.id, ends: ends.collect() }
        });
        Before { lines: lines.collect(), points: points.collect(), junctions: junctions.collect(), wires: page.wires.clone() }
    }
}

/// An end (`is_a`) of a moved wire at `at`, where something that stays connects: a
/// connection point of a symbol that is not moved, or a wire running through (`rail`).
struct HeldEnd {
    wire: u64,
    is_a: bool,
    at: P,
    rail: Option<u64>,
    /// The symbols with a connection point there.
    owners: Vec<u64>,
    /// Ends of wires that stay with it (wire id, is end `a`).
    with: Vec<(u64, bool)>,
}

/// A selection moving step by step (a drag). Each step squares the wires again from
/// their stretched state, so the result depends on where the selection is, not on
/// the way it took.
pub struct Moving {
    attached: Vec<(u64, bool)>,
    held: Vec<HeldEnd>,
    /// Attached ends on a moved wire (wire id, is end `a`, moved wire id): drops from a
    /// moved rail.
    branches: Vec<(u64, bool, u64)>,
    keep: bool,
    /// Ends left behind, to list as warnings ([`WireSettings::warn_moved`]).
    warn: Vec<(u64, bool)>,
    before: Before,
    stretched: Vec<Wire>,
    /// Where the connection symbols are with the stretched wires.
    spots: Vec<(u64, P)>,
    next_id: u64,
    /// The wires before the move, to find the ones it changed ([`Moving::finish`]).
    shapes: Vec<Shape>,
    /// The moved symbols, inserted into the wires they end up on ([`insert_into_wires`]).
    symbols: BTreeSet<u64>,
}

impl Moving {
    /// Moving that keeps the connections.
    pub fn new(prj: &Project, page: usize, sel: &BTreeSet<u64>) -> Moving {
        Moving::keeping(prj, page, sel, true)
    }

    /// With `keep`, wires attached to the selection stretch and the moved wires stay
    /// connected to what stays; without, the selection moves alone and leaves its
    /// connections.
    pub fn keeping(prj: &Project, page: usize, sel: &BTreeSet<u64>, keep: bool) -> Moving {
        let pg = &prj.pages[page];
        let (mut attached, mut held, mut branches) = (Vec::new(), Vec::new(), Vec::new());
        let warn = keep && crate::settings::get_bool(prj, crate::settings::WARN_MOVED);
        let mut warned = Vec::new();
        if warn {
            let symbols = prj.symbol_table();
            warned = ops::attached_wire_ends(&symbols, pg, sel);
            // Moved wires leave what stays: warn for those ends too.
            warned.extend(held_ends(&symbols, pg, sel).iter().map(|h| (h.wire, h.is_a)));
        } else if keep {
            let symbols = prj.symbol_table();
            attached = ops::attached_wire_ends(&symbols, pg, sel);
            held = held_ends(&symbols, pg, sel);
            let end = |id: u64, is_a: bool| pg.wires.iter().find(|w| w.id == id).map(|w| if is_a { w.a } else { w.b });
            for h in &mut held {
                h.with = attached.iter().copied().filter(|&(id, is_a)| end(id, is_a).is_some_and(|q| q.same(h.at))).collect();
                attached.retain(|e| !h.with.contains(e));
            }
            for &(id, is_a) in &attached {
                let Some(q) = end(id, is_a) else { continue };
                if let Some(rail) = pg.wires.iter().find(|w| sel.contains(&w.id) && on_segment_interior(q, w.a, w.b)) {
                    branches.push((id, is_a, rail.id));
                }
            }
        }
        let mut m = Moving::with(prj, page, sel, attached, held);
        (m.branches, m.keep, m.warn) = (branches, keep, warned);
        m
    }

    /// Takes over the ends `prev` left behind, when a drag starts over (a rotation).
    pub fn carry_warnings(&mut self, prev: &Moving) {
        for e in &prev.warn {
            if !self.warn.contains(e) {
                self.warn.push(*e);
            }
        }
    }

    /// Whether it keeps the connections ([`Moving::keeping`]).
    pub fn keeps(&self) -> bool {
        self.keep
    }

    /// Moving one end of a wire alone: it leaves what it is connected to.
    pub fn wire_end(prj: &Project, page: usize, wire: u64, is_a: bool) -> Moving {
        Moving::with(prj, page, &BTreeSet::new(), vec![(wire, is_a)], Vec::new())
    }

    fn with(prj: &Project, page: usize, sel: &BTreeSet<u64>, attached: Vec<(u64, bool)>, held: Vec<HeldEnd>) -> Moving {
        let pg = &prj.pages[page];
        let spots = pg.junctions.iter().map(|j| (j.id, j.pos)).collect();
        let symbols = pg.symbols.iter().filter(|s| sel.contains(&s.id)).map(|s| s.id).collect();
        Moving { attached, held, branches: Vec::new(), keep: true, warn: Vec::new(), before: Before::of(pg, sel), stretched: pg.wires.clone(), spots, next_id: prj.next_id, shapes: shapes(pg), symbols }
    }

    /// Ends the move: removes wires of no length or lying on each other and joins the
    /// collinear pieces of wires the move changed, so that a straightened step is one
    /// wire again; moved symbols put onto a wire are inserted into it
    /// ([`insert_into_wires`]). Returns the number of wires joined.
    pub fn finish(&self, prj: &mut Project, page: usize) -> usize {
        ops::cleanup_wires(&mut prj.pages[page]);
        let pg = &mut prj.pages[page];
        for &(id, is_a) in &self.warn {
            let Some(w) = pg.wires.iter().find(|w| w.id == id) else { continue };
            let line = MovedLine { wire: id, at: if is_a { w.a } else { w.b } };
            if !pg.moved_lines.iter().any(|l| l.wire == id) && !pg.moved_lines.contains(&line) {
                pg.moved_lines.push(line);
            }
        }
        let joined = join_changed(&prj.symbol_table(), &mut prj.pages[page], &self.shapes).len();
        insert_into_wires(prj, page, &self.symbols);
        prj.pages[page].bind_points();
        joined
    }

    /// Moves the selection `d` further; attached wires stretch and stay square.
    pub fn step(&mut self, prj: &mut Project, page: usize, sel: &BTreeSet<u64>, d: P) {
        let pg = &mut prj.pages[page];
        std::mem::swap(&mut pg.wires, &mut self.stretched);
        for j in pg.junctions.iter_mut() {
            if let Some((_, q)) = self.spots.iter().find(|(id, _)| *id == j.id) {
                j.pos = *q;
            }
        }
        ops::translate(pg, sel, &self.attached, d);
        self.stretched.clone_from(&pg.wires);
        self.spots = pg.junctions.iter().map(|j| (j.id, j.pos)).collect();
        prj.next_id = self.next_id;
        let slides = branch_slides(&prj.pages[page], &self.before, &self.branches);
        hold_ends(prj, page, &self.before, &self.held);
        let pg = &mut prj.pages[page];
        for (id, is_a, rail, to) in slides {
            if pg.wires.iter().find(|w| w.id == rail).is_some_and(|r| on_segment_interior(to, r.a, r.b)) {
                if let Some(w) = pg.wires.iter_mut().find(|w| w.id == id) {
                    *(if is_a { &mut w.a } else { &mut w.b }) = to;
                }
            }
        }
        square_wires(prj, page, &self.before);
    }
}

/// The part of the move `t` of the straight wire `o` across its course.
fn across(o: &Wire, t: P) -> P {
    if upright(o) && !level(o) {
        p(t.x, 0.0)
    } else if level(o) && !upright(o) {
        p(0.0, t.y)
    } else {
        p(0.0, 0.0)
    }
}

/// Where the drops from moved straight wires go: they follow the move across the
/// wire only, sliding along it, so they keep their direction (wire id, is end `a`,
/// moved wire, place). They follow the whole move where that is off the moved wire.
fn branch_slides(page: &Page, before: &Before, branches: &[(u64, bool, u64)]) -> Vec<(u64, bool, u64, P)> {
    let was = |id: u64| before.wires.iter().find(|w| w.id == id);
    let now = |id: u64| page.wires.iter().find(|w| w.id == id);
    branches
        .iter()
        .filter_map(|&(id, is_a, rail)| {
            let (o, r, w) = (was(rail)?, now(rail)?, was(id)?);
            Some((id, is_a, rail, (if is_a { w.a } else { w.b }) + across(o, r.a - o.a)))
        })
        .collect()
}

/// Moves a selection by `d`; attached wires stretch and stay square.
pub fn move_selection(prj: &mut Project, page: usize, sel: &BTreeSet<u64>, d: P) {
    move_selection_keeping(prj, page, sel, d, true);
}

/// Moves a selection by `d`, keeping its connections or leaving them ([`Moving::keeping`]).
pub fn move_selection_keeping(prj: &mut Project, page: usize, sel: &BTreeSet<u64>, d: P, keep: bool) {
    let mut m = Moving::keeping(prj, page, sel, keep);
    m.step(prj, page, sel, d);
    m.finish(prj, page);
}

/// Moves the end `is_a` of the wire `wire` to `to`. It leaves what it was connected
/// to and connects to what it meets there; the wire stays square.
pub fn move_wire_end(prj: &mut Project, page: usize, wire: u64, is_a: bool, to: P) -> bool {
    let Some(w) = prj.pages[page].wires.iter().find(|w| w.id == wire) else { return false };
    let d = to - if is_a { w.a } else { w.b };
    let mut m = Moving::wire_end(prj, page, wire, is_a);
    m.step(prj, page, &BTreeSet::new(), d);
    m.finish(prj, page);
    true
}

/// Ends of the selected wires at what does not move: connection points of symbols
/// not selected, and wires not selected running through.
fn held_ends(symbols: &Symbols, page: &Page, sel: &BTreeSet<u64>) -> Vec<HeldEnd> {
    let points: Vec<(u64, P, P)> = pins(symbols, page).into_iter().filter(|(id, _, _)| !sel.contains(id) && !page.junctions.iter().any(|j| j.id == *id)).collect();
    let mut out = Vec::new();
    for w in page.wires.iter().filter(|w| sel.contains(&w.id)) {
        for (is_a, at) in [(true, w.a), (false, w.b)] {
            let rail = page.wires.iter().find(|x| !sel.contains(&x.id) && on_segment_interior(at, x.a, x.b)).map(|x| x.id);
            let owners: Vec<u64> = points.iter().filter(|(_, q, _)| q.same(at)).map(|x| x.0).collect();
            if rail.is_some() || !owners.is_empty() {
                out.push(HeldEnd { wire: w.id, is_a, at, rail, owners, with: Vec::new() });
            }
        }
    }
    out
}

/// Keeps the held ends of moved wires connected. A straight wire keeps its course
/// and direction where it was moved to: its held end only follows the move across it,
/// sliding along the wire it is on or with a new leg from where it was. Where that leg
/// would touch something else, and for a slanted wire, the end stays where it was and
/// the wire is squared afterwards. Other wires there stay with it.
fn hold_ends(prj: &mut Project, page_i: usize, before: &Before, held: &[HeldEnd]) {
    if held.is_empty() {
        return;
    }
    let symbols = prj.symbol_table();
    let page = &prj.pages[page_i];
    let all: Vec<(u64, P, P)> = pins(&symbols, page).into_iter().filter(|(id, _, _)| !page.junctions.iter().any(|j| j.id == *id)).collect();
    for h in held {
        let page = &mut prj.pages[page_i];
        let (Some(o), Some(w)) = (before.wires.iter().find(|o| o.id == h.wire), page.wires.iter().find(|w| w.id == h.wire).cloned()) else { continue };
        let to = h.at + across(o, w.a - o.a);
        let on_rail = h.rail.and_then(|r| page.wires.iter().find(|x| x.id == r)).is_some_and(|r| dist_to_segment(to, r.a, r.b) < TOUCH);
        let clear = |page: &Page| {
            let mid = (h.at + to) * 0.5;
            unobstructed(&symbols, page, &all, h.at, to, &h.owners) && free(page, &all, to) && !page.wires.iter().any(|x| dist_to_segment(mid, x.a, x.b) < TOUCH)
        };
        let to = if to.same(h.at) || on_rail || without(page, |x| x.id == h.wire, clear) { to } else { h.at };
        let leg = (!to.same(h.at) && !on_rail).then(|| Wire { a: h.at, b: to, labels: Vec::new(), ..w.clone() });
        let stay = if on_rail { to } else { h.at };
        for x in page.wires.iter_mut() {
            if x.id == h.wire {
                *(if h.is_a { &mut x.a } else { &mut x.b }) = to;
            }
            for &(_, is_a) in h.with.iter().filter(|e| e.0 == x.id) {
                *(if is_a { &mut x.a } else { &mut x.b }) = stay;
            }
        }
        if let Some(leg) = leg {
            let id = prj.new_id();
            prj.pages[page_i].wires.push(Wire { id, ..leg });
        }
    }
}

/// Rotates a selection by 90 degrees; attached wires stay square.
pub fn rotate(prj: &mut Project, page: usize, sel: &BTreeSet<u64>) {
    turn(prj, page, sel, 1);
}

/// Rotates a selection back by 90 degrees: three quarter turns, with the attached
/// wires squared once, as for one quarter turn.
pub fn rotate_back(prj: &mut Project, page: usize, sel: &BTreeSet<u64>) {
    turn(prj, page, sel, 3);
}

fn turn(prj: &mut Project, page: usize, sel: &BTreeSet<u64>, quarters: u8) {
    let before = Before::of(&prj.pages[page], sel);
    for _ in 0..quarters {
        ops::rotate(&prj.symbol_table(), &mut prj.pages[page], sel);
    }
    square_wires(prj, page, &before);
}

/// Mirrors a selection; attached wires stay square.
pub fn mirror(prj: &mut Project, page: usize, sel: &BTreeSet<u64>) {
    let before = Before::of(&prj.pages[page], sel);
    ops::mirror(&prj.symbol_table(), &mut prj.pages[page], sel);
    square_wires(prj, page, &before);
}

/// Turns symbol `id` to rotation `rot` (quarter turns clockwise) and mirrors it as
/// `mirror` says, with its wires (see [`rotate`], [`mirror`]). Three quarter turns are
/// one turn back: its wires are squared once, as for a single quarter turn.
pub fn orient(prj: &mut Project, page: usize, id: u64, rot: u8, mirror: bool) {
    let Some(s) = prj.pages[page].symbols.iter().find(|s| s.id == id) else { return };
    let (turns, flip) = ((rot % 4 + 4 - s.rot % 4) % 4, s.mirror != mirror);
    let sel = crate::device_boxes::with_points(prj, page, &BTreeSet::from([id]));
    if flip {
        self::mirror(prj, page, &sel);
    }
    match turns {
        3 => rotate_back(prj, page, &sel),
        n => (0..n).for_each(|_| rotate(prj, page, &sel)),
    }
}

fn upright(w: &Wire) -> bool {
    (w.a.x - w.b.x).abs() < TOUCH
}

fn level(w: &Wire) -> bool {
    (w.a.y - w.b.y).abs() < TOUCH
}

/// Runs `f` on the page without the wires `skip` selects.
fn without<T>(page: &mut Page, skip: impl Fn(&Wire) -> bool, f: impl FnOnce(&Page) -> T) -> T {
    let all = std::mem::take(&mut page.wires);
    page.wires = all.iter().filter(|w| !skip(w)).cloned().collect();
    let out = f(page);
    page.wires = all;
    out
}

/// Nothing to connect to at `q`: neither a connection point nor a wire.
fn free(page: &Page, all: &[(u64, P, P)], q: P) -> bool {
    !all.iter().any(|(_, o, _)| o.same(q)) && !page.wires.iter().any(|w| dist_to_segment(q, w.a, w.b) < TOUCH)
}

/// Can a wire ending at `from` go to `to` along the straight run of wires it is on?
fn on_run(page: &Page, from: P, to: P) -> bool {
    let len = from.dist(to);
    let dir = (to - from) * (1.0 / len);
    let along = |q: P| (q - from).x * dir.x + (q - from).y * dir.y;
    let on_line = |q: P| ((q - from).x * dir.y - (q - from).y * dir.x).abs() < TOUCH;
    let mut reach = 0.0;
    loop {
        let wires = page.wires.iter().filter(|w| on_line(w.a) && on_line(w.b));
        let next = wires.filter(|w| along(w.a).min(along(w.b)) <= reach + TOUCH).map(|w| along(w.a).max(along(w.b))).fold(reach, f32::max);
        if next >= len - TOUCH {
            return true;
        }
        if next <= reach + TOUCH {
            return false;
        }
        reach = next;
    }
}

/// Is the path clear for the connection between symbols `ends`? Its corners must not
/// touch anything, or they would connect it.
fn path_clear(symbols: &Symbols, page: &Page, all: &[(u64, P, P)], path: &[P], ends: &[u64]) -> bool {
    path.windows(2).all(|s| unobstructed(symbols, page, all, s[0], s[1], ends)) && path[1..path.len() - 1].iter().all(|q| free(page, all, *q))
}

/// Connection from `a` to `b` that leaves both in the direction of the wire it
/// replaces, with a jog between them.
fn jog(a: P, b: P, vertical: bool, clear: impl Fn(&[P]) -> bool) -> Option<Vec<P>> {
    let (from, to) = if vertical { (a.y, b.y) } else { (a.x, b.x) };
    [1.0 / 2.0, 1.0 / 3.0, 2.0 / 3.0, 1.0 / 4.0, 3.0 / 4.0].into_iter().find_map(|t: f32| {
        let v = ((from + (to - from) * t) / GRID).round() * GRID;
        let path = if vertical { [a, p(a.x, v), p(b.x, v), b] } else { [a, p(v, a.y), p(v, b.y), b] };
        (!path[1].same(a) && !path[2].same(b) && clear(&path)).then(|| path.to_vec())
    })
}

/// Point at distance `at` along the line through `pts`.
fn point_along(pts: &[P], mut at: f32) -> P {
    for s in pts.windows(2) {
        let len = s[0].dist(s[1]);
        if at <= len {
            return s[0] + (s[1] - s[0]) * (at / len.max(TOUCH));
        }
        at -= len;
    }
    pts[pts.len() - 1]
}

/// Keeps the points of `before` on their wires. `bent` holds the wires that were
/// split or routed anew, with their course and the wires that now run it; a point
/// still on its wire stays, also where another one crosses it, and a point
/// that left its wire takes the same share of its length, or a place near it where no
/// other wire takes it.
fn place_points(page: &mut Page, before: &Before, bent: &HashMap<u64, (Vec<P>, Vec<u64>)>) {
    // A point on a wire that is as it was and where it was stays as it is.
    let now: HashMap<u64, (P, u64)> = page.conn_defs.iter().map(|c| (c.id, (c.pos, c.line))).collect();
    let was: HashMap<u64, &Wire> = before.wires.iter().map(|w| (w.id, w)).collect();
    let same: HashSet<u64> = page.wires.iter().filter(|w| was.get(&w.id).is_some_and(|o| o.a == w.a && o.b == w.b && o.bend == w.bend)).map(|w| w.id).collect();
    for h in before.points.iter().filter(|h| bent.contains_key(&h.wire) || !same.contains(&h.wire) || now.get(&h.id) != Some(&(h.pos, h.wire))) {
        let (line, owners) = match (bent.get(&h.wire), page.wires.iter().find(|w| w.id == h.wire)) {
            (Some((l, o)), _) => (l.clone(), o.clone()),
            (None, Some(w)) => (w.drawn_points(), vec![w.id]),
            (None, None) => continue,
        };
        let on_line = |q: P| page.wires.iter().any(|x| owners.contains(&x.id) && x.distance_to(q) < ON_WIRE);
        let own = |q: P| conndef::wire_at(page, q).is_some_and(|x| owners.contains(&x.id));
        let len: f32 = line.windows(2).map(|s| s[0].dist(s[1])).sum();
        let at = |steps: f32| point_along(&line, (h.along * len + steps * GRID).clamp(0.0, len));
        let pos = if on_line(h.pos) { h.pos } else { [0.0, 1.0, -1.0, 2.0, -2.0].map(at).into_iter().find(|q| own(*q)).unwrap_or_else(|| at(0.0)) };
        // The piece of its course the point is on now becomes its line.
        let pieces: Vec<Wire> = page.wires.iter().filter(|w| owners.contains(&w.id)).cloned().collect();
        if let Some(c) = page.conn_defs.iter_mut().find(|c| c.id == h.id) {
            c.pos = pos;
            c.line = if owners.contains(&c.line) { c.line } else { h.wire };
            c.bind(&pieces);
        }
    }
}

/// Keeps the connection symbols of `before` with their wires: one whose wires no
/// longer form it where it is goes to where the wire ends that met at it are now and
/// form it again (a T-junction slides along the rail with its drop).
fn place_junctions(page: &mut Page, before: &Before) {
    for h in &before.junctions {
        let Some(j) = page.junctions.iter().find(|j| j.id == h.id) else { continue };
        let mut want = j.arms();
        want.sort();
        let forms = |q: P| crate::netlist::junctions::arms(page, q).is_some_and(|a| a == want);
        if forms(j.pos) {
            continue;
        }
        let ends = h.ends.iter().filter_map(|&(id, is_a)| page.wires.iter().find(|w| w.id == id).map(|w| if is_a { w.a } else { w.b }));
        let Some(to) = ends.filter(|q| !q.same(j.pos)).find(|q| forms(*q)) else { continue };
        if let Some(j) = page.junctions.iter_mut().find(|j| j.id == h.id) {
            j.pos = to;
        }
    }
}

/// The corner wire `leg` folded away into the wire `into`: its labels move there at
/// the places they had, its connection definition points stay on that wire.
fn fold_leg(page: &mut Page, leg: &Wire, into: u64, splits: &mut Splits) {
    let Some(w) = page.wires.iter_mut().find(|x| x.id == into) else { return };
    for mut label in leg.labels.iter().cloned() {
        label.rebase(leg, w.a, w.b);
        if !w.labels.contains(&label) {
            w.labels.push(label);
        }
    }
    splits.points.insert(leg.id, (vec![w.a, w.b], vec![into]));
}

/// Redistributes placed labels once when a stretched wire becomes several legs.
pub fn place_wire_labels(page: &mut Page, old: &Wire, course: &[P], added: &[u64]) {
    let owns = |id| id == old.id || added.contains(&id);
    for wire in page.wires.iter_mut().filter(|w| owns(w.id)) {wire.labels.clear();}
    let length: f32 = course.windows(2).map(|s| s[0].dist(s[1])).sum();
    for label in &old.labels {
        let previous = label.attachment(old);
        let at = if course.windows(2).any(|s| dist_to_segment(previous, s[0], s[1]) < TOUCH) {previous}
            else {point_along(course, label.along * length)};
        if let Some(wire) = page.wires.iter_mut().find(|w| owns(w.id) && dist_to_segment(at, w.a, w.b) < TOUCH) {
            let mut placed = label.clone();
            placed.along = wire.a.dist(at) / wire.a.dist(wire.b).max(TOUCH);
            wire.labels.push(placed);
        }
    }
}

/// Distance along the line through `pts` to its point nearest to `q`.
fn distance_along(pts: &[P], q: P) -> f32 {
    let (mut best, mut at, mut walked) = (f32::MAX, 0.0, 0.0);
    for s in pts.windows(2) {
        let (d, len) = (s[1] - s[0], s[0].dist(s[1]));
        let t = if len > 0.0 { (((q - s[0]).x * d.x + (q - s[0]).y * d.y) / (len * len)).clamp(0.0, 1.0) } else { 0.0 };
        let gap = (s[0] + d * t).dist(q);
        if gap < best {
            (best, at) = (gap, walked + len * t);
        }
        walked += len;
    }
    at
}

/// Puts the labels of the wires `old` of a connection that ran along `was` at the
/// same share of the length along `course`, on the wires `owners` that run it now.
fn move_labels(page: &mut Page, old: &[Wire], was: &[P], course: &[P], owners: &[u64]) {
    let length = |pts: &[P]| pts.windows(2).map(|s| s[0].dist(s[1])).sum::<f32>();
    let (from, to) = (length(was).max(TOUCH), length(course));
    let labels: Vec<(f32, crate::model::wiring::WireLabel)> = old.iter().flat_map(|w| w.labels.iter().map(move |l| (distance_along(was, l.attachment(w)) / from, l.clone()))).collect();
    for x in page.wires.iter_mut().filter(|x| owners.contains(&x.id)) {
        x.labels.clear();
    }
    for (share, mut label) in labels {
        let at = point_along(course, share * to);
        if let Some(x) = page.wires.iter_mut().find(|x| owners.contains(&x.id) && dist_to_segment(at, x.a, x.b) < TOUCH) {
            label.along = x.a.dist(at) / x.a.dist(x.b).max(TOUCH);
            x.labels.push(label);
        }
    }
}

/// The wires that go on from `from`, where the wire `skip` ends: past corners where
/// one unchanged wire goes on and nothing else connects, up to a connection point, a
/// connection symbol, a branch or a wire running through. Returns their ids and the
/// course from `from` to where the connection ends.
fn connection(page: &Page, all: &[(u64, P, P)], before: &Before, skip: u64, from: P) -> (Vec<u64>, Vec<P>) {
    let unchanged = |x: &Wire| before.wires.iter().any(|o| o.id == x.id && o.a.same(x.a) && o.b.same(x.b));
    let (mut ids, mut course, mut last) = (Vec::new(), vec![from], skip);
    loop {
        let at = course[course.len() - 1];
        if all.iter().any(|(_, q, _)| q.same(at)) || page.junctions.iter().any(|j| j.pos.same(at)) {
            break;
        }
        let mut touching = page.wires.iter().filter(|x| x.id != last && x.id != skip && dist_to_segment(at, x.a, x.b) < TOUCH);
        let (Some(next), None) = (touching.next(), touching.next()) else { break };
        let far = if next.a.same(at) {
            next.b
        } else if next.b.same(at) {
            next.a
        } else {
            break;
        };
        if !unchanged(next) || ids.contains(&next.id) {
            break;
        }
        ids.push(next.id);
        course.push(far);
        last = next.id;
    }
    (ids, course)
}

/// What a page needs to square or route its wires again.
struct Ctx<'a> {
    symbols: &'a Symbols,
    area: R,
    all: &'a [(u64, P, P)],
    before: &'a Before,
}

/// Wires split or routed anew: their course with the wires that run it (connection
/// definition points), and the wires added to each (cable definition lines).
#[derive(Default)]
struct Splits {
    points: HashMap<u64, (Vec<P>, Vec<u64>)>,
    lines: HashMap<u64, Vec<u64>>,
}

/// Routes the connection of the wire `w`, diagonal after a move, anew: from its moved
/// end `m` past the corners after its far end `f` to where the connection ends, the
/// way of the least weight ([`REROUTE`]). The wires past `f` are replaced. Returns
/// false when there is no such way.
fn reroute(prj: &mut Project, page_i: usize, cx: &Ctx, w: &Wire, (m, f): (P, P), pending: &BTreeSet<u64>, splits: &mut Splits) -> bool {
    let page = &prj.pages[page_i];
    let (chain, mut was) = connection(page, cx.all, cx.before, w.id, f);
    let goal = was[was.len() - 1];
    if goal.same(m) {
        return false;
    }
    let mut old = vec![w.clone()];
    old.extend(chain.iter().filter_map(|id| page.wires.iter().find(|x| x.id == *id)).cloned());
    let gone = |x: &Wire| x.id == w.id || chain.contains(&x.id) || pending.contains(&x.id);
    let Some(path) = without(&mut prj.pages[page_i], gone, |page| search(cx.symbols, page, cx.area, m, goal, REROUTE)) else { return false };
    was.insert(0, m);
    let page = &mut prj.pages[page_i];
    page.wires.retain(|x| !chain.contains(&x.id));
    if let Some(x) = page.wires.iter_mut().find(|x| x.id == w.id) {
        (x.a, x.b) = (path[0], path[1]);
    }
    let mut owners = vec![w.id];
    for seg in path[1..].windows(2) {
        let nid = prj.new_id();
        prj.pages[page_i].wires.push(Wire { id: nid, a: seg[0], b: seg[1], labels: Vec::new(), ..w.clone() });
        owners.push(nid);
    }
    move_labels(&mut prj.pages[page_i], &old, &was, &path, &owners);
    for o in &old {
        splits.points.insert(o.id, (path.clone(), owners.clone()));
    }
    splits.lines.insert(w.id, owners[1..].to_vec());
    true
}

/// First and last place, as distances from `at` in direction `dir`, where `wires`
/// cross the endless line through `at`.
fn reach<'a>(wires: impl Iterator<Item = &'a Wire>, at: P, dir: P) -> Option<(f32, f32)> {
    let across = |q: P| (q - at).y * dir.x - (q - at).x * dir.y;
    let hits = wires.filter_map(|w| {
        let (from_a, from_b) = (across(w.a), across(w.b));
        let q = w.a + (w.b - w.a) * (from_a / (from_a - from_b));
        (from_a * from_b <= 0.0 && from_a != from_b).then(|| (q - at).x * dir.x + (q - at).y * dir.y)
    });
    hits.fold(None, |r, t| r.map_or(Some((t, t)), |(lo, hi): (f32, f32)| Some((lo.min(t), hi.max(t)))))
}

/// Ends of a line that crosses `wires` and nothing else with its direction kept: as
/// near to where it is as possible, at its old reach past the wires or else closer.
fn across_wires(page: &Page, h: &HeldLine, wires: &BTreeSet<u64>, split: &HashMap<u64, Vec<u64>>) -> Option<(P, P)> {
    const MAX_STEPS: i32 = 64;
    let owner = |id: u64| split.iter().find(|(_, added)| added.contains(&id)).map_or(id, |(wire, _)| *wire);
    let fits = |a: P, b: P| cabledef::crossed_wires(page, a, b).into_iter().map(owner).collect::<BTreeSet<_>>() == *wires;
    if fits(h.a, h.b) {
        return Some((h.a, h.b));
    }
    let dir = (h.b - h.a) * (1.0 / h.a.dist(h.b).max(TOUCH));
    let side = p(-dir.y, dir.x);
    let own: Vec<&Wire> = page.wires.iter().filter(|w| wires.contains(&owner(w.id))).collect();
    let steps = (0..=MAX_STEPS).flat_map(|n| [n, -n]);
    steps.map(|n| h.a + side * (n as f32 * GRID)).find_map(|at| {
        let met = wires.iter().all(|id| reach(own.iter().copied().filter(|w| owner(w.id) == *id), at, dir).is_some());
        let (first, last) = reach(own.iter().copied(), at, dir).filter(|_| met)?;
        let ends = |past: (f32, f32)| (at + dir * (first - past.0), at + dir * (last + past.1));
        let close = (h.past.0.min(GRID / 4.0), h.past.1.min(GRID / 4.0));
        [ends(h.past), ends(close)].into_iter().find(|(a, b)| fits(*a, *b))
    })
}

/// Keeps the cable definition lines of `before` across their wires; `split` holds the
/// wires added to a wire. A line that finds no such place stays where it was.
fn place_lines(page: &mut Page, before: &Before, split: &HashMap<u64, Vec<u64>>) {
    for h in &before.lines {
        let wires = h.wires.iter().copied().filter(|id| page.wires.iter().any(|w| w.id == *id)).collect();
        let (a, b) = across_wires(page, h, &wires, split).unwrap_or((h.a, h.b));
        if let Some(c) = page.cable_defs.iter_mut().find(|c| c.id == h.id) {
            (c.a, c.b) = (a, b);
        }
    }
}

/// Squares the wires that a move left diagonal; `before` holds the page as it was.
/// A wire keeps its direction: its far end slides along the wire at that end when
/// this connects nothing new (an open end, a corner, or a junction on a run of wires
/// such as a rail), otherwise the wire gets a jog or a route. A corner whose wire
/// shrinks to nothing that way is dropped and the wire joins the one in line after it,
/// so turning a symbol back straightens what turning it bent. One that cannot be
/// squared without touching other connections stays as it is. With rerouting on
/// ([`WireSettings::reroute`]) a wire that does not slide along a run, or meets a
/// corner, is routed anew with the corners after it ([`reroute`]). Connection
/// definition points and cable definition lines stay on their wires.
pub fn square_wires(prj: &mut Project, page_i: usize, before: &Before) {
    let symbols = prj.symbol_table();
    let area = crate::frame::of_page(prj, page_i).area();
    let rerouting = prj.wire_settings.reroute;
    let was = |id: u64| before.wires.iter().find(|o| o.id == id);
    let mut bent = Vec::new();
    for w in &prj.pages[page_i].wires {
        if let Some(o) = was(w.id).filter(|o| upright(o) != level(o) && !upright(w) && !level(w)) {
            bent.push((w.id, !w.a.same(o.a), upright(o)));
        }
    }
    let mut pending: BTreeSet<u64> = bent.iter().map(|b| b.0).collect();
    // Connection symbols do not hold the wires: they follow them afterwards.
    let pg = &prj.pages[page_i];
    let all: Vec<(u64, P, P)> = pins(&symbols, pg).into_iter().filter(|(id, _, _)| !pg.junctions.iter().any(|j| j.id == *id)).collect();
    let cx = Ctx { symbols: &symbols, area, all: &all, before };
    let mut splits = Splits::default();
    let mut folded = Vec::new();
    for (id, a_moved, vertical) in bent {
        pending.remove(&id);
        let page = &mut prj.pages[page_i];
        let Some(w) = page.wires.iter().find(|w| w.id == id).filter(|w| !upright(w) && !level(w)).cloned() else { continue };
        let (m, f) = if a_moved { (w.a, w.b) } else { (w.b, w.a) };
        let to = if vertical { p(m.x, f.y) } else { p(f.x, m.y) };
        let pin_at_f = all.iter().any(|(_, q, _)| q.same(f));
        let ends: Vec<u64> = all.iter().filter(|(_, q, _)| q.same(m) || q.same(f)).map(|x| x.0).collect();
        // The far end is a corner with the only other wire there, running across.
        let mut at_f = page.wires.iter().filter(|x| x.id != id && dist_to_segment(f, x.a, x.b) < TOUCH);
        let (first, second) = (at_f.next(), at_f.next());
        let open = !pin_at_f && first.is_none();
        let corner = match (first, second) {
            (Some(n), None) if !pin_at_f && (n.a.same(f) || n.b.same(f)) => {
                let o = was(n.id).unwrap_or(n);
                (if vertical { level(o) } else { upright(o) }).then_some(n.id)
            }
            _ => None,
        };
        // The corner folds away where its wire ends at `to`, is like this one and no
        // cable definition line crosses it (that line would have nothing to cross): the
        // wire runs straight on and takes its labels and points.
        let leg_wire = corner.and_then(|n| page.wires.iter().find(|x| x.id == n)).cloned();
        let crossed = |n: &Wire| before.lines.iter().any(|h| h.wires.contains(&n.id));
        let folds = leg_wire.as_ref().is_some_and(|n| (n.a.same(to) || n.b.same(to)) && n.same_properties(&w) && !crossed(n));
        let settled = |x: &Wire| x.id == id || pending.contains(&x.id);
        let leg = |page: &Page, a: P, b: P| unobstructed(&symbols, page, &all, a, b, &ends);
        let slides = match corner {
            Some(n) => without(page, |x| settled(x) || x.id == n, |page| leg(page, m, to) && leg(page, f, to) && (folds || free(page, &all, to))),
            None if open => without(page, settled, |page| leg(page, m, to) && free(page, &all, to)),
            None => !pin_at_f && without(page, settled, |page| leg(page, m, to) && on_run(page, f, to)),
        };
        if rerouting && (corner.is_some() || !slides) && reroute(prj, page_i, &cx, &w, (m, f), &pending, &mut splits) {
            continue;
        }
        let page = &mut prj.pages[page_i];
        if slides {
            for x in page.wires.iter_mut().filter(|x| x.id == id || Some(x.id) == corner) {
                if x.a.same(f) {
                    x.a = to;
                } else if x.b.same(f) {
                    x.b = to;
                }
            }
            if let Some(n) = leg_wire.filter(|_| folds) {
                fold_leg(page, &n, id, &mut splits);
                folded.push(id);
            }
            continue;
        }
        let path = without(page, settled, |page| {
            jog(m, f, vertical, |path| path_clear(&symbols, page, &all, path, &ends)).or_else(|| search(&symbols, page, area, m, f, SQUARE))
        });
        let Some(path) = path else { continue };
        if let Some(x) = page.wires.iter_mut().find(|x| x.id == id) {
            (x.a, x.b) = (path[0], path[1]);
        }
        let mut added = Vec::new();
        for seg in path[1..].windows(2) {
            let nid = prj.new_id();
            prj.pages[page_i].wires.push(Wire { id: nid, a: seg[0], b: seg[1], labels:Vec::new(), ..w.clone() });
            added.push(nid);
        }
        let mut course = path;
        if !a_moved {
            course.reverse();
        }
        place_wire_labels(&mut prj.pages[page_i], &w, &course, &added);
        splits.points.insert(id, (course, std::iter::once(id).chain(added.iter().copied()).collect()));
        splits.lines.insert(id, added);
    }
    place_points(&mut prj.pages[page_i], before, &splits.points);
    ops::cleanup_wires(&mut prj.pages[page_i]);
    place_junctions(&mut prj.pages[page_i], before);
    place_lines(&mut prj.pages[page_i], before, &splits.lines);
    merge_collinear_where(&symbols, &mut prj.pages[page_i], |w, v| folded.contains(&w.id) || folded.contains(&v.id));
    // Points moved with the selection, and those whose wire the clean-up took.
    prj.pages[page_i].bind_points();
}

const DIRS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Costs of a path on the grid: a step, a bend and crossing a wire.
#[derive(Clone, Copy)]
pub struct Costs {
    pub step: u32,
    pub bend: u32,
    pub jump: u32,
}

/// Routes of the wire tool and wires squared after a move: as few bends as possible.
pub const SQUARE: Costs = Costs { step: 1, bend: 4, jump: 0 };
/// Connections routed anew after a move, in tenths: the length in grid steps, 1.2 per
/// bend and 1.5 per wire crossed (a jump).
pub const REROUTE: Costs = Costs { step: 10, bend: 12, jump: 15 };

/// Orthogonal path on the grid from `a` to `b` inside `area` that avoids symbols,
/// other connection points, wire ends and running along other wires (crossing them
/// is allowed). Falls back to a single corner when there is no such path.
pub fn route(symbols: &Symbols, page: &Page, area: R, a: P, b: P) -> Vec<P> {
    search(symbols, page, area, a, b, SQUARE).unwrap_or_else(|| {
        if a.x == b.x || a.y == b.y {
            vec![a, b]
        } else {
            vec![a, p(b.x, a.y), b]
        }
    })
}

pub fn search(symbols: &Symbols, page: &Page, area: R, a: P, b: P, costs: Costs) -> Option<Vec<P>> {
    let cell = |q: P| ((q.x / GRID).round() as i32, (q.y / GRID).round() as i32);
    let at = |c: (i32, i32)| p(c.0 as f32 * GRID, c.1 as f32 * GRID);
    let (x0, y0) = cell(area.min);
    let (x1, y1) = cell(area.max);
    let (start, goal) = (cell(a), cell(b));
    if !at(start).same(a) || !at(goal).same(b) {
        return None;
    }
    let all = pins(symbols, page);
    let boxes: Vec<R> = page
        .symbols
        .iter()
        .filter_map(|s| symbols.get(&s.sym).filter(|d| s.func(d) != Func::Graphic).map(|d| s.bounds(&d)))
        .collect();
    let blocked = |c: (i32, i32)| {
        if c == start || c == goal {
            return false;
        }
        let q = at(c);
        boxes.iter().any(|r| r.contains(q))
            || all.iter().any(|(_, o, _)| o.same(q))
            || page.wires.iter().any(|w| w.a.same(q) || w.b.same(q))
    };
    // Lies inside a horizontal / vertical wire.
    let on_wire = |c: (i32, i32), horizontal: bool| {
        let q = at(c);
        page.wires.iter().any(|w| (w.a.y == w.b.y) == horizontal && on_segment_interior(q, w.a, w.b))
    };
    let h = |c: (i32, i32)| ((c.0 - goal.0).unsigned_abs() + (c.1 - goal.1).unsigned_abs()) * costs.step;
    // State: cell and direction of arrival (4 = start).
    type State = ((i32, i32), usize);
    let mut dist: HashMap<State, u32> = HashMap::new();
    let mut prev: HashMap<State, State> = HashMap::new();
    let mut heap = BinaryHeap::new();
    dist.insert((start, 4), 0);
    heap.push(Reverse((h(start), 0u32, start, 4usize)));
    let mut found = None;
    while let Some(Reverse((_, g, c, dir))) = heap.pop() {
        if dist.get(&(c, dir)).is_some_and(|&d| d < g) {
            continue;
        }
        if c == goal {
            found = Some((c, dir));
            break;
        }
        let crossing_here = c != start && (on_wire(c, true) || on_wire(c, false));
        for (k, (dx, dy)) in DIRS.iter().enumerate() {
            let bend = dir != 4 && dir != k;
            if bend && crossing_here {
                continue;
            }
            if dir != 4 && DIRS[dir] == (-dx, -dy) {
                continue;
            }
            let n = (c.0 + dx, c.1 + dy);
            if n.0 < x0 || n.0 > x1 || n.1 < y0 || n.1 > y1 || blocked(n) {
                continue;
            }
            if on_wire(n, *dy == 0) {
                continue;
            }
            let jump = costs.jump > 0 && on_wire(n, *dy != 0);
            let ng = g + costs.step + if bend { costs.bend } else { 0 } + if jump { costs.jump } else { 0 };
            if dist.get(&(n, k)).is_none_or(|&d| ng < d) {
                dist.insert((n, k), ng);
                prev.insert((n, k), (c, dir));
                heap.push(Reverse((ng + h(n), ng, n, k)));
            }
        }
    }
    let mut s = found?;
    let mut cells = vec![s.0];
    while let Some(&q) = prev.get(&s) {
        cells.push(q.0);
        s = q;
    }
    cells.reverse();
    // Keep the corners only.
    let mut pts: Vec<P> = Vec::new();
    for (i, c) in cells.iter().enumerate() {
        let corner = i == 0 || i + 1 == cells.len() || {
            let (a, b) = (cells[i - 1], cells[i + 1]);
            (c.0 - a.0, c.1 - a.1) != (b.0 - c.0, b.1 - c.1)
        };
        if corner {
            pts.push(at(*c));
        }
    }
    Some(pts)
}

/// Joins collinear wires that meet end to end where nothing else connects. Returns
/// the number of wires removed.
pub fn merge_collinear(symbols: &Symbols, page: &mut Page) -> usize {
    merge_collinear_where(symbols, page, |_, _| true).len()
}

/// A wire's id and ends, to find the wires an edit changed ([`join_changed`]).
pub type Shape = (u64, P, P);

/// The wires of a page as they are now.
pub fn shapes(page: &Page) -> Vec<Shape> {
    page.wires.iter().map(|w| (w.id, w.a, w.b)).collect()
}

/// [`merge_collinear`] for the pairs of wires of which at least one is new or changed
/// since `before`: a wire drawn in line with another or a straightened step becomes
/// one wire. Returns the wires removed with the wire each was joined to.
pub fn join_changed(symbols: &Symbols, page: &mut Page, before: &[Shape]) -> Vec<(u64, u64)> {
    let changed = |w: &Wire| !before.iter().any(|&(id, a, b)| id == w.id && a.same(w.a) && b.same(w.b));
    merge_collinear_where(symbols, page, |w, v| changed(w) || changed(v))
}

/// The wire `id` is part of after the joins of [`join_changed`].
pub fn joined_into(joins: &[(u64, u64)], mut id: u64) -> u64 {
    while let Some(&(_, kept)) = joins.iter().find(|(removed, _)| *removed == id) {
        id = kept;
    }
    id
}

/// [`merge_collinear`] for the pairs of wires `pick` accepts.
fn merge_collinear_where(symbols: &Symbols, page: &mut Page, pick: impl Fn(&Wire, &Wire) -> bool) -> Vec<(u64, u64)> {
    let mut removed = Vec::new();
    loop {
        let all = pins(symbols, page);
        let mut merged = None;
        'outer: for i in 0..page.wires.len() {
            for j in i + 1..page.wires.len() {
                let (w, v) = (&page.wires[i], &page.wires[j]);
                let shared = [(w.a, w.b, v.a, v.b), (w.a, w.b, v.b, v.a), (w.b, w.a, v.a, v.b), (w.b, w.a, v.b, v.a)]
                    .into_iter()
                    .find(|(m, _, n, _)| m.same(*n));
                let Some((m, far_w, _, far_v)) = shared else { continue };
                let collinear = (far_w.x == m.x && far_v.x == m.x) || (far_w.y == m.y && far_v.y == m.y);
                let opposite = (far_w - m).x * (far_v - m).x + (far_w - m).y * (far_v - m).y < 0.0;
                let alone = page.wires.iter().filter(|x| x.a.same(m) || x.b.same(m) || on_segment_interior(m, x.a, x.b)).count() == 2
                    && !all.iter().any(|(_, q, _)| q.same(m));
                let same_props = w.same_properties(v);
                if collinear && opposite && alone && same_props && pick(w, v) {
                    merged = Some((i, j, far_w, far_v));
                    break 'outer;
                }
            }
        }
        let Some((i, j, a, b)) = merged else { break };
        let mut labels = Vec::new();
        for wire in [&page.wires[i], &page.wires[j]] {
            for mut label in wire.labels.clone() {
                label.rebase(wire, a, b);
                if !labels.contains(&label) {labels.push(label);}
            }
        }
        page.wires[i].a = a;
        page.wires[i].b = b;
        page.wires[i].labels = labels;
        removed.push((page.wires[j].id, page.wires[i].id));
        page.wires.remove(j);
    }
    // The points of joined wires go to the wire they form, where they are.
    for c in page.conn_defs.iter_mut().filter(|c| removed.iter().any(|&(r, k)| c.line == r || c.line == k)) {
        c.line = joined_into(&removed, c.line);
        c.bind(&page.wires);
    }
    crate::model::connection::join_numbers(&mut page.conn_defs, &removed.iter().map(|r| joined_into(&removed, r.1)).collect());
    removed
}
