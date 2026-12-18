//! EPLAN PXF window macros. Coordinates in the file are millimetres, Y up.
//! Embedded O5 drawings are definitions; O144/S144x5 objects instantiate them.
use super::{UserPin, UserSymbol};
use crate::geom::{p, P};
use crate::symbols::{Anchor, Prim};
use openecraft_parts::xml::{self, Element};
use openecraft_parts::PartRef;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub mod connections;
pub use connections::Connections;
mod contact;
pub mod definitions;
pub mod placeholder;
pub use placeholder::Placeholder;
pub mod transfer;
pub use transfer::Transfer;

#[derive(Debug, Serialize, Deserialize)]
pub struct Variant {
    pub function_type: u32,
    pub variant_id: u32,
    pub description: String,
    pub symbol: UserSymbol,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub devices: Vec<Device>,
    pub warnings: BTreeSet<String>,
    /// Per-placement diagnostics. The insertion point is not a wire endpoint.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved: Vec<Reference>,
    /// Schematic connection metadata, separate from native wire segments.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub connection_markers: Vec<ConnectionMarker>,
    /// Cable definition lines of a project page; the importer turns them into cables.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cable_lines: Vec<CableLine>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transfers: Vec<Transfer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placeholders: Vec<Placeholder>,
    /// Connection symbols, interruption points, connection definition points and
    /// structure boxes as native objects ([`crate::macros::eplan_window`] places them).
    #[serde(default, skip_serializing_if = "Connections::is_empty")]
    pub connections: Connections,
}

/// The kind of the connection marker that stops automatic connections.
pub const BREAK_POINT: &str = "autoconnect break point";

#[derive(Debug, Serialize, Deserialize)]
pub struct ConnectionMarker {
    pub object: String,
    pub kind: String,
    pub position: P,
    pub properties: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub designations: Vec<String>,
}

/// A cable definition line of a project page: the line that makes the wires it
/// crosses cores of a cable. `cable` is the designation the export gives the cable
/// (`-W1`), empty when it names none.
#[derive(Debug, Serialize, Deserialize)]
pub struct CableLine {
    pub object: String,
    pub a: P,
    pub b: P,
    pub cable: String,
    /// The parts the cable names ([`part_refs`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PartRef>,
    /// Cross-section of its cores (`P20043`) as the export writes it, empty when it names none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cross_section: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Reference {
    pub object: String,
    pub record: String,
    pub master: String,
    pub placement: P,
    pub plug: String,
    pub designations: Vec<String>,
    pub descriptions: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub bus_interface: String,
    pub reason: String,
}

fn plug(el: &Element) -> &str {
    el.child("P11").and_then(|p| p.attribute("P20406")).filter(|p| !p.trim().is_empty()).or_else(|| el.attribute("A194")).unwrap_or("")
}

fn fields(el: &Element, name: &str) -> Vec<String> {
    el.attribute(name).map(|v| v.split(';').map(|s| s.trim().to_owned()).collect()).unwrap_or_default()
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Device {
    pub tag: String,
    pub position: P,
    pub symbol: UserSymbol,
    /// The object ID of the function, for a page of a project export.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub object: String,
    /// The parts the device's functions name ([`part_refs`]), each part once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<PartRef>,
}

impl Variant {
    pub fn definitions(&self) -> impl Iterator<Item = &UserSymbol> {
        std::iter::once(&self.symbol).chain(self.devices.iter().map(|d| &d.symbol))
    }
}

fn device_tag(el: &Element) -> Option<&str> {
    el.child("P11")?.attribute("P20006").filter(|tag| !tag.is_empty())
}

/// The parts a function names: the part numbers `P20100_1`, `P20100_2` … of its `P11`
/// and their counts `P20101_n` (1 when missing), in the order of their numbers.
pub fn part_refs(el: &Element) -> Vec<PartRef> {
    let Some(props) = el.child("P11") else { return Vec::new() };
    let mut refs: Vec<(u32, PartRef)> = props
        .attributes
        .iter()
        .filter_map(|(name, number)| {
            let n = name.strip_prefix("P20100_")?.parse::<u32>().ok()?;
            let number = number.trim();
            if number.is_empty() {
                return None;
            }
            let count = props.attribute(&format!("P20101_{n}")).and_then(|c| c.trim().parse::<u32>().ok()).filter(|c| *c > 0).unwrap_or(1);
            Some((n, PartRef { number: number.to_string(), count, total: false }))
        })
        .collect();
    refs.sort_by_key(|(n, _)| *n);
    refs.into_iter().map(|(_, r)| r).collect()
}

/// The designation of the device a function of a project page belongs to, as a device
/// tag (`-K11`): the letter code and the counter its `P150` (else `P144`) names. Empty
/// when the function has none, the counter is missing (the device is not numbered yet)
/// or the letters are marked as unknown (`?`).
pub fn designation_of(el: &Element) -> String {
    for name in ["P150", "P144"] {
        let Some(d) = el.child(name) else { continue };
        let (letters, counter) = (d.attribute("P20013").unwrap_or_default().trim(), d.attribute("P20014").unwrap_or_default().trim());
        let tag = format!("-{letters}{counter}");
        let plain = |c: char| !c.is_whitespace() && !c.is_control() && !matches!(c, ';' | '|' | ',' | ':' | '?');
        if !letters.is_empty() && !counter.is_empty() && tag.chars().all(plain) {
            return tag;
        }
    }
    String::new()
}

/// A function of the terminal category (`A1381` 100) is a terminal: its designation on
/// its strip is the `P20030` of its `P11`, empty when the export names none.
fn terminal(el: &Element) -> Option<String> {
    el.attribute("A1381").is_some_and(|a| a.trim() == "100").then(|| el.child("P11").and_then(|p| p.attribute("P20030")).unwrap_or("").trim().to_string())
}

fn number(s: &str) -> Option<f32> {
    s.parse::<f32>().ok().filter(|n| n.is_finite() && n.abs() <= 1_000_000.)
}

pub fn xy(s: &str) -> Option<P> {
    let mut v = s.split('/');
    Some(p(number(v.next()?)?, number(v.next()?)?))
}

pub fn display_text(raw: &str) -> String {
    if raw.contains('@')
        && raw
            .split(';')
            .filter(|s| !s.trim().is_empty())
            .all(|s| s.trim().split_once('@').is_some_and(|(code, text)| code.len() == 5 && code.as_bytes()[2] == b'_' && text.trim().is_empty()))
    {
        return String::new();
    }
    // Some PXF exports store the English drawing labels in the language-neutral slot.
    if raw.contains("??_??@") && !raw.contains("en_US@") && !raw.contains("en_GB@") {
        let neutral = raw.replace("??_??@", "en_US@");
        return openecraft_parts::language_text(&neutral);
    }
    openecraft_parts::language_text(raw)
}

/// Justification of a text (`A966` of its format): 1 to 9 are the top, middle and bottom
/// rows of left, centred and right (0 the default). Gives the anchor and how far the
/// reference point is moved down, in text heights, so that the text drawn around its
/// middle has its top, middle or baseline where EPLAN puts it.
fn justification(style: Option<&Element>) -> (Anchor, f32) {
    let Some(n @ 1..=9) = style.and_then(|s| s.attribute("A966")).and_then(|s| s.parse::<u8>().ok()) else {
        return (Anchor::Left, 0.);
    };
    let anchor = [Anchor::Left, Anchor::Center, Anchor::Right][usize::from((n - 1) % 3)];
    (anchor, [0.55, 0.1, -0.35][usize::from((n - 1) / 3)])
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub origin: P,
    pub x: P,
    pub y: P,
}

impl Frame {
    fn at(self, q: P) -> P {
        self.origin + self.x * q.x + self.y * q.y
    }

    fn local(self, el: &Element) -> Option<Self> {
        let Some(t) = el.child("S40x1201") else { return Some(self) };
        let origin = self.at(match t.attribute("A762") {
            Some(value) => xy(value)?,
            None => P::default(),
        });
        let Some(m) = t.child("S39x761") else { return Some(Self { origin, ..self }) };
        let n = |k| number(m.attribute(k)?);
        Some(Self { origin, x: self.x * n("A751")? + self.y * n("A752")?, y: self.x * n("A753")? + self.y * n("A754")? })
    }
}

struct Reader<'a> {
    definitions: BTreeMap<&'a str, &'a Element>,
    libraries: BTreeMap<&'a str, &'a str>,
    layers: BTreeMap<&'a str, &'a Element>,
    mappings: &'a [UserSymbol],
    split_devices: bool,
    /// Project pages: every function is a device of its own, tagged by its designation
    /// when it has one; functions are never merged by tag.
    per_function: bool,
    result: Variant,
    budget: usize,
    logic: transfer::Logic,
    /// The directions each interruption point may connect in (empty: any).
    interruption_directions: Vec<Vec<crate::model::TeeDir>>,
}

impl Reader<'_> {
    fn unresolved(&mut self, el: &Element, f: Frame, reason: &str) {
        let library = el.attribute("A1261").unwrap_or("");
        let library = self.libraries.get(library).copied().unwrap_or(library);
        let master = format!("{library}/{}/{}", el.attribute("A1262").unwrap_or(""), el.attribute("A1263").unwrap_or(""));
        self.result.warnings.insert(format!("library {master}"));
        self.result.unresolved.push(Reference {
            object: el.attribute("A1").unwrap_or("").into(),
            record: el.name.clone(),
            master,
            placement: f.origin,
            plug: plug(el).into(),
            designations: fields(el, "A185"),
            descriptions: fields(el, "A186"),
            bus_interface: el.child("P11").and_then(|p| p.attribute("P20447")).unwrap_or("").into(),
            reason: reason.into(),
        });
    }
    fn styled(&mut self, el: &Element, primitive: Prim) -> Prim {
        let layer = el.attribute("A411").and_then(|key| self.layers.get(key).copied());
        let style =
            |object, default| el.attribute(object).filter(|s| *s != "L" && *s != "-16002").or_else(|| layer.and_then(|l| l.attribute(default)));
        let color = match style("A412", "A1428") {
            Some("1") => Some([255, 0, 0]),
            Some("2") => Some([255, 255, 0]),
            Some("3") => Some([0, 255, 0]),
            Some("4") => Some([0, 255, 255]),
            Some("5") => Some([0, 0, 255]),
            Some("6") => Some([255, 0, 255]),
            Some("7") => Some([255, 255, 255]),
            Some("252") => Some([64, 64, 64]),
            Some("253") => Some([128, 128, 128]),
            Some(code) if code != "0" && code != "-1" => {
                self.result.warnings.insert(format!("palette {code}"));
                None
            }
            _ => None,
        };
        let width = style("A414", "A1429").and_then(number).filter(|w| *w > 0.);
        let dashed = style("A413", "A1427").and_then(|s| s.parse::<i32>().ok()).is_some_and(|n| n > 0);
        if color.is_none() && width.is_none() && !dashed {
            return primitive;
        }
        let width = width.unwrap_or(0.25);
        match primitive {
            Prim::Line { a, b, .. } => Prim::Path { pts: vec![a, b], closed: false, fill: false, width, color, dashed },
            Prim::Poly { pts, closed, fill } => Prim::Path { pts, closed, fill, width, color, dashed },
            Prim::Text { pos, text, size, anchor, angle, .. } => Prim::Text { pos, text, size, anchor, angle, color },
            other => other,
        }
    }

    fn graphic(el: &Element, f: Frame) -> Option<Prim> {
        let q = |k| xy(el.attribute(k)?);
        // PXF omits zero-valued positions, including the first or last point of a line.
        let local_point = |key| match el.attribute(key) {
            Some(s) => xy(s),
            None => Some(P::default()),
        };
        match el.name.as_str() {
            "S31x5" | "O31" if el.attribute("A531").is_some() || el.attribute("A532").is_some() => {
                Some(Prim::Line { a: f.at(local_point("A531")?), b: f.at(local_point("A532")?), dashed: false })
            }
            "S89x5" | "O89" => {
                let a = local_point("A1651")?;
                let b = local_point("A1652")?;
                Some(Prim::Poly { pts: [a, p(b.x, a.y), b, p(a.x, b.y)].map(|q| f.at(q)).to_vec(), closed: true, fill: false })
            }
            "S34x5" | "O34" => {
                let pts = el
                    .attribute("A621")?
                    .trim_end_matches(';')
                    .split(';')
                    .map(|s| Some(f.at(if s.is_empty() { P::default() } else { xy(s)? })))
                    .collect::<Option<Vec<_>>>()?;
                // A623 = 0: an open polyline (rounded corners, edges of vendor drawings).
                Some(Prim::Poly { pts, closed: el.attribute("A623") != Some("0"), fill: false })
            }
            "S90x5" | "O90" => {
                let a = local_point("A1661")?;
                let b = local_point("A1662")?;
                let center = (a + b) * 0.5;
                let radius = (b - a) * 0.5;
                if radius.x == 0. || radius.y == 0. {
                    return None;
                }
                let pts = (0..64)
                    .map(|i| {
                        let (s, c) = (std::f32::consts::TAU * i as f32 / 64.).sin_cos();
                        f.at(center + p(c * radius.x, s * radius.y))
                    })
                    .collect();
                Some(Prim::Poly { pts, closed: true, fill: false })
            }
            "S30x5" | "O30" | "O83" => {
                let style = el.child("S54x505");
                let size = style.and_then(|s| s.attribute("A961")).and_then(number).filter(|n| *n > 0.).unwrap_or(2.5);
                let angle = style.and_then(|s| s.attribute("A962")).and_then(number).unwrap_or_default();
                let axis = f.x * angle.cos() + f.y * angle.sin();
                let text = display_text(el.attribute("A511")?);
                let (anchor, mut below) = justification(style);
                // The lines below the first are drawn further down (1.25 heights each): a
                // middle or bottom justified text rises by half or all of them.
                if let Some(n @ 4..=9) = style.and_then(|s| s.attribute("A966")).and_then(|s| s.parse::<u8>().ok()) {
                    below -= (text.lines().count().max(1) - 1) as f32 * 1.25 * if n > 6 { 1. } else { 0.5 };
                }
                // Down along the glyphs: a quarter turn from the reading direction.
                let down = p(-axis.y, axis.x) * (below * size / axis.len().max(f32::EPSILON));
                Some(Prim::Text {
                    pos: f.at(local_point("A501")?) + down,
                    text,
                    size,
                    anchor,
                    color: None,
                    angle: Some((-axis.y).atan2(axis.x).to_degrees()),
                })
            }
            "S32x5" | "O32" => {
                // Elliptic arc: the major semi-axis, the ratio of the minor one to it and
                // the start and end angles seen from the centre, from the major axis.
                let center = local_point("A555")?;
                let radius = q("A556")?;
                let ratio = number(el.attribute("A557").unwrap_or("1"))?;
                let minor = p(-radius.y, radius.x) * ratio;
                let polar = |key| -> Option<f32> { number(el.attribute(key).unwrap_or("0")) };
                let (from, to) = (polar("A553")?, polar("A554")?);
                // The parameter of the point the angle points to.
                let parameter = |angle: f32| angle.sin().atan2(ratio * angle.cos());
                let start = parameter(from);
                let mut sweep = (parameter(to) - start).rem_euclid(std::f32::consts::TAU);
                if (to - from).rem_euclid(std::f32::consts::TAU) < 0.00001 {
                    sweep = std::f32::consts::TAU;
                }
                let steps = (sweep * 16.).ceil() as usize;
                let pts = (0..=steps)
                    .map(|i| {
                        let (s, c) = (start + sweep * i as f32 / steps as f32).sin_cos();
                        f.at(center + radius * c + minor * s)
                    })
                    .collect();
                Some(Prim::Poly { pts, closed: false, fill: false })
            }
            _ => None,
        }
    }

    fn function(&mut self, el: &Element, f: Frame) {
        let lib = el.attribute("A1261").unwrap_or("");
        let lib = self.libraries.get(lib).copied().unwrap_or(lib);
        let id = el.attribute("A1262").unwrap_or("");
        let variant = el.attribute("A1263").unwrap_or("");
        let pin = el.attribute("A185").unwrap_or("");
        let mapping_key = format!("user:eplan-lib:{lib}:{id}:{variant}");
        if let Some(mapping) = self.mappings.iter().find(|s| s.key == mapping_key) {
            self.mapped_symbol(mapping, el, f);
            return;
        }
        if lib == "SPECIAL" && id == "5" && el.child("S90x5").is_some() {
            // EPLAN locates the shield connection at the insertion point. Keep its
            // cable identity separate from the enclosing device's terminals.
            self.marker(el, f, "shield connection point");
            return;
        }
        if lib == "SPECIAL" && id == "4" && el.child("S31x5").is_some() {
            // A cable definition line of a project page becomes a cable of its own;
            // in a window macro it stays a connection marker.
            if self.per_function {
                self.cable_line(el, f);
            } else {
                self.marker(el, f, "cable definition line");
            }
            return;
        }
        if lib == "SPECIAL" && (id != "40" || self.result.function_type == 4) && contact::decode(el, f, id, variant, &mut self.result.symbol) {
            return;
        }
        // These variable boxes and the 2D part placement embed their own frame.
        if lib == "SPECIAL" && matches!(id, "0" | "1" | "12") && pin.is_empty() && el.child("S89x5").is_some() {
            return;
        }
        let reason = match (lib, id) {
            ("SPECIAL", "33" | "36" | "38" | "21" | "27") => "hidden contact; master pin anchor unavailable",
            ("SPECIAL", "22" | "23") => "two-sided contact; pin assignment unavailable",
            ("SPECIAL", "236" | "237" | "238") => "network port; master pin layout unavailable",
            _ => "function master or pin layout unavailable",
        };
        self.unresolved(el, f, reason);
    }

    /// Whether an `O17` is a cable definition line: a SPECIAL/4 function with a line.
    fn is_cable_line(&self, el: &Element) -> bool {
        let lib = el.attribute("A1261").unwrap_or("");
        let lib = self.libraries.get(lib).copied().unwrap_or(lib);
        lib == "SPECIAL" && el.attribute("A1262").unwrap_or("") == "4" && el.child("S31x5").is_some()
    }

    /// A cable definition line of a project page: its `S31x5` line in page
    /// coordinates (PXF omits zero-valued positions, so a missing attribute is the
    /// origin). A line without a length stays a connection marker.
    fn cable_line(&mut self, el: &Element, f: Frame) {
        let point = |key: &str| match el.child("S31x5").and_then(|s| s.attribute(key)) {
            Some(s) => xy(s),
            None => Some(P::default()),
        };
        let (a, b) = (point("A531"), point("A532"));
        let (Some(a), Some(b)) = (a, b) else {
            self.marker(el, f, "cable definition line");
            return;
        };
        let (a, b) = (f.at(a), f.at(b));
        if a.same(b) {
            self.marker(el, f, "cable definition line");
            return;
        }
        let cross_section = el.child("P11").and_then(|p| p.attribute("P20043")).unwrap_or("").trim().to_string();
        self.result.cable_lines.push(CableLine { object: el.attribute("A1").unwrap_or("").into(), a, b, cable: designation_of(el), parts: part_refs(el), cross_section });
    }

    fn marker(&mut self, el: &Element, f: Frame, kind: &str) {
        self.result.connection_markers.push(ConnectionMarker {
            object: el.attribute("A1").unwrap_or("").into(),
            kind: kind.into(),
            position: f.origin,
            properties: el.child("P11").map(|p| p.attributes.iter().cloned().collect()).unwrap_or_default(),
            designations: fields(el, "A185"),
        });
        self.result.warnings.insert(format!("{kind}: internal connection topology unavailable"));
    }

    fn mapped_symbol(&mut self, symbol: &UserSymbol, el: &Element, f: Frame) {
        // Native definitions use Y down. EMA drawing frames use Y up.
        let pt = |q: P| f.at(p(q.x, -q.y));
        let target = &mut self.result.symbol;
        for g in &symbol.prims {
            let transformed = match g {
                Prim::Image { name, data, corners } => Prim::Image { name: name.clone(), data: data.clone(), corners: corners.map(pt) },
                Prim::PartPicture { source, name, data, corners } => Prim::PartPicture { source: *source, name: name.clone(), data: data.clone(), corners: corners.map(pt) },
                Prim::Line { a, b, dashed } => Prim::Line { a: pt(*a), b: pt(*b), dashed: *dashed },
                Prim::Poly { pts, closed, fill } => Prim::Poly { pts: pts.iter().copied().map(pt).collect(), closed: *closed, fill: *fill },
                Prim::Circle { c, r, fill, color } => Prim::Path {
                    pts: (0..64)
                        .map(|i| {
                            let (s, cos) = (std::f32::consts::TAU * i as f32 / 64.).sin_cos();
                            pt(*c + p(cos, s) * *r)
                        })
                        .collect(),
                    closed: true,
                    fill: *fill,
                    width: 0.25,
                    dashed: false,
                    color: *color,
                },
                Prim::Path { pts, closed, fill, width, color, dashed } => Prim::Path {
                    pts: pts.iter().copied().map(pt).collect(),
                    closed: *closed,
                    fill: *fill,
                    width: *width,
                    color: *color,
                    dashed: *dashed,
                },
                Prim::Text { pos, text, size, anchor, angle, color } => {
                    let (s, c) = angle.unwrap_or_default().to_radians().sin_cos();
                    let axis = f.x * c + f.y * s;
                    Prim::Text {
                        pos: pt(*pos),
                        text: text.clone(),
                        size: *size,
                        anchor: *anchor,
                        angle: Some((-axis.y).atan2(axis.x).to_degrees()),
                        color: *color,
                    }
                }
                Prim::Field { kind, pos, size, anchor, angle } => Prim::Field {
                    kind: *kind, pos: pt(*pos), size: *size, anchor: *anchor,
                    angle: angle.map(|degrees| {
                        let (s, c) = degrees.to_radians().sin_cos();
                        let axis = pt(*pos + p(c, -s)) - pt(*pos);
                        (-axis.y).atan2(axis.x).to_degrees()
                    }),
                },
                Prim::PropertyBlock(block) => {
                    let mut transformed = block.clone();
                    transformed.pos = pt(block.pos);
                    transformed.step = pt(block.pos + block.step) - transformed.pos;
                    let (sin, cos) = block.angle.to_radians().sin_cos();
                    let axis = pt(block.pos + p(cos, -sin)) - transformed.pos;
                    transformed.angle = (-axis.y).atan2(axis.x).to_degrees();
                    Prim::PropertyBlock(transformed)
                }
            };
            target.prims.push(transformed);
        }
        let labels: Vec<_> = el.attribute("A185").map(|s| s.split(';').collect()).unwrap_or_else(|| vec![""; symbol.pins.len()]);
        if symbol.pins.is_empty()
            && (labels.iter().any(|s| !s.trim().is_empty()) || el.child("S61x183").is_some_and(|r| r.child("S16x1062").is_some()))
        {
            self.unresolved(el, f, "mapping has artwork but no pin anchors");
            return;
        }
        // A single-line placement names every pole on the drawn points: designation i
        // goes to point i % k (1 top, 2 bottom, 3 top, ...). Stacked in any other
        // drawing (multi-line, contact image, ...) they would short the poles or hide a
        // wrong mapping.
        let k = symbol.pins.len();
        let poles = labels.len() / k.max(1);
        if k > 0 && (labels.len() != k * poles || (poles > 1 && self.result.function_type != 2)) {
            self.result.warnings.insert(format!("pin count {}", symbol.key));
            self.unresolved(el, f, "supplied mapping has a different pin count");
            return;
        }
        let base = target.pins.len();
        let plug = plug(el);
        for (i, label) in labels.into_iter().enumerate().take(k * poles) {
            let pin = &symbol.pins[i % k];
            let name = if label.is_empty() { pin.label.as_str() } else { label };
            let label = if plug.is_empty() { name.to_string() } else { format!("{plug}.{name}") };
            target.pins.push(UserPin { pos: pt(pin.pos), label, internal: false });
        }
        for pole in 0..poles {
            for &(a, b) in &symbol.bridges {
                if a < k && b < k {
                    target.bridges.push((base + pole * k + a, base + pole * k + b));
                }
            }
        }
    }

    fn walk(&mut self, el: &Element, frame: Frame, depth: usize) -> Result<(), String> {
        if self.split_devices && el.name == "O17" {
            let tag = if self.per_function {
                // A cable definition line of a page is a cable of that page, not a device
                // of its own; in a window macro it stays the device it is drawn as.
                if self.is_cable_line(el) {
                    return self.object(el, frame, depth);
                }
                Some(designation_of(el))
            } else {
                device_tag(el).map(str::to_string)
            };
            if let Some(tag) = tag {
                let index = if self.per_function { None } else { self.result.devices.iter().position(|m| m.tag == tag) };
                let mut member = match index {
                    Some(i) => self.result.devices.remove(i),
                    None => {
                        let n = self.result.devices.len();
                        let symbol = UserSymbol {
                            key: format!("{}:device:{}", self.result.symbol.key, if self.per_function { n.to_string() } else { tag.clone() }),
                            name: if tag.is_empty() { format!("{} {}", self.result.symbol.name, n + 1) } else { tag.clone() },
                            library: "EPLAN".into(),
                            ..Default::default()
                        };
                        let object = if self.per_function { el.attribute("A1").unwrap_or_default().to_string() } else { String::new() };
                        Device { tag, position: frame.local(el).unwrap_or(frame).origin, symbol, object, parts: Vec::new() }
                    }
                };
                for part in part_refs(el) {
                    if !member.parts.iter().any(|p| p.number == part.number) {
                        member.parts.push(part);
                    }
                }
                std::mem::swap(&mut self.result.symbol, &mut member.symbol);
                let result = self.object(el, frame, depth);
                std::mem::swap(&mut self.result.symbol, &mut member.symbol);
                if index.is_some() {
                    // A symbol of several functions (a window macro draws the functions of a
                    // tag as one) is no single terminal.
                    if member.symbol.func == crate::symbols::Func::Terminal {
                        member.symbol.func = UserSymbol::default().func;
                        member.symbol.default_label.clear();
                    }
                } else if let Some(label) = terminal(el) {
                    member.symbol.func = crate::symbols::Func::Terminal;
                    member.symbol.default_label = label;
                }
                self.result.devices.push(member);
                return result;
            }
        }
        self.object(el, frame, depth)
    }

    fn object(&mut self, el: &Element, frame: Frame, depth: usize) -> Result<(), String> {
        if depth > 128 || self.budget == 0 {
            return Err("EMA drawing expansion limit exceeded".into());
        }
        self.budget -= 1;
        let Some(f) = frame.local(el) else {
            self.result.warnings.insert(format!("invalid transform {}", el.name));
            return Ok(());
        };
        let initial_pins = self.result.symbol.pins.len();
        match el.name.as_str() {
            "O5" | "ESymLib" | "O76" | "O6" | "O14" => return Ok(()),
            "O144" | "S144x5" => {
                let id = el.attribute("R9").unwrap_or("");
                if let Some(&def) = self.definitions.get(id) {
                    for g in &def.children {
                        self.walk(g, f, depth + 1)?;
                    }
                } else {
                    self.result.warnings.insert(format!("drawing {id}"));
                }
                return Ok(());
            }
            "O17" => {
                self.function(el, f);
                let static_contact = el.attribute("A1261").and_then(|id| self.libraries.get(id)).copied() == Some("SPECIAL")
                    && matches!(el.attribute("A1262"), Some("13" | "17" | "20" | "22" | "34" | "35" | "37" | "40"));
                self.logic.collect(el, &self.result.symbol, initial_pins, static_contact);
            }
            "O42" | "O59" | "O93" | "O33" | "O70" | "O106" => {
                let lib = el.attribute("A1261").and_then(|id| self.libraries.get(id).copied());
                match (el.name.as_str(), lib, el.attribute("A1262")) {
                    ("O42", Some("SPECIAL"), Some("255")) => self.marker(el, f, BREAK_POINT),
                    ("O59", Some("SPECIAL"), Some("311")) => self.marker(el, f, "connection definition point"),
                    ("O59", Some("SPECIAL"), Some("308")) => {
                        self.marker(el, f, "connection definition point");
                        if el.attribute("R9").is_none() && el.child("S31x5").is_none() {
                            self.unresolved(el, f, "visible connection-definition glyph unavailable");
                        }
                    }
                    ("O93", Some("SPECIAL"), Some("18")) => {
                        self.marker(el, f, "potential connection point");
                        self.unresolved(el, f, "potential master anchor unavailable");
                    }
                    ("O106", Some("SPECIAL"), Some("323")) => {
                        self.result.placeholders.push(placeholder::read(el));
                        self.result.warnings.insert("placeholder alternatives retained; placement uses the saved state".into());
                    }
                    (_, Some("SPECIAL"), Some(id)) if connections::native(id) => {
                        if self.connection(el, f, id) {
                            return Ok(());
                        }
                        self.unresolved(el, f, "connection symbol; its directions need the SPECIAL definition");
                    }
                    _ => self.unresolved(el, f, "connection or control placement; master semantics unavailable"),
                }
                // Some placements also instantiate a device-specific embedded drawing.
                if let Some(id) = el.attribute("R9") {
                    if let Some(&def) = self.definitions.get(id) {
                        for g in &def.children {
                            self.walk(g, f, depth + 1)?;
                        }
                    } else {
                        self.result.warnings.insert(format!("drawing {id}"));
                    }
                }
            }
            "O37" => {
                // The macro box and its property fields are design-time objects.
                for child in el.children.iter().filter(|c| c.name.starts_with('O')) {
                    self.walk(child, frame, depth + 1)?;
                }
                return Ok(());
            }
            "O88" if el.attribute("A1261").and_then(|id| self.libraries.get(id)).copied() == Some("SPECIAL") && el.attribute("A1262") == Some("2") => {
                if !self.connection(el, f, "2") {
                    self.unresolved(el, f, "invalid structure box");
                }
                return Ok(());
            }
            "O26" | "O4" | "MacroVariant" => (),
            tag if tag.starts_with('P') || tag == "S40x1201" || tag == "S61x183" => return Ok(()),
            _ => {
                if let Some(g) = Self::graphic(el, f) {
                    if el.attribute("A406") == Some("1") {
                        return Ok(());
                    }
                    let g = self.styled(el, g);
                    self.result.symbol.prims.push(g);
                } else {
                    self.result.warnings.insert(el.name.clone());
                    if el.attribute("A1261").is_some() && el.attribute("A1262").is_some() {
                        self.unresolved(el, f, "unsupported placement record");
                    }
                }
                return Ok(());
            }
        }
        for c in &el.children {
            if c.name == "S53x5" {
                self.property(el, c, f, el.name == "O17" && self.result.symbol.pins.len() > initial_pins);
            } else {
                self.walk(c, f, depth + 1)?;
            }
        }
        Ok(())
    }

    fn property(&mut self, owner: &Element, field: &Element, f: Frame, native_pins: bool) {
        if field.attribute("A406") == Some("1") {
            return;
        }
        let id = field.attribute("A771").unwrap_or("");
        let sub = field.attribute("A772").unwrap_or("0");
        let key = if sub == "0" { format!("P{id}") } else { format!("P{id}_{sub}") };
        let pos = field.attribute("A501").and_then(xy);
        let size = field.child("S54x505").and_then(|s| s.attribute("A961")).and_then(number).filter(|v| *v > 0.).unwrap_or(2.);
        // Native pin labels follow the instance and stay editable after placement.
        if id == "20038" && native_pins && self.result.symbol.show_pin_labels {
            return;
        }
        let stored = owner.child("P11").and_then(|p| p.attribute(&key));
        if id == "20400" && native_pins && self.result.symbol.plc_channel.is_some() {
            if self.result.symbol.plc_channel.as_ref().and_then(|c| c.signal_terminal()).is_some_and(|pin| pin != terminal_name(owner)) {
                return;
            }
            if let Some(pos) = pos {
                self.result.symbol.prims.push(Prim::Field { kind: crate::symbols::FieldKind::Label, pos: f.at(pos), size, anchor: Anchor::Left, angle: None });
            }
            return;
        }
        let source = if stored.is_none() && sub == "0" {
            match id {
                "20038" => owner.attribute("A185"),
                "20039" => owner.attribute("A186"),
                "20406" => Some(plug(owner)),
                _ => None,
            }
        } else {
            None
        };
        if let (Some(pos), Some(value)) = (pos, stored.or(source)) {
            let text = display_text(value);
            let text = if stored.is_none() && matches!(id, "20038" | "20039") { text.split(';').collect::<Vec<_>>().join("\n") } else { text };
            if !text.trim().is_empty() {
                let (anchor, below) = justification(field.child("S54x505"));
                let pos = f.at(pos) + p(0., below * size);
                let g = self.styled(field, Prim::Text { pos, text, size, anchor, angle: None, color: None });
                self.result.symbol.prims.push(g);
            }
        } else if id == "20010" && owner.attribute("A1262") == Some("1") && pos.is_some() {
            self.result.symbol.prims.push(Prim::Field {
                kind: crate::symbols::FieldKind::Tag,
                pos: f.at(pos.unwrap_or_default()),
                size,
                anchor: Anchor::Left,
                angle: None,
            });
            self.result.symbol.show_tag = false;
        } else {
            // The graphic arrangement can reference a neighbouring field or an instance property.
            self.result.warnings.insert(format!("property {id}/{sub}"));
        }
    }
}

pub fn decode(text: &str) -> Result<Vec<Variant>, String> {
    decode_with_library(text, &[])
}

pub fn decode_with_library(text: &str, mappings: &[UserSymbol]) -> Result<Vec<Variant>, String> {
    decode_source(text, None, mappings)
}

/// Catalog references identify same-named macros in different vendor folders.
pub fn decode_source(text: &str, source: Option<&str>, mappings: &[UserSymbol]) -> Result<Vec<Variant>, String> {
    let root = xml::parse(text.trim_start_matches('\u{feff}'))?;
    if root.name != "EplanPxfRoot" || root.attribute("Type") != Some("WindowMacro") {
        return Err("Expected an EPLAN window macro".into());
    }
    let name = root.attribute("Name").filter(|s| !s.is_empty()).ok_or("Missing EMA name")?;
    let identity = source.filter(|s| !s.is_empty()).map(|s| s.replace('\\', "/").to_lowercase()).unwrap_or_else(|| name.to_owned());
    // Some exports name a single value without numbering it. Only assign index
    // zero if the entire multi-line macro has one distinct measurement.
    let mut measurements = BTreeSet::new();
    for view in root.all("MacroVariant").filter(|v| v.attribute("MacroFuncType") == Some("1")) {
        let mut functions = Vec::new();
        view.descendants("O17", &mut functions);
        for el in functions.into_iter().filter(|el| analog_input_direction(el).is_some()) {
            measurements.insert((terminal_name(el), el.attribute("A186"), el.child("P11").and_then(|p| p.attribute("P20407"))));
        }
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for v in root.all("MacroVariant") {
        let n = |k| v.attribute(k).and_then(|s| s.parse::<u32>().ok()).ok_or("Invalid EMA variant identifier");
        let (function_type, variant_id) = (n("MacroFuncType")?, n("VariantId")?);
        if !seen.insert((function_type, variant_id)) {
            return Err("Duplicate EMA variant".into());
        }
        let origin = xy(v.attribute("ReferencePoint").ok_or("Missing EMA reference point")?).ok_or("Invalid EMA reference point")?;
        let source = Source {
            name,
            identity: &identity,
            mappings,
            single_measurement: measurements.len() == 1,
            per_function: false,
            libraries: v.all("ESymLib").filter_map(|e| Some((e.attribute("ID")?, e.attribute("Name")?))).collect(),
            layers: v.all("O76").filter_map(|e| Some((e.attribute("A1426")?, e))).collect(),
        };
        let description = openecraft_parts::language_text(v.attribute("Description").unwrap_or(""));
        out.push(decode_variant(v, &source, Which { function_type, variant_id, origin, description })?);
    }
    if out.is_empty() {
        return Err("No EMA variants".into());
    }
    Ok(out)
}

/// What a drawing is read in: the macro or project it belongs to, the symbol
/// definitions its placements map to, and the tables of its file (symbol libraries
/// by the ID the placements name them with, layers by key).
pub struct Source<'a> {
    pub name: &'a str,
    pub identity: &'a str,
    pub mappings: &'a [UserSymbol],
    pub single_measurement: bool,
    /// A project page: each function is a device of its own.
    pub per_function: bool,
    pub libraries: BTreeMap<&'a str, &'a str>,
    pub layers: BTreeMap<&'a str, &'a Element>,
}

/// Which drawing of its source an element is: the macro's representation and variant,
/// or a page, and the point of the file's coordinates that becomes the origin
/// (Y up in the file, down in the result).
pub struct Which {
    pub function_type: u32,
    pub variant_id: u32,
    pub origin: P,
    pub description: String,
}

/// The drawing under `v` (a macro variant or a page) as a [`Variant`].
pub fn decode_variant(v: &Element, source: &Source, which: Which) -> Result<Variant, String> {
    let Which { function_type, variant_id, origin, description } = which;
    let (identity, mappings) = (source.identity, source.mappings);
    let mut defs = Vec::new();
    v.descendants("O5", &mut defs);
    let func = if function_type == 1 { crate::symbols::Func::Main { mirror: false } } else { crate::symbols::Func::Overview };
    let symbol = UserSymbol {
        key: format!("user:ema:{identity}:{function_type}:{variant_id}"),
        name: format!("{} ({function_type}/{variant_id})", source.name),
        func,
        single_line: function_type == 2,
        library: "EPLAN".into(),
        ..Default::default()
    };
    let mut functions = Vec::new();
    v.descendants("O17", &mut functions);
    let tags: BTreeSet<_> = functions.iter().copied().filter_map(device_tag).collect();
    let libraries = &source.libraries;
    // A device with connection symbols that map becomes a window macro of its own;
    // with none that map it stays a symbol.
    let mut records = Vec::new();
    for name in ["O42", "O59", "O70", "O88"] {
        v.descendants(name, &mut records);
    }
    let native = records.iter().any(|el| {
        el.attribute("A1261").and_then(|id| libraries.get(id)) == Some(&"SPECIAL")
            && el.attribute("A1262").is_some_and(|n| connections::native(n) && connections::resolves(el, n, mappings))
    });
    let mut r = Reader {
        definitions: defs.into_iter().filter_map(|e| Some((e.attribute("A1")?, e))).collect(),
        libraries: libraries.clone(),
        layers: source.layers.clone(),
        mappings,
        split_devices: source.per_function || tags.len() > 1 || (native && !tags.is_empty()),
        per_function: source.per_function,
        result: Variant {
            function_type,
            variant_id,
            description,
            symbol,
            devices: Vec::new(),
            warnings: BTreeSet::new(),
            unresolved: Vec::new(),
            connection_markers: Vec::new(),
            transfers: Vec::new(),
            placeholders: Vec::new(),
            cable_lines: Vec::new(),
            connections: Connections::default(),
        },
        budget: 250_000,
        logic: Default::default(),
        interruption_directions: Vec::new(),
    };
    let mut channel_pins = Vec::new();
    if function_type == 1 && !r.split_devices {
        let contacts: Vec<_> = functions.iter().copied().filter(|el| el.attribute("A185").is_some_and(|s| !s.trim().is_empty())).collect();
        let channel = analog_channel(&contacts, identity, &r.libraries, source.single_measurement).or_else(|| digital_point(&contacts, identity, &r.libraries));
        if channel.is_some() {
            channel_pins = contacts.iter().map(|el| terminal_name(el)).collect();
            r.result.symbol.plc_channel = channel;
        } else if contacts.iter().any(|el| digital_channel(el, identity).is_some()) {
            r.result.warnings.insert("multiple contact functions; PLC channel assignment requires separate points".into());
        }
    }
    if matches!(function_type, 1 | 2 | 4 | 6) {
        r.walk(v, Frame { origin: p(-origin.x, origin.y), x: p(1., 0.), y: p(0., -1.) }, 0)?;
        connections::orient(&mut r.result, &r.interruption_directions);
    } else {
        r.result.warnings.insert(format!("representation {function_type}"));
    }
    if r.result.symbol.plc_channel.is_some() {
        let mapped = r.result.symbol.pins.len() == channel_pins.len()
            && channel_pins.iter().all(|name| r.result.symbol.pins.iter().filter(|pin| &pin.label == name).count() == 1);
        if mapped {
            r.result.symbol.func = crate::symbols::Func::Plc;
        } else {
            r.result.symbol.plc_channel = None;
            r.result.warnings.insert("PLC channel requires an identifiable mapped signal terminal".into());
        }
    }
    r.logic.finish(&mut r.result);
    for device in &mut r.result.devices {
        for prim in &mut device.symbol.prims {
            super::translate(prim, -device.position);
        }
        for pin in &mut device.symbol.pins {
            pin.pos = pin.pos - device.position;
        }
        // A terminal of a multi-line page stays a terminal.
        if !(function_type == 1 && device.symbol.func == crate::symbols::Func::Terminal) {
            device.symbol.func = func;
        }
        device.symbol.single_line = function_type == 2;
        device.symbol.ema_revision = Some(revision(&device.symbol));
    }
    if !r.result.devices.is_empty() && r.result.symbol.pins.is_empty() {
        r.result.symbol.func = crate::symbols::Func::Overview;
        r.result.symbol.show_tag = false;
    }
    r.result.symbol.ema_revision = Some(revision(&r.result.symbol));
    Ok(r.result)
}

/// Stamps a decoded definition changed by its importer with the revision of its new
/// content, so that it still counts as unedited.
pub fn restamp(symbol: &mut UserSymbol) {
    symbol.ema_revision = Some(revision(symbol));
}

fn revision(symbol: &UserSymbol) -> String {
    // FNV-1a over the serialized definition, excluding the revision itself and the place in
    // the library, which is no edit of the symbol.
    let mut definition = symbol.clone();
    definition.ema_revision = None;
    definition.sort_key.clear();
    let bytes = serde_json::to_vec(&definition).expect("serializable symbol definition");
    let hash = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100000001b3));
    format!("v1-{hash:016x}")
}

fn unedited(symbol: &UserSymbol) -> bool {
    symbol.ema_revision.as_deref().is_some_and(|saved| {
        if saved.starts_with("v1-") {
            revision(symbol) == saved
        } else {
            u64::from_str_radix(saved, 16).is_ok_and(|old| {
                old == super::fingerprint(std::slice::from_ref(symbol))
                    || old == super::legacy_revision(symbol, if usize::BITS == 32 { 64 } else { 32 })
            })
        }
    })
}

fn digital_point(contacts: &[&Element], family: &str, libraries: &BTreeMap<&str, &str>) -> Option<crate::symbols::PlcChannel> {
    let mut signals = contacts.iter().copied().filter(|e| {
        e.attribute("A1381") == Some("300")
            && matches!(e.attribute("A1382"), Some("1" | "99"))
            && matches!(e.attribute("A1383"), Some("2" | "3" | "4" | "5"))
    });
    let signal = signals.next()?;
    if signals.next().is_some() || signal.attribute("A1262") != Some("13") || libraries.get(signal.attribute("A1261")?) != Some(&"SPECIAL") {
        return None;
    }
    let mut c = digital_channel(signal, family)?;
    if contacts.len() > 1 {
        for other in contacts.iter().copied().filter(|e| !std::ptr::eq(*e, signal)) {
            if other.attribute("A1381") != Some("300")
                || !matches!(other.attribute("A1382"), Some("2" | "3"))
                || other.child("P11").is_some_and(|p| {
                    p.attribute("P20405").is_some_and(|t| !t.is_empty())
                        || p.attribute("P20407").is_some_and(|s| !s.trim().is_empty() && s.trim() != c.designation)
                })
            {
                return None;
            }
        }
        c.digital_terminal = Some(terminal_name(signal));
    }
    Some(c)
}

fn digital_channel(el: &Element, family: &str) -> Option<crate::symbols::PlcChannel> {
    let props = el.child("P11")?;
    if el.attribute("A1381") != Some("300") || el.attribute("A1382") != Some("1") || props.attribute("P20405")? != "BOOL" {
        return None;
    }
    let input = match el.attribute("A1383")? {
        "2" => true,
        "3" => false,
        _ => return None,
    };
    let designation = props.attribute("P20407")?.trim();
    let index = designation.strip_prefix("Channel ").unwrap_or(designation).parse::<u16>().ok()?.checked_sub(1)?;
    Some(crate::symbols::PlcChannel {
        family: family.into(),
        input,
        index,
        designation: designation.into(),
        address: props.attribute("P20400").unwrap_or("").trim().into(),
        function_text: display_text(props.attribute("P20011").unwrap_or("")),
        analog: None,
        digital_terminal: None,
    })
}

/// Generic bridge and multimeter contacts require an explicit measured variable.
fn analog_input_direction(el: &Element) -> Option<bool> {
    if el.attribute("A1381") != Some("300") {
        return None;
    }
    match (el.attribute("A1382")?, el.attribute("A1383")?) {
        ("1" | "99", "4") => Some(true),
        ("1" | "99", "5") => Some(false),
        ("3", "1") => {
            let props = el.child("P11")?;
            let value = props.attribute("P20407")?.trim();
            let input = matches!(value, "AIBridge Inputs.Value" | "RMB Value (INT32).Value" | "SAI Inputs.Value");
            (input && matches!(props.attribute("P20405"), Some("DINT" | "INT" | "REAL"))).then_some(true)
        }
        _ => None,
    }
}

fn analog_channel(
    contacts: &[&Element],
    family: &str,
    libraries: &BTreeMap<&str, &str>,
    single_measurement: bool,
) -> Option<crate::symbols::PlcChannel> {
    let mut signals = contacts.iter().copied().filter(|el| analog_input_direction(el).is_some());
    let el = signals.next()?;
    if signals.next().is_some() || libraries.get(el.attribute("A1261")?) != Some(&"SPECIAL") || el.attribute("A1262") != Some("13") {
        return None;
    }
    let input = analog_input_direction(el)?;
    let props = el.child("P11")?;
    let data_type = props.attribute("P20405").unwrap_or("");
    if !matches!(data_type, "" | "INT" | "UINT" | "WORD" | "DINT" | "UDINT" | "DWORD" | "LINT" | "ULINT" | "REAL" | "LREAL") {
        return None;
    }
    let source_channel = props.attribute("P20407")?.trim();
    let number = if let Some((_, number)) = source_channel.split_once("Channel ") {
        number.split('.').next()?.trim()
    } else if !input && source_channel == "AO Outputs.Analog output" {
        // Single-output macros designate the signal O1 instead of numbering the group.
        el.attribute("A186")?.trim().strip_prefix('O')?
    } else if let Some((channel, value)) = source_channel.strip_prefix("Ch").and_then(|s| s.split_once(" Sample 0.Ch")) {
        // The sampled value must belong to the same physical channel.
        if value.strip_suffix(" Value")? != channel {
            return None;
        }
        channel
    } else if let Some((channel, field)) = source_channel.strip_prefix("Ch. ").and_then(|s| s.split_once(".Ch. ")) {
        if field.split_whitespace().next()? != channel {
            return None;
        }
        channel
    } else if let Some((group, _)) = source_channel.strip_prefix('I').and_then(|v| v.split_once(" Current")) {
        group
    } else if single_measurement && !source_channel.is_empty() {
        "1"
    } else {
        return None;
    };
    let index = number.parse::<u16>().ok()?.checked_sub(1)?;
    if contacts.iter().filter(|c| !std::ptr::eq(**c, el)).filter_map(|c| c.child("P11")).any(|p| {
        p.attribute("P20407").is_some_and(|name| !name.trim().is_empty() && name.trim() != source_channel)
            || p.attribute("P20405").is_some_and(|t| !t.is_empty())
    }) {
        return None;
    }
    let label = el.attribute("A186")?.trim().trim_matches('+').trim();
    if label.is_empty() {
        return None;
    }
    let terminal = terminal_name(el);
    Some(crate::symbols::PlcChannel {
        family: family.into(),
        input,
        index,
        designation: label.into(),
        address: label.into(),
        function_text: display_text(props.attribute("P20011").unwrap_or("")),
        digital_terminal: None,
        analog: Some(crate::symbols::AnalogSignal { terminal, data_type: data_type.into() }),
    })
}

fn terminal_name(el: &Element) -> String {
    let pin = el.attribute("A185").unwrap_or("").trim();
    if plug(el).is_empty() {
        pin.into()
    } else {
        format!("{}.{pin}", plug(el))
    }
}

fn compatible_function(old: &UserSymbol, new: &UserSymbol) -> bool {
    old.func == new.func || (matches!(old.func, crate::symbols::Func::Main { .. }) && new.plc_channel.is_some())
}

/// Refresh unedited graphics only when every existing electrical endpoint is preserved.
pub fn install(symbols: &mut Vec<UserSymbol>, variants: &[Variant]) -> usize {
    let mut added = 0;
    for symbol in variants.iter().flat_map(Variant::definitions) {
        if symbol.prims.is_empty() && symbol.pins.is_empty() {
            continue;
        }
        if let Some(old) = symbols.iter_mut().find(|s| s.key == symbol.key) {
            if refreshes(old, symbol) {
                old.replace_with(symbol.clone());
            }
            continue;
        }
        symbols.push(symbol.clone());
        added += 1;
    }
    added
}

/// Whether [`install`] would change `symbols`: a definition of the variants is missing, or an unedited one is older and
/// would be refreshed. Reads only.
pub fn install_changes(symbols: &[UserSymbol], variants: &[Variant]) -> bool {
    variants
        .iter()
        .flat_map(Variant::definitions)
        .filter(|symbol| !(symbol.prims.is_empty() && symbol.pins.is_empty()))
        .any(|symbol| symbols.iter().find(|s| s.key == symbol.key).is_none_or(|old| refreshes(old, symbol)))
}

/// Whether [`install`] replaces the definition `old` by `new`: unedited, older, and every electrical endpoint preserved.
fn refreshes(old: &UserSymbol, new: &UserSymbol) -> bool {
    old.ema_revision != new.ema_revision && unedited(old) && old.pins == new.pins && old.bridges == new.bridges && compatible_function(old, new)
}

/// Explicit reimport can add newly understood pins to an unedited definition.
/// Existing instances keep their pin overrides and all wire ends stay at the same coordinates.
pub fn import_project(project: &mut crate::model::Project, variants: &[Variant]) -> usize {
    for new in variants.iter().flat_map(Variant::definitions) {
        let Some(old) = project.symbols.iter_mut().find(|s| s.key == new.key) else { continue };
        if new.ema_revision == old.ema_revision
            || !unedited(old)
            || !compatible_function(old, new)
            || (new.prims.is_empty() && new.pins.is_empty())
        {
            continue;
        }
        let used = project.pages.iter().any(|page| page.symbols.iter().any(|s| super::scale_of(&s.sym).0 == new.key));
        if used {
            let map: Option<Vec<_>> = old
                .pins
                .iter()
                .map(|p| {
                    let mut hits = new.pins.iter().enumerate().filter(|(_, q)| *q == p);
                    let index = hits.next()?.0;
                    hits.next().is_none().then_some(index)
                })
                .collect();
            let Some(map) = map else { continue };
            if map.iter().collect::<BTreeSet<_>>().len() != map.len()
                || old.bridges.iter().any(|&(a, b)| match (map.get(a), map.get(b)) {
                    (Some(a), Some(b)) => !new.bridges.contains(&(*a, *b)) && !new.bridges.contains(&(*b, *a)),
                    _ => true,
                })
            {
                continue;
            }
            for inst in project.pages.iter_mut().flat_map(|p| &mut p.symbols).filter(|i| super::scale_of(&i.sym).0 == new.key) {
                let mut labels: Vec<_> = new.pins.iter().map(|p| p.label.clone()).collect();
                for (&index, label) in map.iter().zip(&inst.pins) {
                    labels[index] = label.clone();
                }
                inst.pins = labels;
            }
        }
        old.replace_with(new.clone());
        if let Some(channel) = &new.plc_channel {
            let tags: BTreeSet<_> = project.pages.iter().flat_map(|p| &p.symbols).filter(|s| super::scale_of(&s.sym).0 == new.key).map(|s| s.tag.clone()).collect();
            for tag in tags {
                let address = channel.address_for(project, &tag);
                for s in project.pages.iter_mut().flat_map(|p| &mut p.symbols).filter(|s| super::scale_of(&s.sym).0 == new.key && s.tag == tag) {
                    if s.label.is_empty() {
                        s.label = address.clone();
                    }
                    if s.function_text.is_empty() {
                        s.function_text = channel.function_text.clone();
                    }
                }
            }
        }
    }
    install(&mut project.symbols, variants)
}

/// Resolve a part representation before placement and carry its definition into the project.
pub fn part_symbol(project: &mut crate::model::Project, part: &openecraft_parts::Part, key: Option<&str>) -> Option<(&'static str, Vec<String>)> {
    part_symbol_for_card(project, part, key, None)
}

pub fn part_symbol_for_card(
    project: &mut crate::model::Project,
    part: &openecraft_parts::Part,
    key: Option<&str>,
    card: Option<&str>,
) -> Option<(&'static str, Vec<String>)> {
    if let Some(found) = project_symbol(project, part, key) {
        return Some(found);
    }
    let selected = pick_variant(project, part, key, card)?;
    // Install the sibling definitions as well, so the PLC navigator can offer the unused channels.
    if let Some(family) = selected["symbol"]["plc_channel"]["family"].as_str() {
        for value in &part.eplan_variants {
            if value["symbol"]["plc_channel"]["family"].as_str() == Some(family) && !installed(project, value) {
                let variant = Variant::deserialize(value.as_ref()).ok()?;
                import_project(project, &[variant]);
            }
        }
    }
    let k = selected["symbol"]["key"].as_str()?;
    if !installed(project, selected) {
        let v = Variant::deserialize(selected).ok()?;
        install(&mut project.symbols, &[v]);
    }
    symbol_of(project, k)
}

/// What [`part_symbol_ready`] finds.
#[derive(Debug, PartialEq)]
pub enum Ready {
    /// A definition has to be put into the project first ([`part_symbol`] does).
    NeedsInstall,
    /// The symbol and the pin labels, or none: the part has no function with a symbol.
    Symbol(Option<(&'static str, Vec<String>)>),
}

/// What [`part_symbol`] gives, when it has nothing to install; otherwise [`Ready::NeedsInstall`]. Reads only.
pub fn part_symbol_ready(project: &crate::model::Project, part: &openecraft_parts::Part, key: Option<&str>) -> Ready {
    if let Some(found) = project_symbol(project, part, key) {
        return Ready::Symbol(Some(found));
    }
    let Some(selected) = pick_variant(project, part, key, None) else { return Ready::Symbol(None) };
    let family = selected["symbol"]["plc_channel"]["family"].as_str();
    let siblings_there = family.is_none_or(|f| part.eplan_variants.iter().filter(|v| v["symbol"]["plc_channel"]["family"].as_str() == Some(f)).all(|v| installed(project, v)));
    if !siblings_there || !installed(project, selected) {
        return Ready::NeedsInstall;
    }
    Ready::Symbol(selected["symbol"]["key"].as_str().and_then(|k| symbol_of(project, k)))
}

fn symbol_of(project: &crate::model::Project, key: &str) -> Option<(&'static str, Vec<String>)> {
    let def = project.symbol(key)?;
    Some((def.key, def.pins.iter().map(|p| p.label.to_owned()).collect()))
}

/// The symbol the project holds for the part's own symbol key.
fn project_symbol(project: &crate::model::Project, part: &openecraft_parts::Part, key: Option<&str>) -> Option<(&'static str, Vec<String>)> {
    if part.symbol.is_empty() {
        return None;
    }
    symbol_of(project, key.unwrap_or(&part.symbol))
}

/// Whether the project has the symbol of the representation in its current revision.
fn installed(project: &crate::model::Project, value: &serde_json::Value) -> bool {
    let sym = &value["symbol"];
    project.symbols.iter().any(|s| Some(s.key.as_str()) == sym["key"].as_str() && s.ema_revision.as_deref() == sym["ema_revision"].as_str())
}

/// The representation the part places: the one of `key`, otherwise the main function; of a PLC family the first channel
/// of the card that is not placed yet.
fn pick_variant<'a>(project: &crate::model::Project, part: &'a openecraft_parts::Part, key: Option<&str>, card: Option<&str>) -> Option<&'a serde_json::Value> {
    let mut candidates = part
        .eplan_variants
        .iter()
        .map(|v| v.as_ref())
        .filter(|v| match key {
            Some(k) => v["symbol"]["key"].as_str() == Some(k),
            None => v["function_type"].as_u64() == Some(1),
        })
        .filter(|v| v["devices"].as_array().is_none_or(Vec::is_empty));
    let first = candidates
        .clone()
        .find(|v| !v["symbol"]["plc_channel"].is_null())
        .or_else(|| candidates.clone().find(|v| v["symbol"]["pins"].as_array().is_some_and(|pins| !pins.is_empty())))
        .or_else(|| candidates.find(|v| v["symbol"]["prims"].as_array().is_some_and(|g| !g.is_empty())))?;
    let Some(family) = first["symbol"]["plc_channel"]["family"].as_str() else { return Some(first) };
    if key.is_some() {
        return Some(first);
    }
    let card = card.or_else(|| project.latest_imported_card(family, Some(&part.number)));
    let mut channels = Vec::new();
    for value in part.eplan_variants.iter().map(|v| v.as_ref()).filter(|v| v["symbol"]["plc_channel"]["family"].as_str() == Some(family)) {
        channels.push((value, crate::symbols::PlcChannel::deserialize(&value["symbol"]["plc_channel"]).ok()?));
    }
    channels.sort_by_key(|(_, c)| c.index);
    channels.iter().find(|(_, c)| card.is_none_or(|tag| !project.channel_placed(tag, family, c.input, c.index))).or_else(|| channels.first()).map(|(v, _)| *v)
}
