use super::*;
// uses of the module
use openecraft_core::forms::{FormItem, Stamp};
use openecraft_core::geom::p;
use openecraft_core::model::ReportId;
use openecraft_core::symbols::Anchor;
use egui::{Context, RawInput};
use openecraft_i18n::tr;

/// The elements after their properties were shown for a few frames with the element
/// `i` selected and nothing typed: no edit is reported.
fn shown(mut items: Vec<FormItem>, i: usize) -> Vec<FormItem> {
    let ctx = Context::default();
    let mut fu = FormsUi { item: Some(i), ..Default::default() };
    for n in 0..3 {
        let input = RawInput { time: Some(f64::from(n) * 0.1), ..Default::default() };
        let mut edit = Edit::None;
        ctx.run_ui(input, |ui| edit = item_properties(ui, &mut fu, &mut items)).drop_without_applying_deltas();
        assert_eq!(edit, Edit::None, "element {i}, frame {n}");
    }
    items
}

#[test]
fn showing_an_element_outside_the_area_keeps_its_position() {
    // A cover page built as a title block reaching above its area (#365).
    let items = vec![
        FormItem::image(p(8.0, -243.8), p(88.0, -211.8), None),
        FormItem::text(p(-20.0, 500.0), "{project}", 30.0, Anchor::Left),
        FormItem::line(p(-5.0, -100.0), p(450.0, -100.0), 3.0),
        FormItem::qr(p(300.0, -150.0), 250.0, "{project}"),
    ];
    for i in 0..items.len() {
        assert_eq!(shown(items.clone(), i), items, "element {i}");
    }
}

#[test]
fn showing_an_image_of_zero_size_keeps_it() {
    let items = vec![FormItem::image(p(8.0, -32.0), p(88.0, -32.0), None)];
    assert_eq!(shown(items.clone(), 0), items);
}

#[test]
fn a_built_in_report_moves_its_column_by_the_command_a_plugin_report_in_the_form() {
    let headers = openecraft_core::table::Table::new(["Tag", "Name"]);
    let mut form = ReportForm::default();
    let args = column_move(ReportKind::DeviceList.into(), "", &mut form, &headers, ("Name".into(), Some("Tag".into()))).unwrap();
    assert_eq!(args, serde_json::json!({ "kind": "device_list", "scheme": "", "column": "Name", "before": "Tag" }));
    assert_eq!(form, ReportForm::default(), "the command changes it");
    assert!(column_move(ReportId::new("plugin_report"), "", &mut form, &headers, ("Name".into(), Some("Tag".into()))).is_none());
    assert_eq!(form.columns, ["Name", "Tag"]);
}

/// The editor with `prj` open.
fn app(prj: Project) -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()));
    app.replace_project(prj, None);
    (ctx, app)
}

/// The demo with a page that chooses its title block and a title block named with blanks around (as older versions
/// stored it), and the same as an old file has it, with the page ids 0.
fn projects() -> [Project; 2] {
    let mut prj = openecraft_core::sample::demo_project();
    prj.pages[1].title_block = forms::COMPACT.into();
    prj.forms.title_blocks.push(Form { name: " Mine ".into(), items: Vec::new() });
    let mut old = prj.clone();
    old.pages.iter_mut().for_each(|pg| pg.id = 0);
    [prj, old]
}

fn project(app: &App) -> Project {
    Project::clone(&app.session.prj)
}

/// Runs `step`, checks that it wrote one undo step that takes the project back exactly, and redoes it.
fn one_step(app: &mut App, step: Step) {
    let before = project(app);
    let rev = app.session.history.rev;
    let name = format!("{step:?}");
    assert_eq!(app.forms_step(step), Ok(()), "{name}");
    let after = project(app);
    assert_ne!(after, before, "{name} changed the project");
    assert_eq!(app.session.history.rev, rev + 1, "{name} is one undo step");
    app.session.undo();
    assert_eq!(project(app), before, "{name} undone");
    app.session.redo();
    assert_eq!(project(app), after, "{name} redone");
}

/// The name field of the title blocks.
fn field() -> egui::Id {
    egui::Id::NULL.with(("forms_name", "tbname"))
}

/// `typed` was typed over the name `old` of the project in front and the field left (a frame without it).
fn leave(app: &mut App, ctx: &Context, old: Named, typed: &str) {
    app.forms_ui.typed_name = Some(TypedName { project: app.current, field: field(), old, typed: typed.into() });
    app.forms_typed_left(ctx);
}

/// Renames `old` as typed: one undo step once the field is left, that takes the project back exactly.
fn renamed(app: &mut App, ctx: &Context, old: Named, typed: &str) {
    let before = project(app);
    let rev = app.session.history.rev;
    let told = app.messages.len();
    leave(app, ctx, old, typed);
    assert_eq!(app.messages.len(), told, "{typed} refused");
    let after = project(app);
    assert_eq!(app.session.history.rev, rev + 1, "{typed} is one undo step");
    app.session.undo();
    assert_eq!(project(app), before, "{typed} undone");
    app.session.redo();
    assert_eq!(project(app), after, "{typed} redone");
}

/// The project of `app` analysed, so that the pane shows it.
fn opened(app: &mut App) {
    app.session.refresh(&app.plugins, false);
    while app.session.opening().is_some() {
        app.session.opening_shown();
        app.session.refresh(&app.plugins, false);
    }
    app.session.commit(true);
}

/// Draws the pane for a frame, as `App` does.
fn frame(app: &mut App, ctx: &Context, n: u32) {
    let input = egui::RawInput { time: Some(f64::from(n) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 1000.))), ..Default::default() };
    ctx.run_ui(input, |ui| app.forms_pane(ui)).drop_without_applying_deltas();
    app.forms_typed_left(ctx);
}

#[test]
fn every_control_of_the_pane_is_one_undo_step() {
    for prj in projects() {
        let (ctx, mut app) = app(prj);
        let kind: ReportId = ReportKind::DeviceList.into();
        // The name as stored, blanks and all; the copy is named as trimmed.
        one_step(&mut app, Step::CopyTitleBlock(" Mine ".into()));
        assert_eq!((app.forms_ui.form.as_str(), app.forms_ui.item), ("Mine (copy)", None));
        one_step(&mut app, Step::DefaultTitleBlock(" Mine ".into()));
        assert_eq!(app.session.prj.forms.default_title_block, " Mine ");
        one_step(&mut app, Step::PageTypeTitleBlock("schematic".into(), " Mine ".into()));
        assert_eq!(app.session.prj.forms.page_type_title_blocks["schematic"], " Mine ");
        app.forms_ui.form = " Mine ".into();
        renamed(&mut app, &ctx, Named::TitleBlock(" Mine ".into()), "Ours ");
        assert_eq!((app.forms_ui.form.as_str(), app.session.prj.forms.default_title_block.as_str()), ("Ours", "Ours"));
        assert_eq!(app.session.prj.forms.page_type_title_blocks["schematic"], "Ours");
        let mut form = forms::find(&app.session.prj, "Ours").into_owned();
        form.items.push(FormItem::text(p(1.0, 1.0), "{project}", 2.5, Anchor::Left));
        one_step(&mut app, Step::Put("add_form_element", Box::new(Put::TitleBlock("Ours".into(), form))));
        one_step(&mut app, Step::NewTitleBlock);
        assert_eq!(app.forms_ui.form, "My title block");
        // The renamed title block chosen by the page too: deleting it gives the page the default.
        renamed(&mut app, &ctx, Named::TitleBlock("My title block".into()), "Page");
        super::super::edit_copy(&mut app.session, "page_title_block", |prj| {
            prj.pages[1].title_block = "Page".into();
            Ok(())
        })
        .unwrap();
        one_step(&mut app, Step::DeleteTitleBlock("Page".into()));
        assert!(app.session.prj.pages[1].title_block.is_empty());
        one_step(&mut app, Step::SuggestStamp);
        assert_eq!(app.session.prj.forms.stamp.draft, tr("DRAFT"));
        one_step(&mut app, Step::PageTypeTitleBlock("schematic".into(), String::new()));
        let stamp = Stamp { draft: "ENTWURF".into(), ..app.session.prj.forms.stamp.clone() };
        one_step(&mut app, Step::Put("stamp", Box::new(Put::Stamp(stamp))));
        one_step(&mut app, Step::NewScheme(kind, String::new()));
        let scheme = tr_fmt!("Scheme {}", 1);
        assert_eq!(app.forms_ui.scheme, scheme);
        renamed(&mut app, &ctx, Named::Scheme(kind, scheme), " Workshop");
        assert_eq!(app.forms_ui.scheme, "Workshop");
        let form = ReportForm { title: "Parts".into(), ..Default::default() };
        one_step(&mut app, Step::Put("reset_report_form", Box::new(Put::Report(kind, "Workshop".into(), form.clone()))));
        one_step(&mut app, Step::Put("add_report_filter", Box::new(Put::Report(kind, String::new(), form))));
        one_step(&mut app, Step::DeleteScheme(kind, "Workshop".into()));
        assert!(app.forms_ui.scheme.is_empty());
    }
}

#[test]
fn typing_over_several_frames_is_one_undo_step() {
    let (_, mut app) = app(openecraft_core::sample::demo_project());
    let (start, rev) = (project(&app), app.session.history.rev);
    for typed in ["D", "DR", "DRAFT"] {
        let stamp = Stamp { draft: typed.into(), ..app.session.prj.forms.stamp.clone() };
        assert_eq!(app.forms_edit(Edit::Open, Put::Stamp(stamp)), Ok(()));
    }
    assert_eq!(app.session.history.rev, rev, "open while typing");
    // A button before the commit: the typing becomes a step of its own first.
    assert_eq!(app.forms_step(Step::NewTitleBlock), Ok(()));
    assert_eq!(app.session.history.rev, rev + 2);
    app.session.undo();
    assert_eq!(app.session.prj.forms.stamp.draft, "DRAFT");
    app.session.undo();
    assert_eq!(project(&app), start);
}

#[test]
fn refused_names_change_nothing_and_are_told_when_the_field_is_left() {
    let (ctx, mut app) = app(openecraft_core::sample::demo_project());
    let kind: ReportId = ReportKind::DeviceList.into();
    app.forms_step(Step::CopyTitleBlock(forms::STANDARD.into())).unwrap();
    app.forms_step(Step::NewScheme(kind, String::new())).unwrap();
    app.forms_step(Step::NewScheme(kind, String::new())).unwrap();
    let (copy, one, two) = (format!("{} (copy)", forms::STANDARD), tr_fmt!("Scheme {}", 1), tr_fmt!("Scheme {}", 2));
    let (before, rev) = (project(&app), app.session.history.rev);
    let refused = [
        (Named::TitleBlock(copy.clone()), " ".to_string(), tr("A title block needs a name").to_string()),
        (Named::TitleBlock(copy), forms::COMPACT.to_string(), tr_fmt!("{} exists already", forms::COMPACT)),
        (Named::Scheme(kind, one.clone()), String::new(), tr("The scheme needs a name").to_string()),
        (Named::Scheme(kind, one), format!(" {two}"), tr_fmt!("{} exists already", two)),
    ];
    for (old, typed, why) in refused {
        let told = app.messages.len();
        leave(&mut app, &ctx, old, &typed);
        assert!(app.forms_ui.typed_name.is_none());
        assert_eq!(app.messages.len(), told + 1, "{typed}");
        assert_eq!(app.messages.last().map(|m| m.text.as_str()), Some(why.as_str()));
    }
    assert_eq!(app.forms_step(Step::DeleteTitleBlock(forms::COMPACT.into())), Err(tr_fmt!("No title block of the project named {}", forms::COMPACT)));
    app.session.commit(true);
    assert_eq!((project(&app), app.session.history.rev), (before, rev));
}

#[test]
fn a_typed_name_is_renamed_once_its_field_is_left_also_by_another_tab() {
    let [prj, _] = projects();
    let (ctx, mut app) = app(prj);
    opened(&mut app);
    (app.forms_ui.open, app.forms_ui.tab, app.forms_ui.form) = (true, Tab::TitleBlocks, " Mine ".into());
    let (before, rev) = (project(&app), app.session.history.rev);
    for (typed, why) in [(forms::STANDARD, Some(tr_fmt!("{} exists already", forms::STANDARD))), ("Ours", None)] {
        app.forms_ui.tab = Tab::TitleBlocks;
        frame(&mut app, &ctx, 0);
        ctx.memory_mut(|m| m.request_focus(field()));
        app.forms_ui.typed_name = Some(TypedName { project: app.current, field: field(), old: Named::TitleBlock(" Mine ".into()), typed: typed.into() });
        // While the field has the focus the project keeps its name.
        for n in 1..4 {
            frame(&mut app, &ctx, n);
            assert!(app.forms_ui.typed_name.is_some(), "{typed}, frame {n}");
        }
        app.session.commit(true);
        assert_eq!((project(&app), app.session.history.rev), (before.clone(), rev));
        let told = app.messages.len();
        app.forms_ui.tab = Tab::Reports;
        frame(&mut app, &ctx, 4);
        assert!(app.forms_ui.typed_name.is_none());
        assert_eq!(app.messages.len(), told + usize::from(why.is_some()), "{typed}");
        if let Some(why) = why {
            assert_eq!(app.messages.last().map(|m| m.text.clone()), Some(why));
        }
    }
    app.session.commit(true);
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    assert_eq!((app.forms_ui.form.as_str(), app.session.prj.forms.title_blocks.last().unwrap().name.as_str()), ("Ours", "Ours"));
}

#[test]
fn an_undo_while_typing_shows_the_stored_name_and_renames_nothing() {
    let [prj, _] = projects();
    let (ctx, mut app) = app(prj);
    leave(&mut app, &ctx, Named::TitleBlock(" Mine ".into()), "Ours");
    let ours = Named::TitleBlock("Ours".into());
    let t = TypedName { project: app.current, field: field(), old: ours.clone(), typed: "Ours 2".into() };
    assert_eq!(t.text(app.current, field(), &ours), Some("Ours 2"));
    assert_eq!(t.text(app.current + 1, field(), &ours), None, "another project");
    app.forms_ui.typed_name = Some(t);
    app.session.undo();
    let stored = Named::TitleBlock(" Mine ".into());
    assert_eq!(app.forms_ui.typed_name.as_ref().unwrap().text(app.current, field(), &stored), None);
    let (before, rev, told) = (project(&app), app.session.history.rev, app.messages.len());
    app.forms_typed_left(&ctx);
    assert!(app.forms_ui.typed_name.is_none());
    assert_eq!((project(&app), app.session.history.rev, app.messages.len()), (before, rev, told));
}

#[test]
fn saving_while_typing_saves_the_typed_name() {
    let path = std::env::temp_dir().join(format!("openecraft-forms-typed-{}.oec", std::process::id()));
    let [prj, _] = projects();
    let (ctx, mut app) = app(prj);
    app.session.file_name = Some(path.display().to_string());
    app.forms_ui.typed_name = Some(TypedName { project: app.current, field: field(), old: Named::TitleBlock(" Mine ".into()), typed: "Ours".into() });
    app.save(&ctx, false);
    let bytes = std::fs::read(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    let (saved, ..) = crate::io::read_project(&path.display().to_string(), &bytes).unwrap();
    assert!(saved.forms.title_blocks.iter().any(|f| f.name == "Ours"));
}

#[test]
fn renaming_a_scheme_through_the_name_of_a_deleted_one_takes_none_of_its_blocks() {
    let (ctx, mut app) = app(openecraft_core::sample::demo_project());
    let kind: ReportId = ReportKind::DeviceList.into();
    app.forms_step(Step::NewScheme(kind, String::new())).unwrap();
    app.forms_step(Step::NewScheme(kind, String::new())).unwrap();
    let (one, two, ten) = (tr_fmt!("Scheme {}", 1), tr_fmt!("Scheme {}", 2), tr_fmt!("Scheme {}", 10));
    let block = openecraft_core::model::report_blocks::ReportBlock { name: "B".into(), kind, scheme: one.clone(), ..Default::default() };
    super::super::edit_copy(&mut app.session, "add_report_block", |prj| {
        prj.report_blocks.push(block);
        Ok(())
    })
    .unwrap();
    one_step(&mut app, Step::DeleteScheme(kind, one.clone()));
    assert_eq!(app.session.prj.report_blocks.last().unwrap().scheme, "", "the block takes the report's form");
    // A block naming a scheme there is not, as older versions left them.
    super::super::edit_copy(&mut app.session, "report_block_scheme", |prj| {
        prj.report_blocks.last_mut().unwrap().scheme = one.clone();
        Ok(())
    })
    .unwrap();
    let (before, rev) = (project(&app), app.session.history.rev);
    // Typed key by key through the name of the deleted scheme while the field has the focus: nothing is renamed.
    for typed in ["Scheme ".to_string(), one.clone(), ten.clone()] {
        app.typed_into(&ctx, Some(TypedName { project: app.current, field: field(), old: Named::Scheme(kind, two.clone()), typed }), true);
        app.forms_typed_left(&ctx);
    }
    assert_eq!(project(&app), before);
    app.forms_typed_left(&ctx);
    assert_eq!(app.session.history.rev, rev + 1, "one undo step");
    assert_eq!(app.session.prj.report_blocks.last().unwrap().scheme, one, "the block is not taken over");
    assert!(forms::scheme_names(&app.session.prj, kind).contains(&ten));
}

#[test]
fn renamed_and_new_forms_keep_their_ids_in_the_project_folder() {
    let dir = std::env::temp_dir().join(format!("openecraft-forms-ids-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut prj = openecraft_core::sample::demo_project();
    prj.forms.title_blocks.push(Form { name: "TB".into(), items: Vec::new() });
    openecraft_core::store::ProjectFolder::create(&dir.join("plant"), &prj).unwrap();
    let manifest = std::fs::read_dir(dir.join("plant")).unwrap().flatten().map(|e| e.path()).find(|p| openecraft_core::store::layout::is_manifest(p)).unwrap();
    let (ctx, mut app) = app(openecraft_core::sample::demo_project());
    let loaded = openecraft_core::store::ProjectFolder::open(&manifest).unwrap().load().unwrap();
    app.session.replace(loaded.project, Some(manifest.display().to_string()), None);
    app.forms_ui.form = "TB".into();
    leave(&mut app, &ctx, Named::TitleBlock("TB".into()), "TB new");
    app.forms_step(Step::NewScheme(ReportKind::DeviceList.into(), String::new())).unwrap();
    // The operation journal's transactions reach the files with a fold.
    app.session.fold_now();
    let stored = openecraft_core::store::ProjectFolder::open(&manifest).unwrap().load().unwrap().project;
    assert_eq!(stored.library_ids["title_block"]["TB new"], Project::derived_library_id("title_block", "TB"));
    assert!(openecraft_core::uuid::is_v7(&stored.library_ids["report_scheme"][&tr_fmt!("Scheme {}", 1)]));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn showing_the_pane_over_odd_values_writes_nothing() {
    // A stamp and a report form with sizes no number (a file written by hand), a scheme named with blanks around.
    let mut prj = openecraft_core::sample::demo_project();
    let kind: ReportId = ReportKind::DeviceList.into();
    prj.forms.stamp.size = f32::NAN;
    prj.forms.stamp.draft = "DRAFT".into();
    let form = ReportForm { text_size: f32::NAN, ..Default::default() };
    prj.forms.reports.insert(kind, form.clone());
    prj.forms.schemes.push(forms::ReportScheme { name: " Mine ".into(), kind, form });
    let (ctx, mut app) = app(prj);
    opened(&mut app);
    assert!(app.session.report(kind).is_some(), "the report form is shown");
    app.forms_ui.open = true;
    let (rev, writes) = (app.session.history.rev, app.session.prj.writes());
    for (tab, scheme) in [(Tab::TitleBlocks, ""), (Tab::Reports, ""), (Tab::Reports, " Mine ")] {
        (app.forms_ui.tab, app.forms_ui.report, app.forms_ui.scheme) = (tab, Some(kind), scheme.into());
        for n in 0..3 {
            let input = egui::RawInput { time: Some(f64::from(n) * 0.1), screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1400., 1000.))), ..Default::default() };
            ctx.run_ui(input, |ui| app.forms_pane(ui)).drop_without_applying_deltas();
            app.session.commit(true);
        }
        assert_eq!(app.forms_ui.scheme, scheme, "the scheme stays chosen");
    }
    assert_eq!((app.session.history.rev, app.session.prj.writes()), (rev, writes));
}

#[test]
fn the_buttons_work_with_the_sheets_plugin_switched_off() {
    let (_, mut app) = app(openecraft_core::sample::demo_project());
    app.plugins.set_enabled("sheets", false);
    one_step(&mut app, Step::NewTitleBlock);
    one_step(&mut app, Step::DefaultTitleBlock("My title block".into()));
}
