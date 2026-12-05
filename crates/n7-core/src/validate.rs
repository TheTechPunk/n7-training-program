//! Validate-before-export: build the save in memory, then prove it reads back correctly.

use serde::Serialize;

use crate::catalog::Catalog;
use crate::format::{le, le_data::SaveData};
use crate::profile::{Gender, Profile};
use crate::{rules, template};

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub label: String,
    pub ok: bool,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ValidationReport {
    pub ok: bool,
    pub checks: Vec<Check>,
    /// Non-blocking notes (shown, but export is allowed).
    pub warnings: Vec<String>,
    pub file_name: String,
    pub bytes: usize,
    pub flag_count: usize,
}

struct Checks(Vec<Check>);

impl Checks {
    fn add(&mut self, label: &str, ok: bool, detail: impl Into<String>) -> bool {
        self.0.push(Check {
            label: label.into(),
            ok,
            detail: detail.into(),
        });
        ok
    }
}

/// Builds and fully verifies the export for slot 1 (the slot does not change the content
/// apart from the file name).
pub fn validate(p: &Profile) -> ValidationReport {
    validate_slot(p, 1).0
}

/// Like [`validate`] for a given slot; also returns the packed file on success.
pub fn validate_slot(p: &Profile, slot: u32) -> (ValidationReport, Option<Vec<u8>>) {
    let mut c = Checks(Vec::new());
    let mut warnings = Vec::new();
    let (np, fixes) = rules::normalize(p);
    for f in &fixes {
        warnings.push(format!("Adjusted automatically: {}", f.message));
    }
    let conflicts = rules::conflicts(&np);
    let blocks: Vec<_> = conflicts.iter().filter(|x| x.severity == "block").collect();
    for w in conflicts.iter().filter(|x| x.severity != "block") {
        warnings.push(w.message.clone());
    }
    c.add(
        "No blocking conflicts",
        blocks.is_empty(),
        if blocks.is_empty() {
            "All choices are compatible".to_string()
        } else {
            blocks
                .iter()
                .map(|b| b.message.clone())
                .collect::<Vec<_>>()
                .join(" ")
        },
    );
    let fail = |c: Checks, warnings, file: String| {
        (
            ValidationReport {
                ok: false,
                checks: c.0,
                warnings,
                file_name: file,
                bytes: 0,
                flag_count: 0,
            },
            None,
        )
    };
    if !blocks.is_empty() {
        return fail(c, warnings, String::new());
    }

    let (save, file_name) = match template::build_export(&np, slot) {
        Ok(x) => x,
        Err(e) => {
            c.add("Build save", false, e.to_string());
            return fail(c, warnings, String::new());
        }
    };
    c.add(
        "Build save",
        true,
        format!("{} ({})", file_name, save.file_name),
    );
    let bytes = le::write(&save);

    let body = match le::unpack(&bytes) {
        Ok(b) => {
            c.add(
                "Checksum and compression",
                true,
                "CRC-32/BZIP2 trailer verified, zlib chunks decode",
            );
            b
        }
        Err(e) => {
            c.add("Checksum and compression", false, e.to_string());
            return fail(c, warnings, file_name);
        }
    };
    let parsed = match SaveData::read(&body) {
        Ok(s) => {
            c.add("Dry parse", true, format!("Save version {}", s.version));
            s
        }
        Err(e) => {
            c.add("Dry parse", false, e.to_string());
            return fail(c, warnings, file_name);
        }
    };
    c.add(
        "Byte-identical re-serialize",
        parsed.write() == body,
        "Parsed save writes back to the same bytes",
    );
    c.add(
        "Character export structure",
        parsed.is_export()
            && parsed.base_level_name == template::BASE_LEVEL
            && parsed.squad_raw.len() == 4,
        format!("{}, no squad, no world section", parsed.base_level_name),
    );

    let pl = &parsed.player;
    let id_ok = pl.first_name == np.first_name.trim()
        && pl.is_female == (np.gender == Gender::Female)
        && pl.player_class == np.class
        && pl.level == np.level.clamp(1, 60)
        && pl.origin == np.origin as u8
        && pl.notoriety == np.notoriety as u8
        && parsed.plot.get_bool(4639) == pl.is_female
        && parsed.plot.get_int(1) == np.origin as i32
        && parsed.plot.get_int(2) == np.notoriety as i32;
    c.add(
        "Identity round-trip",
        id_ok,
        format!(
            "{} {} {} level {}",
            pl.first_name,
            if pl.is_female { "female" } else { "male" },
            pl.player_class.label(),
            pl.level
        ),
    );

    // Every chosen option's full effect is present in the parsed plot table.
    let cat = Catalog::get();
    let mut bad = Vec::new();
    let mut n = 0;
    for d in &cat.decisions {
        let Some(v) = np.choices.get(&d.key) else {
            continue;
        };
        n += 1;
        let ok = if let Some(b) = d.bool {
            parsed.plot.get_bool(b) == v.as_bool().unwrap_or(false)
        } else {
            match v.as_str().and_then(|o| d.options.get(o)) {
                Some(e) => template::effect_holds(&parsed.plot, e),
                None => false,
            }
        };
        if !ok {
            bad.push(d.label.clone());
        }
    }
    c.add(
        "Decisions written",
        bad.is_empty(),
        if bad.is_empty() {
            format!("{n} decisions read back as chosen")
        } else {
            format!("Mismatch: {}", bad.join(", "))
        },
    );
    let pr = crate::estimate::paragon_renegade(&np);
    c.add(
        "Paragon / Renegade",
        parsed.plot.get_int(47) == pr.paragon && parsed.plot.get_int(46) == pr.renegade,
        format!("Paragon {} / Renegade {}", pr.paragon, pr.renegade),
    );
    c.add(
        "End-game state",
        parsed.plot.get_bool(6530) && parsed.plot.get_bool(6795) && !parsed.plot.get_bool(6894),
        "Game_Complete and ME_Complete set, New Game+ marker clear",
    );
    if np.choice_str("councilor").is_some() {
        warnings.push(
            "The human councilor flags (5434/5435) are written, but no real save has confirmed them yet.".into(),
        );
    }
    if np.head_morph.is_none() {
        warnings.push("No custom face: Shepard uses the default look. Import one from your own save to keep a face.".into());
    }

    let flag_count = parsed.plot.set_bools().len();
    let ok = c.0.iter().all(|x| x.ok);
    let len = bytes.len();
    (
        ValidationReport {
            ok,
            checks: c.0,
            warnings,
            file_name,
            bytes: len,
            flag_count,
        },
        ok.then_some(bytes),
    )
}
