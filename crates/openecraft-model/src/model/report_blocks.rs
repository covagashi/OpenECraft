//! Data of `crate::report_blocks` that the project file holds (see `docs/architecture.md`).

use super::*;

use serde::{Deserialize, Serialize};

/// What a report page shows.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportPart {
    /// Report block that generated the page (output pages: source project and block).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub block: String,
    /// Report scheme; empty: the form of the report.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub scheme: String,
    /// Only the rows of this value of the group column; none: all rows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// First row shown.
    pub first: usize,
    /// Fixed content output from another project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frozen: Option<PageTable>,
    /// Only the groups matching these patterns (`-X*`, several separated by `,`); empty:
    /// all (a page of a report block shows the groups of the block).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub groups: String,
    /// How the page shows the rows.
    #[serde(skip_serializing_if = "ReportView::is_default")]
    pub view: ReportView,
}

/// How a report page shows the rows of its report: the columns it hides, the aspects
/// of the device tags it shows and whether it draws the report's tree.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportView {
    /// Columns not shown (as stored in forms: English keys or plugin texts).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    /// Aspects of the device tags shown; none: the full tags.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_parts: Option<TagParts>,
    /// The report's tree column as a tree (each row indented below the row it depends on).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tree: bool,
    /// Drawn graphically (`Some(true)`) or as a table (`Some(false)`); none: as the form
    /// of the report says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphic: Option<bool>,
    /// The graphic draws the conductors in the colours of IEC 60445 (L1 brown, L2 black,
    /// L3 grey, N blue, PE green and yellow); without, everything black as printed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub colors: bool,
    /// The terminal diagram names every device of the potential of each terminal; without
    /// (the default), only the devices wired directly to it (with cable and core).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub potential: bool,
    /// The graphic leaves out the numbers of the jumpers.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hide_jumper_numbers: bool,
}

impl ReportView {
    pub fn is_default(&self) -> bool {
        *self == ReportView::default()
    }
}

/// The content of one report page, ready to draw.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageTable {
    pub title: String,
    pub headers: Vec<String>,
    /// Relative column widths.
    pub widths: Vec<f32>,
    pub rows: Vec<Vec<String>>,
    /// Page index and item each row leads to, made from `links` or the report.
    #[serde(skip)]
    pub targets: Vec<Option<(usize, u64)>>,
    /// Kept with a frozen table: page id and item (0: the page) each row leads to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Option<[u64; 2]>>,
    /// Rows the row height is fitted to.
    pub per_page: usize,
    /// Text size of the rows (mm); 0: fitted.
    pub text_size: f32,
    /// Rows of the report that follow this page.
    pub more: usize,
    /// The rows continue on the next page of the report block.
    pub continued: bool,
    /// Terminal line-up drawn above the table.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lineup: Vec<LineupBox>,
    /// Project the page was output from.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// Drawn by the graphical form of the report (all columns in the report's order).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub graphic: bool,
    /// Drawn by the user's form (all columns in the report's order).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<super::forms::FormLayout>,
    /// Column names as stored in forms (English), for the placeholders of `layout`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<String>,
    /// Total row below the last row (a cell per column); empty: none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub totals: Vec<String>,
    /// Every second row shaded.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub shade_rows: bool,
    /// Alignment per column; empty: all left.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub align: Vec<crate::symbols::Anchor>,
    /// Column drawn as a tree (like the folders of a file manager), with the depth of
    /// every row below the row it depends on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tree: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub depth: Vec<u8>,
    /// The graphic draws in colours (`ReportView::colors`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub colors: bool,
    /// The graphic writes the numbers of the jumpers (`ReportView::hide_jumper_numbers`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub jumper_numbers: bool,
    /// The column of the device a row jumps to: only its cell is a link (in the colour
    /// of cross references); none: the whole row.
    #[serde(skip)]
    pub link_column: Option<usize>,
    /// The page of the first schematic symbol of each device tag, for the devices a
    /// graphic names in its texts (the targets of a terminal diagram).
    #[serde(skip)]
    pub tag_pages: std::collections::BTreeMap<String, usize>,
    /// Columns whose device tags link to the main function of their device
    /// (`Table::device_link_columns`); the rows then have no link of their own.
    #[serde(skip)]
    pub device_links: Vec<usize>,
    /// Page and position of the main function of each device tag of `device_links`.
    #[serde(skip)]
    pub mains: std::collections::BTreeMap<String, (usize, P)>,
}

/// One element of the terminal line-up drawing.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LineupBox {
    pub label: String,
    pub width: f32,
    pub jumper: u32,
    /// End bracket or end plate.
    pub accessory: bool,
    pub spare: bool,
}

/// A set of report pages generated together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReportBlock {
    pub name: String,
    pub kind: ReportId,
    /// Report scheme; empty: the form of the report.
    pub scheme: String,
    /// New pages for every value of the group column (strip, plug, cable, device …).
    pub per_group: bool,
    /// Groups to generate (`-X*`, several separated by `,`); empty: all.
    pub groups: String,
    /// Structure of the generated pages: full identifiers, so each has a row (`structure_refs`).
    #[serde(with = "super::structure_refs::function")]
    pub function: String,
    #[serde(with = "super::structure_refs::location")]
    pub location: String,
    /// Section of the generated pages (`crate::sections`); 0 (or a section that is gone):
    /// the section of the block's first page.
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub section: u64,
    /// How its pages show the rows.
    #[serde(skip_serializing_if = "ReportView::is_default")]
    pub view: ReportView,
    /// Generated again after every change, so that its pages always hold every row
    /// (pages added or removed as the rows grow or shrink).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto: bool,
}

impl Default for ReportBlock {
    fn default() -> Self {
        ReportBlock {
            name: String::new(),
            kind: ReportKind::TerminalDiagram.into(),
            scheme: String::new(),
            per_group: true,
            groups: String::new(),
            function: String::new(),
            location: String::new(),
            section: 0,
            view: Default::default(),
            auto: false,
        }
    }
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}
