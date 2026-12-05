//! In-app updater for the portable exe.
//!
//! Checks the latest GitHub Release of the public repo, downloads `N7TrainingProgram.exe`
//! and its `.sig`, verifies the Ed25519 signature against the key built into the app,
//! then swaps the running exe in place (the old one is removed after restart) and
//! relaunches. Nothing is written outside the exe's own folder.

use std::io::Read;

use n7_core::update_sig;
use serde::Serialize;

const REPO: &str = "TheTechPunk/n7-training-program";
const ASSET: &str = "N7TrainingProgram.exe";
const UA: &str = concat!("N7TrainingProgram/", env!("CARGO_PKG_VERSION"), " (updater)");
const MAX_EXE: u64 = 200 * 1024 * 1024;

#[derive(Serialize, Clone)]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub available: bool,
    pub notes: String,
    pub page_url: String,
    exe_url: Option<String>,
    sig_url: Option<String>,
}

fn parse_ver(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_ver(latest), parse_ver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .build()
        .into()
}

fn get_bytes(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    let resp = agent()
        .get(url)
        .header("User-Agent", UA)
        .header("Accept", "application/octet-stream")
        .call()
        .map_err(|e| format!("download failed: {e}"))?;
    let mut buf = Vec::new();
    resp.into_body()
        .into_reader()
        .take(limit)
        .read_to_end(&mut buf)
        .map_err(|e| format!("download failed: {e}"))?;
    Ok(buf)
}

pub fn check() -> Result<UpdateInfo, String> {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let body = agent()
        .get(&url)
        .header("User-Agent", UA)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("could not reach GitHub: {e}"))?
        .into_body()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let latest = v["tag_name"].as_str().unwrap_or("").to_string();
    let asset = |name: &str| {
        v["assets"].as_array().and_then(|a| {
            a.iter()
                .find(|x| x["name"] == name)
                .and_then(|x| x["browser_download_url"].as_str().map(String::from))
        })
    };
    let exe_url = asset(ASSET);
    let sig_url = asset(&format!("{ASSET}.sig"));
    let current = env!("CARGO_PKG_VERSION").to_string();
    Ok(UpdateInfo {
        available: is_newer(&latest, &current) && exe_url.is_some() && sig_url.is_some(),
        current,
        latest,
        notes: v["body"].as_str().unwrap_or("").chars().take(4000).collect(),
        page_url: v["html_url"].as_str().unwrap_or("").to_string(),
        exe_url,
        sig_url,
    })
}

/// Downloads, verifies and swaps in the new exe. The caller restarts the app afterwards.
pub fn install() -> Result<String, String> {
    let info = check()?;
    if !info.available {
        return Err(format!("Already up to date (v{}).", info.current));
    }
    let exe = get_bytes(info.exe_url.as_deref().unwrap(), MAX_EXE)?;
    let sig = String::from_utf8(get_bytes(info.sig_url.as_deref().unwrap(), 1024)?)
        .map_err(|_| "signature file is not text".to_string())?;
    if !update_sig::verify(update_sig::UPDATE_PUBLIC_KEY, &exe, &sig) {
        return Err("The download's signature did not verify, so it was not installed.".into());
    }
    if exe.len() < 2 || &exe[..2] != b"MZ" {
        return Err("The download is not a Windows program, so it was not installed.".into());
    }
    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = current.parent().ok_or("exe has no folder")?;
    let tmp = dir.join(format!(".{ASSET}.update"));
    std::fs::write(&tmp, &exe).map_err(|e| format!("could not write next to the exe: {e}"))?;
    let res = self_replace::self_replace(&tmp).map_err(|e| format!("could not replace the exe: {e}"));
    let _ = std::fs::remove_file(&tmp);
    res?;
    Ok(info.latest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_compare() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("v1.0", "0.9.9"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.1.0", "0.2.0"));
        assert!(!is_newer("", "0.1.0"));
    }
}
