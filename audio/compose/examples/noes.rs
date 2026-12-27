//! Scratch: what a page may say, and what the language answers.
use compose::vau;

const HEAD: &str = r#"(use "forms")
(phrase theme (seq (tune (5 1) (4 1/2) (3 1/2) (- 1) (5 1)) (tune (6 1) (5 1) (- 2))))
(phrase way (chords (1 4)))
(phrase beat (grid (kick "X--X--X---X-----") (snare "--------X-------") (hats "x-")))
(phrase opening (shape 1 0 1 0))
(phrase riff (pulse "X--X--X---X-----" (free (low (low (tune (1 4)))))))
"#;

fn main() {
    let text = std::fs::read_to_string("../audio/compose/examples/noes.txt").unwrap();
    for wish in text.split("\n=== ").filter(|w| !w.trim().is_empty()) {
        let (name, rest) = wish.trim_start_matches("=== ").split_once('\n').unwrap();
        let mut parts = rest.split("\n--\n");
        let players = parts.next().unwrap().trim();
        let song = parts.next().unwrap().trim();
        let above = parts.next().unwrap_or("").trim();
        let page = format!(
            "{HEAD}{above}\n(song t (bpm 140) (key e phrygian) (players (drums kit) (lead viola) {players})\n{song})\n"
        );
        let said = match vau::score("page", &page, vau::shelf) {
            Ok((_, said)) => format!("YES {}", said.join(" | ")),
            Err(e) => format!("NO  {}", e.replace('\n', " ")),
        };
        println!("@@ {name}\n     {said}");
    }
    let own = "../audio/compose/songs/hand/torn-open.vau";
    let page = std::fs::read_to_string(own).unwrap();
    match vau::score(own, &page, |b: &str| vau::shelf(b)) {
        Ok((_, said)) => println!("@@ THE PAGE plays; {}", said.join(" | ")),
        Err(e) => println!("@@ THE PAGE is refused: {e}"),
    }
    match vau::facts::facts(own, &page, |b: &str| vau::shelf(b)) {
        Ok(f) => {
            for s in &f.sections {
                println!("SECTION {} {}..{}", s.role, s.from + 1, s.to);
                for l in &s.lines {
                    println!(
                        "   {} notes {} | {}",
                        l.who,
                        l.notes,
                        l.said.replace('\n', " ")
                    );
                }
            }
        }
        Err(e) => println!("facts: {e}"),
    }
    let song = vau::song(own, &page, |b: &str| vau::shelf(b));
    if let Ok(song) = song {
        use vau::music::What;
        let of = |from: f64, to: f64| -> Vec<String> {
            let mut all: Vec<String> = (song.music.events.iter())
                .filter(|e| e.part.as_deref() == Some("guitars"))
                .filter(|e| from <= e.at.to_f64() + 1e-9 && e.at.to_f64() < to - 1e-9)
                .filter_map(|e| match &e.what {
                    What::Note { pitch, .. } => {
                        Some(format!("{:.2} note {pitch}", (e.at.to_f64() - from) * 16.0))
                    }
                    What::Turn { word, to, .. } => Some(format!(
                        "{:.2} {word} {to:?}",
                        (e.at.to_f64() - from) * 16.0
                    )),
                    _ => None,
                })
                .collect();
            all.sort();
            all
        };
        for (a, b) in [
            (12.0, 16.0),
            (16.0, 20.0),
            (24.0, 28.0),
            (56.0, 60.0),
            (68.0, 72.0),
        ] {
            let (first, now) = (of(12.0, 16.0), of(a, b));
            println!(
                "GUITAR bars {}..{}: {} things, the first drop's own: {}",
                a + 1.0,
                b,
                now.len(),
                first == now
            );
        }
        for (a, b) in [(60.0, 64.0), (64.0, 68.0), (68.0, 72.0)] {
            let (first, now) = (of(12.0, 16.0), of(a, b));
            println!(
                "DIFF bars {}..: only then {:?}; only now {:?}",
                a + 1.0,
                first
                    .iter()
                    .filter(|x| !now.contains(x))
                    .take(4)
                    .collect::<Vec<_>>(),
                now.iter()
                    .filter(|x| !first.contains(x))
                    .take(4)
                    .collect::<Vec<_>>()
            );
        }
        let mut alone = song.clone();
        alone
            .music
            .events
            .retain(|e| e.part.is_none() || e.part.as_deref() == Some("guitars"));
        alone.press = (0.0, 0.0);
        let score = vau::play::score(&alone).unwrap().0;
        let audio = compose::pattern::measure::render(&score, 1.0).unwrap();
        let rate = compose::pattern::lower::RATE as f64;
        let mono: Vec<f32> = audio.chunks(2).map(|c| 0.5 * (c[0] + c[1])).collect();
        for from in [12, 16, 20, 24, 32, 36, 40, 44, 56, 60, 64, 68] {
            let at = |b: f64| (b * 240.0 / 140.0 * rate) as usize;
            let cut = &mono[at(from as f64)..at(from as f64 + 4.0)];
            let (mut all, mut high, mut mid) = (0.0f64, 0.0f64, 0.0f64);
            dsp::measure::spectra(cut, 4096, 2048, |bins| {
                for (k, p) in bins.iter().enumerate().skip(1) {
                    let hz = k as f64 * rate / 4096.0;
                    all += f64::from(*p);
                    if hz >= 2000.0 {
                        high += f64::from(*p);
                    }
                    if (300.0..2000.0).contains(&hz) {
                        mid += f64::from(*p);
                    }
                }
            });
            let rms = (cut.iter().map(|x| f64::from(x * x)).sum::<f64>() / cut.len() as f64).sqrt();
            println!(
                "TORN bars {}..{}: {:.1} dB, {:.0} % of it 300 to 2000 Hz, {:.1} % over 2000 Hz",
                from + 1,
                from + 4,
                20.0 * rms.log10(),
                100.0 * mid / all,
                100.0 * high / all
            );
        }
    }
    for (name, line) in [
        (
            "a gesture round two players",
            "(shaped drive (shape 6) (guitars riff) (other riff))",
        ),
        (
            "a gesture nobody has, round a player",
            "(shaped press (shape 2 6) (guitars riff))",
        ),
        (
            "a word that is none, round a player",
            "(shaped wibble (shape 2 6) (guitars riff))",
        ),
        (
            "a gesture inside the player",
            "(guitars (shaped drive (shape 6) riff))",
        ),
    ] {
        let page = format!(
            "{HEAD}\n(song t (bpm 140) (key e phrygian) (players (guitars thall) (other sludge))\n(section 4 full 0.9 {line} (other riff)))\n"
        );
        match vau::song("page", &page, vau::shelf) {
            Ok(s) => {
                let turns: Vec<String> = s
                    .music
                    .events
                    .iter()
                    .filter(|e| matches!(e.what, vau::music::What::Turn { .. }))
                    .take(3)
                    .map(|e| format!("{:?}", e.part))
                    .collect();
                let ok = vau::play::score(&s)
                    .map(|_| "scored")
                    .unwrap_or("refused at the score");
                println!("SWALLOWED? {name}: turns belong to {turns:?}; {ok}");
            }
            Err(e) => println!("SWALLOWED? {name}: {}", e.to_string().replace('\n', " ")),
        }
    }
}
