use super::*;
use crate::lighting::calculate;
use crate::lighting::tests::{lamp, place, room};
use openecraft_i18n::{with_lang, Lang};

const CEILING: &str = "GEN.LAMP-CEILING-LED";

#[test]
fn the_table_lists_the_rooms_that_have_light_or_ask_for_it() {
    with_lang(Lang::En, || {
        let (mut prj, ri) = room();
        // A room that says nothing is no row.
        assert!(rooms(&prj).is_empty() && table(&prj).rows.is_empty());
        // A room that asks for light without luminaires: no light.
        prj.layout.enclosures[ri].lighting.usage = "corridor".into();
        let t = table(&prj);
        assert_eq!(t.headers.len(), t.widths.len());
        assert_eq!(t.rows, [["+R1", "Corridor", "100 lx, uniformity 0.4, UGR at most 28", "0", "0", "0.00", "", "0", "0", "0", "0.0", "No light"].map(String::from).to_vec()]);
        // With a luminaire the row has the numbers of the calculation.
        place(&mut prj, ri, CEILING, [2000.0, 1500.0]);
        let c = calculate(&prj, ri).unwrap();
        let row = &table(&prj).rows[0];
        assert_eq!(row[3..6], [format!("{:.0}", c.average), format!("{:.0}", c.minimum), format!("{:.2}", c.uniformity)]);
        assert_eq!(row[7..11], ["1", "2000", "18", "1.5"].map(String::from));
        let reached = c.meets(&crate::lighting::target(&prj.layout.enclosures[ri].lighting).unwrap()) && c.meets_glare() != Some(false);
        assert_eq!(row[11], if reached { "Reached" } else { "Not reached" });
        // A luminaire that stays dark is counted apart; a room that asks for nothing says so.
        lamp(&mut prj, "X.DARK", |p| {
            p.photometry = None;
            p.tech_data = "Ceiling mounting: yes".into();
        });
        place(&mut prj, ri, "X.DARK", [1000.0, 1000.0]);
        prj.layout.enclosures[ri].lighting.usage.clear();
        let row = &table(&prj).rows[0];
        assert_eq!((row[1].as_str(), row[2].as_str(), row[6].as_str(), row[7].as_str(), row[11].as_str()), ("", "", "Not rated", "1 + 1", "Nothing required"));
    });
}

#[test]
fn the_verdict_holds_the_result_against_the_room() {
    let (mut prj, ri) = room();
    let dark = calculate(&prj, ri).unwrap();
    assert_eq!(Verdict::of(&prj.layout.enclosures[ri].lighting, &dark), Verdict::NoLight);
    place(&mut prj, ri, CEILING, [2000.0, 1500.0]);
    let c = calculate(&prj, ri).unwrap();
    let l = &mut prj.layout.enclosures[ri].lighting;
    assert_eq!(Verdict::of(l, &c), Verdict::NothingRequired);
    l.required = 20.0;
    assert_eq!(Verdict::of(l, &c), Verdict::Reached);
    l.required = 2000.0;
    assert_eq!(Verdict::of(l, &c), Verdict::NotReached);
    assert_eq!(required(l), with_lang(Lang::En, || required(l)));
    assert_eq!(with_lang(Lang::De, || required(l)), "2000 lx");
    l.uniformity = 0.5;
    assert_eq!(with_lang(Lang::De, || required(l)), "2000 lx, Gleichmäßigkeit 0.5");
}

#[test]
fn the_sheet_of_a_room_says_what_was_asked_found_and_used() {
    with_lang(Lang::En, || {
        let (mut prj, ri) = room();
        prj.layout.enclosures[ri].lighting.usage = "office".into();
        lamp(&mut prj, "X.OWN", |p| {
            p.description = "Panel of the project".into();
            p.photometry = None;
            p.tech_data = "Luminous flux: 1500 lm\nCeiling mounting: yes".into();
        });
        for x in [1000.0, 3000.0] {
            place(&mut prj, ri, CEILING, [x, 1000.0]);
        }
        place(&mut prj, ri, "X.OWN", [2000.0, 2000.0]);
        let e = &prj.layout.enclosures[ri];
        let asked = inputs(e);
        let value = |lines: &[Line], name: &str| lines.iter().find(|l| l.0 == name).map(|l| l.1.clone());
        assert_eq!(value(&asked, "Use").as_deref(), Some("Office"));
        assert_eq!(value(&asked, "Required illuminance").as_deref(), Some("500 lx"));
        assert_eq!(value(&asked, "Required uniformity").as_deref(), Some("0.60"));
        assert_eq!(value(&asked, "Limit of the glare rating").as_deref(), Some("UGR 19"));
        assert_eq!(value(&asked, "Height of the room").as_deref(), Some("2800 mm"));
        assert_eq!(value(&asked, "Working plane"), Some(format!("{:.0} mm above the floor", e.lighting.plane)));
        assert_eq!(value(&asked, "Maintenance factor"), Some(format!("{:.2}", e.lighting.maintenance)));
        let c = calculate(&prj, ri).unwrap();
        let found = results(&c);
        assert_eq!(value(&found, "Average illuminance"), Some(format!("{:.0} lx", c.average)));
        assert_eq!(value(&found, "Luminous flux").as_deref(), Some("5500 lm"));
        assert_eq!(value(&found, "Floor area").as_deref(), Some("12.0 m\u{b2}"));
        assert!(value(&found, "Points of the calculation").unwrap().ends_with(" m apart"));
        // The luminaires part by part, in the order they first hang in.
        let used = fittings(&prj, ri);
        assert_eq!(used.iter().map(|f| (f.part.as_str(), f.count, f.flux)).collect::<Vec<_>>(), [(CEILING, 2, 2000.0), ("X.OWN", 1, 1500.0)]);
        assert_eq!((used[1].description.as_str(), used[1].source, used[1].light()), ("Panel of the project", Source::Flux, "Estimated"));
        assert_eq!((used[0].source, used[0].light()), (Source::File, "File"));
        // The notes: the verdict, why the glare is not rated, what was estimated, and that
        // it is a planning aid.
        let said = notes(&e.lighting, &c);
        assert_eq!(said.len(), 4);
        assert_eq!(said[0], "The required values are not reached");
        assert!(said[1].starts_with("Glare is not rated: "), "{}", said[1]);
        assert!(said[2].starts_with("A luminaire is calculated from its luminous flux alone") && said[3].starts_with("A planning aid, not a verification"));
        // A room without anything: only the planning aid, and no light.
        let (prj, ri) = room();
        let c = calculate(&prj, ri).unwrap();
        assert_eq!(notes(&prj.layout.enclosures[ri].lighting, &c).len(), 2);
        assert!(inputs(&prj.layout.enclosures[ri]).iter().all(|l| l.0 != "Use" && l.0 != "Required illuminance"));
    });
}

#[test]
fn task_areas_stand_below_their_room_with_what_they_ask_for() {
    use crate::lighting::furniture;
    with_lang(Lang::En, || {
        let (mut prj, ri) = room();
        prj.layout.enclosures[ri].lighting.usage = "corridor".into();
        place(&mut prj, ri, CEILING, [2000.0, 1500.0]);
        let desk = furniture::add_obstruction(&mut prj, ri, "desk", Some([2000.0, 1500.0])).unwrap();
        // One task area asks for what an office asks for, one for what its room asks for.
        let office = furniture::add_task_area(&mut prj, ri, None, Some(desk)).unwrap();
        furniture::set_task_area(&mut prj, ri, office, |t| t.usage = "office".into()).unwrap();
        furniture::add_task_area(&mut prj, ri, Some([700.0, 700.0]), None).unwrap();
        let c = calculate(&prj, ri).unwrap();
        let t = table(&prj);
        assert_eq!(t.rows.len(), 3);
        assert_eq!(t.rows[1][..3], ["+R1: Desk", "Office", "500 lx, uniformity 0.6"].map(String::from));
        assert_eq!(t.rows[1][3..6], [format!("{:.0}", c.tasks[0].average), format!("{:.0}", c.tasks[0].minimum), format!("{:.2}", c.tasks[0].uniformity)]);
        assert_eq!((t.rows[1][6..11].concat().as_str(), t.rows[1][11].as_str()), ("", "Not reached"));
        assert_eq!(t.rows[2][..3], ["+R1: Task area 2", "", "100 lx, uniformity 0.4"].map(String::from));
        assert!(t.rows.iter().all(|r| r.len() == t.headers.len()));
        // On the sheet of the room: a row each, with the band around it.
        let rows = task_rows(&c);
        assert_eq!(rows.len(), 2);
        assert_eq!((rows[0][0].as_str(), rows[0][1].as_str(), rows[0][6].as_str()), ("Desk", "500 lx, uniformity 0.6", "Not reached"));
        assert_eq!(rows[0][5], format!("{:.0}", c.tasks[0].around.unwrap()[0]));
        assert_eq!(Verdict::of_task(&c, &c.tasks[0]), Verdict::NotReached);
        // The notes name the task areas that fall short.
        let said = notes(&prj.layout.enclosures[ri].lighting, &c);
        assert!(said.contains(&"Task areas that do not reach their values: Desk, Task area 2".to_string()), "{said:?}");
        assert!(said.last().unwrap().contains("its furniture reflect"));
        // Nothing asked: the task area says so; without light there is none to reach.
        prj.layout.enclosures[ri].lighting.usage.clear();
        let c = calculate(&prj, ri).unwrap();
        assert_eq!((Verdict::of_task(&c, &c.tasks[1]), asked(c.tasks[1].target).as_str()), (Verdict::NothingRequired, ""));
        let dark = Calculation { lights: 0, ..c.clone() };
        assert_eq!(Verdict::of_task(&dark, &dark.tasks[0]), Verdict::NoLight);
    });
}

#[test]
fn the_glare_rating_stands_in_the_table_on_the_sheet_and_in_the_notes() {
    use crate::lighting::glare;
    with_lang(Lang::En, || {
        let (mut prj, ri) = room();
        prj.layout.enclosures[ri].lighting.usage = "corridor".into();
        place(&mut prj, ri, CEILING, [2000.0, 1500.0]);
        let c = calculate(&prj, ri).unwrap();
        let g = c.glare.clone().unwrap();
        let ugr = g.ugr().unwrap();
        assert!(g.assumed && ugr > 12.0 && ugr < 27.0, "UGR {ugr}");
        let said = glare::written(ugr);
        // The table: the limit with what is asked, the rating in a column of its own.
        let t = table(&prj);
        assert_eq!((&*t.headers[6], t.rows[0][2].as_str(), &t.rows[0][6]), ("UGR", "100 lx, uniformity 0.4, UGR at most 28", &said));
        assert_eq!(rating(&c), said);
        // The sheet: the limit among what was asked, the rating among what was found.
        let e = &prj.layout.enclosures[ri];
        assert!(inputs(e).contains(&("Limit of the glare rating".to_string(), "UGR 28".to_string())));
        assert!(results(&c).contains(&("Glare rating".to_string(), format!("UGR {said} at assumed seats"))));
        let said_of = |c: &Calculation, l: &RoomLighting| notes(l, c).join("\n");
        assert!(said_of(&c, &e.lighting).contains("rated at assumed seats") && !said_of(&c, &e.lighting).contains("above its limit"));

        // A limit of the room below the rating: not reached, whatever the illuminance.
        let l = &mut prj.layout.enclosures[ri].lighting;
        l.usage.clear();
        l.required = 20.0;
        let free = calculate(&prj, ri).unwrap();
        assert_eq!((Verdict::of(&prj.layout.enclosures[ri].lighting, &free), free.meets_glare()), (Verdict::Reached, None));
        assert_eq!(required(&prj.layout.enclosures[ri].lighting), "20 lx");
        prj.layout.enclosures[ri].lighting.glare = ugr.floor() as f32 - 1.0;
        let strict = calculate(&prj, ri).unwrap();
        let l = &prj.layout.enclosures[ri].lighting;
        assert_eq!((Verdict::of(l, &strict), strict.meets_glare()), (Verdict::NotReached, Some(false)));
        assert_eq!(required(l), format!("20 lx, UGR at most {}", l.glare));
        assert!(said_of(&strict, l).contains(&format!("The glare rating UGR {said} is above its limit of {}", l.glare)), "{}", said_of(&strict, l));
        assert_eq!(table(&prj).rows[0][11], "Not reached");

        // With an observer the rating is the one at its place.
        let id = glare::add_observer(&mut prj, ri, Some([500.0, 1500.0])).unwrap();
        let seen = calculate(&prj, ri).unwrap();
        let at = seen.glare.as_ref().unwrap().of(id).unwrap().ugr;
        assert!(results(&seen).contains(&("Glare rating".to_string(), format!("UGR {}", glare::written(at)))));
        assert!(!said_of(&seen, &prj.layout.enclosures[ri].lighting).contains("assumed seats"));

        // A luminaire nothing is known of: the room is not rated, and the notes say why.
        lamp(&mut prj, "X.DARK", |p| {
            p.photometry = None;
            p.tech_data = "Ceiling mounting: yes".into();
        });
        place(&mut prj, ri, "X.DARK", [1000.0, 1000.0]);
        let unknown = calculate(&prj, ri).unwrap();
        let l = &prj.layout.enclosures[ri].lighting;
        assert_eq!((rating(&unknown).as_str(), unknown.meets_glare(), Verdict::of(l, &unknown)), ("Not rated", None, Verdict::Reached));
        assert!(results(&unknown).contains(&("Glare rating".to_string(), "Not rated".to_string())));
        assert!(said_of(&unknown, l).contains(glare::Unrated::Unknown.text()), "{}", said_of(&unknown, l));
    });
}
