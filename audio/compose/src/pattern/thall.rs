//! Breakcore records a particular eight-bar metal sample. Keep its form,
//! cell draws and picking independent of the radio's style and mix.
use crate::pattern::draw::Draw;
use crate::pattern::line::Line;
use crate::pattern::score::{Bpm, Out, Part, Rigged, Role::*, Strip, Vel};
use crate::pattern::time::{Q, Refused, refuse};
use crate::pattern::tower::catalog::{THALL, section};
use crate::pattern::tower::genre::{Figure, Modulation, PartSpec, SectionSpec};
use crate::pattern::tower::{GuitarPlayer, Player, RoleMask, compose};
use dsp::Touch;
use synth::fx::desk::Track;
use synth::instruments::Kind::{Bass, Chords};
use synth::instruments::node::guitar::{self, Guitar};

crate::pattern::draw::decisions! {
    pub enum D {
        "riff" => { Cell => "cell", Tuning => "tuning" },
        "form" => { Band => "band", Tempo => "tempo", Order => "order" },
    }
}

const LOW: RoleMask = RoleMask::NONE.with(Bass).with(Chords);
const INTRO: SectionSpec = section("intro", Open, 4, 0.72, LOW);
const RIFF: SectionSpec = section("riff", Hard, 12, 1.0, LOW);
const VOID: SectionSpec = section("void", Quiet, 6, 0.36, RoleMask::NONE);
const CLIMB: SectionSpec = section("climb", Lift, 2, 0.78, LOW);
const BREAK: SectionSpec = section("breakdown", Hard, 8, 0.95, LOW);
const END: SectionSpec = section("end", Close, 2, 0.75, RoleMask::NONE.with(Chords));
const FULL_ARC: &[SectionSpec] = &[INTRO, RIFF, VOID, CLIMB, BREAK, RIFF, END];
const EXTENDED_ARC: &[SectionSpec] = &[
    INTRO, RIFF, VOID, BREAK, RIFF, VOID, CLIMB, BREAK, RIFF, END,
];

#[derive(Clone, Debug, PartialEq)]
pub struct Published {
    pub guitars: Rigged,
    pub bass: Rigged,
    pub bpm: Bpm,
    pub key: i32,
}

pub fn published(seed: u64) -> Result<Published, Refused> {
    let t = Draw(seed);
    let (lo, hi) = if t.chance(D::Band, 0, 0.5) {
        (84.0, 112.0)
    } else {
        (120.0, 130.0)
    };
    let bpm = t.range(D::Tempo, 0, lo, hi).round() as f32;
    let tuning = t.range(D::Tuning, 0, 3.0, 8.0) as i32;
    let mut spec = THALL;
    spec.form.tempo = (bpm, bpm);
    spec.form.key = (tuning, tuning);
    spec.form.sections = if t.chance(D::Order, 0, 0.45) {
        EXTENDED_ARC
    } else {
        FULL_ARC
    };
    spec.form.archetypes = &[];
    spec.form.pass_evolution = false;
    spec.harmony.progressions = &[];
    spec.harmony.rhythm_bars = &[];
    spec.harmony.modulation = Modulation::None;
    // Fixed tempo, key and section weights make the form seed irrelevant.
    let riff = t.stream("riff");
    let plan = compose::plan(&spec, riff, Some(170.0))?;
    let key = plan.key + 24;
    // Even at 84 BPM the longer arc gives the first riff ten bars.
    let start = plan
        .sections
        .iter()
        .find(|s| s.name == "riff")
        .ok_or_else(|| Refused("missing sample riff".into()))?
        .span
        .from();
    let end = start.plus(Q::bars(8))?;
    let cell = PartSpec {
        masks: if t.chance(D::Cell, 0, 0.5) {
            [0x0c13, 0x3103]
        } else {
            [0x0c33, 0x3313]
        },
        density: 1.0,
        short: 1.0,
        ..spec.voices.bass
    };
    let take = |role, line, patch, takes, seed| -> Result<Rigged, Refused> {
        let mut music = compose::part(
            line,
            role,
            &plan,
            riff,
            spec.voices.counterpoint,
            false,
            None,
        )?;
        // Chugs take only the lowest string. Let the ringing chords keep their stack.
        if role == Chords
            && let Line::Notes(_, voices) = music
        {
            let mut notes: Vec<_> = voices.into_iter().flatten().collect();
            notes.sort_by(|a, b| a.at.cmp(&b.at).then(a.v.pitch.total_cmp(&b.v.pitch)));
            notes.dedup_by(|a, b| {
                a.at == b.at && a.len < Q::sixteenths(1) && b.len < Q::sixteenths(1)
            });
            music = Line::pitched(role, notes)?;
        }
        let player = GuitarPlayer {
            role,
            name: "sample",
            takes,
            guitar: Guitar::with(patch).tuned(key as f32).seed(seed),
        };
        let (part, report) = player.perform(&music, &plan, Out::Strip(Strip::plain(Track::LOW)))?;
        if let Some(miss) = report.missed.first() {
            return refuse(format!("unplayable {role:?} sample: {miss:?}"));
        }
        let Part::Guitars(mut g) = part else {
            return refuse("missing sampled guitar");
        };
        let mut next = None;
        for n in &mut g.notes {
            if n.len < Q::sixteenths(1) {
                let follow = next == Some(n.at);
                n.v.touch = if follow { Touch::Up } else { Touch::Picked };
                n.v.vel = if follow {
                    Vel::pct::<70>()
                } else {
                    Vel::pct::<97>()
                };
                next = Some(n.at.plus(Q::sixteenths(1))?);
            }
        }
        g.notes.retain(|n| start <= n.at && n.at < end);
        for n in &mut g.notes {
            n.len = n.len.min(end.minus(n.at)?);
            n.at = n.at.minus(start)?;
        }
        Ok(Rigged {
            guitar: g.guitar,
            takes,
            spread: 1.0,
            notes: g.notes,
        })
    };
    let mut patch = guitar::THALL.patch;
    patch.double = 0.0;
    let stack = PartSpec {
        figure: Figure::Stack,
        short: 0.78,
        ..cell
    };
    Ok(Published {
        guitars: take(Chords, stack, patch, 2, 11)?,
        bass: take(Bass, cell, guitar::BASSGTR.patch, 1, 17)?,
        bpm: plan.bpm,
        key,
    })
}

#[test]
fn the_published_players_keep_the_tuning_and_fit_the_reel() {
    for seed in 1..=16 {
        let riff = published(seed).unwrap();
        assert!((84.0..=130.0).contains(&riff.bpm.get()));
        assert!((27..32).contains(&riff.key));
        for rig in [&riff.guitars, &riff.bass] {
            assert_eq!(rig.guitar.lowest, dsp::hz(riff.key as f32));
            assert!(!rig.notes.is_empty());
            assert!(rig.notes.windows(2).all(|pair| pair[0].at <= pair[1].at));
            assert!(rig.notes.iter().all(|n| n.at >= Q::ZERO
                && n.len > Q::ZERO
                && n.at.plus(n.len).unwrap() <= Q::bars(8)));
        }
    }
}
