//! The drummers as bodies: two arms, two feet, and sticks that take time to
//! travel.
//!
//! A break as it is written is a list of strokes on a sixteenth grid: which
//! drum, how loud, how late. Nothing in that list knows that somebody has
//! to play it. Here somebody does. A [`Drummer`] sits at a kit laid out in
//! space ([`place`]), reads a passage ([`Stroke`]s at a [`Clock`]'s tempo)
//! and, before playing a note, plans it: which limb takes each stroke, by
//! the cheapest way through the whole passage that a body can play (the
//! same shape of search as a cellist's fingering). A limb is in one place
//! at a time; a stick needs time to come back up, more to come up high,
//! and time to cross the kit; a hand can let a stroke bounce once; the
//! leading hand keeps the time and the other takes the ghosts.
//!
//! Then the body plays it ([`Drummer::perform`]), and what comes out is
//! what a body does to the page:
//!
//! - what cannot be played at the tempo is left out, the least stroke
//!   first (a ghost before a hat, a hat before a kick, never the backbeat),
//!   and reported ([`Dropped`]);
//! - loudness follows the stick: a stroke is as loud as the height there
//!   was time to raise it to, a rebound is lower than the stroke it bounces
//!   off, the weak hand is a little under the leading one;
//! - timing follows the motion: a far reach lands a hair late, two hands
//!   on one drum land a flam apart, the weak hand drags, each drummer
//!   leans on the sixteenths of the beat and lays the backbeat back in a
//!   way of his own;
//! - where the weak hand has time and the drummer likes to, it adds
//!   ghosts between the written strokes, some of them doubled into a drag;
//! - over a long fast passage the limbs tire: slower, softer, later.
//!
//! One drummer plays a passage the same way twice; two drummers (two
//! seeds) do not play it alike.
//!
//! The figures are a drummer's where they are known and guesses where the
//! comment says so. Everything is in seconds and metres.

pub use instruments::node::Drum;
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

/// The shortest time between two wrist strokes of one hand, fresh
/// (seconds): eight a second a hand, sixteen for the pair, the top of what
/// good players reach in a short burst of single strokes (12 to 16 a
/// second).
pub const HAND_BURST: f64 = 1.0 / 8.0;
/// The same once the hands are tired: six a second a hand, twelve for the
/// pair, what the same players hold for a long passage.
pub const HAND_SUSTAINED: f64 = 1.0 / 6.0;
/// The shortest time between two strokes of one foot on a pedal, fresh
/// (seconds): ten a second, the top of a burst on a single pedal (8 to 10).
pub const FOOT_BURST: f64 = 1.0 / 10.0;
/// The same once the legs are tired: seven a second (a guess: under the
/// burst's lower figure).
pub const FOOT_SUSTAINED: f64 = 1.0 / 7.0;
/// How soon after a stroke its rebound can be played by the same hand
/// (seconds): the second stroke of a double. The wrist is that much
/// longer coming round after it, so a fresh pair of hands rolls in doubles
/// to about 19 strokes a second. (A guess, set by that: the fastest open
/// rolls are near 20.)
pub const HAND_BOUNCE: f64 = 0.030;
/// The same for a foot: the second stroke of a heel-toe double. (A guess,
/// set so that one foot plays two kicks a sixteenth apart to about 165
/// beats a minute; it keeps a run of sixteenths only to 150.)
pub const FOOT_BOUNCE: f64 = 0.090;
/// How loud a rebound can be, as a share of the stroke it bounces off.
/// (A guess: a rebound is always the lower of the two.)
pub const REBOUND: f64 = 0.7;
/// How high the stick's tip is raised for the loudest stroke (metres):
/// 30 to 40 cm for a full accent. A stroke's loudness goes as the square
/// root of its height, so a ghost (loudness 0.3) is raised 3 cm.
pub const ACCENT_HEIGHT: f64 = 0.35;
/// How fast a stick's tip is raised (metres a second). (A guess, set so
/// that a plain stroke, 18 cm, takes an eighth of a second in all: the
/// pace of a burst of single strokes.)
pub const LIFT: f64 = 2.0;
/// How long a stick takes to turn round at the head before it rises
/// (seconds). (A guess, with [`LIFT`].)
pub const TURN: f64 = 0.045;
/// How long a pedal's beater takes to turn round, and how much longer the
/// loudest kick needs to be swung than the softest (seconds). (Guesses,
/// set so that the second kick of a double a tenth of a second after the
/// first comes out at four fifths of a full one.)
pub const FOOT_TURN: f64 = 0.050;
pub const FOOT_SWING: f64 = 0.080;
/// How fast a stick's tip crosses the kit from one piece to another
/// (metres a second, start to stop), and how long it takes to settle over
/// the piece it arrives at (seconds). (Guesses: a fill down the toms in
/// sixteenths is played to about 200 beats a minute.)
pub const STICK_SPEED: f64 = 6.0;
pub const SETTLE: f64 = 0.020;
/// Where a shoulder is: this far to its side of the seat, and this high
/// (metres); and how far a stick's tip reaches from it. (A seated player
/// of middling build.)
pub const SHOULDER: [f64; 3] = [0.20, 0.0, 1.05];
pub const REACH: f64 = 0.95;
/// How far the weak hand may be to the leading side of the leading hand
/// before the arms are in each other's way (metres): the leading hand on
/// the hat over the weak one on the snare is how a kit is played.
pub const CROSSED: f64 = 0.40;
/// How near a kick a closed hat may be written (seconds) before the weak
/// foot has no time to leave the hat's pedal for the second pedal and be
/// back: nearer than this, that foot stays on the hat. (A guess.)
pub const HAT_FOOT: f64 = 0.25;
/// How far ahead of the main stroke a flam's grace note lands (seconds):
/// 20 to 40 ms by the books; the near end, so that it stays inside
/// [`LATE_BOUND`].
pub const FLAM: f64 = 0.022;
/// Nothing written lands further than this from where it was written
/// (seconds), whatever the body does to it.
pub const LATE_BOUND: f64 = 0.025;
/// How late the furthest, tightest reach lands (seconds). (A guess.)
pub const REACH_LATE: f64 = 0.008;
/// How much later, and how much softer (a share), a tired limb plays.
/// (Guesses.)
pub const TIRED_LATE: f64 = 0.004;
pub const TIRED_LOUD: f64 = 0.15;
/// How fast tiredness leaves a limb at rest (seconds, to fall to 1/e), and
/// how much work a pair of hands and a pair of feet hold before they are
/// tired through, in strokes (a plain stroke is about 0.7 of one). Half of
/// it is carried without tiring at all. (Guesses, set so that a rock beat
/// at 120 tires nobody, and sixteenths at 200 tire a middling player's
/// hands most of the way in a quarter of a minute.)
pub const RECOVER: f64 = 10.0;
pub const HAND_STAMINA: f64 = 100.0;
pub const FOOT_STAMINA: f64 = 70.0;
/// How long a limb is remembered to have been somewhere (seconds): after
/// this long at rest it is over no piece in particular.
pub const HORIZON: f64 = 0.40;
/// A stroke this loud or louder is an accent; this soft or softer, a
/// ghost.
pub const ACCENT: f64 = 0.8;
pub const GHOST: f64 = 0.35;

/// A stroke as it is written: its sixteenth of the passage, the piece, how
/// loud (0 to 1), and how many eighths of a sixteenth off its sixteenth.
/// (The break's own `Hit`, field for field.)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub step: i64,
    pub piece: Drum,
    pub loud: f64,
    pub late: i64,
}

/// What turns sixteenths into seconds: the tempo (beats a minute) and the
/// swing (percent of a pair of sixteenths the first takes; 50 is straight).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub bpm: f64,
    pub swing: f64,
}

impl Clock {
    /// A straight clock at `bpm`.
    pub fn straight(bpm: f64) -> Clock {
        Clock { bpm, swing: 50.0 }
    }

    /// A sixteenth (seconds).
    pub fn sixteenth(self) -> f64 {
        15.0 / self.bpm.max(1.0)
    }

    /// When a stroke written on `step`, `late` eighths of a sixteenth off
    /// it, is due (seconds from the passage's start): an odd sixteenth late
    /// by the swing.
    pub fn at(self, step: i64, late: i64) -> f64 {
        let swung = if step.rem_euclid(2) == 1 {
            2.0 * (self.swing - 50.0) / 100.0
        } else {
            0.0
        };
        (step as f64 + late as f64 / 8.0 + swung) * self.sixteenth()
    }
}

/// A side of the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Right,
    Left,
}

/// A limb.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limb {
    RightHand,
    LeftHand,
    RightFoot,
    LeftFoot,
}

impl Limb {
    pub const ALL: [Limb; 4] = [
        Limb::RightHand,
        Limb::LeftHand,
        Limb::RightFoot,
        Limb::LeftFoot,
    ];

    /// Whether it is a foot.
    pub fn foot(self) -> bool {
        matches!(self, Limb::RightFoot | Limb::LeftFoot)
    }

    /// The side it is on.
    pub fn side(self) -> Side {
        match self {
            Limb::RightHand | Limb::RightFoot => Side::Right,
            Limb::LeftHand | Limb::LeftFoot => Side::Left,
        }
    }

    /// Its place in [`Limb::ALL`].
    pub fn index(self) -> usize {
        match self {
            Limb::RightHand => 0,
            Limb::LeftHand => 1,
            Limb::RightFoot => 2,
            Limb::LeftFoot => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Limb::RightHand => "right hand",
            Limb::LeftHand => "left hand",
            Limb::RightFoot => "right foot",
            Limb::LeftFoot => "left foot",
        }
    }
}

/// Where a piece of the kit is struck (metres): to the leading side of the
/// seat, in front of it, above the floor. This is a right-handed kit for a
/// right-handed drummer; a left-handed one sets it up the other way round,
/// so the same figures hold with "leading side" for "right". The snare is
/// between the knees (its ghosts and the clap are played on it), the hat
/// to the weak side, the toms in front and round to the floor tom, the
/// ride and the china to the leading side, the crash high over the hat.
/// (A timpani is no part of a kit: it stands out to the leading side,
/// where only that hand reaches it.)
pub fn place(piece: Drum) -> [f64; 3] {
    match piece {
        Drum::Snare | Drum::Ghost | Drum::Clap => [0.0, 0.35, 0.65],
        Drum::Hat | Drum::OpenHat => [-0.38, 0.30, 0.90],
        Drum::HighTom => [-0.05, 0.62, 0.85],
        Drum::MidTom => [0.25, 0.62, 0.85],
        Drum::FloorTom => [0.48, 0.15, 0.62],
        Drum::Ride => [0.55, 0.50, 0.95],
        Drum::Crash => [-0.35, 0.70, 1.25],
        Drum::China => [0.70, 0.55, 1.30],
        Drum::Cowbell => [0.10, 0.60, 0.95],
        Drum::Agogo => [0.18, 0.62, 1.00],
        Drum::Timpani => [1.00, 0.30, 0.80],
        Drum::Kick => [0.12, 0.70, 0.30],
    }
}

/// How far apart two points are.
fn span(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a.iter().zip(b.iter()))
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f64>()
        .sqrt()
}

/// How far a stick travels from one piece to another (metres).
pub fn apart(a: Drum, b: Drum) -> f64 {
    span(place(a), place(b))
}

/// Whether two pieces are struck in one place (the snare and its ghost, the
/// hat closed and open).
pub fn together(a: Drum, b: Drum) -> bool {
    place(a) == place(b)
}

/// A piece's place among those struck at one instant (what orders them).
fn rank(piece: Drum) -> u64 {
    match piece {
        Drum::Kick => 0,
        Drum::Snare => 1,
        Drum::Ghost => 2,
        Drum::Clap => 3,
        Drum::Hat => 4,
        Drum::OpenHat => 5,
        Drum::Ride => 6,
        Drum::Crash => 7,
        Drum::China => 8,
        Drum::Cowbell => 9,
        Drum::Agogo => 10,
        Drum::HighTom => 11,
        Drum::MidTom => 12,
        Drum::FloorTom => 13,
        Drum::Timpani => 14,
    }
}

/// Whether a piece keeps the time (what the leading hand rides on).
fn keeps_time(piece: Drum) -> bool {
    matches!(
        piece,
        Drum::Hat | Drum::OpenHat | Drum::Ride | Drum::Cowbell | Drum::Agogo
    )
}

/// A written loudness as a body can use it: 0 to 1.
fn sane(loud: f64) -> f64 {
    if loud.is_finite() {
        loud.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// What a stroke is worth to the bar: what is lost when it is left out.
/// It goes as the stroke's energy, so the softest goes first; a backbeat
/// (an accented snare) is worth more than everything else in a passage
/// together. (In a passage a flam's grace note is worth [`GRACE`] more:
/// see [`Performance::lost`].)
pub fn worth(stroke: &Stroke) -> u64 {
    let loud = sane(stroke.loud);
    let backbeat = stroke.piece == Drum::Snare && loud >= 0.9;
    10 + (1000.0 * loud * loud).round() as u64 + if backbeat { 1_000_000 } else { 0 }
}

/// What a flam's grace note is worth over its own loudness: a stroke
/// written an eighth or a quarter of a sixteenth ahead of a louder one on
/// the same drum is kept before a stroke of the hat or the ride is (a
/// drummer who cannot play both leaves the cymbal out, not the flam).
pub const GRACE: u64 = 600;

/// A scramble of 64 bits (SplitMix64's last step).
fn mix(z: u64) -> u64 {
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A drummer's draw named by `key` and `salt`: 0 to 1, the same whenever
/// it is asked.
fn unit(seed: u64, key: u64, salt: u64) -> f64 {
    let h = mix(mix(mix(seed.wrapping_add(0x9E37_79B9_7F4A_7C15)) ^ key).wrapping_add(salt));
    (h >> 11) as f64 / (1u64 << 53) as f64
}

/// What names a written stroke's draws: where it is and what it is, not
/// its place in the list.
fn key(s: &Stroke) -> u64 {
    (s.step as u64)
        .wrapping_mul(4096)
        .wrapping_add((s.late as u64).wrapping_mul(16))
        .wrapping_add(rank(s.piece))
}

/// A drummer: a body, a hand of its own, and what it likes to add.
#[derive(Clone, Debug, PartialEq)]
pub struct Drummer {
    /// What its draws come from.
    pub seed: u64,
    /// The hand (and foot) that leads: about one drummer in ten is
    /// left-handed and sets the kit up the other way round.
    pub lead: Side,
    /// Whether there is a second pedal on the kick for the weak foot.
    pub double: bool,
    /// Whether it has the gravity roll: the stick sounds on its way up as
    /// well as down, so a rebound costs the wrist no time: the hand is
    /// round again a wrist stroke after the stroke it bounced off, not a
    /// wrist stroke and a bounce after the rebound.
    pub gravity: bool,
    /// How much it likes to put ghosts between the written strokes (0
    /// never, 1 wherever the weak hand has time), and how many of those it
    /// doubles into a drag (a share).
    pub ghosts: f64,
    pub drags: f64,
    /// How loud the weak hand is beside the leading one (a share).
    pub weak: f64,
    /// How far under the page it plays what is written soft: a stroke
    /// written at nothing is played this share under, an accent as
    /// written (0: as the page has it; a drummer's own dynamic range).
    pub shade: f64,
    /// How far it lays an accented snare back (seconds).
    pub back: f64,
    /// How far behind the weak hand lands, and how far the feet land
    /// behind (or, negative, ahead of) the hands (seconds).
    pub drag: f64,
    pub push: f64,
    /// How unsteady it is: a stroke lands up to this far either side of
    /// where it was aimed (seconds).
    pub steady: f64,
    /// How it leans on each sixteenth of the beat (seconds late).
    pub lean: [f64; 4],
    /// How much work it holds before it tires, beside a middling player
    /// (1).
    pub stamina: f64,
    /// How many times slower each limb is than a good player's (by
    /// [`Limb::index`]; 1 for all four).
    pub slow: [f64; 4],
    /// Whether it has a body at all. Without one the strokes pass through
    /// as they are written, every one of them, all given to the leading
    /// hand and foot: what the break was before this module.
    pub body: bool,
}

impl Drummer {
    /// The drummer `seed` names: a single pedal, a good player's limbs, a
    /// hand and a liking of its own.
    pub fn new(seed: u64) -> Drummer {
        let draw = |salt: u64| unit(seed, 0xD7, salt);
        Drummer {
            seed,
            lead: if draw(1) < 0.1 {
                Side::Left
            } else {
                Side::Right
            },
            double: false,
            gravity: false,
            ghosts: 0.5 * draw(2),
            drags: 0.3 * draw(3),
            weak: 0.86 + 0.10 * draw(4),
            drag: 0.001 + 0.003 * draw(5),
            push: 0.004 * (draw(6) - 0.5),
            steady: 0.001 + 0.002 * draw(7),
            lean: [8, 9, 10, 11].map(|salt| 0.003 * (draw(salt) - 0.5)),
            stamina: 0.8 + 0.4 * draw(12),
            back: 0.008 * draw(13),
            shade: 0.3 * draw(14),
            slow: [1.0; 4],
            body: true,
        }
    }

    /// The same drummer adding nothing of its own: no ghosts, no drags.
    pub fn plain(self) -> Drummer {
        Drummer {
            ghosts: 0.0,
            drags: 0.0,
            ..self
        }
    }

    /// Whether `limb` is on the leading side.
    pub fn leads(&self, limb: Limb) -> bool {
        limb.side() == self.lead
    }

    /// The hand (or `foot`) that leads, or the weak one.
    pub fn limb(&self, foot: bool, lead: bool) -> Limb {
        let right = lead == (self.lead == Side::Right);
        match (foot, right) {
            (false, true) => Limb::RightHand,
            (false, false) => Limb::LeftHand,
            (true, true) => Limb::RightFoot,
            (true, false) => Limb::LeftFoot,
        }
    }

    fn slowed(&self, limb: Limb) -> f64 {
        (self.slow.get(limb.index()).copied())
            .unwrap_or(1.0)
            .max(0.01)
    }

    /// Whether `limb` can play `piece` at all: a hand whatever its stick
    /// reaches from its shoulder, never the kick; the leading foot the
    /// kick, the weak foot the kick where there is a second pedal.
    pub fn reaches(&self, limb: Limb, piece: Drum) -> bool {
        let lead = self.leads(limb);
        if limb.foot() {
            return piece == Drum::Kick && (lead || self.double);
        }
        let [x, y, z] = SHOULDER;
        let shoulder = [if lead { x } else { -x }, y, z];
        piece != Drum::Kick && span(shoulder, place(piece)) <= REACH
    }

    /// The shortest time between two strokes of `limb` (seconds), `tired`
    /// from 0 (fresh) to 1 (tired through).
    pub fn fastest(&self, limb: Limb, tired: f64) -> f64 {
        let (burst, sustained) = if limb.foot() {
            (FOOT_BURST, FOOT_SUSTAINED)
        } else {
            (HAND_BURST, HAND_SUSTAINED)
        };
        (burst + (sustained - burst) * tired.clamp(0.0, 1.0)) * self.slowed(limb)
    }

    /// How soon after a stroke `limb` can play its rebound, and how much
    /// longer than after a stroke of the wrist it then needs for the next
    /// (seconds).
    pub fn bounce(&self, limb: Limb) -> f64 {
        let bounce = if limb.foot() {
            FOOT_BOUNCE
        } else {
            HAND_BOUNCE
        };
        bounce * self.slowed(limb)
    }

    /// How long `limb` takes from one piece to another (seconds): nothing
    /// for a foot, which stays on its pedal, or for a hand that stays where
    /// it is.
    pub fn travel(&self, limb: Limb, from: Drum, to: Drum) -> f64 {
        if limb.foot() || together(from, to) {
            return 0.0;
        }
        (SETTLE + apart(from, to) / STICK_SPEED) * self.slowed(limb)
    }

    /// How long `limb` needs after a stroke to be ready for one as loud as
    /// `loud` (seconds): a loud stroke is a high stick.
    pub fn prepare(&self, limb: Limb, loud: f64) -> f64 {
        let loud = sane(loud);
        let time = if limb.foot() {
            FOOT_TURN + FOOT_SWING * loud * loud
        } else {
            TURN + ACCENT_HEIGHT * loud * loud / LIFT
        };
        time * self.slowed(limb)
    }

    /// How loud a stroke `limb` can play `gap` seconds after its last one:
    /// as loud as the height there was time to raise.
    pub fn raised(&self, limb: Limb, gap: f64) -> f64 {
        let gap = gap / self.slowed(limb);
        let share = if limb.foot() {
            (gap - FOOT_TURN) / FOOT_SWING
        } else {
            (gap - TURN) * LIFT / ACCENT_HEIGHT
        };
        share.clamp(0.0, 1.0).sqrt()
    }

    /// The least time `limb` needs between a stroke on `from` (a rebound
    /// if `doubled`) and a stroke of the wrist on `to`, `tired` as it is
    /// (seconds): its pace, or the way there if that is longer. After a
    /// rebound the wrist is a bounce longer coming round; with the gravity
    /// roll a bounce shorter, the rebound having been part of its way.
    pub fn least(&self, limb: Limb, (from, doubled): (Drum, bool), to: Drum, tired: f64) -> f64 {
        let after = match (doubled, self.gravity && !limb.foot()) {
            (false, _) => 0.0,
            (true, false) => self.bounce(limb),
            (true, true) => -self.bounce(limb),
        };
        (self.fastest(limb, tired) + after).max(self.travel(limb, from, to))
    }

    /// The fastest repetition a passage asks of a hand and of a foot
    /// (seconds; none where the limbs have fewer strokes than there are of
    /// them): the least time from a stroke to the next one the same limb
    /// would take if the limbs took turns.
    pub fn asked(&self, strokes: &[Stroke], clock: Clock) -> [Option<f64>; 2] {
        [false, true].map(|feet| {
            let mut at: Vec<f64> = (strokes.iter())
                .filter(|s| (s.piece == Drum::Kick) == feet)
                .map(|s| clock.at(s.step, s.late))
                .collect();
            at.sort_by(f64::total_cmp);
            let share = if feet && !self.double { 1 } else { 2 };
            (at.iter().zip(at.iter().skip(share)))
                .map(|(a, b)| b - a)
                .min_by(f64::total_cmp)
        })
    }

    /// The passage as this drummer plays it at `clock`'s tempo: planned,
    /// then played. The strokes may be in any order.
    pub fn perform(&self, strokes: &[Stroke], clock: Clock) -> Performance {
        let mut out = Performance::default();
        if self.body {
            for feet in [false, true] {
                let notes = self.notes(strokes, clock, feet);
                let limbs = [self.limb(feet, true), self.limb(feet, false)];
                let did = self.plan(&notes, limbs);
                self.play(&notes, &did, limbs, clock, &mut out);
                if let (Some(n), Some(t)) = (notes.last(), out.tired.get_mut(usize::from(feet))) {
                    *t = n.tired;
                }
            }
            self.adorn(strokes, clock, &mut out);
        } else {
            out.played = (strokes.iter().enumerate())
                .map(|(index, s)| Played {
                    step: s.step,
                    piece: s.piece,
                    loud: sane(s.loud),
                    late: s.late as f64 / 8.0,
                    off: 0.0,
                    at: clock.at(s.step, s.late),
                    limb: self.limb(s.piece == Drum::Kick, true),
                    rebound: false,
                    from: Some(index),
                })
                .collect();
        }
        out.played.sort_by(|a, b| {
            (a.at.total_cmp(&b.at))
                .then(rank(a.piece).cmp(&rank(b.piece)))
                .then(a.limb.index().cmp(&b.limb.index()))
        });
        out.dropped.sort_by_key(|d| d.index);
        out
    }

    /// The strokes of the hands (or of the `feet`) in the order they are
    /// due, each with how tired its limbs are by then: tiredness is the
    /// work asked so far, less what has been rested off, past the half a
    /// limb carries freely.
    fn notes(&self, strokes: &[Stroke], clock: Clock, feet: bool) -> Vec<Note> {
        let mut notes: Vec<Note> = (strokes.iter().enumerate())
            .filter(|(_, s)| (s.piece == Drum::Kick) == feet)
            .map(|(index, s)| Note {
                index,
                at: clock.at(s.step, s.late),
                loud: sane(s.loud),
                tired: 0.0,
                shut: false,
                worth: worth(s),
                wrote: *s,
            })
            .collect();
        notes.sort_by(|a, b| {
            (a.at.total_cmp(&b.at))
                .then(rank(a.wrote.piece).cmp(&rank(b.wrote.piece)))
                .then(a.index.cmp(&b.index))
        });
        let stamina = if feet { FOOT_STAMINA } else { HAND_STAMINA };
        let stamina = stamina * self.stamina.max(0.01);
        let hats: Vec<f64> = if feet {
            (strokes.iter())
                .filter(|s| s.piece == Drum::Hat)
                .map(|s| clock.at(s.step, s.late))
                .collect()
        } else {
            Vec::new()
        };
        let mut level = 0.0;
        let mut then = notes.first().map_or(0.0, |n| n.at);
        for n in &mut notes {
            level *= (-(n.at - then) / RECOVER).exp();
            level += (0.4 + 0.6 * n.loud * n.loud) / stamina;
            then = n.at;
            n.tired = (2.0 * level - 1.0).clamp(0.0, 1.0);
            n.shut = hats.iter().any(|h| (h - n.at).abs() < HAT_FOOT);
            let grace = strokes.iter().any(|m| {
                m.step == n.wrote.step
                    && together(m.piece, n.wrote.piece)
                    && (1..=2).contains(&(m.late - n.wrote.late))
                    && sane(m.loud) > n.loud
            });
            if grace {
                n.worth += GRACE;
            }
        }
        notes
    }

    /// Whether `limb` can take `n`: it reaches the piece, and is not the
    /// foot that holds the hat shut.
    fn can(&self, limb: Limb, n: &Note) -> bool {
        let held = limb.foot() && !self.leads(limb) && n.shut;
        self.reaches(limb, n.wrote.piece) && !held
    }

    /// What it costs `limb` to play `n`, as a wrist stroke or (`double`)
    /// as the rebound of its last stroke; none where a body cannot. `was`
    /// is the limb's last stroke and whether that was a rebound, `other`
    /// the last stroke of the limb beside it.
    fn way(
        &self,
        limb: Limb,
        was: Option<(&Note, bool)>,
        other: Option<&Note>,
        n: &Note,
        double: bool,
    ) -> Option<f64> {
        let (lead, foot) = (self.leads(limb), limb.foot());
        let piece = n.wrote.piece;
        let mut cost = 0.0;
        if foot {
            // (The leading foot plays the kick while it can.)
            if !lead {
                cost += 0.3;
            }
        } else {
            // The leading hand keeps the time and takes the accents; the
            // weak one takes the ghosts.
            if !lead {
                cost += 0.05;
                if keeps_time(piece) {
                    cost += 0.5;
                }
                if n.loud >= ACCENT {
                    cost += 0.3;
                }
            } else if n.loud <= GHOST {
                cost += 0.2;
            }
            if let Some(o) = other {
                let (leading, weak) = if lead {
                    (piece, o.wrote.piece)
                } else {
                    (o.wrote.piece, piece)
                };
                cost += 4.0 * crossed(leading, weak);
            }
        }
        let Some((q, doubled)) = was else {
            return if double { None } else { Some(cost) };
        };
        let gap = n.at - q.at;
        let from = q.wrote.piece;
        let least = self.least(limb, (from, doubled), piece, n.tired);
        if double {
            // A rebound: once, where the stroke fell, and never written
            // louder than the stroke it bounces off.
            let fits = !doubled
                && together(from, piece)
                && n.loud <= q.loud
                && gap >= self.bounce(limb);
            return fits.then(|| cost + 0.4 + 4.0 * (n.loud - REBOUND * q.loud).max(0.0));
        }
        if gap < least {
            return None;
        }
        // The way there, and how much of the time it took.
        let far = apart(from, piece);
        if far > 0.0 && !foot {
            cost += far + self.travel(limb, from, piece) / gap;
        }
        // A stick that had no time to come up plays the stroke short.
        cost += 4.0 * (n.loud - self.raised(limb, gap)).max(0.0);
        // (The hands take turns where they can.)
        if gap < 0.25 {
            cost += 0.15;
        }
        Some(cost)
    }

    /// Which of two limbs takes each of `notes`, or none where it is left
    /// out: of every way a body can play them, the one that loses least
    /// (by [`worth`]), and of those the one that costs least. Every way is
    /// tried: what a pair of limbs can do next depends only on the last
    /// stroke of each, so the ways are kept by those two.
    fn plan(&self, notes: &[Note], limbs: [Limb; 2]) -> Vec<Did> {
        let far = HORIZON * (limbs.iter().map(|l| self.slowed(*l))).fold(1.0, f64::max);
        let start = Node {
            arms: [REST; 2],
            lost: 0,
            cost: 0.0,
            from: 0,
            did: None,
        };
        let mut layers: Vec<Vec<Node>> = Vec::with_capacity(notes.len() + 1);
        layers.push(vec![start]);
        for (i, n) in notes.iter().enumerate() {
            let mut next: BTreeMap<[Arm; 2], Node> = BTreeMap::new();
            for (from, node) in layers.last().into_iter().flatten().enumerate() {
                // (A limb long at rest is over no piece in particular.)
                let mut arms = node.arms;
                for arm in &mut arms {
                    let gone = (arm.last.and_then(|j| notes.get(j)))
                        .is_none_or(|q| n.at - q.at >= far);
                    if gone {
                        *arm = REST;
                    }
                }
                offer(
                    &mut next,
                    Node {
                        arms,
                        lost: node.lost + n.worth,
                        cost: node.cost,
                        from,
                        did: None,
                    },
                );
                for (side, limb) in limbs.iter().enumerate() {
                    if !self.can(*limb, n) {
                        continue;
                    }
                    let Some(arm) = arms.get(side).copied() else {
                        continue;
                    };
                    let was = (arm.last.and_then(|j| notes.get(j))).map(|q| (q, arm.doubled));
                    let other = (arms.get(1 - side))
                        .and_then(|a| a.last)
                        .and_then(|j| notes.get(j));
                    for double in [false, true] {
                        let Some(cost) = self.way(*limb, was, other, n, double) else {
                            continue;
                        };
                        let mut to = arms;
                        if let Some(a) = to.get_mut(side) {
                            *a = Arm {
                                last: Some(i),
                                doubled: double,
                            };
                        }
                        offer(
                            &mut next,
                            Node {
                                arms: to,
                                lost: node.lost,
                                cost: node.cost + cost,
                                from,
                                did: Some((side, double)),
                            },
                        );
                    }
                }
            }
            layers.push(next.into_values().collect());
        }
        let mut did: Vec<Did> = vec![None; notes.len()];
        let mut at = (layers.last())
            .and_then(|layer| {
                let best = (layer.iter().enumerate())
                    .min_by(|a, b| (a.1.lost.cmp(&b.1.lost)).then(a.1.cost.total_cmp(&b.1.cost)));
                best.map(|(k, _)| k)
            })
            .unwrap_or(0);
        for (i, slot) in did.iter_mut().enumerate().rev() {
            let Some(node) = layers.get(i + 1).and_then(|layer| layer.get(at)) else {
                break;
            };
            *slot = node.did;
            at = node.from;
        }
        did
    }

    /// Why nobody took `n`.
    fn why(&self, notes: &[Note], n: &Note, limbs: [Limb; 2]) -> Why {
        let able = limbs.iter().filter(|l| self.can(**l, n)).count();
        let at_once = (notes.iter())
            .filter(|m| (m.at - n.at).abs() < 1e-9)
            .count();
        if able == 0 {
            Why::Reach
        } else if at_once > able {
            Why::Crowded
        } else {
            Why::Fast
        }
    }

    /// The plan played: each stroke as loud as its stick was raised and
    /// where the motion puts it.
    fn play(
        &self,
        notes: &[Note],
        did: &[Did],
        limbs: [Limb; 2],
        clock: Clock,
        out: &mut Performance,
    ) {
        let six = clock.sixteenth();
        let taken = |i: usize| did.get(i).copied().flatten();
        let mut last: [Option<Last>; 2] = [None; 2];
        for (i, n) in notes.iter().enumerate() {
            let Some((side, double)) = taken(i) else {
                out.lost += n.worth;
                out.dropped.push(Dropped {
                    index: n.index,
                    stroke: n.wrote,
                    why: self.why(notes, n, limbs),
                });
                continue;
            };
            let Some(limb) = limbs.get(side).copied() else {
                continue;
            };
            let prev = last.get(side).copied().flatten();
            let (lead, foot) = (self.leads(limb), limb.foot());
            let piece = n.wrote.piece;
            let k = key(&n.wrote);
            // How loud: what was written, no louder than the stick came up.
            let cap = match prev {
                None => 1.0,
                Some(p) if double => REBOUND * p.loud,
                Some(p) => self.raised(limb, n.at - p.due),
            };
            let share = match (lead, foot) {
                (true, _) => 1.0,
                (false, true) => 0.5 + 0.5 * self.weak,
                (false, false) => self.weak,
            };
            let hand = 1.0 + 0.03 * (2.0 * unit(self.seed, k, 1) - 1.0);
            let shade = 1.0 - self.shade.clamp(0.0, 1.0) * (1.0 - n.loud);
            let loud = n.loud.min(cap) * shade * share * (1.0 - TIRED_LOUD * n.tired) * hand;
            let loud = loud.clamp(0.02, 1.0);
            // When: where it was aimed, the drummer's lean on that
            // sixteenth, the weak hand's drag, tiredness, the reach.
            let lean = usize::try_from(n.wrote.step.rem_euclid(4))
                .ok()
                .and_then(|s| self.lean.get(s))
                .copied()
                .unwrap_or(0.0);
            let mut off = self.steady * (unit(self.seed, k, 2) + unit(self.seed, k, 3) - 1.0)
                + lean
                + TIRED_LATE * n.tired;
            if foot {
                off += self.push;
            } else if !lead {
                off += self.drag;
            }
            if let Some(p) = prev
                && !double
            {
                let far = apart(p.piece, piece);
                let tight = (self.travel(limb, p.piece, piece) / (n.at - p.due)).clamp(0.0, 1.0);
                off += REACH_LATE * tight * tight * far.min(1.0);
            }
            // Two hands on one drum at one instant are a flam: the softer
            // lands first.
            let grace = notes.iter().enumerate().any(|(j, m)| {
                j != i
                    && (m.at - n.at).abs() < 1e-9
                    && together(m.wrote.piece, piece)
                    && taken(j).is_some_and(|(s, _)| s != side)
                    && (m.loud > n.loud || (m.loud == n.loud && j < i))
            });
            if grace {
                off -= FLAM.min(0.3 * six);
            } else if piece == Drum::Snare && n.loud >= ACCENT {
                off += self.back;
            }
            let mut at = n.at + off.clamp(-LATE_BOUND, LATE_BOUND);
            // (Unsteadiness never brings a limb's strokes closer than the
            // limb can play them.)
            if let Some(p) = prev {
                let least = if double {
                    self.bounce(limb)
                } else {
                    self.least(limb, (p.piece, p.rebound), piece, n.tired)
                };
                at = at.max(p.at + least);
            }
            out.played.push(Played {
                step: n.wrote.step,
                piece,
                loud,
                late: n.wrote.late as f64 / 8.0 + (at - n.at) / six,
                off: at - n.at,
                at,
                limb,
                rebound: double,
                from: Some(n.index),
            });
            if let Some(slot) = last.get_mut(side) {
                *slot = Some(Last {
                    due: n.at,
                    at,
                    loud,
                    piece,
                    rebound: double,
                });
            }
        }
    }

    /// Whether `limb` is free to strike `piece` from `from` to `to`
    /// (seconds) without hurrying anything on its `line`: it has had time
    /// to get there since its last stroke, and afterwards has time to get
    /// to its next and raise the stick for it, at a tired limb's pace.
    fn free(&self, line: &[Spot], limb: Limb, (from, to): (f64, f64), piece: Drum) -> bool {
        let pace = self.fastest(limb, 1.0) + self.bounce(limb);
        line.iter().all(|s| {
            if s.at <= from {
                from - s.at >= pace.max(self.travel(limb, s.piece, piece))
            } else {
                let room = (pace.max(self.travel(limb, piece, s.piece)))
                    .max(self.prepare(limb, s.loud));
                s.at - to >= room
            }
        })
    }

    /// What the weak hand adds where it has time and the drummer likes to:
    /// ghosts on sixteenths the snare is not written on, some of them
    /// doubled into a drag (the stroke and its rebound).
    fn adorn(&self, strokes: &[Stroke], clock: Clock, out: &mut Performance) {
        let first = strokes.iter().map(|s| s.step).min();
        let end = strokes.iter().map(|s| s.step).max();
        let (Some(first), Some(end)) = (first, end) else {
            return;
        };
        if self.ghosts <= 0.0 {
            return;
        }
        let six = clock.sixteenth();
        let weak = self.limb(false, false);
        let gap = self.bounce(weak);
        let mut line: Vec<Spot> = (out.played.iter())
            .filter(|p| p.limb == weak)
            .map(|p| Spot {
                at: p.at,
                piece: p.piece,
                loud: p.loud,
            })
            .collect();
        for step in first..=end {
            let k = (step as u64).wrapping_mul(4096).wrapping_add(15);
            // (A ghost falls between the beats more than on them.)
            let liking = self.ghosts * if step.rem_euclid(2) == 1 { 1.0 } else { 0.3 };
            let written = (strokes.iter())
                .any(|s| s.step == step && together(s.piece, Drum::Snare));
            if written || unit(self.seed, k, 7) >= liking {
                continue;
            }
            let due = clock.at(step, 0);
            let at = due + self.drag + self.steady * (unit(self.seed, k, 8) - 0.5);
            let double = unit(self.seed, k, 10) < self.drags
                && gap < 0.4 * six
                && self.free(&line, weak, (at, at + gap), Drum::Ghost);
            if !double && !self.free(&line, weak, (at, at), Drum::Ghost) {
                continue;
            }
            let loud = (0.2 + 0.1 * unit(self.seed, k, 9)) * self.weak;
            let second = double.then_some((at + gap, loud * REBOUND, true));
            for (at, loud, rebound) in [Some((at, loud, false)), second].into_iter().flatten() {
                line.push(Spot {
                    at,
                    piece: Drum::Ghost,
                    loud,
                });
                out.played.push(Played {
                    step,
                    piece: Drum::Ghost,
                    loud,
                    late: (at - due) / six,
                    off: at - due,
                    at,
                    limb: weak,
                    rebound,
                    from: None,
                });
            }
        }
    }
}

/// How far the arms are in each other's way with the leading hand on one
/// piece and the weak hand on another (metres past [`CROSSED`]).
fn crossed(leading: Drum, weak: Drum) -> f64 {
    let ([l, ..], [w, ..]) = (place(leading), place(weak));
    (w - l - CROSSED).max(0.0)
}

/// A written stroke as the plan reads it.
#[derive(Clone, Copy, Debug)]
struct Note {
    /// Its place in the passage as it was given.
    index: usize,
    /// When it is due (seconds).
    at: f64,
    loud: f64,
    /// How tired its limbs are by then (0 to 1).
    tired: f64,
    /// A kick with a closed hat written near it: the weak foot is on the
    /// hat's pedal.
    shut: bool,
    /// What is lost if it is left out.
    worth: u64,
    wrote: Stroke,
}

/// What a limb last did in a plan: which stroke, and whether as a rebound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Arm {
    last: Option<usize>,
    doubled: bool,
}

/// A limb at rest, over no piece in particular.
const REST: Arm = Arm {
    last: None,
    doubled: false,
};

/// What was done with a stroke: which of the two limbs took it and whether
/// as a rebound, or none where it was left out.
type Did = Option<(usize, bool)>;

/// A way of playing a passage so far: where it leaves the two limbs, what
/// it lost and cost, and the way it came from.
#[derive(Clone, Copy, Debug)]
struct Node {
    arms: [Arm; 2],
    lost: u64,
    cost: f64,
    from: usize,
    did: Did,
}

/// Keep `node` if it is the best way yet to where it leaves the limbs.
fn offer(ways: &mut BTreeMap<[Arm; 2], Node>, node: Node) {
    match ways.entry(node.arms) {
        Entry::Vacant(v) => {
            v.insert(node);
        }
        Entry::Occupied(mut o) => {
            let had = o.get();
            if node.lost < had.lost || (node.lost == had.lost && node.cost < had.cost) {
                o.insert(node);
            }
        }
    }
}

/// A limb's last stroke as it was played: when it was due, when it landed,
/// how loud, on what, and whether it was a rebound.
#[derive(Clone, Copy, Debug)]
struct Last {
    due: f64,
    at: f64,
    loud: f64,
    piece: Drum,
    rebound: bool,
}

/// A stroke on a hand's line: when, on what, how loud.
#[derive(Clone, Copy, Debug)]
struct Spot {
    at: f64,
    piece: Drum,
    loud: f64,
}

/// A stroke as the body played it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Played {
    /// The sixteenth it belongs to.
    pub step: i64,
    pub piece: Drum,
    /// How loud it came out (0 to 1).
    pub loud: f64,
    /// Sixteenths off its sixteenth, what was written and what the body
    /// did together (the swing left out: the clock adds that).
    pub late: f64,
    /// What the body did to its timing (seconds late): off where it was
    /// written, or, for a stroke the drummer added, off the place of its
    /// sixteenth.
    pub off: f64,
    /// When it landed (seconds from the passage's start).
    pub at: f64,
    pub limb: Limb,
    /// The second stroke of a double: the stick bouncing, not the wrist.
    pub rebound: bool,
    /// Which written stroke it is (its place in the passage as it was
    /// given); none for a ghost or a drag the drummer added.
    pub from: Option<usize>,
}

impl Played {
    /// How late it is in `parts` of a sixteenth, to the nearest (8 for the
    /// break's own eighths of a sixteenth; more for the body's few
    /// milliseconds to survive).
    pub fn parts(&self, parts: i64) -> i64 {
        (self.late * parts as f64).round() as i64
    }
}

/// Why a written stroke was not played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// No limb reaches the piece.
    Reach,
    /// More was written at that instant than there are limbs for.
    Crowded,
    /// No limb could be back in time.
    Fast,
}

/// A written stroke the body left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dropped {
    /// Its place in the passage as it was given.
    pub index: usize,
    pub stroke: Stroke,
    pub why: Why,
}

/// How a limb's strokes are spread: how many, and the least, the mean and
/// the most of their loudness and of what the body did to their timing
/// (seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spread {
    pub strokes: usize,
    pub loud: [f64; 3],
    pub off: [f64; 3],
}

/// A passage as a drummer played it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Performance {
    /// What was played, in the order it landed.
    pub played: Vec<Played>,
    /// What was written and left out, in the order it was given.
    pub dropped: Vec<Dropped>,
    /// How tired the hands and the feet were at the end (0 to 1).
    pub tired: [f64; 2],
    /// What leaving those out lost: the sum of their [`worth`], a flam's
    /// grace note counted [`GRACE`] more. The plan is the one that makes
    /// this least.
    pub lost: u64,
}

impl Performance {
    /// The strokes `limb` played, in order.
    pub fn by(&self, limb: Limb) -> impl Iterator<Item = &Played> {
        self.played.iter().filter(move |p| p.limb == limb)
    }

    /// The shortest time `limb` took from a stroke to its next stroke of
    /// the wrist (seconds; rebounds are the stick's, not the wrist's).
    pub fn fastest(&self, limb: Limb) -> Option<f64> {
        (self.by(limb).zip(self.by(limb).skip(1)))
            .filter(|(_, b)| !b.rebound)
            .map(|(a, b)| b.at - a.at)
            .min_by(f64::total_cmp)
    }

    /// How `limb`'s written strokes came out; none if it played none.
    pub fn spread(&self, limb: Limb) -> Option<Spread> {
        let mine = || self.by(limb).filter(|p| p.from.is_some());
        let strokes = mine().count();
        if strokes == 0 {
            return None;
        }
        let read = |of: fn(&Played) -> f64| {
            let least = mine().map(of).fold(f64::INFINITY, f64::min);
            let most = mine().map(of).fold(f64::NEG_INFINITY, f64::max);
            [least, mine().map(of).sum::<f64>() / strokes as f64, most]
        };
        Some(Spread {
            strokes,
            loud: read(|p| p.loud),
            off: read(|p| p.off),
        })
    }

    /// How many things in it `drummer`'s body could not have done: a limb
    /// on a piece it does not reach, or back sooner than it can be (a
    /// wrist stroke inside its pace or its way there, a rebound inside a
    /// bounce or off another piece). Nothing a body played has any.
    pub fn faults(&self, drummer: &Drummer) -> usize {
        let slack = 1e-9;
        let mut faults = 0;
        for limb in Limb::ALL {
            faults += (self.by(limb))
                .filter(|p| !drummer.reaches(limb, p.piece))
                .count();
            faults += (self.by(limb).zip(self.by(limb).skip(1)))
                .filter(|(a, b)| {
                    let gap = b.at - a.at;
                    if b.rebound {
                        gap < drummer.bounce(limb) - slack || !together(a.piece, b.piece)
                    } else {
                        gap < drummer.least(limb, (a.piece, a.rebound), b.piece, 0.0) - slack
                    }
                })
                .count();
        }
        faults
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(step: i64, piece: Drum, loud: f64) -> Stroke {
        Stroke {
            step,
            piece,
            loud,
            late: 0,
        }
    }

    /// A rock beat: the hat in eighths, the kick on one and three, the
    /// snare on two and four.
    fn rock(bars: i64) -> Vec<Stroke> {
        let mut out = Vec::new();
        for bar in 0..bars {
            let o = 16 * bar;
            for k in (0..16).step_by(2) {
                out.push(s(o + k, Drum::Hat, if k % 4 == 0 { 0.6 } else { 0.5 }));
            }
            out.extend([0, 8].map(|k| s(o + k, Drum::Kick, 1.0)));
            out.extend([4, 12].map(|k| s(o + k, Drum::Snare, 1.0)));
        }
        out
    }

    /// A busy beat: the hat in sixteenths, ghosts, a double on the kick.
    fn busy(bars: i64) -> Vec<Stroke> {
        let mut out = Vec::new();
        for bar in 0..bars {
            let o = 16 * bar;
            out.extend((0..16).map(|k| s(o + k, Drum::Hat, 0.5)));
            out.extend([0, 8, 10].map(|k| s(o + k, Drum::Kick, 1.0)));
            out.push(s(o + 11, Drum::Kick, 0.8));
            out.extend([4, 12].map(|k| s(o + k, Drum::Snare, 1.0)));
            out.extend([7, 9].map(|k| s(o + k, Drum::Ghost, 0.3)));
        }
        out
    }

    /// Sixteenths on one piece, all alike.
    fn roll(bars: i64, piece: Drum, loud: f64) -> Vec<Stroke> {
        (0..16 * bars).map(|k| s(k, piece, loud)).collect()
    }

    /// Five pieces for the hands at once on every beat, and thirty-seconds
    /// on the snare between.
    fn crowd() -> Vec<Stroke> {
        let mut out = Vec::new();
        for k in (0..16).step_by(4) {
            for piece in [
                Drum::Snare,
                Drum::Hat,
                Drum::Ride,
                Drum::Crash,
                Drum::HighTom,
            ] {
                out.push(s(k, piece, 0.8));
            }
            out.push(s(k, Drum::Kick, 1.0));
        }
        for k in 0..16 {
            out.push(Stroke {
                late: 4,
                ..s(k, Drum::Snare, 0.6)
            });
        }
        out
    }

    /// A fill round the kit.
    fn fill() -> Vec<Stroke> {
        let round = [
            Drum::Snare,
            Drum::HighTom,
            Drum::MidTom,
            Drum::FloorTom,
            Drum::China,
            Drum::Crash,
            Drum::Timpani,
            Drum::Ride,
        ];
        (0..32)
            .map(|k| s(k, round[k as usize % round.len()], 0.5 + 0.05 * (k % 8) as f64))
            .collect()
    }

    fn passages() -> Vec<Vec<Stroke>> {
        vec![
            rock(2),
            busy(2),
            roll(2, Drum::Snare, 0.8),
            crowd(),
            fill(),
        ]
    }

    const TEMPOS: [f64; 6] = [90.0, 120.0, 150.0, 180.0, 220.0, 260.0];


    /// No limb plays two strokes closer together than it can, and none
    /// plays a piece it cannot reach: with what the drummer adds, with one
    /// pedal and two, right-handed and left.
    #[test]
    fn limbs_keep_their_pace_and_their_reach() {
        for seed in 1..=6u64 {
            let mut drummer = Drummer::new(seed);
            drummer.double = seed.is_multiple_of(2);
            drummer.ghosts = 1.0;
            drummer.drags = 1.0;
            if seed > 4 {
                drummer.lead = Side::Left;
            }
            for strokes in passages() {
                for bpm in TEMPOS {
                    let p = drummer.perform(&strokes, Clock::straight(bpm));
                    for limb in Limb::ALL {
                        let mine: Vec<&Played> = p.by(limb).collect();
                        for x in &mine {
                            assert!(drummer.reaches(limb, x.piece), "{limb:?} on {:?}", x.piece);
                        }
                        for w in mine.windows(2) {
                            let gap = w[1].at - w[0].at;
                            let least = if w[1].rebound {
                                assert!(!w[0].rebound, "a rebound of a rebound");
                                drummer.bounce(limb)
                            } else {
                                drummer.fastest(limb, 0.0)
                            };
                            assert!(
                                gap >= least - 1e-9,
                                "{limb:?} at {bpm}: {gap} s between strokes, {least} at the least"
                            );
                        }
                    }
                    assert_eq!(p.faults(&drummer), 0);
                    assert_eq!(
                        p.played.iter().filter(|x| x.from.is_some()).count() + p.dropped.len(),
                        strokes.len(),
                        "every written stroke is played or reported"
                    );
                }
            }
        }
    }

    /// What is written and playable is all played: a rock beat at 120
    /// comes out whole, within a hundredth of a second of the grid (the
    /// backbeat as far back as the drummer lays it), the leading hand on
    /// the hat.
    #[test]
    fn a_rock_beat_is_played_as_written() {
        let strokes = rock(4);
        for seed in 1..=8u64 {
            let drummer = Drummer::new(seed).plain();
            let p = drummer.perform(&strokes, Clock::straight(120.0));
            assert!(p.dropped.is_empty(), "seed {seed} dropped {:?}", p.dropped);
            assert_eq!(p.played.len(), strokes.len());
            for x in &p.played {
                let near = if x.piece == Drum::Snare {
                    0.010 + drummer.back
                } else {
                    0.010
                };
                assert!(x.off.abs() < near, "seed {seed}: {} s off the grid", x.off);
                assert!(x.loud > 0.3 && x.loud <= 1.0);
                if x.piece == Drum::Hat {
                    assert_eq!(x.limb, drummer.limb(false, true));
                }
                if x.piece == Drum::Kick {
                    assert_eq!(x.limb, drummer.limb(true, true));
                }
            }
        }
    }

    /// Raising the tempo never makes more playable: what is lost (by
    /// worth) never shrinks, and where the strokes are all of one worth
    /// neither does their number. What goes first is never the loudest
    /// stroke of the bar, and the backbeat never goes.
    #[test]
    fn faster_is_never_easier() {
        let drummer = Drummer::new(3).plain();
        let tempos: Vec<f64> = (0..=22).map(|k| 80.0 + 10.0 * k as f64).collect();
        for strokes in passages() {
            let mut before = 0;
            for bpm in &tempos {
                let p = drummer.perform(&strokes, Clock::straight(*bpm));
                let now = p.lost;
                assert_eq!(now, p.dropped.iter().map(|d| worth(&d.stroke)).sum::<u64>());
                assert!(now >= before, "at {bpm}: lost {now}, {before} slower");
                for d in &p.dropped {
                    let backbeat = d.stroke.piece == Drum::Snare && d.stroke.loud >= 0.9;
                    assert!(!backbeat, "at {bpm} the backbeat went: {d:?}");
                }
                before = now;
            }
        }
        for strokes in [busy(2), crowd()] {
            let loudest = strokes.iter().map(|x| x.loud).fold(0.0, f64::max);
            let first = (tempos.iter())
                .map(|bpm| drummer.perform(&strokes, Clock::straight(*bpm)))
                .find(|p| !p.dropped.is_empty())
                .unwrap();
            for d in &first.dropped {
                assert!(d.stroke.loud < loudest, "the first to go: {d:?}");
            }
        }
        for strokes in [roll(2, Drum::Snare, 0.8), roll(2, Drum::Kick, 0.8)] {
            let mut before = strokes.len();
            for bpm in &tempos {
                let p = drummer.perform(&strokes, Clock::straight(*bpm));
                let now = strokes.len() - p.dropped.len();
                assert!(now <= before, "at {bpm}: {now} played, {before} slower");
                before = now;
            }
            assert!(before < strokes.len(), "a roll at 300 is not all played");
        }
    }

    /// A stroke by a hand that struck a sixteenth ago is quieter than the
    /// same stroke after a rest: the stick had no time to come up.
    #[test]
    fn a_stick_needs_time_to_rise() {
        for seed in 1..=6u64 {
            let drummer = Drummer::new(seed).plain();
            let second = |step: i64| {
                let strokes = [
                    s(0, Drum::Hat, 0.9),
                    s(0, Drum::Snare, 0.9),
                    s(step, Drum::Hat, 0.9),
                    s(step, Drum::Snare, 0.9),
                ];
                let p = drummer.perform(&strokes, Clock::straight(110.0));
                assert!(p.dropped.is_empty());
                let loud = |from: usize| {
                    let x = p.played.iter().find(|x| x.from == Some(from)).unwrap();
                    x.loud
                };
                (loud(2), loud(3))
            };
            let (soon, rested) = (second(1), second(8));
            assert!(soon.0 < 0.9 * rested.0, "hat: {} after {}", soon.0, rested.0);
            assert!(soon.1 < 0.9 * rested.1, "snare: {} after {}", soon.1, rested.1);
        }
        // The same law at its root: the longer since the last stroke, the
        // louder the next can be, and the louder a stroke the longer it
        // takes to prepare.
        let drummer = Drummer::new(1);
        for limb in Limb::ALL {
            let mut was = 0.0;
            for k in 0..40 {
                let now = drummer.raised(limb, 0.01 * k as f64);
                assert!(now >= was);
                was = now;
            }
            assert!(drummer.prepare(limb, 1.0) > drummer.prepare(limb, 0.3));
            let ready = drummer.prepare(limb, 0.7);
            assert!((drummer.raised(limb, ready) - 0.7).abs() < 1e-6);
        }
    }

    /// One drummer plays a passage the same way twice; two drummers do
    /// not play it alike; and nothing written lands further from its place
    /// than the bound, or comes out louder than a hand's unevenness over
    /// what was written.
    #[test]
    fn a_drummer_is_himself() {
        for strokes in passages() {
            for bpm in TEMPOS {
                let clock = Clock { bpm, swing: 55.0 };
                let one = Drummer::new(11).perform(&strokes, clock);
                assert_eq!(one, Drummer::new(11).perform(&strokes, clock));
                let two = Drummer::new(12).perform(&strokes, clock);
                assert_ne!(one, two, "two drummers alike at {bpm}");
                for seed in 20..24u64 {
                    let p = Drummer::new(seed).perform(&strokes, clock);
                    for x in p.played.iter().filter(|x| x.from.is_some()) {
                        assert!(
                            x.off.abs() <= LATE_BOUND + 1e-9,
                            "seed {seed} at {bpm}: {} s off",
                            x.off
                        );
                        let wrote = strokes[x.from.unwrap()];
                        assert!((x.at - clock.at(wrote.step, wrote.late) - x.off).abs() < 1e-9);
                        assert!(x.loud <= wrote.loud * 1.03 + 1e-9);
                    }
                }
            }
        }
    }

    /// Over many bars of a fast passage the hands tire: the passage does
    /// not get louder, and no more of it is played at the end than at the
    /// start.
    #[test]
    fn a_long_fast_passage_tires() {
        let bars = 24;
        let strokes = roll(bars, Drum::Snare, 0.7);
        for seed in 1..=4u64 {
            let drummer = Drummer::new(seed).plain();
            let p = drummer.perform(&strokes, Clock::straight(200.0));
            let part = |from: i64, to: i64| -> (usize, f64) {
                let mine: Vec<f64> = (p.played.iter())
                    .filter(|x| (16 * from..16 * to).contains(&x.step))
                    .map(|x| x.loud)
                    .collect();
                (mine.len(), mine.iter().sum::<f64>() / mine.len().max(1) as f64)
            };
            let (early, late) = (part(0, 4), part(bars - 4, bars));
            assert!(p.tired[0] > 0.0, "seed {seed} is not tired");
            assert!(late.1 < early.1, "seed {seed}: {} then {}", early.1, late.1);
            assert!(late.0 <= early.0, "seed {seed}: {} then {}", early.0, late.0);
            assert!(late.0 > 0);
            // (And quarter of the passage by quarter, never louder, past a
            // hand's unevenness.)
            let quarters: Vec<f64> = (0..4).map(|q| part(6 * q, 6 * q + 6).1).collect();
            for w in quarters.windows(2) {
                assert!(w[1] <= w[0] + 0.01, "seed {seed}: {quarters:?}");
            }
        }
        // A rock beat at 120 tires nobody.
        for seed in 1..=4u64 {
            let p = Drummer::new(seed).perform(&rock(24), Clock::straight(120.0));
            assert_eq!(p.tired, [0.0, 0.0]);
        }
    }

    /// The body is what catches the impossible: without one everything
    /// passes and the performance is full of things no body can do; with
    /// one they are left out and reported. A slower limb leaves out more.
    #[test]
    fn the_body_is_what_refuses() {
        let strokes = crowd();
        let clock = Clock::straight(240.0);
        let drummer = Drummer::new(5).plain();
        let with = drummer.perform(&strokes, clock);
        let none = Drummer {
            body: false,
            ..drummer.clone()
        };
        let without = none.perform(&strokes, clock);
        assert!(with.dropped.len() >= 12, "dropped {}", with.dropped.len());
        assert_eq!(with.faults(&drummer), 0);
        assert!(without.dropped.is_empty());
        assert_eq!(without.played.len(), strokes.len());
        assert!(without.faults(&drummer) >= 12);
        assert!(with.dropped.iter().any(|d| d.why == Why::Crowded));

        let fast = roll(2, Drum::Snare, 0.8);
        for bpm in [200.0, 230.0, 260.0] {
            let good = drummer.perform(&fast, Clock::straight(bpm));
            let mut slower = drummer.clone();
            slower.slow[drummer.limb(false, false).index()] = 2.0;
            let bad = slower.perform(&fast, Clock::straight(bpm));
            assert!(bad.dropped.len() > good.dropped.len(), "at {bpm}");
            assert_eq!(bad.faults(&slower), 0);
        }
    }

    /// Two hands written on one drum at one instant land a flam apart, the
    /// softer first; and a piece only one hand reaches is that hand's.
    #[test]
    fn two_hands_on_one_drum_are_a_flam() {
        for seed in 1..=6u64 {
            let drummer = Drummer::new(seed).plain();
            let strokes = [s(4, Drum::Snare, 1.0), s(4, Drum::Clap, 0.6)];
            let p = drummer.perform(&strokes, Clock::straight(120.0));
            assert!(p.dropped.is_empty());
            let main = p.played.iter().find(|x| x.from == Some(0)).unwrap();
            let grace = p.played.iter().find(|x| x.from == Some(1)).unwrap();
            assert_ne!(main.limb, grace.limb);
            let apart = main.at - grace.at;
            assert!((0.005..=0.040).contains(&apart), "a flam of {apart} s");

            let far = [s(0, Drum::China, 0.8), s(8, Drum::Timpani, 0.8)];
            let p = drummer.perform(&far, Clock::straight(120.0));
            assert_eq!(p.played.len(), 2);
            assert!(p.played.iter().all(|x| x.limb == drummer.limb(false, true)));
        }
    }

    /// What the drummer adds: ghosts and drags where the weak hand has
    /// time and he likes to, none where he does not, never on a sixteenth
    /// the snare is written on, always soft, and nothing written played
    /// any differently for them.
    #[test]
    fn ghosts_come_from_a_free_hand() {
        let strokes = rock(4);
        let clock = Clock::straight(100.0);
        for seed in 1..=6u64 {
            let mut drummer = Drummer::new(seed);
            drummer.ghosts = 1.0;
            drummer.drags = 1.0;
            let p = drummer.perform(&strokes, clock);
            assert!(p.dropped.is_empty());
            assert_eq!(p.faults(&drummer), 0);
            let own: Vec<&Played> = p.played.iter().filter(|x| x.from.is_none()).collect();
            assert!(own.len() >= 8, "seed {seed} added {}", own.len());
            for x in &own {
                assert_eq!(x.piece, Drum::Ghost);
                assert!(x.loud < GHOST, "a ghost of {}", x.loud);
                assert_eq!(x.limb, drummer.limb(false, false));
                let on_snare = (strokes.iter()).any(|w| w.step == x.step && w.piece == Drum::Snare);
                assert!(!on_snare, "{x:?}");
            }
            assert!(own.iter().any(|x| x.rebound), "seed {seed}: no drag");
            let bare = drummer.clone().plain().perform(&strokes, clock);
            assert!(bare.played.iter().all(|x| x.from.is_some()));
            let kept: Vec<Played> = (p.played.iter())
                .filter(|x| x.from.is_some())
                .copied()
                .collect();
            assert_eq!(kept, bare.played);
        }
    }

    /// A flam written with a cymbal on the same beat is three strokes for
    /// two hands: the cymbal goes, the flam stays, its grace note ahead.
    #[test]
    fn a_written_flam_is_kept() {
        let strokes = [
            s(16, Drum::Ride, 0.72),
            Stroke {
                late: 2,
                ..s(16, Drum::Snare, 1.0)
            },
            Stroke {
                late: 1,
                ..s(16, Drum::Snare, 0.45)
            },
        ];
        for seed in 1..=6u64 {
            for bpm in [60.0, 80.0] {
                let p = Drummer::new(seed).plain().perform(&strokes, Clock::straight(bpm));
                assert_eq!(p.dropped.len(), 1);
                assert_eq!(p.dropped[0].stroke.piece, Drum::Ride);
                let main = p.played.iter().find(|x| x.from == Some(1)).unwrap();
                let grace = p.played.iter().find(|x| x.from == Some(2)).unwrap();
                assert_ne!(main.limb, grace.limb);
                assert!(grace.at < main.at && grace.loud < main.loud);
            }
        }
    }

    /// The gravity roll: a drummer who has it plays the snare in
    /// thirty-seconds at 190 whole, a stroke and its rebound to each turn
    /// of the wrist, and no wrist turns faster for it; one who has not
    /// leaves some out.
    #[test]
    fn the_gravity_roll() {
        let mut strokes = roll(2, Drum::Snare, 0.72);
        strokes.extend((0..32).map(|k| Stroke {
            late: 4,
            ..s(k, Drum::Snare, 0.45)
        }));
        let clock = Clock::straight(190.0);
        for seed in 1..=4u64 {
            let without = Drummer::new(seed).plain();
            let with = Drummer {
                gravity: true,
                ..without.clone()
            };
            let p = with.perform(&strokes, clock);
            assert!(p.dropped.is_empty(), "seed {seed} left out {}", p.dropped.len());
            assert_eq!(p.faults(&with), 0);
            assert!(!without.perform(&strokes, clock).dropped.is_empty());
            for limb in Limb::ALL {
                let wrist: Vec<f64> = (p.by(limb).filter(|x| !x.rebound))
                    .map(|x| x.at)
                    .collect();
                for w in wrist.windows(2) {
                    assert!(w[1] - w[0] >= with.fastest(limb, 0.0) - 1e-9);
                }
            }
            assert!(p.played.iter().filter(|x| x.rebound).count() >= 30);
        }
    }

    /// A second pedal is what makes fast kicks playable, unless the foot
    /// is holding the hat shut.
    #[test]
    fn the_second_pedal_and_the_hat() {
        let kicks = roll(2, Drum::Kick, 0.9);
        let clock = Clock::straight(220.0);
        let single = Drummer::new(2).plain();
        let double = Drummer {
            double: true,
            ..single.clone()
        };
        let one = single.perform(&kicks, clock);
        let two = double.perform(&kicks, clock);
        assert!(!one.dropped.is_empty());
        assert!(two.dropped.len() < one.dropped.len());
        assert!(one.by(single.limb(true, false)).next().is_none());
        assert!(two.by(double.limb(true, false)).next().is_some());
        let mut shut = kicks.clone();
        shut.extend(roll(2, Drum::Hat, 0.5));
        let held = double.perform(&shut, clock);
        assert!(held.by(double.limb(true, false)).next().is_none());
    }

    /// The kit is where a kit is: every piece within some hand's reach,
    /// the kick within none; and the clock puts an odd sixteenth late by
    /// the swing.
    #[test]
    fn the_kit_is_laid_out_in_reach() {
        let drummer = Drummer::new(1);
        for piece in Drum::ALL {
            let hands = [true, false].map(|lead| drummer.reaches(drummer.limb(false, lead), piece));
            assert_eq!(hands[0] || hands[1], piece != Drum::Kick, "{piece:?}");
            assert!(apart(piece, piece).abs() < 1e-12);
        }
        assert!(together(Drum::Snare, Drum::Ghost) && together(Drum::Hat, Drum::OpenHat));
        assert!(!drummer.reaches(drummer.limb(false, false), Drum::China));
        let clock = Clock {
            bpm: 150.0,
            swing: 56.0,
        };
        assert!((clock.sixteenth() - 0.1).abs() < 1e-12);
        assert!((clock.at(2, 0) - 0.2).abs() < 1e-12);
        assert!((clock.at(1, 0) - 0.112).abs() < 1e-12);
        assert!((clock.at(4, -2) - 0.375).abs() < 1e-12);
    }
}
