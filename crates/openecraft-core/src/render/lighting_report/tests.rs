use super::*;
use crate::installation;
use openecraft_i18n::{with_lang, Lang};

const LAMP: &str = "GEN.LAMP-CEILING-LED";

/// What was drawn: the texts with their places, the filled areas, the lines.
#[derive(Default)]
struct Rec {
    texts: Vec<(P, String)>,
    fills: Vec<Ink>,
    lines: Vec<(P, P)>,
}

impl Draw for Rec {
    fn line(&mut self, a: P, b: P, _: f32, _: Ink, _: bool) {
        self.lines.push((a, b));
    }
    fn poly(&mut self, _: &[P], _: bool, _: f32, ink: Ink, fill: bool) {
        if fill {
            self.fills.push(ink);
        }
    }
    fn circle(&mut self, _: P, _: f32, _: f32, _: Ink, _: bool) {}
    fn text(&mut self, pos: P, text: &str, _: f32, _: Anchor, _: VAnchor, _: Ink) {
        self.texts.push((pos, text.to_string()));
    }
}

/// An office +R1 of 4 × 3 m with a ceiling light in its middle, and a bare room +R2.
fn project() -> Project {
    let mut prj = Project::default();
    prj.info.name = "Sheets".into();
    for (name, x) in [("+R1", 0.0), ("+R2", 6000.0)] {
        let mut room = panel::new_room(&mut prj, name, 4000.0, 3000.0, 2800.0);
        room.site = Some(crate::model::panel::SitePlace { x, z: 0.0, angle: 0.0 });
        prj.layout.enclosures.push(room);
    }
    prj.layout.enclosures[0].lighting.usage = "office".into();
    let q = panel::site_poses(&prj)[0].apply([2000.0, 0.0, 1500.0]);
    installation::place(&mut prj, 0, LAMP, [q[0], q[2]]).unwrap();
    prj
}

fn drawn(prj: &Project, sheet: &Sheet, at: P) -> Rec {
    let mut rec = Rec::default();
    with_lang(Lang::En, || draw(&mut rec, prj, sheet, at));
    rec
}

#[test]
fn the_sheet_of_a_room_has_its_plan_its_numbers_and_the_notes() {
    let prj = project();
    let all = sheets(&prj, None);
    assert_eq!(all.iter().map(|s| s.room).collect::<Vec<_>>(), [0], "the room that asks for light");
    let sheet = &all[0];
    assert_eq!(with_lang(Lang::En, || title(&prj, sheet)), "Lighting of +R1");
    let rec = drawn(&prj, sheet, p(0.0, 0.0));
    let has = |text: &str| rec.texts.iter().any(|t| t.1 == text);
    let c = &sheet.result;
    // The head, the plan with its colours and its scale, the legend.
    assert!(has("Lighting of +R1") && has("Sheets") && has("lx"));
    let scales: Vec<&str> = rec.texts.iter().filter(|t| t.1.starts_with("1 : ")).map(|t| t.1.as_str()).collect();
    // 4.2 × 3.2 m with the walls in 152 × 104 mm.
    assert_eq!(scales, ["1 : 30"]);
    assert!(rec.fills.iter().filter(|i| matches!(i, Ink::Color(_))).count() > 20, "the bands of the map and of the legend");
    // What was found and what was asked, with their values.
    for text in ["Results", "Basis of the calculation", "Luminaires", "Count", "Average illuminance", "Uniformity", "Use", "Office", "500 lx", "Maintenance factor", "Part", "Light distribution"] {
        assert!(has(text), "{text}");
    }
    assert!(has(&format!("{:.0} lx", c.average)) && has(&format!("{:.2}", c.uniformity)));
    // The luminaire with its number and its light.
    assert!(has(LAMP) && has("1") && has("2000 lm") && has("18 W") && has("File"));
    // The notes: the verdict and, last, that it is a planning aid.
    assert!(has("The required values are not reached"));
    let aid = rec.texts.iter().position(|t| t.1.starts_with("A planning aid, not a verification")).expect("the note");
    assert!(rec.texts[aid..].len() >= 2, "wrapped onto lines of the sheet");
    // Everything lies on the sheet, inside its margins.
    for (q, text) in &rec.texts {
        assert!(q.x >= MARGIN - 0.1 && q.x <= SHEET.0 - MARGIN + 0.1 && q.y >= MARGIN - 0.1 && q.y <= SHEET.1 - MARGIN, "{text} at {q:?}");
    }
    for (a, b) in &rec.lines {
        assert!([a, b].iter().all(|q| q.x >= MARGIN - 0.1 && q.x <= SHEET.0 - MARGIN + 0.1 && q.y <= SHEET.1 - MARGIN), "{a:?} {b:?}");
    }
    // At another place the whole sheet moves.
    let moved = drawn(&prj, sheet, p(0.0, SHEET.1));
    assert_eq!(moved.texts.len(), rec.texts.len());
    assert!(moved.texts.iter().zip(&rec.texts).all(|(m, r)| m.1 == r.1 && (m.0.x - r.0.x).abs() < 1e-3 && (m.0.y - r.0.y - SHEET.1).abs() < 1e-3));
}

#[test]
fn a_room_can_be_asked_for_and_the_sheets_stand_below_each_other() {
    let prj = project();
    // The bare room has a sheet when it is asked for: no luminaires, no light.
    let bare = sheets(&prj, Some(1));
    assert_eq!(bare.len(), 1);
    let rec = drawn(&prj, &bare[0], p(0.0, 0.0));
    let has = |text: &str| rec.texts.iter().any(|t| t.1 == text);
    assert!(has("Lighting of +R2") && has("No luminaires") && has("No luminaire of the room shines") && !has("Use"));
    // No room of that number: no sheet.
    assert!(sheets(&prj, Some(7)).is_empty());
    // Both below each other: twice the height, each with its title on its sheet.
    let both: Vec<Sheet> = [0, 1].into_iter().flat_map(|ri| sheets(&prj, Some(ri))).collect();
    assert_eq!(stacked(&both), (SHEET.0, SHEET.1 * 2.0));
    let mut rec = Rec::default();
    with_lang(Lang::En, || draw_stacked(&mut rec, &prj, &both));
    let y = |text: &str| rec.texts.iter().find(|t| t.1 == text).map(|t| t.0.y).unwrap();
    assert!(y("Lighting of +R1") < SHEET.1 && y("Lighting of +R2") > SHEET.1);
    assert!(rec.lines.contains(&(p(0.0, SHEET.1), p(SHEET.0, SHEET.1))), "the line between the sheets");
    // Many parts: the list ends with how many are left out.
    let mut prj = project();
    let catalog = crate::parts::catalog();
    let lamp = catalog.iter().find(|p| p.number == LAMP).unwrap();
    for k in 0..PARTS + 2 {
        let mut part = lamp.clone();
        part.number = format!("X.LAMP-{k}");
        prj.parts.push(part);
        let q = panel::site_poses(&prj)[0].apply([400.0 + 300.0 * k as f32, 0.0, 600.0]);
        installation::place(&mut prj, 0, &format!("X.LAMP-{k}"), [q[0], q[2]]).unwrap();
    }
    let sheet = &sheets(&prj, Some(0))[0];
    let rec = drawn(&prj, sheet, p(0.0, 0.0));
    assert!(rec.texts.iter().any(|t| t.1 == "and 3 more parts"));
    assert!(rec.texts.iter().all(|t| t.0.y <= SHEET.1 - MARGIN), "the longest list still fits");
}

#[test]
fn the_report_is_of_a_room_by_its_name_or_of_all_and_says_when_there_is_nothing() {
    let prj = project();
    with_lang(Lang::En, || {
        let rooms = |room: Option<&str>| sheets_of(&prj, room).map(|s| s.iter().map(|s| s.room).collect::<Vec<_>>());
        assert_eq!(rooms(None), Ok(vec![0]));
        assert_eq!(rooms(Some("  ")), Ok(vec![0]));
        assert_eq!(rooms(Some("+R2")), Ok(vec![1]));
        assert_eq!(rooms(Some("+R9")), Err("No room named +R9".to_string()));
        let all = sheets_of(&prj, None).unwrap();
        assert_eq!(page_titles(&prj, &all), ["Lighting of +R1"]);
        // A project without lighting: one page that says so.
        let mut bare = Project::default();
        bare.info.name = "Bare".into();
        let none = sheets_of(&bare, None).unwrap();
        assert!(none.is_empty());
        assert_eq!((page_titles(&bare, &none), stacked(&none)), (vec!["Lighting".to_string()], SHEET));
        let mut rec = Rec::default();
        draw_page(&mut rec, &bare, &none, 0);
        let texts: Vec<&str> = rec.texts.iter().map(|t| t.1.as_str()).collect();
        assert_eq!(texts, ["Lighting", "Bare", "No room has luminaires or asks for light"]);
        let mut stack = Rec::default();
        draw_stacked(&mut stack, &bare, &none);
        assert_eq!(stack.texts.len(), 3);
        // A page that is not there draws nothing.
        let mut rec = Rec::default();
        draw_page(&mut rec, &prj, &all, 3);
        assert!(rec.texts.is_empty() && rec.lines.is_empty());
    });
}

#[test]
fn a_text_that_is_too_long_for_its_column_is_cut() {
    assert_eq!(fitted("GEN.LAMP", 40.0), "GEN.LAMP");
    // At a space when there is one, within the word when it is too long on its own.
    let words = fitted("Downlight LED 7 W, 600 lm, 3000 K, IP44, round 90 mm", 40.0);
    assert!(words.starts_with("Downlight LED") && words.ends_with(" …") && crate::text::est_width(&words, TEXT) <= 44.0, "{words}");
    let number = fitted("MANUFACTURER.LUMINAIRE-WITH-A-VERY-LONG-TYPE-NUMBER-4000K", 40.0);
    assert!(number.starts_with("MANUFACTURER.") && number.ends_with('…') && crate::text::est_width(&number, TEXT) <= 40.0, "{number}");
}

#[test]
fn the_task_areas_of_a_room_are_listed_and_take_their_lines_from_the_plan() {
    use crate::lighting::furniture;
    let mut prj = project();
    let scale = |prj: &Project| {
        let rec = drawn(prj, &sheets(prj, Some(0))[0], p(0.0, 0.0));
        rec.texts.iter().find(|t| t.1.starts_with("1 : ")).map(|t| t.1.clone()).unwrap()
    };
    assert_eq!(scale(&prj), "1 : 30");
    let desk = furniture::add_obstruction(&mut prj, 0, "desk", Some([2000.0, 1500.0])).unwrap();
    furniture::add_task_area(&mut prj, 0, None, Some(desk)).unwrap();
    let sheet = &sheets(&prj, Some(0))[0];
    let rec = drawn(&prj, sheet, p(0.0, 0.0));
    let has = |text: &str| rec.texts.iter().any(|t| t.1 == text);
    let y = |text: &str| rec.texts.iter().find(|t| t.1 == text).map(|t| t.0.y).unwrap();
    let t = &sheet.result.tasks[0];
    assert!(has("Task areas") && has("Surroundings (lx)") && has("Desk") && has("500 lx, uniformity 0.6") && has(&format!("{:.0}", t.average)) && has("Not reached"));
    assert!(has("Task areas that do not reach their values: Desk"));
    assert!(y("Results") < y("Task areas") && y("Task areas") < y("Luminaires"));
    // Many of them, and many parts: the list ends with how many are left out and the sheet still fits.
    for k in 0..TASKS + 2 {
        furniture::add_task_area(&mut prj, 0, Some([500.0 + 400.0 * k as f32, 2500.0]), None).unwrap();
    }
    let catalog = crate::parts::catalog();
    let lamp = catalog.iter().find(|p| p.number == LAMP).unwrap();
    for k in 0..PARTS + 2 {
        let mut part = lamp.clone();
        part.number = format!("X.LAMP-{k}");
        prj.parts.push(part);
        let q = panel::site_poses(&prj)[0].apply([400.0 + 300.0 * k as f32, 0.0, 600.0]);
        installation::place(&mut prj, 0, &format!("X.LAMP-{k}"), [q[0], q[2]]).unwrap();
    }
    let rec = drawn(&prj, &sheets(&prj, Some(0))[0], p(0.0, 0.0));
    assert!(rec.texts.iter().any(|t| t.1 == "and 3 more task areas") && rec.texts.iter().any(|t| t.1 == "and 3 more parts"));
    assert!(rec.texts.iter().any(|t| t.1 == "Task area 5") && !rec.texts.iter().any(|t| t.1 == "Task area 6"));
    assert!(rec.texts.iter().all(|t| t.0.y <= SHEET.1 - MARGIN), "the longest lists still fit");
    assert_ne!(scale(&prj), "1 : 30", "the plan gave its space");
}
