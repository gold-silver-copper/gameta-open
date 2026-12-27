//! A bass's mouth, written on the page: what is said is what moves, beat by
//! beat, in the score and in what comes out of it.

use super::super::super::{Piece, piece_of};
use super::{lit, versions_of};
use crate::pattern::measure;
use crate::pattern::score::{Mouth, Part};
use crate::pattern::time::Q;

fn wub(phrases: &str, sections: &str) -> Result<Piece, String> {
    let page = format!(
        "(use \"forms\") {phrases}
         (song t (bpm 120) (key d minor)
           (players (wub wobble (level 6)) (sub long-808) (lead cello))
           {sections})"
    );
    piece_of("test", 0, page)
}

fn mouth(p: &Piece) -> Mouth {
    let found = (p.score.parts().iter()).find_map(|(_, part)| match part {
        Part::Wobble(w) => w.mouth.clone(),
        _ => None,
    });
    found.expect("a mouth")
}

/// A beat, in bars.
fn beats(n: i64) -> Q {
    Q::bars(n).over(Q::bars(4)).unwrap()
}

/// How often it opens in a bar, and from when, up to a bar.
fn moves(m: &Mouth, to: i64) -> Vec<(f64, f64)> {
    (m.periods.iter())
        .filter(|p| p.0 < Q::bars(to))
        .map(|(at, period)| (4.0 * at.to_f64(), 0.25 / period.to_f64()))
        .collect()
}

#[test]
fn a_mouth_moves_as_its_list_says_inside_one_note() {
    // One note of four bars, and a beat for each item.
    let p = wub(
        "(phrase sway (rates 1 2 4 3 1/2 0 - (4 1/2)))",
        "(section 4 full (wub (wobbled sway (low (low (tune (1 16)))))))",
    )
    .unwrap();
    let m = mouth(&p);
    let said = moves(&m, 2);
    let want = [
        (0.0, 1.0),
        (1.0, 2.0),
        (2.0, 4.0),
        (3.0, 3.0),
        (4.0, 0.5),
        (7.0, 4.0),
    ];
    // (In the sixth beat and the seventh it does not swing at all.)
    assert_eq!(said, want);
    let at = |line: &crate::pattern::form::Line, beat: f64| -> f32 {
        let t = beat / 4.0;
        let pts = line.points();
        let k = pts.partition_point(|p| p.0.to_f64() <= t);
        let (a, b) = (pts[k - 1], pts.get(k).copied().unwrap_or(pts[k - 1]));
        let span = (b.0.to_f64() - a.0.to_f64()).max(1e-9);
        a.1 + (b.1 - a.1) * ((t - a.0.to_f64()) / span).min(1.0) as f32
    };
    for (beat, depth, open) in [
        (0.5, 1.0, 0.0),
        (4.5, 1.0, 0.0),
        (5.5, 0.0, 1.0),
        (6.5, 0.0, 0.0),
        (7.5, 0.5, 0.0),
        (8.5, 1.0, 0.0),
    ] {
        assert_eq!(at(&m.depth, beat), depth, "deep at beat {beat}");
        assert_eq!(at(&m.open, beat), open, "open at beat {beat}");
    }
    // Each is lit while it moves, where it stands.
    let shown: Vec<(f64, String)> = (p.lit.iter())
        .filter(|l| l.who.as_deref() == Some("wub") && l.from < 2.0)
        .map(|l| (4.0 * l.from, lit(&p, l)))
        .filter(|l| !l.1.contains("tune") && !l.1.contains("low") && !l.1.contains("wobbled"))
        .filter(|l| l.1 != "(1 16)")
        .collect();
    let items: Vec<&str> = shown.iter().map(|s| s.1.as_str()).collect();
    assert_eq!(items, ["1", "2", "4", "3", "1/2", "0", "-", "(4 1/2)"]);
}

#[test]
fn a_swell_goes_on_in_the_next_beat_if_that_is_one_too() {
    let of = |rates: &str| {
        let line =
            format!("(section 1 full (wub (wobbled (rates {rates}) (low (low (tune (1 4)))))))");
        moves(&mouth(&wub("", &line).unwrap()), 1)
    };
    assert_eq!(of("1/2 1/2"), [(0.0, 0.5)]);
    // Alone it is cut where the next begins, shut.
    assert_eq!(
        of("1/2 4 1/2 2"),
        [(0.0, 0.5), (1.0, 4.0), (2.0, 0.5), (3.0, 2.0)]
    );
    assert_eq!(of("2 2"), [(0.0, 2.0), (1.0, 2.0), (2.0, 2.0), (3.0, 2.0)]);
}

/// Whatever is done to eight of them, they are two bars; and one more goes
/// round against the bar.
#[test]
fn no_edit_of_a_list_moves_the_bar() {
    let line = "(wub (loop (wobbled sway (low (low (tune (1 16)))))))";
    for (edit, many) in [
        ("(traded 3 4)", 8),
        ("turned-round", 8),
        ("(piece-at 4 8)", 8),
        ("(piece-at 2 1/2)", 8),
        ("(anew turned-round (traded 1 8))", 8),
        ("(then (without 3) (said-twice 4))", 8),
        ("(and-a 3)", 9),
        ("(without 1)", 7),
    ] {
        let p = wub(
            "(phrase sway (rates 1 1 2 4 1 1/2 3 (3 1/2)))",
            &format!("(section 4 full (rewrite sway {edit}) {line})"),
        )
        .unwrap();
        let now = super::read("t", versions_of(&p, "sway")[0]).unwrap()[0].clone();
        let items: Vec<String> = (now.list().unwrap()[1..].iter())
            .map(ToString::to_string)
            .collect();
        assert_eq!(items.len(), many, "{edit}");
        let mut shown: Vec<(i64, String)> = (p.lit.iter())
            .filter(|l| l.version == Some(0))
            .map(|l| ((4.0 * l.from).round() as i64, lit(&p, l)))
            .filter(|l| !l.1.starts_with("(rates"))
            .collect();
        shown.sort();
        let want: Vec<(i64, String)> = (0..16)
            .map(|b| (b, items[b as usize % many].clone()))
            .collect();
        assert_eq!(shown, want, "{edit}");
    }
}

#[test]
fn a_stroke_starts_the_mouth_shut_and_a_half_time_wobble_is_half_as_fast() {
    // A note struck between beats: the same rate, begun again there.
    let p = wub(
        "",
        "(section 1 full (wub (wobbled (rates 2) (low (low (tune (1 1/2) (1 1) (1 5/2)))))))",
    )
    .unwrap();
    let starts: Vec<f64> = moves(&mouth(&p), 1).iter().map(|m| m.0).collect();
    assert_eq!(starts, [0.0, 0.5, 1.0, 1.5, 2.0, 3.0]);
    let p = wub(
        "",
        "(section 2 full (wub (half-time (wobbled (rates 4) (low (low (tune (1 4))))))))",
    )
    .unwrap();
    let all = moves(&mouth(&p), 2);
    assert!(all.iter().all(|m| m.1 == 2.0), "{all:?}");
}

#[test]
fn a_wobble_is_rewritten_like_any_riff() {
    let line = "(wub (loop (wobbled sway (low (low (tune (1 8)))))))";
    let p = wub(
        "(phrase sway (rates 1 1 2 4 1 1 3 3))",
        &format!(
            "(section 2 full {line})
             (section 2 full (rewrite sway (traded 3 4)) {line})
             (section 2 full (rewrite sway turned-round) {line})
             (section 2 full (rewrite sway (anew turned-round (said-twice 2))) {line})
             (section 2 full (rewrite sway as-written) {line})"
        ),
    )
    .unwrap();
    assert_eq!(
        versions_of(&p, "sway"),
        [
            "(rates 1 1 4 2 1 1 3 3)",
            "(rates 1 4 2 1 1 3 3 1)",
            "(rates 4 2 1 1 3 3 1 1)",
            "(rates 1 1 2 4 1 1 3 3)"
        ]
    );
    let all = moves(&mouth(&p), 10);
    let rates = |bar: i64| -> Vec<f64> {
        let from = 4.0 * bar as f64;
        (all.iter())
            .filter(|m| from <= m.0 && m.0 < from + 8.0)
            .map(|m| m.1)
            .collect()
    };
    assert_eq!(rates(0), [1.0, 1.0, 2.0, 4.0, 1.0, 1.0, 3.0, 3.0]);
    assert_eq!(rates(2), [1.0, 1.0, 4.0, 2.0, 1.0, 1.0, 3.0, 3.0]);
    assert_eq!(rates(8), rates(0));
    // (Lit in the version it is.)
    assert!((p.lit.iter()).any(|l| l.version == Some(0) && lit(&p, l) == "4"));
}

#[test]
fn where_nothing_is_written_the_player_moves_as_ever() {
    let of = |second: &str| {
        let p = wub(
            "",
            &format!(
                "(section 2 full (wub (loop (low (low (tune (1 4)))))))
                 (section 2 full {second})
                 (section 2 full (wub (loop (low (low (tune (1 4)))))))"
            ),
        );
        mouth(&p.unwrap())
    };
    let own = of("(wub (loop (low (low (tune (1 4))))))");
    let some = of("(wub (wobbled (rates 8) (loop (low (low (tune (1 4)))))))");
    let outside = |m: &Mouth| -> Vec<(Q, Q)> {
        let in_it = |t: Q| t >= Q::bars(2) && t < Q::bars(4);
        (m.periods.iter().copied())
            .filter(|p| !in_it(p.0))
            .collect()
    };
    assert_eq!(outside(&own), outside(&some));
    assert!(own.open.is_empty());
    let within: Vec<_> = (some.periods.iter())
        .filter(|p| p.0 >= Q::bars(2) && p.0 < Q::bars(4))
        .collect();
    assert_eq!(within.len(), 8);
    assert!(
        within
            .iter()
            .all(|p| p.1 == beats(1).over(Q::bars(8)).unwrap())
    );
}

#[test]
fn what_cannot_wobble_says_so_where_it_stands() {
    for (line, said) in [
        ("(lead (wobbled (rates 1 2) (tune (1 4))))", "no mouth"),
        ("(wub (wobbled (tune 1) (tune (1 4))))", "no list of rates"),
        ("(wub (wobbled (rates 1 9) (tune (1 4))))", "eight times"),
        (
            "(wub (wobbled (rates 1/4) (tune (1 4))))",
            "once in two beats",
        ),
        ("(wub (wobbled (rates (2 3)) (tune (1 4))))", "from 0 to 1"),
        ("(wub (rates 1 2))", "wobbled"),
    ] {
        let e = wub("", &format!("(section 1 full {line})")).unwrap_err();
        assert!(e.contains(said), "{line}: {e}");
    }
}

/// How bright the bass is in each hundred and fiftieth of a second.
fn brightness(p: &Piece) -> Vec<f64> {
    let audio = measure::render(&p.score, 0.5).unwrap();
    let rate = crate::pattern::lower::RATE as f64;
    let mono: Vec<f32> = (audio.as_chunks::<2>().0.iter())
        .map(|c| 0.5 * (c[0] + c[1]))
        .collect();
    // (Twice the difference of neighbours: what is high in it.)
    let high: Vec<f32> = mono.windows(3).map(|w| w[2] - 2.0 * w[1] + w[0]).collect();
    let step = (rate / 150.0) as usize;
    (high.chunks(step))
        .map(|c| (c.iter().map(|x| f64::from(x * x)).sum::<f64>() / c.len() as f64).sqrt())
        .collect()
}

/// How often it opens and shuts in each beat (of half a second): of one to
/// eight times the one its brightness goes with most.
fn openings(p: &Piece, beats: usize) -> Vec<usize> {
    let level = brightness(p);
    (0..beats)
        .map(|b| {
            let own = &level[b * 75..(b + 1) * 75];
            let with = |k: usize| -> f64 {
                let turn = |i: usize| std::f64::consts::TAU * k as f64 * i as f64 / 75.0;
                let sum = |f: fn(f64) -> f64| -> f64 {
                    own.iter().enumerate().map(|(i, x)| x * f(turn(i))).sum()
                };
                sum(f64::cos).hypot(sum(f64::sin))
            };
            (1..=8)
                .max_by(|a, b| with(*a).total_cmp(&with(*b)))
                .unwrap()
        })
        .collect()
}

#[test]
fn the_bass_that_is_heard_moves_as_the_page_says() {
    let of = |rates: &str| -> Vec<usize> {
        let line =
            format!("(section 4 full (wub (wobbled (rates {rates}) (low (low (tune (1 16)))))))");
        let p = wub("", &line).unwrap();
        let level = brightness(&p);
        let heard = openings(&p, 8);
        let shown: Vec<i64> = (level[225..300].iter())
            .map(|x| (1000.0 * x).round() as i64)
            .collect();
        println!("{rates}: {heard:?}; the fourth beat {shown:?}");
        heard
    };
    // Every rate from one to eight, and each after each other kind.
    for rates in ["1 2 4 3 2 1 3 4", "1 2 4 4 2 1 3 4", "8 6 5 7 1 8 2 6"] {
        let said: Vec<usize> = rates.split(' ').map(|r| r.parse().unwrap()).collect();
        assert_eq!(of(rates), said, "{rates}");
    }
}

#[test]
fn a_mouth_held_open_is_heard_open_and_a_shut_one_shut() {
    let of = |rates: &str| {
        let line =
            format!("(section 4 full (wub (wobbled (rates {rates}) (low (low (tune (1 16)))))))");
        wub("", &line).unwrap()
    };
    let p = of("0 - 4 0 - 2 0 -");
    let level = brightness(&p);
    // (The middle of a beat, away from where it changes.)
    let bright =
        |b: usize| -> f64 { level[b * 75 + 20..(b + 1) * 75 - 10].iter().sum::<f64>() / 45.0 };
    let all: Vec<f64> = (0..8).map(bright).collect();
    println!("{all:?}");
    for (open, shut) in [(0, 1), (3, 4), (6, 7)] {
        assert!(
            all[open] > 4.0 * all[shut],
            "beats {open} and {shut}: {all:?}"
        );
    }
    // And between them it swings as it does without them.
    let heard = openings(&p, 8);
    assert_eq!((heard[2], heard[5]), (4, 2));
    // A list with no 0 sounds as it did before there was one to write.
    let still = |b: usize| -> f64 {
        let own = brightness(&of("4 4 4 4 4 4 4 4"));
        own[b * 75..(b + 1) * 75].iter().sum::<f64>()
    };
    let with: f64 = level[150..225].iter().sum();
    assert!((with / still(2) - 1.0).abs() < 0.25, "{with} {}", still(2));
}

/// How open a mouth is, each eight-thousandth of a bar of `bars`: as the
/// engine swings it, from the score.
fn openness(m: &Mouth, bars: usize) -> Vec<f64> {
    let line = |l: &crate::pattern::form::Line, t: f64, none: f64| -> f64 {
        let pts = l.points();
        let k = pts.partition_point(|p| p.0.to_f64() <= t);
        let Some(a) = k.checked_sub(1).map(|k| pts[k]) else {
            return pts.first().map_or(none, |p| f64::from(p.1));
        };
        let Some(b) = pts.get(k) else {
            return f64::from(a.1);
        };
        let along = (t - a.0.to_f64()) / (b.0.to_f64() - a.0.to_f64());
        f64::from(a.1) + f64::from(b.1 - a.1) * along
    };
    let (mut phase, mut p, mut s) = (0.0, 0, 0);
    let mut period = m.periods[0].1.to_f64();
    let step = 1.0 / 8192.0;
    (0..bars * 8192)
        .map(|i| {
            let t = i as f64 * step;
            phase += step / period;
            while m.periods.get(p).is_some_and(|x| x.0.to_f64() <= t) {
                let new = m.periods[p].1.to_f64();
                if new != period {
                    phase = (t - m.periods[p].0.to_f64()) / new;
                }
                (period, p) = (new, p + 1);
            }
            while m.struck.get(s).is_some_and(|x| x.to_f64() <= t) {
                phase = (t - m.struck[s].to_f64()) / period;
                s += 1;
            }
            let swing = 0.5 - 0.5 * (std::f64::consts::TAU * phase).cos();
            line(&m.open, t, 0.0) + line(&m.depth, t, 1.0) * swing
        })
        .collect()
}

/// It never jumps: not into a beat held open or out of one, nor where a swing
/// is cut by the next beat, by a stroke or by the end of what is written.
#[test]
fn a_mouth_never_jumps() {
    let swayed = |rates: &str, line: &str| {
        let line = format!("(section 4 full (wub (wobbled (rates {rates}) (low (low {line})))))");
        mouth(&wub("", &line).unwrap())
    };
    let long = "(tune (1 16))";
    // (At eight a beat it moves by an eightieth in such a step, and a
    // shutting one by a hundredth and a quarter.)
    let most = 0.026;
    for (rates, line) in [
        ("0 4 0 - 0 0 2 (0 1/2)", long),
        ("3/2 3/2 5/2 1/2 4 1/2 1/2 1/2", long),
        ("8 0 8 1/2 8 3/2 - 8", long),
        ("1 2 3 1/2", "(loop (tune (1 3/2) (1 3/4) (3 3/4) (4 1)))"),
        (
            "0 1 1/2 1/2",
            "(loop (tune (1 1/2) (1 1/2) (3 3/4) (- 1/4) (4 2)))",
        ),
        ("3/2 0", "(tune (1 5) (- 2))"),
    ] {
        let m = swayed(rates, line);
        let open = openness(&m, 4);
        for (i, w) in open.windows(2).enumerate() {
            let at = i as f64 / 2048.0;
            assert!(
                (w[1] - w[0]).abs() < most,
                "{rates}: {w:?} at beat {at}: {m:?}"
            );
            assert!(
                (-1e-6..=1.0 + 1e-6).contains(&w[1]),
                "{rates}: {w:?} at beat {at}"
            );
        }
        // And each beat of this many starts shut, but a held one and one that
        // goes on.
        crate::pattern::lower::lower(
            &wub(
                "",
                &format!("(section 4 full (wub (wobbled (rates {rates}) (low (low {line})))))"),
            )
            .unwrap()
            .score,
        )
        .unwrap_or_else(|e| panic!("{rates}: {e}"));
    }
    // A fault that must be seen: the same mouth without its slopes.
    let mut m = swayed("3/2 3/2 0 3/2", long);
    m.depth = crate::pattern::form::Line::new();
    let open = openness(&m, 1);
    assert!(open.windows(2).any(|w| (w[1] - w[0]).abs() > 10.0 * most));
}

/// A stroke starts it shut, also where the beat before was the same.
#[test]
fn a_stroke_in_a_beat_starts_the_swing_anew() {
    let line =
        "(section 1 full (wub (wobbled (rates 1 1 1 1) (low (low (tune (1 1/2) (1 7/2)))))))";
    let m = mouth(&wub("", line).unwrap());
    let struck: Vec<f64> = m.struck.iter().map(|t| 4.0 * t.to_f64()).collect();
    assert!(struck.contains(&0.5), "{struck:?}");
    let open = openness(&m, 1);
    // Shut at the stroke, and open half a beat later but for being cut there.
    assert!(open[1024] < 0.01, "{}", open[1024]);
    assert!(open[1024 + 512] > 0.4, "{}", open[1024 + 512]);
}

/// Cut in the middle of a beat, or silent as it begins, the rest of that beat is
/// still the page's, and not the player's own.
#[test]
fn what_is_left_of_a_beat_that_is_cut_moves_as_written() {
    let sway = "(wobbled (rates 5) (low (low (tune (1 1/2) (1 1/2) (1 1/2) (1 1/2) (1 1/2) (1 1/2) (1 1/2) (1 1/2)))))";
    for (bars, line) in [
        (1, format!("(section 1 full (wub {sway}))")),
        (
            1,
            format!("(section 1 full (wub (loop (through 3/8 1 {sway}))))"),
        ),
        (
            2,
            format!("(section 2 full (wub (loop {sway})) (at 2 (silence 1/2)))"),
        ),
    ] {
        let m = mouth(&wub("", &line).unwrap_or_else(|e| panic!("{line}: {e}")));
        let all = moves(&m, bars);
        let theirs = all.iter().find(|x| (x.1 - 5.0).abs() > 1e-9);
        assert_eq!(theirs, None, "{line}: {all:?}");
        assert!(!all.is_empty(), "{line}");
    }
}

/// A mouth is a word of its sound like the others: along a line, and by what others
/// do. Where the music swings it, that goes before; and until the sound says so, it
/// swings as its player has it.
#[test]
fn a_mouth_is_a_word_of_a_sound() {
    let made = |players: &str, lines: &str| {
        let page = format!(
            "(use \"forms\") (phrase w ({players})) (song t (bpm 120) (key d minor)
               (players (wub w (level 6)) (lead cello)) {lines})"
        );
        piece_of("test", 0, page)
    };
    let at = |line: &crate::pattern::form::Line, beat: f64| -> f32 {
        let (t, pts) = (beat / 4.0, line.points());
        let k = pts.partition_point(|p| p.0.to_f64() <= t).max(1);
        let (a, b) = (pts[k - 1], pts.get(k).copied().unwrap_or(pts[k - 1]));
        let span = (b.0.to_f64() - a.0.to_f64()).max(1e-9);
        a.1 + (b.1 - a.1) * ((t - a.0.to_f64()) / span).clamp(0.0, 1.0) as f32
    };
    let near = |p: &Piece, want: &[(f64, f32, f32)]| {
        let m = mouth(p);
        for (beat, depth, open) in want {
            let got = (at(&m.depth, *beat), at(&m.open, *beat));
            let same = (got.0 - depth).abs() < 0.02 && (got.1 - open).abs() < 0.02;
            assert!(same, "beat {beat}: {got:?}, not {:?}", (depth, open));
        }
    };
    let note = "(section 2 full (wub (low (low (tune (1 8))))) (lead (tune (1 2) (- 6))))";
    for row in ["wobble", "smooth-growl"] {
        let p = made(&format!("{row} (mouth (ramp 2 0 1))"), note).unwrap();
        near(&p, &[(2.0, 0.0, 0.25), (4.0, 0.0, 0.5), (7.0, 0.0, 0.875)]);
    }
    let p = made("wobble (mouth (while lead 0.2 1))", note).unwrap();
    near(&p, &[(1.0, 0.0, 0.2), (3.0, 0.0, 1.0)]);
    let sway = "(section 2 full (wub (seq (wobbled (rates 2) (low (low (tune (1 4))))) (low (low (tune (1 4)))))))";
    let p = made("wobble (mouth 0.6)", sway).unwrap();
    near(&p, &[(1.5, 1.0, 0.0), (6.0, 0.0, 0.6)]);
    let p = made(
        "wobble",
        &format!("{note} (rewrite w (set mouth 0.7)) {note}"),
    )
    .unwrap();
    let m = mouth(&p);
    assert!(at(&m.depth, 4.5) > 0.0 && at(&m.open, 4.5) == 0.0, "{m:?}");
    near(&p, &[(12.0, 0.0, 0.7)]);
    // And it is heard: open is brighter than shut.
    let bright = |settings: &str| {
        let p = made(settings, note).unwrap();
        let x = measure::render(&p.score, 0.0).unwrap();
        let mono: Vec<f64> = x.chunks(2).map(|x| f64::from(x[0] + x[1])).collect();
        let quick: f64 = mono.windows(2).map(|w| (w[1] - w[0]).powi(2)).sum();
        10.0 * (quick / mono.iter().map(|x| x * x).sum::<f64>()).log10()
    };
    let (shut, open) = (bright("wobble (mouth 0)"), bright("wobble (mouth 1)"));
    assert!(open > shut + 1.0, "{shut:.1} {open:.1}");
    for (sound, why) in [
        ("cello (mouth 0.5)", "wub has no mouth"),
        ("wobble (mouth 2)", "goes from 0 to 1, not 2"),
    ] {
        let said = made(sound, note).map(|_| ()).unwrap_err();
        assert!(said.contains(why), "{sound}: {said}");
    }
}
