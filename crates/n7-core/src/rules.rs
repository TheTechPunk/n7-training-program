//! Dragon Age Keep style conflict rules (data-driven, `data/rules.json`).
//!
//! * `block`: shown inline on the affected entries and in the summary banner; export is
//!   blocked until the user picks a fix or changes a choice.
//! * `warn`: shown, never blocks.
//! * `autofix`: a dependency the app resolves on its own before building (e.g. Garrus's
//!   outlook when he was never recruited). Listed so the user can see what changed.
//!
//! Mutually exclusive carry-overs (`exclusive_with` in `data/minor_carryovers.json`) become
//! generated block rules with the id `exclusive.<a>.<b>`.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::catalog::Catalog;
use crate::estimate::{self, PrEstimate};
use crate::{Error, Profile, Result};

#[derive(Clone, Debug, Deserialize)]
struct Fix {
    label: String,
    set: Map<String, Value>,
}

#[derive(Clone, Debug, Deserialize)]
struct Rule {
    id: String,
    severity: String,
    when: Vec<Value>,
    #[serde(default)]
    entries: Vec<String>,
    message: String,
    #[serde(default)]
    fixes: Vec<Fix>,
    #[serde(default)]
    autofix: Option<Map<String, Value>>,
    #[serde(default, rename = "_test_trigger")]
    #[cfg_attr(not(test), allow(dead_code))]
    test_trigger: Option<Map<String, Value>>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct FixLabel {
    pub label: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Conflict {
    pub id: String,
    pub severity: String,
    pub entries: Vec<String>,
    pub message: String,
    pub fixes: Vec<FixLabel>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Autofix {
    pub id: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Evaluation {
    pub conflicts: Vec<Conflict>,
    pub autofixes: Vec<Autofix>,
    pub pr: PrEstimate,
    pub dossier: String,
    pub can_export: bool,
    pub import_bonuses: Vec<String>,
}

fn rules() -> &'static [Rule] {
    static R: OnceLock<Vec<Rule>> = OnceLock::new();
    R.get_or_init(|| {
        let cat = Catalog::get();
        let mut out: Vec<Rule> =
            serde_json::from_value(cat.rules["rules"].clone()).expect("data/rules.json is valid");
        // Generated exclusivity rules.
        for a in &cat.minor {
            for bk in &a.exclusive_with {
                let Some(b) = cat.minor.iter().find(|m| &m.key == bk) else {
                    continue;
                };
                if a.key >= b.key {
                    continue;
                }
                let fa = format!("minor.{}", a.key);
                let fb = format!("minor.{}", b.key);
                let set = |k: &str| {
                    let mut m = Map::new();
                    m.insert(k.to_string(), Value::Bool(false));
                    m
                };
                out.push(Rule {
                    id: format!("exclusive.{}.{}", a.key, b.key),
                    severity: "block".into(),
                    when: vec![
                        serde_json::json!({"field": fa, "eq": true}),
                        serde_json::json!({"field": fb, "eq": true}),
                    ],
                    entries: vec!["advanced".into()],
                    message: format!(
                        "\"{}\" and \"{}\" can't both have happened. Keep one.",
                        a.label, b.label
                    ),
                    fixes: vec![
                        Fix {
                            label: format!("Keep \"{}\"", a.label),
                            set: set(&fb),
                        },
                        Fix {
                            label: format!("Keep \"{}\"", b.label),
                            set: set(&fa),
                        },
                    ],
                    autofix: None,
                    test_trigger: Some({
                        let mut m = Map::new();
                        m.insert(fa.clone(), Value::Bool(true));
                        m.insert(fb.clone(), Value::Bool(true));
                        m
                    }),
                });
            }
        }
        out
    })
}

/// Profile field with defaults filled in (missing choices and carry-overs).
pub fn field(p: &Profile, name: &str) -> Value {
    let v = p.field(name);
    if !v.is_null() {
        return v;
    }
    if let Some(key) = name.strip_prefix("minor.") {
        if let Some(m) = Catalog::get().minor.iter().find(|m| m.key == key) {
            return minor_default(m);
        }
        return Value::Null;
    }
    Profile::default().field(name)
}

fn minor_default(m: &crate::catalog::MinorFlag) -> Value {
    if m.int {
        Value::from(m.default)
    } else {
        Value::Bool(m.default != 0)
    }
}

fn cond(p: &Profile, c: &Value) -> bool {
    if let Some(any) = c.get("any").and_then(|a| a.as_array()) {
        return any.iter().any(|c| cond(p, c));
    }
    if let Some(all) = c.get("all").and_then(|a| a.as_array()) {
        return all.iter().all(|c| cond(p, c));
    }
    let Some(name) = c.get("field").and_then(|f| f.as_str()) else {
        return false;
    };
    let v = field(p, name);
    let num = v.as_f64();
    let mut ok = true;
    if let Some(x) = c.get("eq") {
        ok &= &v == x;
    }
    if let Some(x) = c.get("ne") {
        ok &= &v != x;
    }
    if let Some(list) = c.get("in").and_then(|l| l.as_array()) {
        ok &= list.contains(&v);
    }
    if let Some(list) = c.get("not_in").and_then(|l| l.as_array()) {
        ok &= !list.contains(&v);
    }
    if let Some(x) = c.get("lt").and_then(|x| x.as_f64()) {
        ok &= num.is_some_and(|n| n < x);
    }
    if let Some(x) = c.get("gt").and_then(|x| x.as_f64()) {
        ok &= num.is_some_and(|n| n > x);
    }
    if let Some(x) = c.get("len_gt").and_then(|x| x.as_u64()) {
        ok &= v.as_str().is_some_and(|s| s.chars().count() as u64 > x);
    }
    ok
}

fn matches(p: &Profile, r: &Rule) -> bool {
    r.when.iter().all(|c| cond(p, c))
}

fn apply_set(p: &mut Profile, set: &Map<String, Value>) -> Result<()> {
    for (k, v) in set {
        p.set_field(k, v.clone())?;
    }
    Ok(())
}

/// Fills defaults, clamps free values, applies autofix rules and, when `pr_auto` is on,
/// writes the Paragon/Renegade estimate into `paragon`/`renegade`. After this every
/// catalog decision and every carry-over has a value, so the template can read them
/// directly.
pub fn normalize(p: &Profile) -> (Profile, Vec<Autofix>) {
    let mut q = p.clone();
    for (k, v) in Profile::default().choices {
        q.choices.entry(k).or_insert(v);
    }
    for m in &Catalog::get().minor {
        q.minor
            .entry(m.key.clone())
            .or_insert_with(|| minor_default(m));
    }
    q.hours_played = q.hours_played.clamp(0, 9999);
    q.pr_adjust = q.pr_adjust.clamp(-100, 100);
    q.first_name = q.first_name.trim().to_string();
    let mut fixes: Vec<Autofix> = Vec::new();
    for _ in 0..5 {
        let mut changed = false;
        for r in rules().iter().filter(|r| r.severity == "autofix") {
            if matches(&q, r) {
                if let Some(set) = &r.autofix {
                    if apply_set(&mut q, set).is_ok() {
                        changed = true;
                        if !fixes.iter().any(|f| f.id == r.id) {
                            fixes.push(Autofix {
                                id: r.id.clone(),
                                message: r.message.clone(),
                            });
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    let e = estimate::paragon_renegade(&q);
    q.paragon = e.paragon;
    q.renegade = e.renegade;
    (q, fixes)
}

/// Block and warn conflicts, evaluated on the normalized profile.
pub fn conflicts(p: &Profile) -> Vec<Conflict> {
    let (q, _) = normalize(p);
    rules()
        .iter()
        .filter(|r| r.severity != "autofix" && matches(&q, r))
        .map(|r| Conflict {
            id: r.id.clone(),
            severity: r.severity.clone(),
            entries: r.entries.clone(),
            message: r.message.clone(),
            fixes: r
                .fixes
                .iter()
                .map(|f| FixLabel {
                    label: f.label.clone(),
                })
                .collect(),
        })
        .collect()
}

pub fn apply_fix(p: &Profile, rule_id: &str, idx: usize) -> Result<Profile> {
    let r = rules()
        .iter()
        .find(|r| r.id == rule_id)
        .ok_or_else(|| Error::Profile(format!("unknown rule {rule_id}")))?;
    let fix = r
        .fixes
        .get(idx)
        .ok_or_else(|| Error::Profile(format!("rule {rule_id} has no fix {idx}")))?;
    let mut q = p.clone();
    apply_set(&mut q, &fix.set)?;
    Ok(q)
}

pub fn presets() -> Vec<Value> {
    Catalog::get().entries["presets"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

/// Merges a preset's `profile_patch` into the profile (`choices` and `minor` merge key by key).
pub fn apply_preset(p: &Profile, preset_id: &str) -> Result<Profile> {
    let preset = presets()
        .into_iter()
        .find(|x| x["id"] == preset_id)
        .ok_or_else(|| Error::Profile(format!("unknown preset {preset_id}")))?;
    let mut q = p.clone();
    if let Some(patch) = preset["profile_patch"].as_object() {
        for (k, v) in patch {
            match k.as_str() {
                "choices" | "minor" => {
                    for (ck, cv) in v.as_object().into_iter().flatten() {
                        let name = if k == "minor" {
                            format!("minor.{ck}")
                        } else {
                            ck.clone()
                        };
                        q.set_field(&name, cv.clone())?;
                    }
                }
                "pr_auto" => q.pr_auto = v.as_bool().unwrap_or(true),
                _ => q.set_field(k, v.clone())?,
            }
        }
    }
    Ok(q)
}

pub fn import_bonuses(p: &Profile) -> Vec<String> {
    let mut out: Vec<String> = Catalog::get().entries["import_bonuses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(String::from))
        .collect();
    let lvl = p.level;
    out.insert(
        0,
        match lvl {
            60 => {
                "This Shepard is level 60: eligible for the largest ME2 import bonus.".to_string()
            }
            50..=59 => {
                format!("This Shepard is level {lvl}: eligible for the level 50 import bonus.")
            }
            _ => format!("This Shepard is level {lvl}: below the level 50 import bonus."),
        },
    );
    out
}

pub fn evaluate(p: &Profile) -> Evaluation {
    let (q, autofixes) = normalize(p);
    let conflicts = conflicts(p);
    let can_export = !conflicts.iter().any(|c| c.severity == "block");
    Evaluation {
        pr: estimate::paragon_renegade(&q),
        dossier: crate::dossier::summary(&q),
        import_bonuses: import_bonuses(&q),
        conflicts,
        autofixes,
        can_export,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_profile_is_clean() {
        let e = evaluate(&Profile::default());
        assert!(e.can_export, "{:?}", e.conflicts);
        assert!(e.conflicts.is_empty(), "{:?}", e.conflicts);
    }

    #[test]
    fn presets_have_no_blocks() {
        for pr in presets() {
            let id = pr["id"].as_str().unwrap();
            for base in [
                Profile::default(),
                Profile {
                    gender: crate::profile::Gender::Male,
                    ..Profile::default()
                },
            ] {
                let p = apply_preset(&base, id).unwrap();
                let blocks: Vec<_> = conflicts(&p)
                    .into_iter()
                    .filter(|c| c.severity == "block")
                    .collect();
                assert!(blocks.is_empty(), "preset {id}: {blocks:?}");
            }
        }
    }

    fn trigger(r: &Rule) -> Profile {
        let mut p = Profile::default();
        let set = r
            .test_trigger
            .as_ref()
            .unwrap_or_else(|| panic!("rule {} has no _test_trigger", r.id));
        apply_set(&mut p, set).unwrap();
        p
    }

    #[test]
    fn every_rule_fires_and_every_fix_resolves_it() {
        for r in rules().iter().filter(|r| r.severity != "autofix") {
            let p = trigger(r);
            let c = conflicts(&p);
            assert!(
                c.iter().any(|c| c.id == r.id),
                "rule {} did not fire: {c:?}",
                r.id
            );
            assert!(!r.fixes.is_empty(), "rule {} has no fixes", r.id);
            for i in 0..r.fixes.len() {
                let fixed = apply_fix(&p, &r.id, i).unwrap();
                let after = conflicts(&fixed);
                assert!(
                    !after.iter().any(|c| c.id == r.id),
                    "rule {} fix {i} did not resolve it",
                    r.id
                );
            }
        }
    }

    #[test]
    fn autofixes_apply() {
        let mut p = Profile::default();
        p.choices.insert("garrus_recruited".into(), false.into());
        p.choices.insert("garrus_outlook".into(), "paragon".into());
        p.choices.insert("wrex".into(), "not_recruited".into());
        p.choices.insert("wrex_armor".into(), true.into());
        p.minor.insert("earthborn_killed_finch".into(), true.into());
        p.origin = crate::profile::Origin::Earthborn;
        let (q, fixes) = normalize(&p);
        assert_eq!(q.choice_str("garrus_outlook"), Some("neutral"));
        assert_eq!(q.choice_bool("wrex_armor"), Some(false));
        assert_eq!(q.minor["earthborn_met_finch"], Value::Bool(true));
        assert_eq!(fixes.len(), 3);
        assert!(conflicts(&p).iter().all(|c| c.severity != "block"));
    }

    #[test]
    fn normalize_fills_every_key() {
        let p = Profile {
            choices: Default::default(),
            ..Profile::default()
        };
        let (q, _) = normalize(&p);
        for d in &Catalog::get().decisions {
            assert!(q.choices.contains_key(&d.key), "missing {}", d.key);
        }
        for m in &Catalog::get().minor {
            assert!(q.minor.contains_key(&m.key));
        }
    }

    #[test]
    fn male_ashley_romance_needs_fixes() {
        let mut p = Profile::default();
        p.choices.insert("romance".into(), "ashley".into());
        let ids: Vec<_> = conflicts(&p).into_iter().map(|c| c.id).collect();
        assert!(ids.contains(&"romance_ashley_gender".to_string()));
        assert!(ids.contains(&"romance_ashley_survivor".to_string()));
    }
}
