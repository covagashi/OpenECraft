use super::*;
use crate::model::{PageKind, TextItem};
use crate::sample::demo_project;
use crate::storage::{canonical, join, split};

#[test]
fn every_page_field_has_a_side() {
    // The side of every field of `Page` is decided in openecraft-model (model/page_graphics,
    // test `every_page_field_has_a_side`, which does not compile for a field without one):
    // engineering is what any check, report, connection or cross-reference reads (the reader
    // list in docs/architecture/storage.md); graphics is what is only drawn, the fields of
    // `PageGraphics::FIELDS`. Here the drawn ones go into the graphics file and no other.
    let mut drawn = PageGraphics::FIELDS.to_vec();
    drawn.sort();
    // The files of a page with every graphics field hold each field on its side.
    let pg = drawn_page();
    let own: serde_json::Value = serde_json::from_slice(&engineering_file(&pg).unwrap()).unwrap();
    let gfx: serde_json::Value = serde_json::from_slice(&file_of(&pg).unwrap().unwrap()).unwrap();
    let keys = |v: &serde_json::Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
    assert_eq!(keys(&gfx), drawn);
    assert!(keys(&own).iter().all(|key| !drawn.contains(&key.as_str())), "{own}");
    assert!(own.get("texts").is_some());
    // The engineering of two pages that differ only in their drawing is the same.
    let mut plain = pg.clone();
    plain.graphics_mut().assign(Page::default().graphics());
    assert!(!plain.has_graphics());
    let mut other = plain.clone();
    other.description = "Other".into();
    assert!(engineering_eq(&pg, &plain) && !engineering_eq(&pg, &other));
}

/// A page with every kind of drawn content and a text.
fn drawn_page() -> Page {
    let mut pg = Page::new(7, "7", "Drawn", PageKind::Schematic);
    pg.texts.push(TextItem { id: 1, text: "Note".into(), ..Default::default() });
    pg.graphics_mut().shapes_mut().push(Shape { id: 2, ..Default::default() });
    pg.graphics_mut().dimensions_mut().push(Dimension { id: 3, ..Default::default() });
    pg.graphics_mut().images_mut().push(ImageItem { id: 4, ..Default::default() });
    pg.graphics_mut().ref_drawings_mut().push(RefDrawing { id: 5, ..Default::default() });
    *pg.graphics_mut().document_mut() = Some(Document::new("sheet.pdf", b"%PDF-1.4 test"));
    pg
}

#[test]
fn a_page_comes_back_whole_from_both_files() {
    let mut prj = demo_project();
    prj.pages.push(drawn_page());
    let files = split(&prj).unwrap();
    assert!(files.contains_key(&path(7)));
    assert!(join(&files).unwrap().0 == prj);
    // The graphics of one page with the engineering of another.
    let mut other = drawn_page();
    other.description = "Other".into();
    other.graphics_mut().shapes_mut().clear();
    let pg = combined(&other, &drawn_page());
    assert_eq!((pg.description.as_str(), pg.graphics().shapes().len(), pg.texts.len()), ("Other", 1, 1));
}

/// The drawn fields read through `Page::graphics` and written back through `graphics_mut`
/// give the same project file and split files, byte for byte, for the demo and every example
/// (plan 3.27, PR 7: the accessors keep the file forms).
#[test]
fn every_example_writes_the_same_files_through_the_accessors() {
    let projects = std::iter::once(demo_project()).chain(crate::sample::EXAMPLES.iter().map(|e| (e.build)()));
    for prj in projects {
        let mut copy = prj.clone();
        for (pg, from) in copy.pages.iter_mut().zip(&prj.pages) {
            *pg = combined(pg, &Page::default());
            assert!(!pg.has_graphics());
            pg.graphics_mut().assign(from.graphics());
            assert_eq!(from.with_graphics(|g| g.is_empty()), !from.has_graphics());
            assert_eq!(file_of(from).unwrap(), Some(canonical(&Graphics::from(pg.graphics())).unwrap()));
        }
        assert!(copy.to_json() == prj.to_json(), "{}", prj.info.name);
        assert!(split(&copy).unwrap() == split(&prj).unwrap(), "{}", prj.info.name);
    }
}

/// A save never keeps the graphics of a page loaded (plan 3.27, section 6, PR 9): the save of
/// the split files takes them through `file_of` and `same_drawing`, which leave the graphics of
/// the folder saved to on disk and read any other for the call only.
#[test]
fn the_save_reads_graphics_without_loading_them() {
    let code = |text: &'static str, from: &str| {
        let body = &text[text.find(from).unwrap()..];
        let end = ["fn ", "pub fn ", "pub(crate) fn ", "impl"].iter().filter_map(|item| body[1..].find(&format!("\n{item}"))).min().map_or(body.len(), |i| i + 1);
        body[..end].lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
    };
    let save = code(include_str!("../../storage.rs"), "fn split_files(");
    assert!(save.contains("graphics::file_of(") && save.contains("graphics::same_drawing("));
    let of = code(include_str!("../graphics.rs"), "pub(crate) fn file_of(");
    assert!(of.contains("if pg.graphics_stay() {\n        return Ok(None);"), "{of}");
    let same = code(include_str!("../graphics.rs"), "pub(crate) fn same_drawing(");
    for read in [&of, &same] {
        assert!(read.contains(".try_with_graphics("), "{read}");
    }
    for loading in [".graphics()", ".graphics_mut()", ".graphics_checked(", ".with_graphics(", ".graphics_ready("] {
        assert!(!save.contains(loading) && !of.contains(loading) && !same.contains(loading), "{loading} in the save");
    }
}

/// The forms of the drawn fields in the project file (`.oec`) and in the split files, byte for
/// byte (plan 3.27, PR 7: the accessors and private fields keep them; a serde attribute lost
/// when the fields move into `PageGraphics` would change them).
#[test]
fn the_drawn_fields_keep_their_file_forms() {
    let pg = drawn_page();
    let oec = concat!(
        r#"{"id":7,"name":"7","description":"Drawn","function":"","location":"","document":{"name":"sheet.pdf","data":"JVBERi0xLjQgdGVzdA=="},"#,
        r#""kind":"Schematic","symbols":[],"wires":[],"texts":[{"id":1,"pos":{"x":0.0,"y":0.0},"text":"Note","size":3.0}],"#,
        r#""shapes":[{"id":2,"kind":"Line","a":{"x":0.0,"y":0.0},"b":{"x":0.0,"y":0.0},"dashed":false}],"#,
        r#""dimensions":[{"id":3,"kind":"Aligned","a":{"x":0.0,"y":0.0},"b":{"x":0.0,"y":0.0},"offset":8.0,"scale":1.0,"decimals":0}],"#,
        r#""images":[{"id":4,"a":{"x":0.0,"y":0.0},"b":{"x":0.0,"y":0.0},"file":{"name":"","data":""},"px":[0,0]}],"#,
        r#""ref_drawings":[{"id":5,"name":"","file":{"name":"","data":""},"at":{"x":0.0,"y":0.0},"scale":1.0,"fade":50}]}"#,
    );
    assert_eq!(serde_json::to_string(&pg).unwrap(), oec);
    let engineering = r#"{
  "id": 7,
  "name": "7",
  "description": "Drawn",
  "texts": [
    {
      "id": 1,
      "text": "Note"
    }
  ]
}
"#;
    assert_eq!(String::from_utf8(engineering_file(&pg).unwrap()).unwrap(), engineering);
    let graphics = r#"{
  "document": {
    "name": "sheet.pdf",
    "data": "JVBERi0xLjQgdGVzdA=="
  },
  "shapes": [
    {
      "id": 2
    }
  ],
  "dimensions": [
    {
      "id": 3
    }
  ],
  "images": [
    {
      "id": 4
    }
  ],
  "ref_drawings": [
    {
      "id": 5,
      "name": "",
      "file": {
        "name": "",
        "data": ""
      },
      "at": {"x": 0, "y": 0},
      "scale": 1,
      "fade": 50
    }
  ]
}"#;
    assert_eq!(String::from_utf8(file_of(&pg).unwrap().unwrap()).unwrap().trim_end(), graphics);
    let mut prj = crate::model::Project::default();
    prj.pages.push(pg);
    let files = split(&prj).unwrap();
    let file = |path: &str| files.get(path).map(|f| String::from_utf8_lossy(f).trim_end().to_string());
    assert_eq!(file(&page_file(&path(7)).unwrap()), Some(engineering.trim_end().to_string()));
    // The split files keep the file of the document apart, named by its hash.
    let kept = "file:files/d663640088750cf16276d623c2588d7233f2b84b45f4b2e20832f47b16aa5618.pdf";
    assert_eq!(file(&path(7)), Some(graphics.replace("JVBERi0xLjQgdGVzdA==", kept)));
}

/// The graphics file a hash is compared with (`storage::graphics_file`) is the one the split
/// writes, and its summary names what a page on disk answers without loading.
#[test]
fn the_graphics_file_of_a_page_is_the_one_the_split_writes() {
    let mut prj = demo_project();
    prj.pages.push(drawn_page());
    for prj in std::iter::once(prj).chain(crate::sample::EXAMPLES.iter().map(|e| (e.build)())) {
        let files = split(&prj).unwrap();
        for pg in prj.pages.iter().filter(|pg| pg.has_graphics()) {
            let file = crate::storage::graphics_file(pg.graphics()).unwrap();
            assert_eq!(files.get(&path(pg.id)), Some(&file), "{} of {}", pg.id, prj.info.name);
            assert_eq!(summary(&file).unwrap(), pg.graphics().summary());
            let embedded: Files = files.iter().filter(|(name, _)| name.starts_with(crate::storage::EMBEDDED)).map(|(n, c)| (n.clone(), c.clone())).collect();
            assert_eq!(crate::storage::read_drawing(&file, &embedded).unwrap(), pg.graphics().to_drawing());
        }
    }
}
