//! Scratch: who hires a grand, and a song with its pedal and without.
use compose::pattern::{lower::RATE, measure, tower::genre::Sound};
use compose::vau::{self, music::What, play::Instrument};

const ALL: &[(&str, &str)] = &[
    ("black metal", "depressive"), ("black metal", "atmospheric"), ("black metal", "raw"),
    ("thall", "void"), ("thall", "doom"), ("thall", "deathcore"), ("thall", "melodeath"),
    ("dungeon synth", "procession"), ("dungeon synth", "crypt"),
    ("baroque", "fugue"), ("baroque", "concerto"),
    ("witch house", "drag"), ("witch house", "chapel"), ("witch house", "static"), ("witch house", "hex"),
    ("dubstep", "brostep"), ("dubstep", "colorbass"), ("dubstep", "deep"), ("dubstep", "riddim"), ("dubstep", "tearout"),
    ("trap", "atlanta"), ("trap", "phonk"), ("trap", "pluggnb"), ("trap", "rage"), ("trap", "ukdrill"),
    ("breakcore", "dark"), ("breakcore", "gaze"), ("breakcore", "lolicore"), ("breakcore", "mashcore"),
    ("breakcore", "melodic"), ("breakcore", "metal"), ("breakcore", "neurofunk"), ("breakcore", "raggacore"),
    ("breakcore", "war"), ("breakcore", "witch"), ("living", "-"),
];

fn made(genre: &str, style: &str, n: u64) -> Result<vau::play::Song, String> {
    let page = match style {
        "-" => vau::page(genre, n)?,
        _ => vau::page_as(genre, style, n)?,
    };
    vau::song("page", &page, vau::shelf).map_err(|e| e.to_string())
}

fn grands(song: &vau::play::Song) -> Vec<(String, usize, f64, f64, usize)> {
    let end = song.music.len.0.to_f64();
    (song.players.iter())
        .filter(|p| matches!(p.instrument, Instrument::Sound(Sound::Grand)))
        .filter_map(|p| {
            let own = song.music.events.iter().filter(|e| e.part.as_ref() == Some(&p.name) && matches!(e.what, What::Note { .. }));
            let (notes, lasts) = own.fold((0, 0.0), |(n, l), e| (n + 1, l + e.len.to_f64()));
            let foot = p.sounds.iter().filter(|s| s.0 == "pedal").flat_map(|s| &s.1).filter(|w| w.to > 0.0);
            let (down, catches) = foot.fold((0.0, 0), |(d, c), w| (d + w.end.to_f64() - w.at.to_f64(), c + 1));
            (notes > 0).then(|| (p.name.to_string(), notes, lasts / notes as f64 * 240.0 / f64::from(song.bpm), down / end, catches))
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["count"] => {
            for (genre, style) in ALL {
                let (mut songs, mut refused, mut said) = (0, 0, Vec::new());
                for n in 0..40 {
                    let Ok(song) = made(genre, style, n) else {
                        refused += 1;
                        continue;
                    };
                    let g = grands(&song);
                    songs += usize::from(!g.is_empty());
                    for (who, notes, long, down, catches) in g {
                        said.push(format!("    {genre}/{style} {n} {who} bpm {} notes {notes} each {long:.2} s, pedal {:.0} % of the song, {catches} catches", song.bpm, 100.0 * down));
                    }
                }
                println!("COUNT {genre}/{style}: {songs} of 40, refused {refused}");
                said.iter().for_each(|s| println!("{s}"));
            }
        }
        ["ab", all @ ..] => {
            for one in all.chunks(3) {
                let [genre, style, n] = one else { panic!("genre style n") };
                let genre = genre.replace('_', " ");
                let song = made(&genre, style, n.parse().unwrap()).unwrap();
                for (g, what) in [(grands(&song), "grand")] {
                    println!("AB {genre}/{style} {n} {what}: {g:?}");
                }
                let sec = 240.0 / f64::from(song.bpm);
                for p in song.players.iter().filter(|p| matches!(p.instrument, Instrument::Sound(Sound::Grand))) {
                    for w in p.sounds.iter().filter(|s| s.0 == "pedal").flat_map(|s| &s.1).filter(|w| w.to > 0.0) {
                        println!("CATCH {style} {:.3} {:.3} {}", w.at.to_f64() * sec, w.end.to_f64() * sec, w.to);
                    }
                    for e in song.music.events.iter().filter(|e| e.part.as_ref() == Some(&p.name)) {
                        if let What::Note { pitch, .. } = e.what {
                            println!("NOTE {style} {:.3} {:.3} {pitch}", e.at.to_f64() * sec, e.len.to_f64() * sec);
                        }
                    }
                }
                for (alone, later) in [(false, 0), (true, 0), (true, 6), (true, 12)] {
                    for pedal in [false, true] {
                        if later > 0 && !pedal {
                            continue;
                        }
                        let mut s = song.clone();
                        // (So many hundredths of a second later down.)
                        for w in s.players.iter_mut().flat_map(|p| &mut p.sounds).filter(|w| w.0 == "pedal").flat_map(|w| &mut w.1) {
                            let by = compose::pattern::time::Q::sixteenths((f64::from(later) / 100.0 / sec * 3840.0).round() as i64);
                            let by = by.over(compose::pattern::time::Q::bars(240)).unwrap();
                            if w.to > 0.0 {
                                w.at = w.at.plus(by).unwrap().min(w.end);
                            } else if w.end > w.at {
                                w.end = w.end.plus(by).unwrap();
                            }
                        }
                        if !pedal {
                            s.players.iter_mut().for_each(|p| p.sounds.retain(|w| w.0 != "pedal"));
                        }
                        if alone {
                            let its: Vec<_> = (s.players.iter()).filter(|p| matches!(p.instrument, Instrument::Sound(Sound::Grand))).map(|p| p.name.clone()).collect();
                            s.music.events.retain(|e| e.part.as_ref().is_none_or(|w| its.contains(w)));
                        }
                        let score = vau::play::score(&s).map_err(|e| e.0).unwrap().0;
                        let audio = measure::render(&score, 4.0).map_err(|e| e.0).unwrap();
                        // Fifty-millisecond levels: how much of it is silence, and how loud its quiet half is.
                        let mut each: Vec<f64> = (audio.chunks(2 * RATE as usize / 20))
                            .map(|c| 10.0 * (c.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / c.len() as f64).max(1e-12).log10())
                            .collect();
                        let loud = dsp::measure::loudness(&audio, RATE as f32);
                        each.sort_by(f64::total_cmp);
                        let at = |q: f64| each[(q * (each.len() - 1) as f64) as usize];
                        let name = format!("{}-{style}-{n}-{}-{}{}.wav", genre.replace(' ', "-"), if alone { "piano-alone" } else { "song" }, if pedal { "after" } else { "before" }, if later > 0 { format!("-{later}") } else { String::new() });
                        println!("AB {name}: {loud:.1} LUFS, levels at 25/50/75/95 %: {:.1} {:.1} {:.1} {:.1} dB", at(0.25), at(0.5), at(0.75), at(0.95));
                        let mut w = synth::play::wav::Writer::create_new(std::path::Path::new(&name)).unwrap();
                        w.push(&audio).and_then(|()| w.finish()).unwrap();
                    }
                }
            }
        }
        _ => panic!("count | ab GENRE STYLE N .."),
    }
}
