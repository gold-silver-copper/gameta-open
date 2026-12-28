//! The air a kit stands in, as a node: what a kit's pieces do to each
//! other ([`dsp::kitbody`]). It is put after a [`Kit`], takes its six
//! stereo pairs and gives six back, each with the rest of the kit's doing
//! added: the wires' buzz under a kick or a tom on the snare's pair, the
//! heads' ring with their neighbours on the kick's and the toms', a little
//! of the shells and the floor on all three. The hats, the cymbals and the
//! hands come out as they went in.
//!
//! **Hit:** none: it plays no notes.
//!
//! **Ports:** none. What it is (its tuning, how much of each shared
//! behaviour, whether the snare's lever is up, its wires' seed) is its
//! recipe: [`KitAir::of`] reads them off the kit it goes around.
//!
//! **Inputs and outputs:** twelve of each, the kit's own order
//! ([`Kit::output`]): the kick's pair, the snare's, the hats', the toms',
//! the cymbals', the hands'. [`KitAir::around`] wires a kit into one.
//!
//! **Level:** its recipe states the level of a full stroke where it is
//! wired ([`KitAir::full`]: the peak of the kit's kick struck full, as it
//! leaves the kit with its ports at rest; [`KitAir::of`] knows each
//! kit's). The wires' tension is a share of that, so a ghost alone or a
//! passage played softly buzzes less. A kit turned down before it should
//! have its full stroke stated as far down (or it is heard as a kit played
//! softly); put it before any fader.
//!
//! **Class:** an effect: a song made dry leaves it out, and the kit is the
//! kit.
//!
//! **Dormancy:** dormant once its inputs are silent and nothing in the kit
//! moves or is remembered: a few seconds after the kit's last sound.

use super::Outs;
use super::kit::{Kit, KitSound};
use crate::instruments::storm::Group;
use crate::song::{Activity, Class, NoNotes, Node, NodeRef, Prepare, Run, Shape, SongBuilder};
use dsp::kitbody::{Couplings, KitBody, PIECES, Tuning};

/// Its channels in, and out: a pair a group.
const CHANNELS: u16 = 2 * PIECES as u16;

/// The peak of each acoustic kit's kick struck full, as it leaves the kit
/// (the middle of its pair). Measured on each kit's modal kick (a law here
/// holds them to the kits within a quarter).
const STAGE_FULL: f32 = 2.05;
const TIGHT_FULL: f32 = 2.03;
const METAL_FULL: f32 = 2.53;
const GARAGE_FULL: f32 = 2.18;
const STUDIO_FULL: f32 = 2.02;

/// Each acoustic kit's head tunings (`crate::instruments::storm`).
const TIGHT: Tuning = Tuning {
    kick: 58.0,
    snare: 232.0,
    ..Tuning::STAGE
};
const METAL: Tuning = Tuning {
    kick: 44.0,
    snare: 206.0,
    ..Tuning::STAGE
};
const GARAGE: Tuning = Tuning {
    kick: 53.0,
    snare: 162.0,
    ..Tuning::STAGE
};
const STUDIO: Tuning = Tuning {
    kick: 52.0,
    snare: 196.0,
    ..Tuning::STAGE
};

/// A kit's air: what its heads are tuned to, how much its pieces share,
/// whether the snare's wires are on, and the seed their rattle is drawn
/// from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KitAir {
    pub tuning: Tuning,
    pub couplings: Couplings,
    pub snares: bool,
    pub seed: u32,
}

impl KitAir {
    /// The air of an acoustic kit tuned as `tuning` says, its pieces
    /// sharing what a kit's do.
    pub fn new(tuning: Tuning) -> KitAir {
        KitAir {
            tuning,
            couplings: Couplings::KIT,
            snares: true,
            seed: 0x0A_1125,
        }
    }

    /// The air `kit` stands in: each acoustic kit's own head tunings and
    /// riser couplings (garage livelier, metal tighter); around a drum machine
    /// (circuits: no heads, no wires, no shells) nothing is shared.
    pub fn of(kit: &Kit) -> KitAir {
        let air = match kit.preset.sound {
            KitSound::Stage => KitAir::new(Tuning::STAGE).full(STAGE_FULL),
            KitSound::Tight => KitAir::new(TIGHT).full(TIGHT_FULL),
            KitSound::Metal => KitAir {
                couplings: Couplings {
                    sympathy: Couplings::KIT.sympathy * 0.65,
                    common: Couplings::KIT.common * 0.75,
                    ..Couplings::KIT
                },
                ..KitAir::new(METAL)
            }
            .full(METAL_FULL),
            KitSound::Garage => KitAir {
                couplings: Couplings {
                    wires: Couplings::KIT.wires * 1.45,
                    sympathy: Couplings::KIT.sympathy * 1.5,
                    common: Couplings::KIT.common * 1.5,
                    ..Couplings::KIT
                },
                ..KitAir::new(GARAGE)
            }
            .full(GARAGE_FULL),
            KitSound::Studio => KitAir {
                couplings: Couplings {
                    wires: Couplings::KIT.wires * 0.85,
                    sympathy: Couplings::KIT.sympathy * 1.15,
                    common: Couplings::KIT.common * 0.8,
                    ..Couplings::KIT
                },
                ..KitAir::new(STUDIO)
            }
            .full(STUDIO_FULL),
            KitSound::Tr808 | KitSound::Tr909 | KitSound::LowClap | KitSound::DullHat => KitAir {
                couplings: Couplings::NONE,
                snares: false,
                ..KitAir::new(Tuning::STAGE)
            },
        };
        KitAir {
            seed: air.seed ^ kit.seed,
            ..air
        }
    }

    /// The same air around a kit whose every stroke is tuned `semitones`
    /// from its own (a take's tuning): each head as far (one that is no
    /// number moves nothing).
    pub fn tuned(self, semitones: f32) -> KitAir {
        let by = if semitones.is_finite() {
            2f32.powf(semitones.clamp(-24.0, 24.0) / 12.0)
        } else {
            1.0
        };
        let Tuning { kick, snare, toms } = self.tuning;
        KitAir {
            tuning: Tuning {
                kick: kick * by,
                snare: snare * by,
                toms: toms.map(|hz| hz * by),
            },
            ..self
        }
    }

    /// The same air around a kit whose full stroke is `level` where the
    /// air is wired (the peak of its kick struck full): what the wires'
    /// tension is a share of.
    pub fn full(self, level: f32) -> KitAir {
        KitAir {
            couplings: Couplings {
                full: level,
                ..self.couplings
            },
            ..self
        }
    }

    /// Whether anything is shared in it: where nothing is (a drum
    /// machine's), what goes in comes out to the bit, and a song may as
    /// well leave it out.
    pub fn shares(&self) -> bool {
        let c = self.couplings;
        c.wires > 0.0 || c.sympathy > 0.0 || c.common > 0.0
    }

    /// The same air, its pieces sharing as `couplings` says.
    pub fn sharing(self, couplings: Couplings) -> KitAir {
        KitAir { couplings, ..self }
    }

    /// The first of the input pair (and of the output pair) `group` is on:
    /// the kit's own ([`Kit::output`]).
    pub fn pair(group: Group) -> u16 {
        Kit::output(group)
    }

    /// `air` added to `s` around `kit`: each of the kit's six pairs wired
    /// into its own pair of the air. What is heard of the kit from here on
    /// is the air's outputs.
    pub fn around(s: &mut SongBuilder, kit: NodeRef<Kit>, air: KitAir) -> NodeRef<KitAir> {
        let node = s.add(air);
        for group in Group::ALL {
            let o = KitAir::pair(group);
            s.wire(kit.channels(o, o + 1), node.channels(o, o + 1));
        }
        node
    }
}

crate::song::kind!(KitAir {
    hit: NoNotes,
    ports: {},
    shape: |_| Shape {
        audio_in: CHANNELS,
        audio_out: CHANNELS,
        class: Class::Effect,
        ..Shape::default()
    },
    make: |air, prep| AirNode::new(air, prep),
    playable: |_| true,
});

struct AirNode {
    body: KitBody,
    out: Outs<{ 2 * PIECES }>,
}

impl AirNode {
    fn new(air: &KitAir, prep: Prepare) -> AirNode {
        let mut body = KitBody::new(prep.rate as f32, air.tuning, air.seed);
        body.set(air.couplings);
        body.snares(air.snares);
        AirNode {
            body,
            out: Outs::new(),
        }
    }
}

impl Node for AirNode {
    fn reset(&mut self) {
        self.body.still();
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let ins: [&[f32]; 2 * PIECES] = std::array::from_fn(|c| cx.input(c));
        let mut silent = true;
        for i in 0..cx.frames() {
            let at = |c: usize| ins.get(c).and_then(|b| b.get(i)).copied().unwrap_or(0.0);
            let heard: [(f32, f32); PIECES] = std::array::from_fn(|g| (at(2 * g), at(2 * g + 1)));
            silent &= heard.iter().all(|(l, r)| *l == 0.0 && *r == 0.0);
            for (g, (l, r)) in self.body.run_stereo(heard).into_iter().enumerate() {
                self.out.put(2 * g, i, l);
                self.out.put(2 * g + 1, i, r);
            }
        }
        self.out.send(cx);
        if silent && self.body.quiet() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instruments::node::{Drum, KitPreset, Stroke, kit};
    use crate::mixer::{Host, Render, render};
    use crate::song::{Beat, EngineFrame, Kind, Note, NoteId, Q, Song, SongFrame, Tempo, TempoMap};

    const RATE: u32 = 48_000;

    /// 120 bpm from the song's first frame.
    fn map() -> TempoMap {
        let beat = Tempo::hold(120_000).unwrap();
        TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, beat)]).unwrap()
    }

    /// A bar of `preset`'s kit: kicks, a ghost kick, snares, hats and a
    /// tom, in sixteenths. Heard through `air` (its six pairs summed), or
    /// with none, as the kit itself (its own six summed).
    fn bar(preset: KitPreset, air: Option<fn(&Kit) -> KitAir>) -> Song {
        let mut s = SongBuilder::new(map());
        let recipe = Kit::new(preset);
        let k = s.add(recipe);
        let strokes = [
            (0, Drum::Kick, 1.0),
            (2, Drum::Hat, 0.7),
            (3, Drum::Kick, 0.15),
            (4, Drum::Snare, 1.0),
            (6, Drum::Hat, 0.7),
            (8, Drum::HighTom, 0.9),
            (10, Drum::Kick, 0.9),
            (12, Drum::Snare, 0.9),
            (14, Drum::OpenHat, 0.6),
        ];
        for (id, (at, drum, vel)) in strokes.into_iter().enumerate() {
            let note = Note::new(Beat::parts::<4>(at), Beat::parts::<4>(1), Stroke::of(drum));
            s.note(k, note.velocity(vel).id(NoteId(id as u32 + 1)));
        }
        match air {
            Some(air) => {
                let a = KitAir::around(&mut s, k, air(&recipe));
                for o in 0..CHANNELS {
                    s.output(a, o, o % 2);
                }
            }
            None => {
                for o in 0..CHANNELS {
                    s.output(k, o, o % 2);
                }
            }
        }
        s.build().unwrap()
    }

    fn rms(x: &[f32]) -> f32 {
        let power = x.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>();
        (power / x.len().max(1) as f64).sqrt() as f32
    }

    fn same(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
    }

    /// Twelve in, twelve out, no ports, no notes, an effect; and it knows
    /// each kit: the stage kit's and the tight kit's tunings, nothing
    /// shared around a drum machine, every head moved by a take's tuning.
    #[test]
    fn the_air_is_a_pair_a_group_each_way_and_knows_its_kit() {
        let air = KitAir::of(&Kit::new(kit::STAGE));
        let shape = air.shape();
        assert_eq!((shape.audio_in, shape.audio_out), (12, 12));
        assert_eq!(shape.class, Class::Effect);
        assert!(shape.ports.is_empty() && shape.mods.is_empty());
        assert_eq!((shape.latency, shape.tail), (0, 0));
        assert_eq!(air.tuning, Tuning::STAGE);
        assert!(air.shares());
        assert_eq!(
            air.couplings,
            Couplings {
                full: STAGE_FULL,
                ..Couplings::KIT
            }
        );
        let tight = KitAir::of(&Kit::new(kit::TIGHT));
        assert_eq!((tight.tuning.kick, tight.tuning.snare), (58.0, 232.0));
        assert_eq!(
            (
                KitAir::of(&Kit::new(kit::METAL)).tuning.kick,
                KitAir::of(&Kit::new(kit::GARAGE)).tuning.snare,
                KitAir::of(&Kit::new(kit::STUDIO)).tuning.snare,
            ),
            (44.0, 162.0, 196.0)
        );
        for machine in [kit::TR808, kit::TR909] {
            let air = KitAir::of(&Kit::new(machine));
            assert_eq!(air.couplings, Couplings::NONE);
            assert!(!air.snares && !air.shares());
        }
        let up = air.tuned(12.0).tuning;
        assert_eq!(up.kick, 2.0 * Tuning::STAGE.kick);
        assert_eq!(up.toms, Tuning::STAGE.toms.map(|hz| 2.0 * hz));
        assert_eq!(air.tuned(f32::NAN), air);
        assert_ne!(air.seed, KitAir::of(&Kit::new(kit::STAGE).seed(7)).seed);
        for group in Group::ALL {
            assert_eq!(KitAir::pair(group), Kit::output(group));
        }
    }

    /// The air knows how loud its kit is: the full stroke it states for
    /// each acoustic kit is the peak of that kit's kick struck full (the
    /// middle of its pair), within a quarter.
    #[test]
    fn the_air_states_its_kits_full_stroke() {
        let peak_of = |preset: KitPreset, drum: Drum| {
            let mut s = SongBuilder::new(map());
            let k = s.add(Kit::new(preset));
            let note = Note::new(Beat::ZERO, Beat::parts::<4>(1), Stroke::of(drum));
            s.note(k, note.velocity(1.0).id(NoteId(1)));
            let o = Kit::output(drum.group());
            s.output(k, o, 0);
            s.output(k, o + 1, 1);
            let heard = render(&s.build().unwrap(), RATE as usize, 2).unwrap();
            let (frames, _) = heard.as_chunks::<2>();
            frames
                .iter()
                .fold(0.0f32, |m, [l, r]| m.max((0.5 * (l + r)).abs()))
        };
        let kits = [
            (kit::STAGE, STAGE_FULL),
            (kit::TIGHT, TIGHT_FULL),
            (kit::METAL, METAL_FULL),
            (kit::GARAGE, GARAGE_FULL),
            (kit::STUDIO, STUDIO_FULL),
        ];
        let peaks = kits.map(|(preset, _)| {
            [Drum::Kick, Drum::Snare, Drum::HighTom].map(|drum| peak_of(preset, drum))
        });
        for ((preset, stated), [kick, ..]) in kits.into_iter().zip(peaks) {
            assert_eq!(KitAir::of(&Kit::new(preset)).couplings.full, stated);
            assert!(
                stated > 0.8 * kick && stated < 1.25 * kick,
                "{}: full stated {stated}; kick, snare and tom of each kit peak {peaks:?}",
                preset.name
            );
        }
    }

    /// A kit in its air is the kit with a little added: what is heard is
    /// finite, differs from the kit alone, and by far less than the kit is
    /// loud (the addition is 20 dB and more under it); played twice it is
    /// the same, bit for bit.
    #[test]
    fn a_kit_in_its_air_is_the_kit_with_a_little_added() {
        for preset in [kit::STAGE, kit::TIGHT, kit::METAL, kit::GARAGE, kit::STUDIO] {
            let frames = 3 * RATE as usize;
            let alone = render(&bar(preset, None), frames, 2).unwrap();
            let song = bar(preset, Some(KitAir::of));
            let aired = render(&song, frames, 2).unwrap();
            assert!(aired.iter().all(|v| v.is_finite()));
            let added: Vec<f32> = aired.iter().zip(&alone).map(|(a, b)| a - b).collect();
            let (added, kit) = (rms(&added), rms(&alone));
            assert!(
                added > 1e-4 * kit && added < 0.1 * kit,
                "{}: {added} added to {kit}",
                preset.name
            );
            assert!(same(&render(&song, frames, 2).unwrap(), &aired));
        }
    }

    /// What a stroke that is on no head leaves in the air is 55 dB and more under it:
    /// a kit of which only those are struck may stand in none. (A kick's and a
    /// timpani's are not.)
    #[test]
    fn a_stroke_on_no_head_hardly_moves_the_air() {
        let frames = 3 * RATE as usize;
        let left = |preset: KitPreset, drum: Drum| {
            let song = |air: bool| {
                let mut s = SongBuilder::new(map());
                let recipe = Kit::new(preset);
                let k = s.add(recipe);
                for at in 0..8 {
                    let long = Beat::parts::<4>(1);
                    let note = Note::new(Beat::parts::<4>(at), long, Stroke::of(drum));
                    s.note(k, note.velocity(1.0).id(NoteId(at as u32 + 1)));
                }
                let a = air.then(|| KitAir::around(&mut s, k, KitAir::of(&recipe)));
                for o in 0..CHANNELS {
                    match a {
                        Some(a) => s.output(a, o, o % 2),
                        None => s.output(k, o, o % 2),
                    }
                }
                render(&s.build().unwrap(), frames, 2).unwrap()
            };
            let (alone, aired) = (song(false), song(true));
            let added: Vec<f32> = aired.iter().zip(&alone).map(|(a, b)| a - b).collect();
            20.0 * (rms(&added) / rms(&alone)).log10()
        };
        for preset in [kit::STAGE, kit::TIGHT, kit::METAL, kit::GARAGE, kit::STUDIO] {
            for drum in [
                Drum::Hat,
                Drum::OpenHat,
                Drum::Ride,
                Drum::Crash,
                Drum::China,
                Drum::Cowbell,
                Drum::Agogo,
                Drum::Clap,
            ] {
                let left = left(preset, drum);
                assert!(left < -55.0, "{} {drum:?}: {left:.1} dB", preset.name);
            }
            for drum in [Drum::Kick, Drum::Timpani] {
                let left = left(preset, drum);
                assert!(left > -55.0, "{} {drum:?}: {left:.1} dB", preset.name);
            }
        }
    }

    /// Air in which nothing is shared is no sound at all: the kit comes
    /// out of it bit for bit; and so does a drum machine out of its own.
    #[test]
    fn air_that_shares_nothing_is_the_kit_to_the_bit() {
        let frames = 2 * RATE as usize;
        let none: fn(&Kit) -> KitAir = |k| KitAir::of(k).sharing(Couplings::NONE);
        let alone = render(&bar(kit::STAGE, None), frames, 2).unwrap();
        assert!(same(
            &render(&bar(kit::STAGE, Some(none)), frames, 2).unwrap(),
            &alone
        ));
        for machine in [kit::TR808, kit::TR909] {
            let alone = render(&bar(machine, None), frames, 2).unwrap();
            let aired = render(&bar(machine, Some(KitAir::of)), frames, 2).unwrap();
            assert!(same(&aired, &alone), "{}", machine.name);
        }
    }

    /// A song made dry leaves the air out: it is the kit's own dry song.
    #[test]
    fn a_dry_song_leaves_the_air_out() {
        let frames = 2 * RATE as usize;
        let dry = bar(kit::STAGE, Some(KitAir::of)).dry().unwrap();
        let alone = bar(kit::STAGE, None).dry().unwrap();
        assert!(same(
            &render(&dry, frames, 2).unwrap(),
            &render(&alone, frames, 2).unwrap()
        ));
    }

    /// What every node keeps: however the caller cuts time it sounds the
    /// same; a seek back to the start is the song played fresh (a reset in
    /// place); and stepping it allocates nothing.
    #[test]
    fn the_air_keeps_a_nodes_laws() {
        let song = bar(kit::STAGE, Some(KitAir::of));
        let frames = (2 * RATE as usize).div_ceil(Q) * Q;
        let whole = render(&song, frames, 2).unwrap();
        for size in [1usize, 199, 1000] {
            let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
            host.seek_at(&song, EngineFrame(0), SongFrame(0)).unwrap();
            let mut r = Render::new(engine);
            let mut out = vec![0.0; frames * 2];
            for chunk in out.chunks_mut(size * 2) {
                r.pull(chunk, 2);
            }
            assert!(same(&out, &whole), "caller buffer {size}");
        }
        let (mut host, engine) = Host::new(&crate::mixer::Config::default()).unwrap();
        host.seek_at(&song, EngineFrame(0), SongFrame(0)).unwrap();
        let mut r = Render::new(engine);
        let third = (frames / 3 / Q) * Q;
        let mut first = vec![0.0; third * 2];
        r.pull(&mut first, 2);
        host.seek_at(&song, EngineFrame(third as u64), SongFrame(0))
            .unwrap();
        let mut again = vec![0.0; frames * 2];
        let (warm, rest) = again.split_at_mut(2 * Q);
        r.pull(warm, 2);
        let before = assert_no_alloc::violation_count();
        assert_no_alloc::assert_no_alloc(|| r.pull(rest, 2));
        assert_eq!(
            assert_no_alloc::violation_count(),
            before,
            "allocated or freed while the engine stepped"
        );
        assert!(
            same(&again, &whole),
            "a seek to the start is the song fresh"
        );
    }

    /// It ends: within six seconds of the kit's last sound nothing comes
    /// out of the air at all, exactly.
    #[test]
    fn the_air_comes_to_rest_after_the_kit() {
        let frames = 18 * RATE as usize;
        let aired = render(&bar(kit::TIGHT, Some(KitAir::of)), frames, 2).unwrap();
        let alone = render(&bar(kit::TIGHT, None), frames, 2).unwrap();
        let last = |x: &[f32]| x.iter().rposition(|v| *v != 0.0).unwrap_or(0) / 2;
        let (air_ends, kit_ends) = (last(&aired), last(&alone));
        assert!(kit_ends > RATE as usize, "the kit ends at {kit_ends}");
        assert!(
            air_ends <= kit_ends + 6 * RATE as usize && air_ends + (RATE as usize) < frames,
            "the air sounds to frame {air_ends}, the kit to {kit_ends}"
        );
    }
}
