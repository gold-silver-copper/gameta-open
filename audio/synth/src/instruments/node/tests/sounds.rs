//! What a row offers ([`super::super::sounds`]) can be left as it is drawn: at
//! both ends of every range it is in tune, about as loud as the row itself, no
//! shriller than an ear likes, and clean; and no two characters are alike.

use super::laws::SECOND;
use super::*;
use crate::instruments::Kind as Role;
use crate::instruments::node::sounds::{BOOK, Draw, Line, of, read, word_of};
use crate::instruments::node::{Brass, Choirs, Listed, Woodwind, blown, sung};
use dsp::measure::{band_power, loudness};

/// What is heard of a row: its loudness (LUFS), how much lies over 3 kHz, how far
/// a held note is off (cents), its sharpest step over its level, and the seconds
/// to speak.
struct Said {
    loud: f32,
    top: f32,
    off: f32,
    step: f32,
    soon: f32,
    /// How much lies from 5 to 12 kHz, where a breath is heard and hardly a note's
    /// overtones; and how far (dB)
    /// 12 to 18 kHz lies under 4 to 7, hertz for hertz: near none is a hiss.
    breath: f32,
    falls: f32,
    /// Its colour: the level (dB) of each third of an octave from 40 Hz, over the
    /// whole.
    colour: Vec<f32>,
}

impl Said {
    /// How far (dB) its colour is from another's, over what is heard of either.
    fn apart(&self, other: &Said) -> f32 {
        let heard = |x: &f32| x.max(-50.0);
        let both = self.colour.iter().zip(&other.colour);
        let (sum, n) = (both.filter(|(a, b)| a.max(**b) > -45.0))
            .map(|(a, b)| (heard(a) - heard(b)).powi(2))
            .fold((0.0, 0.0), |s, d| (s.0 + d, s.1 + 1.0));
        (sum / f32::max(n, 1.0)).sqrt()
    }
}

fn said<K: Listed + Clone>(row: &K, set: &[(&str, f32)]) -> Said {
    let (lo, hi) = row.range();
    let at = |along: f32| (lo + (hi - lo) * along).round();
    let pitches = [at(0.25), at(0.5), at(0.7)];
    let hit = |n: f32| row.hits(n).swap_remove(0).1;
    let mut b = Bench::new(row.clone(), 4, pitches.map(hit).to_vec());
    let long = SECOND as u64;
    for (k, vel) in [0.75, 0.75, 0.75, 0.4].into_iter().enumerate() {
        let (occ, from) = (k as u64 + 1, k as u64 * long);
        b = b.at(from, Ev::On(occ, k % 3, vel, long * 9 / 10));
        b = b.at(from + long * 9 / 10, Ev::Off(occ));
        for (word, x) in set {
            let port = K::PORTS.iter().position(|p| p.word == *word);
            let port = port.unwrap_or_else(|| panic!("no `{word}`")) as u16;
            b.notes.push((occ, port, *x, 0));
            b.node.push((port, vec![(0, *x)]));
        }
    }
    let x = b.hear(4 * SECOND, false).out;
    let mono: Vec<f32> = x.as_chunks::<2>().0.iter().map(|f| f[0]).collect();
    let r = RATE as f32;
    let p = band_power(
        &mono,
        r,
        4_096,
        1_024,
        &[(20.0, 3_000.0), (3_000.0, 20_000.0)],
    );
    let of = [
        (20.0, 20_000.0),
        (5_000.0, 12_000.0),
        (4_000.0, 7_000.0),
        (12_000.0, 18_000.0),
    ];
    let air = band_power(&mono, r, 4_096, 1_024, &of);
    let held = &mono[SECOND + SECOND * 4 / 10..SECOND + SECOND * 85 / 100];
    // (On the strongest of its first harmonics.)
    let hz = dsp::hz(pitches[1]);
    let near = |k: usize, c: i32| {
        let f = hz * k as f32 * 2f32.powf(c as f32 / 1_200.0);
        let turn = std::f32::consts::TAU * f / r;
        let sum = held.iter().enumerate().fold((0.0, 0.0), |s, (i, v)| {
            let a = (turn * i as f32) % std::f32::consts::TAU;
            (s.0 + v * a.cos(), s.1 + v * a.sin())
        });
        f32::hypot(sum.0, sum.1)
    };
    let strong = (1..=4).max_by(|a, b| near(*a, 0).total_cmp(&near(*b, 0)));
    let strong = strong.unwrap_or(1);
    // (The middle of its power there: singers and vibrato spread it.)
    let (sum, all) = (-14..=14).map(|c| 5 * c).fold((0.0, 0.0), |s, c| {
        let power = near(strong, c).powi(2);
        (s.0 + power * c as f32, s.1 + power)
    });
    let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
    let whole = rms(&mono);
    let third = |k: i32| 40.0 * 2f32.powf(k as f32 / 3.0);
    let thirds: Vec<(f32, f32)> = (0..26).map(|k| (third(k), third(k + 1))).collect();
    let thirds = band_power(&mono, r, 4_096, 1_024, &thirds);
    let heard: f32 = thirds.iter().sum();
    let colour = thirds
        .iter()
        .map(|p| 10.0 * (p / heard + 1e-9).log10())
        .collect();
    let part = SECOND / 200;
    let speaks = mono[..SECOND]
        .chunks(part)
        .position(|c| rms(c) > 0.5 * rms(&mono[SECOND / 2..SECOND * 8 / 10]));
    Said {
        loud: loudness(&x, r),
        top: p[1] / (p[0] + p[1]),
        off: sum / all,
        step: mono
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
            / whole,
        breath: air[1] / air[0],
        // (Under 50 dB of the whole nobody hears it.)
        falls: match air[3] < 1e-5 * air[0] {
            true => 99.0,
            false => 10.0 * ((air[2] / 3.0) / (air[3] / 6.0)).log10(),
        },
        soon: speaks.unwrap_or(200) as f32 / 200.0,
        colour,
    }
}

/// (`swing`: how far off a note may be heard, in cents: a soloist's vibrato goes
/// some seventy either way, and what is held is not all of its turns. `near`: how
/// many dB louder or softer than the row itself: a vowel as a voice has it, more.)
/// (`falls`: how far its top falls away, that no breath is a hiss.)
fn offered<K: Listed + Clone>(
    name: &str,
    row: &K,
    swing: f32,
    near: f32,
    falls: f32,
    faults: &mut Vec<String>,
) {
    let own = said(row, &[]);
    let mut tell = |what: &str, set: &[(&str, f32)], most: f32| {
        let s = said(row, set);
        let line = format!(
            "{name}: {what}: {:+.1} dB, over 3 kHz {:.1} % of {:.1}, {:+.0} cents, step {:.2} of {:.2}, speaks in {:.0} ms of {:.0}",
            s.loud - own.loud,
            100.0 * s.top,
            100.0 * own.top,
            s.off,
            s.step,
            own.step,
            1e3 * s.soon,
            1e3 * own.soon
        );
        println!("{line}, its top {:.1} dB down", s.falls);
        let wrong = (s.loud - own.loud).abs() > most
            || s.falls < falls
            || s.top > 0.06 + 1.5 * own.top
            || (s.off - own.off).abs() > swing
            || s.step > 0.5 + 4.0 * own.step
            || s.soon > own.soon + 0.15;
        if wrong {
            faults.push(line);
        }
    };
    let mut alike = Vec::new();
    let draws = of(&name.replace(' ', "-"));
    for draw in draws {
        let chars: Vec<(&str, Line)> = match draw {
            Draw::Of(all) => all.to_vec(),
            Draw::Word(..) => Vec::new(),
        };
        let along = |line: Line, x: f32| -> Vec<(&str, f32)> {
            line.iter().map(|(w, a, b)| (*w, a + (b - a) * x)).collect()
        };
        let middles: Vec<(&str, Said)> = (chars.iter())
            .map(|(what, line)| (*what, said(row, &along(line, 0.5))))
            .collect();
        // (What is called breathy or rough is so to an ear, not by a hair.)
        for (what, x) in &middles {
            let (far, of) = match *what {
                "breathy" => {
                    let more = 10.0 * (x.breath / own.breath).log10();
                    (more, "more of it from 5 to 12 kHz")
                }
                "rough" => (x.apart(&own), "from its own"),
                _ => continue,
            };
            alike.push((far, format!("{name}: {what}: {far:.1} dB {of}")));
        }
        for (k, (a, x)) in middles.iter().enumerate() {
            for (b, y) in middles.iter().skip(k + 1) {
                alike.push((
                    x.apart(y),
                    format!("{name}: {a} and {b}: {:.1} dB apart", x.apart(y)),
                ));
            }
        }
        for (what, line) in chars {
            for end in [0.0, 1.0] {
                let mut set = along(line, end);
                tell(&format!("{what} {set:?}"), &set, near);
                // (And with all else he may have at one end or the other: a
                // breath is softer or louder too.)
                for all in [0.0, 1.0] {
                    set.truncate(line.len());
                    set.extend(draws.iter().filter_map(|d| match d {
                        Draw::Word(w, a, b) => Some((*w, a + (b - a) * all)),
                        Draw::Of(_) => None,
                    }));
                    let which = if all < 0.5 { "least" } else { "most" };
                    tell(
                        &format!("{what} at {end}, all else at its {which}"),
                        &set,
                        near + 3.0,
                    );
                }
            }
        }
        if let Draw::Word(w, a, b) = draw {
            for x in [*a, *b] {
                // (How fast it rocks is heard where it rocks.)
                let rocks = [(*w, x), ("vibrato", 2.0)];
                let of = if *w == "vibrato-speed" {
                    &rocks[..]
                } else {
                    &rocks[..1]
                };
                tell(&format!("{w} {x}"), of, near);
            }
        }
    }
    for (apart, line) in alike {
        println!("{line}");
        if apart < 2.0 {
            faults.push(line);
        }
    }
}

/// The book of kinds is read whole, each of the ways it may be written; and one that
/// is not written so is refused with what is wrong.
#[test]
fn the_book_of_kinds_is_read() {
    let rows = read(BOOK).unwrap().kinds;
    assert!(rows.len() > 130, "{}", rows.len());
    let empty: Vec<_> = rows.iter().filter(|r| r.1.is_empty()).collect();
    assert!(empty.is_empty(), "{empty:?}");
    let said = |text: &'static str| read(text).map(|book| format!("{:?}", book.kinds));
    let plain =
        said("(kinds (a-row b) (one-of (its-own (x 0.5 1.5) (y 2)) (other (x -1))) (z 3 4))");
    let mut both = String::new();
    for row in ["a-row", "b"] {
        let kinds = r#"Of([("its-own", [("x", 0.5, 1.5), ("y", 2.0, 2.0)]), ("other", [("x", -1.0, -1.0)])])"#;
        both += &format!(r#"("{row}", [{kinds}, Word("z", 3.0, 4.0)]), "#);
    }
    assert_eq!(plain.unwrap(), format!("[{}]", both.trim_end_matches(", ")));
    // A table says what the same kinds say one by one.
    let same = [
        "; (a remark\n(kinds r (one-of (columns x y) (a 0..1 2) (b 3 4..5))) ; and another)",
        "(kinds r\n  (one-of (a (x 0 1) (y 2)) (b (x 3) (y 4 5))))",
    ];
    assert_eq!(said(same[0]), said(same[1]));
    let same = [
        "(kinds r (one-of (columns-within 0.5 x y) (a 1 2)))",
        "(kinds r (one-of (a (x 0.5 1.5) (y 1.5 2.5))))",
    ];
    assert_eq!(said(same[0]), said(same[1]));
    for (text, why) in [
        ("(kinds r (x 0 1)", "never closed"),
        ("(kinds r (x 0 1)))", "line 1: a ) too many"),
        (
            "(kind r (x 0 1))",
            "is not (row word ...) or (kinds row ...)",
        ),
        ("(kinds r (x 0 one))", "one is no number"),
        ("(kinds r (x 0 1 2))", "is not (word from to)"),
        (
            "(kinds r (one-of (columns x y) (a 1)))",
            "a has not one of each",
        ),
        (
            "(kinds r (one-of (columns-within 1 x) (a (1))))",
            "should be a word",
        ),
    ] {
        let wrong = said(text).unwrap_err();
        assert!(wrong.contains(why), "{text}: {wrong}");
    }
}

/// What is wrong with the lines of a book: a row of the catalogue without one, two rows of
/// one word, a kind drawn of nobody.
fn unlisted(text: &'static str) -> Vec<String> {
    let book = read(text).unwrap();
    let mut wrong = Vec::new();
    let mut words = std::collections::BTreeSet::new();
    for e in crate::instruments::node::catalogue::catalogue() {
        let word = word_of(e.name());
        if !book.rows.iter().any(|r| r.is == word) {
            wrong.push(format!("{} has no line", e.name()));
        }
        if !words.insert(word) {
            wrong.push(format!("{} is as another is, but for its blanks", e.name()));
        }
    }
    for (who, _) in &book.kinds {
        if !book.rows.iter().any(|r| r.word == *who) {
            wrong.push(format!("kinds of {who}, who has no line"));
        }
    }
    wrong
}

/// Every row has its line, and none is given what it does not say.
#[test]
fn every_row_has_its_line() {
    assert_eq!(unlisted(BOOK), [""; 0]);
    let line = BOOK.lines().find(|l| l.starts_with("(row marimba "));
    let without: &'static str = BOOK.replace(line.unwrap(), "").leak();
    let said = unlisted(without);
    assert!(said.contains(&"marimba has no line".to_owned()), "{said:?}");
    let level = BOOK.replace(
        "(row marimba (kin bars) (level ",
        "(row marimba (kin bars) (lifted ",
    );
    assert_ne!(level, BOOK);
    assert!(read(level.leak()).unwrap_err().starts_with("marimba: "));
}

/// A line is typed when it is read; what is wrong with one is said with its name.
#[test]
fn a_row_says_its_facts() {
    let book = read(
        "(row b (is a-c) (kin k) (chair pad) (in-song -2.5)) (row a-c (level 3) (raised 12) (lifted 1.5))
         (row d (level 0) (slow) (one-line) (lacks 0.7 -0.2) (made-up) (lungs 7.5)
          (under-a-hand open (slap -10) muted (tip 5)))",
    )
    .unwrap();
    let [b, a, d] = &book.rows[..] else {
        panic!("{book:?}")
    };
    assert_eq!((b.kin, b.chair), (Some("k"), Some(Role::Pad)));
    assert_eq!(
        (b.level, b.raised, b.lifted, b.own_level()),
        (3.0, 12.0, 1.5, 0.5)
    );
    assert_eq!(
        (a.kin, a.own_level(), a.quick, a.many),
        (None, 3.0, true, true)
    );
    assert_eq!(
        (d.lacks, d.made_up, d.lungs),
        ([0.7, -0.2], true, Some(7.5))
    );
    let strokes = [("open", 0.0), ("slap", -10.0), ("muted", 0.0), ("tip", 5.0)];
    assert_eq!(d.hand, Some(strokes));
    assert!(!d.quick && !d.many && d.level == 0.0);
    for (text, why) in [
        (
            "(row r (kin k))",
            "r: one row says how loud `r` is, not none or two",
        ),
        (
            "(row r (is s) (level 1)) (row s (level 2))",
            "how loud `s` is",
        ),
        ("(row r (level 1)) (row r (level 1))", "r has two lines"),
        ("(row r (level 25))", "r: 25 is not from -24 to 24"),
        ("(row r (level NaN))", "r: NaN is not from"),
        ("(row r (level loud))", "r: loud is no number"),
        ("(row r (level 1) (level 2))", "is said twice"),
        ("(row r (level 1) (colour 2))", "is nothing a row says"),
        ("(row r (level 1) (chair stool))", "r: no chair `stool`"),
    ] {
        let wrong = read(text).unwrap_err();
        assert!(wrong.contains(why), "{text}: {wrong}");
    }
}

#[test]
fn what_a_brass_offers_can_be_left_as_it_is_drawn() {
    let mut faults = Vec::new();
    for p in blown::BRASS_PRESETS {
        offered(p.name, &Brass::new(*p), 5.0, 4.5, 6.0, &mut faults);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn what_a_woodwind_offers_can_be_left_as_it_is_drawn() {
    let mut faults = Vec::new();
    for p in blown::WOOD_PRESETS {
        offered(p.name, &Woodwind::new(*p), 5.0, 4.5, 6.0, &mut faults);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

#[test]
fn what_a_choir_offers_can_be_left_as_it_is_drawn() {
    let mut faults = Vec::new();
    for p in sung::PRESETS {
        offered(p.name, &Choirs::new(*p), 40.0, 6.0, -99.0, &mut faults);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}
