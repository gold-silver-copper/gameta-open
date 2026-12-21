//! Two short studies for the coupled cellist. The control manually lifts the bow.
use instruments::Kind;
use pattern::{
    form::Placed,
    line::{Intent, Line, Note},
    measure::render,
    score::{Bpm, Role, Strip, Vel},
    time::{Q, Span},
    tower::{
        Arrangement, Band, BarChord, Plan, PlannedSection, RoleMask, Scale, Track,
        cello::CelloPlayer, plain_desk,
    },
};
use std::{error::Error, path::Path};

// Start, duration in sixteenths, MIDI, velocity, short, join, manual lift.
type Stroke = (i64, i64, f32, f64, bool, bool, bool);
const THREAD: &[Stroke] = &[
    (0, 6, 50., 0.63, false, false, false),
    (6, 2, 53., 0.5, false, true, false),
    (8, 4, 52., 0.54, false, true, false),
    (16, 7, 57., 0.77, false, true, true),
    (23, 1, 56., 0.68, false, true, false),
    (24, 4, 53., 0.55, false, true, false),
    (32, 6, 50., 0.42, false, true, true),
    (38, 2, 53., 0.52, false, true, false),
    (40, 4, 52., 0.49, false, true, false),
    (44, 4, 49., 0.46, false, true, false),
    (48, 12, 50., 0.39, false, false, false),
];
const NEEDLE: &[Stroke] = &[
    (0, 4, 43., 0.88, true, false, false),
    (4, 2, 50., 0.59, false, true, true),
    (6, 2, 49., 0.45, false, true, false),
    (8, 4, 43., 0.76, true, false, false),
    (12, 4, 55., 0.79, false, true, true),
    (16, 6, 54., 0.61, false, true, false),
    (22, 2, 50., 0.48, false, true, false),
    (24, 4, 46., 0.6, true, false, false),
    (28, 4, 43., 0.76, false, true, true),
    (32, 4, 42., 0.63, false, true, false),
    (36, 8, 43., 0.58, false, true, false),
    (48, 4, 43., 0.35, true, false, false),
    (52, 8, 55., 0.4, false, true, true),
];

fn main() -> Result<(), Box<dyn Error>> {
    for (name, tempo, strokes) in [("thread", 80, THREAD), ("needle", 120, NEEDLE)] {
        let end = Q::bars(4);
        let plan = Plan::new(
            Bpm::whole(tempo)?,
            2,
            Scale::Aeolian,
            end,
            vec![PlannedSection {
                name: "solo",
                role: Role::Hard,
                span: Span::new(Q::ZERO, end)?,
                energy: 0.6,
                active: RoleMask::ALL,
            }],
            vec![BarChord::default(); 4],
            vec![],
        )?;
        for manual in [false, true] {
            let mut notes = Vec::new();
            for &(at, len, pitch, v, short, join, lift) in strokes {
                notes.push(Placed {
                    at: Q::sixteenths(at),
                    len: Q::sixteenths(len),
                    v: Note {
                        pitch,
                        vel: Vel::new(v)?,
                        intent: Intent {
                            short,
                            joined: join && !(manual && lift),
                            ..Intent::default()
                        },
                    },
                });
            }
            let arr = Arrangement {
                plan: plan.clone(),
                tracks: vec![Track::new("solo", Line::pitched(Kind::Lead, notes)?)],
            };
            let band = Band::with_desk("solo", plain_desk()).seat(
                CelloPlayer::cello(Kind::Lead, "solo"),
                Strip::plain(fx::desk::Track::LOW),
            );
            let (score, reports) = band.perform(&arr)?;
            let mode = if manual { "lift" } else { "written" };
            eprintln!("{name} {mode} {reports:?}");
            play::wav::write_f32(
                Path::new(&format!("{name}-{mode}.wav")),
                &render(&score, 2.0)?,
            )?;
        }
    }
    Ok(())
}
