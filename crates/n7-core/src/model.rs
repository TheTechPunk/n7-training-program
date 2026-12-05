//! The UI model: entries, presets, carry-overs and popularity stats, as one JSON value.

use serde_json::{json, Map, Value};

use crate::catalog::Catalog;

const DISCLAIMER: &str = "Popularity figures are restated with attribution from the sources listed (BioWare/EA infographics, Steam achievement stats, r/masseffect fan surveys). Unofficial fan tool, not affiliated with EA or BioWare.";

fn popularity(stats: &Value, stat: &Value) -> Value {
    let (Some(fk), Some(val)) = (stat["flag_key"].as_str(), stat["value"].as_str()) else {
        return Value::Null;
    };
    let Some(flag) = stats["flags"]
        .as_array()
        .and_then(|a| a.iter().find(|f| f["flag_key"] == fk))
    else {
        return Value::Null;
    };
    let Some(opt) = flag["options"]
        .as_array()
        .and_then(|a| a.iter().find(|o| o["value"] == val))
    else {
        return Value::Null;
    };
    let src = &stats["sources"][flag["source_id"].as_str().unwrap_or("")];
    let combined = stat["combined"].as_bool().unwrap_or(false);
    json!({
        "combined": combined,
        "combined_label": if combined { opt["label"].clone() } else { Value::Null },
        "percent": opt["percent"],
        "source_name": src["name"],
        "source_url": src["url"],
        "source_tier": flag["source_tier"],
        "source_date": flag["source_date"],
        "base": flag["base"],
        "percent_of": flag["percent_of"].as_str().unwrap_or("players"),
        "confidence": flag["confidence"],
        "caveat": flag["caveat"],
    })
}

pub fn get_model() -> Value {
    let cat = Catalog::get();
    let stats = &cat.stats;
    let entries: Vec<Value> = cat.entries["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let mut e = e.clone();
            if let Some(opts) = e.get_mut("options").and_then(|o| o.as_array_mut()) {
                for o in opts.iter_mut() {
                    // `stat` is one source or a list; the first is the headline figure,
                    // all of them are listed in the details line.
                    let all: Vec<Value> = match o.get("stat") {
                        Some(Value::Array(a)) => a.iter().map(|s| popularity(stats, s)).collect(),
                        Some(s) => vec![popularity(stats, s)],
                        None => vec![],
                    }
                    .into_iter()
                    .filter(|p| !p.is_null())
                    .collect();
                    if let Some(m) = o.as_object_mut() {
                        m.remove("stat");
                        m.insert("popularity".into(), all.first().cloned().unwrap_or(Value::Null));
                        m.insert("popularity_all".into(), Value::Array(all));
                    }
                }
                // When some options have figures, say so explicitly for the ones that don't
                // instead of leaving them blank.
                if opts.iter().any(|o| !o["popularity"].is_null()) {
                    for o in opts.iter_mut() {
                        if o["popularity"].is_null() {
                            o["popularity"] = json!({ "no_data": true });
                        }
                    }
                }
            }
            e
        })
        .collect();
    let minor: Vec<Value> = cat
        .minor
        .iter()
        .map(|m| {
            json!({
                "key": m.key, "label": m.label, "group": m.group,
                "kind": if m.int { "int" } else { "bool" },
                "default": if m.int { json!(m.default) } else { json!(m.default != 0) },
                "note": m.note, "me2": m.me2, "exclusive_with": m.exclusive_with,
            })
        })
        .collect();
    let sources: Vec<Value> = stats["sources"]
        .as_object()
        .map(|o| {
            o.iter()
                .map(|(id, s)| json!({"id": id, "name": s["name"], "url": s["url"], "date": s["date"], "tier": s["tier"], "platform": s["platform"]}))
                .collect()
        })
        .unwrap_or_default();
    let mut m = Map::new();
    m.insert("app_version".into(), json!(env!("CARGO_PKG_VERSION")));
    m.insert("sections".into(), cat.entries["sections"].clone());
    m.insert("entries".into(), Value::Array(entries));
    m.insert("presets".into(), cat.entries["presets"].clone());
    m.insert("minor".into(), Value::Array(minor));
    m.insert("stats_sources".into(), Value::Array(sources));
    m.insert("stats_disclaimer".into(), json!(DISCLAIMER));
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_match_catalog() {
        let cat = Catalog::get();
        let model = get_model();
        let decisions: Vec<&str> = cat.decisions.iter().map(|d| d.key.as_str()).collect();
        let mut covered = Vec::new();
        for e in model["entries"].as_array().unwrap() {
            let path = e["path"].as_str().unwrap();
            if let Some(k) = path.strip_prefix("choices.") {
                let d = cat
                    .decision(k)
                    .unwrap_or_else(|| panic!("entry {k} not in catalog"));
                covered.push(k);
                for o in e["options"].as_array().unwrap() {
                    if d.options.is_empty() {
                        assert!(o["value"].is_boolean(), "{k} is a bool decision");
                    } else {
                        let v = o["value"].as_str().unwrap();
                        assert!(d.options.contains_key(v), "{k}: option {v} not in catalog");
                    }
                }
                if !d.options.is_empty() {
                    assert_eq!(
                        e["options"].as_array().unwrap().len(),
                        d.options.len(),
                        "{k}: options not all covered"
                    );
                }
            }
        }
        for d in decisions {
            assert!(covered.contains(&d), "decision {d} has no UI entry");
        }
    }

    #[test]
    fn romance_options_all_have_popularity_or_no_data() {
        let model = get_model();
        let e = model["entries"].as_array().unwrap().iter().find(|e| e["key"] == "romance").unwrap();
        for o in e["options"].as_array().unwrap() {
            let p = &o["popularity"];
            assert!(!p.is_null(), "{} has no popularity entry", o["value"]);
            // Headline is the Nov 2016 survey, which covers every option.
            assert_eq!(p["source_date"], "2016-11", "{}", o["value"]);
            assert!(p["percent"].as_f64().unwrap() > 0.0);
            // The March 2016 figure (Liara alone, or the combined rest) is kept as a second source.
            let all = o["popularity_all"].as_array().unwrap();
            assert_eq!(all.len(), 2);
            if o["value"] != "liara" {
                assert_eq!(all[1]["combined"], true);
                assert_eq!(all[1]["percent"], 50.9);
            }
        }
    }

    #[test]
    fn every_recap_covers_every_option() {
        let model = get_model();
        for e in model["entries"].as_array().unwrap() {
            let Some(r) = e.get("recap") else { continue };
            assert!(!r["setup"].as_str().unwrap_or("").is_empty(), "{} recap has no setup", e["key"]);
            for o in e["options"].as_array().unwrap() {
                let k = match &o["value"] {
                    Value::String(s) => s.clone(),
                    v => v.to_string(),
                };
                assert!(r["outcomes"][&k].is_string(), "{} recap lacks outcome for {k}", e["key"]);
            }
        }
    }

    #[test]
    fn popularity_resolves() {
        let model = get_model();
        let e = model["entries"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["key"] == "virmire_survivor")
            .unwrap();
        let p = &e["options"][0]["popularity"];
        assert_eq!(p["percent"], 60);
        assert_eq!(p["source_tier"], "official");
        assert!(model["stats_disclaimer"]
            .as_str()
            .unwrap()
            .contains("not affiliated with EA or BioWare"));
        // every declared stat must resolve
        for e in Catalog::get().entries["entries"].as_array().unwrap() {
            for o in e["options"].as_array().into_iter().flatten() {
                let list = match o.get("stat") {
                    Some(Value::Array(a)) => a.clone(),
                    Some(s) => vec![s.clone()],
                    None => vec![],
                };
                for s in list {
                    assert!(
                        !popularity(&Catalog::get().stats, &s).is_null(),
                        "unresolved stat {s}"
                    );
                }
            }
        }
    }

    #[test]
    fn minor_ids_are_unique_and_parents_known() {
        let cat = Catalog::get();
        let mut seen = std::collections::HashSet::new();
        for m in &cat.minor {
            assert!(seen.insert(m.key.clone()), "dup {}", m.key);
            for x in &m.exclusive_with {
                assert!(
                    cat.minor.iter().any(|o| &o.key == x),
                    "{}: unknown exclusive {x}",
                    m.key
                );
            }
        }
    }
}
