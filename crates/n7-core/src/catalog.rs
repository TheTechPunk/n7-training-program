//! Flag catalog, UI entries, rules and other bundled data.
//!
//! Everything is compiled into the binary (`include_str!`) so the portable exe needs no
//! side files. `data/me1_import_flags.json` is the source of truth for plot IDs.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Result};

pub const FLAGS_JSON: &str = include_str!("../../../data/me1_import_flags.json");
pub const STATS_JSON: &str = include_str!("../../../data/me1_choice_stats.json");
pub const BASELINE_JSON: &str = include_str!("../../../data/end_game_baseline.json");
pub const CLASSES_JSON: &str = include_str!("../../../data/me1_le_classes.json");
pub const ENTRIES_JSON: &str = include_str!("../../../data/ui_entries.json");
pub const RULES_JSON: &str = include_str!("../../../data/rules.json");
pub const MINOR_JSON: &str = include_str!("../../../data/minor_carryovers.json");

/// Bools to set and clear plus ints to write for one option.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Effect {
    #[serde(default)]
    pub set: Vec<usize>,
    #[serde(default)]
    pub clear: Vec<usize>,
    #[serde(default, alias = "write_int", alias = "int")]
    pub ints: BTreeMap<String, i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decision {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub tier: String,
    /// Options for multi-choice decisions; empty for a plain bool decision.
    #[serde(default)]
    pub options: BTreeMap<String, Effect>,
    /// Plain bool decisions.
    #[serde(default)]
    pub bool: Option<usize>,
    #[serde(default)]
    pub me2: Value,
    #[serde(default)]
    pub light: String,
    #[serde(default)]
    pub full: String,
}

#[derive(Clone, Debug, Deserialize)]
struct RawCatalog {
    decisions: Vec<Decision>,
    parents: BTreeMap<String, Value>,
    end_state: Value,
    identity: Vec<Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EndState {
    pub set: Vec<usize>,
    pub clear: Vec<usize>,
    pub ints: BTreeMap<usize, i32>,
    pub le_only: Vec<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Baseline {
    pub bool_groups: BTreeMap<String, Vec<usize>>,
    pub ints: BTreeMap<String, i32>,
    pub floats: BTreeMap<String, f32>,
    pub game_options: Vec<i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClassTemplate {
    pub player_class: crate::format::Class,
    pub localized_class_name: i32,
    pub auto_levelup_template_id: i32,
    pub simple_talents: Vec<crate::format::le_data::SimpleTalent>,
    pub complex_talents: Vec<crate::format::le_data::ComplexTalent>,
    pub armor: crate::format::le_data::Item,
    pub omni_tool: crate::format::le_data::Item,
    pub bio_amp: crate::format::le_data::Item,
    pub bonus_talents: Vec<i32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MinorFlag {
    pub key: String,
    pub label: String,
    pub group: String,
    /// Plot bool, or `int:N` for an int counter.
    pub id: usize,
    #[serde(default)]
    pub int: bool,
    #[serde(default)]
    pub default: i32,
    #[serde(default)]
    pub me2: Option<usize>,
    #[serde(default)]
    pub note: String,
    /// Flags that cannot both be on (e.g. killed vs persuaded).
    #[serde(default)]
    pub exclusive_with: Vec<String>,
}

pub struct Catalog {
    pub decisions: Vec<Decision>,
    pub parents: BTreeMap<usize, usize>,
    pub end_state: EndState,
    pub baseline: Baseline,
    pub classes: Vec<ClassTemplate>,
    pub minor: Vec<MinorFlag>,
    pub gender_also: (Effect, Effect),
    pub entries: Value,
    pub rules: Value,
    pub stats: Value,
}

fn ids(v: &Value) -> Vec<usize> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_u64())
                .map(|x| x as usize)
                .collect()
        })
        .unwrap_or_default()
}

impl Catalog {
    fn load() -> Result<Self> {
        let raw: RawCatalog = serde_json::from_str(FLAGS_JSON)?;
        let parents = raw
            .parents
            .iter()
            .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_u64()? as usize)))
            .collect();
        let es = &raw.end_state;
        let end_state = EndState {
            set: ids(&es["set"]),
            clear: ids(&es["clear"]),
            ints: es["int"]
                .as_object()
                .map(|o| {
                    o.iter()
                        .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_i64()? as i32)))
                        .collect()
                })
                .unwrap_or_default(),
            le_only: ids(&es["_le_only"]),
        };
        let gender = raw
            .identity
            .iter()
            .find(|v| v["key"] == "gender")
            .ok_or_else(|| Error::Catalog("no gender identity entry".into()))?;
        let female: Effect = serde_json::from_value(gender["also"]["female"].clone())?;
        let male: Effect = serde_json::from_value(gender["also"]["male"].clone())?;
        #[derive(Deserialize)]
        struct Classes {
            classes: Vec<ClassTemplate>,
        }
        #[derive(Deserialize)]
        struct Minor {
            flags: Vec<MinorFlag>,
        }
        Ok(Self {
            decisions: raw.decisions,
            parents,
            end_state,
            baseline: serde_json::from_str(BASELINE_JSON)?,
            classes: serde_json::from_str::<Classes>(CLASSES_JSON)?.classes,
            minor: serde_json::from_str::<Minor>(MINOR_JSON)?.flags,
            gender_also: (male, female),
            entries: serde_json::from_str(ENTRIES_JSON)?,
            rules: serde_json::from_str(RULES_JSON)?,
            stats: serde_json::from_str(STATS_JSON)?,
        })
    }

    pub fn get() -> &'static Catalog {
        static C: OnceLock<Catalog> = OnceLock::new();
        C.get_or_init(|| Catalog::load().expect("bundled catalog is valid"))
    }

    pub fn decision(&self, key: &str) -> Option<&Decision> {
        self.decisions.iter().find(|d| d.key == key)
    }

    pub fn class(&self, c: crate::format::Class) -> &ClassTemplate {
        self.classes
            .iter()
            .find(|t| t.player_class == c)
            .expect("all six classes present")
    }
}
