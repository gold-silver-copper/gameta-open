//! Review round 1 of slice 1f: a case a lead, each written to fail on the
//! head the reviewers read (`174d75fdb`) and to hold once the lead is
//! fixed, each named for its lead; run as a few laws (at the end), each the
//! cases of one promise.

use super::laws::{SECOND, pitch_between, pitch_of, side};
use super::*;
use crate::instruments::node::Listed;
use crate::song::{Db, Semitones};

/// The rms of frames `from..to` of a stereo render (both sides).
fn level(x: &[f32], from: usize, to: usize) -> f32 {
    rms(x.get(2 * from..2 * to).unwrap_or(&[]))
}

// ---- D1: a voice put to rest keeps its settings ---------------------------

/// Two notes far apart (the first long settled when the second comes) with a
/// node port held at `bind`: from the second note on, the song is the
/// second note alone with the same port, bit for bit, and not the second
/// note with the port left alone.
fn rest_keeps<K: Kind<Hit: Copy> + Clone>(
    what: &str,
    row: K,
    hit: K::Hit,
    bind: impl Fn(&mut SongBuilder, NodeRef<K>),
) {
    let at2 = 3 * SECOND as i64;
    let song = |first: bool, bound: bool| {
        solo(row.clone(), |s, n| {
            if bound {
                bind(s, n);
            }
            if first {
                s.note(n, note(1, 0, 4_800, hit));
            }
            s.note(n, note(2, at2, 9_600, hit));
        })
    };
    let frames = 4 * SECOND;
    let from = 2 * at2 as usize;
    let two = play(&song(true, true), frames);
    let one = play(&song(false, true), frames);
    let plain = play(&song(false, false), frames);
    assert_differ(
        &one[from..],
        &plain[from..],
        &format!("{what}: the port moves the note"),
    );
    assert_same(&two[from..], &one[from..], &format!("{what}: after a rest"));
}

fn d1_a_constant_node_port_survives_a_rest() {
    use crate::instruments::node::{ChipDrums, Machine, Pipes, Tone, Tonewheels, WaveSynth, Word};
    use crate::instruments::node::{band, machine};
    let Some(k) = Word::named("k") else {
        panic!("k")
    };
    rest_keeps(
        "machine kick level",
        Machine::new(machine::MACHINE),
        k,
        |s, n| s.bind(n, Machine::KICK_LEVEL, Curve::constant(-12.0)),
    );
    rest_keeps("chip kick level", ChipDrums::new(), k, |s, n| {
        s.bind(n, ChipDrums::KICK_LEVEL, Curve::constant(-12.0))
    });
    rest_keeps(
        "strings cutoff",
        WaveSynth::new(crate::instruments::rack::patch::STRINGS),
        Tone::at(60.0),
        |s, n| s.bind(n, WaveSynth::CUTOFF, Curve::constant(0.25)),
    );
    rest_keeps(
        "supersaw spread",
        crate::instruments::node::Supersaws::new(band::SUPERSAW_LEAD),
        Tone::at(60.0),
        |s, n| s.bind(n, crate::instruments::node::Supersaws::SPREAD, Curve::constant(4.0)),
    );
    let key = crate::instruments::node::Key {
        pitch: 60.0,
        press: dsp::Press::Note,
    };
    rest_keeps("organ stop", Pipes::new(), key, |s, n| {
        s.bind(n, Pipes::STOP_1, Curve::constant(0.0))
    });
    rest_keeps("hammond 16'", Tonewheels::new(), Tone::at(60.0), |s, n| {
        s.bind(n, Tonewheels::BAR_16, Curve::constant(0.0))
    });
    rest_keeps("leslie", Tonewheels::new(), Tone::at(60.0), |s, n| {
        s.bind(n, Tonewheels::LESLIE, Curve::constant(1.0))
    });
}

// ---- D2: the gate, the gesture's span, its age ----------------------------

/// A note written `span` frames long and let go at `off`: what is heard.
fn spanned<K: Kind<Hit: Copy> + Clone>(row: &K, hit: K::Hit, span: u64, off: u64) -> Vec<f32> {
    Bench::new(row.clone(), 4, vec![hit])
        .at(0, Ev::On(1, 0, 1.0, span))
        .at(off, Ev::Off(1))
        .hear(off as usize + SECOND / 2, false)
        .out
}

/// The written span shapes the gesture: the same note let go at the same
/// frame, written one second or ten seconds long, is not the same.
fn d2_a_written_span_shapes_its_gesture() {
    use crate::instruments::node::{Bow, Choirs, Key, Pipes, Strings, Sung, bowed, sung};
    let off = SECOND as u64;
    let (short, long) = (SECOND as u64, 10 * SECOND as u64);
    let turn = Sung {
        pitch: 57.0,
        sing: dsp::Sing::Turn,
    };
    let choir = Choirs::new(sung::CHOIR);
    assert_differ(
        &spanned(&choir, turn, short, off),
        &spanned(&choir, turn, long, off),
        "a turn",
    );
    let slide = Bow::at(67.0).bowing(dsp::Bowing::Slide(2));
    let violin = Strings::new(bowed::VIOLIN);
    assert_differ(
        &spanned(&violin, slide, short, off),
        &spanned(&violin, slide, long, off),
        "a slide",
    );
    let swell = Key {
        pitch: 60.0,
        press: dsp::Press::Swell,
    };
    let organ = Pipes::new();
    assert_differ(
        &spanned(&organ, swell, short, off),
        &spanned(&organ, swell, long, off),
        "a swell",
    );
}

/// A sustained note entered late (a seek into it) sounds as the held
/// note does, not as an attack: its first 25 ms are as loud as half of
/// what it is 200 ms on.
fn enters_held<F: Listed>(row: F, what: &str) -> Option<String> {
    let pitch = pitch_of(&row, 0.5);
    let Some((_, hit)) = row.hits(pitch).first().copied() else {
        panic!("{what}")
    };
    let late = Bench::new(row, 4, vec![hit])
        .at(0, Ev::Late(1, 0, 1.0, 4 * SECOND as u64, 2 * SECOND as u64))
        .hear(SECOND / 2, false)
        .out;
    let (first, on) = (level(&late, 0, 1_200), level(&late, 9_600, 14_400));
    (first <= 0.5 * on).then(|| format!("{what}: entered late it attacks: {first} then {on}"))
}

/// K1: a sustained note struck afresh rises from silence: its first
/// millisecond peaks under half of where it is 50 ms on (a smoother's
/// attack, not a step to full level).
fn rises_fresh<F: Listed>(row: F, what: &str) -> Option<String> {
    let pitch = pitch_of(&row, 0.5);
    let Some((_, hit)) = row.hits(pitch).first().copied() else {
        panic!("{what}")
    };
    let x = Bench::new(row, 4, vec![hit])
        .at(0, Ev::On(1, 0, 1.0, 4 * SECOND as u64))
        .hear(SECOND / 10, false)
        .out;
    let first = peak(span(&x, 0, SECOND / 1_000));
    let on = peak(span(&x, SECOND / 20, SECOND / 20 + SECOND / 100));
    (first >= 0.5 * on).then(|| format!("{what}: struck afresh it steps: {first} then {on}"))
}

/// D2, K1, K3: a sustained note entered late (a seek) sounds as held, on
/// every shape (the parts shape's held models too); struck afresh it rises.
fn d2_a_late_sustained_note_enters_at_its_age() {
    use crate::instruments::node::{Brass, Choirs, Modelled, Pipes, Strings, WaveSynth, blown, bowed, sung};
    let band = |name: &str| crate::instruments::node::Band::named(name).unwrap_or_else(|| panic!("{name}"));
    let failed: Vec<String> = [
        enters_held(Strings::new(bowed::VIOLIN), "violin"),
        enters_held(Pipes::new(), "organ"),
        enters_held(Choirs::new(sung::CHOIR), "choir"),
        enters_held(WaveSynth::new(crate::instruments::rack::patch::STRINGS), "synth strings"),
        enters_held(Brass::new(blown::HORN), "horn"),
        enters_held(crate::instruments::node::Woodwind::new(blown::CLARINET), "clarinet"),
        enters_held(
            crate::instruments::node::Supersaws::new(crate::instruments::node::band::SUPERSAW_PAD),
            "supersaw pad",
        ),
        enters_held(
            crate::instruments::node::Hands::new(crate::instruments::Played::Accordion),
            "accordion",
        ),
        enters_held(crate::instruments::node::Hands::new(crate::instruments::Played::Erhu), "erhu"),
        enters_held(crate::instruments::node::Tonewheels::new(), "hammond"),
        enters_held(band("808 bass"), "808 bass"),
        enters_held(band("reese bass"), "reese bass"),
        enters_held(band("saw lead"), "saw lead"),
        enters_held(band("square lead"), "square lead"),
        enters_held(Modelled::new(crate::instruments::Model::Pad), "modelled pad"),
        enters_held(Modelled::new(crate::instruments::Model::Reese), "modelled reese"),
        enters_held(Modelled::new(crate::instruments::Model::Lead), "modelled lead"),
        rises_fresh(band("808 bass"), "808 bass"),
        rises_fresh(band("reese bass"), "reese bass"),
        rises_fresh(band("saw lead"), "saw lead"),
        rises_fresh(band("square lead"), "square lead"),
    ]
    .into_iter()
    .flatten()
    .collect();
    assert!(failed.is_empty(), "{failed:#?}");
}

// ---- D3: per-note expression per frame, at Off; held models gated ---------

/// A modelled note's gain moving through it renders the same at every
/// buffer size (and so on every frame, not once a chunk).
fn d3_a_moving_gain_on_a_modelled_note_is_the_same_at_every_buffer_size() {
    use crate::instruments::node::{Modelled, Sounded};
    let song = solo(Modelled::new(crate::instruments::Model::Reese), |s, n| {
        let fade = Curve::<Db>::new([(at(0), 0.0), (at(24_017), -24.0)]);
        let n1 = note(
            1,
            0,
            36_000,
            Sounded {
                pitch: 40.0,
                stroke: 0,
            },
        )
        .curve(Modelled::GAIN, fade);
        s.note(n, n1);
    });
    every_law("reese with a gain ramp", &song, SECOND);
}

/// A held pad's and a roll's pitch follow their `PITCH` after the start.
fn d3_a_bend_moves_a_held_pad_and_a_roll() {
    use crate::instruments::node::{Modelled, Sounded};
    for (model, stroke) in [(crate::instruments::Model::Pad, 0), (crate::instruments::Model::Timpani, 1)] {
        let hear = |bend: bool| {
            let song = solo(Modelled::new(model), |s, n| {
                let mut held = note(
                    1,
                    0,
                    48_000,
                    Sounded {
                        pitch: 45.0,
                        stroke,
                    },
                );
                if bend {
                    let up = Curve::<Semitones>::new([
                        (at(0), 0.0),
                        (at(23_999), 0.0),
                        (at(24_000), 12.0),
                    ]);
                    held = held.curve(Modelled::PITCH, up);
                }
                s.note(n, held);
            });
            play(&song, SECOND)
        };
        let (plain, bent) = (hear(false), hear(true));
        assert_differ(
            &bent[2 * 30_000..2 * 46_000],
            &plain[2 * 30_000..2 * 46_000],
            &format!("{model:?}"),
        );
    }
}

/// A held modelled synth sounds until its `Off`, whatever its written span.
fn d3_a_held_modelled_synth_is_gated_by_its_off() {
    use crate::instruments::node::{Modelled, Sounded};
    for model in [
        crate::instruments::Model::Reese,
        crate::instruments::Model::Pad,
        crate::instruments::Model::Sub,
        crate::instruments::Model::Lead,
    ] {
        let x = spanned(
            &Modelled::new(model),
            Sounded {
                pitch: 45.0,
                stroke: 0,
            },
            12_000,
            36_000,
        );
        let (early, late) = (level(&x, 4_000, 10_000), level(&x, 26_000, 34_000));
        assert!(
            late > 0.3 * early,
            "{model:?}: falls before its Off: {early} then {late}"
        );
    }
}

/// K5: a held model let go early in its attack releases from where it is:
/// a modelled pad let go 50 ms into its 900 ms attack is never louder after
/// its `Off` than in the 10 ms before it.
fn k5_an_early_off_releases_from_where_it_is() {
    use crate::instruments::node::{Modelled, Sounded};
    let off = SECOND / 20;
    let x = spanned(
        &Modelled::new(crate::instruments::Model::Pad),
        Sounded {
            pitch: 50.0,
            stroke: 0,
        },
        4 * SECOND as u64,
        off as u64,
    );
    let window = SECOND / 100;
    let before = level(&x, off - window, off);
    let after = (0..50)
        .map(|k| level(&x, off + k * window, off + (k + 1) * window))
        .fold(0.0, f32::max);
    assert!(
        after <= 1.1 * before,
        "the pad swelled after its Off: {after} against {before}"
    );
}

/// A note's own gain set on the frame of its `Off` is its release's, and
/// its own: beside another note held (60 dB down, below it or above it),
/// the `Off`'s value reaches its own key or voice and no other.
fn d3_the_off_frames_value_is_the_releases() {
    use crate::instruments::node::{Grand, Keyed, Modelled, Sounded};
    fn tails<K: Kind<Hit: Copy> + Clone>(row: K, hits: [K::Hit; 3], gain: u16, what: &str) {
        let off = 24_000u64;
        let [hit, below, above] = hits;
        for other in [None, Some(below), Some(above)] {
            let hear = |quiet: bool| {
                // (The other note struck first: the first key or voice
                // taken is its.)
                let mut b = Bench::new(row.clone(), 4, vec![hit, other.unwrap_or(hit)]);
                if other.is_some() {
                    b = b.at(0, Ev::On(2, 1, 1.0, 96_000));
                    b.notes.push((2, gain, -60.0, 0));
                }
                b = b.at(0, Ev::On(1, 0, 1.0, 96_000)).at(off, Ev::Off(1));
                if quiet {
                    b.notes.push((1, gain, -40.0, off));
                }
                b.hear(SECOND, false).out
            };
            let (loud, quiet) = (hear(false), hear(true));
            let (l, q) = (level(&loud, 24_200, 30_000), level(&quiet, 24_200, 30_000));
            assert!(
                q < 0.1 * l,
                "{what} (beside {other:?}): the Off's gain is not the release's: {q} against {l}"
            );
        }
    }
    let sounded = |pitch| Sounded { pitch, stroke: 0 };
    let pad = Modelled::new(crate::instruments::Model::Pad);
    tails(pad, [sounded(50.0), sounded(43.0), sounded(57.0)], 1, "pad");
    let key = |pitch| Keyed {
        pitch,
        touch: dsp::piano::Touch::Note,
    };
    tails(Grand::new(), [key(60.0), key(48.0), key(72.0)], 0, "grand");
}

// ---- A: ownership and timing -----------------------------------------------

/// A1: a grand strike the piano refuses (velocity 0) changes nothing.
fn a1_a_refused_grand_strike_changes_nothing() {
    use crate::instruments::node::{Grand, Keyed};
    let at = |pitch| Keyed {
        pitch,
        touch: dsp::piano::Touch::Note,
    };
    let hear = |refused: bool| {
        let mut b =
            Bench::new(Grand::new(), 1, vec![at(60.0), at(64.0)]).at(0, Ev::On(1, 0, 1.0, 96_000));
        if refused {
            b = b.at(9_600, Ev::On(2, 1, 0.0, 96_000));
        }
        b.at(24_000, Ev::Off(1)).hear(2 * SECOND, false)
    };
    assert_same(&hear(true).out, &hear(false).out, "a refused strike");
}

/// A2: a legato note whose predecessor was let go on the same frame is a
/// fresh note, not a slide of the released tail.
fn a2_a_legato_note_after_an_off_on_its_frame_starts_fresh() {
    use crate::instruments::node::{Tone, WaveSynth};
    let hear = |legato: bool| {
        let b = if legato {
            Tone::at(64.0).legato()
        } else {
            Tone::at(64.0)
        };
        Bench::new(
            WaveSynth::new(crate::instruments::rack::patch::STRINGS),
            1,
            vec![Tone::at(60.0), b],
        )
        .at(0, Ev::On(1, 0, 1.0, 96_000))
        .at(9_600, Ev::Off(1))
        .at(9_600, Ev::On(2, 1, 1.0, 96_000))
        .hear(SECOND, false)
    };
    assert_same(
        &hear(true).out,
        &hear(false).out,
        "legato with no held note",
    );
}

/// A3: a second timpani roll does not stop the first: each strikes until
/// its own `Off`.
fn a3_two_timpani_rolls_each_roll_until_their_own_off() {
    use crate::instruments::node::{Modelled, Sounded};
    let roll = |pitch| Sounded { pitch, stroke: 1 };
    let hear = |second: bool| {
        let mut b = Bench::new(
            Modelled::new(crate::instruments::Model::Timpani),
            4,
            vec![roll(45.0), roll(52.0)],
        )
        .at(0, Ev::On(1, 0, 1.0, 48_000))
        .at(48_000, Ev::Off(1));
        if second {
            b = b
                .at(12_000, Ev::On(2, 1, 1.0, 60_000))
                .at(60_000, Ev::Off(2));
        }
        b.hear(SECOND, false)
    };
    let (alone, both) = (hear(false), hear(true));
    let low = |x: &[f32]| {
        let s = side(x, 40_000, 47_000);
        dsp::measure::band_power(&s, RATE as f32, 4096, 512, &[(100.0, 120.0)])
            .first()
            .copied()
            .unwrap_or(0.0)
    };
    let (a, b) = (low(&alone.out), low(&both.out));
    assert!(b > 0.5 * a, "the first roll stopped: {b} against {a}");
}

/// A4, K4: a roll is its strokes, each ringing out: in a pool of one
/// note as in a pool of four, no steal, and the same as its strokes struck
/// each on a voice of its own and added up (none cut off by a later one).
fn a4_a_roll_is_its_strokes_each_ringing_out() {
    use crate::instruments::modelled::{Hit, Part, Strike};
    use crate::instruments::node::{Modelled, Sounded};
    let row = Modelled::new(crate::instruments::Model::Timpani);
    let frames = SECOND / 2;
    let hear = |pool| {
        Bench::new(
            row,
            pool,
            vec![Sounded {
                pitch: 45.0,
                stroke: 1,
            }],
        )
        .at(0, Ev::On(1, 0, 1.0, 36_000))
        .at(36_000, Ev::Off(1))
        .hear(frames, false)
    };
    let (one, four) = (hear(1), hear(4));
    assert_eq!((one.steals, four.steals), (0, 0), "a roll steals");
    // (Rolled on for three seconds: no stroke's voice comes round while
    // it still sounds.)
    let long = Bench::new(
        row,
        1,
        vec![Sounded {
            pitch: 45.0,
            stroke: 1,
        }],
    )
    .at(0, Ev::On(1, 0, 1.0, 144_000))
    .at(144_000, Ev::Off(1))
    .hear(4 * SECOND, false);
    assert_eq!(long.steals, 0, "a long roll comes round on its own strokes");
    assert_same(&one.out, &four.out, "a roll in a pool of one");
    // (Its strokes, 60 ms apart, softer every other, each damped, each on a
    // voice of its own in turn, added up.)
    let rate = RATE as f32;
    let (hz, gap) = (dsp::hz(45.0), ((0.060 * rate) as usize).max(1));
    let mut rng = seed::Rng::new(u64::from(row.seed));
    let mut sum = vec![0.0f32; 2 * frames];
    let mut voice = 0u32;
    for m in 0..frames.div_ceil(gap) {
        let alt = if m % 2 == 0 { 1.0 } else { 0.90 };
        let hit = Hit {
            stroke: 0,
            vel: 0.45 * alt,
            hz,
            dur: 0.15,
        };
        let mut parts: Vec<Part> = Vec::new();
        row.model
            .strike(hit, &[hz], &mut rng, &mut |p: Part| parts.push(p));
        for part in parts {
            let seed = row.seed ^ (0x5EED_0000 + voice * 977 + 1);
            let mut v = crate::instruments::synth::Voice::new(rate, seed).plates(row.seed);
            let wait = (part.delay * rate).max(0.0) as u32;
            v.start(part.patch.damped(0.32), wait, part.gain, 0);
            let mut out = vec![0.0f32; 2 * (frames - m * gap)];
            v.render_stereo(&mut out);
            for (k, x) in out.iter().enumerate() {
                if let Some(s) = sum.get_mut(2 * m * gap + k) {
                    *s += x;
                }
            }
            voice += 1;
        }
    }
    let off = rms(&diff(&one.out, &sum));
    assert!(
        off < 1e-3 * rms(&sum),
        "a roll is not its strokes added up: {off} against {}",
        rms(&sum)
    );
}

/// A5: a custom kit placed where its ids would run past the last is
/// refused, and does not panic.
fn a5_a_custom_kit_placed_at_the_last_id_does_not_panic() {
    use crate::instruments::node::custom::{CustomKit, Source};
    use crate::instruments::node::{ChipDrums, Machine, machine};
    let pieces = [
        (
            "kick",
            Source::Machine(Machine::new(machine::MACHINE)),
            "kick",
        ),
        ("hat", Source::Chip(ChipDrums::new()), "hat"),
    ];
    let Ok(kit) = CustomKit::new("two", &pieces) else {
        panic!("kit")
    };
    let placed = std::panic::catch_unwind(|| {
        let mut s = SongBuilder::new(map());
        let refused = kit.place(&mut s, NodeId(u32::MAX)).is_err();
        // (Nothing was added: the song builds, empty.)
        (refused, s.build().is_ok())
    });
    assert_eq!(placed.ok(), Some((true, true)), "placing at the last id");
}

/// A6: a mono lead's legato step keeps its filter where it is; a note
/// struck (not slurred) while another is held does not glide.
fn a6_a_mono_leads_legato_keeps_its_contour_and_a_struck_note_does_not_glide() {
    use crate::instruments::node::{Band, Tone, band};
    let lead = Band::new(band::SAW_LEAD);
    let bright = |x: &[f32], from: usize, to: usize| {
        let s = side(x, from, to);
        dsp::measure::band_power(&s, RATE as f32, 1024, 256, &[(3_000.0, 12_000.0)])
            .first()
            .copied()
            .unwrap_or(0.0)
    };
    let step = 96_000u64;
    let hear = |second: Tone| {
        Bench::new(lead, 1, vec![Tone::at(60.0), second])
            .at(0, Ev::On(1, 0, 1.0, 4 * SECOND as u64))
            .at(step, Ev::On(2, 1, 1.0, SECOND as u64))
            .hear(step as usize + 4_800, false)
    };
    let slurred = hear(Tone::at(62.0).legato()).out;
    let before = bright(&slurred, step as usize - 2_400, step as usize);
    let after = bright(&slurred, step as usize + 240, step as usize + 2_640);
    assert!(
        after < 2.0 * before,
        "the slur opened the filter again: {after} against {before}"
    );
    // (And it glides there: 10 ms on, still well under the new note.)
    let gliding = pitch_between(
        &side(&slurred, step as usize + 48, step as usize + 528),
        200.0,
        400.0,
    );
    let to = dsp::hz(62.0);
    assert!(
        gliding < 0.97 * to,
        "the slur did not glide: {gliding} Hz for {to}"
    );
    let struck = hear(Tone::at(72.0)).out;
    let heard = pitch_between(
        &side(&struck, step as usize + 240, step as usize + 1_200),
        420.0,
        650.0,
    );
    let want = dsp::hz(72.0);
    assert!(
        (heard / want - 1.0).abs() < 0.03,
        "a struck note glides: {heard} Hz for {want}"
    );
}

/// A8: a custom storm-kit piece's trim is a level: +12 dB is louder at full
/// velocity.
fn a8_a_custom_storm_kit_trim_is_a_level() {
    use crate::instruments::node::custom::{CustomKit, Source};
    use crate::instruments::node::{Kit, kit};
    let make = |db: f32| {
        let Ok(mut k) = CustomKit::new(
            "one",
            &[("snare", Source::Kit(Kit::new(kit::STAGE)), "snare")],
        ) else {
            panic!("kit")
        };
        assert!(k.trim("snare", db, 0.0).is_ok());
        let mut s = SongBuilder::new(map());
        let Ok(placed) = k.place(&mut s, NodeId(10)) else {
            panic!("placed")
        };
        assert!(placed.strike(&mut s, 0, (NoteId(1), at(0), at(12_000)), 1.0));
        placed.output(&mut s);
        let song = s.build().unwrap_or_else(|e| panic!("{e:?}"));
        rms(&play(&song, SECOND / 2))
    };
    let (flat, up) = (make(0.0), make(12.0));
    assert!(
        up > 3.0 * flat,
        "+12 dB at full velocity: {up} against {flat}"
    );
}

/// K6: a custom kit plays each source as one kit: two names for one closed
/// hat at different trims, beside its open hat, would split the hat from
/// the open hat it chokes, and are refused in words; at one trim they are
/// one kit.
fn k6_a_custom_kit_keeps_a_kit_whole() {
    use crate::instruments::node::custom::{CustomKit, Source};
    use crate::instruments::node::{Kit, kit};
    let stage = || Source::Kit(Kit::new(kit::STAGE));
    let make = |second: f32| {
        let Ok(mut k) = CustomKit::new(
            "hats",
            &[
                ("tight", stage(), "hat"),
                ("loose", stage(), "hat"),
                ("open", stage(), "open hat"),
            ],
        ) else {
            panic!("kit")
        };
        assert!(k.trim("loose", second, 0.0).is_ok());
        let mut s = SongBuilder::new(map());
        k.place(&mut s, NodeId(10)).map(|_| ())
    };
    assert!(make(0.0).is_ok(), "one trim: one kit");
    let refused = make(-6.0);
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("trim")),
        "two trims of one hat split it from its open hat: {refused:?}"
    );
}

// ---- B: ports and sound -----------------------------------------------------

/// B1: a modelled clap tunes, and "sweep" is in the snare's group.
fn b1_a_modelled_clap_tunes_and_the_sweep_is_a_snare() {
    use crate::instruments::node::{ModelKit, Piece};
    let Some(clap) = ModelKit::named("clap") else {
        panic!("clap")
    };
    let hear = |tune| {
        play(
            &solo(clap, |s, n| {
                s.note(n, note(1, 0, 4_800, Piece { piece: 0, tune }))
            }),
            SECOND / 2,
        )
    };
    assert_differ(&hear(12.0), &hear(0.0), "a clap tuned an octave");
    let Some(kit) = ModelKit::named("drum kit") else {
        panic!("drum kit")
    };
    let Some(sweep) = kit.piece("sweep") else {
        panic!("sweep")
    };
    let hear = |quiet: bool| {
        play(
            &solo(kit, |s, n| {
                if quiet {
                    s.bind(n, ModelKit::SNARE_LEVEL, Curve::constant(-24.0));
                }
                s.note(n, note(1, 0, 4_800, sweep));
            }),
            SECOND / 2,
        )
    };
    assert_differ(&hear(true), &hear(false), "the snare's level on a sweep");
}

/// B2: an organ's pedal reed bends with its flues.
fn b2_an_organ_reed_bends() {
    use crate::instruments::node::Key;
    let hear = |bend: f32| {
        play(
            &solo(crate::instruments::node::PipePedal::new(), |s, n| {
                s.bind(n, crate::instruments::node::PipePedal::STOP_1, Curve::constant(0.0));
                s.bind(n, crate::instruments::node::PipePedal::STOP_2, Curve::constant(0.0));
                let k = note(
                    1,
                    0,
                    24_000,
                    Key {
                        pitch: 36.0,
                        press: dsp::Press::Note,
                    },
                );
                s.note(
                    n,
                    k.curve(
                        crate::instruments::node::PipePedal::PITCH,
                        Curve::<Semitones>::constant(bend),
                    ),
                );
            }),
            SECOND,
        )
    };
    assert_differ(&hear(2.0), &hear(0.0), "the reed alone, bent a tone");
}

// ---- D5: a string's pitch is who owns it -----------------------------------

/// A clavinet's note struck again at its pitch re-strikes its string: in a
/// pool of one, no steal.
fn d5_a_clavinet_struck_again_restrikes_its_string() {
    use crate::instruments::node::{Hands, Tone};
    for p in [
        crate::instruments::Played::Clavinet,
        crate::instruments::Played::Kora,
        crate::instruments::Played::Koto,
    ] {
        let heard = Bench::new(Hands::new(p), 1, vec![Tone::at(64.0)])
            .at(0, Ev::On(1, 0, 1.0, 96_000))
            .at(9_600, Ev::On(2, 0, 1.0, 96_000))
            .hear(SECOND, false);
        assert_eq!(
            heard.steals, 0,
            "{p:?}: the same string struck again was a steal"
        );
    }
}

// ---- C: what came back ------------------------------------------------------

/// C2: a held choir note morphs its vowel as its `VOWEL` moves: the second
/// half of a note turned from aah to ooh halfway is not the note left on
/// aah.
fn c2_a_held_choir_note_morphs_its_vowel() {
    use crate::instruments::node::{Choirs, Sung, sung};
    let hear = |morph: bool| {
        let song = solo(Choirs::new(sung::CHOIR), |s, n| {
            let mut held = note(
                1,
                0,
                96_000,
                Sung {
                    pitch: 57.0,
                    sing: dsp::Sing::Note,
                },
            );
            if morph {
                let v =
                    Curve::<crate::song::Ratio>::new([(at(0), 0.0), (at(47_999), 0.0), (at(48_000), 2.0)]);
                held = held.curve(Choirs::VOWEL, v);
            } else {
                held = held.curve(Choirs::VOWEL, Curve::<crate::song::Ratio>::constant(0.0));
            }
            s.note(n, held);
        });
        play(&song, 2 * SECOND)
    };
    let (aah, turned) = (hear(false), hear(true));
    assert_same(&turned[..2 * 47_000], &aah[..2 * 47_000], "before the turn");
    assert_differ(
        &turned[2 * 60_000..2 * 90_000],
        &aah[2 * 60_000..2 * 90_000],
        "after the turn",
    );
}

// ---- C1: the nylon guitar's strings ---------------------------------------

/// The nylon guitar's courses are who holds what: a line along one string
/// (E4, then F4 while it is held) takes that string from the held note, a
/// steal, counted, however large the hand; and a note's timbre moves where
/// its strokes pluck while it sounds (a tremolo turned to the bridge
/// halfway is another tremolo from there, and the same before).
fn c1_the_nylon_guitar_owns_its_strings() {
    use crate::instruments::node::{Fingered, Nylon};
    let nylon = Nylon::new();
    let line = Bench::new(nylon, 4, vec![Fingered::at(64.0), Fingered::at(65.0)])
        .at(0, Ev::On(1, 0, 0.8, 96_000))
        .at(9_600, Ev::On(2, 1, 0.8, 96_000))
        .hear(SECOND / 2, false);
    assert_eq!(
        line.steals, 1,
        "a line on one string takes it from the held note"
    );
    let tremolo = Fingered::Note {
        pitch: 57.0,
        pluck: dsp::Pluck::Tremolo,
    };
    let timbre = <Nylon as Kind>::PORTS
        .iter()
        .position(|p| p.name == "TIMBRE")
        .unwrap() as u16;
    let played = |turned: bool| {
        let mut b = Bench::new(nylon, 4, vec![tremolo]).at(0, Ev::On(1, 0, 0.8, 96_000));
        if turned {
            b.notes.push((1, timbre, 1.0, 24_000));
        }
        b.hear(SECOND, false).out
    };
    let (plain, turned) = (played(false), played(true));
    assert_same(
        span(&turned, 0, 24_000),
        span(&plain, 0, 24_000),
        "before it turns",
    );
    assert_differ(
        span(&turned, 24_000, SECOND),
        span(&plain, 24_000, SECOND),
        "turned to the bridge",
    );
}

/// K2: the nylon guitar's hand holds the pool's notes, counted once the
/// frame's strings are known: three strings struck together in a hand of
/// two let one go; two in a hand of one, one; a new note on a held string
/// takes that string alone (one steal, the older note on its own string
/// still held); a hit with no force changes
/// nothing. A golpe's level is its note's GAIN.
fn k2_the_nylon_hand_holds_the_pool() {
    use crate::instruments::node::{Fingered, Nylon};
    let nylon = Nylon::new();
    let mut failed = Vec::new();
    let mut check = |ok: bool, what: String| {
        if !ok {
            failed.push(what);
        }
    };
    let strings = |pool: usize, hits: &[(u64, f32, f32)], frames: usize| {
        let fingered: Vec<Fingered> = hits.iter().map(|h| Fingered::at(h.1)).collect();
        let mut b = Bench::new(nylon, pool, fingered);
        for (k, (at, _, vel)) in hits.iter().enumerate() {
            b = b.at(*at, Ev::On(k as u64 + 1, k, *vel, 96_000));
        }
        b.hear(frames, false)
    };
    let chord = [(0, 40.0, 0.8), (0, 45.0, 0.8), (0, 50.0, 0.8)];
    let steals = strings(2, &chord, SECOND / 4).steals;
    check(
        steals == 1,
        format!("three strings in a hand of two: {steals} steals"),
    );
    let steals = strings(1, &chord[..2], SECOND / 4).steals;
    check(
        steals == 1,
        format!("two strings in a hand of one: {steals} steals"),
    );
    let replaced = [(0, 40.0, 0.8), (4_800, 45.0, 0.8), (9_600, 47.0, 0.8)];
    let steals = strings(2, &replaced, SECOND / 4).steals;
    check(steals == 1, format!("a held string taken: {steals} steals"));
    let alone = strings(1, &[(0, 40.0, 0.8)], SECOND / 2);
    let refused = strings(1, &[(0, 40.0, 0.8), (9_600, 45.0, 0.0)], SECOND / 2);
    check(
        refused.steals == 0 && same(&refused.out, &alone.out).is_ok(),
        format!(
            "a hit with no force: {} steals, changed: {}",
            refused.steals,
            same(&refused.out, &alone.out).is_err()
        ),
    );
    let gain = <Nylon as Kind>::PORTS
        .iter()
        .position(|p| p.name == "GAIN")
        .unwrap() as u16;
    let golpe = |db: f32| {
        let mut b = Bench::new(nylon, 4, vec![Fingered::Golpe]).at(0, Ev::On(1, 0, 0.8, 9_600));
        b.notes.push((1, gain, db, 0));
        rms(&b.hear(SECOND / 4, false).out)
    };
    let fell = 20.0 * (golpe(0.0) / golpe(-24.0).max(1e-12)).log10();
    check(
        (fell - 24.0).abs() < 1.0,
        format!("a golpe at -24 dB fell {fell} dB"),
    );
    assert!(failed.is_empty(), "{failed:#?}");
}

// ---- C5: a kit's pieces trimmed ---------------------------------------------

/// A piece's trim, on every kit kind, is a level on that piece alone: the
/// kick trimmed 12 dB down is 12 dB down (within half a decibel), the snare
/// beside it bit for bit as it was, and the kick tuned up an octave is
/// another kick; a piece the kit has not is refused.
fn c5_every_kit_trims_a_piece_alone() {
    fn alone<K: Kind<Hit: Copy> + Clone>(
        what: &str,
        trim: impl Fn(&str, f32, f32) -> Result<K, String>,
        kit: K,
        kick: K::Hit,
        snare: K::Hit,
    ) {
        let struck = |k: &K, hit: K::Hit| {
            let song = solo(k.clone(), |s, n| {
                s.note(n, note(1, 0, 4_800, hit).velocity(0.9))
            });
            play(&song, SECOND / 2)
        };
        let Ok(down) = trim("kick", -12.0, 0.0) else {
            panic!("{what}: no kick to trim");
        };
        let (was, now) = (rms(&struck(&kit, kick)), rms(&struck(&down, kick)));
        let fell = 20.0 * (was / now.max(1e-12)).log10();
        assert!((fell - 12.0).abs() < 0.5, "{what}: the kick fell {fell} dB");
        assert_same(
            &struck(&down, snare),
            &struck(&kit, snare),
            &format!("{what}: the snare"),
        );
        let Ok(up) = trim("kick", 0.0, 12.0) else {
            panic!("{what}: no kick to tune");
        };
        assert_differ(
            &struck(&up, kick),
            &struck(&kit, kick),
            &format!("{what}: a tuned kick"),
        );
        assert!(
            trim("no such piece", 0.0, 0.0).is_err(),
            "{what}: a piece it has not"
        );
    }
    let m = crate::instruments::node::Machine::named("drum machine").unwrap();
    let hit = |w| super::heard::hit_named(&m, w).unwrap();
    alone(
        "drum machine",
        |p, d, t| m.trim(p, d, t),
        m,
        hit("kick"),
        hit("snare"),
    );
    let c = crate::instruments::node::ChipDrums::new();
    let hit = |w| super::heard::hit_named(&c, w).unwrap();
    alone(
        "chip kit",
        |p, d, t| c.trim(p, d, t),
        c,
        hit("kick"),
        hit("snare"),
    );
    let k = crate::instruments::node::ModelKit::named("drum kit").unwrap();
    let hit = |w| super::heard::hit_named(&k, w).unwrap();
    alone(
        "drum kit",
        |p, d, t| k.trim(p, d, t),
        k,
        hit("kick"),
        hit("snare"),
    );
    let storm = crate::instruments::node::Kit::named("kit").unwrap();
    let (kick, snare) = (Stroke::of(Drum::Kick), Stroke::of(Drum::Snare));
    alone(
        "storm kit",
        |p, d, t| storm.trim(p, d, t),
        storm,
        kick,
        snare,
    );
    // (A storm kit's roll, stroke by stroke, as its piece is trimmed.)
    let roll = Stroke::of(Drum::Snare).roll(13.0);
    let Ok(down) = storm.trim("snare", -12.0, 0.0) else {
        panic!("storm kit: no snare to trim");
    };
    let rolled = |k: Kit| {
        let song = solo(k, |s, n| s.note(n, note(1, 0, 24_000, roll).velocity(0.9)));
        rms(&play(&song, SECOND))
    };
    let fell = 20.0 * (rolled(storm) / rolled(down).max(1e-12)).log10();
    assert!(
        (fell - 12.0).abs() < 0.5,
        "storm kit: the snare's roll fell {fell} dB"
    );
}

// ---- The laws: each lead above, a case ------------------------------------

/// D1, D2: a voice put to rest keeps its node's settings; a written span is the gesture; a late note enters at its age.
#[test]
fn a_note_keeps_its_settings_its_gesture_and_its_age() {
    d1_a_constant_node_port_survives_a_rest();
    d2_a_written_span_shapes_its_gesture();
    d2_a_late_sustained_note_enters_at_its_age();
}

/// D3: a note's own values are read each frame on every shape, its last frame's at its `Off`.
#[test]
fn a_notes_own_values_are_read_every_frame() {
    d3_a_moving_gain_on_a_modelled_note_is_the_same_at_every_buffer_size();
    d3_a_bend_moves_a_held_pad_and_a_roll();
    d3_a_held_modelled_synth_is_gated_by_its_off();
    d3_the_off_frames_value_is_the_releases();
    k5_an_early_off_releases_from_where_it_is();
}

/// A1–A4, A6, D5, C1, K2, K4: who owns a voice, a key, a roll or a string is the occurrence (a string's pitch, its own note's).
#[test]
fn a_note_is_its_occurrences_and_no_other() {
    c1_the_nylon_guitar_owns_its_strings();
    k2_the_nylon_hand_holds_the_pool();
    a1_a_refused_grand_strike_changes_nothing();
    a2_a_legato_note_after_an_off_on_its_frame_starts_fresh();
    a3_two_timpani_rolls_each_roll_until_their_own_off();
    a4_a_roll_is_its_strokes_each_ringing_out();
    a6_a_mono_leads_legato_keeps_its_contour_and_a_struck_note_does_not_glide();
    d5_a_clavinet_struck_again_restrikes_its_string();
}

/// A5, A8, B1, C5: a custom kit is placed without panic and trims a piece as a level; a modelled clap tunes, the sweep is a snare; every kit kind trims a piece alone.
#[test]
fn a_kits_pieces_are_placed_trimmed_and_tuned() {
    c5_every_kit_trims_a_piece_alone();
    a5_a_custom_kit_placed_at_the_last_id_does_not_panic();
    a8_a_custom_storm_kit_trim_is_a_level();
    k6_a_custom_kit_keeps_a_kit_whole();
    b1_a_modelled_clap_tunes_and_the_sweep_is_a_snare();
}

/// B2, C2: an organ's reed bends; a held choir note morphs its vowel.
#[test]
fn each_row_keeps_its_techniques() {
    b2_an_organ_reed_bends();
    c2_a_held_choir_note_morphs_its_vowel();
}
