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
                for &n in &ids {
                    let song = vau::piece(genre, n).unwrap();
                    let print = hear(&song.beats);
                    let cell = print
                        .line
                        .windows(16)
                        .find(|w| answer(w, 3).is_some())
                        .unwrap();
                    let style = vau::style(genre, n).unwrap();
                    println!(
                        "held {genre} {style} {n} {} {shape:?} {cell:?}",
                        print.player
                    );
                }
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
fn desk_placements_survive_seating() {
    use crate::pattern::score::{Out, Part};
    use crate::vau::play;
    let mut counts = [0; 5];
    for g in vau::GENRES {
        for n in 61000..61050 {
            let page = vau::page(g, n).unwrap();
            let song = vau::song("book", &page, vau::shelf).unwrap();
            let (score, _) = play::score(&song).unwrap();
            for (who, part) in score.parts() {
                let Some(player) = song
                    .players
                    .iter()
                    .find(|p| Some(&*p.name) == who.split_whitespace().next())
                else {
                    continue;
                };
                let out = match part {
                    Part::Voiced { out, .. } | Part::Tape { out, .. } => out,
                    Part::Pads(p) => &p.out,
                    Part::Wobble(p) => &p.out,
                    Part::Guitars(p) => &p.out,
                    Part::Kit(_) => continue,
                };
                let Out::Strip(s) = out else {
                    continue;
                };
                counts[0] += 1;
                assert_eq!(s.track.pan, player.channel.pan, "{g} {n} {who}");
                counts[1] += i32::from(player.channel.pan != 0.);
                if let Some(hz) = player.cut {
                    assert_eq!(s.highpass.points().first().unwrap().1, hz, "{g} {n} {who}");
                    counts[2] += 1;
                }
                if player.channel.echo.is_some() {
                    assert_eq!(s.track.echo, player.channel.echo, "{g} {n} {who}");
                    counts[3] += 1;
                }
                if player.channel.room.is_some() {
                    assert_eq!(s.track.room, player.channel.room, "{g} {n} {who}");
                    counts[4] += 1;
                }
            }
        }
    }
    assert!(
        counts[0] > 2000 && counts[1] > 100 && counts[2] > 25 && counts[3] > 100 && counts[4] > 100,
        "{counts:?}"
    );
}
