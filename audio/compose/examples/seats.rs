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
        let got = compose::vau::score(&name, &text, move |f| {
            let up = dir.parent().unwrap().to_path_buf();
            [dir.join(format!("{f}.vau")), up.join(format!("{f}.vau")), dir.join(f)]
                .iter()
                .find_map(|p| std::fs::read_to_string(p).ok())
                .or_else(|| compose::vau::shelf(f))
        });
        println!("DONE {}", got.err().map(|e| e.to_string()).unwrap_or_default());
    }
    // Songs that write themselves: sixteen of every genre.
    for genre in compose::vau::GENRES {
        for number in 1..=16 {
            println!("PAGE songs/{}#{number}", genre.replace(' ', "-"));
            let got = compose::vau::page(genre, number)
                .and_then(|text| compose::vau::score("song", &text, compose::vau::shelf));
            println!("DONE {}", got.err().unwrap_or_default());
        }
    }
}
