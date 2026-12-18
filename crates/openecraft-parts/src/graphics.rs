//! Graphical models of parts: a 2D front view (for mounting layouts) and a 3D mesh
//! (for the 3D panel view), with importers for SVG, STL and OBJ.
//!
//! Units are millimetres.
//! - 2D: origin at the top left corner of the front view, x to the right, y down.
//! - 3D: x to the right, y up, z towards the viewer (out of the mounting plate).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Largest mesh accepted by the importers.
pub const MAX_TRIANGLES: usize = 200_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Prim2d {
    Line { a: [f32; 2], b: [f32; 2] },
    Rect { min: [f32; 2], max: [f32; 2], #[serde(default)] fill: bool },
    Circle { c: [f32; 2], r: f32, #[serde(default)] fill: bool },
    Polyline { pts: Vec<[f32; 2]>, #[serde(default)] closed: bool, #[serde(default)] fill: bool },
    Text { pos: [f32; 2], text: String, size: f32 },
}

/// Front view of a part.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Model2d {
    pub width: f32,
    pub height: f32,
    pub prims: Vec<Prim2d>,
}

/// Triangle mesh of a part.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mesh3d {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    /// Colour (red, green, blue) of each triangle; triangles without one (all of an
    /// imported mesh) have the colour the view gives the device.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<[u8; 3]>,
}

/// Colour of the triangles of a painted mesh that were not painted.
pub const UNPAINTED: [u8; 3] = [200, 204, 210];

/// Colour of the door of an enclosure's model (with what is mounted on it: hinge
/// leaves, lock, seal): the panel layout opens the triangles of this colour with the
/// door.
pub const DOOR_PAINT: [u8; 3] = [190, 194, 200];

impl Mesh3d {
    /// Axis aligned bounding box (min, max).
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for v in &self.vertices {
            for k in 0..3 {
                min[k] = min[k].min(v[k]);
                max[k] = max[k].max(v[k]);
            }
        }
        if self.vertices.is_empty() {
            ([0.0; 3], [0.0; 3])
        } else {
            (min, max)
        }
    }

    /// Width, height, depth.
    pub fn size(&self) -> [f32; 3] {
        let (min, max) = self.bounds();
        [max[0] - min[0], max[1] - min[1], max[2] - min[2]]
    }

    /// Moves the mesh so that its bounding box starts at the origin.
    pub fn normalize(&mut self) {
        let (min, _) = self.bounds();
        for v in &mut self.vertices {
            for k in 0..3 {
                v[k] -= min[k];
            }
        }
    }

    pub fn scale(&mut self, f: f32) {
        for v in &mut self.vertices {
            for c in v.iter_mut() {
                *c *= f;
            }
        }
        self.normalize();
    }

    /// Rotates by 90° around an axis (0 = x, 1 = y, 2 = z), right handed.
    pub fn rotate90(&mut self, axis: usize) {
        for v in &mut self.vertices {
            let [x, y, z] = *v;
            *v = match axis {
                0 => [x, -z, y],
                1 => [z, y, -x],
                _ => [-y, x, z],
            };
        }
        self.normalize();
    }

    /// Colour of triangle `i`, if the mesh is painted.
    pub fn color(&self, i: usize) -> Option<[u8; 3]> {
        self.colors.get(i).copied()
    }

    /// Paints the triangles from `from` on with `c` (the ones before without a colour
    /// get [`UNPAINTED`]).
    pub fn paint(&mut self, from: usize, c: [u8; 3]) {
        let from = from.min(self.triangles.len());
        if self.colors.len() < from {
            self.colors.resize(from, UNPAINTED);
        }
        self.colors.truncate(from);
        self.colors.resize(self.triangles.len(), c);
    }

    /// A box painted with `c`.
    pub fn add_painted_box(&mut self, min: [f32; 3], max: [f32; 3], c: [u8; 3]) {
        let from = self.triangles.len();
        self.add_box(min, max);
        self.paint(from, c);
    }

    /// A closed frustum along `axis` (0 = x, 1 = y, 2 = z) from the centre `base` over
    /// `len`, with the radius `r0` at the base and `r1` at the other end, `n` sides,
    /// painted with `c` (outward facing, counter clockwise triangles).
    #[allow(clippy::too_many_arguments)]
    pub fn add_frustum(&mut self, base: [f32; 3], axis: usize, r0: f32, r1: f32, len: f32, n: usize, c: [u8; 3]) {
        let from = self.triangles.len();
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let first = self.vertices.len() as u32;
        let n = n.max(3);
        for (r, along) in [(r0, 0.0), (r1, len)] {
            for k in 0..n {
                let t = k as f32 / n as f32 * std::f32::consts::TAU;
                let mut q = base;
                q[u] += r * t.cos();
                q[v] += r * t.sin();
                q[axis] += along;
                self.vertices.push(q);
            }
        }
        let mut c1 = base;
        c1[axis] += len;
        self.vertices.push(base);
        self.vertices.push(c1);
        let (bottom, top, n32) = (first, first + n as u32, n as u32);
        let (cb, ct) = (first + 2 * n32, first + 2 * n32 + 1);
        for k in 0..n32 {
            let k1 = (k + 1) % n32;
            self.triangles.push([bottom + k, bottom + k1, top + k1]);
            self.triangles.push([bottom + k, top + k1, top + k]);
            if r0 > 0.0 {
                self.triangles.push([cb, bottom + k1, bottom + k]);
            }
            if r1 > 0.0 {
                self.triangles.push([ct, top + k, top + k1]);
            }
        }
        self.paint(from, c);
    }

    /// A closed cylinder (see [`Mesh3d::add_frustum`]).
    #[allow(clippy::too_many_arguments)]
    pub fn add_cylinder(&mut self, base: [f32; 3], axis: usize, r: f32, len: f32, n: usize, c: [u8; 3]) {
        self.add_frustum(base, axis, r, r, len, n, c);
    }

    /// Adds an axis aligned box (outward facing, counter clockwise triangles).
    pub fn add_box(&mut self, min: [f32; 3], max: [f32; 3]) {
        let base = self.vertices.len() as u32;
        for i in 0..8u32 {
            self.vertices.push([
                if i & 4 == 0 { min[0] } else { max[0] },
                if i & 2 == 0 { min[1] } else { max[1] },
                if i & 1 == 0 { min[2] } else { max[2] },
            ]);
        }
        // Faces as quads of corner indices (bits: x y z), counter clockwise from outside.
        let quads = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
        for q in quads {
            self.triangles.push([base + q[0], base + q[1], base + q[2]]);
            self.triangles.push([base + q[0], base + q[2], base + q[3]]);
        }
    }
}

/// Collects triangles and merges identical vertices (STL / OBJ / STEP import).
pub struct MeshBuilder {
    scale: f32,
    mesh: Mesh3d,
    index: HashMap<(i64, i64, i64), u32>,
}

impl Default for MeshBuilder {
    fn default() -> Self {
        MeshBuilder::new()
    }
}

impl MeshBuilder {
    pub fn new() -> MeshBuilder {
        MeshBuilder::scaled(1.0)
    }

    /// A builder that multiplies every coordinate by `scale` (millimetres per unit of the
    /// file) before it merges the vertices, which it compares to a thousandth of a millimetre.
    pub fn scaled(scale: f32) -> MeshBuilder {
        MeshBuilder { scale, mesh: Mesh3d::default(), index: HashMap::new() }
    }

    fn vertex(&mut self, v: [f32; 3]) -> u32 {
        let v = v.map(|c| c * self.scale);
        let key = ((v[0] * 1000.0).round() as i64, (v[1] * 1000.0).round() as i64, (v[2] * 1000.0).round() as i64);
        if let Some(&i) = self.index.get(&key) {
            return i;
        }
        let i = self.mesh.vertices.len() as u32;
        self.mesh.vertices.push(v);
        self.index.insert(key, i);
        i
    }

    /// Adds a triangle; an error once the mesh has [`MAX_TRIANGLES`] triangles.
    pub fn triangle(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> Result<(), String> {
        if self.mesh.triangles.len() >= MAX_TRIANGLES {
            return Err(format!("model has more than {MAX_TRIANGLES} triangles"));
        }
        let t = [self.vertex(a), self.vertex(b), self.vertex(c)];
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            self.mesh.triangles.push(t);
            if !self.mesh.colors.is_empty() {
                self.mesh.colors.push(UNPAINTED);
            }
        }
        Ok(())
    }

    /// Adds a painted triangle, retaining colour alignment when vertices merge.
    pub fn painted_triangle(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], color: [u8; 3]) -> Result<(), String> {
        let from = self.mesh.triangles.len();
        self.triangle(a, b, c)?;
        if self.mesh.triangles.len() > from {
            self.mesh.paint(from, color);
        }
        Ok(())
    }

    /// The mesh, moved to the origin; an error without triangles.
    pub fn finish(mut self) -> Result<Mesh3d, String> {
        if self.mesh.triangles.is_empty() {
            return Err("no triangles found".into());
        }
        if self.mesh.vertices.iter().flatten().any(|c| !c.is_finite()) {
            return Err("invalid coordinates".into());
        }
        self.mesh.normalize();
        Ok(self.mesh)
    }
}

/// Reads an STL file (ASCII or binary).
pub fn parse_stl(bytes: &[u8]) -> Result<Mesh3d, String> {
    parse_stl_in(bytes, 1.0)
}

/// Reads an STL file whose coordinates are in a unit of `mm` millimetres.
pub fn parse_stl_in(bytes: &[u8], mm: f32) -> Result<Mesh3d, String> {
    let is_ascii = bytes.starts_with(b"solid") && {
        let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]).to_lowercase();
        head.contains("facet") || head.contains("endsolid")
    };
    let mut b = MeshBuilder::scaled(mm);
    if is_ascii {
        let text = String::from_utf8_lossy(bytes);
        let mut verts: Vec<[f32; 3]> = Vec::new();
        for line in text.lines() {
            let mut it = line.split_whitespace();
            match it.next() {
                Some("vertex") => {
                    let c: Vec<f32> = it.filter_map(|x| x.parse().ok()).collect();
                    if c.len() != 3 {
                        return Err(format!("invalid vertex line: {line}"));
                    }
                    verts.push([c[0], c[1], c[2]]);
                }
                Some("endloop") => {
                    // Facets are usually triangles; larger loops are fanned.
                    for i in 1..verts.len().saturating_sub(1) {
                        b.triangle(verts[0], verts[i], verts[i + 1])?;
                    }
                    verts.clear();
                }
                _ => {}
            }
        }
    } else {
        if bytes.len() < 84 {
            return Err("file too short for a binary STL".into());
        }
        let n = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
        if bytes.len() < 84 + n * 50 {
            return Err("binary STL is truncated".into());
        }
        let f = |o: usize| f32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
        for t in 0..n {
            let o = 84 + t * 50 + 12; // skip the normal
            let v = |k: usize| [f(o + k * 12), f(o + k * 12 + 4), f(o + k * 12 + 8)];
            b.triangle(v(0), v(1), v(2))?;
        }
    }
    b.finish()
}

/// Reads a Wavefront OBJ file (vertices and faces; polygons are fanned).
pub fn parse_obj(text: &str) -> Result<Mesh3d, String> {
    parse_obj_in(text, 1.0)
}

/// Reads a Wavefront OBJ file whose coordinates are in a unit of `mm` millimetres.
pub fn parse_obj_in(text: &str, mm: f32) -> Result<Mesh3d, String> {
    let mut verts: Vec<[f32; 3]> = Vec::new();
    let mut b = MeshBuilder::scaled(mm);
    for line in text.lines() {
        let mut it = line.split_whitespace();
        match it.next() {
            Some("v") => {
                let c: Vec<f32> = it.take(3).filter_map(|x| x.parse().ok()).collect();
                if c.len() != 3 {
                    return Err(format!("invalid vertex line: {line}"));
                }
                verts.push([c[0], c[1], c[2]]);
            }
            Some("f") => {
                let idx: Result<Vec<usize>, String> = it
                    .map(|tok| {
                        let i: i64 = tok.split('/').next().unwrap_or("").parse().map_err(|_| format!("invalid face: {line}"))?;
                        let i = if i < 0 { verts.len() as i64 + i } else { i - 1 };
                        if i < 0 || i as usize >= verts.len() {
                            return Err(format!("face index out of range: {line}"));
                        }
                        Ok(i as usize)
                    })
                    .collect();
                let idx = idx?;
                for i in 1..idx.len().saturating_sub(1) {
                    b.triangle(verts[idx[0]], verts[idx[i]], verts[idx[i + 1]])?;
                }
            }
            _ => {}
        }
    }
    b.finish()
}

/// Reads a 3D model by file name extension (`.stl`, `.obj` or `.ifc`).
pub fn parse_mesh(name: &str, bytes: &[u8]) -> Result<Mesh3d, String> {
    let lower = name.to_lowercase();
    if lower.ends_with(".obj") {
        parse_obj(&String::from_utf8_lossy(bytes))
    } else if lower.ends_with(".stl") {
        parse_stl(bytes)
    } else if lower.ends_with(".ifc") {
        crate::ifc::parse_ifc(bytes)
    } else {
        Err("unsupported 3D format (use STL, OBJ or IFC)".into())
    }
}

// ---------------------------------------------------------------------- SVG

/// Attributes of an SVG element.
fn attributes(tag: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let chars: Vec<char> = tag.chars().collect();
    let mut i = 0;
    // Skip the element name
    while i < chars.len() && !chars[i].is_whitespace() {
        i += 1;
    }
    while i < chars.len() {
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '/') {
            i += 1;
        }
        let start = i;
        while i < chars.len() && chars[i] != '=' && !chars[i].is_whitespace() {
            i += 1;
        }
        let name: String = chars[start..i].iter().collect();
        while i < chars.len() && (chars[i].is_whitespace() || chars[i] == '=') {
            i += 1;
        }
        if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
            let q = chars[i];
            i += 1;
            let vs = i;
            while i < chars.len() && chars[i] != q {
                i += 1;
            }
            map.insert(name, chars[vs..i].iter().collect());
            i += 1;
        } else if !name.is_empty() {
            map.insert(name, String::new());
        }
    }
    map
}

fn numbers(s: &str) -> Vec<f32> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<f32>| {
        if let Ok(v) = cur.parse() {
            out.push(v);
        }
        cur.clear();
    };
    for c in s.chars() {
        match c {
            '0'..='9' | '.' | 'e' | 'E' => {
                // A second '.' starts a new number ("1.5.5" = 1.5 .5)
                if c == '.' && cur.contains('.') && !cur.contains(['e', 'E']) {
                    flush(&mut cur, &mut out);
                }
                cur.push(c);
            }
            '-' | '+' if !(cur.ends_with('e') || cur.ends_with('E')) => {
                flush(&mut cur, &mut out);
                cur.push(c);
            }
            '-' | '+' => cur.push(c),
            _ => flush(&mut cur, &mut out),
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// Length in mm ("10mm", "1cm", "2in", "30" = user units).
fn length_mm(s: &str) -> Option<(f32, bool)> {
    let s = s.trim();
    let (num, unit) = s.split_at(s.find(|c: char| c.is_alphabetic() || c == '%').unwrap_or(s.len()));
    let v: f32 = num.trim().parse().ok()?;
    match unit.trim() {
        "mm" => Some((v, true)),
        "cm" => Some((v * 10.0, true)),
        "in" => Some((v * 25.4, true)),
        "pt" => Some((v * 25.4 / 72.0, true)),
        "px" | "" => Some((v, false)),
        _ => None,
    }
}

/// Lines a Bézier curve of a path is drawn with.
const CURVE_STEPS: usize = 8;

/// Path data → polylines (Bézier curves as short lines, arcs as their chord).
fn path_polylines(d: &str) -> Vec<(Vec<[f32; 2]>, bool)> {
    let mut out = Vec::new();
    let mut cur: Vec<[f32; 2]> = Vec::new();
    let (mut x, mut y) = (0.0f32, 0.0f32);
    // The last control point of the curve before, which a smooth curve mirrors.
    let mut control: Option<(char, [f32; 2])> = None;
    let mut start = [0.0f32, 0.0f32];
    // Split into commands with their numbers
    let mut cmds: Vec<(char, Vec<f32>)> = Vec::new();
    let mut buf = String::new();
    let mut cmd: Option<char> = None;
    for c in d.chars() {
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            if let Some(k) = cmd {
                cmds.push((k, numbers(&buf)));
            }
            cmd = Some(c);
            buf.clear();
        } else {
            buf.push(c);
        }
    }
    if let Some(k) = cmd {
        cmds.push((k, numbers(&buf)));
    }
    let finish = |cur: &mut Vec<[f32; 2]>, closed: bool, out: &mut Vec<(Vec<[f32; 2]>, bool)>| {
        if cur.len() >= 2 {
            out.push((std::mem::take(cur), closed));
        } else {
            cur.clear();
        }
    };
    for (k, n) in cmds {
        let rel = k.is_ascii_lowercase();
        let (ox, oy) = if rel { (x, y) } else { (0.0, 0.0) };
        let upper = k.to_ascii_uppercase();
        if !matches!(upper, 'C' | 'S' | 'Q' | 'T') {
            control = None;
        }
        // number of values per segment
        let step = match k.to_ascii_uppercase() {
            'M' | 'L' | 'T' => 2,
            'H' | 'V' => 1,
            'S' | 'Q' => 4,
            'C' => 6,
            'A' => 7,
            _ => 0,
        };
        match k.to_ascii_uppercase() {
            'Z' => {
                x = start[0];
                y = start[1];
                finish(&mut cur, true, &mut out);
            }
            _ if step == 0 => {}
            _ => {
                for (seg, chunk) in n.chunks(step).enumerate() {
                    if chunk.len() < step {
                        break;
                    }
                    let (ox, oy) = if rel { (x, y) } else { (ox, oy) };
                    if matches!(upper, 'C' | 'S' | 'Q' | 'T') {
                        let from = [x, y];
                        let point = |k: usize| [chunk[k] + ox, chunk[k + 1] + oy];
                        let mirrored = |kinds: [char; 2]| control.filter(|(kind, _)| kinds.contains(kind)).map_or(from, |(_, c)| [2.0 * x - c[0], 2.0 * y - c[1]]);
                        let between = |a: [f32; 2], b: [f32; 2]| [a[0] + (b[0] - a[0]) * 2.0 / 3.0, a[1] + (b[1] - a[1]) * 2.0 / 3.0];
                        // The curve as a cubic one: its two control points and its end.
                        let (c1, c2, end) = match upper {
                            'C' => (point(0), point(2), point(4)),
                            'S' => (mirrored(['C', 'S']), point(0), point(2)),
                            _ => {
                                let (q, end) = if upper == 'Q' { (point(0), point(2)) } else { (mirrored(['Q', 'T']), point(0)) };
                                control = Some((upper, q));
                                (between(from, q), between(end, q), end)
                            }
                        };
                        if matches!(upper, 'C' | 'S') {
                            control = Some((upper, c2));
                        }
                        for part in 1..CURVE_STEPS {
                            let t = part as f32 / CURVE_STEPS as f32;
                            let u = 1.0 - t;
                            let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                            cur.push([w0 * from[0] + w1 * c1[0] + w2 * c2[0] + w3 * end[0], w0 * from[1] + w1 * c1[1] + w2 * c2[1] + w3 * end[1]]);
                        }
                        [x, y] = end;
                        cur.push(end);
                        continue;
                    }
                    match upper {
                        'H' => x = chunk[0] + ox,
                        'V' => y = chunk[0] + oy,
                        _ => {
                            x = chunk[step - 2] + ox;
                            y = chunk[step - 1] + oy;
                        }
                    }
                    if k.eq_ignore_ascii_case(&'M') && seg == 0 {
                        finish(&mut cur, false, &mut out);
                        start = [x, y];
                    }
                    cur.push([x, y]);
                }
            }
        }
    }
    finish(&mut cur, false, &mut out);
    out
}

/// An affine map of the plane as SVG writes it: x' = a·x + c·y + e, y' = b·x + d·y + f.
type Affine = [f32; 6];

/// The map `outer` after the map `inner`.
fn compose(outer: &Affine, inner: &Affine) -> Affine {
    let ([a, b, c, d, e, f], [a2, b2, c2, d2, e2, f2]) = (*outer, *inner);
    [a * a2 + c * b2, b * a2 + d * b2, a * c2 + c * d2, b * c2 + d * d2, a * e2 + c * f2 + e, b * e2 + d * f2 + f]
}

fn apply(m: &Affine, p: [f32; 2]) -> [f32; 2] {
    [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
}

/// The map of a `transform` attribute (`translate(10 5) rotate(90)`): the last
/// function is applied first.
fn transform(value: &str) -> Affine {
    let mut m = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    for function in value.split(')') {
        let Some((name, arguments)) = function.split_once('(') else { continue };
        let n = numbers(arguments);
        let or = |k: usize, default: f32| n.get(k).copied().unwrap_or(default);
        let t = match (name.trim_matches(|c: char| c.is_whitespace() || c == ','), n.len()) {
            ("matrix", 6) => [n[0], n[1], n[2], n[3], n[4], n[5]],
            ("translate", 1 | 2) => [1.0, 0.0, 0.0, 1.0, n[0], or(1, 0.0)],
            ("scale", 1 | 2) => [n[0], 0.0, 0.0, or(1, n[0]), 0.0, 0.0],
            ("rotate", 1 | 3) => {
                let ((sin, cos), cx, cy) = (n[0].to_radians().sin_cos(), or(1, 0.0), or(2, 0.0));
                [cos, sin, -sin, cos, cx - cos * cx + sin * cy, cy - sin * cx - cos * cy]
            }
            ("skewX", 1) => [1.0, 0.0, n[0].to_radians().tan(), 1.0, 0.0, 0.0],
            ("skewY", 1) => [1.0, n[0].to_radians().tan(), 0.0, 1.0, 0.0, 0.0],
            _ => continue,
        };
        m = compose(&m, &t);
    }
    m
}

/// A paint of an element (`fill`, `stroke`): from its style, else its attribute.
fn paint(attributes: &HashMap<String, String>, name: &str) -> Option<String> {
    let style = attributes.get("style").map(String::as_str).unwrap_or_default();
    let styled = style.split(';').find_map(|entry| entry.split_once(':').filter(|(key, _)| key.trim() == name).map(|(_, value)| value));
    styled.or_else(|| attributes.get(name).map(String::as_str)).map(|value| value.trim().to_ascii_lowercase())
}

/// Elements whose content is not drawn where it stands.
const NOT_DRAWN: [&str; 6] = ["defs", "clipPath", "mask", "pattern", "marker", "symbol"];

/// Reads the drawing elements of an SVG file (`line`, `rect`, `circle`, `ellipse`,
/// `polyline`, `polygon`, `path`, `text`), placed by their transforms and those of the
/// groups around them. Bézier curves become short lines, arcs their chord. Lengths are
/// millimetres by `width` / `height` and the `viewBox`, otherwise one user unit is one
/// millimetre. The view is the extent of the drawing, not the page it lies on (a
/// drawing exported from a CAD program lies somewhere on a sheet). Elements that are
/// not visible are left out: without a stroke and without a fill, or with a white one.
pub fn parse_svg(text: &str) -> Result<Model2d, String> {
    parse_svg_with(text, |_| true)
}

/// [`parse_svg`], keeping only the fills whose paint (lower case, as written: `#eee`,
/// `black`, `rgb(…)`) `solid` accepts; the other filled shapes become their outlines.
pub fn parse_svg_with(text: &str, solid: impl Fn(&str) -> bool) -> Result<Model2d, String> {
    let svg_start = text.find("<svg").ok_or("not an SVG file")?;
    let svg_end = text[svg_start..].find('>').ok_or("broken <svg> element")? + svg_start;
    let root = attributes(&text[svg_start + 1..svg_end]);
    let view: Vec<f32> = root.get("viewBox").map(|v| numbers(v)).unwrap_or_default();
    let w = root.get("width").and_then(|v| length_mm(v));
    let h = root.get("height").and_then(|v| length_mm(v));
    let (vx, vy, vw, vh) = if view.len() == 4 {
        (view[0], view[1], view[2], view[3])
    } else {
        (0.0, 0.0, w.map(|x| x.0).unwrap_or(0.0), h.map(|x| x.0).unwrap_or(0.0))
    };
    // Physical size if width/height carry units, else user units = mm
    let (mw, mh) = match (w, h) {
        (Some((w, true)), Some((h, true))) => (w, h),
        _ => (vw, vh),
    };
    let (sx, sy) = if vw > 0.0 && vh > 0.0 { (mw / vw, mh / vh) } else { (1.0, 1.0) };
    let num = |a: &HashMap<String, String>, k: &str| a.get(k).and_then(|v| length_mm(v)).map(|x| x.0).unwrap_or(0.0);
    /// What the groups around an element give it: the map to millimetres and the paints.
    struct Group {
        map: Affine,
        fill: Option<String>,
        stroke: Option<String>,
    }
    let mut groups = vec![Group { map: [sx, 0.0, 0.0, sy, -vx * sx, -vy * sy], fill: paint(&root, "fill"), stroke: paint(&root, "stroke") }];

    let mut prims = Vec::new();
    let mut rest = &text[svg_end + 1..];
    while let Some(lt) = rest.find('<') {
        let gt = rest[lt..].find('>').ok_or("unterminated element")? + lt;
        let (tag, after) = (&rest[lt + 1..gt], &rest[gt + 1..]);
        rest = after;
        let name = tag.split_whitespace().next().unwrap_or("").trim_end_matches('/');
        if name == "/g" {
            if groups.len() > 1 {
                groups.pop();
            }
            continue;
        }
        if NOT_DRAWN.contains(&name) && !tag.ends_with('/') {
            rest = after.find(&format!("</{name}")).map_or("", |end| &after[end..]);
            continue;
        }
        let Some(group) = groups.last() else { break };
        let a = attributes(tag);
        let m = a.get("transform").map_or(group.map, |t| compose(&group.map, &transform(t)));
        let fill = paint(&a, "fill").or_else(|| group.fill.clone());
        let stroke = paint(&a, "stroke").or_else(|| group.stroke.clone());
        if name == "g" {
            if !tag.ends_with('/') {
                groups.push(Group { map: m, fill, stroke });
            }
            continue;
        }
        // White is the paper.
        let filled = fill.as_deref().is_some_and(|f| !matches!(f, "none" | "transparent" | "white" | "#fff" | "#ffffff"));
        if stroke.as_deref() == Some("none") && !filled {
            continue;
        }
        let filled = filled && fill.as_deref().is_some_and(&solid);
        let at = |x: f32, y: f32| apply(&m, [x, y]);
        // Lengths along the axes of the element; equal ones at a right angle keep circles round.
        let (scale_x, scale_y) = (m[0].hypot(m[1]), m[2].hypot(m[3]));
        let straight = m[1] == 0.0 && m[2] == 0.0;
        let round = (scale_x - scale_y).abs() <= 1e-4 * scale_x.max(scale_y) && (m[0] * m[2] + m[1] * m[3]).abs() <= 1e-4 * scale_x * scale_y;
        let ellipse = |cx: f32, cy: f32, rx: f32, ry: f32| -> Vec<[f32; 2]> {
            (0..24)
                .map(|i| {
                    let t = i as f32 / 24.0 * std::f32::consts::TAU;
                    at(cx + rx * t.cos(), cy + ry * t.sin())
                })
                .collect()
        };
        match name {
            "line" => prims.push(Prim2d::Line { a: at(num(&a, "x1"), num(&a, "y1")), b: at(num(&a, "x2"), num(&a, "y2")) }),
            "rect" => {
                let (x, y, w, h) = (num(&a, "x"), num(&a, "y"), num(&a, "width"), num(&a, "height"));
                if straight {
                    prims.push(Prim2d::Rect { min: at(x, y), max: at(x + w, y + h), fill: filled });
                } else {
                    prims.push(Prim2d::Polyline { pts: vec![at(x, y), at(x + w, y), at(x + w, y + h), at(x, y + h)], closed: true, fill: filled });
                }
            }
            "circle" if round => prims.push(Prim2d::Circle { c: at(num(&a, "cx"), num(&a, "cy")), r: num(&a, "r") * scale_x, fill: filled }),
            "circle" => prims.push(Prim2d::Polyline { pts: ellipse(num(&a, "cx"), num(&a, "cy"), num(&a, "r"), num(&a, "r")), closed: true, fill: filled }),
            "ellipse" => prims.push(Prim2d::Polyline { pts: ellipse(num(&a, "cx"), num(&a, "cy"), num(&a, "rx"), num(&a, "ry")), closed: true, fill: filled }),
            "polyline" | "polygon" => {
                let n = numbers(a.get("points").map(String::as_str).unwrap_or(""));
                let pts: Vec<[f32; 2]> = n.as_chunks::<2>().0.iter().map(|c| at(c[0], c[1])).collect();
                if pts.len() >= 2 {
                    prims.push(Prim2d::Polyline { pts, closed: name == "polygon", fill: filled && name == "polygon" });
                }
            }
            "path" => {
                for (pts, closed) in path_polylines(a.get("d").map(String::as_str).unwrap_or("")) {
                    let pts = pts.into_iter().map(|p| at(p[0], p[1])).collect();
                    prims.push(Prim2d::Polyline { pts, closed, fill: filled && closed });
                }
            }
            "text" => {
                let end = after.find("</text>").unwrap_or(0);
                let content: String = after[..end].split('<').next().unwrap_or("").trim().to_string();
                let size = a.get("font-size").and_then(|v| length_mm(v)).map(|x| x.0).unwrap_or(3.0) * scale_y;
                if !content.is_empty() {
                    prims.push(Prim2d::Text { pos: at(num(&a, "x"), num(&a, "y")), text: content, size });
                }
            }
            _ => {}
        }
    }
    if prims.is_empty() {
        return Err("no drawing elements found".into());
    }
    let (min, max) = bounds_2d(&prims);
    let (width, height) = (max[0] - min[0], max[1] - min[1]);
    if width > 0.0 && height > 0.0 {
        if min != [0.0, 0.0] {
            let moved = |p: &mut [f32; 2]| *p = [p[0] - min[0], p[1] - min[1]];
            for prim in &mut prims {
                match prim {
                    Prim2d::Line { a, b } | Prim2d::Rect { min: a, max: b, .. } => {
                        moved(a);
                        moved(b);
                    }
                    Prim2d::Circle { c: p, .. } | Prim2d::Text { pos: p, .. } => moved(p),
                    Prim2d::Polyline { pts, .. } => pts.iter_mut().for_each(moved),
                }
            }
        }
        return Ok(Model2d { width, height, prims });
    }
    // A drawing without an extent (a single straight line) keeps its page.
    let (width, height) = if mw > 0.0 && mh > 0.0 { (mw, mh) } else { (max[0].max(0.0), max[1].max(0.0)) };
    Ok(Model2d { width, height, prims })
}

/// The corners of the box around 2D primitives (a text by its position).
fn bounds_2d(prims: &[Prim2d]) -> ([f32; 2], [f32; 2]) {
    let (mut min, mut max) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    let mut ext = |p: [f32; 2]| {
        for k in 0..2 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    };
    for p in prims {
        match p {
            Prim2d::Line { a, b } | Prim2d::Rect { min: a, max: b, .. } => {
                ext(*a);
                ext(*b);
            }
            Prim2d::Circle { c, r, .. } => {
                ext([c[0] - r, c[1] - r]);
                ext([c[0] + r, c[1] + r]);
            }
            Prim2d::Polyline { pts, .. } => pts.iter().for_each(|p| ext(*p)),
            Prim2d::Text { pos, .. } => ext(*pos),
        }
    }
    (min, max)
}

#[cfg(test)]
mod tests;
