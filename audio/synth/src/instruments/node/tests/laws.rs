//! The laws every family on the voices shape keeps, written once
//! ([`voices_laws`]) and run over every row of every family. A family that
//! breaks one of its shape's promises fails here, whatever it is.

use super::*;
use crate::instruments::Kind as Role;
use crate::instruments::node::Listed;
use crate::song::{Cents, Db, Gain, Hz, Port, Ratio, Scope, Seconds, Semitones};
use std::collections::BTreeSet;

/// A second of sound.
pub(super) const SECOND: usize = RATE as usize;

/// A pitch inside a row's range, `along` of the way up it (whole).
pub(super) fn pitch_of<F: Listed>(row: &F, along: f32) -> f32 {
    let (lo, hi) = row.range();
    (lo + (hi - lo) * along).round().clamp(lo, hi)
}

/// A curve through `points` in unit `U` (one point: that value for ever).
fn typed<U: crate::song::Unit>(points: &[(Beat, f32)]) -> Curve<U> {
    match points {
        [(_, v)] => Curve::constant(*v),
        _ => Curve::new(points.iter().copied()),
    }
}

/// Binds port `i` of `n` to a curve through `c` (a node port, or a note
/// port for every note), in the port's own unit.
pub(super) fn bind_any<K: Kind>(s: &mut SongBuilder, n: NodeRef<K>, i: u16, c: &[(Beat, f32)]) {
    let unit = K::PORTS.get(usize::from(i)).map_or("", |p| p.unit);
    match unit {
        "Db" => s.bind(n, Port::<K, Db>::new(i), typed(c)),
        "Hz" => s.bind(n, Port::<K, Hz>::new(i), typed(c)),
        "Semitones" => s.bind(n, Port::<K, Semitones>::new(i), typed(c)),
        "Seconds" => s.bind(n, Port::<K, Seconds>::new(i), typed(c)),
        "Cents" => s.bind(n, Port::<K, Cents>::new(i), typed(c)),
        "Gain" => s.bind(n, Port::<K, Gain>::new(i), typed(c)),
        _ => s.bind(n, Port::<K, Ratio>::new(i), typed(c)),
    }
}

/// `n` with note port `i` following a curve through `c`, in the port's own
/// unit.
pub(super) fn curve_any<K: Kind>(n: Note<K>, i: u16, c: &[(Beat, f32)]) -> Note<K> {
    let unit = K::PORTS.get(usize::from(i)).map_or("", |p| p.unit);
    match unit {
        "Db" => n.curve(Port::<K, Db>::new(i), typed(c)),
        "Hz" => n.curve(Port::<K, Hz>::new(i), typed(c)),
        "Semitones" => n.curve(Port::<K, Semitones>::new(i), typed(c)),
        "Seconds" => n.curve(Port::<K, Seconds>::new(i), typed(c)),
        "Cents" => n.curve(Port::<K, Cents>::new(i), typed(c)),
        "Gain" => n.curve(Port::<K, Gain>::new(i), typed(c)),
        _ => n.curve(Port::<K, Ratio>::new(i), typed(c)),
    }
}

/// Each note port of `K` is heard where its kind says it is read
/// ([`crate::song::Read`]) and nowhere else. A source bound to it that steps while
/// a note is held moves that note where it is read while held or through
/// its release; one that steps a millisecond after the note's `Off` moves it
/// where it is read through its release, and leaves it bit for bit where it
/// is read while held. A port read at the strike refuses, at `build`, a
/// source that moves, and the note's own value stepping while held leaves
/// it bit for bit. (Each port to either end of its range; it moves where one
/// hit at one end moves, and is left where every hit at both ends is.)
pub(super) fn reads_as_declared<K: Kind<Hit: Copy> + Clone>(
    row: &K,
    hits: &[K::Hit],
    name: &str,
    asked: &dyn Fn(&str) -> bool,
) {
    const LEN: i64 = 12_000;
    let (held, let_go) = (LEN / 2, LEN + 48);
    let step = |from: i64, d: f32, v: f32| [(at(from), d), (at(from + 1), v)];
    type Points<'a> = Option<&'a [(Beat, f32)]>;
    let build = |hit: K::Hit, i: u16, bound: Points<'_>, own: Points<'_>| {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), row.clone());
        for o in 0..row.shape().audio_out {
            s.output(n, o, o % 2);
        }
        if let Some(c) = bound {
            bind_any(&mut s, n, i, c);
        }
        let mut struck = note(1, 0, LEN, hit);
        if let Some(c) = own {
            struck = curve_any(struck, i, c);
        }
        s.note(n, struck);
        s.build()
    };
    let heard = |hit: K::Hit, i: u16, bound: Points<'_>, own: Points<'_>| {
        let song = build(hit, i, bound, own).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        play(&song, SECOND)
    };
    for (i, p) in K::PORTS.iter().enumerate() {
        if p.scope != Scope::Note || !asked(p.name) {
            continue;
        }
        let i = i as u16;
        let ends: Vec<f32> = [p.lo, p.hi]
            .into_iter()
            .filter(|v| *v != p.default)
            .collect();
        let cases = || hits.iter().flat_map(|h| ends.iter().map(move |v| (*h, *v)));
        let moves = |from: i64| {
            cases().any(|(hit, v)| {
                let bare = heard(hit, i, None, None);
                same(&heard(hit, i, Some(&step(from, p.default, v)), None), &bare).is_err()
            })
        };
        let leaves = |from: i64, bound: bool| {
            cases().all(|(hit, v)| {
                let c = step(from, p.default, v);
                let (bound, own) = if bound {
                    (Some(&c[..]), None)
                } else {
                    (None, Some(&c[..]))
                };
                same(&heard(hit, i, bound, own), &heard(hit, i, None, None)).is_ok()
            })
        };
        match p.read {
            crate::song::Read::Strike => {
                for (hit, v) in cases() {
                    assert_eq!(
                        build(hit, i, Some(&step(held, p.default, v)), None).err(),
                        Some(crate::song::BuildError::ReadAtStrike {
                            node: NodeId(1),
                            port: i,
                            name: p.name,
                        }),
                        "{name}: a moving source on {}, read at the strike",
                        p.name
                    );
                }
                assert!(
                    leaves(held, false),
                    "{name}: {} moves after the strike",
                    p.name
                );
            }
            crate::song::Read::Held => {
                assert!(moves(held), "{name}: {} moves nothing while held", p.name);
                assert!(leaves(let_go, true), "{name}: {} moves the release", p.name);
            }
            crate::song::Read::Release => {
                assert!(moves(held), "{name}: {} moves nothing while held", p.name);
                assert!(
                    moves(let_go),
                    "{name}: {} moves nothing in the release",
                    p.name
                );
            }
            crate::song::Read::Always => panic!("{name}: note port {} read always", p.name),
        }
    }
}

/// The ports of `F` of one scope, by index.
fn ports_of<F: Listed>(scope: Scope) -> Vec<(u16, crate::song::PortSpec)> {
    F::PORTS
        .iter()
        .enumerate()
        .filter(|(_, p)| p.scope == scope)
        .map(|(i, p)| (i as u16, *p))
        .collect()
}

/// A dense written passage: every hit kind in turn, then three notes at
/// once over a fourth, each overlapping the next, then the notes of a line
/// one after another, some released inside others' tails.
/// Three pitches inside `row`'s range, on distinct strings where the
/// instrument declares physical strings and can hold three at once.
fn chord_pitches<F: Listed>(row: &F) -> (f32, f32, f32) {
    let (low, mid, high) = (pitch_of(row, 0.3), pitch_of(row, 0.5), pitch_of(row, 0.7));
    let string_of = |p: f32| row.hits(p).first().and_then(|(_, h)| row.string(h));
    let (sl, sm, sh) = (string_of(low), string_of(mid), string_of(high));
    if sl.is_none() || (sl != sm && sm != sh && sl != sh) {
        return (low, mid, high);
    }
    let (lo, hi) = row.range();
    let mut picked: Vec<(i32, f32)> = Vec::new();
    let mut p = lo.ceil();
    while p <= hi && picked.len() < 3 {
        if let Some(st) = string_of(p)
            && !picked.iter().any(|(s, _)| *s == st)
        {
            picked.push((st, p));
        }
        p += 1.0;
    }
    if let [(_, a), (_, b), (_, c)] = picked.as_slice() {
        (*a, *b, *c)
    } else {
        (low, mid, high)
    }
}

fn passage<F: Listed>(row: &F, s: &mut SongBuilder, n: NodeRef<F>) {
    let (low, mid, high) = chord_pitches(row);
    let mut id = 0u32;
    let mut next = || {
        id += 1;
        id
    };
    for (k, (_, hit)) in row.hits(mid).into_iter().enumerate() {
        s.note(n, note(next(), 4_000 * k as i64, 3_000, hit));
    }
    let start = 4_000 * row.hits(mid).len() as i64;
    for (k, p) in [low, mid, high].into_iter().enumerate() {
        if let Some((_, hit)) = row.hits(p).into_iter().next() {
            s.note(n, note(next(), start + 500 * k as i64, 9_000, hit));
        }
    }
    for k in 0..6 {
        let p = [low, high, mid][k % 3];
        if let Some((_, hit)) = row.hits(p).into_iter().next() {
            s.note(
                n,
                note(next(), start + 12_000 + 2_500 * k as i64, 1_800, hit),
            );
        }
    }
}

/// What a law does to a held note before it is written: binds node ports
/// or gives it curves.
type Holding<'a, F> = dyn Fn(&mut SongBuilder, NodeRef<F>, Note<F>) -> Note<F> + 'a;

/// Every law of the voices shape for one row: `name` names it in failures.
pub(super) fn voices_laws<F: Listed>(row: F, name: &str) -> BTreeSet<&'static str> {
    let mid = pitch_of(&row, 0.5);
    let hits = row.hits(mid);
    let first = hits.first().map(|h| h.1);
    let Some(first) = first else {
        panic!("{name}: no hit");
    };
    let tail = (row.shape().tail as usize / 2).min(45 * SECOND);
    // (A note's own level, wherever its kind has it.)
    let Some(gain) = F::PORTS
        .iter()
        .position(|p| p.name == "GAIN" && p.scope == Scope::Note)
    else {
        panic!("{name}: no GAIN");
    };
    let gain = gain as u16;

    // Each kind of hit plays: it sounds, finite, under the stated peak.
    for (kind, hit) in &hits {
        let song = solo(row.clone(), |s, n| s.note(n, note(1, 0, 12_000, *hit)));
        let out = play(&song, SECOND);
        assert!(out.iter().all(|v| v.is_finite()), "{name} {kind}: finite");
        assert!(peak(&out) > 1e-4, "{name} {kind}: sounds");
        assert!(
            peak(&out) < LOUDEST,
            "{name} {kind}: {} under {LOUDEST}",
            peak(&out)
        );
    }

    // Heard alone at its softest (velocity 32 of 127), its plain note (a
    // kit: every piece):
    // over what is heard at a normal volume (-72 dB at its loudest tenth of
    // a second, at the row's own level), no louder than struck as hard as
    // can be (but for a decibel: what is as loud either way, a blown pipe),
    // and at most 26 dB under that (the 24 of a keyboard's usual curve, and
    // 2 for a voice darker played softly).
    let level = crate::instruments::node::levels::of(name).unwrap_or(0.0);
    let (lo, hi) = row.range();
    let plain = if lo == hi { hits.len() } else { 1 };
    for (kind, hit) in hits.iter().take(plain) {
        let at = |v: f32| {
            let song = solo(row.clone(), |s, n| {
                s.note(n, note(1, 0, 12_000, *hit).velocity(v))
            });
            loudest(&side(&play(&song, SECOND), 0, SECOND)) + level
        };
        let (soft, hard) = (at(32.0 / 127.0), at(1.0));
        assert!(
            soft > -72.0 && soft <= hard + 1.0 && soft >= hard - 26.0,
            "{name} {kind}: {soft:.1} dB at its softest, {hard:.1} at its loudest"
        );
    }

    // The engine's laws (twice, buffer sizes, offset, seek, swap, no
    // allocation, the compiled pool never steals) on a dense passage.
    let dense = solo(row.clone(), |s, n| passage(&row, s, n));
    every_law(name, &dense, 2 * SECOND);
    // Its dry song (no effect to leave out) is the song, bit for bit.
    let dry = dense.dry().unwrap_or_else(|e| panic!("{name}: dry: {e:?}"));
    assert_same(
        &play(&dry, 2 * SECOND),
        &play(&dense, 2 * SECOND),
        &format!("{name}: its dry song"),
    );

    // A note sounds, and ends: dormant within its tail, silence from there.
    let ends = Bench::new(row.clone(), 4, vec![first])
        .at(64, Ev::On(1, 0, 1.0, 12_000))
        .at(12_064, Ev::Off(1));
    // (And says so once it has been silent long enough to settle.)
    let settle = crate::instruments::node::voices::SETTLE_FRAMES as usize;
    let heard = ends.hear(12_064 + tail + settle + 2 * Q, false);
    assert!(rms(span(&heard.out, 64, 12_064)) > 1e-5, "{name}: sounds");
    let n = heard.out.len() / 2;
    assert!(
        span(&heard.out, n - Q, n).iter().all(|v| *v == 0.0),
        "{name}: ends within its tail"
    );
    assert!(heard.asleep, "{name}: says it is dormant within its tail");
    // Skipping it while it says it is dormant is not heard; nor is where a
    // slice ends.
    let twice = Bench::new(row.clone(), 4, vec![first])
        .at(64, Ev::On(1, 0, 1.0, 12_000))
        .at(12_064, Ev::Off(1))
        .at(
            12_064 + tail as u64 + 4 * Q as u64,
            Ev::On(2, 0, 1.0, 9_000),
        )
        .at(21_064 + tail as u64 + 4 * Q as u64, Ev::Off(2));
    let long = 21_064 + 2 * tail + 8 * Q;
    dormancy_is_honest(name, &twice, long);
    slicing_is_unheard(name, &twice, 24_000);

    // A stale `Off` and value after the note's voice was taken (stolen from
    // a pool of one, or taken over on a mono row) change nothing; a pool of
    // one steals by the rule and counts it (where the note still sounds), a
    // mono row takes over.
    // (The second note another pitch, where the row has pitches: the same
    // one again is the same strings on some instruments, no steal.)
    // (And on another string, where the row has strings: a string sounds
    // one note, so two on one are not two notes sounding.)
    let second = [0.75, 0.95, 0.25, 0.05]
        .into_iter()
        .filter_map(|along| row.hits(pitch_of(&row, along)).first().map(|h| h.1))
        .find(|h| row.string(h).is_none() || row.string(h) != row.string(&first))
        .unwrap_or(first);
    let taken = |stale: bool| {
        let mut b = Bench::new(row.clone(), 1, vec![first, second])
            .at(0, Ev::On(1, 0, 1.0, 96_000))
            .at(9_600, Ev::On(2, 1, 1.0, 96_000))
            .at(30_000, Ev::Off(2));
        if stale {
            b = b.at(19_200, Ev::Off(1));
            b.notes.push((1, gain, -30.0, 9_664));
        }
        b.hear(SECOND, false)
    };
    let plain = taken(false);
    // (A steal is taking a voice a note still sounds on: a short stroke
    // rung out before the next leaves its voice free.)
    let alone = Bench::new(row.clone(), 1, vec![first])
        .at(0, Ev::On(1, 0, 1.0, 96_000))
        .hear(9_600, false);
    let n = alone.out.len() / 2;
    let sounding = span(&alone.out, n - 64, n).iter().any(|v| *v != 0.0);
    // (Nor is a note on the string the first still sounds on: it takes
    // that string over.)
    let strung = row.string(&first).is_some() && row.string(&first) == row.string(&second);
    let want = u32::from(!row.mono() && sounding && !strung);
    assert_eq!(plain.steals, want, "{name}: steals from a pool of one");
    assert_same(
        &taken(true).out,
        &plain.out,
        &format!("{name}: a taken note's Off and gain"),
    );

    // Legato, where a hit says so: the note it takes over is no one's.
    if let Some((_, slur)) = hits.iter().find(|(_, h)| row.legato(h)) {
        let slurred = |stale: bool| {
            let mut b = Bench::new(row.clone(), 4, vec![first, *slur])
                .at(0, Ev::On(1, 0, 1.0, 96_000))
                .at(9_600, Ev::On(2, 1, 1.0, 96_000))
                .at(30_000, Ev::Off(2));
            if stale {
                b = b.at(19_200, Ev::Off(1));
                b.notes.push((1, gain, -30.0, 9_664));
            }
            b.hear(SECOND, false)
        };
        let plain = slurred(false);
        assert_eq!(plain.steals, 0, "{name}: a legato hand-over is no steal");
        assert_same(
            &slurred(true).out,
            &plain.out,
            &format!("{name}: the old note after legato"),
        );
        // ...and written end to end, the one let go on the frame the next
        // begins, it sounds: no less than 12 dB under the same line with the
        // first note held a millisecond over; and where the row has one voice
        // it is not struck anew: no more than 1.5 dB over it, nowhere in its
        // first 200 ms.
        let line = |over: u64| {
            let x = Bench::new(row.clone(), 4, vec![first, *slur])
                .at(0, Ev::On(1, 0, 1.0, 9_600))
                .at(9_600, Ev::On(2, 1, 1.0, 96_000));
            let x = if over == 0 {
                Bench::new(row.clone(), 4, vec![first, *slur])
                    .at(0, Ev::On(1, 0, 1.0, 9_600))
                    .at(9_600, Ev::Off(1))
                    .at(9_600, Ev::On(2, 1, 1.0, 96_000))
            } else {
                x.at(9_600 + over, Ev::Off(1))
            };
            x.hear(SECOND, false).out
        };
        let (ends, holds) = (line(0), line(48));
        let late = |x: &[f32]| rms(span(x, 19_200, SECOND));
        let (ended, over) = (late(&ends), late(&holds));
        assert!(
            ended >= 0.25 * over,
            "{name}: joined where the last note ends it is {ended}, {over} held over"
        );
        // (Not asked of the bowed strings: a bow lifted where the next note
        // begins lays on again, 6 dB up for 25 ms on the viola.)
        let bowed = row.mono() && row.string(&first).is_some();
        for k in 0..if row.mono() && !bowed { 8 } else { 0 } {
            let at = |x: &[f32]| rms(span(x, 9_600 + 1_200 * k, 10_800 + 1_200 * k));
            let (ended, over) = (at(&ends), at(&holds));
            assert!(
                ended <= 1.19 * over + 1e-4,
                "{name}: joined where the last note ends it is {ended} some {} ms on, {over} held over",
                25 * k
            );
        }
    }

    // An `Off` and a new note on one frame: the `Off` first (written order),
    // so a pool of one takes the let-go voice: no steal.
    let order = Bench::new(row.clone(), 1, vec![first])
        .at(0, Ev::On(1, 0, 1.0, 96_000))
        .at(9_600, Ev::Off(1))
        .at(9_600, Ev::On(2, 0, 1.0, 96_000))
        .hear(SECOND / 2, false);
    assert_eq!(order.steals, 0, "{name}: an Off and an On on one frame");
    // ...and heard in that order: as the Off a frame before the On sounds
    // (within 1 dB), the new note not let go by the Off.
    let before = Bench::new(row.clone(), 1, vec![first])
        .at(0, Ev::On(1, 0, 1.0, 96_000))
        .at(9_599, Ev::Off(1))
        .at(9_600, Ev::On(2, 0, 1.0, 96_000))
        .hear(SECOND / 2, false);
    let after = |x: &[f32]| rms(span(x, 9_600 + 2 * Q, SECOND / 2));
    let (heard, stated) = (after(&order.out), after(&before.out));
    // (Within 1 dB; a bow's one string within 3: started a frame apart it may
    // settle into another motion.)
    let within = if row.mono() && row.string(&first).is_some() {
        1.42
    } else {
        1.12
    };
    assert!(
        heard > stated / within && heard < within * stated,
        "{name}: after an Off and an On on one frame {heard}, the Off a frame before {stated}"
    );

    // Each per-note value is its own note's: a second note (of another
    // pitch, where the row has pitches), 60 dB down,
    // with one of its own values at an end of its range, leaves the first
    // as it sounds beside that note with its values at their defaults
    // (within what is left of the second: the instrument's own rules, a
    // closed hat damping an open one, are the same either way).
    if !row.mono() {
        let beside = |port: Option<(u16, f32)>| {
            let song = solo(row.clone(), |s, n| {
                s.note(n, note(1, 0, 24_000, first));
                let other = curve_any(note(2, 0, 24_000, second), gain, &[(Beat::ZERO, -60.0)]);
                let other = match port {
                    Some((i, v)) => curve_any(other, i, &[(Beat::ZERO, v)]),
                    None => other,
                };
                s.note(n, other);
            });
            play(&song, SECOND)
        };
        let plain = beside(None);
        let level = rms(&plain).max(1e-6);
        // (The other note alone, as it is and with its value: where that
        // moves it alone, it moves it beside this one too, in the same
        // render: the positive control.)
        let other_alone = |port: Option<(u16, f32)>| {
            let song = solo(row.clone(), |s, n| {
                let other = curve_any(note(2, 0, 24_000, second), gain, &[(Beat::ZERO, -60.0)]);
                let other = match port {
                    Some((i, v)) => curve_any(other, i, &[(Beat::ZERO, v)]),
                    None => other,
                };
                s.note(n, other);
            });
            play(&song, SECOND)
        };
        let alone = other_alone(None);
        for (i, spec) in ports_of::<F>(Scope::Note) {
            if i == gain {
                continue;
            }
            for v in [spec.lo, spec.hi] {
                let moved = beside(Some((i, v)));
                let leak = rms(&diff(&moved, &plain));
                assert!(
                    leak < 0.02 * level,
                    "{name}: port {} at {v} on another note moved this one: {leak} of {level}",
                    spec.name
                );
                if same(&other_alone(Some((i, v))), &alone).is_err() {
                    assert!(
                        same(&moved, &plain).is_err(),
                        "{name}: port {} at {v} moves a note alone and not beside another",
                        spec.name
                    );
                }
            }
        }
    }

    // A port held at its default is the port left alone, bit for bit; at
    // either end of its range, finite and bounded.
    let with = |set: &dyn Fn(&mut SongBuilder, NodeRef<F>) -> Note<F>| {
        play(
            &solo(row.clone(), |s, n| {
                let held = set(s, n);
                s.note(n, held);
            }),
            SECOND,
        )
    };
    let bare = with(&|_, _| note(1, 0, 12_000, first));
    let defaults = with(&|s, n| {
        for (i, p) in ports_of::<F>(Scope::Node) {
            bind_any(s, n, i, &[(Beat::ZERO, p.default)]);
        }
        let mut held = note(1, 0, 12_000, first);
        for (i, p) in ports_of::<F>(Scope::Note) {
            held = curve_any(held, i, &[(Beat::ZERO, p.default)]);
        }
        held
    });
    assert_same(
        &defaults,
        &bare,
        &format!("{name}: every port at its default"),
    );
    for (i, p) in F::PORTS.iter().enumerate() {
        let i = i as u16;
        for v in [p.lo, p.hi] {
            let out = with(&|s, n| {
                let held = note(1, 0, 12_000, first);
                if p.scope == Scope::Node {
                    bind_any(s, n, i, &[(Beat::ZERO, v)]);
                    held
                } else {
                    curve_any(held, i, &[(Beat::ZERO, v)])
                }
            });
            assert!(
                out.iter().all(|x| x.is_finite()),
                "{name}: {} at {v}",
                p.name
            );
            assert!(
                peak(&out) < EXTREME,
                "{name}: {} at {v}: {}",
                p.name,
                peak(&out)
            );
        }
    }

    // Which of its ports move its sound (each at the end of its range
    // farther from its default): a kind's rows together move every one
    // ([`rows_laws`]).
    let (lo, hi) = row.range();
    let long = |hit: F::Hit, set: &Holding<'_, F>| {
        play(
            &solo(row.clone(), |s, n| {
                let held = set(s, n, note(1, 0, 36_000, hit));
                s.note(n, held);
            }),
            3 * SECOND / 2,
        )
    };
    let mut moved = BTreeSet::new();
    for (i, p) in F::PORTS.iter().enumerate() {
        if p.scope == Scope::Node && lo == hi {
            continue;
        }
        let i = i as u16;
        let ends = if (p.hi - p.default).abs() >= (p.lo - p.default).abs() {
            [p.hi, p.lo]
        } else {
            [p.lo, p.hi]
        };
        // (Each kind of hit in turn, until one is moved: a vibrato is sung
        // on a sung note only.)
        // (Either end of its range: the one farther from its default
        // first; a filter already open does not open further.)
        let moves = ends.iter().any(|&v| {
            let set = |s: &mut SongBuilder, n: NodeRef<F>, held: Note<F>| {
                if p.scope == Scope::Node {
                    bind_any(s, n, i, &[(Beat::ZERO, v)]);
                    held
                } else {
                    curve_any(held, i, &[(Beat::ZERO, v)])
                }
            };
            hits.iter().any(|(_, hit)| {
                let plain = long(*hit, &|_, _, held| held);
                same(&long(*hit, &set), &plain).is_err()
            })
        });
        let v = ends[0];
        // (A node port that answers held chords, a Leslie's automatic
        // mode: three notes held together.)
        let moves = moves
            || (p.scope == Scope::Node && {
                let chord = |bound: bool| {
                    play(
                        &solo(row.clone(), |s, n| {
                            if bound {
                                bind_any(s, n, i, &[(Beat::ZERO, v)]);
                            }
                            for (k, along) in [0.4, 0.5, 0.6].into_iter().enumerate() {
                                let pitch = pitch_of(&row, along);
                                if let Some((_, hit)) = row.hits(pitch).first() {
                                    s.note(n, note(10 + k as u32, 0, 72_000, *hit));
                                }
                            }
                        }),
                        2 * SECOND,
                    )
                };
                same(&chord(true), &chord(false)).is_err()
            });
        // (And one that is heard only on the way from a note to the next: a
        // held one, and one joined to it a little higher.)
        let moves = moves
            || (p.scope == Scope::Note && {
                let joined = |along| {
                    let hits = row.hits(pitch_of(&row, along));
                    hits.into_iter().map(|h| h.1).find(|h| row.legato(h))
                };
                let line = |bound: bool| {
                    let (from, to) = (joined(0.4)?, joined(0.6)?);
                    let song = solo(row.clone(), |s, n| {
                        s.note(n, note(1, 0, 12_000, from));
                        let mut next = note(2, 12_000, 24_000, to);
                        if bound {
                            next = curve_any(next, i, &[(Beat::ZERO, v)]);
                        }
                        s.note(n, next);
                    });
                    Some(play(&song, SECOND))
                };
                match (line(true), line(false)) {
                    (Some(a), Some(b)) => same(&a, &b).is_err(),
                    _ => false,
                }
            });
        // (A node port that says how another is done, as where a voice sings
        // or how quick a chorus swirls: heard with that one turned up.)
        let moves = moves
            || (p.scope == Scope::Node
                && F::PORTS.iter().enumerate().any(|(k, other)| {
                    let up = |bound: bool| {
                        play(
                            &solo(row.clone(), |s, n| {
                                if bound {
                                    bind_any(s, n, i, &[(Beat::ZERO, v)]);
                                }
                                let at = [(Beat::ZERO, other.hi)];
                                if other.scope == Scope::Node {
                                    bind_any(s, n, k as u16, &at);
                                }
                                if let Some((_, hit)) = hits.first() {
                                    let mut held = note(1, 0, 36_000, *hit);
                                    if other.scope == Scope::Note {
                                        held = curve_any(held, k as u16, &at);
                                    }
                                    s.note(n, held);
                                }
                            }),
                            3 * SECOND / 2,
                        )
                    };
                    let its =
                        other.scope == Scope::Note || (other.name != p.name && row.turns(p.word));
                    its && same(&up(true), &up(false)).is_err()
                }));
        if moves {
            moved.insert(p.name);
        }
    }
    moved
}

/// The voices laws over rows of one kind (by name), and each row's promise
/// for its ports: every per-note port in its table that it has
/// ([`Listed::turns`]) moves its note, one it has not moves nothing, and on a
/// row with pitches every node port moves its sound (a kit's group ports
/// move their own group: their own law). A port no row could hear is no
/// port of the row. Each note port is heard where its kind says it is read
/// ([`reads_as_declared`], on its first row: a kind's reading is its code's).
fn rows_laws<F: Listed>(rows: impl IntoIterator<Item = (F, String)>) {
    let mut read: BTreeSet<&str> = BTreeSet::new();
    for (row, name) in rows {
        let (lo, hi) = row.range();
        let kit = lo == hi;
        // (When a port is read is its kind's: the first row that has the port
        // says it.)
        let asked: BTreeSet<&str> = F::PORTS
            .iter()
            .filter(|p| row.turns(p.word) && read.insert(p.name))
            .map(|p| p.name)
            .collect();
        if !asked.is_empty() {
            let hits: Vec<F::Hit> = row
                .hits(pitch_of(&row, 0.5))
                .into_iter()
                .map(|h| h.1)
                .collect();
            reads_as_declared(&row, &hits, &name, &|port| asked.contains(port));
        }
        let moved = voices_laws(row.clone(), &name);
        for p in F::PORTS {
            if p.scope == Scope::Node && kit {
                continue;
            }
            // (One word a row says it has not moves nothing on it at all.)
            let (moves, turns) = (moved.contains(p.name), row.turns(p.word));
            assert!(
                moves == turns,
                "{name}: {} moves {}",
                p.name,
                if moves {
                    "it, and it has no such thing"
                } else {
                    "nothing"
                }
            );
        }
    }
}

// ---- The families --------------------------------------------------------

#[test]
fn every_gabber_and_riser_row_keeps_the_voices_laws() {
    use crate::instruments::node::{Gabber, Riser, gabber, riser};
    rows_laws(
        gabber::PRESETS
            .iter()
            .map(|p| (Gabber::new(*p), p.name.to_string())),
    );
    rows_laws(
        riser::PRESETS
            .iter()
            .map(|p| (Riser::new(*p), p.name.to_string())),
    );
}

#[test]
fn every_synth_row_keeps_the_voices_laws() {
    use crate::instruments::node::{AcidSynth, FmSynth, WaveSynth, synth};
    rows_laws(
        synth::FM_PRESETS
            .iter()
            .map(|p| (FmSynth::new(*p), p.name.to_string())),
    );
    rows_laws(
        synth::WAVE_PRESETS
            .iter()
            .map(|p| (WaveSynth::new(*p), p.name.to_string())),
    );
    rows_laws(
        synth::ACID_PRESETS
            .iter()
            .map(|p| (AcidSynth::new(*p), p.name.to_string())),
    );
}

#[test]
fn every_band_row_keeps_the_voices_laws() {
    use crate::instruments::node::{Band, Eights, Supersaws, band, eight};
    rows_laws(
        eight::PRESETS
            .iter()
            .map(|p| (Eights::new(*p), p.name.to_string())),
    );
    rows_laws(
        band::PRESETS
            .iter()
            .map(|p| (Band::new(*p), p.name.to_string())),
    );
    rows_laws(
        band::SUPERSAWS
            .iter()
            .map(|p| (Supersaws::new(*p), p.name.to_string())),
    );
}

#[test]
fn every_cello_row_keeps_the_voices_laws() {
    rows_laws(
        crate::instruments::node::cello::PRESETS
            .iter()
            .map(|p| (crate::instruments::node::Cello::new(*p), p.name.to_string())),
    );
}

#[test]
fn every_brass_row_keeps_the_voices_laws() {
    rows_laws(
        crate::instruments::node::blown::BRASS_PRESETS
            .iter()
            .map(|p| (crate::instruments::node::Brass::new(*p), p.name.to_string())),
    );
}

#[test]
fn every_woodwind_row_keeps_the_voices_laws() {
    rows_laws(
        crate::instruments::node::blown::WOOD_PRESETS
            .iter()
            .map(|p| {
                (
                    crate::instruments::node::Woodwind::new(*p),
                    p.name.to_string(),
                )
            }),
    );
}

#[test]
fn every_organ_row_keeps_the_voices_laws() {
    use crate::instruments::node::{PipePads, PipePedal, Pipes};
    rows_laws([(Pipes::new(), "organ".to_string())]);
    rows_laws([(PipePads::new(), "organ pads".to_string())]);
    rows_laws([(PipePedal::new(), "organ pedal".to_string())]);
    // (A stop port a stop: as many as each registration draws.)
    let stops = |ports: &[crate::song::PortSpec]| {
        ports.iter().filter(|p| p.says.ends_with("1 drawn")).count()
    };
    assert_eq!(stops(Pipes::PORTS), dsp::Registration::ORGAN.stops.len());
    assert_eq!(stops(PipePads::PORTS), dsp::Registration::PADS.stops.len());
    assert_eq!(
        stops(PipePedal::PORTS),
        dsp::Registration::PEDAL.stops.len()
    );
}

/// The choir rows `chunk` of six (each test well under the gate's two
/// minutes).
fn choir_rows(chunk: usize) {
    let rows = crate::instruments::node::sung::PRESETS;
    rows_laws(rows.iter().skip(chunk).step_by(6).map(|p| {
        (
            crate::instruments::node::Choirs::new(*p),
            p.name.to_string(),
        )
    }));
}

#[test]
fn every_choir_row_keeps_the_voices_laws_0() {
    choir_rows(0);
}

#[test]
fn every_choir_row_keeps_the_voices_laws_1() {
    choir_rows(1);
}

#[test]
fn every_choir_row_keeps_the_voices_laws_2() {
    choir_rows(2);
}

#[test]
fn every_choir_row_keeps_the_voices_laws_3() {
    choir_rows(3);
}

#[test]
fn every_choir_row_keeps_the_voices_laws_4() {
    choir_rows(4);
}

#[test]
fn every_choir_row_keeps_the_voices_laws_5() {
    choir_rows(5);
}

#[test]
fn every_chip_row_keeps_the_voices_laws() {
    rows_laws(
        crate::instruments::node::chip::PRESETS
            .iter()
            .map(|p| (crate::instruments::node::Chip::new(*p), p.name.to_string())),
    );
}

#[test]
fn every_lute_row_keeps_the_voices_laws() {
    rows_laws(
        crate::instruments::node::struck::LUTE_PRESETS
            .iter()
            .map(|p| (crate::instruments::node::Lutes::new(*p), p.name.to_string())),
    );
}

/// The struck rows `chunk` of three (each test well under the gate's two
/// minutes: a bell rings long).
fn struck_rows(chunk: usize) {
    rows_laws(
        crate::instruments::node::struck::STRUCK_PRESETS
            .iter()
            .skip(chunk)
            .step_by(3)
            .map(|p| (crate::instruments::node::Bars::new(*p), p.name.to_string())),
    );
}

#[test]
fn every_struck_row_keeps_the_voices_laws_0() {
    struck_rows(0);
}

#[test]
fn every_struck_row_keeps_the_voices_laws_1() {
    struck_rows(1);
}

#[test]
fn every_struck_row_keeps_the_voices_laws_2() {
    struck_rows(2);
}

/// The catalogue lists every row once by its own name, each with at least
/// one hit kind and its three per-note ports first where it is pitched;
/// and every row plays its tour phrase through a strip: built, finite,
/// sounding, under the stated peak.
/// Every kind the catalogue has rows of.
const KINDS: &[&str] = &[
    "FmSynth",
    "WaveSynth",
    "AcidSynth",
    "Band",
    "Eights",
    "Supersaws",
    "Cello",
    "Brass",
    "Woodwind",
    "Pipes",
    "PipePads",
    "PipePedal",
    "Choirs",
    "Chip",
    "Lutes",
    "Bars",
    "Hands",
    "Tonewheels",
    "Clavinet",
    "Modelled",
    "Grand",
    "ChipDrums",
    "ModelKit",
    "Machine",
    "Guitar",
    "Pad",
    "Wobble",
    "Kit",
];

/// The catalogue: unique names, at least a hundred rows, a row of every
/// kind; every row plays (finite, heard, under the stated peak) through a
/// strip of the desk at its own authored level, and the rows of a role are
/// within 6 dB of each other's loudness there (a bass's phrase in a bass's
/// register). Half the rows a test (each plays two seconds).
fn catalogue_law(half: usize) -> Vec<(Role, &'static str, f32)> {
    let all = crate::instruments::node::catalogue();
    let mut names: Vec<&str> = all.iter().map(|e| e.name()).collect();
    names.sort_unstable();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before, "a name twice");
    assert!(before >= 100, "{before} rows");
    let kinds: std::collections::BTreeSet<&str> = all.iter().map(|e| e.kind()).collect();
    for kind in KINDS {
        assert!(kinds.contains(kind), "no row of {kind}: {kinds:?}");
    }
    assert!(
        crate::instruments::node::catalogue::root((0.0, 127.0), Role::Bass) <= 43.0,
        "a full-range bass plays its phrase above a bass's register"
    );
    let mut heard = Vec::new();
    for e in all.iter().skip(half).step_by(2) {
        assert!(!e.hits().is_empty(), "{}: no hit", e.name());
        assert!(
            crate::instruments::node::levels::of(e.name()).is_some(),
            "{}: no level authored",
            e.name()
        );
        let mut s = SongBuilder::new(map());
        let mut desk = crate::fx::desk::Desk::new(&mut s, crate::fx::desk::Space::default());
        if let Err(err) = e.tour(&mut s, &mut desk, 0) {
            panic!("{}: {err}", e.name());
        }
        let song = s
            .build()
            .unwrap_or_else(|err| panic!("{}: {err:?}", e.name()));
        let out = play(&song, 2 * SECOND);
        assert!(out.iter().all(|v| v.is_finite()), "{}", e.name());
        assert!(peak(&out) > 1e-4, "{}: silent", e.name());
        assert!(peak(&out) < LOUDEST, "{}: {}", e.name(), peak(&out));
        heard.push((
            e.role(),
            e.name(),
            dsp::measure::loudness(&out, RATE as f32),
        ));
    }
    heard
}

/// Every row within 3 dB of the loudness the levels were authored to
/// ([`crate::instruments::node::levels::TARGET`]): one interval for every row of every
/// role, so two rows of a role are within 6 dB whichever half of the
/// catalogue measured them.
fn within_a_role(heard: &[(Role, &'static str, f32)]) {
    let target = crate::instruments::node::levels::TARGET;
    let off: Vec<String> = (heard.iter())
        .filter(|(_, _, lufs)| (lufs - target).abs() > 3.0)
        .map(|(role, name, lufs)| format!("{role:?} {name}: {lufs} LUFS"))
        .collect();
    assert!(
        off.is_empty(),
        "more than 3 dB from {target} LUFS: {off:#?}"
    );
}

#[test]
fn the_catalogue_lists_and_plays_every_row_0() {
    within_a_role(&catalogue_law(0));
}

#[test]
fn the_catalogue_lists_and_plays_every_row_1() {
    within_a_role(&catalogue_law(1));
}

#[test]
fn every_drum_machine_row_keeps_the_voices_laws() {
    rows_laws(crate::instruments::node::machine::PRESETS.iter().map(|p| {
        (
            crate::instruments::node::Machine::new(*p),
            p.name.to_string(),
        )
    }));
}

/// Each group's level and tuning move that group's strokes and no other's:
/// a stroke of every group, each alone, with one group's port moved, is the
/// same bit for bit where it is another group's, and not where it is its
/// own. `strokes`: a row and a hit of each group, and its group.
fn group_ports_move_their_own_group<F: Listed>(strokes: &[(F, F::Hit, usize)], what: &str) {
    let at = |name: &str| F::PORTS.iter().position(|p| p.name == name);
    let (Some(levels), Some(tunes)) = (at("KICK_LEVEL"), at("KICK_TUNE")) else {
        panic!("{what}: no group ports");
    };
    let groups = F::PORTS
        .iter()
        .filter(|p| p.name.ends_with("_LEVEL"))
        .count() as u16;
    for g in 0..groups {
        for (port, v) in [(levels as u16 + g, -12.0), (tunes as u16 + g, 7.0)] {
            for (row, hit, group) in strokes {
                let hear = |moved: bool| {
                    let song = solo(row.clone(), |s, n| {
                        if moved {
                            bind_any(s, n, port, &[(Beat::ZERO, v)]);
                        }
                        s.note(n, note(1, 0, 100, *hit));
                    });
                    play(&song, SECOND / 2)
                };
                let (plain, moved) = (hear(false), hear(true));
                let said = format!("{what}: port {port} on a stroke of group {group}");
                if *group == usize::from(g) {
                    assert_differ(&moved, &plain, &said);
                } else {
                    assert_same(&moved, &plain, &said);
                }
            }
        }
    }
}

#[test]
fn every_drum_machine_group_port_moves_its_own_group_and_only_it() {
    use crate::instruments::node::machine::{MACHINE, TABLA};
    use crate::instruments::node::{Machine, Word};
    // (Each word's group as a drummer has it, not as the code says.)
    let strokes: Vec<_> = [
        ("k", 0),
        ("s", 1),
        ("h", 2),
        ("t1", 3),
        ("cr", 4),
        ("dha", 5),
    ]
    .iter()
    .filter_map(|(w, g)| {
        let hit = Word::named(w)?;
        let row = Machine::new(if *w == "dha" { TABLA } else { MACHINE });
        Some((row, hit, *g))
    })
    .collect();
    assert_eq!(strokes.len(), 6);
    group_ports_move_their_own_group(&strokes, "drum machine");
}

#[test]
fn every_modelled_kit_group_port_moves_its_own_group_and_only_it() {
    use crate::instruments::node::ModelKit;
    let Some(kit) = ModelKit::named("drum kit") else {
        panic!("drum kit")
    };
    let Some(conga) = ModelKit::named("conga") else {
        panic!("conga")
    };
    let pieces = [
        ("kick", 0),
        ("snare", 1),
        ("hat", 2),
        ("high tom", 3),
        ("ride", 4),
    ];
    let mut strokes: Vec<_> = pieces
        .iter()
        .filter_map(|(p, g)| Some((kit, kit.piece(p)?, *g)))
        .collect();
    let open = conga.pieces().first().copied().unwrap_or("");
    strokes.extend(conga.piece(open).map(|h| (conga, h, 5)));
    assert_eq!(strokes.len(), 6);
    group_ports_move_their_own_group(&strokes, "modelled kit");
}

#[test]
fn every_chip_kit_group_port_moves_its_own_group_and_only_it() {
    use crate::instruments::node::{ChipDrums, Word};
    let strokes: Vec<_> = [("k", 0), ("s", 1), ("h", 2), ("t1", 3), ("cr", 4)]
        .iter()
        .filter_map(|(w, g)| Some((ChipDrums::new(), Word::named(w)?, *g)))
        .collect();
    assert_eq!(strokes.len(), 5);
    group_ports_move_their_own_group(&strokes, "chip kit");
}

fn played_rows(part: usize) {
    rows_laws(
        crate::instruments::node::played::HANDS
            .iter()
            .skip(part * 4)
            .take(4)
            .map(|p| {
                (
                    crate::instruments::node::Hands::new(*p),
                    p.name().to_string(),
                )
            }),
    );
}

#[test]
fn every_played_row_keeps_the_voices_laws_0() {
    played_rows(0);
}

#[test]
fn every_played_row_keeps_the_voices_laws_1() {
    played_rows(1);
}

#[test]
fn every_played_row_keeps_the_voices_laws_2() {
    played_rows(2);
}

#[test]
fn the_harpsichord_keeps_the_voices_laws() {
    rows_laws([(
        crate::instruments::node::Harpsichord::new(),
        "harpsichord".to_string(),
    )]);
}

#[test]
fn the_clavinet_keeps_the_voices_laws() {
    rows_laws([(
        crate::instruments::node::Clavinet::new(),
        "clavinet".to_string(),
    )]);
}

#[test]
fn the_tonewheels_keep_the_voices_laws() {
    rows_laws([(
        crate::instruments::node::Tonewheels::new(),
        "tonewheels".to_string(),
    )]);
}

/// Every instrument that is one under all its notes holds as many as it says,
/// or the song's pool if that is fewer, and one more takes one, counted: struck
/// together, spread over its range. (Seventeen keys on a tonewheel organ's
/// sixteen were a note lost and nobody told, twenty-four were eight.)
#[test]
fn one_note_more_than_an_instrument_holds_is_one_steal() {
    use crate::instruments::node::*;
    fn steals<F: Listed>(row: &F, pool: usize, notes: usize) -> u32 {
        let hit = |k| {
            let pitch = pitch_of(row, k as f32 / notes as f32);
            row.hits(pitch).first().map(|h| h.1).unwrap()
        };
        let bench = Bench::new(row.clone(), pool, (0..notes).map(hit).collect());
        let struck = |b: Bench<F>, k| b.at(0, Ev::On(k as u64 + 1, k, 1.0, 96_000));
        (0..notes).fold(bench, struck).hear(2 * Q, false).steals
    }
    fn holds<F: Listed>(row: F, pool: usize, most: usize) {
        let counted = [most, most + 1].map(|notes| steals(&row, pool, notes));
        assert_eq!(counted, [0, 1], "{row:?}");
    }
    // (Those with a string or a pipe a key hold them all: the pool's bound.)
    holds(Grand::new(), 8, 8);
    holds(Tines::new(tines::EPIANO), 8, 8);
    holds(Harpsichord::new(), 8, 8);
    holds(Clavinet::new(), 8, 8);
    holds(Pipes::new(), 12, 12);
    holds(Bars::new(struck::VIBES), 8, 8);
    // (Those with fewer hands than a song may ask for: their own.)
    holds(Tonewheels::new(), 99, 16);
    assert_eq!(steals(&Tonewheels::new(), 99, 24), 8);
    holds(
        Lutes::new(struck::OUD),
        99,
        struck::OUD.lute.courses().len(),
    );
    holds(Choirs::new(sung::CHANT), 99, 3);
    // (A choir holds what its parts can divide: a note a singer, and one more
    // takes one; of four under the tenors its three basses sing three.)
    let sung = |notes: &[f32]| {
        let hits = notes.iter().map(|n| sung::Sung::at(*n)).collect();
        let bench = Bench::new(Choirs::new(sung::CHOIR), 99, hits);
        let struck = |b: Bench<Choirs>, k| b.at(0, Ev::On(k as u64 + 1, k, 1.0, 96_000));
        (0..notes.len())
            .fold(bench, struck)
            .hear(2 * Q, false)
            .steals
    };
    let all = [
        38.0, 41.0, 44.0, 49.0, 51.0, 53.0, 55.0, 57.0, 59.0, 62.0, 65.0, 68.0, 36.0,
    ];
    assert_eq!([sung(&all[..12]), sung(&all)], [0, 1]);
    assert_eq!([sung(&all[..3]), sung(&[36.0, 38.0, 41.0, 44.0])], [0, 1]);
}

/// The strongest pitch (Hz) of one side of `x` between `lo` and `hi` Hz: the
/// lag of greatest normalised autocorrelation.
pub(super) fn pitch_between(x: &[f32], lo: f32, hi: f32) -> f32 {
    let rate = RATE as f32;
    let (short, long) = ((rate / hi) as usize, (rate / lo) as usize + 1);
    let mut best = (0.0f32, short.max(1));
    for lag in short.max(1)..=long {
        let (mut xy, mut xx, mut yy) = (0.0f32, 0.0f32, 0.0f32);
        for (a, b) in x.iter().zip(x.iter().skip(lag)) {
            xy += a * b;
            xx += a * a;
            yy += b * b;
        }
        let r = xy / (xx * yy).sqrt().max(1e-12);
        if r > best.0 {
            best = (r, lag);
        }
    }
    rate / best.1 as f32
}

/// How loud `x` is at its loudest tenth of a second (dB of its power).
fn loudest(x: &[f32]) -> f32 {
    let tenth = SECOND / 10;
    let windows = x.windows(tenth).step_by(tenth / 4);
    let most = windows.map(|w| w.iter().map(|v| v * v).sum::<f32>() / tenth as f32);
    10.0 * most.fold(0.0, f32::max).max(1e-20).log10()
}

/// One side of a stereo render, frames `from..to`.
pub(super) fn side(x: &[f32], from: usize, to: usize) -> Vec<f32> {
    x.as_chunks::<2>()
        .0
        .iter()
        .skip(from)
        .take(to.saturating_sub(from))
        .map(|[l, _]| *l)
        .collect()
}

/// What makes each played instrument what it is, measured: the clavinet's
/// yarn damps a string as its key comes up, where the kora, the koto and
/// the steel pan ring on; a Hammond's percussion sounds on a key struck
/// alone and not under one held; the theremin and the erhu reach a slurred
/// note by gliding through the pitches between.
#[test]
fn each_played_instrument_keeps_its_own_habit() {
    use crate::instruments::Played;
    use crate::instruments::node::voices::Tone;
    use crate::instruments::node::{Clavinet, Hands, Tonewheels};
    let ms = |t: f32| (t * RATE as f32) as usize;
    // (What is left 0.1 s after a 0.1 s note ends, of what it was at 0.05 s.)
    fn after<K: Listed<Hit = Tone>>(row: K) -> f32 {
        let ms = |t: f32| (t * RATE as f32) as usize;
        let pitch = pitch_of(&row, 0.4);
        let song = solo(row, |s, n| {
            s.note(n, note(1, 0, ms(0.1) as i64, Tone::at(pitch)));
        });
        let x = play(&song, ms(0.25));
        rms(&side(&x, ms(0.2), ms(0.25))) / rms(&side(&x, ms(0.05), ms(0.1))).max(1e-9)
    }
    let clav = after(Clavinet::new());
    assert!(clav < 0.05, "the clavinet rings on past its key: {clav}");
    for p in [Played::Kora, Played::Koto, Played::SteelPan] {
        let ring = after(Hands::new(p));
        assert!(ring > 0.2, "{p:?} is damped: {ring}");
    }

    // Percussion: a third harmonic, at the start of a key struck alone.
    let third = |alone: bool| {
        let song = solo(Tonewheels::new(), |s, n| {
            if !alone {
                s.note(n, note(1, 0, ms(2.0) as i64, Tone::at(48.0)));
            }
            s.note(n, note(2, ms(0.3) as i64, ms(1.0) as i64, Tone::at(60.0)));
        });
        let x = play(&song, ms(0.45));
        let heard = side(&x, ms(0.3), ms(0.45));
        let at = 3.0 * dsp::hz(60.0);
        let band = [(at * 0.97, at * 1.03)];
        dsp::measure::band_power(&heard, RATE as f32, 4096, 512, &band)
            .first()
            .copied()
            .unwrap_or(0.0)
    };
    let (alone, under) = (third(true), third(false));
    assert!(
        alone > 4.0 * under,
        "the percussion sounds under a held key: {alone} alone, {under} under"
    );

    // A slur glides: just after it, a pitch between the two.
    for p in [Played::Theremin, Played::Erhu] {
        let song = solo(Hands::new(p), |s, n| {
            s.note(n, note(1, 0, ms(2.0) as i64, Tone::at(64.0)));
            let slur = Tone::at(76.0).legato();
            s.note(n, note(2, ms(0.6) as i64, ms(1.0) as i64, slur));
        });
        let x = play(&song, ms(0.66));
        let (from, to) = (dsp::hz(64.0), dsp::hz(76.0));
        let moving = side(&x, ms(0.6), ms(0.63));
        let rises = pitch_between(&moving, from * 0.9, to * 1.1);
        assert!(
            rises > from * 1.08 && rises < to * 0.95,
            "{p:?} jumps: {rises} Hz between {from} and {to}"
        );
    }
}

/// A slurred bow takes over the note still held, on the same bow: on every
/// bowed row, a step wider than an octave and one down onto the open
/// string below land on their note (within half a semitone, as near as a
/// period is counted) with the sound never dropping out through the
/// change (no 20 ms of it under a quarter of the softer note); slurred to
/// nothing, it is the note begun afresh, sample for sample.
#[test]
fn a_slurred_bow_goes_on_to_any_note() {
    use crate::instruments::node::{Cello, Drawn, cello};
    let ms = |seconds: f32| (seconds * SECOND as f32) as usize;
    for preset in cello::PRESETS {
        let row = Cello::new(*preset);
        let a = Listed::range(&row).0 + 7.0;
        for b in [a + 16.0, a - 7.0] {
            let song = solo(row, |s, n| {
                s.note(n, note(1, 0, ms(0.62) as i64, Drawn::at(a)));
                let slur = Drawn::at(b).slurred();
                s.note(n, note(2, ms(0.6) as i64, ms(0.8) as i64, slur));
            });
            let x = play(&song, ms(1.4));
            let name = preset.name;
            let hz = pitch_between(
                &side(&x, ms(1.0), ms(1.3)),
                dsp::hz(b) * 0.9,
                dsp::hz(b) * 1.1,
            );
            let cents = 1200.0 * (hz / dsp::hz(b)).log2();
            assert!(
                cents.abs() < 50.0,
                "{name} {a} to {b}: {cents:.0} cents off"
            );
            let level = |from: f32, to: f32| rms(&side(&x, ms(from), ms(to)));
            let steady = level(0.3, 0.58).min(level(1.0, 1.3));
            let least = (0..11)
                .map(|k| level(0.58 + 0.02 * k as f32, 0.6 + 0.02 * k as f32))
                .fold(f32::MAX, f32::min);
            assert!(
                least > 0.25 * steady,
                "{name} {a} to {b}: {least} under {steady}"
            );
        }
        let alone = |hit: Drawn| {
            let song = solo(row, |s, n| s.note(n, note(1, 0, ms(0.5) as i64, hit)));
            play(&song, ms(0.6))
        };
        assert_same(
            &alone(Drawn::at(a).slurred()),
            &alone(Drawn::at(a)),
            &format!("{}: slurred to nothing", preset.name),
        );
    }
}

#[test]
fn every_pitched_modelled_row_keeps_the_laws() {
    rows_laws(crate::instruments::node::modelled::PITCHED.iter().map(|m| {
        let row = crate::instruments::node::Modelled::new(*m);
        (row, row.name().to_string())
    }));
}

fn model_kit_rows(part: usize) {
    let all = crate::instruments::node::ModelKit::all();
    let n = all.len().div_ceil(4);
    rows_laws(
        all.into_iter()
            .skip(part * n)
            .take(n)
            .map(|row| (row, row.name.to_string())),
    );
}

#[test]
fn every_modelled_kit_row_keeps_the_laws_0() {
    model_kit_rows(0);
}

#[test]
fn every_modelled_kit_row_keeps_the_laws_1() {
    model_kit_rows(1);
}

#[test]
fn every_modelled_kit_row_keeps_the_laws_2() {
    model_kit_rows(2);
}

#[test]
fn every_modelled_kit_row_keeps_the_laws_3() {
    model_kit_rows(3);
}

#[test]
fn the_grand_keeps_the_laws() {
    rows_laws([(
        crate::instruments::node::Grand::new(),
        "grand piano".to_string(),
    )]);
}

#[test]
fn the_chip_kit_keeps_the_laws() {
    rows_laws([(
        crate::instruments::node::ChipDrums::new(),
        "chip kit".to_string(),
    )]);
}

/// Each source sounds on its own; trimming the snare or cowbell lowers it.
#[test]
fn individual_kit_pieces_sound_and_take_their_trims() {
    fn strike<K: Kind + Clone>(kit: K, hit: K::Hit) -> f32 {
        let song = solo(kit, |s, n| s.note(n, note(1, 0, 12_000, hit).velocity(0.9)));
        let out = play(&song, SECOND / 2);
        assert!(out.iter().all(|v| v.is_finite()));
        assert!(peak(&out) > 1e-4);
        rms(&out)
    }
    let deep = ModelKit::named("deep kit").unwrap();
    strike(deep, deep.piece("kick").unwrap());
    let chip = ChipDrums::new();
    strike(chip, super::heard::hit_named(&chip, "hat").unwrap());
    let machine = Machine::new(machine::MACHINE);
    strike(machine, super::heard::hit_named(&machine, "kick").unwrap());
    let bell = super::heard::hit_named(&machine, "cowbell").unwrap();
    let quieter = machine.trim("cowbell", -12.0, 0.0).unwrap();
    assert!(strike(quieter, bell) < 0.9 * strike(machine, bell));

    let tight = Kit::new(kit::TIGHT);
    let snare = Stroke::of(Drum::Snare);
    let quieter = tight.trim("snare", -6.0, 2.0).unwrap();
    assert!(strike(quieter, snare) < 0.9 * strike(tight, snare));
}

/// A hit a row cannot play is refused when the song is built: a pitch
/// outside its range, a word it has not, a piece past its last.
#[test]
fn an_unplayable_hit_is_refused_at_build() {
    use crate::instruments::Played;
    use crate::instruments::node::voices::Tone;
    use crate::instruments::node::{
        ChipDrums, Grand, Hands, Keyed, Machine, ModelKit, Modelled, Piece, Sounded, Word, machine,
    };
    fn refused<K: Kind + Clone>(row: K, hit: K::Hit) -> bool {
        let mut s = SongBuilder::new(map());
        let n = s.add_as(NodeId(1), row);
        s.note(n, note(1, 0, 1_000, hit));
        s.output(n, 0, 0);
        matches!(s.build(), Err(crate::song::BuildError::Unplayable(_)))
    }
    assert!(refused(Hands::new(Played::SteelPan), Tone::at(30.0)));
    assert!(!refused(Hands::new(Played::SteelPan), Tone::at(70.0)));
    let key = |pitch| Keyed {
        pitch,
        touch: dsp::piano::Touch::Note,
    };
    assert!(refused(Grand::new(), key(10.0)));
    assert!(!refused(Grand::new(), key(60.0)));
    let timpani = Modelled::new(crate::instruments::Model::Timpani);
    assert!(refused(
        timpani,
        Sounded {
            pitch: 80.0,
            stroke: 0
        }
    ));
    assert!(refused(
        timpani,
        Sounded {
            pitch: 50.0,
            stroke: 40
        }
    ));
    let Some(kit) = ModelKit::named("drum kit") else {
        panic!("drum kit")
    };
    assert!(refused(
        kit,
        Piece {
            piece: 200,
            tune: 0.0
        }
    ));
    let Some(dha) = Word::named("dha") else {
        panic!("dha")
    };
    assert!(refused(Machine::new(machine::MACHINE), dha));
    assert!(!refused(Machine::new(machine::TABLA), dha));
    assert!(refused(ChipDrums::new(), dha));
}

/// A roll is its note's: struck on until the note's `Off`, then rung out (a
/// timpani's roll, and the kettles'), whatever note comes on another kettle
/// meanwhile.
#[test]
fn a_roll_ends_with_its_note() {
    use crate::instruments::node::{ModelKit, Modelled, Piece, Sounded};
    let rolled = |song: &Song| {
        let x = play(song, 4 * SECOND);
        let during = rms(&x[2 * SECOND / 4..2 * SECOND / 2]);
        let after = rms(&x[2 * 3 * SECOND..]);
        (during, after)
    };
    let timpani = solo(Modelled::new(crate::instruments::Model::Timpani), |s, n| {
        s.note(
            n,
            note(
                1,
                0,
                24_000,
                Sounded {
                    pitch: 45.0,
                    stroke: 1,
                },
            ),
        );
        s.note(
            n,
            note(
                2,
                6_000,
                2_000,
                Sounded {
                    pitch: 50.0,
                    stroke: 0,
                },
            ),
        );
    });
    let (during, after) = rolled(&timpani);
    assert!(
        during > 1e-3 && after < 0.05 * during,
        "timpani: {during} then {after}"
    );
    let Some(kettles) = ModelKit::named("kettle drums") else {
        panic!("kettle drums")
    };
    let roll = Piece {
        piece: 1,
        tune: 0.0,
    };
    let kettles = solo(kettles, |s, n| s.note(n, note(1, 0, 24_000, roll)));
    let (during, after) = rolled(&kettles);
    assert!(
        during > 1e-3 && after < 0.05 * during,
        "kettles: {during} then {after}"
    );
}

/// The grand's keys: one let up is damped (its damper falls), one held
/// rings on; and the sustain pedal, down, holds a key let up as if held.
#[test]
fn the_grands_dampers_fall_on_a_key_let_up_unless_the_pedal_holds_it() {
    use crate::instruments::node::{Grand, Keyed};
    let key = Keyed {
        pitch: 60.0,
        touch: dsp::piano::Touch::Note,
    };
    let after = |len: i64, pedal: bool| {
        let song = solo(Grand::new(), |s, n| {
            if pedal {
                s.bind(n, Grand::PEDAL, Curve::constant(1.0));
            }
            s.note(n, note(1, 0, len, key));
        });
        let x = play(&song, 2 * SECOND);
        rms(&x[2 * SECOND..3 * SECOND])
    };
    let (up, held, pedalled) = (
        after(24_000, false),
        after(96_000, false),
        after(24_000, true),
    );
    assert!(
        up < 0.2 * held,
        "a key let up rings on: {up} against {held}"
    );
    assert!(
        pedalled > 0.5 * held,
        "the pedal does not hold it: {pedalled} against {held}"
    );
}

/// A pad's or a drone's note dies away after its `Off` (over its own
/// release), where the note held still sounds.
#[test]
fn a_held_modelled_note_dies_away_at_its_off() {
    use crate::instruments::node::{Modelled, Sounded};
    for model in [
        crate::instruments::Model::Pad,
        crate::instruments::Model::Tanpura,
    ] {
        let after = |len: i64| {
            let song = solo(Modelled::new(model), |s, n| {
                s.note(
                    n,
                    note(
                        1,
                        0,
                        len,
                        Sounded {
                            pitch: 50.0,
                            stroke: 0,
                        },
                    ),
                );
            });
            let x = play(&song, 4 * SECOND);
            rms(&x[2 * 3 * SECOND..2 * 7 * SECOND / 2])
        };
        let (gone, held) = (after(24_000), after(4 * 48_000));
        assert!(gone < 0.1 * held, "{model:?}: {gone} against {held}");
    }
}

/// Every kit, drum machine, gabber kick, and modelled kit row struck on all its
/// pieces with no word said matches release-4 (`13ce40c7`) to the bit or within
/// `-120 dB`. Also checks a planted `1 / tanh(1)` gain distortion (the exact
/// `Metal::hit_tuned` regression that inflated plain cymbals by +2.37 dB) fails
/// the `-120 dB` bound.
#[test]
fn plain_drums_match_release_4() {
    use crate::instruments::node::gabber::{Boom, Gabber, PRESETS as GABBER_PRESETS};
    use crate::instruments::node::kit::{
        DULL_HAT, Drum, Kit, LOW_CLAP, PRESETS as KIT_PRESETS, Stroke,
    };
    use crate::instruments::node::machine::{Machine, PRESETS as MACHINE_PRESETS, Word};
    use crate::instruments::node::modelled::ModelKit;

    const STEP: i64 = 7_200; // 0.15 s per piece

    let fp = |audio: &[f32]| -> (u64, f64, [f64; 8]) {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut sum_sq: f64 = 0.0;
        let mut proj = [0.0f64; 8];
        let mut st: u64 = 0x9e37_79b9_7f4a_7c15;
        for &s in audio {
            let bits = if s == 0.0 { 0u32 } else { s.to_bits() };
            hash ^= u64::from(bits);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
            let x = f64::from(s);
            sum_sq += x * x;
            st = st.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let mut z = st;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            for (k, p) in proj.iter_mut().enumerate() {
                let sign = if ((z >> k) & 1) == 0 { 1.0 } else { -1.0 };
                *p += x * sign;
            }
        }
        let scale = 1.0 / (audio.len().max(1) as f64).sqrt();
        for p in &mut proj {
            *p *= scale;
        }
        (hash, sum_sq.sqrt(), proj)
    };

    let err_db = |len: usize, norm: f64, a: &[f64; 8], b: &[f64; 8]| -> f64 {
        let mse = a
            .iter()
            .zip(b.iter())
            .map(|(x, y)| (x - y).powi(2))
            .sum::<f64>()
            / 8.0;
        let rms_ref = norm / (len.max(1) as f64).sqrt();
        20.0 * (mse.sqrt() / rms_ref.max(1e-30)).max(1e-12).log10()
    };

    fn render_all<K: Kind<Hit: Copy> + Clone>(row: K, hits: &[K::Hit]) -> Vec<f32> {
        let song = solo(row, |s, n| {
            for (i, &h) in hits.iter().enumerate() {
                s.note(n, note(i as u32 + 1, i as i64 * STEP, STEP / 2, h));
            }
        });
        play(&song, hits.len() * STEP as usize + SECOND / 2)
    }

    // Stored release-4 (13ce40c7) fingerprints: (kind, name, fnv64, l2_norm, 8 Rademacher projections)
    const R4: &[(&str, &str, u64, f64, [f64; 8])] = &[
        (
            "kit",
            "kit",
            0x9e9d072f7e198e33,
            1.189216391166e2,
            [
                1.602411156239e-1,
                3.860595653157e-1,
                -1.308457975678e-1,
                3.288262140924e-1,
                1.079218235558e-1,
                -2.824814506451e-2,
                1.221368098997e-1,
                3.264625046870e-1,
            ],
        ),
        (
            "kit",
            "tight kit",
            0x17eb64b8d3ef7955,
            1.159354396188e2,
            [
                -6.217462884576e-3,
                1.950902539200e-1,
                -3.853592626112e-2,
                5.627455827851e-2,
                2.347350043089e-1,
                -4.309077060128e-1,
                1.137116449947e-1,
                -9.863336248388e-3,
            ],
        ),
        (
            "kit",
            "metal kit",
            0xdfd6d2be1e463d7d,
            1.316853373731e2,
            [
                2.677523429009e-1,
                5.242824969617e-1,
                2.567587220054e-2,
                3.315212168394e-1,
                -9.689834522552e-2,
                3.924100105086e-2,
                4.308166130623e-1,
                3.417675501457e-1,
            ],
        ),
        (
            "kit",
            "garage kit",
            0x2a49a031ee9a994f,
            1.418535806569e2,
            [
                3.609742003617e-1,
                3.911202635702e-1,
                9.553725771938e-2,
                3.121170256868e-1,
                3.652822524931e-1,
                1.245771317510e-1,
                -1.921830933467e-1,
                2.907001070646e-1,
            ],
        ),
        (
            "kit",
            "studio kit",
            0x48b65afe9aa5a1aa,
            1.160167266024e2,
            [
                2.155028847981e-1,
                3.459411087427e-1,
                1.462855402100e-1,
                1.783205720176e-1,
                -4.674847030382e-2,
                -2.402137608997e-1,
                1.316224917773e-1,
                2.421322657103e-1,
            ],
        ),
        (
            "kit",
            "808",
            0x0c8c90f5c4a7853a,
            9.050976629223e1,
            [
                1.399660866160e-1,
                4.731666049253e-1,
                -1.536997261378e-1,
                1.868878439943e-1,
                -2.086190282646e-1,
                1.134627198056e-1,
                9.941380746300e-3,
                -3.215364336913e-1,
            ],
        ),
        (
            "kit",
            "909",
            0x4895614fa54eb12c,
            9.802731715300e1,
            [
                2.170122839856e-1,
                3.423872129043e-1,
                5.619996395011e-2,
                1.410563839949e-1,
                -1.885030982915e-1,
                6.243424083832e-2,
                -3.324744158772e-2,
                -1.291391534711e-1,
            ],
        ),
        (
            "kit",
            "low clap",
            0xaf4913b2f4f2bc05,
            8.969731221570e1,
            [
                1.377174552990e-1,
                4.594431521782e-1,
                -1.529985010277e-1,
                1.814720402872e-1,
                -2.270064065983e-1,
                1.178666480712e-1,
                2.634471502793e-2,
                -3.088022511238e-1,
            ],
        ),
        (
            "kit",
            "dull hat",
            0xbdf92d107cc8f4b3,
            8.996499346925e1,
            [
                1.368098897540e-1,
                4.796086804871e-1,
                -1.633155761296e-1,
                1.631454805155e-1,
                -2.285545260344e-1,
                1.191628741938e-1,
                -1.222115487513e-4,
                -2.923729086442e-1,
            ],
        ),
        (
            "machine",
            "drum machine",
            0xe8dc2204ad368df5,
            3.776980549624e2,
            [
                -1.224143676317e0,
                2.861126808204e-1,
                -1.789310971355e-1,
                1.752620643652e0,
                4.207624045814e-1,
                -2.496297547224e-1,
                -5.011277632650e-1,
                1.797920855999e-1,
            ],
        ),
        (
            "machine",
            "tabla",
            0x985c959b9fb77e2b,
            3.061600275416e2,
            [
                1.419349473880e-1,
                3.817282101938e-1,
                -6.281675024814e-1,
                -4.005486672286e-1,
                -5.841037431720e-1,
                1.276168340822e0,
                -2.882934609695e-1,
                5.537256864191e-1,
            ],
        ),
        (
            "machine",
            "darbuka",
            0xb9f70e9206d74c3d,
            9.058165773244e1,
            [
                3.337973547773e-1,
                4.995835095207e-1,
                -2.335136766773e-1,
                2.687252496494e-1,
                2.545477320640e-1,
                2.593941791090e-1,
                -2.002694025230e-1,
                -5.469029922834e-1,
            ],
        ),
        (
            "machine",
            "bodhran",
            0x8d3e34f5db2b3aa7,
            9.583757538680e1,
            [
                6.524478035505e-2,
                4.499081275517e-1,
                5.804368324182e-2,
                1.044731309960e-1,
                7.212992086604e-2,
                -2.793581739665e-1,
                6.265471049854e-2,
                -1.587227800950e-1,
            ],
        ),
        (
            "machine",
            "kendhang",
            0xdae616ff5e3f1643,
            1.082022179381e2,
            [
                2.459132876029e-1,
                5.929430256516e-2,
                -1.647570665374e-1,
                -1.804124088704e-1,
                -7.259045090404e-2,
                7.238973560065e-1,
                -6.950113493734e-2,
                -2.101129692171e-2,
            ],
        ),
        (
            "gabber",
            "gabber kick",
            0xabaf2f1786c01c41,
            8.733024871775e1,
            [
                -4.875235602932e-2,
                -2.721887537739e-1,
                2.419262865929e-1,
                2.367918515331e-1,
                -4.255805004792e-1,
                -1.582388976132e-1,
                -8.633484415926e-1,
                -3.646093462589e-1,
            ],
        ),
        (
            "gabber",
            "hard kick",
            0xf60edf5becd2830f,
            9.303658820721e1,
            [
                2.671560101392e-1,
                -5.041066006961e-3,
                -2.080015625016e-2,
                -5.727253549986e-1,
                -1.186735174469e-1,
                -1.581091828964e-1,
                3.611865994687e-1,
                1.316310528525e-1,
            ],
        ),
        (
            "gabber",
            "boom kick",
            0x67bd29990a8796a7,
            8.614142455831e1,
            [
                -4.758647507010e-1,
                -4.656808636987e-1,
                2.383668899061e-1,
                -4.227307529515e-1,
                -8.349823099546e-2,
                3.109699239109e-1,
                -3.624031666430e-1,
                -3.854431394945e-2,
            ],
        ),
        (
            "gabber",
            "punch kick",
            0xf26bea8b044a1cd5,
            6.966466372375e1,
            [
                1.787462235128e-2,
                3.957113216835e-1,
                2.757047351855e-1,
                2.168839492448e-1,
                -2.508066856128e-1,
                -1.580085094991e-1,
                1.697274066670e-1,
                -1.633510665851e-2,
            ],
        ),
        (
            "gabber",
            "distorted punch kick",
            0xa1e57eb50c45a367,
            8.833376976283e1,
            [
                7.174023844300e-2,
                1.396929890151e-1,
                -6.045688137686e-3,
                1.909933748060e-2,
                2.174576305490e-1,
                -5.341200402374e-2,
                -3.174413777031e-1,
                2.160086726244e-1,
            ],
        ),
        (
            "gabber",
            "speedcore kick",
            0x47f4906076240eed,
            8.788102555028e1,
            [
                1.641120020672e-1,
                -2.832811660394e-1,
                9.404145376191e-2,
                4.754125571489e-2,
                -5.779782254226e-1,
                2.350057425306e-1,
                -3.563030606986e-1,
                -3.666273993215e-1,
            ],
        ),
        (
            "gabber",
            "terror kick",
            0xf4168ea28209ad2d,
            8.521357491671e1,
            [
                2.006209018788e-1,
                -3.649950879944e-2,
                4.815690827862e-3,
                -5.711021315709e-1,
                -1.949538060703e-1,
                -1.570732056681e-1,
                2.844783872207e-1,
                3.227457829554e-2,
            ],
        ),
        (
            "modelkit",
            "drum kit",
            0xc4201aba8ca502c3,
            1.334447448020e2,
            [
                1.430058274770e-1,
                1.188396053643e-1,
                2.414036507415e-1,
                -1.126604346200e-1,
                4.498490183458e-1,
                8.656965600484e-2,
                -2.189224676733e-1,
                2.523460996095e-1,
            ],
        ),
        (
            "modelkit",
            "deep kit",
            0xcf0bcdfd05ca7a64,
            1.659468617429e2,
            [
                3.716023705482e-1,
                -9.442687503534e-3,
                -1.820862242259e-1,
                -5.705920846011e-1,
                -1.264900003891e-1,
                4.472280355720e-2,
                -5.544338056527e-2,
                -4.895211510103e-3,
            ],
        ),
        (
            "modelkit",
            "snap kit",
            0xa6741a8d0e505748,
            1.144792037982e2,
            [
                7.662476175530e-2,
                9.593023271313e-3,
                1.220307241280e-1,
                -9.092723485027e-2,
                -6.866682932083e-3,
                -3.081023652919e-1,
                -3.624053114004e-1,
                3.425536526264e-2,
            ],
        ),
        (
            "modelkit",
            "break kit",
            0xf7106f837f2d6dc8,
            1.131631327337e2,
            [
                -3.501986460454e-2,
                3.748420940137e-1,
                5.420187330189e-2,
                -4.861565758432e-2,
                -1.241760954654e-1,
                1.581525585271e-1,
                -6.519195637945e-2,
                7.975481028289e-3,
            ],
        ),
    ];

    let mut actual: Vec<(&str, &str, Vec<f32>)> = Vec::new();
    let kit_hits: Vec<Stroke> = Drum::ALL.iter().map(|&d| Stroke::of(d)).collect();
    for preset in KIT_PRESETS.iter().copied().chain([LOW_CLAP, DULL_HAT]) {
        actual.push(("kit", preset.name, render_all(Kit::new(preset), &kit_hits)));
    }
    for preset in MACHINE_PRESETS.iter().copied() {
        let hits: Vec<Word> = preset.words.iter().filter_map(|w| Word::named(w)).collect();
        actual.push((
            "machine",
            preset.name,
            render_all(Machine::new(preset), &hits),
        ));
    }
    let gab_hits = [Boom { pitch: 36.0 }, Boom { pitch: 43.0 }];
    for preset in GABBER_PRESETS.iter().copied() {
        actual.push((
            "gabber",
            preset.name,
            render_all(Gabber::new(preset), &gab_hits),
        ));
    }
    for name in ["drum kit", "deep kit", "snap kit", "break kit"] {
        let mk = ModelKit::named(name).expect("model kit");
        let hits: Vec<_> = mk
            .pieces()
            .into_iter()
            .filter_map(|p| mk.piece(p))
            .collect();
        actual.push(("modelkit", name, render_all(mk, &hits)));
    }

    assert_eq!(actual.len(), R4.len(), "row count changed vs release-4");
    let mut drifted = Vec::new();
    for ((kind, name, audio), &(ek, en, eh, enorm, eproj)) in actual.iter().zip(R4.iter()) {
        assert_eq!((*kind, *name), (ek, en), "row order mismatch");
        let (h, norm, proj) = fp(audio);
        if h == eh {
            continue;
        }
        let db = err_db(audio.len(), enorm, &proj, &eproj);
        let gain_db = 20.0 * (norm / enorm.max(1e-30)).max(1e-12).log10();
        if db > -120.0 {
            drifted.push(format!(
                "{kind}/{name}: drifted {db:+.1} dB (level {gain_db:+.2} dB, hash {h:#018x} vs {eh:#018x})"
            ));
        }
    }
    assert!(
        drifted.is_empty(),
        "plain drum rows drifted from release-4 (13ce40c7):\n{}",
        drifted.join("\n")
    );

    // Plant: the exact `1 / tanh(1)` gain error from `Metal::hit_tuned` (+2.37 dB)
    // applied to a plain kit fails well above -120 dB.
    let (_, _, ref kit_audio) = actual[0];
    let planted: Vec<f32> = kit_audio.iter().map(|&s| s / 1.0_f32.tanh()).collect();
    let (_, _, p_proj) = fp(&planted);
    let p_db = err_db(kit_audio.len(), R4[0].3, &p_proj, &R4[0].4);
    assert!(
        p_db > -120.0,
        "plant (`1 / tanh(1)`) was not caught: {p_db:+.1} dB"
    );
}

/// Acoustic kits' hand claps and timpani respond to articulation and feel
/// (`clap-tune`, `wires`, `ring`, `damp`, `age`, `hammer`, `attack`, `strike`),
/// stay finite and bounded, and differ across each acoustic kit's `SOUNDS` kinds.
#[test]
fn acoustic_hand_claps_and_timpani_respond_and_vary_across_kinds() {
    use crate::instruments::node::kit::{Drum, GARAGE, Kit, METAL, STAGE, STUDIO, Stroke, TIGHT};
    use crate::instruments::node::sounds::{Draw, of};

    let render_piece = |preset, drum: Drum, set: &[(&str, f32)]| -> Vec<f32> {
        let song = solo(Kit::new(preset), |s, k| {
            let mut n = note(1, 0, 2_400, Stroke::of(drum));
            for &(word, x) in set {
                let idx = Kit::PORTS
                    .iter()
                    .position(|p| p.word == word)
                    .unwrap_or_else(|| panic!("no kit port `{word}`"));
                let port = idx as u16;
                if Kit::PORTS[idx].scope == Scope::Note {
                    n = curve_any(n, port, &[(Beat::ZERO, x)]);
                } else {
                    bind_any(s, k, port, &[(Beat::ZERO, x)]);
                }
            }
            s.note(k, n);
        });
        let audio = play(&song, 2 * SECOND);
        assert!(
            audio.iter().all(|v| v.is_finite()),
            "{}/{drum:?} produced non-finite sample",
            preset.name
        );
        audio
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| 0.5 * (f[0] + f[1]))
            .collect()
    };

    let third = |k: i32| 40.0 * 2f32.powf(k as f32 / 3.0);
    let bands: Vec<(f32, f32)> = (0..26).map(|k| (third(k), third(k + 1))).collect();
    let colour = |mono: &[f32]| -> Vec<f32> {
        let p = dsp::measure::band_power(mono, RATE as f32, 4_096, 1_024, &bands);
        let tot = p.iter().sum::<f32>().max(1e-24);
        p.iter().map(|v| 10.0 * (v / tot + 1e-9).log10()).collect()
    };
    let apart = |a: &[f32], b: &[f32]| -> f32 {
        let heard = |x: &f32| x.max(-50.0);
        let (sum, n) = a
            .iter()
            .zip(b)
            .filter(|(x, y)| x.max(**y) > -45.0)
            .map(|(x, y)| (heard(x) - heard(y)).powi(2))
            .fold((0.0, 0.0), |acc, d| (acc.0 + d, acc.1 + 1.0));
        (sum / f32::max(n, 1.0)).sqrt()
    };
    let diff_ratio = |a: &[f32], b: &[f32]| -> f32 {
        let d2: f64 = a
            .iter()
            .zip(b)
            .map(|(&x, &y)| f64::from(x - y).powi(2))
            .sum();
        let e2: f64 = a
            .iter()
            .zip(b)
            .map(|(&x, &y)| 0.5 * (f64::from(x).powi(2) + f64::from(y).powi(2)))
            .sum();
        (d2 / e2.max(1e-24)).sqrt() as f32
    };

    // 1. Every control audibly moves both HandKind::Clap and HandKind::Timpani.
    let controls: &[(&str, f32, f32)] = &[
        ("clap-tune", -6.0, 6.0),
        ("wires", 0.25, 1.85),
        ("ring", 0.35, 2.0),
        ("damp", 0.0, 0.90),
        ("age", -0.90, 0.90),
        ("hammer", 0.35, 2.0),
        ("attack", -0.90, 0.90),
        ("strike", -0.90, 0.90),
    ];
    let mut faults = Vec::new();
    for drum in [Drum::Clap, Drum::Timpani] {
        for &(word, lo, hi) in controls {
            let a = render_piece(STAGE, drum, &[(word, lo)]);
            let b = render_piece(STAGE, drum, &[(word, hi)]);
            let ratio = diff_ratio(&a, &b);
            let erb = apart(&colour(&a), &colour(&b));
            if ratio < 0.05 {
                faults.push(format!(
                    "{drum:?} control `{word}` ({lo} vs {hi}) barely moved: diff_ratio={ratio:.4} erb={erb:.2}dB"
                ));
            }
        }
    }

    // 2. Across all five acoustic kits, the six SOUNDS kinds differ on Clap and Timpani.
    for preset in [STAGE, TIGHT, METAL, GARAGE, STUDIO] {
        let kinds = of(&preset.name.replace(' ', "-"))
            .iter()
            .find_map(|d| match d {
                Draw::Of(k) => Some(*k),
                _ => None,
            })
            .unwrap_or_else(|| panic!("no Draw::Of kinds for {}", preset.name));
        for (drum, min_mean, min_pair) in
            [(Drum::Clap, 3.0_f32, 0.5_f32), (Drum::Timpani, 2.0, 0.3)]
        {
            let cols: Vec<(&str, Vec<f32>)> = kinds
                .iter()
                .map(|(kname, line)| {
                    let mid: Vec<(&str, f32)> = line
                        .iter()
                        .map(|&(w, lo, hi)| (w, 0.5 * (lo + hi)))
                        .collect();
                    let audio = render_piece(preset, drum, &mid);
                    (*kname, colour(&audio))
                })
                .collect();
            let mut sum = 0.0_f32;
            let mut pairs = 0usize;
            let mut worst = 999.0_f32;
            let mut worst_pair = ("", "");
            for i in 0..cols.len() {
                for j in (i + 1)..cols.len() {
                    let d = apart(&cols[i].1, &cols[j].1);
                    sum += d;
                    pairs += 1;
                    if d < worst {
                        worst = d;
                        worst_pair = (cols[i].0, cols[j].0);
                    }
                }
            }
            let mean = sum / pairs.max(1) as f32;
            if mean < min_mean || worst < min_pair {
                faults.push(format!(
                    "{}/{drum:?} kinds too close: mean={mean:.2}dB (min {min_mean:.1}), worst={worst:.2}dB ({} vs {})",
                    preset.name, worst_pair.0, worst_pair.1
                ));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}
