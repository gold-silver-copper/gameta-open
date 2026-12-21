//! Two studies for a single breath. Run `--example breath -- [new-directory]`.
//! Each has a solo and a duet, each played as written and with just the
//! indicated Long → Long overlaps cut back to the second attack. The slurs
//! stay overlapped. All eight files are direct stereo float at unity gain.

use dsp::piano::Touch;
use dsp::{Blowing, Breath};
use instruments::node::blown::{CLARINET, HORN};
use instruments::node::{Blow, Brass, Grand, Keyed, Woodwind};
use song::{Beat, Curve, Kind, Note, SongBuilder, SongFrame, Tempo, TempoMap};
use std::path::PathBuf;

// A sixth of a beat at 100 bpm is a tenth of a second.
fn tick(t: i64) -> Beat {
    Beat::parts::<6>(t)
}

// On, Off, MIDI, velocity, articulation. Write both endings in the score
// rather than inferring what counts as a slur from the length of a gate.
fn line<K, B>(s: &mut SongBuilder, player: K, notes: &[(i64, i64, f32, f32, B)])
where
    K: Kind<Hit = Blow<B>>,
    B: Copy,
{
    let wind = s.add(player);
    s.output_pair(wind.pair(), [0, 1]);
    for &(on, off, pitch, vel, breath) in notes {
        let hit = Blow { pitch, breath };
        s.note(wind, Note::new(tick(on), tick(off - on), hit).velocity(vel));
    }
}

fn keys(s: &mut SongBuilder, touch: Touch, notes: &[(i64, i64, f32, f32)]) {
    let piano = s.add(Grand::new());
    s.output_pair(piano.pair(), [0, 1]);
    for &(on, off, pitch, vel) in notes {
        let hit = Keyed { pitch, touch };
        let note = Note::new(tick(on), tick(off - on), hit)
            .velocity(vel)
            .curve(Grand::GAIN, Curve::constant(-9.0));
        s.note(piano, note);
    }
}

// Soundings: the horn keeps coming back to D; the high keys answer a
// beat too late, hanging on to the ninth after the horn has settled.
fn soundings(s: &mut SongBuilder, trim: bool, duet: bool) {
    use Breath::{Long, Slur};
    let end = |off, next| if trim { next } else { off };
    line(
        s,
        Brass::new(HORN),
        &[
            (2, end(18, 12), 50.0, 0.72, Long),
            (12, 24, 57.0, 0.61, Long),
            (30, 38, 58.0, 0.64, Long),
            (36, 45, 57.0, 0.56, Slur),
            (50, end(62, 59), 53.0, 0.66, Long),
            (59, 65, 52.0, 0.57, Long),
            (68, end(79, 74), 48.0, 0.61, Long),
            (74, 82, 53.0, 0.70, Long),
            (80, 86, 52.0, 0.58, Slur),
            (89, 100, 50.0, 0.52, Long),
        ],
    );
    if duet {
        keys(
            s,
            Touch::UnaCorda,
            &[
                (18, 27, 77.0, 0.39),
                (21, 29, 76.0, 0.35),
                (42, 51, 74.0, 0.41),
                (45, 53, 69.0, 0.36),
                (63, 70, 70.0, 0.38),
                (66, 72, 67.0, 0.32),
                (87, 96, 69.0, 0.37),
                (90, 103, 76.0, 0.31),
            ],
        );
    }
}

// Turnstile: a falling sixth springs back up in little crooked steps.
// Short left-hand notes mark the three-plus-three-plus-two underneath.
fn turnstile(s: &mut SongBuilder, trim: bool, duet: bool) {
    use Blowing::{Long, Slur};
    let end = |off, next| if trim { next } else { off };
    line(
        s,
        Woodwind::new(CLARINET),
        &[
            (3, end(15, 9), 71.0, 0.72, Long),
            (9, 18, 62.0, 0.65, Long),
            (21, 25, 64.0, 0.58, Long),
            (24, 29, 66.0, 0.61, Slur),
            (30, 34, 67.0, 0.68, Long),
            (36, end(46, 42), 69.0, 0.64, Long),
            (42, 48, 60.0, 0.59, Long),
            (54, 59, 62.0, 0.58, Long),
            (57, 63, 64.0, 0.62, Slur),
            (66, end(74, 72), 67.0, 0.67, Long),
            (72, end(81, 78), 71.0, 0.75, Long),
            (78, 84, 74.0, 0.69, Long),
            (82, 88, 71.0, 0.64, Slur),
            (90, 93, 66.0, 0.55, Long),
            (94, 102, 67.0, 0.60, Long),
        ],
    );
    if duet {
        keys(
            s,
            Touch::Staccato,
            &[
                (18, 21, 43.0, 0.50),
                (27, 30, 50.0, 0.40),
                (36, 39, 47.0, 0.38),
                (42, 45, 45.0, 0.48),
                (51, 54, 52.0, 0.41),
                (60, 63, 48.0, 0.35),
                (66, 69, 38.0, 0.51),
                (75, 78, 45.0, 0.42),
                (84, 87, 50.0, 0.38),
                (90, 94, 43.0, 0.47),
            ],
        );
    }
}

fn main() -> Result<(), String> {
    let dir = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("breath"), PathBuf::from);
    let tempo = Tempo::hold(100_000).map_err(|e| format!("{e:?}"))?;
    let map = TempoMap::anchored(
        play::SR as u32,
        (Beat::ZERO, SongFrame(0)),
        &[(Beat::ZERO, tempo)],
    )
    .map_err(|e| format!("{e:?}"))?;
    std::fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    type Study = fn(&mut SongBuilder, bool, bool);
    for (name, score, cues) in [
        (
            "horn",
            soundings as Study,
            "Long 1.2/5.9/7.4; slur 3.6/8.0; last Off 10.0",
        ),
        (
            "clarinet",
            turnstile as Study,
            "Long 0.9/4.2/7.2/7.8; slur 2.4/5.7/8.2; last Off 10.2",
        ),
    ] {
        println!("{name} (seconds): {cues}");
        for (setting, duet) in [("solo", false), ("duet", true)] {
            for (take, trim) in [("scored", false), ("trimmed", true)] {
                let path = dir.join(format!("{name}-{setting}-{take}.wav"));
                let mut s = SongBuilder::new(map.clone());
                score(&mut s, trim, duet);
                let song = s.build().map_err(|e| format!("{e:?}"))?;
                let raw = mixer::render(&song, 12 * play::SR as usize, 2)
                    .map_err(|e| format!("{e:?}"))?;
                play::wav::write_f32(&path, &raw)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
    }
    Ok(())
}
