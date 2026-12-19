//! The kit as one instrument: what its words promise of wires, heads,
//! shared modes and cymbals still moving, measured on strokes built here.

use super::*;
use crate::kitbody::{Answer, Couplings, Head, KitBody, Motion, PIECES, Piece, Tuning};
use crate::kitbody::{WIRES, WIRES_REST};
use crate::measure::band_power;
use std::f32::consts::TAU as TURN;

/// A burst standing for a drum: a tone at `hz` that starts at `level`
/// and falls to 1/e in `ring` seconds.
fn burst(rate: f32, hz: f32, ring: f32, level: f32, seconds: f32) -> Vec<f32> {
    (0..(seconds * rate) as usize)
        .map(|i| {
            let t = i as f32 / rate;
            level * (-t / ring).exp() * (TURN * hz * t).sin()
        })
        .collect()
}

/// A burst standing for a kick: a tone whose pitch falls from 300 Hz to
/// 50 in its first hundredths of a second, as a beaten head's does.
fn thump(rate: f32, level: f32, seconds: f32) -> Vec<f32> {
    let mut turns = 0.0f32;
    (0..(seconds * rate) as usize)
        .map(|i| {
            let t = i as f32 / rate;
            turns = (turns + 50.0 * (1.0 + 5.0 * (-t / 0.025).exp()) / rate).fract();
            level * (-t / 0.1).exp() * (TURN * turns).sin()
        })
        .collect()
}

/// A burst standing for a cymbal: noise that falls to 1/e in `ring`
/// seconds.
fn wash(rate: f32, ring: f32, level: f32, seconds: f32) -> Vec<f32> {
    let mut noise = White::new(9);
    (0..(seconds * rate) as usize)
        .map(|i| level * (-(i as f32 / rate) / ring).exp() * noise.sample())
        .collect()
}

/// `sound` on `piece` alone, then `tail` seconds of nothing: what the
/// kit gives on every piece, a sample each.
fn play(
    body: &mut KitBody,
    rate: f32,
    piece: Piece,
    sound: &[f32],
    tail: f32,
) -> Vec<[f32; PIECES]> {
    let silence = std::iter::repeat_n(0.0, (tail * rate) as usize);
    sound
        .iter()
        .copied()
        .chain(silence)
        .map(|x| {
            let mut heard = [0.0; PIECES];
            heard[piece as usize] = x;
            body.run(heard)
        })
        .collect()
}

/// What was heard on `piece`.
fn on(out: &[[f32; PIECES]], piece: Piece) -> Vec<f32> {
    out.iter().map(|o| o[piece as usize]).collect()
}

/// The power of `x` in the wires' band, 2 to 8 kHz.
fn wires_band(x: &[f32], rate: f32) -> f32 {
    band_power(x, rate, 2048, 1024, &[(2000.0, 8000.0)])[0]
}

/// A kit with only its wires heard (no ring of heads, no shared modes).
fn wires_only(rate: f32) -> KitBody {
    let mut body = KitBody::new(rate, Tuning::STAGE, 3);
    body.set(Couplings {
        sympathy: 0.0,
        common: 0.0,
        ..Couplings::KIT
    });
    body
}

/// The power of the buzz a kick burst of `level` makes on the snare, in
/// the wires' band.
fn buzz(rate: f32, level: f32) -> f32 {
    let mut body = KitBody::new(rate, Tuning::STAGE, 3);
    let out = play(&mut body, rate, Piece::Kick, &thump(rate, level, 0.4), 0.1);
    wires_band(&on(&out, Piece::Snare), rate)
}

/// Silence in is silence out, exactly, and leaves it at rest; the same
/// strokes on the same seed are the same sound, sample for sample, on a
/// kit just made and on one stopped ([`KitBody::still`]); another seed's
/// wires rattle otherwise.
#[test]
fn silence_is_silence_and_the_same_strokes_are_the_same_sound() {
    for rate in RATES {
        let mut body = KitBody::new(rate, Tuning::STAGE, 3);
        for _ in 0..2000 {
            assert_eq!(body.run([0.0; PIECES]), [0.0; PIECES]);
            assert_eq!(body.run_stereo([(0.0, 0.0); PIECES]), [(0.0, 0.0); PIECES]);
        }
        assert!(body.quiet());

        let kick = thump(rate, 1.0, 0.3);
        let tom = burst(rate, 165.0, 0.2, 0.8, 0.3);
        let strokes = |seed: u32, again: bool| {
            let mut body = KitBody::new(rate, Tuning::STAGE, seed);
            if again {
                play(&mut body, rate, Piece::Kick, &kick, 0.0);
                body.still();
            }
            let mut out = play(&mut body, rate, Piece::Kick, &kick, 0.0);
            out.extend(play(&mut body, rate, Piece::Toms, &tom, 0.1));
            out
        };
        let first = strokes(3, false);
        assert!(first == strokes(3, false), "{rate}: not the same twice");
        assert!(first == strokes(3, true), "{rate}: not the same once stopped");
        assert!(first != strokes(4, false), "{rate}: every seed the same wires");
    }
}

/// Nothing allocates while it runs, at any rate.
#[test]
fn nothing_allocates_while_the_kit_rings() {
    for rate in RATES {
        let kick = thump(rate, 1.0, 0.1);
        let mut body = KitBody::new(rate, Tuning::STAGE, 3);
        let mut sum = 0.0;
        let mut played = || {
            let before = assert_no_alloc::violation_count();
            assert_no_alloc::assert_no_alloc(|| {
                body.set(Couplings::KIT);
                body.tune(Tuning::STAGE);
                body.snares(true);
                for (i, x) in kick.iter().enumerate() {
                    let heard = [*x, 0.3 * x, 0.1, -x, 0.2 * x, 0.0];
                    sum += body.run(heard)[1];
                    sum += body.run_stereo(heard.map(|v| (v, -v)))[3].0;
                    sum += body.moving(Piece::Hats) + body.answer(Piece::Cymbals).wash;
                    sum += body.rings()[0] + body.added()[0] + body.flying() as f32;
                    if i == 2000 {
                        body.snares(false);
                    }
                }
            });
            assert_no_alloc::violation_count() - before
        };
        // (From its first sample: nothing waits to be made on first use.)
        assert_eq!(played(), 0, "{rate}: it allocated");
        assert!(sum.is_finite());
    }
}

/// Whatever it is handed (no number, infinities, numbers far too large,
/// as sound, as couplings, as tunings, as a rate), what it gives is a
/// number; and handed silence after, it comes to rest.
#[test]
fn wild_input_gives_numbers() {
    let mut rand = Rand::new(11);
    for rate in RATES.into_iter().chain([f32::NAN, 0.0, 1e30, 3.0]) {
        let mut body = KitBody::new(rate, Tuning::STAGE, 3);
        for i in 0..20_000u32 {
            if i.is_multiple_of(500) {
                body.set(Couplings {
                    wires: rand.wild(0.0, 1.0),
                    rest: rand.wild(0.0, 0.1),
                    full: rand.wild(0.0, 1.0),
                    sympathy: rand.wild(0.0, 1.0),
                    common: rand.wild(0.0, 1.0),
                });
                body.tune(Tuning {
                    kick: rand.wild(30.0, 80.0),
                    snare: rand.wild(100.0, 300.0),
                    toms: [
                        rand.wild(60.0, 300.0),
                        rand.wild(60.0, 300.0),
                        rand.wild(60.0, 300.0),
                    ],
                });
                body.snares(i.is_multiple_of(1000));
            }
            let heard: [f32; PIECES] = std::array::from_fn(|_| rand.wild(-1.0, 1.0));
            assert_finite(&body.run(heard));
            let out = body.run_stereo(heard.map(|x| (x, rand.wild(-1.0, 1.0))));
            for (l, r) in out {
                assert_finite(&[l, r]);
            }
            for piece in Piece::ALL {
                let Answer { attack, wash } = body.answer(piece);
                assert_finite(&[body.moving(piece), attack, wash]);
            }
            assert_finite(&body.rings());
            assert_finite(&body.added());
        }
        // (At a rate that carries sound: at three samples a second a
        // head tuned as low as that rate goes rings for minutes.)
        if !RATES.contains(&rate) {
            continue;
        }
        body.set(Couplings::KIT);
        body.tune(Tuning::STAGE);
        for _ in 0..(12.0 * rate) as usize {
            assert_finite(&body.run([0.0; PIECES]));
        }
        assert!(body.quiet(), "{rate}: never at rest after wild input");
    }
}

/// With every coupling at nothing, what comes out is what went in, sample
/// for sample: on its own the block is no sound at all.
#[test]
fn a_kit_that_shares_nothing_is_its_pieces() {
    for rate in RATES {
        let mut rand = Rand::new(5);
        let mut body = KitBody::new(rate, Tuning::STAGE, 3);
        body.set(Couplings::NONE);
        for _ in 0..20_000 {
            let heard: [f32; PIECES] = std::array::from_fn(|_| rand.in_(-1.0, 1.0));
            assert_eq!(body.run(heard), heard);
            let pairs = heard.map(|x| (x, rand.in_(-1.0, 1.0)));
            assert_eq!(body.run_stereo(pairs), pairs);
            assert_eq!(body.added(), [0.0; PIECES]);
        }
    }
}

/// A kick makes the wires buzz: with the lever up, what is on the snare
/// in the wires' band is 30 dB and more over what is there with it down,
/// though nobody struck the snare; and the kick itself, the hats and the
/// cymbals come out as they went in.
#[test]
fn a_kick_makes_the_wires_buzz() {
    for rate in RATES {
        let kick = thump(rate, 1.0, 0.4);
        let snare = |lever: bool| {
            let mut body = KitBody::new(rate, Tuning::STAGE, 3);
            body.snares(lever);
            let out = play(&mut body, rate, Piece::Kick, &kick, 0.1);
            assert_eq!(on(&out, Piece::Hats), vec![0.0; out.len()]);
            assert_eq!(on(&out, Piece::Cymbals), vec![0.0; out.len()]);
            wires_band(&on(&out, Piece::Snare), rate)
        };
        let (up, down) = (snare(true), snare(false));
        assert!(
            up > 1e-9 && up > 1000.0 * down,
            "{rate}: lever up {up}, down {down}"
        );
    }
}

/// The buzz is the size it is on a kit: under a full stroke of the
/// crate's own kick, 20 to 30 dB under a full stroke of its own snare of
/// the same peak, in the wires' band.
#[test]
fn a_kicks_buzz_is_twenty_to_thirty_decibels_under_a_snare_stroke() {
    for rate in RATES {
        let n = (0.5 * rate) as usize;
        let mut kick = crate::Kick::new(rate, 6);
        kick.hit(1.0);
        let kick = take(n, || kick.run());
        let mut snare = crate::Drum::new(rate, 7, crate::DrumTone::SNARE);
        snare.hit(1.0);
        let snare = take(n, || snare.run());
        let mut body = KitBody::new(rate, Tuning::STAGE, 3);
        let out = play(&mut body, rate, Piece::Kick, &kick, 0.0);
        let same_peak = (peak(&kick) / peak(&snare)).powi(2);
        let stroke = wires_band(&snare, rate) * same_peak;
        let under = 10.0 * (wires_band(&on(&out, Piece::Snare), rate) / stroke).log10();
        assert!(
            (-30.0..=-20.0).contains(&under),
            "{rate}: the buzz is {under} dB against the snare's stroke"
        );
    }
}

/// The buzz follows the motion: a kick twice as hard makes more of it
/// (and twice as hard again, more again).
#[test]
fn the_buzz_follows_the_motion() {
    for rate in RATES {
        let (soft, middle, hard) = (buzz(rate, 0.25), buzz(rate, 0.5), buzz(rate, 1.0));
        assert!(
            soft > 0.0 && middle > 1.5 * soft && hard > 1.5 * middle,
            "{rate}: {soft} {middle} {hard}"
        );
    }
}

/// The power of the buzz a kick burst of `level` makes on the snare, in
/// the wires' band, on a kit whose full stroke is stated as `full`.
fn buzz_of(rate: f32, level: f32, full: f32) -> f32 {
    let mut body = KitBody::new(rate, Tuning::STAGE, 3);
    body.set(Couplings {
        full,
        ..Couplings::KIT
    });
    let out = play(&mut body, rate, Piece::Kick, &thump(rate, level, 0.4), 0.1);
    wires_band(&on(&out, Piece::Snare), rate)
}

/// Nothing in the block has a level but the stated one: the same stroke
/// four times quieter on a kit whose full stroke is stated four times
/// quieter makes the same buzz four times quieter (within half a decibel:
/// a kit trimmed 12 dB down and said to be still buzzes), and at any
/// other size, down to a twentieth, within 3 dB.
#[test]
fn a_kit_stated_quieter_buzzes_as_much_against_itself() {
    for rate in RATES {
        let full = buzz(rate, 1.0);
        for (by, within) in [(0.25f32, 0.5f32), (0.3, 3.0), (0.05, 3.0)] {
            let moved = 10.0 * (buzz_of(rate, by, by) / (by * by * full)).log10();
            assert!(
                moved.abs() <= within,
                "{rate}: {by} of the kit buzzes {moved} dB otherwise against itself"
            );
        }
    }
}

/// The wires have a tension of their own: a passage played softly buzzes
/// less against itself than a loud one, not the same. From half a full
/// stroke up a stroke buzzes alike against itself (within 3 dB); a
/// stroke a tenth of a full one, 3 dB and more under that; and softer
/// still, less again.
#[test]
fn a_soft_passage_buzzes_less_than_a_loud_one() {
    for rate in RATES {
        // The buzz against the stroke that made it, in decibels.
        let against = |level: f32| 10.0 * (buzz(rate, level) / (level * level)).log10();
        let (full, half, tenth, less) = (against(1.0), against(0.5), against(0.1), against(0.04));
        assert!((half - full).abs() <= 3.0, "{rate}: {half} at half, {full}");
        assert!(tenth <= full - 3.0, "{rate}: {tenth} at a tenth, {full}");
        assert!(less < tenth, "{rate}: {less} softer than {tenth}");
    }
}

/// A ghost alone stays soft: a kick a tenth of a full stroke, ten seconds
/// of silence after one (the kit at rest, its measure forgotten), buzzes
/// more than 20 dB under the full stroke's buzz (20 would be a tenth as
/// far: the wires' tension takes more).
#[test]
fn a_lone_ghost_after_silence_stays_soft() {
    for rate in RATES {
        let mut body = wires_only(rate);
        let loud = play(&mut body, rate, Piece::Kick, &thump(rate, 1.0, 0.4), 10.0);
        assert!(body.quiet(), "{rate}: not at rest after ten seconds");
        let ghost = play(&mut body, rate, Piece::Kick, &thump(rate, 0.1, 0.4), 0.0);
        let (loud, ghost) = (
            wires_band(&on(&loud, Piece::Snare)[..(0.4 * rate) as usize], rate),
            wires_band(&on(&ghost, Piece::Snare), rate),
        );
        assert!(
            ghost < 0.01 * loud,
            "{rate}: a lone ghost buzzes {ghost} against {loud}"
        );
    }
}

/// A cymbal is no measure of how hard the drums are played: a crash
/// louder than the kick, struck before it and still ringing under it,
/// changes the kick's buzz by no more than a decibel, and the kit's
/// measure not at all.
#[test]
fn a_crash_before_a_kick_leaves_its_buzz_alone() {
    for rate in RATES {
        let kick = thump(rate, 0.7, 0.4);
        let crash = wash(rate, 0.5, 1.2, 0.9);
        let (before, under) = crash.split_at((0.5 * rate) as usize);
        let after = |crashed: bool| {
            let mut body = wires_only(rate);
            for x in before {
                let x = if crashed { *x } else { 0.0 };
                body.run([0.0, 0.0, 0.0, 0.0, x, 0.0]);
            }
            let measure = body.measure();
            let out: Vec<f32> = kick
                .iter()
                .zip(under)
                .map(|(k, c)| {
                    let c = if crashed { *c } else { 0.0 };
                    body.run([*k, 0.0, 0.0, 0.0, c, 0.0])[Piece::Snare as usize]
                })
                .collect();
            (wires_band(&out, rate), measure)
        };
        let ((alone, at_rest), (crashed, rung)) = (after(false), after(true));
        assert_eq!(rung, at_rest, "{rate}: a crash moved the kit's measure");
        let moved = 10.0 * (crashed / alone).log10();
        assert!(
            alone > 0.0 && moved.abs() <= 1.0,
            "{rate}: a crash moved the kick's buzz {moved} dB"
        );
    }
}

/// A ghost note buzzes less, not never: a kick a tenth as loud as the
/// one before it in the bar still throws the wires, and less than a tenth
/// as far: its buzz is 20 to 40 dB under the loud one's, at every rate
/// (near their rest the wires are a few short hops, and no one number).
#[test]
fn a_ghost_note_buzzes_a_little() {
    for rate in RATES {
        let mut body = wires_only(rate);
        let loud = play(&mut body, rate, Piece::Kick, &thump(rate, 1.0, 0.4), 0.0);
        let ghost = play(&mut body, rate, Piece::Kick, &thump(rate, 0.1, 0.4), 0.0);
        let (loud, ghost) = (
            wires_band(&on(&loud, Piece::Snare), rate),
            wires_band(&on(&ghost, Piece::Snare), rate),
        );
        assert!(
            ghost > 1e-4 * loud && ghost < 0.01 * loud,
            "{rate}: a ghost buzzes {ghost} after {loud}"
        );
    }
}

/// The wires' rest is an edge: a head that pulls away by nine tenths of
/// it at the most throws nothing, so nothing at all is heard of them and
/// no strand ever leaves; one that pulls away by a fifth more than it
/// does. (The rest is a share of the kit's measure: here the tone's own
/// start.)
#[test]
fn the_wires_rest_is_an_edge() {
    for rate in RATES {
        let tone = burst(rate, Tuning::STAGE.snare, 0.2, 0.5, 0.5);
        // The most the head pulls away, against the level remembered.
        let mut body = wires_only(rate);
        body.snares(false);
        let mut most = 0.0f32;
        for x in &tone {
            body.run([*x, 0.0, 0.0, 0.0, 0.0, 0.0]);
            most = most.max(-body.rings()[Head::Bottom as usize] / body.measure());
        }
        assert!(most > 0.1 && most < 2.0, "{rate}: the head pulls {most}");
        // What is heard of the wires, and how many strands ever flew, with
        // their rest that many times what the head reaches.
        let heard = |share: f32| {
            let mut body = wires_only(rate);
            body.set(Couplings {
                rest: most / share,
                ..body.couplings()
            });
            let mut flew = 0;
            let out: Vec<f32> = tone
                .iter()
                .map(|x| {
                    let out = body.run([*x, 0.0, 0.0, 0.0, 0.0, 0.0]);
                    flew += body.flying();
                    out[Piece::Snare as usize]
                })
                .collect();
            (peak(&out), flew)
        };
        assert_eq!(heard(0.9), (0.0, 0), "{rate}: a buzz under the rest");
        let (over, flew) = heard(1.2);
        assert!(over > 0.0 && flew > 0, "{rate}: no buzz over the rest");
    }
}

/// A cymbal does not set the wires off: the crate's own hat, struck full
/// and alone, throws no strand, and nothing is heard of the wires.
#[test]
fn a_hat_alone_throws_no_wires() {
    for rate in RATES {
        let mut hat = crate::Cymbal::hat(rate, 8);
        hat.hit(1.0);
        let hat = take((0.5 * rate) as usize, || hat.run());
        let mut body = wires_only(rate);
        let mut flew = 0;
        for x in &hat {
            let out = body.run([0.0, 0.0, *x, 0.0, 0.0, 0.0]);
            flew += body.flying();
            assert_eq!(out[Piece::Snare as usize], 0.0, "{rate}: a hat buzzed");
        }
        assert_eq!(flew, 0, "{rate}: a hat threw a strand");
    }
}

/// The kit remembers how hard it was played while anything in it moves,
/// and not after: the level rises with a stroke at once, falls slowly,
/// and is nothing once the kit is at rest.
#[test]
fn the_kit_remembers_its_loudest_stroke_while_it_moves() {
    let rate = RATE;
    let mut body = KitBody::new(rate, Tuning::STAGE, 3);
    assert_eq!(body.level(), 0.0);
    let kick = thump(rate, 0.8, 0.3);
    play(&mut body, rate, Piece::Kick, &kick, 0.0);
    let struck = body.level();
    assert!(struck > 0.85 * peak(&kick) && struck <= peak(&kick), "{struck}");
    play(&mut body, rate, Piece::Cymbals, &wash(rate, 0.3, 3.0, 0.5), 0.0);
    let later = body.level();
    assert!(later < struck && later > 0.7 * struck, "{later} after {struck}");
    play(&mut body, rate, Piece::Kick, &[], 12.0);
    assert!(body.quiet());
    assert_eq!(body.level(), 0.0);
}

/// Nobody wrote which drum sets the wires off: a tom tuned near the
/// snare's lower head (the high one) buzzes them more than the floor tom
/// at the same level, as on a kit.
#[test]
fn the_tom_nearest_the_snares_pitch_buzzes_it_most() {
    for rate in RATES {
        let [high, _, floor] = Tuning::STAGE.toms;
        let after = |hz: f32| {
            let mut body = wires_only(rate);
            let tom = burst(rate, hz, 0.25, 0.5, 0.5);
            let out = play(&mut body, rate, Piece::Toms, &tom, 0.1);
            wires_band(&on(&out, Piece::Snare), rate)
        };
        let (near, far) = (after(high), after(floor));
        assert!(near > 0.0 && near > 4.0 * far, "{rate}: {near} {far}");
    }
}

/// A head rings with what is struck beside it by its pitch: of two toms
/// a tritone apart, the one tuned to the stroke rings 10 dB and more
/// over the other, whichever of them that is; and it is heard, faintly,
/// on the toms.
#[test]
fn a_tom_tuned_to_the_stroke_rings_more_than_one_a_tritone_away() {
    for rate in RATES {
        let (low, up) = (150.0, 150.0 * 2f32.sqrt());
        let tuning = Tuning {
            toms: [up, low, 60.0],
            ..Tuning::STAGE
        };
        for (hz, tuned, away) in [
            (low, Head::MidTom, Head::HighTom),
            (up, Head::HighTom, Head::MidTom),
        ] {
            let mut body = KitBody::new(rate, tuning, 3);
            let stroke = burst(rate, hz, 0.15, 0.8, 0.5);
            let mut rings = Vec::new();
            let out: Vec<[f32; PIECES]> = stroke
                .iter()
                .map(|x| {
                    // (From the kick's place: as near the one as the other.)
                    let out = body.run([*x, 0.0, 0.0, 0.0, 0.0, 0.0]);
                    rings.push(body.rings());
                    out
                })
                .collect();
            let ring = |head: Head| {
                let of: Vec<f32> = rings.iter().map(|r| r[head as usize]).collect();
                rms(&of)
            };
            assert!(
                ring(tuned) > 3.16 * ring(away),
                "{rate}, {hz} Hz: {} against {}",
                ring(tuned),
                ring(away)
            );
            // On the toms: its pitch, and under the stroke by 20 dB and more.
            let toms = on(&out, Piece::Toms);
            let found = loudest(&toms, rate, 100.0, 260.0);
            assert_near(found, hz, 1.03);
            assert!(rms(&toms) > 0.0 && rms(&toms) < 0.1 * rms(&stroke));
        }
    }
}

/// Everything shares a little: a stroke on any piece of the riser is
/// heard, far under itself, on the kick's, the snare's and the toms'
/// microphones, with only the shared modes heard.
#[test]
fn every_piece_moves_the_shared_modes_a_little() {
    for rate in RATES {
        for piece in [Piece::Kick, Piece::Snare, Piece::Toms, Piece::Cymbals] {
            let mut body = KitBody::new(rate, Tuning::STAGE, 3);
            body.set(Couplings {
                wires: 0.0,
                sympathy: 0.0,
                ..Couplings::KIT
            });
            let stroke = burst(rate, 140.0, 0.1, 0.8, 0.3);
            let out = play(&mut body, rate, piece, &stroke, 0.1);
            for mic in [Piece::Kick, Piece::Snare, Piece::Toms] {
                let added = if mic == piece {
                    let dry = stroke.iter().copied().chain(std::iter::repeat(0.0));
                    on(&out, mic).iter().zip(dry).map(|(o, d)| o - d).collect()
                } else {
                    on(&out, mic)
                };
                let share = rms(&added) / rms(&stroke);
                assert!(
                    share > 1e-5 && share < 0.03,
                    "{rate}: {piece:?} on {mic:?}: {share}"
                );
            }
        }
    }
}

/// Nothing grows: once the playing stops, each quarter second holds no
/// more than the one before, the whole of it far under the strokes, and
/// in the end the kit is at rest, exactly.
#[test]
fn left_alone_it_only_dies_away_and_comes_to_rest() {
    for rate in RATES {
        let mut body = KitBody::new(rate, Tuning::STAGE, 3);
        play(&mut body, rate, Piece::Kick, &thump(rate, 1.0, 0.3), 0.0);
        play(
            &mut body,
            rate,
            Piece::Snare,
            &burst(rate, 190.0, 0.1, 1.0, 0.2),
            0.0,
        );
        play(
            &mut body,
            rate,
            Piece::Toms,
            &burst(rate, 120.0, 0.3, 1.0, 0.4),
            0.0,
        );
        assert!(!body.quiet());
        let window = (0.25 * rate) as usize;
        let mut before = f32::INFINITY;
        let mut rested = false;
        for k in 0..48 {
            let out = play(&mut body, rate, Piece::Kick, &[], 0.25);
            let all: Vec<f32> = out.iter().flatten().copied().collect();
            assert_eq!(out.len(), window);
            let now = rms(&all);
            assert!(now <= before, "{rate}: window {k} holds {now} after {before}");
            assert!(now < 0.1, "{rate}: window {k} holds {now}");
            before = now;
            if body.quiet() {
                rested = true;
                break;
            }
        }
        assert!(rested, "{rate}: not at rest after 12 s");
        assert_eq!(body.run([0.0; PIECES]), [0.0; PIECES]);
        assert_eq!(body.added(), [0.0; PIECES]);
        assert!(body.quiet());
    }
}

/// The lever down, nothing throws the wires: the same kick leaves the
/// snare's microphone 30 dB quieter in their band than with it up (the
/// test above), and what they were rattling when it went down dies away.
#[test]
fn the_lever_down_stops_the_wires() {
    let rate = RATE;
    let mut body = wires_only(rate);
    let kick = thump(rate, 1.0, 0.4);
    let (start, rest) = kick.split_at((0.03 * rate) as usize);
    let out = play(&mut body, rate, Piece::Kick, start, 0.0);
    assert!(peak(&on(&out, Piece::Snare)) > 0.0);
    body.snares(false);
    assert_eq!(body.flying(), 0);
    let out = play(&mut body, rate, Piece::Kick, rest, 0.0);
    let snare = on(&out, Piece::Snare);
    let late = &snare[(0.1 * rate) as usize..];
    assert_eq!(peak(late), 0.0, "wires heard with the lever down");
}

/// A cymbal's motion is nothing at rest, rises with a stroke and falls
/// after it to nothing again; a stroke answered while it moves has less
/// attack and more wash than one on a plate at rest; the hats and the
/// cymbals are told apart, and a drum is never a cymbal.
#[test]
fn a_cymbals_motion_rises_with_a_stroke_and_falls_after() {
    for rate in RATES {
        let mut body = KitBody::new(rate, Tuning::STAGE, 3);
        let at_rest = Answer {
            attack: 1.0,
            wash: 1.0,
        };
        assert_eq!(body.moving(Piece::Cymbals), 0.0);
        assert_eq!(body.answer(Piece::Cymbals), at_rest);
        let crash = wash(rate, 0.3, 0.6, 1.5);
        let mut read = Vec::new();
        for (i, x) in crash.iter().enumerate() {
            body.run([0.9 * x, 0.0, 0.0, 0.0, *x, 0.0]);
            if i % (0.3 * rate) as usize == (0.05 * rate) as usize {
                read.push((body.moving(Piece::Cymbals), body.answer(Piece::Cymbals)));
            }
        }
        let (first, answer) = read[0];
        assert!(first > 0.5 && first < 1.0, "{rate}: struck, it moves {first}");
        assert!(answer.attack < 0.8 && answer.attack >= 0.5, "{answer:?}");
        assert!(answer.wash > 1.2 && answer.wash <= 1.5, "{answer:?}");
        for pair in read.windows(2) {
            let ((was, softer), (now, harder)) = (pair[0], pair[1]);
            assert!(now < was, "{rate}: it moves {now} after {was}");
            assert!(harder.attack > softer.attack && harder.wash < softer.wash);
        }
        assert_eq!(body.moving(Piece::Hats), 0.0, "{rate}: the hats moved");
        assert_eq!(body.moving(Piece::Kick), 0.0, "{rate}: a drum is a cymbal");
        assert_eq!(body.answer(Piece::Kick), at_rest);
        for _ in 0..(3.0 * rate) as usize {
            body.run([0.0; PIECES]);
        }
        assert_eq!(body.moving(Piece::Cymbals), 0.0, "{rate}: never at rest");
        assert_eq!(body.answer(Piece::Cymbals), at_rest);

        // One plate alone reads the same.
        let mut plate = Motion::new(rate);
        assert!(plate.quiet() && plate.moving() == 0.0);
        plate.hear(0.05);
        assert_near(plate.moving(), 0.5, 1.001);
        plate.hear(f32::NAN);
        assert!(plate.moving() > 0.49 && plate.moving() < 0.5);
        plate.still();
        assert!(plate.quiet());
    }
}

/// A looser snare buzzes at less and a tighter one at more; and the
/// constants are the sizes they say: the wires' own, heard, are the
/// stated factor of what they rattle.
#[test]
fn the_couplings_are_what_they_say() {
    let rate = RATE;
    let kick = thump(rate, 0.5, 0.4);
    let with = |c: Couplings| {
        let mut body = KitBody::new(rate, Tuning::STAGE, 3);
        body.set(c);
        assert_eq!(body.couplings(), c);
        let out = play(&mut body, rate, Piece::Kick, &kick, 0.1);
        rms(&on(&out, Piece::Snare))
    };
    let only = Couplings {
        sympathy: 0.0,
        common: 0.0,
        ..Couplings::KIT
    };
    let own = with(only);
    let twice = with(Couplings {
        wires: 2.0 * WIRES,
        ..only
    });
    assert_near(twice, 2.0 * own, 1.001);
    let tight = with(Couplings { rest: 2.0, ..only });
    assert_eq!(tight, 0.0, "a strand left a head it was held hard to");
    let loose = with(Couplings {
        rest: 0.1 * WIRES_REST,
        ..only
    });
    assert!(loose > 0.0);
}
