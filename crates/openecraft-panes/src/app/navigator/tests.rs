use super::*;

fn pages(n: usize) -> Project {
    let mut prj = Project::new_default();
    for k in 2..=n {
        prj.pages.push(Page::new(0, &k.to_string(), "", PageKind::Schematic));
    }
    prj
}

#[test]
fn ctrl_and_shift_mark_pages_and_a_plain_click_forgets_them() {
    let prj = pages(5);
    let stamp = PageMarks::stamp(0u32, &prj);
    let rows = [0, 1, 2, 3, 4];
    let mut m = PageMarks::default();
    assert_eq!(m.chosen(2, 5, stamp), vec![2]);
    m.click(4, 2, stamp, &rows, true, false);
    assert_eq!(m.chosen(2, 5, stamp), vec![2, 4]);
    assert!(m.is_marked(4) && !m.is_marked(3));
    m.click(2, 2, stamp, &rows, true, false);
    assert_eq!(m.chosen(2, 5, stamp), vec![4]);
    m.click(0, 3, stamp, &rows, false, true);
    assert_eq!(m.chosen(3, 5, stamp), vec![0, 1, 2, 3]);
    m.click(1, 3, stamp, &rows, false, false);
    assert_eq!(m.chosen(1, 5, stamp), vec![1]);
    assert!(m.chosen(7, 5, stamp).is_empty());
}

#[test]
fn shift_marks_the_rows_shown_between_the_clicked_ones() {
    let prj = pages(6);
    let stamp = PageMarks::stamp(0u32, &prj);
    let mut m = PageMarks::default();
    // A tree or a work area shows the rows in another order and leaves pages out.
    let rows = [5, 1, 3, 0];
    m.click(3, 5, stamp, &rows, false, true);
    assert_eq!(m.chosen(5, 6, stamp), vec![1, 3, 5]);
    // The current page not shown: only the page clicked.
    m.click(0, 2, stamp, &rows, false, true);
    assert_eq!(m.chosen(2, 6, stamp), vec![0]);
}

#[test]
fn marks_are_forgotten_when_the_pages_move_or_the_project_changes() {
    let mut prj = pages(4);
    let stamp = PageMarks::stamp(0u32, &prj);
    let mut m = PageMarks::default();
    m.click(3, 1, stamp, &[0, 1, 2, 3], true, false);
    assert_eq!(m.chosen(1, 4, stamp), vec![1, 3]);
    // Another project window, or another file in it.
    assert_eq!(m.chosen(1, 4, PageMarks::stamp(1u32, &prj)), vec![1]);
    assert_ne!(PageMarks::stamp((0u32, Some("a.oec")), &prj), PageMarks::stamp((0u32, Some("b.oec")), &prj));
    // Pages sorted, moved, renamed, added or taken away (also by undo and redo).
    prj.pages.swap(1, 3);
    let moved = PageMarks::stamp(0u32, &prj);
    assert_ne!(moved, stamp);
    assert_eq!(m.chosen(1, 4, moved), vec![1]);
    m.follow(moved);
    assert!(!m.is_marked(3));
    prj.pages.swap(1, 3);
    assert_eq!(m.chosen(1, 4, PageMarks::stamp(0u32, &prj)), vec![1], "forgotten, not back after an undo");
}
