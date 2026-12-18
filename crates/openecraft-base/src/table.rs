//! Result table of reports: headers, relative column widths, rows and an optional
//! jump target per row. Shared by the built-in reports and the reports of plugins.
//!
//! Headers are [`Text`]s: borrowed ones are English catalog keys and are translated
//! where the table is shown; owned ones (reports of external plugins) are shown as
//! they are. Forms refer to columns by header; a stored name matches the key or any of
//! its translations, so forms made in one language work in the others.

use crate::params::{text, Text};
use openecraft_i18n::{translate, Lang};
use std::borrow::Cow;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub headers: Vec<Text>,
    /// Relative column widths (one per header).
    pub widths: Vec<f32>,
    pub rows: Vec<Vec<String>>,
    /// Optional jump target (page index, item id) per row.
    pub targets: Vec<Option<(usize, u64)>>,
    /// Columns holding device tags (report pages may show only some of their aspects).
    pub tag_columns: Vec<usize>,
    /// Columns listing device tags (separated by blanks or commas) whose every tag links
    /// to the main function of its device on a report page; the rows then have no link.
    pub device_link_columns: Vec<usize>,
    /// Column a report page may draw as a tree, with the depth of every row below the
    /// row it depends on (`depth`, one per row; empty: no tree).
    pub tree_column: Option<usize>,
    pub depth: Vec<u8>,
    /// Columns the report has only because a form names them (the part data of the bill of
    /// materials): a form that chooses no columns does not show them.
    pub on_demand: Vec<usize>,
    /// The last rows that sum the rows above them (the report's own totals, not data):
    /// a report form leaves them out and adds the total row of its columns instead.
    pub sum_rows: usize,
    /// Columns whose value in those rows is no sum of the rows above (a mean, the greatest
    /// value, a list): a form adds them up only when it names them in its totals.
    pub not_summed: Vec<usize>,
    /// Columns whose values are in the unit that ends the cells of another column
    /// (value column, unit column): prices in the currency of their unit price. Totals
    /// add up the values of each unit apart.
    pub units: Vec<(usize, usize)>,
    /// The one row says why the report has no table now (a definition that does not run, a code step
    /// whose plugin is missing or failed): report blocks keep their pages meanwhile.
    pub failed: bool,
}

impl Table {
    /// A table with equally wide columns.
    pub fn new(headers: impl IntoIterator<Item = impl Into<Text>>) -> Table {
        let headers: Vec<Text> = headers.into_iter().map(Into::into).collect();
        let widths = vec![1.0; headers.len()];
        Table { headers, widths, ..Default::default() }
    }

    /// A table with English header keys and relative widths.
    pub fn with_widths(cols: &[(&'static str, f32)]) -> Table {
        Table { headers: cols.iter().map(|c| Text::Borrowed(c.0)).collect(), widths: cols.iter().map(|c| c.1).collect(), ..Default::default() }
    }

    pub fn push(&mut self, row: Vec<String>, target: Option<(usize, u64)>) {
        self.rows.push(row);
        self.targets.push(target);
        if self.tree_column.is_some() {
            self.depth.push(0);
        }
    }

    /// A row of the tree at `depth` below the row it depends on.
    pub fn push_at(&mut self, row: Vec<String>, target: Option<(usize, u64)>, depth: u8) {
        self.push(row, target);
        if let Some(d) = self.depth.last_mut() {
            *d = depth;
        }
    }

    /// The table without rows, with its tag, device link, tree, on-demand and unit columns (for tables built from it).
    pub fn clone_layout(&self) -> Table {
        Table { tag_columns: self.tag_columns.clone(), device_link_columns: self.device_link_columns.clone(), tree_column: self.tree_column, on_demand: self.on_demand.clone(), units: self.units.clone(), ..Default::default() }
    }

    /// The headers in the current language.
    pub fn header_texts(&self) -> Vec<&str> {
        self.headers.iter().map(text).collect()
    }

    /// Header `i` in the current language.
    pub fn header_text(&self, i: usize) -> &str {
        self.headers.get(i).map(text).unwrap_or("")
    }

    /// The headers as stored in forms (English keys, or the texts of plugin reports).
    pub fn header_keys(&self) -> Vec<&str> {
        self.headers.iter().map(|h| h.as_ref()).collect()
    }

    /// Index of the column a form names (key or any translation).
    pub fn column(&self, name: &str) -> Option<usize> {
        self.headers.iter().position(|h| header_matches(h, name))
    }

    /// The header (translated) and the rows, e.g. for a spreadsheet.
    pub fn sheet_rows(&self) -> Vec<Vec<String>> {
        let mut rows = vec![self.header_texts().into_iter().map(String::from).collect::<Vec<_>>()];
        rows.extend(self.rows.iter().cloned());
        rows
    }

    /// CSV like the built-in reports (`;` separated, headers translated).
    /// CSV for spreadsheets: with a UTF-8 byte order mark, so that Excel shows `mm²`
    /// and umlauts instead of guessing the code page.
    pub fn to_csv_bom(&self) -> String {
        format!("\u{feff}{}", self.to_csv())
    }

    pub fn to_csv(&self) -> String {
        let esc = |s: &str| if s.contains([';', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
        let line = |cells: Vec<&str>| cells.into_iter().map(esc).collect::<Vec<_>>().join(";") + "\n";
        let mut out = line(self.header_texts());
        for r in &self.rows {
            out.push_str(&line(r.iter().map(String::as_str).collect()));
        }
        out
    }
}

/// True if a name stored in a form means this header: the key itself or one of its
/// translations (forms written before the keys were stable hold translated names).
pub fn header_matches(header: &Text, name: &str) -> bool {
    match header {
        Cow::Borrowed(key) => *key == name || Lang::ALL.iter().any(|l| translate(key, *l) == name),
        Cow::Owned(s) => s == name,
    }
}

#[cfg(test)]
mod tests;
