use super::*;
use crate::lighting::calculate;
use crate::lighting::tests::{lamp, place, room};
use openecraft_i18n::{with_lang, Lang};

const CEILING: &str = "GEN.LAMP-CEILING-LED";
const WALL: &str = "GEN.LAMP-WALL-LED";

/// The room of 4 × 3 m as an office: 500 lx, uniformity 0.6.
fn office() -> (Project, usize) {
    let (mut prj, ri) = room();
    prj.layout.enclosures[ri].lighting.usage = "office".into();
    (prj, ri)
}

fn goal(prj: &Project, ri: usize) -> Target {
    target(&prj.layout.enclosures[ri].lighting).unwrap()
}

#[test]
fn the_fields_tried_grow_and_keep_to_the_room() {
    let (mut prj, ri) = room();
    let all = candidates(&prj.layout.enclosures[ri]);
    // One luminaire in the middle first, then more with every field.
    assert_eq!((all[0].columns, all[0].rows, all[0].places.clone()), (1, 1, vec![[2000.0, 1500.0]]));
    assert!(all.windows(2).all(|w| w[0].places.len() < w[1].places.len()));
    assert!(all.last().unwrap().places.len() <= MOST && all.len() > 20);
    // Half a spacing from the walls, a spacing between the luminaires.
    let six = all.iter().find(|c| c.places.len() == 6).unwrap();
    assert_eq!((six.columns, six.rows), (3, 2));
    assert_eq!(six.places[..2], [[4000.0 / 6.0, 750.0], [2000.0, 750.0]]);
    // A long room gets a row, not a square.
    prj.layout.enclosures[ri].width = 8000.0;
    prj.layout.enclosures[ri].depth = 2000.0;
    let four = candidates(&prj.layout.enclosures[ri]).into_iter().find(|c| c.places.len() == 4).unwrap();
    assert_eq!((four.columns, four.rows), (4, 1));
    // In an L-shaped room the places beside the floor plan are left out.
    let l = [[0.0, 0.0], [6000.0, 0.0], [6000.0, 2000.0], [2000.0, 2000.0], [2000.0, 6000.0], [0.0, 6000.0]];
    panel::set_outline(&mut prj.layout.enclosures[ri], &l).unwrap();
    let e = &prj.layout.enclosures[ri];
    let all = candidates(e);
    assert!(all.iter().all(|c| c.places.iter().all(|q| panel::inside_outline(&l, *q))));
    let nine = all.iter().find(|c| (c.columns, c.rows) == (3, 3)).unwrap();
    assert_eq!(nine.places.len(), 5);
    // A place in an inner wall is left out too.
    let (mut prj, ri) = room();
    panel::add_inner_wall(&mut prj, ri, [2000.0, 0.0], [2000.0, 3000.0], 100.0).unwrap();
    assert!(candidates(&prj.layout.enclosures[ri]).iter().all(|c| c.places.iter().all(|q| (q[0] - 2000.0).abs() > 50.0)));
}

#[test]
fn the_smallest_field_that_reaches_what_the_room_asks_for() {
    let (prj, ri) = office();
    let f = field(&prj, ri, CEILING, None, false).unwrap();
    assert_eq!((f.required, f.required_uniformity as f32, f.flux, f.each, f.kept, f.estimated), (500.0, 0.6, 2000.0, 18.0, 0, false));
    assert!(f.reached && f.average >= 500.0 && f.uniformity >= 0.6 && f.minimum > 0.0, "{f:?}");
    let n = f.places.len();
    assert_eq!(n, f.columns * f.rows);
    assert_eq!(f.spacing, [4000.0 / f.columns as f32, 3000.0 / f.rows as f32]);
    assert!(f.places.contains(&[f.spacing[0] / 2.0, f.spacing[1] / 2.0]));
    // No fewer than their luminous flux allows, and the field before it does not do.
    assert!(n as f64 * f.flux * 0.8 >= 500.0 * 12.0, "{n}");
    let all = candidates(&prj.layout.enclosures[ri]);
    let i = all.iter().position(|c| c.places == f.places).unwrap();
    let before = tried(&base(&prj, ri, false).unwrap(), &template(&prj, ri, CEILING).unwrap(), &all[i - 1].places);
    assert!(!before.meets(&goal(&prj, ri)), "{} {}", before.average, before.uniformity);
    // What the field needs and gives.
    assert!((f.power - 18.0 * n as f64).abs() < 1e-6 && (f.power_density - f.power / 12.0).abs() < 1e-9);
    assert!(f.utilisation > 0.3 && f.utilisation < 1.2, "{}", f.utilisation);
    // The same field from the same room.
    assert_eq!(field(&prj, ri, CEILING, None, false).unwrap(), f);
}

#[test]
fn the_arranged_room_reaches_its_requirement_in_the_calculation() {
    let (mut prj, ri) = office();
    let old = place(&mut prj, ri, CEILING, [500.0, 500.0]);
    let wall = place(&mut prj, ri, WALL, [2000.0, 10.0]);
    assert!(!calculate(&prj, ri).unwrap().meets(&goal(&prj, ri)));
    let f = field(&prj, ri, CEILING, None, false).unwrap();
    // The luminaire on the wall stays and shines with the field, the one on the ceiling goes.
    assert_eq!(f.kept, 1);
    let items = apply(&mut prj, ri, &f, false).unwrap();
    let now = luminaires(&prj, ri);
    assert_eq!((items.len(), now.len()), (f.places.len(), f.places.len() + 1));
    assert!(now.iter().all(|l| l.item != old) && now.iter().any(|l| l.item == wall));
    for (id, q) in items.iter().zip(&f.places) {
        let l = now.iter().find(|l| l.item == *id).unwrap();
        assert!(l.part == CEILING && l.suspension == Some(0.0) && (l.at[0] - q[0]).abs() < 0.5 && (l.at[1] - q[1]).abs() < 0.5, "{l:?} {q:?}");
    }
    // The room reaches what it asks for, with the numbers the field promised.
    let c = calculate(&prj, ri).unwrap();
    assert!(c.meets(&goal(&prj, ri)), "{} {}", c.average, c.uniformity);
    assert!((c.average - f.average).abs() < 1e-6 * f.average && (c.uniformity - f.uniformity).abs() < 1e-6, "{} {}", c.average, f.average);
    assert_eq!((c.lights, c.power), (now.len(), f.power));
}

#[test]
fn luminaires_that_stay_count_for_the_field() {
    let (mut prj, ri) = office();
    let old: Vec<u64> = [[1000.0, 1000.0], [3000.0, 1000.0], [1000.0, 2000.0], [3000.0, 2000.0]].into_iter().map(|q| place(&mut prj, ri, CEILING, q)).collect();
    let (alone, with) = (field(&prj, ri, CEILING, None, false).unwrap(), field(&prj, ri, CEILING, None, true).unwrap());
    assert_eq!((alone.kept, with.kept), (0, 4));
    assert!(with.places.len() < alone.places.len(), "{} {}", with.places.len(), alone.places.len());
    apply(&mut prj, ri, &with, true).unwrap();
    let now = luminaires(&prj, ri);
    assert_eq!(now.len(), 4 + with.places.len());
    assert!(old.iter().all(|id| now.iter().any(|l| l.item == *id)));
    let c = calculate(&prj, ri).unwrap();
    assert!(c.average >= 500.0 && (c.average - with.average).abs() < 1e-6 * c.average);
}

#[test]
fn the_illuminance_can_be_said_and_what_cannot_be_done_is_refused() {
    let (mut prj, ri) = room();
    let said = |r: Result<Field, String>| r.unwrap_err();
    // A room that asks for nothing needs the illuminance.
    assert!(with_lang(Lang::En, || said(field(&prj, ri, CEILING, None, false))).contains("no use and no required illuminance"));
    let (low, high) = (field(&prj, ri, CEILING, Some(100.0), false).unwrap(), field(&prj, ri, CEILING, Some(300.0), false).unwrap());
    assert!(low.reached && low.required == 100.0 && low.required_uniformity == 0.0 && low.average >= 100.0);
    assert!(high.places.len() > low.places.len() && high.average >= 300.0);
    // A said illuminance goes before that of the room, its uniformity stays.
    prj.layout.enclosures[ri].lighting.usage = "office".into();
    let f = field(&prj, ri, CEILING, Some(100.0), false).unwrap();
    assert_eq!((f.required, f.required_uniformity as f32), (100.0, 0.6));
    assert!(f.average >= 100.0 && f.places.len() < field(&prj, ri, CEILING, None, false).unwrap().places.len());
    // Only the luminous flux of a part known: the field is an estimate.
    lamp(&mut prj, "X.FLUX", |p| p.photometry = None);
    assert!(field(&prj, ri, "X.FLUX", None, false).unwrap().estimated);
    with_lang(Lang::En, || {
        assert_eq!(said(field(&prj, ri, WALL, None, false)), format!("{WALL} is no luminaire for the ceiling"));
        assert_eq!(said(field(&prj, ri, "NO.SUCH", None, false)), "Unknown part: NO.SUCH");
        assert!(said(field(&prj, ri, CEILING, Some(1e7), false)).contains("more than 400 luminaires"));
        assert!(field(&prj, 99, CEILING, None, false).is_err());
    });
    let rev = prj.clone();
    assert!(apply(&mut prj, 99, &f, false).is_err());
    assert!(prj == rev);
}

#[test]
fn the_luminaires_to_choose_from_are_those_for_the_ceiling_that_shine() {
    let (mut prj, _) = room();
    lamp(&mut prj, "X.OWN", |_| {});
    lamp(&mut prj, "X.DARK", |p| {
        p.photometry = None;
        p.tech_data = "Ceiling mounting: yes".into();
    });
    let list = parts(&prj);
    let numbers: Vec<&str> = list.iter().map(|p| p.0.as_str()).collect();
    // The part of the project first, the generic ones once, none for the wall, none that stays dark.
    assert_eq!(numbers[0], "X.OWN");
    assert!(numbers.contains(&CEILING) && numbers.contains(&"GEN.LAMP-DOWNLIGHT-LED") && !numbers.contains(&WALL) && !numbers.contains(&"X.DARK"));
    assert_eq!(numbers.iter().filter(|n| **n == CEILING).count(), 1);
    assert!(list.iter().find(|p| p.0 == CEILING).unwrap().1.contains("2000 lm"));
    // Every one of them makes a field.
    let (mut prj, ri) = office();
    lamp(&mut prj, "X.OWN", |_| {});
    for (number, _) in parts(&prj).iter().take(4) {
        assert!(field(&prj, ri, number, None, false).is_ok(), "{number}");
    }
}
