//! Prints 16-bar seated score tables (in milliseconds beside the written
//! sixteenth) around the first `full` scene for the three blind listening songs
//! under the exact same blind take letters (X, Y, Z), with no key and no sha.

use compose::pattern::score::{Part, Voiced};
use compose::vau;
use compose::vau::music::What;
use compose::vau::play::{SwingScope, score, set_swing_scope};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Write;
use synth::instruments::node::Kit;

fn midi_name(p: f32) -> String {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
    ];
    let n = p.round() as i32;
    let pc = n.rem_euclid(12) as usize;
    let oct = n.div_euclid(12) - 1;
    format!("{}{oct}", NAMES[pc])
}

fn main() {
    let cases: &[(&str, &str, u64, &str, &[(&str, SwingScope)])] = &[
        (
            "trap",
            "phonk",
            93063,
            "1_phonk_93063",
            &[
                ("X", SwingScope::Band),
                ("Y", SwingScope::Off),
                ("Z", SwingScope::Bass),
            ],
        ),
        (
            "trap",
            "phonk",
            93052,
            "2_phonk_93052",
            &[
                ("X", SwingScope::Bass),
                ("Y", SwingScope::Band),
                ("Z", SwingScope::Off),
            ],
        ),
        (
            "witch house",
            "drag",
            93048,
            "3_drag_93048",
            &[("X", SwingScope::Off), ("Y", SwingScope::Bass)],
        ),
    ];

    for &(genre, style, seed, prefix, takes) in cases {
        let page = vau::page_as(genre, style, seed).expect("page");
        let song = vau::song("p", &page, vau::shelf).expect("song");
        let ms_per_bar = 240_000.0 / f64::from(song.bpm);
        let ms_per_six = ms_per_bar / 16.0;
        let lean_ms = (2.0 * (song.swing - 50.0) / 100.0).clamp(0.0, 0.9) * ms_per_six;

        // Collect section markers so we locate the first `full` scene cleanly.
        let mut sections: Vec<(i64, String, f32)> = Vec::new();
        for e in &song.music.events {
            if let What::Section { role, heat } = &e.what {
                let bar0 = e.at.to_f64().round() as i64;
                sections.push((bar0, role.to_string(), *heat));
            }
        }
        sections.sort_by_key(|s| s.0);
        sections.dedup_by_key(|s| s.0);

        let win_start_bar = sections
            .iter()
            .find(|(_, r, _)| r == "full")
            .map(|(b, _, _)| *b)
            .unwrap_or(0);
        let win_end_bar = win_start_bar + 16;

        // Pre-index written pitched notes per player to annotate seated notes
        // with pitch + slide/bend markers.
        let mut written_notes: BTreeMap<String, Vec<(f64, f32, bool, f32)>> = BTreeMap::new();
        for e in &song.music.events {
            if let What::Note {
                pitch,
                joined,
                bend,
                ..
            } = e.what
                && let Some(who) = e.part.as_deref()
            {
                written_notes.entry(who.to_string()).or_default().push((
                    e.at.to_f64(),
                    pitch,
                    joined,
                    bend,
                ));
            }
        }

        println!(
            "{prefix} ({genre}/{style} #{seed}, bpm={}, swing={:.0}): window bars {}..{} (1-based)",
            song.bpm,
            song.swing,
            win_start_bar + 1,
            win_end_bar
        );

        for &(letter, scope) in takes {
            set_swing_scope(scope);
            let (sc, _) = score(&song).expect("score");

            // Row: (grid_step, seated_ms_bits, player, what, len_ms_opt, seated_ms, grid_ms)
            let mut rows: Vec<(i64, u64, String, String, Option<f64>, f64, f64)> = Vec::new();
            let win_lo = win_start_bar as f64 - 0.02;
            let win_hi = win_end_bar as f64 - 0.001;

            for (part_name, part) in sc.parts() {
                let base = part_name.split_whitespace().next().unwrap_or(*part_name);
                let Part::Voiced { voice, .. } = part else {
                    continue;
                };
                if let Some(kv) = voice.any().downcast_ref::<Voiced<Kit>>() {
                    for n in &kv.notes {
                        let at_b = n.at.to_f64();
                        if at_b < win_lo || at_b >= win_hi {
                            continue;
                        }
                        let raw_six = at_b * 16.0;
                        let mut sf = raw_six.floor() as i64;
                        if raw_six - sf as f64 > 0.85 {
                            sf += 1;
                        }
                        if sf < win_start_bar * 16 || sf >= win_end_bar * 16 {
                            continue;
                        }
                        let seated_ms = at_b * ms_per_bar;
                        let grid_ms = (sf as f64 / 16.0) * ms_per_bar;
                        rows.push((
                            sf,
                            seated_ms.to_bits(),
                            part_name.to_string(),
                            format!("{:?}", n.v.hit.drum),
                            None,
                            seated_ms,
                            grid_ms,
                        ));
                    }
                } else {
                    for (at, len, _vel) in voice.placed() {
                        let at_b = at.to_f64();
                        if at_b < win_lo || at_b >= win_hi {
                            continue;
                        }
                        let raw_six = at_b * 16.0;
                        let mut sf = raw_six.floor() as i64;
                        if raw_six - sf as f64 > 0.85 {
                            sf += 1;
                        }
                        if sf < win_start_bar * 16 || sf >= win_end_bar * 16 {
                            continue;
                        }
                        let seated_ms = at_b * ms_per_bar;
                        let grid_ms = (sf as f64 / 16.0) * ms_per_bar;
                        let len_ms = len.to_f64() * ms_per_bar;

                        // Annotate pitch/slide from nearest written note within 45 ms.
                        let what = written_notes
                            .get(base)
                            .and_then(|wn| {
                                wn.iter()
                                    .min_by(|a, b| {
                                        (a.0 - at_b).abs().total_cmp(&(b.0 - at_b).abs())
                                    })
                                    .filter(|a| (a.0 - at_b).abs() * ms_per_bar < 45.0)
                            })
                            .map(|&(_, pitch, joined, bend)| {
                                let mut s = midi_name(pitch);
                                if joined {
                                    s.push_str(" slide");
                                }
                                if bend.abs() > 0.01 {
                                    s.push_str(&format!(" bend({bend:+.0})"));
                                }
                                s
                            })
                            .unwrap_or_else(|| "Note".to_string());

                        rows.push((
                            sf,
                            seated_ms.to_bits(),
                            part_name.to_string(),
                            what,
                            Some(len_ms),
                            seated_ms,
                            grid_ms,
                        ));
                    }
                }
            }

            rows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));

            let fname = format!("{prefix}_take_{letter}.txt");
            let mut f = File::create(&fname).expect("create txt");
            writeln!(f, "Song: {genre}/{style} #{seed} — Take {letter}").unwrap();
            writeln!(
                f,
                "Tempo: {} BPM | Page swing: {:.0} | Sixteenth: {:.1} ms | Odd-16th swing lean: +{:.1} ms",
                song.bpm, song.swing, ms_per_six, lean_ms
            )
            .unwrap();
            writeln!(
                f,
                "Window: bars {}..{} (16 bars from first full scene)",
                win_start_bar + 1,
                win_end_bar
            )
            .unwrap();
            writeln!(f, "Columns: bar:16th (odd) | grid_ms | seated_ms (delta_from_grid) | len_ms | player | what").unwrap();
            writeln!(f, "{}", "=".repeat(98)).unwrap();

            let mut last_bar = -1i64;
            let mut last_sf = -1i64;
            for (sf, _, player, what, len_opt, seated_ms, grid_ms) in &rows {
                let bar0 = sf.div_euclid(16);
                let step0 = sf.rem_euclid(16);
                if bar0 != last_bar {
                    if let Some((_, role, heat)) = sections.iter().find(|(b, _, _)| *b == bar0) {
                        writeln!(
                            f,
                            "\n--- Bar {} [section: {role}, heat={heat:.2}] ---",
                            bar0 + 1
                        )
                        .unwrap();
                    } else if last_bar != -1 {
                        writeln!(f).unwrap();
                    }
                    last_bar = bar0;
                    last_sf = -1;
                } else if *sf != last_sf && last_sf != -1 {
                    // Subtle visual break when entering/leaving an odd sixteenth.
                    if step0 % 2 == 1 || last_sf.rem_euclid(2) == 1 {
                        writeln!(f).unwrap();
                    }
                }
                last_sf = *sf;
                let odd = if step0 % 2 == 1 { "ODD" } else { "   " };
                let delta = seated_ms - grid_ms;
                let len_s = match len_opt {
                    Some(ms) => format!("{ms:6.1}"),
                    None => "     -".to_string(),
                };
                writeln!(
                    f,
                    "b{:02}:{:02} {odd} | grid={grid_ms:8.1} | seated={seated_ms:8.1} ({delta:+6.1} ms) | len={len_s} | {player:12} | {what}",
                    bar0 + 1,
                    step0
                )
                .unwrap();
            }
            println!("  wrote {fname} ({} events)", rows.len());
        }
    }
}
