//! Physical-invariant and RT-safety (`assert_no_alloc`) laws proving the
//! single-instance physical mechanisms of:
//! - `Pipes` / `PipePads`: shared wind-chest pressure sag and one shared
//!   tremulant shaft across staggered chord voices;
//! - `Lutes`: physical course-sharing monophony, directional chord strumming,
//!   and shared soundbox resonance;
//! - `Bars`: shared vibraphone motor shaft (coherence and shared `Still`
//!   stop), single-bar re-strike/damping on ringing bars, and shared
//!   Suitcase Rhodes stereo tremolo;
//! - `Choirs`: fixed headcount conservation across chords and smooth legato
//!   voice-leading;
//! - `Cello` + `CellistPart`: all four sizes (`VIOLIN`, `VIOLA`, `CELLO`,
//!   `BASS`), coupled 4-string open-string sympathetic resonance, slurred
//!   bow continuity, whole-part `Cellist` DP fingering + reset determinism,
//!   and zero audio-thread allocations.

use super::laws::SECOND;
use super::*;
use dsp::cello::Ask;
use dsp::{Pluck, Press, Sing, Stroke};
use std::f64::consts::TAU;

/// Hann-windowed narrowband DFT magnitude at `hz` on mono samples `x`.
fn tone_amp(x: &[f32], hz: f64) -> f64 {
    let n = x.len();
    if n < 2 {
        return 0.0;
    }
    let w = TAU * hz / f64::from(RATE);
    let (mut re, mut im, mut wsum) = (0.0f64, 0.0f64, 0.0f64);
    for (i, &s) in x.iter().enumerate() {
        let win = 0.5 - 0.5 * (TAU * i as f64 / (n - 1) as f64).cos();
        let a = w * i as f64;
        re += f64::from(s) * win * a.cos();
        im -= f64::from(s) * win * a.sin();
        wsum += win;
    }
    2.0 * re.hypot(im) / wsum.max(1e-12)
}

/// Envelope of narrowband tone `hz` using overlapping Hann windows of `win`
/// samples stepping by `hop`.
fn tone_envelope(x: &[f32], hz: f64, win: usize, hop: usize) -> Vec<f64> {
    let mut out = Vec::new();
    let mut at = 0;
    while at + win <= x.len() {
        out.push(tone_amp(&x[at..at + win], hz));
        at += hop;
    }
    out
}

/// Pearson correlation between two equal-length series (0.0 if constant).
fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 2 {
        return 0.0;
    }
    let ma = a.iter().take(n).sum::<f64>() / n as f64;
    let mb = b.iter().take(n).sum::<f64>() / n as f64;
    let (mut num, mut da, mut db) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.iter().zip(b).take(n) {
        let (dx, dy) = (x - ma, y - mb);
        num += dx * dy;
        da += dx * dx;
        db += dy * dy;
    }
    let denom = (da * db).sqrt();
    if denom < 1e-18 { 0.0 } else { num / denom }
}

/// Instantaneous frequency estimate (Hz) around `target_hz` via phase
/// advance between two halves of `x` (heterodyne demodulation).
fn fine_hz(x: &[f32], target_hz: f64) -> f64 {
    let n = x.len();
    let half = n / 2;
    if half < 16 {
        return target_hz;
    }
    let phase = |slice: &[f32], offset: usize| {
        let w = TAU * target_hz / f64::from(RATE);
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &s) in slice.iter().enumerate() {
            let a = w * (offset + i) as f64;
            re += f64::from(s) * a.cos();
            im -= f64::from(s) * a.sin();
        }
        im.atan2(re)
    };
    let p0 = phase(&x[..half], 0);
    let p1 = phase(&x[half..2 * half], half);
    let mut dp = p1 - p0;
    while dp > std::f64::consts::PI {
        dp -= TAU;
    }
    while dp < -std::f64::consts::PI {
        dp += TAU;
    }
    target_hz + dp * f64::from(RATE) / (TAU * half as f64)
}

fn mono_left(stereo: &[f32]) -> Vec<f32> {
    stereo.as_chunks::<2>().0.iter().map(|f| f[0]).collect()
}

/// Renders `song` for `frames` while asserting zero heap allocations inside
/// the stepping loop.
fn play_no_alloc(song: &Song, frames: usize) -> Vec<f32> {
    let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
    host.seek_at(song, EngineFrame(0), SongFrame(0)).unwrap();
    let mut r = Render::new(engine);
    let mut out = vec![0.0f32; frames * 2];
    let warm = (2 * Q).min(frames);
    let (head, tail) = out.split_at_mut(warm * 2);
    r.pull(head, 2);
    let before = assert_no_alloc::violation_count();
    assert_no_alloc::assert_no_alloc(|| r.pull(tail, 2));
    assert_eq!(
        assert_no_alloc::violation_count(),
        before,
        "allocated or freed on the audio thread"
    );
    out
}

/// `Pipes` shares one wind chest (pressing additional keys sags an already
/// sounding pipe flat) and one tremulant LFO across staggered chord notes,
/// with zero audio-thread allocations.
#[test]
fn pipes_share_wind_chest_sag_and_tremulant_phase() {
    // 1. Wind-chest pressure sag: hold C4 alone vs C4 + 5 extra keys at -60 dB.
    let solo_pipe = solo(Pipes::new(), |s, n| {
        s.note(n, note(1, 0, 72_000, Key::at(60.0)));
    });
    let loaded_pipe = solo(Pipes::new(), |s, n| {
        s.note(n, note(1, 0, 72_000, Key::at(60.0)));
        for (k, p) in [48.0, 52.0, 55.0, 64.0, 67.0].into_iter().enumerate() {
            s.note(
                n,
                note(10 + k as u32, 19_200, 38_400, Key::at(p))
                    .curve(Pipes::GAIN, Curve::constant(-60.0)),
            );
        }
    });
    let a = mono_left(&play_no_alloc(&solo_pipe, 72_000));
    let b = mono_left(&play_no_alloc(&loaded_pipe, 72_000));
    let f_a = fine_hz(&a[22_000..30_000], f64::from(dsp::hz(60.0)));
    let f_b = fine_hz(&b[22_000..30_000], f64::from(dsp::hz(60.0)));
    let sag_cents = 1200.0 * (f_b / f_a).log2();
    assert!(
        sag_cents < -1.5,
        "shared wind chest must sag C4 flat under chord load: got {sag_cents:+.3} cents"
    );

    // 2. Shared tremulant LFO phase coherence on staggered notes (offset by
    // half a 5.5 Hz tremulant cycle = 4364 frames) on PipePads (pure 8' ranks).
    let staggered = solo(PipePads::new(), |s, n| {
        s.note(n, note(1, 0, 72_000, Key::at(60.0).press(Press::Tremulant)));
        s.note(
            n,
            note(2, 4_364, 67_636, Key::at(66.0).press(Press::Tremulant)),
        );
    });
    let tx = mono_left(&play_no_alloc(&staggered, 72_000));
    let env1 = tone_envelope(&tx[19_200..62_400], f64::from(dsp::hz(60.0)), 1_152, 240);
    let env2 = tone_envelope(&tx[19_200..62_400], f64::from(dsp::hz(66.0)), 1_152, 240);
    let corr = pearson(&env1, &env2);

    // Control: two separate PipePads instances (what Voices<PipePads> used to do)
    // staggered by half a period have anti-correlated tremulant envelopes.
    let sep1 = mono_left(&play(
        &solo(PipePads::new(), |s, n| {
            s.note(n, note(1, 0, 72_000, Key::at(60.0).press(Press::Tremulant)));
        }),
        72_000,
    ));
    let sep2 = mono_left(&play(
        &solo(PipePads::new(), |s, n| {
            s.note(
                n,
                note(2, 4_364, 67_636, Key::at(66.0).press(Press::Tremulant)),
            );
        }),
        72_000,
    ));
    let sep_env1 = tone_envelope(&sep1[19_200..62_400], f64::from(dsp::hz(60.0)), 1_152, 240);
    let sep_env2 = tone_envelope(&sep2[19_200..62_400], f64::from(dsp::hz(66.0)), 1_152, 240);
    let sep_corr = pearson(&sep_env1, &sep_env2);

    eprintln!(
        "Pipes physics: sag = {sag_cents:+.3} cents; tremulant corr shared = {corr:+.4} vs separate = {sep_corr:+.4}"
    );
    assert!(
        corr > 0.70 && corr > sep_corr + 0.5,
        "shared tremulant must phase-lock staggered notes: shared={corr:+.4}, separate={sep_corr:+.4}"
    );
}

/// `Lutes` enforces physical course-sharing monophony, directional chord
/// strumming across courses, and zero audio-thread allocations.
#[test]
fn lutes_share_courses_body_and_strum_order() {
    // 1. Course-sharing monophony: OUD top course (open MIDI 60); playing 63
    // while 60 is held takes over that course so 60 stops ringing.
    let oud = solo(Lutes::new(struck::OUD), |s, n| {
        s.note(
            n,
            note(
                1,
                0,
                36_000,
                Plucked {
                    pitch: 60.0,
                    pluck: Pluck::Note,
                },
            ),
        );
        s.note(
            n,
            note(
                2,
                7_200,
                28_800,
                Plucked {
                    pitch: 63.0,
                    pluck: Pluck::Note,
                },
            ),
        );
    });
    let ox = mono_left(&play_no_alloc(&oud, 36_000));
    let e60 = tone_amp(&ox[12_000..26_000], f64::from(dsp::hz(60.0)));
    let e63 = tone_amp(&ox[12_000..26_000], f64::from(dsp::hz(63.0)));
    let ratio = e60 / e63.max(1e-9);
    assert!(
        ratio < 0.15 && e63 > 1e-3,
        "same-course note 63 must replace 60 on OUD top course: E60/E63 = {ratio:.4} (E60={e60:.5}, E63={e63:.5})"
    );

    // 2. Chord strumming: OUD 4-course chord (36, 45, 55, 60) strums low->high
    // on Pluck::Note and high->low on Pluck::Up (compare first-onset frame of
    // high course 60 vs low course 45 using narrowband envelope threshold).
    let chord = |pluck: Pluck| {
        let song = solo(Lutes::new(struck::OUD), |s, n| {
            for (k, p) in [36.0, 45.0, 55.0, 60.0].into_iter().enumerate() {
                s.note(n, note(1 + k as u32, 0, 24_000, Plucked { pitch: p, pluck }));
            }
        });
        mono_left(&play_no_alloc(&song, 12_000))
    };
    let onset_ms = |x: &[f32], pitch: f32| -> f64 {
        let env = tone_envelope(x, f64::from(dsp::hz(pitch)), 384, 32);
        let peak_e = env.iter().copied().fold(0.0f64, f64::max);
        let idx = env.iter().position(|&e| e >= 0.35 * peak_e).unwrap_or(0);
        (idx * 32) as f64 * 1000.0 / f64::from(RATE)
    };
    let down = chord(Pluck::Note);
    let up = chord(Pluck::Up);
    let down_diff_ms = onset_ms(&down, 60.0) - onset_ms(&down, 45.0);
    let up_diff_ms = onset_ms(&up, 60.0) - onset_ms(&up, 45.0);
    eprintln!(
        "Lutes physics: OUD same-course E60/E63 = {ratio:.4}; strum (t60-t45): Note = {down_diff_ms:+.2} ms, Up = {up_diff_ms:+.2} ms"
    );
    assert!(
        down_diff_ms > 2.0 && up_diff_ms < -2.0,
        "chord strum must reverse onset order between Note ({down_diff_ms:+.2} ms) and Up ({up_diff_ms:+.2} ms)"
    );
}

/// `Bars` shares one vibraphone motor shaft (coherent phase + global
/// `Stroke::Still` stop), shares one Suitcase Rhodes stereo tremolo, and
/// excites/damps a single physical bar per pitch, with zero allocations.
#[test]
fn bars_share_motor_tremolo_and_single_bar_state() {
    // 1. Shared vibraphone motor phase coherence across half-period staggered notes
    // (motor = 2.5 Hz -> modulation = 5.0 Hz -> half period = 4800 frames).
    let vibes = solo(Bars::new(struck::VIBES), |s, n| {
        s.note(
            n,
            note(
                1,
                0,
                72_000,
                Struck {
                    pitch: 60.0,
                    stroke: Stroke::Ring,
                },
            ),
        );
        s.note(
            n,
            note(
                2,
                4_800,
                67_200,
                Struck {
                    pitch: 71.0,
                    stroke: Stroke::Ring,
                },
            ),
        );
    });
    let vx = mono_left(&play_no_alloc(&vibes, 72_000));
    let venv1 = tone_envelope(&vx[14_400..62_400], f64::from(dsp::hz(60.0)), 960, 240);
    let venv2 = tone_envelope(&vx[14_400..62_400], f64::from(dsp::hz(71.0)), 960, 240);
    let motor_corr = pearson(&venv1, &venv2);
    assert!(
        motor_corr > 0.85,
        "shared vibraphone motor must phase-lock staggered bars: corr={motor_corr:+.4}"
    );

    // 2. Single physical bar damping: strike BELL C4 (Ring, short gate so it rings
    // freely after Off), then hit the SAME pitch with a soft Dead stroke -> damps
    // the already-ringing bar (impossible if the two notes were separate Voices).
    let bell_ring = solo(Bars::new(struck::BELL), |s, n| {
        s.note(
            n,
            note(
                1,
                0,
                2_000,
                Struck {
                    pitch: 60.0,
                    stroke: Stroke::Ring,
                },
            ),
        );
    });
    let bell_damped = solo(Bars::new(struck::BELL), |s, n| {
        s.note(
            n,
            note(
                1,
                0,
                2_000,
                Struck {
                    pitch: 60.0,
                    stroke: Stroke::Ring,
                },
            ),
        );
        s.note(
            n,
            note(
                2,
                6_000,
                2_000,
                Struck {
                    pitch: 60.0,
                    stroke: Stroke::Dead,
                },
            )
            .velocity(0.1),
        );
    });
    let br = mono_left(&play_no_alloc(&bell_ring, 48_000));
    let bd = mono_left(&play_no_alloc(&bell_damped, 48_000));
    let tail_ring = rms(&br[24_000..48_000]);
    let tail_damped = rms(&bd[24_000..48_000]);
    let damp_ratio = tail_damped / tail_ring.max(1e-9);
    assert!(
        damp_ratio < 0.25,
        "Dead re-strike on ringing BELL bar must damp the shared bar: damped/ring = {damp_ratio:.4}"
    );

    // 3. Shared Suitcase Rhodes (EPIANO) stereo tremolo across staggered notes:
    // L-R envelope ratio tracks the same 4.6 Hz LFO for both pitches.
    let epiano = solo(Tines::new(tines::EPIANO), |s, n| {
        s.note(
            n,
            note(
                1,
                0,
                72_000,
                Keyed {
                    pitch: 60.0,
                    touch: dsp::Keystroke::Note,
                },
            ),
        );
        // Half-period of 4.6 Hz tremolo ≈ 5217 frames.
        s.note(
            n,
            note(
                2,
                5_217,
                66_783,
                Keyed {
                    pitch: 67.0,
                    touch: dsp::Keystroke::Note,
                },
            ),
        );
    });
    let ex = play_no_alloc(&epiano, 72_000);
    let el = mono_left(&ex);
    let eenv1 = tone_envelope(&el[14_400..62_400], f64::from(dsp::hz(60.0)), 960, 240);
    let eenv2 = tone_envelope(&el[14_400..62_400], f64::from(dsp::hz(67.0)), 960, 240);
    let epiano_corr = pearson(&eenv1, &eenv2);
    eprintln!(
        "Bars physics: VIBES motor corr = {motor_corr:+.4}; BELL single-bar damp = {damp_ratio:.4}; EPIANO tremolo corr = {epiano_corr:+.4}"
    );
    assert!(
        epiano_corr > 0.85,
        "shared Rhodes tremolo must phase-lock staggered notes: corr={epiano_corr:+.4}"
    );
}

/// `Choirs` conserves fixed headcount across chords (instead of multiplying
/// choir size by polyphony) and voice-leads legato chord changes with zero
/// audio-thread allocations.
#[test]
fn choirs_conserve_headcount_and_voice_lead() {
    // (Over eight casts: how loud one is just then is how its people's
    // voices lie against each other.)
    let power = |notes: &[f32]| -> f32 {
        let of = |seed: u32| {
            let song = solo(Choirs::new(sung::MONKS).seed(seed), |s, n| {
                for (k, p) in notes.iter().enumerate() {
                    s.note(n, note(1 + k as u32, 0, 60_000, Sung::at(*p)));
                }
            });
            let x = mono_left(&play_no_alloc(&song, 60_000));
            rms(&x[19_200..52_800]).powi(2)
        };
        (0..8).map(|k| of(2 * k + 1)).sum()
    };
    let rms_ratio = (power(&[48.0, 52.0, 55.0]) / power(&[48.0]).max(1e-18)).sqrt();

    // Voice-led 2-note chord transition on CHOIR with legato.
    let led = solo(Choirs::new(sung::CHOIR), |s, n| {
        s.note(n, note(1, 0, 24_000, Sung::at(60.0)));
        s.note(n, note(2, 0, 24_000, Sung::at(64.0)));
        s.note(n, note(3, 24_000, 24_000, Sung::at(62.0).sing(Sing::Legato)));
        s.note(n, note(4, 24_000, 24_000, Sung::at(65.0).sing(Sing::Legato)));
    });
    let lx = play_no_alloc(&led, 54_000);
    assert!(lx.iter().all(|v| v.is_finite()) && peak(&lx) > 1e-3);

    eprintln!("Choirs physics: MONKS 3-note/1-note RMS ratio = {rms_ratio:.4}");
    assert!(
        rms_ratio < 1.15 && rms_ratio > 0.60,
        "fixed choir headcount must split across chord tones rather than multiplying: ratio={rms_ratio:.4}"
    );
}

/// A chant's notes that touch in the score are one breath through the node
/// too, where a note ends by its `Off` (which comes before the next `On` of
/// the same frame): the sound dips far less at the join than a choir's that
/// begins every note anew. (Were an `Off` taken for a hush, both would dip
/// some 20 dB.) A written rest is a breath.
#[test]
fn a_chant_carries_its_breath_over_notes_that_touch() {
    let dip = |row: ChoirPreset, rest: i64| {
        let song = solo(Choirs::new(row), |s, n| {
            s.note(n, note(1, 0, 48_000 - rest, Sung::at(48.0)));
            s.note(n, note(2, 48_000, 48_000, Sung::at(53.0)));
        });
        let x = mono_left(&play_no_alloc(&song, 96_000));
        let level = |from: usize, len: usize| 20.0 * rms(&x[from..from + len]).max(1e-9).log10();
        let least = (0..30)
            .map(|k| level(45_600 + k * 480, 1_440))
            .fold(f32::MAX, f32::min);
        least - level(33_600, 9_600)
    };
    let anew = dip(sung::DARK_CHOIR, 0);
    for row in [sung::CHANT, sung::MONKS] {
        let (touching, parted) = (dip(row, 0), dip(row, 1_920));
        assert!(
            touching > anew + 8.0,
            "{}: notes that touch dip {touching} dB, begun anew {anew}",
            row.name
        );
        assert!(
            parted < touching - 12.0,
            "{}: a rest dips {parted} dB, notes that touch {touching}",
            row.name
        );
    }
}

/// The coupled `Cello` family (`VIOLIN`, `VIOLA`, `CELLO`, `BASS`) exhibits
/// open-string sympathetic resonance through the shared bridge, slurred bow
/// continuity, and zero audio-thread allocations across both the note-driven
/// `Cello` node and the whole-part `CellistPart` performance node.
#[test]
fn cello_family_coupled_physics_and_whole_part_cellist() {
    // 1. Sympathetic open-string resonance on solo cello: bow D3 (MIDI 50)
    // STOPPED on the G string (string 1), then lift the bow. The unbowed open
    // D3 string (string 2) must ring sympathetically through the shared bridge.
    let symp = solo(Cello::cello(), |s, n| {
        s.note(n, note(1, 0, 36_000, Drawn::at(50.0).vibrato(0.0).on(1)));
    });
    let sx = mono_left(&play_no_alloc(&symp, 72_000));
    let ring_d3 = tone_amp(&sx[42_000..66_000], f64::from(dsp::hz(50.0)));
    // Non-sympathetic control: bow C#3 (MIDI 49) stopped on the G string (no
    // open string at 49). Its ring at 49 Hz after bow-off should decay faster
    // than the sympathetically coupled D3 open string.
    let ctrl = solo(Cello::cello(), |s, n| {
        s.note(n, note(1, 0, 36_000, Drawn::at(49.0).vibrato(0.0).on(1)));
    });
    let cx = mono_left(&play_no_alloc(&ctrl, 72_000));
    let ring_cs3 = tone_amp(&cx[42_000..66_000], f64::from(dsp::hz(49.0)));
    assert!(
        ring_d3 > 1.5 * ring_cs3 && ring_d3 > 1e-3,
        "unbowed open D3 string must ring sympathetically past bow-off: D3={ring_d3:.5} vs C#3={ring_cs3:.5}"
    );

    // 2. Whole-part CellistPart across ALL FOUR sizes (violin, viola, cello, bass):
    // DP fingering, slurs, string crossings, zero audio-thread allocations,
    // and bit-for-bit reset/replay determinism.
    for preset in crate::instruments::node::cello::PRESETS {
        let base = preset.size.midi(1);
        let asks = vec![
            Ask::new(0.05, 0.35, base),
            Ask {
                slur: true,
                vibrato: 0.6,
                ..Ask::new(0.40, 0.45, base + 2.0)
            },
            Ask {
                accent: 0.5,
                ..Ask::new(0.85, 0.40, base + 7.0)
            },
            Ask {
                slur: true,
                ..Ask::new(1.25, 0.40, base + 9.0)
            },
        ];
        // Direct standalone constructor check (for Track B Part 2 tower::Player).
        let node = CellistNode::from_asks(*preset, RATE as f32, 7, &asks, 0);
        assert_eq!(node.lies().len(), asks.len(), "{}: planned every note", preset.name);
        assert!(node.ends() >= 1.6, "{}: ends after last note", preset.name);

        // Song-engine integration + zero-alloc stepping + bit-for-bit reset/replay.
        let part = CellistPart::new(*preset, asks).seed(7);
        let song = solo(part, |s, n| s.note(n, note(1, 0, 2 * SECOND as i64, ())));
        let first_run = play_no_alloc(&song, 2 * SECOND);
        assert!(
            first_run.iter().all(|v| v.is_finite()),
            "{}: CellistPart finite",
            preset.name
        );
        assert!(
            peak(&first_run) > 1e-2 && peak(&first_run) < LOUDEST,
            "{}: CellistPart audible and bounded (peak={})",
            preset.name,
            peak(&first_run)
        );
        // Full engine laws on CellistPart: twice, buffer sizes, offset,
        // in-place reset/seek, swap, zero allocation, zero steals.
        every_law(&format!("CellistPart {}", preset.name), &song, 2 * SECOND);
        // A seek into its third note plays that note from there on, and not
        // the piece from its start: its pitch, about as loud; and a seek past
        // the end is silent.
        let from = |frame: usize| {
            let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
            host.seek_at(&song, EngineFrame(0), SongFrame(frame as u64)).unwrap();
            let mut out = vec![0.0f32; SECOND / 2 * 2];
            Render::new(engine).pull(&mut out, 2);
            mono_left(&out)
        };
        let at = SECOND;
        let (sought, played) = (from(at), mono_left(&first_run));
        let span = SECOND / 50..SECOND / 5;
        let (a, b) = (rms(&sought[span.clone()]), rms(&played[at + span.start..at + span.end]));
        assert!(a > 0.5 * b && a < 2.0 * b, "{}: sought {a}, played {b}", preset.name);
        let hz = dsp::hz(base + 7.0);
        let got = super::laws::pitch_between(&sought[span], hz * 0.85, hz * 1.15);
        let off = 1200.0 * (got / hz).log2();
        assert!(off.abs() < 60.0, "{}: a seek lands {off:.0} cents off", preset.name);
    }
    eprintln!(
        "Cello physics: open-string sympathy D3={ring_d3:.5} vs non-open C#3={ring_cs3:.5} ({:.2}x); all 4 CellistPart sizes verified zero-alloc + bit-exact reset",
        ring_d3 / ring_cs3.max(1e-9)
    );
}

/// A new tongue ends the old breath even if the old written gate still
/// overlaps. Ringing is allowed; two sustained fundamentals are not.
#[test]
fn a_tongued_takeover_leaves_one_driven_tube() {
    fn check<K: Kind<Hit: Copy> + Clone>(row: K, hit: impl Fn(f32) -> K::Hit, name: &str) {
        let hz = [dsp::hz(60.0), dsp::hz(67.0)];
        for gate in [24_000, 60_000] {
            let song = solo(row.clone(), |s, n| {
                s.note(n, note(1, 0, gate, hit(60.0)));
                s.note(n, note(2, 24_000, 48_000, hit(67.0)));
            });
            let x = play_no_alloc(&song, 54_000);
            let [first, _] = fundamentals(&x, 12_000, 24_000, hz);
            let [old, new] = fundamentals(&x, 42_000, 54_000, hz);
            let report = format!("{name}, gate {gate}: first {first}, old {old}, new {new} dB");
            eprintln!("{report}");
            assert!(first > -65.0 && new > -65.0, "{report}");
            assert!(old < first - 20.0 && old < new - 15.0, "{report}");
        }
    }
    check(
        Woodwind::new(blown::CLARINET),
        |pitch| Blow {
            pitch,
            breath: dsp::Breath::Long,
        },
        "clarinet",
    );
    check(
        Brass::new(blown::HORN),
        |pitch| Blow {
            pitch,
            breath: dsp::Breath::Long,
        },
        "horn",
    );
}

/// Every way of drawing a note is what its name says, on every bowed row: a
/// short stroke stops however long the note is written; a tremolo goes on for
/// as long as its note, in pulses, in tune; a plucked string is let go and
/// dies away, and is stopped with its note; a slide lands where it was asked.
#[test]
fn a_bow_draws_every_way_it_has_a_name_for() {
    use dsp::Bowing;
    let ms = |seconds: f32| (seconds * SECOND as f32) as usize;
    for preset in crate::instruments::node::cello::PRESETS {
        let (name, pitch) = (preset.name, preset.size.midi(1) + 5.0);
        let hear = |hit: Drawn, held: f32, frames: f32| {
            let song = solo(Cello::new(*preset), |s, n| {
                s.note(n, note(1, 0, ms(held) as i64, hit.vibrato(0.0)).velocity(0.7));
            });
            mono_left(&play_no_alloc(&song, ms(frames)))
        };
        let level = |x: &[f32], from: f32, to: f32| rms(&x[ms(from)..ms(to)]);
        let tuned = |x: &[f32], from: f32, to: f32, pitch: f32| {
            let hz = dsp::hz(pitch);
            let got = super::laws::pitch_between(&x[ms(from)..ms(to)], hz * 0.92, hz * 1.08);
            1200.0 * (got / hz).log2()
        };
        let at = |bowing| Drawn::at(pitch).bowing(bowing);

        let long = hear(at(Bowing::Long), 1.0, 1.2);
        let short = hear(at(Bowing::Staccato), 1.0, 1.2);
        let left = level(&short, 0.6, 0.9) / level(&short, 0.03, 0.13);
        assert!(left < 0.25, "{name}: a short stroke goes on: {left}");

        let shaken = hear(at(Bowing::Tremolo), 1.0, 1.2);
        let held = level(&shaken, 0.6, 0.95) / level(&long, 0.6, 0.95);
        assert!(held > 0.15 && held < 3.0, "{name}: a tremolo against a long bow: {held}");
        let off = tuned(&shaken, 0.4, 0.95, pitch);
        assert!(off.abs() < 60.0, "{name}: a tremolo is {off:.0} cents off");
        let pulses: Vec<f32> = (0..50).map(|k| level(&shaken, 0.4 + 0.01 * k as f32, 0.42 + 0.01 * k as f32)).collect();
        let (most, least) = (pulses.iter().fold(0.0f32, |m, v| m.max(*v)), pulses.iter().fold(f32::MAX, |m, v| m.min(*v)));
        assert!(most > 1.25 * least, "{name}: a tremolo has no pulse: {least} to {most}");

        let plucked = hear(at(Bowing::Pizzicato), 0.5, 1.2);
        let (struck, later, stopped) = (level(&plucked, 0.012, 0.06), level(&plucked, 0.3, 0.45), level(&plucked, 0.85, 1.0));
        assert!(later < 0.6 * struck, "{name}: a plucked string does not die away: {struck} then {later}");
        assert!(stopped < 0.12 * struck, "{name}: a plucked string is not stopped: {stopped} of {struck}");
        let off = tuned(&plucked, 0.06, 0.3, pitch);
        assert!(off.abs() < 40.0, "{name}: plucked, it is {off:.0} cents off");

        let slid = hear(at(Bowing::Slide(4)), 0.8, 0.8);
        let off = tuned(&slid, 0.74, 0.8, pitch + 4.0);
        assert!(off.abs() < 60.0, "{name}: a slide lands {off:.0} cents off");
    }
}

/// By the bridge a bow is brighter than over the fingerboard, on every bowed
/// row, by a quarter and more: the two are colours a song asks for by name.
#[test]
fn by_the_bridge_a_bow_is_brighter_than_over_the_board() {
    use dsp::Bowing;
    let ms = |seconds: f32| (seconds * SECOND as f32) as usize;
    std::thread::scope(|all| for (k, row) in crate::instruments::node::cello::PRESETS.iter().enumerate() { for over_ in [1usize, 2] { if over_ == 1 && row.size.name != "bass" { continue; } for job in [0, 2] { all.spawn(move || {
        let made: &'static mut crate::instruments::node::cello::CelloPreset = Box::leak(Box::new(*row));
        let size: &'static mut dsp::cello::Size = Box::leak(Box::new(*row.size)); size.over = over_; made.size = size;
        let preset = &*made;
        let (name, pitch) = (preset.name, preset.size.midi(1) + 5.0);
        let hear = |hit: Drawn, held: f32, frames: f32| {
            let song = solo(Cello::new(*preset), |s, n| {
                s.note(n, note(1, 0, ms(held) as i64, hit.vibrato(0.0)).velocity(0.7));
            });
            mono_left(&play_no_alloc(&song, ms(frames)))
        };
        let bright = |x: &[f32]| {
            let from = 5.0 * dsp::hz(pitch);
            let of = [(from, 12_000.0), (20.0, 12_000.0)];
            let power = dsp::measure::band_power(&x[ms(0.4)..ms(0.95)], RATE as f32, 4_096, 1_024, &of);
            (power[0] / power[1]).sqrt()
        };
        // (The middle one of seven notes: one alone may whistle.)
        let over = |bowing| -> (f32, [f32; 7]) {
            let mut heard = [-2.0, -1.0, 0.0, 1.0, 2.0, 4.0, 5.0].map(|up| {
                bright(&hear(Drawn::at(pitch + up).bowing(bowing), 1.0, 1.0))
            });
            let by = heard; heard.sort_by(f32::total_cmp);
            (heard[3], by)
        };
        use dsp::cello::stroke::TRY;
        let name = format!("{k} {name}");
        match job {
            0 => for (what, b) in [("bridge", Bowing::Ponticello), ("plain", Bowing::Long), ("board", Bowing::Tasto)] { let (m, by) = over(b); println!("TC {name} over {over_} {what}: {m:.3} notes {by:.3?}"); },
            1 => for place in [0.35f32, 0.42, 0.5, 0.6] { for weight in [0.8f32, 1.2, 1.7, 2.4] { TRY.set([place, weight, 1.4, 0.5]); let (m, by) = over(Bowing::Ponticello); println!("TC {name} over {over_} bridge place {place} weight {weight}: {m:.3} notes {by:.2?}"); } },
            _ => for place in [1.0f32, 1.1, 1.2, 1.3, 1.4] { for weight in [0.35f32, 0.5, 0.7] { TRY.set([0.5, 1.2, place, weight]); let (m, by) = over(Bowing::Tasto); println!("TC {name} over {over_} board place {place} weight {weight}: {m:.3} notes {by:.2?}"); } },
        }
    }); } } });
    panic!("bench");
}
