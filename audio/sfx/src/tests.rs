use crate::steps::{self, Ground};
use crate::*;
use assert_no_alloc::{assert_no_alloc, violation_count};
use dsp::measure::{level, peak};
use play::{SR, Source};

/// Allocations inside `assert_no_alloc` scopes (the callback's path) are
/// counted; everywhere else they pass straight to the system.
#[global_allocator]
static COUNTED: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// `seconds` of `source`, rendered in callbacks of 256 frames, none of
/// which may allocate or free.
fn render(source: &mut dyn Source, seconds: f32) -> Vec<f32> {
    let frames = (seconds * SR) as usize;
    let mut out = vec![0.0f32; frames * 2];
    let before = violation_count();
    assert_no_alloc(|| {
        for piece in out.chunks_mut(512) {
            source.add(piece);
        }
    });
    assert_eq!(violation_count(), before, "the source allocated or freed");
    out
}

fn wind(speed: f32, set: impl Fn(&WindKnobs)) -> Vec<f32> {
    let knobs = WindKnobs::default();
    knobs.speed.set(speed);
    set(&knobs);
    let mut w = Wind::new(knobs);
    // The wind glides to its speed (0.6 s) and the ground (2 s): heard after.
    let sound = render(&mut w, 10.0);
    sound[sound.len() / 2..].to_vec()
}

#[test]
fn the_wind_rises_with_its_speed_and_shelter_hushes_it() {
    let calm = wind(0.0, |_| {});
    assert!(peak(&calm) < 1e-4, "no wind, no sound");
    let (breeze, gale) = (level(&wind(5.0, |_| {})), level(&wind(25.0, |_| {})));
    assert!(
        gale > breeze + 12.0,
        "breeze {breeze:.1} dB, gale {gale:.1} dB"
    );
    let sheltered = level(&wind(25.0, |k| k.shelter.set(1.0)));
    assert!(sheltered < gale - 4.0, "{sheltered:.1} against {gale:.1}");
    for s in [
        wind(40.0, |k| k.gusts.set(1.0)),
        wind(1e9, |k| k.rock.set(1.0)),
    ] {
        assert!(s.iter().all(|x| x.is_finite()) && peak(&s) < 1.0);
    }
    // The ears hear the gale apart: two noises, not one in the middle.
    let g = wind(25.0, |_| {});
    let (l, r): (Vec<f32>, Vec<f32>) = g.chunks(2).map(|f| (f[0], f[1])).unzip();
    assert!(l != r);
}

#[test]
fn gusts_move_the_wind_and_a_steady_wind_holds() {
    // Over five two-second stretches the gusty wind's level swings
    // further than the steady one's.
    let swing = |gusts: f32| {
        let s = wind(20.0, |k| k.gusts.set(gusts));
        let second = 2 * SR as usize;
        let levels: Vec<f32> = s.chunks(second / 4).map(level).collect();
        let (lo, hi) = levels
            .iter()
            .fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        hi - lo
    };
    let (steady, gusty) = (swing(0.0), swing(1.0));
    assert!(
        gusty > steady + 1.5,
        "steady {steady:.1} dB, gusty {gusty:.1} dB"
    );
}

#[test]
fn a_step_is_its_grounds_level_and_every_seed_its_own() {
    for g in Ground::ALL {
        let s = steps::samples(g, 7);
        assert_eq!(s.len(), (SR * 0.32) as usize, "{}", g.name());
        let want = match g {
            Ground::ColdSnow | Ground::Crust => 0.30,
            Ground::Snow => 0.26,
            Ground::Ice | Ground::Rock => 0.22,
        };
        assert!((peak(&s) - want).abs() < 1e-4, "{}: {}", g.name(), peak(&s));
        assert!(s.iter().all(|x| x.is_finite()));
        assert_ne!(s, steps::samples(g, 8), "{}", g.name());
        assert_eq!(s, steps::samples(g, 7), "{}", g.name());
    }
}

fn engine(note: Option<EngineNote>, seconds: f32) -> Vec<f32> {
    let knobs = EngineKnobs::default();
    knobs.set(note, 1.0);
    let mut e = Engine::new(knobs, 1.15, 1);
    render(&mut e, seconds)
}

const IDLE: EngineNote = EngineNote {
    revs: 1_200.0,
    limit: 7_000.0,
    cylinders: 1.0,
    load: 0.1,
    throttle: 0.0,
    cut: false,
};

#[test]
fn a_stopped_engine_is_silent_and_a_running_one_fires_at_its_revs() {
    assert!(peak(&engine(None, 1.0)) == 0.0);
    // One cylinder at 1,200 rpm fires ten times a second: its loudness
    // comes and goes ten times a second (a level every 10 ms; peaks at
    // least 25 ms apart).
    let idle = engine(Some(IDLE), 3.0);
    let late = &idle[idle.len() / 3..];
    assert!(late.iter().all(|x| x.is_finite()) && peak(late) < 1.0);
    let hop = (0.01 * SR) as usize * 2;
    let levels: Vec<f32> = late.chunks(hop).map(level).collect();
    let mean = levels.iter().sum::<f32>() / levels.len() as f32;
    let crossings = levels
        .windows(2)
        .filter(|w| w[0] < mean && w[1] >= mean)
        .count();
    let seconds = late.len() as f32 / 2.0 / SR;
    let rate = crossings as f32 / seconds;
    assert!((rate - 10.0).abs() < 1.5, "{rate} firings a second");
    // Four cylinders at the same revs fire four times as often: a steadier sound.
    let four = engine(
        Some(EngineNote {
            cylinders: 4.0,
            ..IDLE
        }),
        3.0,
    );
    let swing = |x: &[f32]| {
        let l: Vec<f32> = x.chunks(hop).map(level).collect();
        l.iter().fold(f32::MIN, |m, v| m.max(*v)) - l.iter().fold(f32::MAX, |m, v| m.min(*v))
    };
    assert!(swing(&four[four.len() / 3..]) < swing(late));
}

#[test]
fn a_loaded_engine_is_louder_and_knobs_that_are_no_numbers_change_nothing() {
    let pulling = |load| {
        let e = engine(
            Some(EngineNote {
                revs: 4_000.0,
                load,
                throttle: load,
                ..IDLE
            }),
            2.0,
        );
        level(&e[e.len() / 2..])
    };
    assert!(pulling(1.0) > pulling(0.05) + 3.0);
    let knobs = EngineKnobs::default();
    knobs.set(Some(IDLE), 1.0);
    for k in [f32::NAN, f32::INFINITY] {
        knobs.set(
            Some(EngineNote {
                revs: k,
                load: k,
                ..IDLE
            }),
            k,
        );
    }
    let mut e = Engine::new(knobs, 1.15, 1);
    let s = render(&mut e, 1.0);
    assert!(s.iter().all(|x| x.is_finite()) && peak(&s) > 0.0);
}

/// The energy of `s` (one channel) in the band around `f`.
fn band(s: &[f32], f: f32, q: f32) -> f32 {
    let mut bp = dsp::filter::Svf::new(SR, f, q);
    s.iter().map(|x| bp.outputs(*x).band.powi(2)).sum::<f32>() / s.len().max(1) as f32
}

/// The wind at 15 m/s over `rock`, in `shelter`, with `drift` blowing: the
/// left ear, once it has glided to its dials.
fn left(rock: f32, shelter: f32, drift: f32) -> Vec<f32> {
    let s = wind(15.0, |k| {
        k.rock.set(rock);
        k.shelter.set(shelter);
        k.drift.set(drift);
    });
    s.chunks(2).map(|f| f[0]).collect()
}

#[test]
fn the_wind_whistles_over_rock_hushes_in_shelter_and_hisses_with_blowing_snow() {
    let (open, rock, sheltered, drift) = (
        left(0.0, 0.0, 0.0),
        left(1.0, 0.0, 0.0),
        left(0.0, 1.0, 0.0),
        left(0.0, 0.0, 1.0),
    );
    // Among rock, the whistle's band rings louder.
    let whistle = 700.0 + 15.0 * 70.0;
    assert!(band(&rock, whistle, 8.0) > 2.0 * band(&open, whistle, 8.0));
    // In shelter, a third of the force or less.
    let power = |x: &[f32]| dsp::measure::power(x);
    assert!(power(&sheltered) < 0.35 * power(&open));
    // Blowing snow: far more up where the grains hiss.
    assert!(band(&drift, 5500.0, 1.0) > 3.0 * band(&open, 5500.0, 1.0));
}

#[test]
fn ice_is_spent_soonest_and_a_crust_cracks_at_once() {
    let energy = |x: &[f32]| x.iter().map(|v| v * v).sum::<f32>();
    // When the step's sound is spent: ice's is over soonest; a crust
    // cracks at once, louder at the heel than snow that only gives.
    let spent = |g: Ground| {
        let s = steps::samples(g, 5);
        let all = energy(&s);
        let mut run = 0.0;
        s.iter()
            .position(|x| {
                run += x * x;
                run > 0.9 * all
            })
            .unwrap_or(s.len()) as f32
            / SR
    };
    let first = |g: Ground| {
        let s = steps::samples(g, 5);
        energy(&s[..(0.015 * SR) as usize]) / energy(&s)
    };
    assert!(spent(Ground::Ice) < 0.6 * spent(Ground::Snow));
    assert!(first(Ground::Crust) > 2.0 * first(Ground::Snow));
}

#[test]
fn cold_snow_squeaks_higher_than_warm_snow_crunches() {
    // Where the energy sits: zero crossings a second, a rough brightness.
    let bright = |s: Vec<f32>| {
        let crossings = s
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count();
        crossings as f32 / (s.len() as f32 / SR)
    };
    let cold = bright(steps::samples(Ground::ColdSnow, 3));
    let warm = bright(steps::samples(Ground::Snow, 3));
    assert!(cold > warm * 1.3, "{cold} {warm}");
}

#[test]
fn wind_wobble_modulates_past_wrap_and_one_hour() {
    let mut w = Wind::new(WindKnobs::default());
    let blocks_per_sec = (SR as usize) / crate::BLOCK;
    // Fast-forward past 1 hour (3600 s >> 512 s where f32 time froze).
    for _ in 0..(3600 * blocks_per_sec) {
        w.step_eddy();
    }
    let a = w.wobble();
    for _ in 0..(5 * blocks_per_sec) {
        w.step_eddy();
    }
    let b = w.wobble();
    assert!(
        a.is_finite() && b.is_finite() && (a - b).abs() > 0.05,
        "wind eddy wobble froze past 1 hour: {a} vs {b}"
    );
}

#[test]
fn carving_on_blue_ice_is_louder_than_gliding_on_powder() {
    let k = snow::FoleyKnobs::default();
    k.volume.set(1.0);
    let mut f = snow::Foley::new(k.clone());
    assert!(peak(&render(&mut f, 0.1)) < 1e-6);
    k.ski.set(14.0);
    k.powder.set(1.0);
    let powder = render(&mut f, 1.0);
    k.powder.set(0.0);
    k.ice.set(1.0);
    k.carve.set(1.0);
    let hard = render(&mut f, 1.0);
    assert!(level(&hard) > level(&powder) + 3.0);
    assert!(hard.iter().all(|x| x.is_finite() && x.abs() < 1.));
}
