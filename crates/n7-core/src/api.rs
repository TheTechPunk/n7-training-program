//! Flat API used by the Tauri app and the CLI.

use std::path::Path;

use serde_json::Value;

use crate::install::{ExportOptions, ExportResult, SaveFolderInfo};
use crate::profile::{Profile, PROFILE_SCHEMA};
use crate::validate::ValidationReport;
use crate::{format, install, model, rules, validate, Error, Result};

pub fn get_model() -> Value {
    model::get_model()
}

pub fn default_profile() -> Profile {
    Profile::default()
}

pub fn evaluate(p: &Profile) -> rules::Evaluation {
    rules::evaluate(p)
}

pub fn apply_fix(p: &Profile, rule_id: &str, fix_index: usize) -> Result<Profile> {
    rules::apply_fix(p, rule_id, fix_index)
}

pub fn apply_preset(p: &Profile, preset_id: &str) -> Result<Profile> {
    rules::apply_preset(p, preset_id)
}

pub fn validate(p: &Profile) -> ValidationReport {
    validate::validate(p)
}

pub fn detect_save_folder() -> SaveFolderInfo {
    install::detect_save_folder()
}

pub fn export_save(p: &Profile, opts: ExportOptions) -> Result<ExportResult> {
    install::export(p, &opts)
}

pub fn load_profile(path: &Path) -> Result<Profile> {
    let text = std::fs::read_to_string(path)?;
    let v: Value = serde_json::from_str(&text)?;
    match v.get("schema").and_then(|s| s.as_u64()) {
        Some(s) if s as u32 <= PROFILE_SCHEMA => {}
        Some(s) => {
            return Err(Error::Profile(format!(
                "profile schema {s} is newer than this app understands ({PROFILE_SCHEMA}); update N7 Training Program"
            )))
        }
        None => return Err(Error::Profile("not an N7 Training Program profile (no schema field)".into())),
    }
    let mut p: Profile = serde_json::from_value(v)?;
    p.schema = PROFILE_SCHEMA;
    Ok(p)
}

pub fn save_profile(path: &Path, p: &Profile) -> Result<()> {
    std::fs::write(path, serde_json::to_string_pretty(p)?)?;
    Ok(())
}

/// Copies the custom face (head morph) and face code from one of the user's own saves.
pub fn import_face(p: &Profile, save_path: &Path) -> Result<Profile> {
    let bytes = std::fs::read(save_path)?;
    let codec = format::detect(&bytes)?;
    let (morph, code) = codec.read_head_morph(&bytes)?;
    if morph.is_none() && code.trim().is_empty() {
        return Err(Error::Profile(
            "that save uses the default face, so there is nothing to import".into(),
        ));
    }
    let mut out = p.clone();
    if morph.is_some() {
        out.head_morph = morph;
    }
    if !code.trim().is_empty() {
        out.face_code = code;
    }
    Ok(out)
}
