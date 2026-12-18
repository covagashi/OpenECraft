//! Data of `crate::graphics` that the project file holds (see `docs/architecture.md`).


use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layer {
    pub name: String,
    pub visible: bool,
    /// Items on a locked layer cannot be selected.
    pub locked: bool,
    /// Items are printed / exported.
    pub print: bool,
    /// Colour of items that have none of their own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// Line type of shapes and dimensions that are not dashed themselves.
    #[serde(skip_serializing_if = "LineType::is_solid")]
    pub line_type: LineType,
    /// An entry of the line-type table ([`LineTypeDef`]) that replaces `line_type`, which
    /// then holds the nearest of the three older versions draw; empty = `line_type`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub line_type_name: String,
    /// Line weight in mm of shapes that have none of their own; 0 = the normal one.
    #[serde(skip_serializing_if = "is_zero")]
    pub weight: f32,
    /// Height in mm of the texts of the layer; 0 = the height of the text; above 0 it replaces the own height of every text.
    #[serde(skip_serializing_if = "is_zero")]
    pub text_size: f32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub text_bold: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub text_italic: bool,
    /// Per cent of the paper showing through (0 = opaque); see `graphics::MAX_TRANSPARENCY`.
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub transparency: u8,
    /// Name of the plot style of the layer (a plot style table comes later).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub plot_style: String,
}

fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineType {
    #[default]
    Solid,
    Dashed,
    DashDot,
}

impl LineType {
    pub const ALL: [LineType; 3] = [LineType::Solid, LineType::Dashed, LineType::DashDot];

    pub fn is_solid(&self) -> bool {
        *self == LineType::Solid
    }

    /// The name of its entry of the built-in line types.
    pub fn name(self) -> &'static str {
        match self {
            LineType::Solid => "solid",
            LineType::Dashed => "dashed",
            LineType::DashDot => "dash_dot",
        }
    }
}

/// How the pattern of a line type lies on an outline of straight segments (curves always
/// run it on along the whole curve).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Projection {
    /// Anew at every corner, so that each segment starts with the pattern.
    #[default]
    Segment,
    /// On along the whole outline, across its corners.
    Continuous,
}

impl Projection {
    pub const ALL: [Projection; 2] = [Projection::Segment, Projection::Continuous];

    pub fn name(self) -> &'static str {
        match self {
            Projection::Segment => "segment",
            Projection::Continuous => "continuous",
        }
    }

    fn is_segment(&self) -> bool {
        *self == Projection::Segment
    }
}

/// An entry of the line-type table of a project: a pattern of strokes and gaps, the
/// length it is drawn at, the colour of its lines and how it lies on an outline.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LineTypeDef {
    pub name: String,
    /// One pattern in mm: above 0 a stroke, below 0 a gap, 0 a dot; without a gap the
    /// line is solid.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pattern: Vec<f32>,
    /// Length in mm one pattern is stretched to; 0 = the sum of `pattern`.
    #[serde(skip_serializing_if = "is_zero")]
    pub length: f32,
    /// AutoCAD colour index (1 to 255) of the lines that have no colour of their own;
    /// 0 = the colour of the layer.
    #[serde(skip_serializing_if = "is_zero_u8")]
    pub color_index: u8,
    #[serde(skip_serializing_if = "Projection::is_segment")]
    pub projection: Projection,
}

/// Layer that new items of each kind land on (empty = the default layer); the editor's
/// active layer, when one is chosen, wins.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DefaultLayers {
    pub shape: String,
    pub text: String,
    pub dimension: String,
    pub image: String,
}

impl DefaultLayers {
    pub fn is_default(&self) -> bool {
        *self == DefaultLayers::default()
    }
}

/// One plot style: what a colour (`.ctb`) or a name (`.stb`) is printed as.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlotStyle {
    pub name: String,
    /// Printed colour; None = the colour of the object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 3]>,
    /// Line weight in mm; None = the weight of the object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<f32>,
    /// Ink in per cent (100 = full colour, less blends toward the paper).
    pub screen: u8,
}

/// A plot style table of a project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlotTable {
    /// Colour-dependent: style `n` is for the AutoCAD colour index `n + 1`; otherwise the
    /// styles are named and layers choose them (`Layer::plot_style`).
    pub color_dependent: bool,
    pub styles: Vec<PlotStyle>,
}
