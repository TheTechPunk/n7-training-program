//! Synthetic exports: every class, gender and decision option builds, round-trips and validates.

use n7_core::catalog::Catalog;
use n7_core::format::{le, le_data::SaveData, Class};
use n7_core::profile::{Gender, Profile};
use n7_core::{rules, template, validate};
use serde_json::Value;

fn assert_valid(p: &Profile, what: &str) {
    let (r, bytes) = validate::validate_slot(p, 3);
    let failed: Vec<_> = r
        .checks
        .iter()
        .filter(|c| !c.ok)
        .map(|c| format!("{}: {}", c.label, c.detail))
        .collect();
    assert!(r.ok, "{what}: {failed:?}");
    let bytes = bytes.unwrap();
    let body = le::unpack(&bytes).expect("checksum");
    let s = SaveData::read(&body).unwrap();
    assert_eq!(s.write(), body, "{what}: body round-trip");
    assert!(s.is_export());
}

#[test]
fn every_class_and_gender() {
    for class in Class::ALL {
        for gender in [Gender::Male, Gender::Female] {
            let mut p = Profile {
                class,
                gender,
                ..Profile::default()
            };
            // Keep the default Liara romance, which suits both genders.
            p.first_name = "Test".into();
            assert_valid(&p, &format!("{class:?} {gender:?}"));
        }
    }
}

#[test]
fn every_decision_option() {
    let cat = Catalog::get();
    let base = Profile::default();
    let (mut built, mut skipped) = (0, 0);
    for d in &cat.decisions {
        let values: Vec<Value> = if d.bool.is_some() {
            vec![true.into(), false.into()]
        } else {
            d.options.keys().map(|k| Value::from(k.as_str())).collect()
        };
        for v in values {
            for gender in [Gender::Male, Gender::Female] {
                let mut p = base.clone();
                p.gender = gender;
                p.choices.insert(d.key.clone(), v.clone());
                // Resolve whatever the rules flag (e.g. Ashley romance needs male + Ashley alive)
                // by taking each block conflict's first fix, like a user clicking it.
                for _ in 0..8 {
                    let Some(c) = rules::conflicts(&p)
                        .into_iter()
                        .find(|c| c.severity == "block")
                    else {
                        break;
                    };
                    p = rules::apply_fix(&p, &c.id, 0).unwrap();
                }
                if rules::conflicts(&p).iter().any(|c| c.severity == "block") {
                    eprintln!("skipped unresolvable {}={} {:?}", d.key, v, gender);
                    skipped += 1;
                    continue;
                }
                built += 1;
                assert_valid(&p, &format!("{}={} {:?}", d.key, v, gender));
            }
        }
    }
    eprintln!("built {built}, skipped {skipped}");
    assert!(
        built > 60 && skipped == 0,
        "built {built}, skipped {skipped}"
    );
}

#[test]
fn detection_matches_choices() {
    let p = Profile::default();
    let (save, name) = template::build_export(&p, 1).unwrap();
    assert_eq!(name, "Char_01.pcsav");
    let (np, _) = rules::normalize(&p);
    for (k, v) in template::detect_decisions(&save.plot) {
        if let Some(want) = np.choices.get(&k) {
            assert_eq!(v.as_ref(), Some(want), "{k}");
        }
    }
}

#[test]
fn bdts_not_done_drops_dlc_flags() {
    let mut p = Profile::default();
    p.choices.insert("balak".into(), "not_done".into());
    let (save, _) = template::build_export(&p, 1).unwrap();
    let cat = Catalog::get();
    for &b in &cat.baseline.bool_groups["DLC_UNC"] {
        assert!(!save.plot.get_bool(b), "DLC flag {b} should be clear");
    }
    assert_eq!(save.plot.get_int(134), 0);
}

#[test]
fn civil_date() {
    assert_eq!(template::civil(0), (0, 1, 1, 1970));
    // 2026-12-05 19:42:25 UTC
    assert_eq!(template::civil(1_796_499_745), (70_945, 5, 12, 2026));
}

#[test]
fn export_to_folder_with_backup() {
    let dir = std::env::temp_dir().join(format!("n7test-{}", std::process::id()));
    let me1 = dir.join("ME1");
    std::fs::create_dir_all(me1.join("Char")).unwrap();
    std::fs::write(me1.join("Char").join("Char_01.pcsav"), b"existing").unwrap();
    let opts = n7_core::install::ExportOptions {
        folder: Some(me1.display().to_string()),
        slot: None,
        backup: true,
    };
    let r = n7_core::install::export(&Profile::default(), &opts).unwrap();
    assert!(r.path.ends_with("Char_02.pcsav"), "{}", r.path);
    let bk = r.backup_path.expect("backup made");
    assert_eq!(
        std::fs::read(std::path::Path::new(&bk).join("Char_01.pcsav")).unwrap(),
        b"existing"
    );
    le::read(&std::fs::read(&r.path).unwrap()).unwrap();
    // Overwriting without backup is refused.
    let opts = n7_core::install::ExportOptions {
        folder: Some(me1.display().to_string()),
        slot: Some(1),
        backup: false,
    };
    assert!(n7_core::install::export(&Profile::default(), &opts).is_err());
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn profile_json_roundtrip() {
    let dir = std::env::temp_dir().join(format!("n7prof-{}.json", std::process::id()));
    let p = Profile::default();
    n7_core::api::save_profile(&dir, &p).unwrap();
    assert_eq!(n7_core::api::load_profile(&dir).unwrap(), p);
    std::fs::remove_file(dir).ok();
}
