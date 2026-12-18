//! Decoding of the compressed page content streams, for tests that read what a page draws.

/// The PDF with its page content streams decoded, so that tests can read the drawing
/// operators; the cross reference offsets no longer fit.
pub fn contents(pdf: &str) -> String {
    const HEAD: &str = "obj\n<< /Length ";
    const FILTER: &str = " /Filter [/ASCII85Decode /FlateDecode] >>\nstream\n";
    let mut out = String::with_capacity(pdf.len() * 4);
    let mut rest = pdf;
    while let Some(at) = rest.find(HEAD) {
        let after = &rest[at + HEAD.len()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || !after[digits..].starts_with(FILTER) {
            out.push_str(&rest[..at + HEAD.len()]);
            rest = after;
            continue;
        }
        let len: usize = after[..digits].parse().unwrap();
        let body = &after[digits + FILTER.len()..];
        let ops = String::from_utf8(miniz_oxide::inflate::decompress_to_vec_zlib(&from_ascii85(&body[..len])).unwrap()).unwrap();
        out.push_str(&rest[..at]);
        out.push_str(&format!("obj\n<< /Length {} >>\nstream\n{ops}", ops.len()));
        rest = &body[len..];
    }
    out.push_str(rest);
    out
}

/// Decodes ASCII85 up to its end marker `~>`.
pub fn from_ascii85(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let mut group = Vec::new();
    for c in text[..text.find("~>").unwrap()].bytes() {
        if c == b'z' && group.is_empty() {
            out.extend_from_slice(&[0; 4]);
            continue;
        }
        group.push(c - b'!');
        if group.len() == 5 {
            let v = group.iter().fold(0u32, |v, d| v * 85 + *d as u32);
            out.extend_from_slice(&v.to_be_bytes());
            group.clear();
        }
    }
    if !group.is_empty() {
        let n = group.len();
        group.resize(5, 84);
        let v = group.iter().fold(0u32, |v, d| v * 85 + *d as u32);
        out.extend_from_slice(&v.to_be_bytes()[..n - 1]);
    }
    out
}
