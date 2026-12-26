use compose::pattern::score::Part;
use compose::vau::{self, music::What};
fn main() {
    for swing in [50, 51, 53, 54, 56, 57, 62, 66] {
        for (kind, steps) in [
            ("sixteen", vec!["1/4"; 16]),
            ("thirtytwo", vec!["1/8"; 32]),
            ("triplet", vec!["1/3"; 12]),
            ("sextuplet", vec!["1/6"; 24]),
            (
                "irregular",
                vec![
                    "1/7", "2/7", "4/7", "1/5", "3/5", "1/5", "1/9", "2/9", "2/3", "5/11", "6/11",
                ],
            ),
            ("long", vec!["1/4", "3/4", "1/8", "7/8", "1/4", "7/4"]),
        ] {
            for shape in [false, true] {
                if shape && matches!(kind, "irregular" | "long") {
                    continue;
                }
                let mut notes = String::new();
                for (i, t) in steps.iter().enumerate() {
                    let force = if i % 2 == 0 { "0.5" } else { "2" };
                    let m = if shape {
                        String::new()
                    } else {
                        format!(" (bow-force {force})")
                    };
                    notes.push_str(&format!(" (1 {t}{m})"));
                }
                let mut line = format!("(free (tune {notes}))");
                if shape {
                    line = format!("(shaped (bow-force {}) (shape 0.5 2) {line})", steps[0]);
                }
                let page = format!(
                    "(use \"forms\") (song t (bpm 120) (key d minor) (swing {swing}) (players (drums tr808) (lead cello (bow-force 1.2)) (low808 808-spinz)) (section 2 full (drums (loop (grid (kick \"-X--------------\")))) (low808 (loop (low (low (free (tune (- 1/4) (1 1) (- 11/4))))))) (lead (loop {line}))))"
                );
                println!("ID {kind} {swing} {shape}");
                let song = match vau::song("page", &page, vau::shelf) {
                    Ok(s) => s,
                    Err(e) => {
                        println!("ERR {e}");
                        continue;
                    }
                };
                let mut w: Vec<_> = song
                    .music
                    .events
                    .iter()
                    .filter(|e| {
                        e.part.as_deref() == Some("lead") && matches!(e.what, What::Note { .. })
                    })
                    .map(|e| e.at)
                    .collect();
                w.sort();
                let (score, said) = match vau::play::score(&song) {
                    Ok(s) => s,
                    Err(e) => {
                        println!("ERR {:?}", e);
                        continue;
                    }
                };
                for (k, (name, part)) in score.parts().iter().enumerate() {
                    if *name != "lead" {
                        continue;
                    }
                    let Part::Voiced { voice, .. } = part else {
                        println!("OTHER {name}");
                        continue;
                    };
                    let ts = score.turned(k);
                    let Some(turn) = ts.iter().find(|t| t.word == "bow-force") else {
                        println!("NO TURN");
                        continue;
                    };
                    let mut seats = voice.placed();
                    seats.sort_by_key(|q| q.0);
                    println!("SIZE {} {} {:?}", w.len(), seats.len(), said);
                    for (i, (&at, (t, l, _))) in w.iter().zip(&seats).enumerate() {
                        println!(
                            "AT {i} {} {} {} {} {}",
                            at.to_f64(),
                            t.to_f64(),
                            l.to_f64(),
                            turn.at(at).unwrap_or(-1.),
                            turn.at(*t).unwrap_or(-1.)
                        );
                    }
                }
            }
        }
    }
}
