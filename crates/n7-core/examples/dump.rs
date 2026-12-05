//! Developer tool: dumps a save as JSON (analysis only).
fn main() {
    for p in std::env::args().skip(1) {
        let b = std::fs::read(&p).unwrap();
        let body = n7_core::format::le::unpack(&b).unwrap();
        let s = n7_core::format::le_data::SaveData::read(&body).unwrap();
        let again = n7_core::format::le::write(&s);
        let same = again == b;
        let body_same = s.write() == body;
        let mut v = serde_json::to_value(&s).unwrap();
        v["plot"] = serde_json::json!({"bools": s.plot.set_bools(), "ints": s.plot.ints, "nwords": s.plot.bool_words.len(), "floats": s.plot.floats});
        if let Some(h) = v["player"]["head_morph"].as_object_mut() {
            for k in [
                "lod0_vertices",
                "lod1_vertices",
                "lod2_vertices",
                "lod3_vertices",
            ] {
                h.insert(k.into(), serde_json::json!("…"));
            }
        }
        v["trailing"] = serde_json::json!(s.trailing.len());
        v["squad_raw"] = serde_json::json!(s.squad_raw.len());
        eprintln!(
            "{p}: file_identical={same} body_identical={body_same} trailing={}",
            s.trailing.len()
        );
        println!("{}", serde_json::to_string(&v).unwrap());
    }
}
