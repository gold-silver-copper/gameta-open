//! SCRATCH: what a score holds, as text that does not name its types, and a
//! mark of each song of the door and of vau.
use crate::door::{self, Band, Genre, Scale, Setting};
use crate::pattern::measure;
use crate::pattern::score::{Dubbed, Pads, Part, Rigged, Score, Tape, Voice, Wobble};
use std::hash::{DefaultHasher, Hash, Hasher};

fn who(v: &dyn Voice) -> String {
    let a = v.any();
    if let Some(g) = a.downcast_ref::<Rigged>() {
        format!("guitar {:?} {} {} {:?}", g.guitar, g.takes, g.spread, g.notes)
    } else if let Some(p) = a.downcast_ref::<Pads>() {
        format!("pad {:?} {:?}", p.setting, p.notes)
    } else if let Some(w) = a.downcast_ref::<Wobble>() {
        wobble(w)
    } else if let Some(d) = a.downcast_ref::<Dubbed>() {
        format!("copy {} {:?} {:?} {:?}", deck(&d.tape), d.bpm, d.crush, d.struck)
    } else {
        format!("{v:?}")
    }
}

fn wobble(w: &Wobble) -> String {
    format!("wobble {:?} {:?} {:?} {:?} {:?} {:?}", w.preset, w.notes, w.mouth, w.fold, w.throat, w.drive)
}

fn deck(t: &Tape) -> String {
    let mut take = t.take.clone();
    let players: Vec<String> = std::mem::take(&mut take.players).iter().map(|v| who(v.as_ref())).collect();
    format!("{take:?} {:?} {:?} [{}]", t.grid, t.phrases, players.join("; "))
}

pub fn score(s: &Score) -> String {
    let c = &s.chart;
    let mut text = format!("{c:?}\n{:?}\n", s.buses());
    for (k, (name, p)) in s.parts().iter().enumerate() {
        let what = match p {
            Part::Guitars(g) => format!("guitar {:?} {} {} {:?} | {:?}", g.guitar, g.takes, 1.0f32, g.notes, &g.out),
            Part::Pads(p) => format!("{} | {:?}", who(p), &p.out),
            Part::Wobble(w) => format!("{} | {:?}", who(w), &w.out),
            Part::Voiced { voice, out: o } => format!("{} | {:?}", who(voice.as_ref()), o),
            Part::Tape { tape, out: o } => format!("{} | {:?}", deck(tape), o),
        };
        text += &format!("{name}: {what} {:?}\n", s.turned(k));
    }
    text
}

fn mark(x: &impl Hash) -> u64 {
    let mut h = DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

fn sound(s: &Score) -> u64 {
    let audio = measure::render(s, 1.0).unwrap();
    mark(&audio.iter().map(|v| v.to_bits()).collect::<Vec<_>>())
}

const OWN: [Genre; 3] = [door::DUNGEON_SYNTH, door::BLACK_METAL, door::BAROQUE];

fn bands() -> Vec<(String, Band)> {
    use crate::door::chair;
    let mut all = Vec::new();
    for write in OWN {
        for play in OWN {
            all.push((format!("{} by {}", write.name, play.name), Band::of(&write).borrow(&play, &[0, 1, 2, 3, 4])));
        }
        for (name, setting) in [
            ("slow", Setting { tempo: Some((60.0, 72.0)), ..Setting::default() }),
            ("in d", Setting { key: Some(2), ..Setting::default() }),
            ("major", Setting { scale: Some(Scale::MAJOR), ..Setting::default() }),
            ("phrygian", Setting { scale: Some(Scale::PHRYGIAN), ..Setting::default() }),
        ] {
            all.push((format!("{} {name}", write.name), Band { setting, ..Band::of(&write) }));
        }
    }
    all.push(("storm".into(), Band::of(&door::BLACK_METAL).borrow(&door::DUNGEON_SYNTH, &[chair::PAD, chair::LEAD])));
    all.push(("fjell".into(), Band::of(&door::BLACK_METAL).borrow(&door::DUNGEON_SYNTH, &[chair::PAD])));
    all
}

pub fn door(songs: u64, heard: u64) {
    for (name, band) in bands() {
        for seed in (0..songs).chain([1 << 40, u64::MAX]) {
            for (speed, tempo) in [(0.5, None), (0.0, None), (1.0, None), (0.5, Some(97.0))] {
                let said = match band.printed(seed, speed, tempo) {
                    Ok((s, sheet, strikes)) => {
                        let sound = if seed != 0 && seed <= heard && speed == 0.5 && tempo.is_none() { sound(&s) } else { 0 };
                        format!("{:016x} {:016x} {:016x} {sound:016x} {} parts", mark(&score(&s)), mark(&sheet), mark(&strikes), s.parts().len())
                    }
                    Err(e) => format!("refused {e}"),
                };
                println!("{name} {seed} {speed} {tempo:?}: {said}");
            }
        }
    }
}

pub fn vau(songs: u64, heard: u64) {
    for genre in crate::vau::GENRES {
        for n in 1..=songs {
            let said = match crate::vau::piece(genre, n) {
                Ok(p) => {
                    let sound = if n <= heard { sound(&p.score) } else { 0 };
                    format!("{:016x} {sound:016x} {} parts", mark(&score(&p.score)), p.score.parts().len())
                }
                Err(e) => format!("refused {e}"),
            };
            println!("{genre} {n}: {said}");
        }
    }
}
