//! `n7`: build, validate and inspect ME1 LE character exports from the command line.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use n7_core::{api, format, template};

const USAGE: &str = "\
N7 Training Program command line

USAGE:
  n7 default-profile                       Print the default profile as JSON
  n7 build <profile.json> -o <out.pcsav> [--slot N]
                                           Build a synthetic Char export
  n7 validate <profile.json>               Build in memory and verify it
  n7 inspect <save.pcsav>                  Summarize a save and detect its decisions
  n7 detect                                Show the detected LE1 save folder
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn arg_after(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn run(args: &[String]) -> Result<(), String> {
    let s = |e: n7_core::Error| e.to_string();
    match args.first().map(String::as_str) {
        Some("default-profile") => out(&api::default_profile()),
        Some("build") => {
            let profile = args.get(1).ok_or("missing <profile.json>")?;
            let outp = arg_after(args, "-o").ok_or("missing -o <out.pcsav>")?;
            let slot: u32 = arg_after(args, "--slot")
                .map(|v| v.parse().map_err(|_| "bad --slot"))
                .transpose()?
                .unwrap_or(1);
            let p = api::load_profile(Path::new(profile)).map_err(s)?;
            let (report, bytes) = n7_core::validate::validate_slot(&p, slot);
            let bytes = bytes.ok_or_else(|| {
                let failed: Vec<String> = report
                    .checks
                    .iter()
                    .filter(|c| !c.ok)
                    .map(|c| format!("{}: {}", c.label, c.detail))
                    .collect();
                format!("validation failed: {}", failed.join("; "))
            })?;
            std::fs::write(PathBuf::from(&outp), &bytes).map_err(|e| e.to_string())?;
            for w in &report.warnings {
                eprintln!("note: {w}");
            }
            eprintln!(
                "wrote {outp} ({} bytes, {} plot flags set); copy it to Save\\ME1\\Char\\{}",
                bytes.len(),
                report.flag_count,
                report.file_name
            );
            Ok(())
        }
        Some("validate") => {
            let profile = args.get(1).ok_or("missing <profile.json>")?;
            let p = api::load_profile(Path::new(profile)).map_err(s)?;
            let r = api::validate(&p);
            out(&r)?;
            if r.ok {
                Ok(())
            } else {
                Err("validation failed".into())
            }
        }
        Some("inspect") => {
            let path = args.get(1).ok_or("missing <save.pcsav>")?;
            let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
            let codec = format::detect(&bytes).map_err(s)?;
            let sum = codec.summarize(&bytes).map_err(s)?;
            let decisions: serde_json::Map<String, serde_json::Value> =
                template::detect_decisions(&sum.plot)
                    .into_iter()
                    .map(|(k, v)| (k, v.unwrap_or(serde_json::Value::Null)))
                    .collect();
            let mut v = serde_json::to_value(&sum).map_err(|e| e.to_string())?;
            v["plot"] = serde_json::json!({
                "bools_set": sum.plot.set_bools().len(),
                "paragon": sum.plot.get_int(47),
                "renegade": sum.plot.get_int(46),
            });
            v["decisions"] = decisions.into();
            out(&v)
        }
        Some("detect") => out(&api::detect_save_folder()),
        _ => {
            print!("{USAGE}");
            Ok(())
        }
    }
}

fn out<T: serde::Serialize + ?Sized>(v: &T) -> Result<(), String> {
    println!(
        "{}",
        serde_json::to_string_pretty(v).map_err(|e| e.to_string())?
    );
    Ok(())
}
