//! Synthetic LE1 character export generator.
//!
//! Every byte comes from the profile, the bundled flag catalog, the class database and
//! the end-game baseline (plot IDs only). Nothing is copied from anyone's save file.

use serde_json::Value;

use crate::catalog::{Catalog, Effect};
use crate::format::le_data::*;
use crate::profile::{Gender, Profile};
use crate::{rules, Error, Result};

/// `Shepard` (localized string ID used for the last name in every LE1 save).
pub const LAST_NAME_STRREF: i32 = 125303;
pub const BASE_LEVEL: &str = "BIOA_CRD00";

/// Elkoss Combine manufacturer ID for the standard weapon loadout.
const ELKOSS: i32 = 326;
/// Item IDs by weapon type, in quick-slot order: pistol, shotgun, assault rifle, sniper rifle.
const WEAPONS: [i32; 4] = [3, 5, 4, 52];
const GRENADE: (i32, i32) = (399, 508);

/// Bools reserved for Bring Down the Sky (DLC_UNC) and its torch ints.
const BDTS_GROUP: &str = "DLC_UNC";
const BDTS_INTS: [usize; 4] = [134, 135, 136, 137];

pub fn apply_effect(plot: &mut PlotTable, e: &Effect) {
    for &b in &e.set {
        plot.set_bool(b, true);
    }
    for &b in &e.clear {
        plot.set_bool(b, false);
    }
    for (k, v) in &e.ints {
        if let Ok(i) = k.parse::<usize>() {
            plot.set_int(i, *v);
        }
    }
}

/// Builds the plot table for a (normalized) profile.
pub fn build_plot(p: &Profile, paragon: i32, renegade: i32) -> PlotTable {
    let cat = Catalog::get();
    let (male_also, female_also) = &cat.gender_also;
    let mut plot = PlotTable::with_sizes(244, 150, 46);
    let bdts_played = p
        .choice_str("balak")
        .map(|s| s != "not_done")
        .unwrap_or(true);

    // 1. Story baseline.
    for (group, ids) in &cat.baseline.bool_groups {
        if group == BDTS_GROUP && !bdts_played {
            continue;
        }
        for &b in ids {
            plot.set_bool(b, true);
        }
    }
    for (k, v) in &cat.baseline.ints {
        if let Ok(i) = k.parse::<usize>() {
            if !bdts_played && BDTS_INTS.contains(&i) {
                continue;
            }
            plot.set_int(i, *v);
        }
    }
    for (k, v) in &cat.baseline.floats {
        if let Ok(i) = k.parse::<usize>() {
            if i < plot.floats.len() {
                plot.floats[i] = *v;
            }
        }
    }

    // 2. End-game state (LE writes 6530 Game_Complete too).
    let es = &cat.end_state;
    for &b in &es.set {
        plot.set_bool(b, true);
    }
    for &b in &es.clear {
        plot.set_bool(b, false);
    }
    for (&i, &v) in &es.ints {
        plot.set_int(i, v);
    }

    // 3. Identity.
    let female = p.gender == Gender::Female;
    plot.set_bool(4639, female);
    apply_effect(&mut plot, if female { female_also } else { male_also });
    plot.set_int(1, p.origin as i32);
    plot.set_int(2, p.notoriety as i32);
    plot.set_int(47, paragon);
    plot.set_int(46, renegade);
    plot.set_bool(6530, true);
    plot.set_bool(6795, true);

    // 4. Decisions.
    for d in &cat.decisions {
        let Some(v) = p.choices.get(&d.key) else {
            continue;
        };
        if let Some(b) = d.bool {
            plot.set_bool(b, v.as_bool().unwrap_or(false));
        } else if let Some(opt) = v.as_str().and_then(|o| d.options.get(o)) {
            apply_effect(&mut plot, opt);
        }
    }

    // 5. Minor carry-overs.
    for m in &cat.minor {
        let Some(v) = p.minor.get(&m.key) else {
            continue;
        };
        if m.int {
            plot.set_int(m.id, v.as_i64().unwrap_or(m.default as i64) as i32);
        } else {
            plot.set_bool(m.id, v.as_bool().unwrap_or(false));
        }
    }

    // 6. Parents: a set child always carries its parent bool (ME2 reads parents on their own).
    for (&child, &parent) in &cat.parents {
        if plot.get_bool(child) {
            plot.set_bool(parent, true);
        }
    }

    // 7. Never a New Game+ marker.
    plot.set_bool(6894, false);
    plot
}

/// Approximate total XP for a level (fit to end-game samples; the level field is authoritative).
pub fn approx_xp(level: i32) -> f32 {
    const PTS: [(i32, f32); 6] = [
        (1, 0.0),
        (20, 30_000.0),
        (47, 199_000.0),
        (55, 434_000.0),
        (57, 491_000.0),
        (60, 600_000.0),
    ];
    let l = level.clamp(1, 60);
    for w in PTS.windows(2) {
        let ((l0, x0), (l1, x1)) = (w[0], w[1]);
        if l <= l1 {
            return (x0 + (x1 - x0) * (l - l0) as f32 / (l1 - l0) as f32).round();
        }
    }
    600_000.0
}

fn empty_item() -> Item {
    Item::default()
}

fn item(id: i32, mfg: i32, level: u8) -> Item {
    Item {
        item_id: id,
        item_level: level,
        manufacturer_id: mfg,
        ..Item::default()
    }
}

fn leveled(mut i: Item, level: u8) -> Item {
    if i.item_id != 0 {
        i.item_level = level;
    }
    i
}

pub fn ascii_id(name: &str) -> String {
    let s: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(16)
        .collect();
    if s.is_empty() {
        "Shepard".into()
    } else {
        s
    }
}

/// UTC civil date (seconds since midnight, day, month, year) without a date crate.
pub fn now_utc() -> (i32, i32, i32, i32) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    civil(secs)
}

pub fn civil(secs: i64) -> (i32, i32, i32, i32) {
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400) as i32;
    // Howard Hinnant's days_from_civil inverse.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as i32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as i32;
    let y = if m <= 2 { y + 1 } else { y } as i32;
    (sod, d, m, y)
}

pub fn build_player(p: &Profile) -> Player {
    let t = Catalog::get().class(p.class);
    let level = p.level.clamp(1, 60);
    let ilvl = (1 + level / 6).min(10) as u8;
    let mut complex = t.complex_talents.clone();
    for c in &mut complex {
        c.current_rank = 0;
    }
    let stat = 50 + (level as f32 / 3.0).round() as i32;
    Player {
        is_female: p.gender == Gender::Female,
        localized_class_name: t.localized_class_name,
        player_class: p.class,
        level,
        current_xp: approx_xp(level),
        first_name: p.first_name.trim().to_string(),
        localized_last_name: LAST_NAME_STRREF,
        origin: p.origin as u8,
        notoriety: p.notoriety as u8,
        specialization_bonus_id: 0,
        spectre_rank: 5,
        talent_points: (level - 1) * 2,
        talent_pool_points: 0,
        mapped_talent: "None".into(),
        head_morph: p.head_morph.clone(),
        simple_talents: t.simple_talents.clone(),
        complex_talents: complex,
        inventory: Inventory {
            equipment: vec![
                empty_item(),
                leveled(t.armor.clone(), ilvl),
                item(GRENADE.0, GRENADE.1, ilvl),
                leveled(t.omni_tool.clone(), ilvl),
                leveled(t.bio_amp.clone(), ilvl),
            ],
            quick_slots: WEAPONS.iter().map(|&w| item(w, ELKOSS, ilvl)).collect(),
            inventory: vec![],
            buy_pack: vec![],
        },
        credits: p.credits.clamp(0, 9_999_999),
        medigel: 10,
        grenades: 10.0,
        omnigel: 200.0,
        face_code: p.face_code.trim().to_string(),
        armor_overridden: false,
        auto_levelup_template_id: t.auto_levelup_template_id,
        health_per_level: 5.0,
        stability: 0.0,
        race: 0,
        toxic: 0.0,
        stamina: stat,
        focus: stat,
        precision: 50,
        coordination: 50,
        attribute_primary: 0,
        attribute_secondary: 1,
        skill_charm: 0.0,
        skill_intimidate: 0.0,
        skill_haggle: 0.0,
        health: 500.0,
        shield: 0.0,
        xp_level: level,
        is_driving: false,
        game_options: Catalog::get().baseline.game_options.clone(),
        helmet_shown: false,
        unknown: [0; 5],
        last_power: "None".into(),
        health_max: 0.0,
        hotkeys: vec![
            Hotkey {
                pawn: -1,
                event: -1
            };
            12
        ],
        primary_weapon: "None".into(),
        secondary_weapon: "None".into(),
    }
}

/// Builds a complete synthetic character export. Returns the save and its file name.
pub fn build_export(p: &Profile, slot: u32) -> Result<(SaveData, String)> {
    let (p, _fixes) = rules::normalize(p);
    let blocks: Vec<String> = rules::conflicts(&p)
        .into_iter()
        .filter(|c| c.severity == "block")
        .map(|c| c.message)
        .collect();
    if !blocks.is_empty() {
        return Err(Error::Profile(format!(
            "resolve conflicts first: {}",
            blocks.join(" ")
        )));
    }
    if p.first_name.trim().is_empty() {
        return Err(Error::Profile("first name is empty".into()));
    }
    if !(1..=99).contains(&slot) {
        return Err(Error::Profile(format!("slot {slot} out of range 1-99")));
    }
    let pr = crate::estimate::paragon_renegade(&p);
    let plot = build_plot(&p, pr.paragon, pr.renegade);
    let player = build_player(&p);
    let (sod, day, month, year) = now_utc();
    let stamp = TimeStamp {
        seconds_since_midnight: sod,
        day,
        month,
        year,
    };
    let hours = p.hours_played.clamp(0, 9999);
    let file_stem = format!(
        "Char_{slot:02}-{}-{}-{}-{}-{day}-{month}-{year}-{hours}-0",
        player.level, player.notoriety, player.origin, player.player_class as u8
    );
    let save = SaveData {
        version: SAVE_VERSION,
        character_id: format!("{}00", ascii_id(&p.first_name)),
        created_date: stamp.clone(),
        plot,
        journal: Journal::default(),
        codex: Codex::default(),
        timestamp: stamp,
        seconds_played: hours * 3600,
        display_name: format!("{} Shepard : Level - {}", player.first_name, player.level),
        player,
        base_level_name: BASE_LEVEL.into(),
        map_name: String::new(),
        parent_map_name: String::new(),
        location: Vector::default(),
        rotation: Rotator::default(),
        squad_raw: vec![],
        file_name: file_stem,
        trailing: vec![],
    };
    Ok((save, format!("Char_{slot:02}.pcsav")))
}

/// Detects which option of each decision a plot table holds (`None` if nothing matches).
pub fn detect_decisions(plot: &PlotTable) -> Vec<(String, Option<Value>)> {
    let cat = Catalog::get();
    cat.decisions
        .iter()
        .map(|d| {
            if let Some(b) = d.bool {
                return (d.key.clone(), Some(Value::Bool(plot.get_bool(b))));
            }
            if d.key == "romance" {
                // Catalog _detect: 6528 Romance_State plus exactly one active bool.
                let active: Vec<&str> = [(4281, "ashley"), (3960, "kaidan"), (4169, "liara")]
                    .iter()
                    .filter(|(b, _)| plot.get_bool(*b))
                    .map(|(_, n)| *n)
                    .collect();
                let v = if plot.get_bool(6528) && active.len() == 1 {
                    Some(active[0])
                } else if active.is_empty() {
                    Some("none")
                } else {
                    None
                };
                return (d.key.clone(), v.map(Value::from));
            }
            if d.key == "garrus_outlook" {
                let (a, b) = (plot.get_int(37), plot.get_int(38));
                let v = if a > b {
                    "paragon"
                } else if b > a {
                    "renegade"
                } else {
                    "neutral"
                };
                return (d.key.clone(), Some(Value::from(v)));
            }
            // Most specific option whose whole effect holds.
            let hit = d
                .options
                .iter()
                .filter(|(_, e)| effect_holds(plot, e))
                .max_by_key(|(_, e)| e.set.len() * 4 + e.clear.len() + e.ints.len() * 2);
            (d.key.clone(), hit.map(|(k, _)| Value::from(k.as_str())))
        })
        .collect()
}

/// True when every bool and int an option writes is present in the plot table.
pub fn effect_holds(plot: &PlotTable, e: &Effect) -> bool {
    e.set.iter().all(|&b| plot.get_bool(b))
        && e.clear.iter().all(|&b| !plot.get_bool(b))
        && e.ints.iter().all(|(k, v)| {
            k.parse::<usize>()
                .map(|i| plot.get_int(i) == *v)
                .unwrap_or(true)
        })
}
