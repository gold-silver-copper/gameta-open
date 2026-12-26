//! A room the band stands in, as a node: one mono input a player, the
//! pair of microphones out.
//!
//! The other rooms here are sends: every part has more or less of one
//! reverb. This one is [`dsp::space::Space`]: a box of air with six
//! surfaces, a player at a place for each input and two microphones, each
//! player heard directly (later and quieter by its distance), by way of the
//! surfaces (the image method, up to two reflections) and through the
//! room's tail. The recipe says where everyone stands; the node has as many
//! inputs as there are places.
//!
//! ```text
//! let stage = s.add(Stage::live(vec![[2.2, 3.2, 1.0], [3.8, 3.2, 1.0]]));
//! s.audio(drums, 0, stage, 0);
//! s.audio(drums, 1, stage, 0); // both sides of a strip into one input: summed
//! s.audio(lead, 0, stage, 1);
//! s.wire(stage.pair(), room_return.pair());
//! ```
//!
//! Its three ports are the levels of the three things a microphone hears,
//! each a plain factor moved a sample at a time: `DIRECT`, `EARLY` and
//! `LATE`. With all three at 1 the output is what the pair hears, and can be
//! a part's whole sound. With `DIRECT` at 0 it is the room without the
//! players themselves: what goes under a dry strip that stands for the
//! direct sound (mixed with the direct sound as the pair hears it, later by
//! the distance, a dry strip is a comb). For that use, [`Stage::even`] takes
//! the distance out of each player's level: every input is raised by its
//! player's distance from the pair, so each player's direct sound would be
//! as loud at the pair as it was played, and the reflections and the tail
//! stand to the dry strip as they stand to the direct sound in the room.
//!
//! In a dry song ([`crate::song::Song::dry`]) the room is left out: every input
//! goes to both outputs as it came. Fed from sends, which a dry song leaves
//! silent, that is silence, as the other rooms' returns are.

use dsp::space::{LEAST, MOST_SOURCES, Mic, Room, Space};
use crate::song::{
    Activity, Class, Gain, Kind, ModSpec, NoNotes, Node, Port, PortSpec, Prepare, Q, Rate, Read,
    Role, Run, Scope, Shape, Unit,
};

/// A room, a pair of microphones and where each player stands: the node
/// has one mono input for each of `places` (at most
/// [`dsp::space::MOST_SOURCES`]; more are not heard) and two outputs, the
/// left microphone and the right.
#[derive(Debug, Clone, PartialEq)]
pub struct Stage {
    pub room: Room,
    /// The left microphone and the right.
    pub mics: [Mic; 2],
    /// Where each input's player stands (m from the room's left, back and
    /// bottom corner).
    pub places: Vec<[f32; 3]>,
    /// How many surfaces a path is followed through (0 to 2): 2 is the
    /// whole room, 1 costs about a third as much over the tail.
    pub order: u8,
    /// Whether each input is raised by its player's distance from the pair
    /// (see the module's words): for a room under dry strips.
    pub even: bool,
}

impl Stage {
    /// How much of the players themselves is heard (1: as the pair hears
    /// them; 0: the room without them).
    pub const DIRECT: Port<Stage, Gain> = Port::new(0);
    /// How much of the first reflections.
    pub const EARLY: Port<Stage, Gain> = Port::new(1);
    /// How much of the room's tail.
    pub const LATE: Port<Stage, Gain> = Port::new(2);

    /// A studio's live room ([`Room::LIVE`], 6 by 5 by 3 m) with a spaced
    /// pair 0.4 m apart a metre from the wall behind it, and a player at
    /// each of `places`.
    pub fn live(places: Vec<[f32; 3]>) -> Stage {
        Stage {
            room: Room::LIVE,
            mics: Mic::spaced([3.0, 1.0, 1.6], 0.4),
            places,
            order: 2,
            even: false,
        }
    }

    /// The same with the distance taken out of each player's level.
    pub fn even(self) -> Stage {
        Stage { even: true, ..self }
    }

    /// How many players it has inputs for.
    pub fn players(&self) -> usize {
        self.places.len().min(MOST_SOURCES)
    }

    /// What each input is raised by: its player's distance from the middle
    /// of the pair (never under the least distance) where the stage is
    /// even, else 1.
    fn trims(&self) -> [f32; MOST_SOURCES] {
        let mut trims = [1.0; MOST_SOURCES];
        if !self.even {
            return trims;
        }
        let room = self.room.held();
        let [w, d, h] = room.size;
        let hold = |p: f32, side: f32| {
            if p.is_finite() {
                p.clamp(0.0, side)
            } else {
                0.5 * side
            }
        };
        let held = |[x, y, z]: [f32; 3]| [hold(x, w), hold(y, d), hold(z, h)];
        let [left, right] = self.mics.map(|mic| held(mic.at));
        for (trim, place) in trims.iter_mut().zip(&self.places) {
            let far = held(*place)
                .iter()
                .zip(left.iter().zip(right))
                .map(|(p, (l, r))| (p - 0.5 * (l + r)).powi(2))
                .sum::<f32>()
                .sqrt();
            *trim = far.max(LEAST);
        }
        trims
    }
}

/// A level port: a plain factor, moved a sample at a time.
const fn level(name: &'static str) -> PortSpec {
    PortSpec {
        name,
        unit: <Gain as Unit>::NAME,
        scope: Scope::Node,
        rate: Rate::Audio,
        read: Read::Always,
        lo: 0.0,
        hi: 4.0,
        default: 1.0,
        dry_default: 1.0,
        roles: &[Role::Space],
        word: "",
        says: "",
        least: 0.0,
        habit: "",
    }
}

impl Kind for Stage {
    type Hit = NoNotes;
    const PORTS: &'static [PortSpec] = &[level("DIRECT"), level("EARLY"), level("LATE")];
    const MODS: &'static [ModSpec] = &[];

    fn shape(&self) -> Shape {
        Shape {
            audio_in: self.players() as u16,
            audio_out: 2,
            class: Class::Effect,
            ..Shape::default()
        }
    }

    fn make(&self, prep: Prepare) -> Box<dyn Node> {
        let order = usize::from(self.order);
        Box::new(Standing {
            space: Space::new(prep.rate as f32, self.room, self.mics, &self.places, order),
            trims: self.trims(),
            players: self.players(),
        })
    }

    /// Left out of a dry song: every input to both outputs, as it came.
    fn bypass(&self, _prep: Prepare) -> Option<Box<dyn Node>> {
        Some(Box::new(Unplaced {
            players: self.players(),
        }))
    }

    fn playable(_: &NoNotes) -> bool {
        true
    }
}

/// The running node: the room, and what each input is raised by.
struct Standing {
    space: Space,
    trims: [f32; MOST_SOURCES],
    players: usize,
}

impl Node for Standing {
    fn reset(&mut self) {
        self.space.reset();
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames().min(Q);
        let players = self.players;
        let mut ins: [&[f32]; MOST_SOURCES] = [&[]; MOST_SOURCES];
        for (k, slot) in ins.iter_mut().enumerate().take(players) {
            *slot = cx.input(k);
        }
        let (direct, early, late) = (
            cx.value(Stage::DIRECT),
            cx.value(Stage::EARLY),
            cx.value(Stage::LATE),
        );
        // (The tail's wander is a function of the engine's frame: a node
        // that slept wakes where one that never slept is.)
        self.space.clock(cx.now().0);
        let mut out = [[0.0f32; Q]; 2];
        let [left, right] = &mut out;
        for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).take(n).enumerate() {
            let mut x = [0.0f32; MOST_SOURCES];
            for ((v, input), trim) in x.iter_mut().zip(&ins).zip(self.trims).take(players) {
                *v = trim * input.get(i).copied().unwrap_or(0.0);
            }
            let heard = self.space.heard(x.get(..players).unwrap_or(&[]));
            let (d, e, t) = (direct.at(i), early.at(i), late.at(i));
            let [dl, dr] = heard.direct;
            let [el, er] = heard.early;
            let [tl, tr] = heard.late;
            *l = d * dl + e * el + t * tl;
            *r = d * dr + e * er + t * tr;
        }
        for (c, side) in out.iter().enumerate() {
            for (o, v) in cx.output(c).iter_mut().zip(side) {
                *o = *v;
            }
        }
        if self.space.quiet() {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

/// The stage left out: every input to both outputs.
struct Unplaced {
    players: usize,
}

impl Node for Unplaced {
    fn reset(&mut self) {}

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let mut sum = [0.0f32; Q];
        for k in 0..self.players {
            for (s, x) in sum.iter_mut().zip(cx.input(k)) {
                *s += *x;
            }
        }
        for c in 0..2 {
            for (o, s) in cx.output(c).iter_mut().zip(sum) {
                *o = s;
            }
        }
        if sum.iter().all(|s| *s == 0.0) {
            Activity::Dormant
        } else {
            Activity::Advance
        }
    }
}

#[cfg(test)]
mod tests {
    //! The stage's laws: the node is the room, its ports are the three
    //! things heard, a dry song leaves it out, and silence lets it sleep.

    use super::*;
    use dsp::space::Heard;
    use crate::mixer::render;
    use crate::song::{Beat, Curve, NodeRef, Song, SongBuilder, SongFrame, Tempo, TempoMap};

    const RATE: u32 = 48_000;
    const PLACES: [[f32; 3]; 3] = [[2.2, 3.2, 1.0], [3.8, 3.2, 1.0], [1.0, 4.4, 1.5]];

    /// What player `c` plays on engine frame `t`: noise for the first
    /// `SOUNDING` frames, a function of the frame alone, then nothing.
    fn played(t: u64, c: usize) -> f32 {
        if t >= SOUNDING {
            return 0.0;
        }
        let mut x =
            t.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (c as u64).wrapping_mul(0xD1B5_4A32_D192_ED03);
        x ^= x >> 29;
        x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x ^= x >> 32;
        ((x >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 0.8
    }
    const SOUNDING: u64 = 6_000;

    /// A band: [`played`] on as many outputs as it has players.
    #[derive(Debug, Clone, PartialEq)]
    struct Band(u16);
    crate::song::kind!(Band {
        hit: NoNotes,
        ports: {},
        shape: |b| Shape {
            audio_out: b.0,
            ..Shape::default()
        },
        make: |b, _| Playing(usize::from(b.0)),
        playable: |_| true,
    });
    struct Playing(usize);
    impl Node for Playing {
        fn reset(&mut self) {}
        fn run(&mut self, cx: &mut Run<'_>) -> Activity {
            let now = cx.now().0;
            for c in 0..self.0 {
                for (i, o) in cx.output(c).iter_mut().enumerate() {
                    *o = played(now + i as u64, c);
                }
            }
            Activity::Advance
        }
    }

    fn builder() -> SongBuilder {
        let tempo = Tempo::hold(120_000).unwrap();
        let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, tempo)]);
        SongBuilder::new(map.unwrap())
    }

    /// A band of three, each into its own input of `stage`, the stage out.
    fn staged(stage: Stage) -> (SongBuilder, NodeRef<Stage>) {
        let mut s = builder();
        let band = s.add(Band(3));
        let node = s.add(stage);
        for k in 0..3 {
            s.audio(band, k, node, k);
        }
        s.output_pair(node.pair(), [0, 1]);
        (s, node)
    }

    fn rendered(song: &Song, frames: usize) -> Vec<[f32; 2]> {
        let out = render(song, frames, 2).unwrap();
        out.chunks(2).map(|f| [f[0], f[1]]).collect()
    }

    /// The room driven directly over what the band plays, each player's
    /// input raised by `trims`: what it hears, in its three parts.
    fn direct(stage: &Stage, trims: [f32; 3], frames: usize) -> Vec<Heard> {
        let mut space = Space::new(
            RATE as f32,
            stage.room,
            stage.mics,
            &stage.places,
            usize::from(stage.order),
        );
        (0..frames as u64)
            .map(|t| {
                let x: [f32; 3] = std::array::from_fn(|c| trims[c] * played(t, c));
                space.heard(&x)
            })
            .collect()
    }

    /// "With all three at 1 the output is what the pair hears": the node
    /// renders what the room gives, bit for bit, and has an input a place.
    #[test]
    fn a_stage_is_the_room_with_an_input_a_player() {
        let stage = Stage::live(PLACES.to_vec());
        assert_eq!((stage.shape().audio_in, stage.shape().audio_out), (3, 2));
        let frames = 40 * Q;
        let (s, _) = staged(stage.clone());
        let got = rendered(&s.build().unwrap(), frames);
        let wanted = direct(&stage, [1.0; 3], frames);
        assert!(got.iter().any(|y| y[0] != 0.0 && y[1] != 0.0));
        for (i, (got, wanted)) in got.iter().zip(&wanted).enumerate() {
            assert_eq!(*got, wanted.all(), "frame {i}");
        }
    }

    /// "Its three ports are the levels of the three things a microphone
    /// hears": each alone gives that part, at the level set.
    #[test]
    fn a_stages_ports_are_the_direct_sound_the_reflections_and_the_tail() {
        let stage = Stage::live(PLACES.to_vec());
        let frames = 60 * Q;
        let wanted = direct(&stage, [1.0; 3], frames);
        type Part = fn(&Heard) -> [f32; 2];
        let parts: [(Part, [f32; 3]); 3] = [
            (|h| h.direct, [0.5, 0.0, 0.0]),
            (|h| h.early, [0.0, 2.0, 0.0]),
            (|h| h.late, [0.0, 0.0, 1.5]),
        ];
        for (part, [d, e, t]) in parts {
            let (mut s, node) = staged(stage.clone());
            s.bind(node, Stage::DIRECT, Curve::constant(d));
            s.bind(node, Stage::EARLY, Curve::constant(e));
            s.bind(node, Stage::LATE, Curve::constant(t));
            let got = rendered(&s.build().unwrap(), frames);
            let level = d + e + t;
            assert!(got.iter().any(|y| y[0] != 0.0));
            for (i, (got, wanted)) in got.iter().zip(&wanted).enumerate() {
                let [l, r] = part(wanted);
                assert_eq!(*got, [level * l, level * r], "frame {i}");
            }
        }
    }

    /// "Every input is raised by its player's distance from the pair, so
    /// each player's direct sound would be as loud at the pair as it was
    /// played."
    #[test]
    fn an_even_stage_takes_the_distance_out_of_each_players_level() {
        let stage = Stage::live(PLACES.to_vec()).even();
        let middle = [3.0, 1.0, 1.6];
        let trims = PLACES.map(|p| {
            let squares = p.iter().zip(middle).map(|(a, b)| (a - b).powi(2));
            squares.sum::<f32>().sqrt()
        });
        assert!(trims.iter().all(|t| *t > 2.0 && *t < 5.0));
        let frames = 40 * Q;
        let (s, _) = staged(stage.clone());
        let got = rendered(&s.build().unwrap(), frames);
        let wanted = direct(&stage, trims, frames);
        let loudest = got.iter().fold(0.0f32, |m, y| m.max(y[0].abs()));
        for (i, (got, wanted)) in got.iter().zip(&wanted).enumerate() {
            let [l, r] = wanted.all();
            let off = (got[0] - l).abs().max((got[1] - r).abs());
            assert!(off <= 1e-5 * loudest, "frame {i}: {off} of {loudest}");
        }
        // One player alone, a click: its direct sound is as loud at the
        // pair as it was played, within what standing off the middle line
        // and reading between samples make of it.
        let mut space = Space::new(RATE as f32, stage.room, stage.mics, &PLACES[..1], 2);
        let heard: Vec<Heard> = (0..2000)
            .map(|t| space.heard(&[if t == 0 { trims[0] } else { 0.0 }]))
            .collect();
        let energy: f32 = heard.iter().map(|h| h.direct[0].powi(2)).sum();
        assert!((0.55..1.2).contains(&energy), "{energy}");
    }

    /// "In a dry song the room is left out: every input goes to both
    /// outputs as it came."
    #[test]
    fn a_dry_song_leaves_the_stage_out() {
        let (s, _) = staged(Stage::live(PLACES.to_vec()));
        let frames = 20 * Q;
        let got = rendered(&s.build().unwrap().dry().unwrap(), frames);
        for (t, got) in got.iter().enumerate() {
            let sum: f32 = (0..3).map(|c| played(t as u64, c)).sum();
            assert_eq!(*got, [sum, sum], "frame {t}");
        }
    }

    /// Once the band stops, the room rings out and is silent exactly; and
    /// the same song renders the same.
    #[test]
    fn a_stage_rings_out_to_silence_and_renders_the_same_twice() {
        let (s, _) = staged(Stage::live(PLACES.to_vec()));
        let song = s.build().unwrap();
        let frames = 3 * RATE as usize;
        let got = rendered(&song, frames);
        assert!(got[..8000].iter().any(|y| y[0] != 0.0));
        assert!(got[frames - 4800..].iter().all(|y| *y == [0.0, 0.0]));
        assert!(got == rendered(&song, frames));
    }

    /// A band of one through a desk: its strip sent to the room at -6 dB,
    /// standing at `place`, on a desk with a stage for `places` (none: the
    /// plain desk) whose reverb rings `decay` seconds.
    fn desked(place: Option<[f32; 3]>, places: Option<&[[f32; 3]]>, decay: f32) -> Vec<[f32; 2]> {
        use crate::fx::desk::{Desk, Space, Staged, Track};
        let mut s = builder();
        let band = s.add(Band(1));
        let space = Space {
            decay,
            ..Space::PLAIN
        };
        let settings = dsp::MasterSettings::BAND;
        let desk = match places {
            Some(places) => Desk::staged(&mut s, space, settings, Staged::live(), places, Some(300.0)),
            None => Desk::with_master(&mut s, space, settings),
        };
        let track = Track {
            room: Some(-6.0),
            place,
            ..Track::PLAIN
        };
        desk.track(&mut s, band.channels(0, 0), track);
        rendered(&s.build().unwrap(), 200 * Q)
    }

    /// "A strip with a place sends to its player in the room, not to the
    /// reverb": on a desk with a stage, what a placed strip's send comes
    /// back as does not depend on the reverb at all, and is not what the
    /// reverb gives; a strip with no place there is sent to the reverb as
    /// on any desk.
    #[test]
    fn a_desks_stage_takes_the_sends_of_the_strips_that_have_a_place() {
        let at = PLACES[0];
        let placed = desked(Some(at), Some(&PLACES), 1.0);
        assert!(placed == desked(Some(at), Some(&PLACES), 4.0));
        let plain = desked(None, None, 1.0);
        assert!(placed != plain);
        assert!(plain != desked(None, None, 4.0));
        assert!(plain == desked(None, Some(&PLACES), 1.0));
        // (A place the stage has no player at is left to the reverb.)
        assert!(plain == desked(Some([1.0, 1.0, 1.0]), Some(&PLACES), 1.0));
    }

    /// "With no places it is the desk `with_master` makes, node for node",
    /// and a place on a desk with no stage says nothing.
    #[test]
    fn a_desk_with_no_stage_or_no_places_is_the_plain_desk() {
        let plain = desked(None, None, 2.0);
        assert!(plain.iter().any(|y| y[0] != 0.0));
        assert!(plain == desked(None, Some(&[]), 2.0));
        assert!(plain == desked(Some(PLACES[0]), None, 2.0));
        assert!(plain == desked(Some(PLACES[0]), Some(&[]), 2.0));
    }
}
