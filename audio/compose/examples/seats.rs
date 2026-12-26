//! Bench only (never merged): what every bowed part of every song is given to play.
fn main() {
    let mut pages = Vec::new();
    let mut dirs = vec![std::path::PathBuf::from("../audio/compose/songs")];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "vau") {
                pages.push(p);
            }
        }
    }
    pages.sort();
    for p in pages {
        let text = std::fs::read_to_string(&p).unwrap();
        if !["viola", "violin", "cello", "double-bass"].iter().any(|w| text.contains(w)) {
            continue;
        }
        println!("PAGE {}", p.display());
        let dir = p.parent().unwrap().to_path_buf();
        let name = p.file_stem().unwrap().to_string_lossy().to_string();
        let got = compose::vau::score(&name, &text, move |f| std::fs::read_to_string(dir.join(f)).ok());
        println!("DONE {}", got.err().map(|e| e.to_string()).unwrap_or_default());
    }
}
