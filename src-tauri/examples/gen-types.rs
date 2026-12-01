fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/bindings");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("Ordner anlegen");
    ltx_lib::bindings::export_all(&dir).expect("Export fehlgeschlagen");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("Ordner lesen")
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
        .filter(|n| n.ends_with(".ts") && n != "index.ts")
        .collect();
    names.sort();
    for n in &names {
        let p = dir.join(n);
        let text = std::fs::read_to_string(&p).expect("Datei lesen");
        let clean: String = text.lines().filter(|l| !l.trim_start().starts_with("//")).map(|l| format!("{l}\n")).collect();
        let clean = clean.trim_start_matches('\n');
        std::fs::write(&p, clean).expect("Datei schreiben");
    }
    let body: String = names
        .iter()
        .map(|n| format!("export type * from \"./{}\";\n", n.trim_end_matches(".ts")))
        .collect();
    std::fs::write(dir.join("index.ts"), body)
        .expect("index.ts schreiben");
    println!("Bindings geschrieben: {}", dir.display());
}
