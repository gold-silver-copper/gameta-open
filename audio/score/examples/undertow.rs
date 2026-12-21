//! Undertow: two miniatures for one player each. No arguments; writes a pair
//! of stereo WAVs per piece. `large` pulls from attack to attack; `split`
//! also breaks at every written release. Neither sends explicit note-offs.

use dsp::SR;
use score::{Instrument, Sound};
use std::{io, path::Path};

// Sixteenth, MIDI pitch, velocity, gate in frames. Bare gates are the stops.
type Note = (usize, u8, f32, usize);

const fn ms(time: usize) -> usize {
    time * SR as usize / 1000
}

// Breakwater — 4/4, quarter = 120. Low E in groups of 3+3+2 against a
// ringing top string. On the third pass the accent climbs out of the bass.
const BREAKWATER: &[Note] = &[
    (0, 40, 0.94, ms(235)),
    (0, 59, 0.60, ms(935)),
    (2, 40, 0.64, 17),
    (3, 40, 0.92, 63),
    (5, 40, 0.55, 9),
    (6, 41, 0.88, ms(168)),
    (8, 40, 0.85, ms(400)),
    (8, 62, 0.71, ms(345)),
    (11, 60, 0.74, ms(195)),
    (13, 59, 0.65, ms(259)),
    (15, 47, 0.71, 31),
    // The same rhythm, but the bass falls under a stationary B.
    (16, 48, 0.90, ms(276)),
    (16, 59, 0.65, ms(915)),
    (18, 40, 0.61, 1),
    (19, 47, 0.95, 55),
    (21, 40, 0.59, 12),
    (22, 45, 0.88, ms(157)),
    (24, 41, 0.90, ms(650)),
    (24, 57, 0.74, ms(335)),
    (27, 55, 0.63, ms(210)),
    (29, 53, 0.69, ms(167)),
    (31, 41, 0.82, 46),
    // Turn the riff upside down; leave the downbeat of beat three empty.
    (32, 40, 0.85, ms(930)),
    (32, 52, 0.89, ms(232)),
    (34, 59, 0.66, 23),
    (35, 64, 0.99, 63),
    (37, 59, 0.56, 14),
    (38, 67, 0.89, ms(174)),
    (41, 65, 0.85, ms(322)),
    (44, 64, 0.72, ms(180)),
    (46, 62, 0.74, ms(135)),
    (47, 40, 0.68, 38),
    // F against E, then the two outside strings close on octaves.
    (48, 41, 0.97, ms(515)),
    (48, 64, 0.68, ms(558)),
    (53, 41, 0.69, 21),
    (54, 41, 0.94, 61),
    (55, 47, 0.76, 39),
    (56, 40, 0.92, ms(980)),
    (56, 52, 0.68, ms(965)),
    (57, 64, 0.57, ms(835)),
];

// Carrier Lost — 6/8, dotted quarter = 66 2/3. A high signal interrupts
// the long C#–B–F# call; the answer slowly takes over its register.
const CARRIER_LOST: &[Note] = &[
    (0, 73, 0.74, ms(850)),
    (6, 71, 0.63, ms(251)),
    (8, 66, 0.70, ms(398)),
    (11, 85, 0.93, 63),
    (12, 83, 0.86, 27),
    (14, 85, 0.62, 5),
    (16, 64, 0.59, ms(226)),
    (18, 66, 0.77, ms(720)),
    (23, 68, 0.56, ms(124)),
    (24, 69, 0.79, ms(823)),
    (30, 68, 0.63, ms(248)),
    (32, 61, 0.71, ms(405)),
    (35, 81, 0.97, 58),
    (36, 80, 0.80, 32),
    (38, 81, 0.65, 1),
    // The interrupted call comes back a full octave above the opening.
    (40, 78, 0.65, ms(265)),
    (42, 85, 0.84, ms(607)),
    (47, 83, 0.75, 42),
    (48, 83, 0.76, ms(400)),
    (51, 80, 0.63, ms(257)),
    (53, 73, 0.88, 62),
    (54, 78, 0.65, ms(875)),
];

fn take(
    instrument: Instrument,
    score: &[Note],
    step_ms: usize,
    split: bool,
) -> io::Result<Vec<f32>> {
    let mut cuts = Vec::new();
    let mut end = 0;
    for &(step, pitch, velocity, gate) in score {
        let at = ms(step * step_ms);
        cuts.push((at, Some((pitch, velocity, gate))));
        if split {
            cuts.push((at + gate, None));
        }
        end = end.max(at + gate);
    }
    end += ms(1000); // let the last release die away
    cuts.push((end, None));
    cuts.sort_by_key(|&(at, _)| at); // preserve pick order within chords

    let mut voice = instrument.voice();
    let mut audio = vec![0.0; 2 * end];
    let mut from = 0;
    for (at, attack) in cuts {
        if at > from {
            let out = audio
                .get_mut(2 * from..2 * at)
                .ok_or_else(|| io::Error::other("cut outside take"))?;
            voice.render(out);
            from = at;
        }
        if let Some((pitch, velocity, gate)) = attack {
            voice.strike(Sound::Pitch(f32::from(pitch)), velocity, gate as u64);
        }
    }
    Ok(audio)
}

fn main() -> io::Result<()> {
    for (name, instrument, score, step_ms) in [
        ("breakwater", Instrument::Guitar, BREAKWATER, 125),
        ("carrier-lost", Instrument::Mono, CARRIER_LOST, 150),
    ] {
        let large = take(instrument, score, step_ms, false)?;
        let split = take(instrument, score, step_ms, true)?;
        // One gain for the pair; don't level away differences in the stops.
        let peak = large
            .iter()
            .chain(&split)
            .map(|s| s.abs())
            .fold(0.0, f32::max);
        let gain = 0.9 / peak.max(0.001);
        for (mode, mut audio) in [("large", large), ("split", split)] {
            for sample in &mut audio {
                *sample *= gain;
            }
            play::wav::write(Path::new(&format!("{name}-{mode}.wav")), &audio)?;
        }
    }
    Ok(())
}
