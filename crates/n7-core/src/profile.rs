//! The user's choices. Saved as shareable `.n7profile.json` files.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::format::{Class, HeadMorph};

pub const PROFILE_SCHEMA: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gender {
    Male,
    Female,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Spacer = 1,
    Colonist = 2,
    Earthborn = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Notoriety {
    Survivor = 1,
    WarHero = 2,
    Ruthless = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Spoiler {
    None,
    #[default]
    Light,
    Full,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub schema: u32,
    pub first_name: String,
    pub gender: Gender,
    pub class: Class,
    pub level: i32,
    pub origin: Origin,
    pub notoriety: Notoriety,
    pub credits: i32,
    /// When true, Paragon/Renegade are estimated from the choices (plus `pr_adjust`).
    pub pr_auto: bool,
    pub paragon: i32,
    pub renegade: i32,
    /// Fine-tune applied on top of the estimate, in percentage points toward Paragon (+) or Renegade (-).
    pub pr_adjust: i32,
    pub face_code: String,
    pub head_morph: Option<HeadMorph>,
    pub hours_played: i32,
    /// Decision key (catalog `decisions[].key`) -> option name, or bool for yes/no decisions.
    pub choices: BTreeMap<String, Value>,
    /// Minor carry-over key (data/minor_carryovers.json) -> bool or int.
    pub minor: BTreeMap<String, Value>,
    pub spoiler: Spoiler,
}

impl Default for Profile {
    fn default() -> Self {
        let mut choices = BTreeMap::new();
        for (k, v) in [
            ("virmire_survivor", Value::from("kaidan")),
            ("wrex", Value::from("alive")),
            ("wrex_armor", Value::from(true)),
            ("council", Value::from("saved")),
            ("councilor", Value::from("anderson")),
            ("rachni", Value::from("spared")),
            ("romance", Value::from("liara")),
            ("feros_colony", Value::from("good_plus")),
            ("shiala", Value::from("spared")),
            ("kirrahe", Value::from("survived")),
            ("garrus_recruited", Value::from(true)),
            ("garrus_outlook", Value::from("paragon")),
            ("balak", Value::from("released_hostages_saved")),
            ("tali_data", Value::from(true)),
            ("darius", Value::from("not_done")),
            ("insanity", Value::from("not_done")),
            ("homecoming", Value::from("got_body")),
            ("khalisah", Value::from("punched")),
        ] {
            choices.insert(k.to_string(), v);
        }
        Self {
            schema: PROFILE_SCHEMA,
            first_name: "Jane".into(),
            gender: Gender::Female,
            class: Class::Soldier,
            level: 60,
            origin: Origin::Spacer,
            notoriety: Notoriety::WarHero,
            credits: 1_000_000,
            pr_auto: true,
            paragon: 0,
            renegade: 0,
            pr_adjust: 0,
            face_code: String::new(),
            head_morph: None,
            hours_played: 40,
            choices,
            minor: BTreeMap::new(),
            spoiler: Spoiler::Light,
        }
    }
}

impl Profile {
    pub fn choice_str(&self, key: &str) -> Option<&str> {
        self.choices.get(key).and_then(|v| v.as_str())
    }

    pub fn choice_bool(&self, key: &str) -> Option<bool> {
        self.choices.get(key).and_then(|v| v.as_bool())
    }

    /// Flattened field lookup used by rules and presets: `gender`, `class`, `level`,
    /// `credits`, `origin`, `notoriety`, any decision key, or `minor.<key>`.
    pub fn field(&self, name: &str) -> Value {
        match name {
            "gender" => serde_json::to_value(self.gender).unwrap(),
            "class" => serde_json::to_value(self.class).unwrap(),
            "origin" => serde_json::to_value(self.origin).unwrap(),
            "notoriety" => serde_json::to_value(self.notoriety).unwrap(),
            "level" => self.level.into(),
            "credits" => self.credits.into(),
            "paragon" => self.paragon.into(),
            "renegade" => self.renegade.into(),
            "first_name" => self.first_name.clone().into(),
            n if n.starts_with("minor.") => self.minor.get(&n[6..]).cloned().unwrap_or(Value::Null),
            n => self.choices.get(n).cloned().unwrap_or(Value::Null),
        }
    }

    /// Sets a flattened field (see [`Profile::field`]).
    pub fn set_field(&mut self, name: &str, v: Value) -> crate::Result<()> {
        let bad = |e: serde_json::Error| crate::Error::Profile(format!("{name}: {e}"));
        match name {
            "gender" => self.gender = serde_json::from_value(v).map_err(bad)?,
            "class" => self.class = serde_json::from_value(v).map_err(bad)?,
            "origin" => self.origin = serde_json::from_value(v).map_err(bad)?,
            "notoriety" => self.notoriety = serde_json::from_value(v).map_err(bad)?,
            "level" => self.level = serde_json::from_value(v).map_err(bad)?,
            "credits" => self.credits = serde_json::from_value(v).map_err(bad)?,
            "paragon" => self.paragon = serde_json::from_value(v).map_err(bad)?,
            "renegade" => self.renegade = serde_json::from_value(v).map_err(bad)?,
            "pr_adjust" => self.pr_adjust = serde_json::from_value(v).map_err(bad)?,
            "first_name" => self.first_name = serde_json::from_value(v).map_err(bad)?,
            n if n.starts_with("minor.") => {
                self.minor.insert(n[6..].to_string(), v);
            }
            n => {
                self.choices.insert(n.to_string(), v);
            }
        }
        Ok(())
    }
}
