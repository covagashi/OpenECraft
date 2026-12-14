//! Data of `crate::properties` that the project file holds (see `docs/architecture.md`).


use super::functions::FunctionDef;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Property values of an object, keyed by property key (with index).
pub type Values = BTreeMap<String, String>;

/// Whether property definitions a macro carries are taken over into a project that
/// lacks them when the macro is inserted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AcceptProperties {
    /// The editor asks; the command line and MCP take them over.
    #[default]
    Ask,
    Always,
    Never,
}

impl AcceptProperties {
    pub const ALL: [AcceptProperties; 3] = [AcceptProperties::Ask, AcceptProperties::Always, AcceptProperties::Never];

    /// Name in settings and on the command line.
    pub fn key(self) -> &'static str {
        match self {
            AcceptProperties::Ask => "ask",
            AcceptProperties::Always => "always",
            AcceptProperties::Never => "never",
        }
    }

    pub fn from_key(key: &str) -> Option<AcceptProperties> {
        AcceptProperties::ALL.into_iter().find(|a| a.key() == key.trim())
    }

    pub fn is_default(&self) -> bool {
        *self == AcceptProperties::Ask
    }
}

/// User defined properties, function definitions and placement schemes of a
/// project; also the format of a property library file shared between projects.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Library {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub properties: Vec<PropDef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<FunctionDef>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub schemes: Vec<super::props::Scheme>,
    /// The scheme a symbol variant (library key) gets when it is placed without one.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub symbol_schemes: std::collections::BTreeMap<String, String>,
    /// Values set for the whole project by value key: the level of the resolution chain
    /// between the part and the definition's own default (`Origin::Project`).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub project_defaults: Values,
    /// The global replacement tables of the formats (`replace(value, "name")`): the library's,
    /// so they travel with the property library file (export and import).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub replacements: Vec<ReplacementTable>,
    /// The replacement tables of this project alone, asked before the global ones; like
    /// `project_defaults` they stay out of the library file.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub project_replacements: Vec<ReplacementTable>,
}

/// A table that maps values to other texts, such as `PE` to `green-yellow`, for the
/// function `replace` of the format language (`block_format::tables`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ReplacementTable {
    pub name: String,
    pub entries: Vec<Replacement>,
    /// A value the table does not list is asked of the global table of the same name
    /// (the next level) instead of staying as it is. Only a project table has a next level.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fallback: bool,
}

/// One entry of a replacement table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Replacement {
    /// The value that is replaced.
    pub value: String,
    /// The text that replaces it.
    pub text: String,
}

/// Definition of a property.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PropDef {
    /// Permanent identity; 0 = not assigned yet (files before format 3).
    #[serde(skip_serializing_if = "PropId::is_none")]
    pub id: PropId,
    pub key: String,
    /// English name of a built-in property, the name of a user defined one.
    pub name: String,
    pub class: ObjectClass,
    pub group: Group,
    #[serde(rename = "type")]
    pub ty: DataType,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// Values of a selection list.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<String>,
    /// Number of indices (`key[1]` … `key[n]`); 0 = a single value.
    #[serde(skip_serializing_if = "crate::model::is_zero")]
    pub indices: u16,
    /// Value while none is set.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub default: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Object classes the property applies to; empty = `class` alone.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<ObjectClass>,
    /// Unit group key of `crate::units` (`UnitGroup::key`): quantities are parsed in it and stored in SI.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit_group: String,
    /// Name shown instead of `name` while not empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub display_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Bounds>,
    /// Regular expression a value has to match.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pattern: String,
    #[serde(skip_serializing_if = "Protection::is_none")]
    pub protection: Protection,
    /// Levels at which a value may be set, keys of `properties::OverrideLevel`
    /// (`project`, `function`, `object`); empty = every level.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub override_levels: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub deprecated: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub inherit_from_region: bool,
    /// Values are texts of the project in its source language, translated by the dictionary
    /// (`crate::translation`): in the missing-word query and in output of another language.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub translate: bool,
    #[serde(skip)]
    pub builtin: bool,
    /// The format that computes the value of a block property (roadmap 2.7); empty = a
    /// stored property.
    #[serde(skip_serializing_if = "FormatDef::is_empty")]
    pub format: FormatDef,
    /// Computed or taken from the model, cannot be changed.
    #[serde(skip)]
    pub read_only: bool,
    /// Taken from a field of the model, which is changed instead of a stored value.
    #[serde(skip)]
    pub field: bool,
    /// Property of the same object read while no value is set.
    #[serde(skip)]
    pub fallback: String,
    /// A setting of the project, resolved through the outer levels as well (`crate::settings`).
    #[serde(skip)]
    pub setting: bool,
    /// Fields this version does not know, kept as they were read.
    #[serde(flatten, skip_serializing_if = "crate::model::extra::Extra::is_empty")]
    pub extra: crate::model::extra::Extra,
}

/// The format of a block property: its text in the format language and the properties
/// its names are bound to, so that renaming a property keeps the format's meaning
/// (`block_format`). Plain data: the model does not know the language.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormatDef {
    /// Version of the language the text was written for (`format_lang::LANGUAGE_VERSION`).
    pub version: u32,
    pub text: String,
    /// The names of the text that stand for a property, by byte range.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bindings: Vec<Binding>,
}

impl FormatDef {
    /// No format: the property is stored.
    pub fn is_empty(&self) -> bool {
        self.text.trim().is_empty()
    }
}

/// A name in the text of a format (`start..end`, bytes) and the property it stands for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub start: usize,
    pub end: usize,
    pub id: PropId,
}

/// Permanent identity of a property definition. 0 = none; 1..[`PropId::FIRST_CUSTOM`]
/// are the built-in properties (fixed, in the order of `properties::builtin`); a
/// custom one has the number of the client that defined it in the upper half.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PropId(pub u32);

impl PropId {
    pub const FIRST_CUSTOM: u32 = 1 << 16;

    pub fn is_none(&self) -> bool {
        self.0 == 0
    }

    pub fn is_builtin(&self) -> bool {
        self.0 != 0 && self.0 < Self::FIRST_CUSTOM
    }
}

/// Limits of a number property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bounds {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

/// Who may change the values of a property.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protection {
    #[default]
    None,
    ReadOnly,
    Locked,
    #[serde(other)]
    Unknown,
}

impl Protection {
    pub fn is_none(&self) -> bool {
        *self == Protection::None
    }
}

/// Group of properties in the property editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Group {
    #[default]
    General,
    Customer,
    Structure,
    Commercial,
    Electrical,
    Control,
    Contacts,
    Protection,
    Motor,
    Drive,
    Sensor,
    Signal,
    PowerSupply,
    Plc,
    Mechanical,
    Environment,
    Safety,
    Communication,
    Fluid,
    Process,
    Maintenance,
    Documentation,
    Supplementary,
    /// User defined properties without a group of their own.
    User,
}

/// A type this version does not know (a newer file) is read as `Text`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize)]
pub enum DataType {
    #[default]
    Text,
    MultiLine,
    Integer,
    Real,
    Bool,
    /// One of the definition's choices.
    Choice,
    /// `YYYY-MM-DD`.
    Date,
    /// File name or URL.
    Link,
    /// `YYYY-MM-DDTHH:MM`.
    DateTime,
    /// Text in several languages.
    MultiText,
    /// A number with a unit of `unit_group`.
    Quantity,
}

impl<'de> Deserialize<'de> for DataType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let name = String::deserialize(d)?;
        Ok(match name.as_str() {
            "MultiLine" => DataType::MultiLine,
            "Integer" => DataType::Integer,
            "Real" | "Decimal" => DataType::Real,
            "Bool" => DataType::Bool,
            "Choice" => DataType::Choice,
            "Date" => DataType::Date,
            "Link" => DataType::Link,
            "DateTime" => DataType::DateTime,
            "MultiText" => DataType::MultiText,
            "Quantity" => DataType::Quantity,
            _ => DataType::Text,
        })
    }
}

/// The kind of object a property belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ObjectClass {
    Project,
    Page,
    #[default]
    Device,
    /// A single function (placed symbol) of a device.
    Function,
    /// Functions that are terminals.
    Terminal,
    /// Functions that are PLC connection points.
    PlcPoint,
    Cable,
    /// Part data (read only; shown for devices through their assigned parts).
    Part,
}
