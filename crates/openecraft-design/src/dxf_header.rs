//! The header and the tables of a DXF file: line types, the text style and the layers.

use std::collections::HashMap;
use std::fmt::Write;

/// Text style of all texts and its font.
pub const TEXT_STYLE: &str = "OEC";
const FONT: &str = "arial.ttf";
/// Layer of the attributes not to be seen, switched off: not every program heeds their own
/// mark.
pub const HIDDEN_LAYER: &str = "OEC_DATA";

/// DXF header with line types, the text style and the given layers (name, AutoCAD
/// colour index).
pub fn header(out: &mut String, layers: &[(String, u8)]) {
    header_with(out, layers, &HashMap::new());
}

/// [`header`] where `attrs` give the line type and further group codes of layers.
pub fn header_with(out: &mut String, layers: &[(String, u8)], attrs: &HashMap<String, String>) {
    out.push_str("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n");
    out.push_str("0\nSECTION\n2\nTABLES\n");
    out.push_str("0\nTABLE\n2\nLTYPE\n70\n3\n");
    out.push_str("0\nLTYPE\n2\nCONTINUOUS\n70\n0\n3\nSolid line\n72\n65\n73\n0\n40\n0.0\n");
    out.push_str("0\nLTYPE\n2\nDASHED\n70\n0\n3\nDashed\n72\n65\n73\n2\n40\n2.5\n49\n1.5\n49\n-1.0\n");
    out.push_str("0\nLTYPE\n2\nDASHDOT\n70\n0\n3\nDash dot\n72\n65\n73\n4\n40\n8.8\n49\n6.0\n49\n-1.2\n49\n0.4\n49\n-1.2\n");
    out.push_str("0\nENDTAB\n");
    out.push_str("0\nTABLE\n2\nSTYLE\n70\n3\n");
    out.push_str("0\nSTYLE\n2\nSTANDARD\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n2.5\n3\ntxt\n4\n\n");
    out.push_str("0\nSTYLE\n2\nMONO\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n2.5\n3\ncour.ttf\n4\n\n");
    let _ = write!(out, "0\nSTYLE\n2\n{TEXT_STYLE}\n70\n0\n40\n0.0\n41\n1.0\n50\n0.0\n71\n0\n42\n2.5\n3\n{FONT}\n4\n\n0\nENDTAB\n");
    let _ = write!(out, "0\nTABLE\n2\nLAYER\n70\n{}\n", layers.len());
    for (name, color) in layers {
        let line = attrs.get(name).map_or("6\nCONTINUOUS\n", |a| a.as_str());
        // A negative colour switches the layer off.
        let off = if name == HIDDEN_LAYER { "-" } else { "" };
        let _ = write!(out, "0\nLAYER\n2\n{name}\n70\n0\n62\n{off}{color}\n{line}");
    }
    out.push_str("0\nENDTAB\n0\nENDSEC\n");
}
