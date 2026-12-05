//! Paragon / Renegade estimate from the picked choices.
//!
//! This is an estimate, not a reconstruction: most points in a real playthrough come from
//! dialogue that the profile does not model. Real end-game samples show the dominant side
//! between roughly 350 and 850 points. The estimate maps the share of Paragon-leaning
//! choices onto 80..800 points per side; users can fine-tune with `pr_adjust` or enter
//! exact numbers by turning `pr_auto` off.

use serde::Serialize;
use serde_json::Value;

use crate::catalog::Catalog;
use crate::Profile;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct PrEstimate {
    pub paragon: i32,
    pub renegade: i32,
    pub paragon_pct: i32,
    pub renegade_pct: i32,
    pub auto: bool,
}

/// Choice value as the string used in `pr_weights` (bools become "true"/"false").
pub(crate) fn value_key(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Raw weight totals (paragon, renegade) for the profile's choices.
pub fn weights(p: &Profile) -> (f64, f64) {
    let defaults = Profile::default();
    let mut pw = 0.0;
    let mut rw = 0.0;
    if let Some(map) = Catalog::get().entries["pr_weights"].as_object() {
        for (key, opts) in map {
            let mut v = p.field(key);
            if v.is_null() {
                v = defaults.field(key);
            }
            let Some(k) = value_key(&v) else { continue };
            if let Some(w) = opts.get(&k).and_then(|w| w.as_array()) {
                pw += w.first().and_then(|x| x.as_f64()).unwrap_or(0.0);
                rw += w.get(1).and_then(|x| x.as_f64()).unwrap_or(0.0);
            }
        }
    }
    (pw, rw)
}

fn pct(p: i32, r: i32) -> (i32, i32) {
    let total = (p + r).max(1) as f64;
    let pp = ((p as f64) * 100.0 / total).round() as i32;
    (pp, 100 - pp)
}

pub fn paragon_renegade(p: &Profile) -> PrEstimate {
    if !p.pr_auto {
        let paragon = p.paragon.clamp(0, 9999);
        let renegade = p.renegade.clamp(0, 9999);
        let (pp, rp) = pct(paragon, renegade);
        return PrEstimate {
            paragon,
            renegade,
            paragon_pct: pp,
            renegade_pct: rp,
            auto: false,
        };
    }
    let (pw, rw) = weights(p);
    let share = ((pw + 1.0) / (pw + rw + 2.0) + p.pr_adjust.clamp(-100, 100) as f64 / 100.0)
        .clamp(0.0, 1.0);
    let paragon = (80.0 + 720.0 * share).round() as i32;
    let renegade = (80.0 + 720.0 * (1.0 - share)).round() as i32;
    let (pp, rp) = pct(paragon, renegade);
    PrEstimate {
        paragon,
        renegade,
        paragon_pct: pp,
        renegade_pct: rp,
        auto: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::apply_preset;

    #[test]
    fn presets_lean_the_right_way() {
        let base = Profile::default();
        let par = paragon_renegade(&apply_preset(&base, "classic_paragon").unwrap());
        let ren = paragon_renegade(&apply_preset(&base, "ruthless_renegade").unwrap());
        assert!(par.paragon > par.renegade);
        assert!(ren.renegade > ren.paragon);
        assert!(par.paragon > ren.paragon);
        assert_eq!(par.paragon_pct + par.renegade_pct, 100);
    }

    #[test]
    fn adjust_is_monotonic() {
        let mut p = Profile::default();
        let mut last = -1;
        for adj in [-50, -20, 0, 20, 50] {
            p.pr_adjust = adj;
            let e = paragon_renegade(&p);
            assert!(e.paragon >= last);
            assert!((80..=800).contains(&e.paragon) && (80..=800).contains(&e.renegade));
            last = e.paragon;
        }
    }

    #[test]
    fn manual_values_pass_through() {
        let p = Profile {
            pr_auto: false,
            paragon: 300,
            renegade: 100,
            ..Profile::default()
        };
        let e = paragon_renegade(&p);
        assert_eq!(
            (e.paragon, e.renegade, e.paragon_pct, e.auto),
            (300, 100, 75, false)
        );
    }
}
