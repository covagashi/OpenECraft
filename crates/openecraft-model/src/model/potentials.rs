//! Data of `crate::potentials` that the project file holds (see `docs/architecture.md`).


use serde::{Deserialize, Serialize};
use super::Project;
use openecraft_i18n::tr;

/// Colour and cross-section of wires whose net has no defined potential, and the wire
/// colour codes the project adds to those of IEC 60757.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct WireDefaults {
    pub color: String,
    pub cross_section: String,
    /// Colour codes of the project (`LBU` light blue, `DBU` dark blue), accepted wherever a
    /// wire colour is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<ColorCode>,
}

/// A wire colour code the project defines: its code (upper case letters), its name and the
/// colour it is drawn in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ColorCode {
    pub code: String,
    pub name: String,
    pub rgb: [u8; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PotentialDef {
    /// Potential name as on the potential connection points, e.g. `L1`.
    pub name: String,
    pub kind: PotentialKind,
    /// e.g. "400 V AC".
    pub voltage: String,
    /// Wire colour (IEC 60757 code, e.g. "BK", or one of [`WireDefaults::colors`]).
    pub color: String,
    /// e.g. "2.5 mm²".
    pub cross_section: String,
    pub description: String,
}

/// A connection class (`Control 24 V`, `Safety` …): the colour, cross-section and wire type
/// that the wires referring to it by name take unless set on the wire. Wires of one class
/// stay electrically separate; the class only gives values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ConnectionClass {
    pub name: String,
    /// Wire colour (IEC 60757 code, e.g. "BU").
    #[serde(skip_serializing_if = "String::is_empty")]
    pub color: String,
    /// e.g. "0.75 mm²".
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cross_section: String,
    /// Conductor construction / type, e.g. H07V-K.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wire_type: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum PotentialKind {
    /// Phase conductor.
    L,
    N,
    Pe,
    DcPlus,
    DcMinus,
    Signal,
    #[default]
    Other,
}

impl WireDefaults {
    pub fn is_default(&self) -> bool {
        *self == WireDefaults::default()
    }
}

impl PotentialKind {
    pub const ALL: [PotentialKind; 7] = [
        PotentialKind::L,
        PotentialKind::N,
        PotentialKind::Pe,
        PotentialKind::DcPlus,
        PotentialKind::DcMinus,
        PotentialKind::Signal,
        PotentialKind::Other,
    ];

    pub fn title(self) -> &'static str {
        match self {
            PotentialKind::L => tr("Phase (L)"),
            PotentialKind::N => tr("Neutral (N)"),
            PotentialKind::Pe => tr("Protective earth (PE)"),
            PotentialKind::DcPlus => tr("DC +"),
            PotentialKind::DcMinus => tr("DC -"),
            PotentialKind::Signal => tr("Signal"),
            PotentialKind::Other => tr("Other"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    /// IEC 60204-1 (machinery): power circuits black, DC control blue.
    Iec60204,
    /// IEC 60445 phase colours: L1 brown, L2 black, L3 grey.
    Iec60445,
}

impl Preset {
    pub const ALL: [Preset; 2] = [Preset::Iec60204, Preset::Iec60445];

    pub fn title(self) -> &'static str {
        match self {
            Preset::Iec60204 => tr("IEC 60204-1 (machinery: phases BK, DC control BU)"),
            Preset::Iec60445 => tr("IEC 60445 (phases BN, BK, GY)"),
        }
    }

    pub fn defs(self) -> Vec<PotentialDef> {
        let phases = match self {
            Preset::Iec60204 => ["BK", "BK", "BK"],
            Preset::Iec60445 => ["BN", "BK", "GY"],
        };
        let def = |name: &str, kind, voltage: &str, color: &str, cs: &str| PotentialDef {
            name: name.into(),
            kind,
            voltage: voltage.into(),
            color: color.into(),
            cross_section: cs.into(),
            description: String::new(),
        };
        vec![
            def("L1", PotentialKind::L, "400 V AC", phases[0], "2.5 mm²"),
            def("L2", PotentialKind::L, "400 V AC", phases[1], "2.5 mm²"),
            def("L3", PotentialKind::L, "400 V AC", phases[2], "2.5 mm²"),
            def("N", PotentialKind::N, "230 V AC", "BU", "2.5 mm²"),
            def("PE", PotentialKind::Pe, "", "GNYE", "2.5 mm²"),
            def("+24V", PotentialKind::DcPlus, "24 V DC", "BU", "0.75 mm²"),
            def("0V", PotentialKind::DcMinus, "24 V DC", "BU", "0.75 mm²"),
        ]
    }

    /// Default for wires without a defined potential (DC control circuits).
    pub fn wire_defaults(self) -> WireDefaults {
        WireDefaults { color: "BU".into(), cross_section: "0.75 mm²".into(), colors: Vec::new() }
    }
}

impl Project {
    pub fn potential(&self, name: &str) -> Option<&PotentialDef> {
        self.potentials.iter().find(|p| p.name == name)
    }

    /// The connection class `name`; none for an empty or unknown name.
    pub fn connection_class(&self, name: &str) -> Option<&ConnectionClass> {
        (!name.is_empty()).then(|| self.connection_classes.iter().find(|c| c.name == name)).flatten()
    }

    /// The locked pages whose wires or connection definition points refer to the class `name`:
    /// renaming or removing it would change them.
    pub fn class_released(&self, name: &str) -> super::released::Refusal {
        let uses = |pg: &&super::Page| pg.wires.iter().any(|w| w.class == name) || pg.conn_defs.iter().any(|c| c.class == name);
        super::released::Refusal::of(self, self.pages.iter().filter(uses).map(|pg| pg.id))
    }

    /// Gives the wires and connection definition points of class `from` the class `to`
    /// (none for an empty `to`), refused when that would change a released page
    /// ([`Project::class_released`]). Returns the number of wires changed.
    pub fn move_class_references(&mut self, from: &str, to: &str) -> Result<usize, String> {
        let released = self.class_released(from);
        if !released.is_empty() {
            return Err(released.refuse());
        }
        Ok(self.rename_class_references(from, to))
    }

    /// Gives the wires and connection definition points of class `from` the class `to`
    /// (none for an empty `to`), locked pages too. Returns the number of wires changed.
    pub fn rename_class_references(&mut self, from: &str, to: &str) -> usize {
        let mut n = 0;
        for pg in &mut self.pages {
            for w in pg.wires.iter_mut().filter(|w| w.class == from) {
                w.class = to.to_string();
                n += 1;
            }
            for c in pg.conn_defs.iter_mut().filter(|c| c.class == from) {
                c.class = to.to_string();
            }
        }
        n
    }

    /// Starts the potential definitions of a new project.
    pub fn apply_preset(&mut self, preset: Preset) {
        for d in preset.defs() {
            match self.potentials.iter_mut().find(|p| p.name == d.name) {
                Some(p) => *p = d,
                None => self.potentials.push(d),
            }
        }
        let colors = std::mem::take(&mut self.wire_defaults.colors);
        self.wire_defaults = WireDefaults { colors, ..preset.wire_defaults() };
    }

    /// A new, empty project with the default potential definitions.
    pub fn new_default() -> Project {
        let mut prj = Project::default();
        prj.apply_preset(Preset::Iec60204);
        prj
    }

    /// A new project of a user: [`Project::new_default`] with an ID of its own.
    pub fn new_with_id() -> Project {
        let mut prj = Project::new_default();
        prj.info.id = crate::uuid::v7();
        prj
    }

    /// The GUID of the object `id` in exchange files ([`crate::objectid::guid`]).
    pub fn guid(&self, id: u64) -> String {
        crate::objectid::guid(&self.info.id, id)
    }
}
