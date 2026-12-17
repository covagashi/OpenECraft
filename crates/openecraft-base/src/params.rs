//! Typed parameters of commands: checked against JSON arguments, described as JSON
//! schema (MCP) and parsed from the command line. Shared by the built-in tools of the
//! command line and the commands of plugins.

use openecraft_i18n::{tr, tr_fmt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::borrow::Cow;

/// A text of the API: `Borrowed` texts are English catalog entries (`tr_const!`) and
/// shown translated, `Owned` texts (from external plugins) are shown as they are.
pub type Text = Cow<'static, str>;

/// The text in the current language.
pub fn text(t: &Text) -> &str {
    match t {
        Cow::Borrowed(s) => tr(s),
        Cow::Owned(s) => s,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Str,
    Int,
    Num,
    Bool,
    /// List of item ids.
    Ids,
    /// List of `[x, y]` points in mm.
    Points,
    /// JSON object.
    Object,
    /// JSON array.
    List,
}

impl Kind {
    /// Placeholder of a value in help texts.
    pub fn hint(self) -> &'static str {
        match self {
            Kind::Str => "<text>",
            Kind::Int | Kind::Num => "<number>",
            Kind::Bool => "[true|false]",
            Kind::Ids => "<id,id,…>",
            Kind::Points => "<x,y x,y …>",
            Kind::Object => "<json>",
            Kind::List => "<[json,…]>",
        }
    }

    pub fn fits(self, v: &Value) -> bool {
        let point = |p: &Value| p.as_array().is_some_and(|a| a.len() == 2 && a.iter().all(Value::is_number));
        match self {
            Kind::Str => v.is_string(),
            // Clients written in JavaScript send 90 as 90.0.
            Kind::Int => integer(v).is_some(),
            Kind::Num => v.is_number(),
            Kind::Bool => v.is_boolean(),
            Kind::Ids => v.as_array().is_some_and(|a| a.iter().all(|id| integer(id).is_some_and(|i| i >= 0))),
            Kind::Points => v.as_array().is_some_and(|a| a.iter().all(point)),
            Kind::Object => v.is_object(),
            Kind::List => v.is_array(),
        }
    }

    /// Value typed on the command line or into a form; `None` if it does not fit.
    pub fn parse(self, raw: &str) -> Option<Value> {
        match self {
            Kind::Str => Some(Value::String(raw.into())),
            Kind::Int => raw.trim().parse::<i64>().ok().map(Value::from),
            Kind::Num => raw.trim().parse::<f64>().ok().map(Value::from),
            Kind::Bool => match raw.trim().to_ascii_lowercase().as_str() {
                "true" | "yes" | "1" => Some(Value::Bool(true)),
                "false" | "no" | "0" => Some(Value::Bool(false)),
                _ => None,
            },
            // `1,2,3` as well as `[1,2,3]`.
            Kind::Ids if !raw.trim_start().starts_with('[') => {
                raw.split(',').map(|s| s.trim().parse::<u64>().ok().map(Value::from)).collect::<Option<Vec<_>>>().map(Value::Array)
            }
            // `x,y x,y …` as well as `[[x,y],…]`.
            Kind::Points if !raw.trim_start().starts_with('[') => raw
                .split_whitespace()
                .map(|pt| {
                    let (x, y) = pt.split_once(',')?;
                    Some(json!([x.trim().parse::<f64>().ok()?, y.trim().parse::<f64>().ok()?]))
                })
                .collect::<Option<Vec<_>>>()
                .map(Value::Array),
            _ => serde_json::from_str(raw).ok().filter(|v| self.fits(v)),
        }
    }
}

/// An integer, also written as a number without fraction (`90.0`).
fn integer(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_u64().and_then(|u| i64::try_from(u).ok())).or_else(|| {
        v.as_f64().filter(|f| f.fract() == 0.0 && f.abs() < 9.0e15).map(|f| f as i64)
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Param {
    pub name: Text,
    pub kind: Kind,
    #[serde(default = "yes")]
    pub required: bool,
    #[serde(default)]
    pub help: Text,
    /// The values a text parameter may take, when they are a fixed set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub values: Option<Values>,
    /// The smallest and largest value of a number parameter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maximum: Option<i64>,
    /// The value used when the parameter is left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default: Option<Value>,
}

/// The fixed set of values of a text parameter: named in the code, or read from
/// the JSON of an external plugin.
#[derive(Clone, Debug, PartialEq)]
pub enum Values {
    Static(&'static [&'static str]),
    Owned(Vec<String>),
}

impl Values {
    pub fn list(&self) -> Vec<&str> {
        match self {
            Values::Static(values) => values.to_vec(),
            Values::Owned(values) => values.iter().map(String::as_str).collect(),
        }
    }

    /// Whether `value` is one of them, as the `from_key` of the enums reads it (any case, spaces around it).
    pub fn contains(&self, value: &str) -> bool {
        self.list().iter().any(|v| v.eq_ignore_ascii_case(value.trim()))
    }
}

impl Serialize for Values {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.list().serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Values {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Values, D::Error> {
        Vec::<String>::deserialize(deserializer).map(Values::Owned)
    }
}

impl Param {
    /// The range of a number parameter.
    pub const fn range(mut self, minimum: i64, maximum: i64) -> Param {
        self.minimum = Some(minimum);
        self.maximum = Some(maximum);
        self
    }

    /// The value used when the parameter is left out.
    pub fn default(mut self, value: Value) -> Param {
        self.default = Some(value);
        self
    }
}

/// The keys of the enum `$t` in the order of its `ALL` (`key` is a `const fn`), for the values of a
/// parameter ([`param_values`]): a new variant is a new value without a list to keep.
#[macro_export]
macro_rules! enum_keys {
    ($t:ty) => {{
        let mut keys = [""; <$t>::ALL.len()];
        let mut i = 0;
        while i < keys.len() {
            keys[i] = <$t>::ALL[i].key();
            i += 1;
        }
        keys
    }};
}

fn yes() -> bool {
    true
}

pub const fn param(name: &'static str, kind: Kind, help: &'static str) -> Param {
    Param {
        name: Cow::Borrowed(name),
        kind,
        required: true,
        help: Cow::Borrowed(help),
        values: None,
        minimum: None,
        maximum: None,
        default: None,
    }
}

/// A required text parameter with a fixed set of values.
pub const fn param_values(name: &'static str, help: &'static str, values: &'static [&'static str]) -> Param {
    Param {
        name: Cow::Borrowed(name),
        kind: Kind::Str,
        required: true,
        help: Cow::Borrowed(help),
        values: Some(Values::Static(values)),
        minimum: None,
        maximum: None,
        default: None,
    }
}

/// An optional text parameter with a fixed set of values.
pub const fn optional_values(name: &'static str, help: &'static str, values: &'static [&'static str]) -> Param {
    Param {
        name: Cow::Borrowed(name),
        kind: Kind::Str,
        required: false,
        help: Cow::Borrowed(help),
        values: Some(Values::Static(values)),
        minimum: None,
        maximum: None,
        default: None,
    }
}

pub const fn optional(name: &'static str, kind: Kind, help: &'static str) -> Param {
    Param {
        name: Cow::Borrowed(name),
        kind,
        required: false,
        help: Cow::Borrowed(help),
        values: None,
        minimum: None,
        maximum: None,
        default: None,
    }
}

/// The JSON type of a value, for error messages.
fn type_name(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

impl Kind {
    /// The JSON type a value of this kind has, for schemas and error messages.
    pub fn type_name(self) -> &'static str {
        match self {
            Kind::Str => "string",
            Kind::Int => "integer",
            Kind::Num => "number",
            Kind::Bool => "boolean",
            Kind::Ids | Kind::Points | Kind::List => "array",
            Kind::Object => "object",
        }
    }
}

/// Checks JSON arguments against the parameters: no unknown ones (`not_found`), all required ones,
/// each of the declared type, value set and range. An optional parameter may be left out or null.
pub fn check(params: &[Param], values: &Map<String, Value>) -> Result<(), String> {
    for name in values.keys() {
        if !params.iter().any(|p| p.name == name.as_str()) {
            let known: Vec<&str> = params.iter().map(|p| p.name.as_ref()).collect();
            return Err(crate::error_kind::coded(
                crate::error_kind::ErrorKind::NotFound,
                tr_fmt!("Unknown parameter: {} (known: {})", name, known.join(", ")),
            ));
        }
    }
    for p in params {
        match values.get(p.name.as_ref()) {
            None | Some(Value::Null) if p.required => {
                return Err(tr_fmt!("Missing parameter: {} ({})", p.name, p.kind.type_name()));
            }
            None | Some(Value::Null) => {}
            Some(v) if !p.kind.fits(v) => {
                return Err(tr_fmt!("Parameter {} must be {} (got {})", p.name, p.kind.type_name(), type_name(v)));
            }
            Some(v) => {
                if let (Some(allowed), Some(given)) = (&p.values, v.as_str()) {
                    if !allowed.contains(given) {
                        return Err(crate::error_kind::coded(
                            crate::error_kind::ErrorKind::NotFound,
                            tr_fmt!("Parameter {} must be one of {} (got {})", p.name, allowed.list().join(", "), given),
                        ));
                    }
                }
                if let Some(n) = v.as_f64() {
                    let below = p.minimum.is_some_and(|min| n < min as f64);
                    let above = p.maximum.is_some_and(|max| n > max as f64);
                    if below || above {
                        return Err(crate::error_kind::coded(
                            crate::error_kind::ErrorKind::OutOfRange,
                            tr_fmt!(
                                "Parameter {} must be between {} and {} (got {})",
                                p.name,
                                p.minimum.unwrap_or(i64::MIN),
                                p.maximum.unwrap_or(i64::MAX),
                                n
                            ),
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

/// JSON schema of the parameters (MCP `inputSchema`). An optional parameter may be sent as null
/// ([`check`]), but its schema names the one type: not every provider takes a list of types (Gemini).
pub fn schema(params: &[Param]) -> Value {
    let mut props = Map::new();
    for p in params {
        let mut s = match p.kind {
            Kind::Str => json!({ "type": "string" }),
            Kind::Int => json!({ "type": "integer" }),
            Kind::Num => json!({ "type": "number" }),
            Kind::Bool => json!({ "type": "boolean" }),
            Kind::Ids => json!({ "type": "array", "items": { "type": "integer", "minimum": 0 } }),
            Kind::Points => json!({
                "type": "array",
                "items": { "type": "array", "items": { "type": "number" }, "minItems": 2, "maxItems": 2 }
            }),
            Kind::Object => json!({ "type": "object" }),
            Kind::List => json!({ "type": "array", "items": {} }),
        };
        if let Some(values) = &p.values {
            s["enum"] = json!(values.list());
        }
        if let Some(minimum) = p.minimum {
            s["minimum"] = json!(minimum);
        }
        if let Some(maximum) = p.maximum {
            s["maximum"] = json!(maximum);
        }
        if let Some(default) = &p.default {
            s["default"] = default.clone();
        }
        s["description"] = p.help.as_ref().into();
        props.insert(p.name.to_string(), s);
    }
    let required: Vec<&str> = params.iter().filter(|p| p.required).map(|p| p.name.as_ref()).collect();
    json!({ "type": "object", "properties": props, "required": required, "additionalProperties": false })
}

/// Arguments from the command line: `--json` first, then `--name value` pairs
/// converted to the parameter's type.
pub fn from_cli(params: &[Param], json: Option<&str>, pairs: &[(String, Option<String>)]) -> Result<Map<String, Value>, String> {
    let mut out = match json {
        Some(text) => match serde_json::from_str(text) {
            Ok(Value::Object(map)) => map,
            _ => return Err(tr("--json needs a JSON object").to_string()),
        },
        None => Map::new(),
    };
    for (name, raw) in pairs {
        let p = params.iter().find(|p| p.name == name.as_str()).ok_or_else(|| crate::error_kind::coded(crate::error_kind::ErrorKind::NotFound, tr_fmt!("Unknown parameter: {}", name)))?;
        let value = match (p.kind, raw) {
            (Kind::Bool, None) => Value::Bool(true),
            (_, None) => return Err(tr_fmt!("Missing value for --{}", name)),
            (kind, Some(raw)) => kind
                .parse(raw)
                .ok_or_else(|| tr_fmt!("Parameter {} must be {} (got {})", name, kind.type_name(), "text"))?,
        };
        out.insert(name.clone(), value);
    }
    Ok(out)
}

/// A word of a command line (see [`cli_words`]).
#[derive(Clone, Debug, PartialEq)]
pub enum CliWord {
    Plain(String),
    /// `--name value`, `--name=value` or `--name`: the name as written, without dashes.
    Pair(String, Option<String>),
}

/// The words of a command line in their order: plain words and `--name value` pairs.
/// A value may start with a single dash (device tags like -K1), not with two. The
/// names of `flags` never take the next word as their value; the names of `short`
/// are options with a single dash as well (`-p file`).
pub fn cli_words(argv: &[String], flags: &[&str], short: &[&str]) -> Vec<CliWord> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < argv.len() {
        let arg = &argv[i];
        i += 1;
        let Some(name) = arg.strip_prefix("--").or_else(|| arg.strip_prefix('-').filter(|n| short.contains(n))) else {
            out.push(CliWord::Plain(arg.clone()));
            continue;
        };
        let (name, mut value) = match name.split_once('=') {
            Some((n, v)) => (n.to_string(), Some(v.to_string())),
            None => (name.to_string(), None),
        };
        if value.is_none() && !flags.contains(&name.as_str()) && i < argv.len() && !argv[i].starts_with("--") {
            value = Some(argv[i].clone());
            i += 1;
        }
        out.push(CliWord::Pair(name, value));
    }
    out
}

/// Typed access to checked arguments.
pub struct Args<'a>(pub &'a Map<String, Value>);

impl Args<'_> {
    pub fn str(&self, name: &str) -> Option<&str> {
        self.0.get(name).and_then(Value::as_str)
    }

    /// A parameter the command declared as required.
    pub fn req(&self, name: &str) -> &str {
        self.str(name).unwrap_or_default()
    }

    pub fn num(&self, name: &str) -> Option<f32> {
        self.0.get(name).and_then(Value::as_f64).map(|v| v as f32)
    }

    /// A number with the precision of `f64` (geographic coordinates).
    pub fn real(&self, name: &str) -> Option<f64> {
        self.0.get(name).and_then(Value::as_f64)
    }

    pub fn int(&self, name: &str) -> Option<i64> {
        self.0.get(name).and_then(integer)
    }

    pub fn flag(&self, name: &str) -> bool {
        self.0.get(name).and_then(Value::as_bool).unwrap_or(false)
    }

    pub fn ids(&self, name: &str) -> Vec<u64> {
        self.0.get(name).and_then(Value::as_array).map(|a| a.iter().filter_map(|v| integer(v).and_then(|i| u64::try_from(i).ok())).collect()).unwrap_or_default()
    }

    pub fn points(&self, name: &str) -> Vec<[f32; 2]> {
        let pt = |v: &Value| Some([v.get(0)?.as_f64()? as f32, v.get(1)?.as_f64()? as f32]);
        self.0.get(name).and_then(Value::as_array).map(|a| a.iter().filter_map(pt).collect()).unwrap_or_default()
    }

    pub fn value(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }
}

#[cfg(test)]
mod tests;
