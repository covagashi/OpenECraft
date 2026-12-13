//! Prompts for AI assistants: frequent tasks written as requests, with the project's
//! own words (page names) filled in. The editor offers them as `/name` in the AI
//! assistant, MCP clients as prompts.

use crate::params::{optional, param, Args, Kind};
use crate::{Info, Plugin, Registry};
use super::info;
use openecraft_core::model::Project;
use openecraft_i18n::{tr_const, tr_fmt};

pub struct Prompts;

impl Plugin for Prompts {
    fn info(&self) -> Info {
        info("assistant_prompts", tr_const!("Prompts"), tr_const!("Frequent tasks for AI assistants: review the project, fix its errors, explain a page, draw a circuit"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        reg.prompt("review_project", tr_const!("Review the project"), tr_const!("Checks the project and explains its errors and warnings"), Vec::new(), review);
        reg.prompt("fix_errors", tr_const!("Fix the errors"), tr_const!("Fixes the errors of the project check one after the other"), Vec::new(), fix);
        reg.prompt(
            "explain_page",
            tr_const!("Explain a page"),
            tr_const!("Explains the circuits and devices of a page"),
            vec![param("page", Kind::Str, tr_const!("Name of the page"))],
            explain,
        );
        reg.prompt(
            "draw_circuit",
            tr_const!("Draw a circuit"),
            tr_const!("Draws a circuit from a description on a new page"),
            vec![param("description", Kind::Str, tr_const!("What the circuit is to do, e.g. a motor starter with overload relay"))],
            draw,
        );
        reg.prompt(
            "suggest_parts",
            tr_const!("Suggest parts"),
            tr_const!("Suggests parts for the devices that have none"),
            vec![optional("manufacturer", Kind::Str, tr_const!("Manufacturer to prefer"))],
            parts,
        );
        Ok(())
    }
}

fn review(prj: &Project, _: &Args) -> Result<String, String> {
    Ok(format!(
        "Check the project \"{}\" (tool check) and explain its errors and warnings, the most important first: what each one means for the plant and how to fix it. Change nothing.",
        prj.info.name
    ))
}

fn fix(_: &Project, _: &Args) -> Result<String, String> {
    Ok("Run the project check and fix its errors one after the other with the tools. Say in one sentence what you changed for each error, leave out what you cannot fix safely and run the check again at the end.".into())
}

fn explain(prj: &Project, a: &Args) -> Result<String, String> {
    let page = a.req("page").trim();
    let known = prj.pages.iter().any(|p| p.name == page || openecraft_core::structure::page_full_name(p) == page);
    if !known {
        return Err(crate::coded(crate::ErrorKind::NotFound, tr_fmt!("Unknown page: {}", page)));
    }
    Ok(format!("Explain page {page} of the project: read it (get_page), name its circuits and devices and describe how they work together. Change nothing."))
}

fn draw(_: &Project, a: &Args) -> Result<String, String> {
    Ok(format!(
        "Draw this circuit on a new page of the project: {}. Use the symbols of the library (list_symbols), place them on the grid, connect them, give the devices tags following IEC 81346 and run the project check at the end.",
        a.req("description").trim()
    ))
}

fn parts(_: &Project, a: &Args) -> Result<String, String> {
    let prefer = a.str("manufacturer").map(|m| format!(" Prefer parts of {}.", m.trim())).unwrap_or_default();
    Ok(format!("List the devices of the project without a part and suggest a part for each from the catalog (parts_search).{prefer} Assign none before I agree."))
}
