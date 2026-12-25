use crate::vau::{self, Beat, Sound};
use ear::{NAMES, Print, answer, distance, hear, turns};
use std::collections::BTreeMap;

#[path = "../../../examples/alike/ear.rs"]
mod ear;

// Chords higher than the melody, and a lower line that never changes
// between the songs, should have no say in comparing the tunes.
fn plant(who: &str, key: f32, mut at: f64, speed: f64, tune: &[i32]) -> Print {
    let mut beats = Vec::new();
    for (i, &p) in tune.iter().enumerate() {
        let mut add = |who: &str, n| {
            beats.push(Beat {
                at,
                who: who.to_string(),
                what: Sound::Note(key + n),
            })
        };
        add(who, p as f32);
        add("bass", -24. + (i % 3) as f32);
        add("keys", 12.);
        add("keys", 16. + (i % 3) as f32);
        at += if i % 3 == 0 { 0.5 } else { 0.25 } / speed;
    }
    hear(&beats)
}

#[test]
fn a_new_key_player_or_pace_is_not_a_new_tune() {
    let tune = [0, 2, -2, 1, 0, 2, -2, 1, 0, 2, 4, 6, 4, 2, 0, -2];
    let other = [0, -5, 2, -3, 5, 0, 7, 2, 10, 5, 12, 7, 15, 10, 17, 12];
    let a = plant("flute", 60., 0., 1., &tune);
    let b = plant("bow", 67., 7., 0.5, &tune);
    let c = plant("flute", 60., 0., 1., &other);
    assert_eq!(a.player, "flute");
    assert_eq!(b.player, "bow");
    assert_eq!(answer(&a.line, 0).unwrap(), [1, 1, 1, -1, -1, -1, -1]);
    assert_eq!(turns(answer(&a.line, 3).unwrap()), [1, -1]);
    assert_eq!(answer(&c.line, 3), None);
    assert_eq!(a.patterns[0], b.patterns[0], "{}", NAMES[0]);
    assert_ne!(a.patterns[0], c.patterns[0]);
    assert_eq!(a.patterns[1], c.patterns[1], "{}", NAMES[1]);
    assert_ne!(a.patterns[1], b.patterns[1]);
    assert!(distance(&a, &b).unwrap() < 0.01);
    // c shares all the timing and six out of twelve contour windows
    // (the first nine moves alternate), but no interval windows.
    assert_eq!(distance(&a, &c), Some(0.5));
    let separate = [0, 0, 4, 7, 7, 2, 1, 1, -3, -7, -7, 0, 2, 2, 6, 8];
    let d = plant("flute", 60., 0., 1., &separate);
    // A repeated note in every window: now only the rhythm matches.
    assert!(distance(&a, &d).unwrap() > 0.65);
}

#[test]
fn a_broken_chord_above_the_tune_is_still_a_chord() {
    let mut beats = Vec::new();
    for (i, pitch) in [72., 76., 79., 84.]
        .into_iter()
        .cycle()
        .take(16)
        .enumerate()
    {
        for (who, p) in [("high", pitch), ("lead", 60. + (i % 5) as f32)] {
            beats.push(Beat {
                at: i as f64 / 8.,
                who: who.into(),
                what: Sound::Note(p),
            });
        }
    }
    let song = hear(&beats);
    assert_eq!(song.player, "lead");
    assert_ne!(song.patterns[0], song.patterns[8]);
    assert_eq!(song.patterns[6], song.patterns[8]);
}

// Conditional null: within each answer, keep its number of rises, falls
// and flat steps, but give every ordering equal weight. Flat steps have
// no effect on turns, so count just the ways to place the rises among
// the moving steps. E.g. +++---- has one chance in 35 of a single peak.
fn shuffled(directions: &[i32]) -> BTreeMap<Vec<i32>, f64> {
    let n = directions.iter().filter(|&&d| d != 0).count();
    let up = directions.iter().filter(|&&d| d > 0).count();
    let mut counts = BTreeMap::new();
    let mut total = 0.;
    for mask in 0..(1u32 << n) {
        if mask.count_ones() as usize == up {
            let shape = turns(
                (0..n)
                    .map(|i| if mask & (1 << i) == 0 { -1 } else { 1 })
                    .collect(),
            );
            *counts.entry(shape).or_default() += 1.;
            total += 1.;
        }
    }
    for count in counts.values_mut() {
        *count /= total;
    }
    counts
}

// Probability that at least k independent songs give this answer. Each
// song has its own chance p; never count the repetitions within a song.
fn at_least(k: usize, chances: impl Iterator<Item = f64>) -> f64 {
    let mut mass = vec![1.];
    for p in chances {
        mass.push(0.);
        for i in (1..mass.len()).rev() {
            mass[i] = mass[i] * (1. - p) + mass[i - 1] * p;
        }
        mass[0] *= 1. - p;
    }
    mass.into_iter().skip(k).sum()
}

#[test]
fn chances_count_orderings_not_songs_or_sections() {
    let chances = shuffled(&[1, 1, 1, -1, -1, -1, -1]);
    assert_eq!(chances[&[1, -1][..]], 1. / 35.);
    assert_eq!(at_least(2, [0.25, 0.5, 1.].into_iter()), 0.625);
}

#[test]
fn different_genres_do_not_all_answer_a_repeated_cell_the_same_way() {
    // At most fourteen nonempty shapes (two directions to start in,
    // one to seven runs). Bonferroni over every shape and genre before
    // even asking that the same excess occur in two different genres.
    let threshold = 0.05 / (14 * vau::GENRES.len()) as f64;
    let mut excess = BTreeMap::<_, Vec<_>>::new();
    for genre in vau::GENRES {
        let mut songs = BTreeMap::<_, Vec<_>>::new();
        let mut draws = Vec::new();
        for number in 61500..61564 {
            let song = vau::piece(genre, number).unwrap();
            if let Some(reply) = answer(&hear(&song.beats).line, 3) {
                draws.push(shuffled(&reply));
                songs.entry(turns(reply)).or_default().push(number);
            }
        }
        for (shape, ids) in songs {
            let p = at_least(
                ids.len(),
                draws
                    .iter()
                    .map(|draw| draw.get(&shape).copied().unwrap_or(0.)),
            );
            if p < threshold {
                excess.entry(shape).or_default().push((genre, p, ids));
            }
        }
    }
    excess.retain(|_, genres| genres.len() >= 2);
    assert!(
        excess.is_empty(),
        "same turns after a repeated cell (genre, chance, songs): {excess:?}"
    );
}

#[test]
#[ignore]
fn heard_player_audit() {
    use crate::pattern::score::{Part, Voiced};
    use crate::vau::{music::What, play};
    use synth::instruments::node;
    for g in vau::GENRES {
        for n in 61000..61100 {
            let style = vau::style(g, n).unwrap();
            let tag = format!("{style} {n}");
            let page = vau::page(g, n).unwrap();
            let song = vau::song("book", &page, vau::shelf).unwrap();
            play::REACHED.lock().unwrap().clear();
            play::MOVED.lock().unwrap().clear();
            let (score, said) = play::score(&song).unwrap();
            if !said.is_empty() {
                println!("said {tag} {said:?}");
            }
            for x in play::MOVED.lock().unwrap().iter() {
                println!("moved {tag} {x}");
            }
            let get = |name: &str| {
                let p = song.players.iter().find(|p| &*p.name == name).unwrap();
                let line = page.lines().nth(p.at.line as usize - 1).unwrap();
                let inst = line
                    .split(&format!("({name} "))
                    .nth(1)
                    .unwrap_or(line)
                    .split_whitespace()
                    .next()
                    .unwrap_or("?")
                    .trim_end_matches(')');
                format!("{tag} {name} {inst}")
            };
            for (name, r, low, line) in play::REACHED.lock().unwrap().iter() {
                let played = play::gathered(line, *r, *low);
                let mut changed = Vec::new();
                let mut out = Vec::new();
                for (&(at, _, p), to) in line.iter().zip(played) {
                    let item = (at.to_f64(), p, to);
                    if p < r.0 || p > r.1 {
                        out.push(item);
                    }
                    if p != to {
                        changed.push(item);
                    }
                }
                if !changed.is_empty() {
                    println!(
                        "fold {} {r:?} n={} out={} changed={} {:?} {:?} in={:?}",
                        get(name),
                        line.len(),
                        out.len(),
                        changed.len(),
                        out.first(),
                        changed.first(),
                        changed.iter().find(|(_, p, _)| (r.0..=r.1).contains(p))
                    );
                }
            }
            for p in &song.players {
                let tag = get(&p.name);
                let mut notes = Vec::new();
                let mut tape = Vec::new();
                for e in song
                    .music
                    .events
                    .iter()
                    .filter(|e| e.part.as_ref() == Some(&p.name))
                {
                    match &e.what {
                        What::Note { pitch, .. } => {
                            notes.push((e.at.to_f64(), e.len.to_f64(), *pitch))
                        }
                        What::Read(r) => {
                            if tape.is_empty() {
                                tape.push((e.at.to_f64(), r.reel.name.to_string()));
                            }
                        }
                        _ => (),
                    }
                }
                if !tape.is_empty() {
                    println!(
                        "tape {tag} {} {}",
                        tape[0].0,
                        tape[0].1.chars().take(55).collect::<String>()
                    );
                }
                if notes.is_empty() {
                    continue;
                }
                let mut parts = Vec::new();
                let mut bends = Vec::new();
                for (name, part) in score
                    .parts()
                    .iter()
                    .filter(|(name, _)| name.split_whitespace().next() == Some(&*p.name))
                {
                    let mut count = 0;
                    match part {
                        Part::Voiced { voice, .. } => {
                            count = voice.placed().len();
                            if let Some(b) = voice.any().downcast_ref::<Voiced<node::Band>>() {
                                for x in &b.notes {
                                    if let Some(gl) = x.v.glide {
                                        bends.push((x.at.to_f64(), x.len.to_f64(), gl.to()));
                                    }
                                }
                            }
                        }
                        Part::Guitars(b) => {
                            count = b.notes.len();
                            for x in &b.notes {
                                if let Some(gl) = x.v.glide {
                                    bends.push((x.at.to_f64(), x.len.to_f64(), gl.to()));
                                }
                            }
                        }
                        Part::Wobble(b) => {
                            count = b.notes.len();
                            for x in &b.notes {
                                if let Some(gl) = x.v.glide {
                                    bends.push((x.at.to_f64(), x.len.to_f64(), gl.to()));
                                }
                            }
                        }
                        Part::Pads(b) => count = b.notes.len(),
                        _ => (),
                    }
                    parts.push((*name, count));
                }
                notes.sort_by(|a, b| a.0.total_cmp(&b.0));
                let chord = notes.array_windows().find(|[a, b]| a.0 == b.0);
                let overlapping = notes
                    .array_windows()
                    .find(|[a, b]| a.0 < b.0 && a.0 + a.1 > b.0 + 1e-5);
                if let Some(overlap) = overlapping {
                    println!("overlap {tag} {overlap:?}");
                }
                if let Some([a, _]) = chord {
                    let pitches = notes
                        .iter()
                        .filter(|x| x.0 == a.0)
                        .map(|x| x.2)
                        .collect::<Vec<_>>();
                    println!("chord {tag} {} {pitches:?} {parts:?}", a.0);
                }
                if !bends.is_empty() || parts.iter().map(|(_, n)| n).sum::<usize>() != notes.len() {
                    println!(
                        "seat {tag} {} {:?} {parts:?} chord={chord:?} bend={} {:?}",
                        notes.len(),
                        notes.first(),
                        bends.len(),
                        bends.first()
                    );
                }
            }
            for (k, key) in ["bend", "accent", "short", "joined"].iter().enumerate() {
                let mut erased = song.clone();
                let mut seen = BTreeMap::<_, Vec<_>>::new();
                for e in &mut erased.music.events {
                    if let What::Note {
                        pitch,
                        bend,
                        accent,
                        short,
                        joined,
                        ..
                    } = &mut e.what
                    {
                        let on = match k {
                            0 => std::mem::take(bend) != 0.,
                            1 => std::mem::take(accent),
                            2 => std::mem::take(short),
                            _ => std::mem::take(joined),
                        };
                        if on && let Some(name) = &e.part {
                            seen.entry(name.clone())
                                .or_default()
                                .push((e.at.to_f64(), *pitch));
                        }
                    }
                }
                if seen.is_empty() {
                    continue;
                }
                let clean = play::score(&erased).unwrap().0;
                for (name, notes) in seen {
                    let different = score
                        .parts()
                        .iter()
                        .zip(clean.parts())
                        .any(|(a, b)| a.0.split_whitespace().next() == Some(&*name) && a != b);
                    println!(
                        "gesture {} {key} {} {:?} changed={different}",
                        get(&name),
                        notes.len(),
                        notes.first()
                    );
                }
            }
        }
    }
    panic!("audit");
}

#[test]
#[ignore]
fn heard_player_controls() {
    use crate::pattern::{score::Part, tower::cello::PerformedCello};
    use crate::vau::{music::What, play};
    for genre in vau::GENRES {
        for n in 61000..61040 {
            let style = vau::style(genre, n).unwrap();
            let tag = format!("{style} {n}");
            let page = vau::page(genre, n).unwrap();
            let song = vau::song("book", &page, vau::shelf).unwrap();
            play::REACHED.lock().unwrap().clear();
            let score = play::score(&song).unwrap().0;
            let reached = std::mem::take(&mut *play::REACHED.lock().unwrap());
            for (name, r, low, line) in reached {
                let mut played = play::gathered(&line, r, low);
                let mut notes = line
                    .into_iter()
                    .zip(played.drain(..))
                    .map(|((at, len, p), q)| (at, len, p, q))
                    .collect::<Vec<_>>();
                notes.sort_by(|a, b| a.0.cmp(&b.0).then(a.3.total_cmp(&b.3)));
                let mut ends = Vec::new();
                let mut excess = Vec::new();
                for &(at, len, p, q) in &notes {
                    let j = ends.iter().position(|&end| end <= at).unwrap_or(ends.len());
                    if j >= 6 {
                        excess.push((at.to_f64(), p, q, j));
                    }
                    if j == ends.len() {
                        ends.push(at.plus(len).unwrap());
                    } else {
                        ends[j] = at.plus(len).unwrap();
                    }
                }
                let mut parts = Vec::new();
                for (who, part) in score
                    .parts()
                    .iter()
                    .filter(|(who, _)| who.split_whitespace().next() == Some(&*name))
                {
                    if let Part::Voiced { voice, .. } = part {
                        parts.push((*who, voice.placed().len()));
                    }
                }
                if !excess.is_empty() && parts.len() == 6 {
                    let at = excess[0].0;
                    let sounding = notes
                        .iter()
                        .filter(|x| x.0.to_f64() <= at && x.0.plus(x.1).unwrap().to_f64() > at)
                        .map(|x| (x.0.to_f64(), x.1.to_f64(), x.3))
                        .collect::<Vec<_>>();
                    println!(
                        "excess {tag} {name} n={} cut={} first={:?} sounding={sounding:?} {parts:?}",
                        notes.len(),
                        excess.len(),
                        excess.first()
                    );
                }
            }
            let mut less = song.clone();
            for e in &mut less.music.events {
                if let What::Note { bend, .. } = &mut e.what {
                    *bend = 0.;
                }
            }
            let plain = play::score(&less).unwrap().0;
            for ((who, a), (_, b)) in score.parts().iter().zip(plain.parts()) {
                if let (Part::Voiced { voice: x, .. }, Part::Voiced { voice: y, .. }) = (a, b)
                    && let (Some(x), Some(y)) = (
                        x.any().downcast_ref::<PerformedCello>(),
                        y.any().downcast_ref::<PerformedCello>(),
                    )
                    && x != y
                {
                    println!("bow {tag} {who} same={}", x.part() == y.part());
                }
            }
            for (k, flag) in ["loose", "varied", "moving", "free"].iter().enumerate() {
                let mut p = page.clone();
                let mut count = 0;
                let pat = format!("({flag} ");
                while let Some(i) = p.find(&pat) {
                    if k == 3 {
                        p.replace_range(i..i + pat.len(), "(seq ");
                    } else {
                        let len = p[i + pat.len()..]
                            .find(|c: char| c.is_whitespace() || c == ')')
                            .unwrap();
                        p.replace_range(i..i + pat.len() + len, &format!("({flag}\n0"));
                    }
                    count += 1;
                }
                if count == 0 {
                    continue;
                }
                let changed = vau::song("book", &p, vau::shelf).unwrap();
                let clean = play::score(&changed).unwrap().0;
                let mut diffs = Vec::new();
                for ((name, part), (_, other)) in score.parts().iter().zip(clean.parts()) {
                    if part != other {
                        diffs.push(*name);
                    }
                }
                println!(
                    "control {tag} {flag} occurrences={count} same={} {diffs:?}",
                    score == clean
                );
            }
            if n >= 61012 {
                continue;
            }
            for flag in [
                "hall", "press", "weight", "heat", "mics", "skins", "feet", "cut", "pan", "room",
                "echo",
            ] {
                let mut copy = song.clone();
                match flag {
                    "hall" => copy.hall = (1., 0.6),
                    "press" => copy.press = (0., 0.),
                    "weight" => copy.weight = 5.,
                    "heat" => {
                        for e in &mut copy.music.events {
                            if let What::Section { heat, .. } = &mut e.what {
                                *heat = 0.5;
                            }
                        }
                    }
                    _ => {
                        for p in &mut copy.players {
                            match flag {
                                "mics" => p.mics = [-30., 1.8, 6000., 0.1],
                                "skins" => p.skins = [-5.; 4],
                                "feet" => p.feet = if p.feet > 1 { 1 } else { 2 },
                                "cut" => p.cut = None,
                                "pan" => p.channel.pan = 0.,
                                "room" => p.channel.room = None,
                                "echo" => p.channel.echo = None,
                                _ => (),
                            }
                        }
                    }
                }
                let clean = play::score(&copy).unwrap().0;
                let mut diffs = Vec::new();
                for ((name, part), (_, other)) in score.parts().iter().zip(clean.parts()) {
                    if part != other {
                        diffs.push(*name);
                    }
                }
                println!("setting {tag} {flag} same={} {diffs:?}", score == clean);
            }
        }
    }
    panic!("controls");
}
