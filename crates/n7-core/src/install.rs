//! Finding the LE1 save folder, backing it up and writing the export.
//!
//! Portable by design: no registry access, and nothing is written outside the chosen
//! `Save\ME1` folder (the new `Char\Char_NN.pcsav` and the `N7-Backups` copy).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::format::le;
use crate::profile::Profile;
use crate::{validate, Error, Result};

#[derive(Clone, Debug, Serialize)]
pub struct SaveFolderInfo {
    pub found: bool,
    /// `...\Save\ME1`
    pub path: String,
    /// `...\Save\ME1\Char`
    pub char_dir: String,
    pub existing: Vec<String>,
    pub next_slot: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct ExportOptions {
    /// `Save\ME1` folder; detected when absent.
    pub folder: Option<String>,
    /// Char slot 1-99; the first free slot when absent.
    pub slot: Option<u32>,
    pub backup: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            folder: None,
            slot: None,
            backup: true,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ExportResult {
    pub path: String,
    pub backup_path: Option<String>,
    pub file_name: String,
}

const REL: [&str; 4] = ["BioWare", "Mass Effect Legendary Edition", "Save", "ME1"];

/// Candidate `Save\ME1` folders, most likely first.
pub fn candidates() -> Vec<PathBuf> {
    let mut docs = Vec::new();
    if let Some(d) = dirs::document_dir() {
        docs.push(d);
    }
    if let Some(h) = dirs::home_dir() {
        docs.push(h.join("Documents"));
        docs.push(h.join("OneDrive").join("Documents"));
    }
    if let Ok(od) = std::env::var("OneDrive") {
        docs.push(PathBuf::from(od).join("Documents"));
    }
    let mut out: Vec<PathBuf> = Vec::new();
    for d in docs {
        let p = REL.iter().fold(d, |p, s| p.join(s));
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn char_files(char_dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(char_dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .filter_map(|e| e.file_name().into_string().ok())
                .filter(|n| n.to_ascii_lowercase().ends_with(".pcsav"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn slot_of(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    lower
        .strip_prefix("char_")?
        .strip_suffix(".pcsav")?
        .parse()
        .ok()
}

pub fn folder_info(me1: &Path) -> SaveFolderInfo {
    let char_dir = me1.join("Char");
    let existing = char_files(&char_dir);
    let used: Vec<u32> = existing.iter().filter_map(|n| slot_of(n)).collect();
    let next_slot = (1..=99).find(|s| !used.contains(s)).unwrap_or(99);
    SaveFolderInfo {
        found: me1.is_dir(),
        path: me1.display().to_string(),
        char_dir: char_dir.display().to_string(),
        existing,
        next_slot,
    }
}

pub fn detect_save_folder() -> SaveFolderInfo {
    let c = candidates();
    let hit = c
        .iter()
        .find(|p| p.is_dir())
        .or(c.first())
        .cloned()
        .unwrap_or_else(|| REL.iter().collect());
    folder_info(&hit)
}

fn timestamp() -> String {
    let (sod, d, m, y) = crate::template::now_utc();
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        sod / 3600,
        sod / 60 % 60,
        sod % 60
    )
}

fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        let to = dst.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &to)?;
        } else {
            fs::copy(e.path(), to)?;
        }
    }
    Ok(())
}

/// Validates, backs up, writes and re-reads the export.
pub fn export(p: &Profile, opts: &ExportOptions) -> Result<ExportResult> {
    let me1 = match &opts.folder {
        Some(f) if !f.trim().is_empty() => PathBuf::from(f.trim()),
        _ => PathBuf::from(detect_save_folder().path),
    };
    let info = folder_info(&me1);
    let slot = opts.slot.unwrap_or(info.next_slot);
    let (report, bytes) = validate::validate_slot(p, slot);
    let bytes = match (report.ok, bytes) {
        (true, Some(b)) => b,
        _ => {
            let why: Vec<String> = report
                .checks
                .iter()
                .filter(|c| !c.ok)
                .map(|c| format!("{}: {}", c.label, c.detail))
                .collect();
            return Err(Error::Profile(format!(
                "validation failed. {}",
                why.join("; ")
            )));
        }
    };
    let char_dir = me1.join("Char");
    let target = char_dir.join(&report.file_name);
    let has_files = !info.existing.is_empty();
    if target.exists() && !opts.backup {
        return Err(Error::Profile(format!(
            "{} already exists. Turn on backup or pick another slot.",
            report.file_name
        )));
    }
    let mut backup_path = None;
    if opts.backup && has_files {
        let dst = me1.join("N7-Backups").join(timestamp()).join("Char");
        copy_dir(&char_dir, &dst)?;
        backup_path = Some(dst.display().to_string());
    }
    fs::create_dir_all(&char_dir)?;
    let tmp = char_dir.join(format!(".{}.n7tmp", report.file_name));
    fs::write(&tmp, &bytes)?;
    fs::rename(&tmp, &target)?;
    let back = fs::read(&target)?;
    if back != bytes {
        return Err(Error::Profile(
            "the written file does not match; check the disk".into(),
        ));
    }
    le::read(&back)?;
    Ok(ExportResult {
        path: target.display().to_string(),
        backup_path,
        file_name: report.file_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots() {
        assert_eq!(slot_of("Char_07.pcsav"), Some(7));
        assert_eq!(slot_of("John00_44.pcsav"), None);
    }
}
