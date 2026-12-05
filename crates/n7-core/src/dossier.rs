//! Codex-style dossier paragraph that restates the user's picks.

use serde_json::Value;

use crate::catalog::Catalog;
use crate::estimate::value_key;
use crate::Profile;

/// Label of the option currently picked for a UI entry, lowercase if `lower`.
fn label(p: &Profile, key: &str) -> String {
    let entries = &Catalog::get().entries["entries"];
    let Some(e) = entries
        .as_array()
        .and_then(|a| a.iter().find(|e| e["key"] == key))
    else {
        return String::new();
    };
    let path = e["path"].as_str().unwrap_or(key);
    let name = path.strip_prefix("choices.").unwrap_or(path);
    let mut v = crate::rules::field(p, name);
    if v.is_null() {
        v = Value::Null;
    }
    let want = value_key(&v);
    e["options"]
        .as_array()
        .and_then(|o| o.iter().find(|o| value_key(&o["value"]) == want))
        .and_then(|o| o["label"].as_str())
        .unwrap_or("")
        .to_string()
}

fn lc(s: String) -> String {
    s.to_lowercase()
}

pub fn summary(p: &Profile) -> String {
    let c = |k: &str| {
        crate::rules::field(p, k)
            .as_str()
            .map(String::from)
            .unwrap_or_default()
    };
    let b = |k: &str| crate::rules::field(p, k).as_bool().unwrap_or(false);
    let name = if p.first_name.trim().is_empty() {
        "Shepard".to_string()
    } else {
        format!("{} Shepard", p.first_name.trim())
    };
    let mut s = format!(
        "Commander {name}. {} {}, level {}, {} upbringing, {} profile. ",
        label(p, "gender"),
        label(p, "class"),
        p.level,
        label(p, "origin"),
        label(p, "notoriety"),
    );
    s += &match c("romance").as_str() {
        "none" | "" => "Stayed unattached. ".to_string(),
        _ => format!("Romanced {}. ", label(p, "romance")),
    };
    s += &format!("{} survived Virmire; ", label(p, "virmire_survivor"));
    s += match c("wrex").as_str() {
        "alive" => "Wrex lived. ",
        "not_recruited" => "Wrex never joined the squad. ",
        "killed_by_shepard" => "Shepard shot Wrex. ",
        _ => "Ashley shot Wrex. ",
    };
    if !b("garrus_recruited") {
        s += "Garrus was never recruited. ";
    }
    s += &format!(
        "Feros colonists: {}. Rachni Queen {}. ",
        lc(label(p, "feros_colony")),
        lc(label(p, "rachni"))
    );
    s += &format!(
        "The Council was {} and {} took humanity's seat.",
        lc(label(p, "council")),
        label(p, "councilor")
    );
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_summary_mentions_picks() {
        let s = summary(&crate::rules::normalize(&Profile::default()).0);
        assert!(
            s.starts_with("Commander Jane Shepard. Female Soldier, level 60"),
            "{s}"
        );
        assert!(s.contains("Romanced Liara"));
        assert!(s.contains("Kaidan survived Virmire"));
        assert!(s.contains("Anderson took humanity's seat"));
    }
}
