//! Nothing an instrument keeps is next to nothing: a number under a float's
//! smallest whole one (1.2e-38) is reckoned a hundred times as slowly on some
//! machines (Intel's; a browser cannot turn that off), and what shrinks by a
//! factor a sample with no floor comes there within seconds and stays. So a note
//! held long, and the rest after it, are looked into: every number of the
//! instrument's own state ([`Node::held`]) is nothing, or well over that.

use super::laws::{SECOND, pitch_of};
use super::*;
use crate::instruments::node::Listed;
use std::collections::BTreeMap;

/// The numbers in `text` (a `Debug`'s) that are next to nothing, by the name
/// last said before each.
fn next_to_nothing(text: &str) -> BTreeMap<String, usize> {
    let mut found = BTreeMap::new();
    let mut name = "";
    for word in text.split(|c: char| " ,()[]{}".contains(c)) {
        if let Some(said) = word.strip_suffix(':') {
            name = said;
        } else if word.contains("e-")
            && word
                .parse::<f64>()
                .is_ok_and(|x| x != 0.0 && x.abs() < f64::from(f32::MIN_POSITIVE))
        {
            *found.entry(name.to_owned()).or_default() += 1;
        }
    }
    found
}

/// What is next to nothing in `row` while it plays `hits` (each struck at its
/// second, held `HELD` seconds) and in the rest after: name, how many, when.
fn leaks<K: Kind<Hit: Copy>>(row: K, hits: &[K::Hit]) -> Vec<String> {
    const HELD: usize = 12;
    const REST: usize = 10;
    let mut bench = Bench::new(row, 4, hits.to_vec());
    for i in 0..hits.len() {
        let on = (i * SECOND) as u64 / 2;
        let long = (HELD * SECOND) as u64;
        bench = bench
            .at(on, Ev::On(i as u64 + 1, i, 0.9, long))
            .at(on + long, Ev::Off(i as u64 + 1));
    }
    let seconds = HELD + REST + hits.len() / 2;
    let mut worst: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    bench.hear_looking(seconds * SECOND, false, Q, &mut |t, node| {
        if !t.is_multiple_of(SECOND as u64) {
            return;
        }
        let held = node
            .held()
            .unwrap_or_else(|| panic!("an instrument shows nothing"));
        for (name, many) in next_to_nothing(&format!("{held:?}")) {
            let at = worst.entry(name).or_insert((many, t as usize / SECOND));
            if many > at.0 {
                *at = (many, t as usize / SECOND);
            }
        }
    });
    worst
        .into_iter()
        .map(|(name, (many, at))| format!("{name}: {many} at {at} s"))
        .collect()
}

fn none_leaks<F: Listed>(rows: impl IntoIterator<Item = (F, String)>) {
    let mut all = Vec::new();
    for (row, name) in rows {
        let (lo, hi) = row.range();
        let hits: Vec<F::Hit> = if lo == hi {
            row.hits(lo).into_iter().map(|h| h.1).take(8).collect()
        } else {
            [0.25, 0.5, 0.75]
                .into_iter()
                .filter_map(|along| Some(row.hits(pitch_of(&row, along)).first()?.1))
                .collect()
        };
        for leak in leaks(row, &hits) {
            all.push(format!("{name}: {leak}"));
        }
    }
    assert!(all.is_empty(), "next to nothing: {all:#?}");
}

macro_rules! still {
    ($($name:ident: $rows:expr;)*) => {$(
        #[test]
        fn $name() {
            use crate::instruments::node::*;
            none_leaks($rows);
        }
    )*};
}

/// Rows of presets, `$part` of `$of`.
macro_rules! rows {
    ($presets:expr, $kind:ident, $part:literal of $of:literal) => {
        ($presets.iter().skip($part).step_by($of)).map(|p| ($kind::new(*p), p.name.to_string()))
    };
}

still! {
    the_fm_rests: rows!(synth::FM_PRESETS, FmSynth, 0 of 1);
    the_waves_rest: rows!(synth::WAVE_PRESETS, WaveSynth, 0 of 1);
    the_acid_rests: rows!(synth::ACID_PRESETS, AcidSynth, 0 of 1);
    the_band_rests: rows!(band::PRESETS, Band, 0 of 1);
    the_808s_rest: rows!(eight::PRESETS, Eights, 0 of 1);
    the_supersaws_rest: rows!(band::SUPERSAWS, Supersaws, 0 of 1);
    the_strings_rest_0: rows!(cello::PRESETS, Cello, 0 of 3);
    the_strings_rest_1: rows!(cello::PRESETS, Cello, 1 of 3);
    the_strings_rest_2: rows!(cello::PRESETS, Cello, 2 of 3);
    the_brass_rests: rows!(blown::BRASS_PRESETS, Brass, 0 of 1);
    the_winds_rest: rows!(blown::WOOD_PRESETS, Woodwind, 0 of 1);
    the_organ_rests: [(Pipes::new(), "organ".to_string())];
    the_organ_pads_rest: [(PipePads::new(), "organ pads".to_string())];
    the_organ_pedal_rests: [(PipePedal::new(), "organ pedal".to_string())];
    the_choirs_rest_0: rows!(sung::PRESETS, Choirs, 0 of 4);
    the_choirs_rest_1: rows!(sung::PRESETS, Choirs, 1 of 4);
    the_choirs_rest_2: rows!(sung::PRESETS, Choirs, 2 of 4);
    the_choirs_rest_3: rows!(sung::PRESETS, Choirs, 3 of 4);
    the_chips_rest: rows!(chip::PRESETS, Chip, 0 of 1);
    the_chip_kit_rests: [(ChipDrums::new(), "chip kit".to_string())];
    the_lutes_rest: rows!(struck::LUTE_PRESETS, Lutes, 0 of 1);
    the_nylon_rests: [(Nylon::new(), "nylon guitar".to_string())];
    the_bars_rest_0: rows!(struck::STRUCK_PRESETS, Bars, 0 of 2);
    the_bars_rest_1: rows!(struck::STRUCK_PRESETS, Bars, 1 of 2);
    the_tines_rest: rows!(tines::PRESETS, Tines, 0 of 1);
    the_harpsichord_rests: [(Harpsichord::new(), "harpsichord".to_string())];
    the_grand_rests: [(Grand::new(), "grand piano".to_string())];
    the_hands_rest: played::HANDS.iter().map(|p| (Hands::new(*p), p.name().to_string()));
    the_hammond_rests: [(Tonewheels::new(), "hammond".to_string())];
    the_modelled_rest: modelled::PITCHED.iter().map(|m| {
        let row = Modelled::new(*m);
        (row, row.name().to_string())
    });
    the_model_kits_rest: ModelKit::all().into_iter().map(|row| (row, row.name.to_string()));
    the_machines_rest: rows!(machine::PRESETS, Machine, 0 of 1);
    the_guitars_rest: guitar::PRESETS.iter().map(|p| (Guitar::with(p.patch), p.name.to_string()));
    the_wobbles_rest: rows!(wobble::PRESETS, Wobble, 0 of 1);
    the_pads_rest: pad::PRESETS.iter().map(|p| (Pad::of(*p), p.name.to_string()));
    the_kicks_rest: rows!(gabber::PRESETS, Gabber, 0 of 1);
    the_risers_rest: rows!(riser::PRESETS, Riser, 0 of 1);
}

#[test]
fn the_kits_rest() {
    let mut all = Vec::new();
    let others = [kit::LOW_CLAP, kit::DULL_HAT];
    for p in kit::PRESETS.iter().chain(&others) {
        let hits: Vec<Stroke> = Drum::ALL.iter().map(|d| Stroke::of(*d)).collect();
        for leak in leaks(Kit::new(*p), &hits) {
            all.push(format!("{}: {leak}", p.name));
        }
    }
    assert!(all.is_empty(), "next to nothing: {all:#?}");
}

/// A level left to fall on its own is found.
#[test]
fn a_planted_leak_is_found() {
    #[derive(Debug)]
    #[allow(dead_code)]
    struct Left {
        level: f32,
        whole: [f64; 2],
    }
    let mut left = Left {
        level: 1.0,
        whole: [0.0, 1.0e-9],
    };
    assert!(next_to_nothing(&format!("{left:?}")).is_empty());
    for _ in 0..12 * SECOND {
        left.level *= 0.9998;
    }
    let found = next_to_nothing(&format!("{left:?}"));
    assert_eq!(found.get("level"), Some(&1), "{found:?}, {left:?}");
    assert_eq!(found.len(), 1);
}
