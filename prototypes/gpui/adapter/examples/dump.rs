use serde_json::Value;
fn main() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");
    let catalog: Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}/src/bikecraft/data/catalog.json")).unwrap()).unwrap();
    let res = bikecraft_core::Resources::from_catalog(&catalog).unwrap();
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}/examples/albarda-m.json")).unwrap()).unwrap();
    let t = std::time::Instant::now();
    let p = bikecraft_presentation::preview_switchable(&doc, "side", &res).unwrap();
    eprintln!("preview {:?}", t.elapsed());
    let o = p.as_object().unwrap();
    for (k, v) in o { let s = v.to_string(); println!("{k}: {}", &s[..s.len().min(300)]); }
    std::fs::write("/tmp/proto-side.svg", p["svg"].as_str().unwrap_or("")).ok();
}
