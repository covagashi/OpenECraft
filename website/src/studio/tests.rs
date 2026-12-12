use super::*;
use openecraft_core::analysis::QueryDb;

#[test]
fn the_page_calls_functions_the_module_has() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |path: &str| std::fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}")).replace("\r\n", "\n");
    let (script, module) = (read("site.js"), read("src/main.rs"));
    let called: std::collections::BTreeSet<&str> = script.split("api.").skip(1).filter_map(|rest| rest.split_once('(')).map(|(name, _)| name).filter(|n| n.chars().all(|c| c.is_alphanumeric() || c == '_')).collect();
    assert_eq!(called.into_iter().collect::<Vec<_>>(), ["call", "export_file", "start"]);
    // The worker starts the module and has it search the routing.
    let worker = read("worker.js");
    assert!(worker.contains("api.default({ module_or_path: job.wasm })") && worker.contains("api.search_routing(job.project, job.lang, job.prebuilt || \"\")"));
    assert!(script.contains("new Worker(\"worker.js\", { type: \"module\" })") && read("index.html").contains("rel=\"copy-file\" href=\"worker.js\""));
    for name in ["call", "export_file", "start", "search_routing"] {
        assert!(module.contains(&format!("#[wasm_bindgen]\n    pub fn {name}(")), "{name}");
    }
    // wasm-bindgen gives a function named like a JavaScript keyword another name.
    assert!(!module.contains("pub fn export("));
}

fn studio() -> Studio {
    let mut s = Studio::default();
    s.settle();
    s
}

fn ok(s: &mut Studio, method: &str, arg: &str) -> Value {
    let answer = s.call(method, arg);
    assert!(answer.get("error").is_none(), "{method} {arg}: {answer}");
    answer
}

#[test]
fn the_first_example_has_pages_devices_and_a_panel_layout() {
    let mut s = studio();
    let state = ok(&mut s, "state", "");
    assert!(state["hint"].as_str().unwrap().starts_with("Click to select"));
    assert_eq!(state["example"], FIRST_EXAMPLE);
    assert!(state["pages"].as_array().unwrap().len() > 3);
    assert!(state["devices"].as_u64().unwrap() > 5);
    assert!(!state["places"].as_array().unwrap().is_empty(), "the 3D view needs an enclosure");
    assert!(state["issues"].as_array().unwrap().iter().all(|i| i["severity"] == "info"), "the examples pass the checks");
    assert_eq!(state["loading"], false);
}

#[test]
fn every_example_opens() {
    let mut s = studio();
    let examples = ok(&mut s, "examples", "");
    assert_eq!(examples.as_array().unwrap().len(), sample::EXAMPLES.len());
    ok(&mut s, "open", "lamp_circuit");
    s.settle();
    let state = ok(&mut s, "state", "");
    assert_eq!((state["example"].as_str(), state["page"].as_u64()), (Some("lamp_circuit"), Some(s.session.page as u64)));
    assert!(s.call("open", "nothing").get("error").is_some());
}

#[test]
fn commands_run_as_on_the_command_line_and_can_be_undone() {
    let mut s = studio();
    let pages = s.run("list_pages").unwrap();
    assert!(pages.contains("\"name\""), "{pages}");
    let tag = s.session.index.sorted_tags().into_iter().find(|t| t.contains("-K")).cloned().expect("a contactor");
    let before = s.session.prj.clone();
    s.run(&format!("rename_device --old {tag} --new=-K77")).unwrap();
    s.settle();
    assert!(s.session.index.devices.keys().any(|t| t.ends_with("-K77")));
    assert_eq!(ok(&mut s, "state", "")["undo"], true);
    ok(&mut s, "undo", "");
    assert!(s.session.prj == before);
    // Errors are answers, not panics; a failed command changes nothing.
    assert!(s.run("no_such_command").is_err());
    assert!(s.run("rename_device --old").is_err());
    assert!(s.run("list_pages extra").is_err());
    assert!(s.run("").is_err());
    assert!(s.session.prj == before);
}

#[test]
fn a_change_shows_in_the_checks() {
    let mut s = studio();
    let page = s.session.page;
    let wires = s.session.prj.pages[page].wires.len();
    assert!(wires > 0);
    assert_eq!(ok(&mut s, "state", "")["issues"].as_array().unwrap().iter().filter(|i| i["severity"] != "info").count(), 0);
    s.session.prj.test_edit().pages[page].wires.truncate(wires / 2);
    s.settle();
    let problems = |s: &mut Studio| ok(s, "state", "")["issues"].as_array().unwrap().iter().filter(|i| i["severity"] != "info").count();
    assert!(problems(&mut s) > 0, "open connections are reported");
    ok(&mut s, "issue", "0");
    ok(&mut s, "undo", "");
    s.settle();
    assert_eq!(problems(&mut s), 0);
}

#[test]
fn reports_and_exports_come_from_the_plugins() {
    let mut s = studio();
    let reports = ok(&mut s, "reports", "");
    let reports = reports.as_array().unwrap();
    assert!(reports.len() > 5);
    // The filter of the page: by title, name or the standard a report follows.
    let found = ok(&mut s, "reports", "VDE 0100 600");
    assert_eq!(found.as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect::<Vec<_>>(), ["inspection", "inspection_summary", "inspection_sources"]);
    assert!(ok(&mut s, "reports", "bill").as_array().unwrap().iter().any(|r| r["name"] == "bill_of_materials"));
    let mut filled = 0;
    for r in reports {
        let table = ok(&mut s, "report", r["name"].as_str().unwrap());
        assert!(!table["headers"].as_array().unwrap().is_empty(), "{r}");
        filled += usize::from(table["total"].as_u64().unwrap() > 0);
    }
    assert!(filled > 5);
    let exporters = ok(&mut s, "exporters", "");
    let exporters = exporters.as_array().unwrap();
    assert!(exporters.iter().any(|e| e["extension"] == "pdf"), "{exporters:?}");
    for e in exporters {
        let (name, bytes) = s.export(e["name"].as_str().unwrap()).unwrap_or_else(|err| panic!("{e}: {err}"));
        assert!(name.starts_with(FIRST_EXAMPLE) && !bytes.is_empty(), "{e}");
    }
}

#[test]
fn the_exports_are_shown_in_groups() {
    let mut s = studio();
    let exporters = ok(&mut s, "exporters", "");
    let exporters = exporters.as_array().unwrap();
    let names: Vec<&str> = exporters.iter().map(|e| e["name"].as_str().unwrap()).collect();
    let other = tr(EXPORT_GROUPS.last().unwrap().0);
    let mut groups: Vec<&str> = Vec::new();
    for e in exporters {
        let group = e["group"].as_str().unwrap();
        assert_ne!(group, other, "{e} belongs to a group of EXPORT_GROUPS");
        if groups.last() != Some(&group) {
            assert!(!groups.contains(&group), "the exports of {group} are not together");
            groups.push(group);
        }
    }
    assert_eq!(groups, EXPORT_GROUPS[..EXPORT_GROUPS.len() - 1].iter().map(|g| tr(g.0)).collect::<Vec<_>>());
    // The table names no export twice and none that is not offered.
    let listed: Vec<&str> = EXPORT_GROUPS.iter().flat_map(|g| g.1.iter().copied()).collect();
    for name in &listed {
        assert!(names.contains(name), "{name} is no export of the page");
        assert_eq!(listed.iter().filter(|n| n == &name).count(), 1, "{name}");
    }
}

#[test]
fn the_examples_are_shown_without_their_numbers() {
    assert_eq!(plain_title("4 · Conveyor with PLC"), "Conveyor with PLC");
    assert_eq!(plain_title("16. Office building"), "Office building");
    assert_eq!(plain_title("3D models"), "D models", "a number is taken off; no title of an example starts like this");
    assert_eq!(plain_title("Conveyor 2"), "Conveyor 2");
    let mut s = studio();
    for lang in Lang::ALL {
        openecraft_i18n::with_lang(lang, || {
            let examples = ok(&mut s, "examples", "");
            for (e, example) in examples.as_array().unwrap().iter().zip(sample::EXAMPLES) {
                let title = e["title"].as_str().unwrap();
                assert!(!title.is_empty() && tr(example.title).ends_with(title), "{lang:?}: {title}");
                assert!(title.starts_with(|c: char| c.is_alphabetic()), "{lang:?}: {title}");
            }
            let title = ok(&mut s, "state", "")["title"].as_str().unwrap().to_string();
            assert!(title.starts_with(|c: char| c.is_alphabetic()), "{lang:?}: {title}");
        });
    }
}

#[test]
fn an_example_is_the_same_project_every_time_it_is_opened() {
    // The page keeps the routing of an example by the text of its project.
    let mut s = studio();
    ok(&mut s, "open", "cabinet_lineup");
    let first = ok(&mut s, "project", "")["project"].clone();
    ok(&mut s, "open", "conveyor");
    assert_ne!(ok(&mut s, "project", "")["project"], first);
    ok(&mut s, "open", "cabinet_lineup");
    assert_eq!(ok(&mut s, "project", "")["project"], first);
}

/// Asks for the state until the project is loaded.
fn loaded(s: &mut Studio) {
    while ok(s, "state", "")["loading"] == true {
        std::thread::yield_now();
    }
}

#[test]
fn the_worker_of_the_page_searches_the_routing() {
    const EXAMPLE: &str = "cabinet_lineup";
    let mut s = studio();
    assert!(ok(&mut s, "state", "")["search"].is_null());
    let mut here = studio();
    ok(&mut here, "open", EXAMPLE);
    here.settle();
    assert!(!here.session.analysis.routing.items.is_empty());

    // With a worker the project waits for its routing instead of searching it.
    ok(&mut s, "worker", "on");
    ok(&mut s, "open", EXAMPLE);
    let state = ok(&mut s, "state", "");
    let search = state["search"].as_u64().unwrap();
    assert_eq!(state["loading"], true);
    assert!(s.call("report", "bom").get("error").is_some() && s.export("pdf").is_err(), "reports and exports wait for the analysis");
    let job = ok(&mut s, "project", "");
    assert_eq!((job["search"].as_u64(), job["lang"].as_str()), (Some(search), Some(openecraft_i18n::lang().code())));
    assert_eq!(job["example"], EXAMPLE, "the page has the routing of an unchanged example from its build");
    let routing = search_routing(job["project"].as_str().unwrap(), job["lang"].as_str().unwrap(), "").unwrap();
    // A routing from the build of the page is taken if it is of the project.
    let prebuilt = QueryDb::routing_for_any_language(&routing).unwrap();
    assert_eq!(search_routing(job["project"].as_str().unwrap(), job["lang"].as_str().unwrap(), &prebuilt).unwrap(), routing);
    let other = search_routing(&serde_json::to_string(&(sample::EXAMPLES.iter().find(|e| e.key == "conveyor").unwrap().build)()).unwrap(), "en", "").unwrap();
    assert_eq!(search_routing(job["project"].as_str().unwrap(), job["lang"].as_str().unwrap(), &other).unwrap(), routing);
    assert_eq!(search_routing(job["project"].as_str().unwrap(), job["lang"].as_str().unwrap(), "no routing").unwrap(), routing);
    assert_eq!(ok(&mut s, "routing", ""), Value::String(routing.clone()));
    // The answer to another search is dropped.
    ok(&mut s, "routed", &format!("{}\n{routing}", search + 7));
    assert_eq!(ok(&mut s, "state", "")["search"], search);
    ok(&mut s, "routed", &format!("{search}\n{routing}"));
    loaded(&mut s);
    assert!(ok(&mut s, "state", "")["search"].is_null());
    assert_eq!(s.session.analysis.routing, here.session.analysis.routing);
    assert!(s.export("pdf").is_ok());

    // A change of the language asks again; undo meanwhile asks for the project as it
    // is then, and a search that failed is made here.
    s.ask_worker();
    let asked = ok(&mut s, "state", "")["search"].as_u64().unwrap();
    assert!(asked > search);
    ok(&mut s, "undo", "");
    let again = ok(&mut s, "state", "")["search"].as_u64().unwrap();
    assert!(again > asked);
    ok(&mut s, "routed", &format!("{asked}\n{routing}"));
    assert_eq!(ok(&mut s, "state", "")["loading"], true);
    ok(&mut s, "routed", &format!("{again}\n"));
    loaded(&mut s);
    assert_eq!(s.session.analysis.routing, here.session.analysis.routing);
    assert!(search_routing("no project", "en", "").is_err() && search_routing(job["project"].as_str().unwrap(), "xx", "").is_err());

    // A console command does not wait for the worker.
    s.ask_worker();
    ok(&mut s, "run", "list_pages");
    assert_eq!(ok(&mut s, "state", "")["loading"], false);
    // A changed example is not the one of the build.
    ok(&mut s, "run", "set_project_languages --source en --targets de");
    assert!(ok(&mut s, "project", "")["example"].is_null());

    // Without the worker the project is analysed here again.
    ok(&mut s, "worker", "off");
    ok(&mut s, "open", EXAMPLE);
    assert!(ok(&mut s, "state", "")["search"].is_null());
    loaded(&mut s);
    assert_eq!(s.session.analysis.routing, here.session.analysis.routing);
}

#[test]
fn the_language_changes_generated_texts() {
    let mut s = studio();
    openecraft_i18n::with_lang(Lang::En, || {
        let english = ok(&mut s, "reports", "").to_string();
        let texts = ok(&mut s, "texts", "");
        assert_eq!(texts.as_object().unwrap().len(), crate::texts::TEXTS.len());
        assert!(s.call("language", "xx").get("error").is_some());
        let german = openecraft_i18n::with_lang(Lang::De, || ok(&mut s, "reports", "").to_string());
        assert_ne!(english, german);
    });
    assert_eq!(ok(&mut s, "languages", "").as_array().unwrap().len(), Lang::ALL.len());
}

#[test]
fn pages_tools_and_views_follow_the_page() {
    let mut s = studio();
    ok(&mut s, "page", "1");
    assert_eq!(s.session.page, 1);
    assert!(s.call("page", "x").get("error").is_some());
    ok(&mut s, "page", "9999");
    assert_eq!(s.session.page, 1, "an unknown page changes nothing");
    for (name, _) in SYMBOLS {
        ok(&mut s, "tool", name);
        assert_eq!(ok(&mut s, "state", "")["tool"], name);
        assert!(matches!(&s.editor.tool, Tool::Place(k) if openecraft_core::symbols::builtin(k).is_some()), "{name}");
    }
    ok(&mut s, "tool", "wire");
    assert_eq!(s.editor.tool, Tool::Wire);
    assert!(s.call("tool", "hammer").get("error").is_some());
    ok(&mut s, "view", "front");
    assert_eq!(ok(&mut s, "state", "")["view"], "front");
    let svg = ok(&mut s, "svg", "0");
    assert!(svg.as_str().unwrap().starts_with("<svg"));
}

#[test]
fn the_layout_view_switches_between_enclosures_rooms_and_the_site() {
    let mut s = studio();
    ok(&mut s, "open", "plant_buildings");
    s.settle();
    let state = ok(&mut s, "state", "");
    let places = state["places"].as_array().unwrap().clone();
    let room = places.iter().position(|p| p["room"] == true).expect("a room");
    let cabinet = places.iter().position(|p| p["room"] == false).expect("an enclosure");
    assert_eq!(state["site"], true);

    ok(&mut s, "place", &room.to_string());
    let state = ok(&mut s, "state", "");
    assert_eq!((&state["place"], &state["place_kind"], &state["view"]), (&json!(room), &json!("room"), &json!("3d")));
    ok(&mut s, "view", "front");
    assert_eq!(s.panel.view, View::Plan, "the drawing of a room is its floor plan");

    ok(&mut s, "view", "3d");
    ok(&mut s, "place", "site");
    let state = ok(&mut s, "state", "");
    assert_eq!((&state["place"], &state["place_kind"], &state["view"]), (&json!("site"), &json!("site"), &json!("3d")));
    ok(&mut s, "view", "front");
    assert_eq!((s.panel.site, s.panel.view), (true, View::Plan), "the drawing of the site is the site plan");

    ok(&mut s, "place", &cabinet.to_string());
    let state = ok(&mut s, "state", "");
    assert_eq!((&state["place"], &state["place_kind"]), (&json!(cabinet), &json!("enclosure")));
    ok(&mut s, "view", "front");
    assert_eq!(s.panel.view, View::Front);

    assert!(s.call("place", "999").get("error").is_some());
    // An example without rooms has no site to show.
    ok(&mut s, "open", "conveyor");
    s.settle();
    assert_eq!(ok(&mut s, "state", "")["site"], false);
    assert!(s.call("place", "site").get("error").is_some());
}

#[test]
fn typed_lines_are_split_at_blanks_outside_quotes() {
    assert_eq!(split_line("  a  --b \"c d\" 'e \"f\"' g''h ").unwrap(), ["a", "--b", "c d", "e \"f\"", "gh"]);
    assert_eq!(split_line("--text \"\"").unwrap(), ["--text", ""]);
    assert!(split_line("a \"b").is_err());
    assert!(split_line("   ").unwrap().is_empty());
}

#[test]
fn the_still_picture_of_the_page_is_the_first_sheet_of_the_demo() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let picture = std::fs::read_to_string(dir.join("sheet.svg")).unwrap().replace("\r\n", "\n");
    let sheet = crate::first_sheet();
    assert!(sheet.starts_with("<svg ") && sheet.len() < 60_000, "{} bytes", sheet.len());
    // The export lists the junctions of the wires in no fixed order.
    let sorted = |svg: &str| {
        let mut lines: Vec<String> = svg.trim_end().lines().map(String::from).collect();
        lines.sort();
        lines
    };
    assert!(sorted(&picture) == sorted(&sheet), "website/sheet.svg is not the page the demo opens with: cargo run -p openecraft-website -- sheet > website/sheet.svg");
    let html = std::fs::read_to_string(dir.join("index.html")).unwrap();
    assert!(html.contains("<img src=\"sheet.svg\"") && html.contains("rel=\"copy-file\" href=\"sheet.svg\""));
}

#[test]
fn following_a_cross_reference_opens_the_page_and_selects_the_counterpart() {
    let mut s = studio();
    let (page, sym) = s.session.prj.pages.iter().enumerate().skip(1).find_map(|(i, pg)| pg.symbols.first().map(|sy| (i, sy.id))).unwrap();
    s.goto(page, sym);
    assert_eq!(s.session.page, page);
    assert_eq!(s.editor.selection, [sym].into());
    s.goto(0, 0);
    assert_eq!(s.session.page, 0);
    assert!(s.editor.selection.is_empty(), "the page only");
    s.goto(s.session.prj.pages.len(), 0);
    assert_eq!(s.session.page, 0, "a page that does not exist is not opened");
}

#[test]
fn the_console_runs_the_meter_cabinet_wizard() {
    let mut s = studio();
    ok(&mut s, "open", "lamp_circuit");
    loaded(&mut s);
    let line = r#"generate_meter_cabinet --wizard '{"building": "two_family", "units": 2, "general": true, "operator": "de-stromnetz-berlin", "makers": {"protection": "Hager"}}'"#;
    let answer = ok(&mut s, "run", line);
    let answer: Value = serde_json::from_str(answer.as_str().unwrap()).unwrap();
    assert_eq!(answer["plan"]["meters"].as_array().unwrap().len(), 3);
    assert_eq!(s.session.prj.grid.operator, "de-stromnetz-berlin");
    assert!(!s.session.prj.layout.enclosures.is_empty());
    let rules = ok(&mut s, "run", "grid_requirements");
    assert!(rules.as_str().unwrap().contains("Stromnetz Berlin"));
}

#[test]
fn the_state_after_an_edit_equals_a_fresh_analysis() {
    let mut s = studio();
    let tag = s.session.index.sorted_tags().into_iter().find(|t| t.contains("-K")).cloned().expect("a contactor");
    s.run(&format!("rename_device --old {tag} --new=-K77")).unwrap();
    s.settle();
    let fresh = openecraft_core::analysis::Analysis::build(&s.session.prj);
    let state = ok(&mut s, "state", "");
    assert_eq!(state["connections"], fresh.connections.len());
    assert_eq!(state["wires"], fresh.wiring.len());
    let shown = s.session.analysis.issues.iter().filter(|i| !i.accepted).count();
    let mut checked = s.plugins.check(&s.session.prj, &fresh);
    checked.retain(|i| !i.accepted);
    assert_eq!(shown, checked.len());
}

#[test]
fn the_page_runs_the_simulation_of_the_demo_and_plays_its_scenarios() {
    let mut s = studio();
    assert_eq!(ok(&mut s, "state", "")["simulating"], false);
    assert!(s.call("operate", "-S3").get("error").is_some(), "nothing runs yet");
    ok(&mut s, "simulate", "");
    let state = ok(&mut s, "state", "");
    assert_eq!(state["simulating"], true);
    assert!(state["hint"].as_str().unwrap().starts_with("Simulation: click a push button"));
    let device = |sim: &Value, tag: &str| sim["devices"].as_array().unwrap().iter().find(|d| d["tag"].as_str().is_some_and(|t| t.ends_with(tag))).cloned().unwrap_or_else(|| panic!("no device {tag}"));
    let sim = ok(&mut s, "simulation", "");
    assert_eq!((sim["running"].as_bool(), sim["time"].as_str()), (Some(true), Some("0.0 s")));
    assert_eq!(sim["devices"][0]["operable"], true, "what a click operates comes first");
    let start = device(&sim, "-S3");
    assert_eq!((start["operable"].as_bool(), start["on"].as_bool(), start["state"].as_str()), (Some(true), Some(false), Some("Off")));
    assert!(sim["devices"].as_array().unwrap().iter().all(|d| !d["tag"].as_str().unwrap().ends_with("-T1")), "a power supply is neither operated nor a load");
    assert_eq!((device(&sim, "-M1")["operable"].as_bool(), device(&sim, "-M1")["state"].as_str()), (Some(false), Some("Off")));
    assert_eq!(sim["motions"][0]["name"], "Part");
    // The start button is clicked in the list; the time passes with the frames of the canvas.
    ok(&mut s, "operate", start["tag"].as_str().unwrap());
    for _ in 0..10 {
        s.simulation_frame(0.1, 0.0);
    }
    let sim = ok(&mut s, "simulation", "");
    assert_eq!(sim["time"], "1.0 s");
    assert_eq!((device(&sim, "-M1")["on"].as_bool(), device(&sim, "-M1")["state"].as_str()), (Some(true), Some("On")));
    assert_eq!(device(&sim, "-S3")["on"], false, "the push button was let go");
    assert!(sim["motions"][0]["position"].as_f64().unwrap() > 10.0, "the part travels");
    assert!(s.editor.read_only && s.editor.live.is_some(), "the page shows the simulation and cannot be edited");
    // A click on the stop button on the page.
    let (page, at) = s.session.prj.pages.iter().enumerate().find_map(|(i, p)| p.symbols.iter().find(|x| x.tag.ends_with("-S2")).map(|x| (i, x.pos))).expect("the stop button");
    s.show_page(page);
    s.simulation_click(at, false);
    s.simulation_frame(0.1, 0.0);
    assert_eq!(device(&ok(&mut s, "simulation", ""), "-M1")["on"], false);
    assert!(s.call("operate", "-M1").get("error").is_none() && s.message.contains("cannot be operated by hand"), "{}", s.message);
    assert!(s.call("operate", "-X99").get("error").is_some());
    // A scenario is played from rest and tells what it found.
    let names: Vec<&str> = sim["scenarios"].as_array().unwrap().iter().filter_map(|x| x["name"].as_str()).collect();
    assert_eq!(names, ["Start and stop", "Emergency stop", "Part ejected", "Part stuck"]);
    assert!(sim["scenarios"].as_array().unwrap().iter().all(|x| x["result"] == "" && x["message"] == x["description"]));
    ok(&mut s, "scenario", "Part ejected");
    let sim = ok(&mut s, "simulation", "");
    assert_eq!((sim["scenarios"][2]["result"].as_str(), sim["scenarios"][2]["message"].as_str()), (Some("passed"), Some("Passed")));
    assert_eq!(sim["scenarios"][0]["result"], "");
    assert_eq!(sim["motions"][0]["position"], 100.0);
    assert!(s.call("scenario", "Nothing").get("error").is_some());
    // A scenario that does not find what it expects tells its first failure.
    s.session.prj.test_edit().simulation.scenarios[0].steps.push(openecraft_core::model::simulation::Step::Expect { device: "-K1".into(), state: openecraft_core::model::simulation::Expected::On });
    s.settle();
    ok(&mut s, "scenario", "Start and stop");
    let sim = ok(&mut s, "simulation", "");
    assert_eq!(sim["scenarios"][0]["result"], "failed");
    assert!(sim["scenarios"][0]["message"].as_str().unwrap().contains("-K1"), "{}", sim["scenarios"][0]["message"]);
    // Another example ends the simulation, and so does the button.
    ok(&mut s, "open", "lamp_circuit");
    s.settle();
    assert_eq!(ok(&mut s, "state", "")["simulating"], false);
    s.simulation_frame(0.1, 0.0);
    assert!(!s.editor.read_only && s.editor.live.is_none());
    ok(&mut s, "simulate", "");
    ok(&mut s, "simulate", "");
    assert_eq!(ok(&mut s, "simulation", "")["running"], false);
}

#[test]
fn a_project_changed_by_a_command_is_simulated_from_rest_again() {
    let mut s = studio();
    ok(&mut s, "simulate", "");
    s.simulation_frame(0.5, 0.0);
    assert_eq!(ok(&mut s, "simulation", "")["time"], "0.5 s");
    ok(&mut s, "run", "set_plc_program --program \"Valve := Part_present;\"");
    s.simulation_frame(0.1, 0.0);
    assert_eq!(ok(&mut s, "simulation", "")["time"], "0.1 s");
    assert!(s.message.contains("starts at rest again"), "{}", s.message);
}
