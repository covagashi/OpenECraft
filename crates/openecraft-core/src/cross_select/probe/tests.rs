use super::*;
use crate::sample;

struct Views {
    prj: Project,
    an: Analysis,
    bom: Vec<BomLine>,
    points: Vec<plc::Point>,
}

fn views() -> Views {
    let prj = sample::demo_project();
    let an = Analysis::build(&prj);
    let bom = crate::cross_select::bom(&prj, &an);
    let points = plc::points(&prj, &an.netlist);
    Views { prj, an, bom, points }
}

impl Views {
    fn shown(&self, p: &Probe) -> Shown {
        p.shown(&self.prj, &self.an, usize::MAX, &self.bom, &self.points)
    }
}

#[test]
fn a_point_without_a_card_probes_the_device_it_is_wired_to() {
    let v = views();
    let Some(point) = v.points.iter().find(|p| p.card.is_empty() && !p.connected.is_empty()) else { return };
    let mut p = Probe::default();
    p.from_plc(point);
    let tag = p.tag.clone().expect("the connected device");
    assert!(v.shown(&p).plc.contains(&(point.page, point.id, point.channel_index)));
    assert!(point.connected.contains(&tag));
}

#[test]
fn nothing_probed_shows_nothing() {
    let v = views();
    assert_eq!(v.shown(&Probe::default()), Shown::default());
}

#[test]
fn the_probed_device_is_on_every_page_it_has_symbols() {
    let v = views();
    // A device with functions on two pages: a coil and its contacts.
    let pages_of = |tag: &str| v.prj.pages.iter().enumerate().filter(|(_, p)| p.symbols.iter().any(|s| s.tag == tag)).map(|(i, _)| i).collect::<Vec<_>>();
    let tag = v.prj.pages.iter().flat_map(|p| &p.symbols).map(|s| s.tag.as_str()).find(|t| !t.is_empty() && pages_of(t).len() > 1).expect("a device on two pages");
    let p = Probe { tag: Some(tag.to_string()), ..Default::default() };
    for (i, page) in v.prj.pages.iter().enumerate() {
        let want: BTreeSet<u64> = page.symbols.iter().filter(|s| s.tag == tag).map(|s| s.id).collect();
        assert_eq!(p.on_page(&v.prj, i, true), want, "page {i}");
    }
    assert!(pages_of(tag).iter().all(|&i| !p.on_page(&v.prj, i, true).is_empty()));
    assert!(Probe::default().on_page(&v.prj, pages_of(tag)[0], true).is_empty(), "nothing probed: nothing highlighted");
    assert!(p.on_page(&v.prj, v.prj.pages.len(), true).is_empty(), "no such page");
}
