//! Optional: run against real saves. Set N7_SAMPLE_DIR to a folder of LE1 .pcsav files.
//! The saves are never part of this repository.

use n7_core::format::{self, le, le_data::SaveData};
use n7_core::template;

fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().map(|x| x == "pcsav").unwrap_or(false) {
                out.push(p);
            }
        }
    }
}

#[test]
fn real_saves_roundtrip() {
    let Ok(dir) = std::env::var("N7_SAMPLE_DIR") else {
        eprintln!("N7_SAMPLE_DIR not set; skipping");
        return;
    };
    let mut files = Vec::new();
    for d in std::env::split_paths(&dir) {
        walk(&d, &mut files);
    }
    let mut n = 0;
    for f in files {
        let bytes = std::fs::read(&f).unwrap();
        if !le::sniff(&bytes) {
            continue; // e.g. GamerProfile.pcsav
        }
        let body = le::unpack(&bytes).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        let s = SaveData::read(&body).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        assert_eq!(s.write(), body, "{}", f.display());
        let sum = format::detect(&bytes).unwrap().summarize(&bytes).unwrap();
        let det = template::detect_decisions(&sum.plot);
        eprintln!(
            "{} export={} {:?}",
            f.display(),
            sum.is_export,
            det.iter()
                .map(|(k, v)| format!(
                    "{k}={}",
                    v.as_ref().map(|v| v.to_string()).unwrap_or("?".into())
                ))
                .collect::<Vec<_>>()
        );
        n += 1;
    }
    assert!(n > 0, "no LE saves found under {dir}");
}
