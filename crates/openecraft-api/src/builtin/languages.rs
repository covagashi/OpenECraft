//! Project language commands: source and target languages of the project texts and the
//! translation dictionary. Output per language: `export` with `language`.

use crate::params::{optional, param, Args, Kind};
use crate::{Ctx, Info, Plugin, Registry};
use super::{add_ctx_commands, info, CtxSpec};
use openecraft_core::model::Project;
use openecraft_core::translation::{self, normalize_code};
use openecraft_i18n::{tr_const, tr_fmt};
use serde_json::{json, Map, Value};

pub struct Languages;

impl Plugin for Languages {
    fn info(&self) -> Info {
        info("languages", tr_const!("Languages"), tr_const!("Project languages, dictionary and translations"))
    }

    fn register(&self, reg: &mut Registry) -> Result<(), String> {
        add_ctx_commands(reg, CTX_COMMANDS)
    }
}

/// The commands of the area, run through a [`Ctx`]: those that read take `ctx.project()`, the
/// others change the project as typed ops.
pub static CTX_COMMANDS: &[CtxSpec] = &[
    CtxSpec {
        name: "list_project_languages",
        help: tr_const!("Lists the source and target languages of the project texts with the number of untranslated lines"),
        params: &[],
        run: |c, a| list_languages(c.project(), a),
    },
    CtxSpec {
        name: "list_dictionary",
        help: tr_const!("Lists the translation dictionary of the project texts (source line and translations)"),
        params: &[
            optional("missing", Kind::Str, tr_const!("Only lines without a translation into this language")),
            optional("query", Kind::Str, tr_const!("Text in the line or a translation")),
        ],
        run: |c, a| list_dictionary(c.project(), a),
    },
    CtxSpec {
        name: "missing_words",
        help: tr_const!("Lists the lines of the project texts without a translation, for each target language, with the places they are used"),
        params: &[optional("language", Kind::Str, tr_const!("Target language code"))],
        run: |c, a| missing_words(c.project(), a),
    },
    CtxSpec {
        name: "take_system_translations",
        help: tr_const!("Copies the translations of the system dictionary into the project dictionary for the lines missing in a target language"),
        params: &[],
        run: |c, _| c.edit(|prj| {
            let taken = translation::take_system(prj);
            let mut v = list(prj)?;
            v["taken"] = taken.into();
            Ok(v)
        }),
    },
    CtxSpec {
        name: "set_project_languages",
        help: tr_const!("Sets the source language of the project texts and the target languages (ISO 639-1 codes)"),
        params: &[
            optional("source", Kind::Str, tr_const!("Language the project texts are written in, e.g. en")),
            optional("targets", Kind::Str, tr_const!("Target languages separated by commas or blanks, e.g. de, fr")),
        ],
        run: set_languages,
    },
    CtxSpec {
        name: "set_translation",
        help: tr_const!("Sets the translation of a line of the project texts (empty removes it)"),
        params: &[
            param("text", Kind::Str, tr_const!("Line in the source language")),
            param("language", Kind::Str, tr_const!("Target language code")),
            param("translation", Kind::Str, tr_const!("Translated line")),
        ],
        run: set_translation,
    },
    CtxSpec {
        name: "collect_texts",
        help: tr_const!("Adds all lines of the project texts to the dictionary, optionally removing entries no longer used"),
        params: &[optional("remove_unused", Kind::Bool, tr_const!("Also remove entries the project no longer uses"))],
        run: collect_texts,
    },
];

fn code(raw: &str) -> Result<String, String> {
    normalize_code(raw).ok_or_else(|| tr_fmt!("Not a language code: {}", raw))
}

pub fn list(prj: &Project) -> Result<Value, String> {
    let targets: Vec<Value> = prj
        .languages
        .targets
        .iter()
        .map(|l| json!({ "code": l, "untranslated": translation::missing(prj, l).len() }))
        .collect();
    Ok(json!({ "source": prj.languages.source, "targets": targets, "dictionary_entries": prj.languages.dictionary.len() }))
}

fn list_languages(prj: &Project, _: &Args) -> Result<Value, String> {
    list(prj)
}

fn set_languages(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let source = a.str("source").map(code).transpose()?;
        let targets = a.str("targets").map(|t| crate::builtin::common::words(t).into_iter().map(code).collect::<Result<Vec<_>, _>>()).transpose()?;
        if let Some(src) = source {
            prj.languages.source = src;
        }
        if let Some(mut t) = targets {
            t.dedup();
            prj.languages.targets = t;
        }
        let src = prj.languages.source.clone();
        prj.languages.targets.retain(|l| *l != src);
        list(prj)
    })
}

fn list_dictionary(prj: &Project, a: &Args) -> Result<Value, String> {
    let missing = a.str("missing").map(code).transpose()?;
    let query = a.str("query").unwrap_or_default().to_lowercase();
    let entries: Vec<Value> = prj
        .languages
        .dictionary
        .iter()
        .filter(|(line, t)| query.is_empty() || line.to_lowercase().contains(&query) || t.values().any(|v| v.to_lowercase().contains(&query)))
        .filter(|(line, _)| missing.as_ref().is_none_or(|l| prj.languages.lookup(line, l).is_none()))
        .map(|(line, t)| {
            let translations: Map<String, Value> = t.iter().map(|(k, v)| (k.clone(), Value::String(v.clone()))).collect();
            json!({ "text": line, "translations": translations })
        })
        .collect();
    Ok(Value::Array(entries))
}

/// The missing-word query of each target language (or of `language`).
fn missing_words(prj: &Project, a: &Args) -> Result<Value, String> {
    let only = a.str("language").map(code).transpose()?;
    let langs = prj.languages.targets.iter().filter(|l| only.as_ref().is_none_or(|o| o == *l));
    Ok(Value::Array(
        langs
            .map(|l| {
                let words: Vec<Value> = translation::missing_words(prj, l)
                    .into_iter()
                    .map(|m| json!({ "text": m.text, "system": m.system, "places": m.places.iter().map(|p| json!({ "kind": p.kind, "page": p.page, "object": p.object, "field": p.field })).collect::<Vec<_>>() }))
                    .collect();
                json!({ "language": l, "words": words })
            })
            .collect(),
    ))
}

fn set_translation(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let lang = code(a.req("language"))?;
        if lang == prj.languages.source {
            return Err(tr_fmt!("{} is the source language", lang));
        }
        if !prj.languages.targets.contains(&lang) {
            prj.languages.targets.push(lang.clone());
        }
        translation::set(prj, a.req("text"), &lang, a.req("translation"));
        list(prj)
    })
}

fn collect_texts(ctx: &mut Ctx, a: &Args) -> Result<Value, String> {
    ctx.edit(|prj| {
        let added = translation::collect(prj);
        let removed = if a.flag("remove_unused") { translation::remove_unused(prj) } else { 0 };
        let mut v = list(prj)?;
        v["added"] = added.into();
        v["removed"] = removed.into();
        Ok(v)
    })
}

#[cfg(test)]
mod tests;
