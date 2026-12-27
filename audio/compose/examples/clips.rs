//! Scratch: the worst storm of two songs, three ways.
use compose::pattern::measure;
use compose::vau;

fn main() -> Result<(), String> {
    for (style, n) in [("depressive", 14), ("atmospheric", 17)] {
        let p = vau::styled("black metal", style, n)?;
        let from = p.page.find("(players").unwrap();
        // (The riff guitar alone, in its own sound and in others.)
        let own = p.page.find("(phrase sound-of-guitars").unwrap();
        assert!(own < from, "the sounds stand before the players");
        let mut deep = 0;
        let end = own
            + p.page[own..]
                .char_indices()
                .find(|(_, c)| {
                    deep += i32::from(*c == '(') - i32::from(*c == ')');
                    deep == 0
                })
                .unwrap()
                .0;
        let sound = p.page[own..=end]
            .trim_start_matches("(phrase sound-of-guitars")
            .trim();
        let sound = &sound[..sound.len() - 1];
        let ways: Vec<(&str, String)> = vec![
            ("its own", sound.to_owned()),
            ("an octave down", sound.to_owned()),
            ("eight-string", "(eight-string)".into()),
        ];

        for (solo, sound) in ways {
            if sound.contains("then") {
                continue;
            }
            let mut page = p.page.clone();
            page.replace_range(own..=end, &format!("(phrase sound-of-guitars {sound})"));
            if solo == "an octave down" {
                let was = "(phrase sung (pulse wrist (free theme)))";
                assert!(page.contains(was), "the tune is picked otherwise");
                page = page.replace(was, "(phrase sung (pulse wrist (low (free theme))))");
            }
            let (score, _) = vau::score("page", &page, vau::shelf)?;
            let audio = measure::render(&score, 5.0).map_err(|e| e.0)?;
            let name = format!("{style}-{n}-{}.wav", solo.replace(' ', "-"));
            println!("@@ {name}");
            let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&name))
                .map_err(|e| e.to_string())?;
            w.push(&audio)
                .and_then(|()| w.finish())
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
