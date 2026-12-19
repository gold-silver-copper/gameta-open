//! A drum kit as one instrument: drums that share air and stands, and answer
//! one another.
//!
//! A kit's pieces are made one by one ([`crate::drum`]), each sounding as
//! if it stood alone in a field. On a riser they do not: the kick's push of
//! air moves the snare's lower head, and the wires lying on that head are
//! thrown off it and slap back (the buzz under every kick and tom on a
//! record); a tom's head rings with whatever is struck beside it, the more
//! the nearer its own note is to something in the stroke; the shells, the
//! stands and the floor take a little of everything and hand it on. A
//! [`KitBody`] is that: it is put around a kit, hears what each piece is
//! sounding this sample, and gives each back with what the rest of the kit
//! did to it added. Nothing in it is a rule for a pair of pieces ("after a
//! kick, buzz"): there are heads, each a resonance or two at its own
//! pitch; a strand of wires resting on one of them; and a few resonances
//! all share. What answers what follows from pitch and nearness.
//!
//! What moves what, a sample: every piece pushes the shared modes; every
//! piece (but a head's own drum) and the shared modes push each head; the
//! heads push the shared modes back, a sample late. The wires ride the
//! snare's lower head for as long as it does not pull away from them
//! faster than their tension follows ([`WIRES_REST`]); past that they
//! leave it, fly, and land: each landing is a slap, and a wire that has
//! slapped rattles for a moment. That rattle is what is heard of them, so
//! a head moving under the threshold makes no sound of wires at all, and
//! one moving twice as far makes more.
//!
//! A real snare's wires have a tension, and so a stroke soft enough leaves
//! them lying: a ghost note alone, or a passage played softly, hardly
//! buzzes. But how loud a kit is on its way here is nobody's fact until
//! somebody states it. So the caller states the level of a full stroke
//! where the block is wired ([`Couplings::full`]), and the wires' tension
//! is a share of that: of three quarters of it ([`WIRES_FLOOR`]), or of the loudest
//! stroke on a drum the kit remembers ([`KitBody::level`]: the kick, the
//! snare or a tom, over the last few seconds, for as long as anything in
//! the kit still moves), whichever is more. Played near a full stroke
//! and over, a kit buzzes as much against itself whatever its level (a bar
//! of hard strokes is its own measure, and a ghost in it buzzes a
//! little); played softer, less and less. A cymbal is no measure: a crash
//! does not tighten the wires for the kick after it. A kit trimmed 12 dB
//! down with its full stroke stated 12 dB down is the same kit, to the
//! sample, 12 dB down: nothing else in the block has a level of its own.
//!
//! Near their rest the wires are a few strands making a few short hops,
//! and how much is heard of that depends on small things, the rate among
//! them: a ghost a tenth of the stroke before it buzzes 26 to 29 dB under
//! that stroke's buzz at 44.1, 48 and 96 kHz (20 to 40 is what is
//! promised), where a full kick's buzz is within a decibel at all three.
//! Each strand is stepped at 176 kHz or more whatever the rate, which is
//! what holds the rates that near: stepped once a sample, the ghost was
//! 26 dB under at 96 kHz and 32 at 44.1.
//!
//! It costs little: on a CI runner a second of one core gives 260 to 290
//! seconds of sound at 48 kHz and 160 to 180 at 96 kHz (two runs'
//! measures; runs of one build have differed by more).
//!
//! A cymbal is not rung here (its own model rings it); what is kept is how
//! much each is still moving ([`Motion`]), since a stick on a plate already
//! awash is answered differently from one on a plate at rest
//! ([`Motion::answer`]).
//!
//! The sizes are a real kit's as far as they are known, and guesses where
//! they are not: each is a named constant below that says which. The whole
//! is an addition of character: tens of decibels under the kit it is
//! around.

use crate::noise::White;
use std::f64::consts::TAU;

/// How many pieces a kit hands over: its six groups.
pub const PIECES: usize = 6;

/// A piece of the kit as a [`KitBody`] hears it: the six groups a kit
/// sounds on, in the order of its outputs (`instruments::storm::Group`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Kick,
    Snare,
    /// The hats, closed and open.
    Hats,
    /// The three toms together.
    Toms,
    /// The ride, the crashes, the chinas and the bells.
    Cymbals,
    /// Claps and a kettle drum: not on the riser, heard faintly by it.
    Hands,
}

impl Piece {
    pub const ALL: [Piece; PIECES] = [
        Piece::Kick,
        Piece::Snare,
        Piece::Hats,
        Piece::Toms,
        Piece::Cymbals,
        Piece::Hands,
    ];
}

/// How many heads answer: the kick's, the snare's lower one, three toms'.
pub const HEADS: usize = 5;

/// A head that rings with the rest of the kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    Kick,
    /// The snare's lower head, the one the wires lie on.
    Bottom,
    HighTom,
    MidTom,
    FloorTom,
}

impl Head {
    pub const ALL: [Head; HEADS] = [
        Head::Kick,
        Head::Bottom,
        Head::HighTom,
        Head::MidTom,
        Head::FloorTom,
    ];
}

/// How loud the wires' rattle is heard on the snare, against the head's
/// motion that throws them (a factor). Set so that a full kick's buzz lies
/// 20 to 30 dB under a full snare stroke in the wires' band (2 to 8 kHz),
/// which is where recordings of a kit put it; measured by this module's
/// bench (`examples/kitbody.rs`), not derived.
pub const WIRES: f32 = 0.05;

/// The motion of the snare's lower head at which the loosest strand of the
/// wires leaves it, as a share of the kit's measure ([`KitBody::measure`]:
/// the loudest stroke on a drum it remembers, and never less than
/// [`WIRES_FLOOR`] of a full one). Under it the wires ride the head and
/// nothing is heard of them. A guess at the size, set so that a kick a tenth as loud
/// as the bar's loudest stroke still lifts them (a full one moves the head
/// some twenty times this) and a hat alone does not: real wires start at
/// almost any stroke on a drum, and not for a cymbal.
pub const WIRES_REST: f32 = 0.02;

/// The least the kit's measure is, as a share of a full stroke
/// ([`Couplings::full`]): the wires' own tension, which no playing
/// loosens. At three quarters, strokes from there up buzz alike against
/// themselves; one at a quarter of a full stroke hardly less (under a
/// decibel); one at a tenth, 4 dB less (it moves the head three times the
/// rest, where a full one moves it twenty); one at a twenty-fifth, 25 dB
/// less; under a thirtieth, not at all (the bench's measures). A guess at
/// where a real snare's wires sit.
pub const WIRES_FLOOR: f32 = 0.75;

/// The least times a second a strand is stepped: under it, a sample is
/// cut into as many steps as reach it (4 at 44.1 and 48 kHz, 2 at 96), the
/// head moving evenly between samples, so that a short hop is as long at
/// any rate.
const STEPPED: f32 = 176_000.0;

/// Seconds the kit's memory of its loudest stroke takes to fall to 1/e: a
/// bar or two at any tempo, so a bar's ghost notes are soft against its
/// loud ones, and a quiet passage is its own measure a few bars in.
const REMEMBERED: f32 = 3.0;

/// How loud a head's ring with its neighbours is heard, against a tone at
/// its own pitch from the nearest piece (a factor: 26 dB under). A stroke
/// is not a tone at the head's pitch, so what is heard is lower: a kick
/// rings a tom some 40 dB under itself. A guess, held under the wires'
/// buzz as it is on a kit.
pub const SYMPATHY: f32 = 0.05;

/// How loud the shared modes (shells, stands, floor) are heard, against
/// what drives them (a factor: 34 dB under), spread over the kick's, the
/// snare's and the toms' microphones. A guess.
pub const COMMON: f32 = 0.02;

/// How much of what the shared modes hold reaches each head through its
/// stand or mount, against what reaches it through the air from the
/// nearest piece. A guess.
const STAND: f64 = 0.3;

/// How much of each head's ring goes back into the shared modes. With
/// [`STAND`] and the modes' shares this closes a loop of gain under a
/// quarter at the very most (each resonance passes its own pitch once
/// over, and nothing more): what goes round dies away.
const HEADS_TO_BODY: f64 = 0.05;

/// The loudest a piece is taken to be when it pushes the rest (it is
/// passed on as loud as it comes).
const LOUDEST: f32 = 4.0;

/// How near each piece is to each head, through the air: 1 for the
/// nearest neighbours (the kick's batter is a hand from the snare's
/// underside; the rack toms hang on the kick's shell), less with
/// distance, 0 for a head's own drum (its stroke is its own model's
/// business; the toms come together, so a struck tom also pushes its own
/// head here, 40 dB and more under itself). The toms are as near the
/// snare as the kick is: a rack tom hangs a hand above it (the toms come
/// as one, so the floor tom is taken to be as near, which it is not).
/// Rows are [`Head::ALL`], columns [`Piece::ALL`]. Guesses, from where
/// the pieces stand.
const NEAR: [[f64; PIECES]; HEADS] = [
    [0.0, 0.6, 0.1, 0.8, 0.1, 0.2],
    [1.0, 0.0, 0.3, 1.0, 0.1, 0.2],
    [0.9, 0.6, 0.1, 1.0, 0.2, 0.2],
    [0.9, 0.5, 0.1, 1.0, 0.2, 0.2],
    [0.6, 0.4, 0.1, 1.0, 0.2, 0.2],
];

/// How sharp each head's resonance is (Q), in [`Head::ALL`]'s order: a
/// kick with a pillow in it hardly rings; the snare's thin lower head is
/// loaded by its wires; a tom left open rings about a second.
const SHARP: [f64; HEADS] = [5.0, 14.0, 40.0, 40.0, 40.0];

/// A head's second mode: its pitch over the first (a membrane's 1,1 mode)
/// and how much of the head's motion it is.
const OVER: (f64, f64) = (1.59, 0.5);

/// How much each piece shakes the floor and the hardware
/// ([`Piece::ALL`]'s order): the kick stands on it, the cymbals hang on
/// sprung stands. Guesses.
const FLOOR: [f64; PIECES] = [1.0, 0.6, 0.15, 0.7, 0.15, 0.0];

/// The shared modes: Hz, sharpness (Q) and share. The riser under the
/// kit, the kick's shell with the toms' mount on it, the snare's stand,
/// the rattle of the hardware. Guesses in the range such things have.
const SHARED: [(f64, f64, f64); 4] = [
    (62.0, 6.0, 1.0),
    (148.0, 10.0, 0.4),
    (265.0, 12.0, 0.25),
    (530.0, 14.0, 0.1),
];

/// The strands of wire told apart (a snare has twenty: these stand for
/// them, each a little tighter than the last so they do not move as one).
const STRANDS: usize = 5;
/// How much tighter each strand is than the one before, how much of its
/// speed the loosest keeps when it lands (a coil of wire on a film keeps
/// little), and how much more each tighter one keeps.
const TIGHTER: f32 = 0.25;
const BOUNCE: (f32, f32) = (0.25, 0.05);
/// The pitch a strand swings at once off the head, held by its own
/// tension (Hz), and how much higher each tighter one's is.
const SWING: (f32, f32) = (330.0, 0.13);
/// Seconds a strand's rattle takes to fall to 1/e after a slap.
const RATTLE: f32 = 0.0015;
/// The most rattle a strand holds, and the furthest and fastest it flies:
/// bounds, never reached by a kit.
const MOST: f32 = 16.0;
/// The speed under which a landing strand stays on the head, for a kit
/// whose loudest stroke is full scale (it scales with that, as the wires'
/// rest does).
const STAYS: f32 = 1e-6;
/// Where the rattle is heard: the middle of the wires' band (Hz) and how
/// wide it is (Q): about 2.5 to 8 kHz.
const BAND: (f64, f64) = (4500.0, 0.9);

/// Under this a resonance holds nothing: it is at rest, exactly.
const TINY: f64 = 1e-12;

/// The level of a cymbal's ring that counts as half moving (a twentieth
/// of full scale, 26 dB down). A guess.
const HALF_MOVING: f32 = 0.05;
/// Seconds a cymbal's motion, as it is read, takes to fall to 1/e once
/// the plate itself has stopped: long enough to read a ring's level and
/// not its ripples.
const SETTLE: f32 = 0.06;
/// How much a stroke on a plate fully awash loses of its attack (a
/// factor: half, 6 dB) and gains of its wash (half as much again). A
/// stick gives a moving plate the same push, but the plate's high modes
/// are already full, so the new stroke stands out of them less and joins
/// them sooner. Guesses: nothing here was measured.
const ATTACK_LOST: f32 = 0.5;
const WASH_GAINED: f32 = 0.5;

/// How much of each shared behaviour a kit has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Couplings {
    /// How loud the wires' buzz is ([`WIRES`]); 0 for none heard.
    pub wires: f32,
    /// The head's motion that lifts the loosest strand, as a share of the
    /// kit's measure ([`WIRES_REST`]): lower is a looser snare, that buzzes
    /// at less.
    pub rest: f32,
    /// The level of a full stroke where the block is wired (the peak of
    /// the kit's kick struck full): 1 for a kit at full scale. The
    /// wires' tension is a share of it ([`WIRES_FLOOR`]), so softer
    /// playing buzzes less; at 0 there is no such tension, and a kit is
    /// its own measure at any level.
    pub full: f32,
    /// How loud the heads ring with each other ([`SYMPATHY`]).
    pub sympathy: f32,
    /// How loud the shared modes are ([`COMMON`]).
    pub common: f32,
}

impl Couplings {
    /// A kit's own.
    pub const KIT: Couplings = Couplings {
        wires: WIRES,
        rest: WIRES_REST,
        full: 1.0,
        sympathy: SYMPATHY,
        common: COMMON,
    };
    /// Pieces that share nothing: what goes in comes out.
    pub const NONE: Couplings = Couplings {
        wires: 0.0,
        rest: WIRES_REST,
        full: 1.0,
        sympathy: 0.0,
        common: 0.0,
    };

    /// The same, each held to what a kit can be (0 to 4; one that is no
    /// number is 0).
    fn held(self) -> Couplings {
        let hold = |x: f32| if x.is_finite() { x.clamp(0.0, 4.0) } else { 0.0 };
        Couplings {
            wires: hold(self.wires),
            rest: hold(self.rest),
            full: hold(self.full),
            sympathy: hold(self.sympathy),
            common: hold(self.common),
        }
    }
}

/// What the kit's heads are tuned to (Hz).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub kick: f32,
    pub snare: f32,
    /// High, middle, floor.
    pub toms: [f32; 3],
}

impl Tuning {
    /// The stage kit's (`instruments::storm`).
    pub const STAGE: Tuning = Tuning {
        kick: 48.0,
        snare: 185.0,
        toms: [165.0, 120.0, 85.0],
    };

    /// Each head's pitch, in [`Head::ALL`]'s order.
    fn heads(self) -> [f32; HEADS] {
        let [high, mid, floor] = self.toms;
        [self.kick, self.snare, high, mid, floor]
    }
}

/// One resonance: a mass on a spring, pushed, read by how it moves. It
/// passes a steady tone at its own pitch once over and everything else
/// less; left alone it dies away, and under [`TINY`] is at rest.
#[derive(Clone, Copy, Debug)]
struct Mode {
    b: f64,
    a1: f64,
    a2: f64,
    s1: f64,
    s2: f64,
}

impl Mode {
    fn new(rate: f64, hz: f64, q: f64) -> Mode {
        let mut mode = Mode {
            b: 0.0,
            a1: 0.0,
            a2: 0.0,
            s1: 0.0,
            s2: 0.0,
        };
        mode.tune(rate, hz, q);
        mode
    }

    /// Tuned to `hz` (held to what `rate` carries), keeping what it holds.
    fn tune(&mut self, rate: f64, hz: f64, q: f64) {
        let top = 0.45 * rate;
        let hz = if hz.is_finite() {
            hz.clamp(top.min(20.0), top)
        } else {
            top.min(100.0)
        };
        let w = TAU * hz / rate;
        let alpha = w.sin() / (2.0 * q.max(0.5));
        self.b = alpha / (1.0 + alpha);
        self.a1 = -2.0 * w.cos() / (1.0 + alpha);
        self.a2 = (1.0 - alpha) / (1.0 + alpha);
    }

    fn run(&mut self, x: f64) -> f64 {
        let y = self.b * x + self.s1;
        self.s1 = self.s2 - self.a1 * y;
        self.s2 = -self.b * x - self.a2 * y;
        if x.abs() < TINY && self.s1.abs() + self.s2.abs() < TINY {
            self.still();
            return 0.0;
        }
        y
    }

    fn still(&mut self) {
        (self.s1, self.s2) = (0.0, 0.0);
    }

    fn quiet(&self) -> bool {
        self.s1 == 0.0 && self.s2 == 0.0
    }
}

/// A head as the rest of the kit moves it: its two lowest modes.
#[derive(Clone, Copy, Debug)]
struct Skin {
    modes: [Mode; 2],
}

impl Skin {
    fn new(rate: f64, hz: f32, q: f64) -> Skin {
        let hz = f64::from(hz);
        Skin {
            modes: [Mode::new(rate, hz, q), Mode::new(rate, hz * OVER.0, q)],
        }
    }

    fn tune(&mut self, rate: f64, hz: f32, q: f64) {
        let hz = f64::from(hz);
        let [low, high] = &mut self.modes;
        low.tune(rate, hz, q);
        high.tune(rate, hz * OVER.0, q);
    }

    fn run(&mut self, push: f64) -> f64 {
        let [low, high] = &mut self.modes;
        low.run(push) + OVER.1 * high.run(push)
    }
}

/// One strand of the wires: on the head, or off it by `gap` and moving at
/// `speed`, and how much it still rattles from its last landing.
#[derive(Clone, Copy, Debug)]
struct Strand {
    gap: f32,
    speed: f32,
    rattle: f32,
    /// Its tension against the loosest strand's, how much of its speed it
    /// keeps on landing, and its own spring off the head (radians a
    /// second, squared).
    tight: f32,
    bounce: f32,
    spring: f32,
}

impl Strand {
    /// Strand `k` (0 the loosest), stepped `rate` times a second.
    fn new(k: usize, rate: f32) -> Strand {
        let k = k as f32;
        // (No faster than a step follows: at a rate too low to carry its
        // swing it swings as fast as that rate goes.)
        let swing = (std::f32::consts::TAU * SWING.0 * (1.0 + SWING.1 * k)).min(rate);
        Strand {
            gap: 0.0,
            speed: 0.0,
            rattle: 0.0,
            tight: 1.0 + TIGHTER * k,
            bounce: (BOUNCE.0 + BOUNCE.1 * k).min(0.9),
            spring: swing * swing,
        }
    }

    fn on_head(&self) -> bool {
        self.gap <= 0.0 && self.speed == 0.0
    }

    /// A sample of `dt` seconds with the head moving by `head` and the
    /// loosest strand held on by `rest`: how fast it landed, if it did (one
    /// landing slower than `stays` stays on the head).
    fn run(&mut self, head: f32, rest: f32, stays: f32, dt: f32) -> f32 {
        // What takes it off the head: the head pulling away, less its own
        // tension holding it on.
        let off = -(rest * self.tight + head);
        if self.on_head() {
            if off > 0.0 {
                self.speed = off * dt;
                self.gap = self.speed * dt;
            }
            return 0.0;
        }
        self.speed = (self.speed + (off - self.spring * self.gap) * dt).clamp(-MOST, MOST);
        self.gap = (self.gap + self.speed * dt).min(MOST);
        if self.gap > 0.0 {
            return 0.0;
        }
        let landed = (-self.speed).max(0.0);
        let back = self.bounce * landed;
        self.gap = 0.0;
        self.speed = if back > stays { back } else { 0.0 };
        landed
    }

    fn still(&mut self) {
        (self.gap, self.speed, self.rattle) = (0.0, 0.0, 0.0);
    }
}

/// How a stroke on a cymbal is answered for the motion it finds
/// ([`Motion::answer`]): what to scale its attack and its wash by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answer {
    /// 1 on a plate at rest, down to a half on one fully awash.
    pub attack: f32,
    /// 1 on a plate at rest, up to one and a half on one fully awash.
    pub wash: f32,
}

/// How much a cymbal is still moving, read from what it sounds.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    level: f32,
    fall: f32,
}

impl Motion {
    /// A plate at rest, heard at `rate`.
    pub fn new(rate: f32) -> Motion {
        let rate = crate::rate(rate);
        Motion {
            level: 0.0,
            fall: (-1.0 / (SETTLE * rate)).exp().min(1.0 - f32::EPSILON),
        }
    }

    /// A sample of what the cymbal sounds.
    pub fn hear(&mut self, x: f32) {
        let x = if x.is_finite() {
            x.abs().min(LOUDEST)
        } else {
            0.0
        };
        let held = self.level * self.fall;
        let held = if held < 1e-6 { 0.0 } else { held };
        self.level = held.max(x);
    }

    /// How much it moves: 0 at rest, a half ringing 26 dB under full
    /// scale, towards 1 as it is struck hard.
    pub fn moving(&self) -> f32 {
        self.level / (self.level + HALF_MOVING)
    }

    /// What a stroke now should be scaled by: the more it moves, the less
    /// attack and the more wash.
    pub fn answer(&self) -> Answer {
        let moving = self.moving();
        Answer {
            attack: 1.0 - ATTACK_LOST * moving,
            wash: 1.0 + WASH_GAINED * moving,
        }
    }

    /// Whether it is at rest.
    pub fn quiet(&self) -> bool {
        self.level == 0.0
    }

    pub fn still(&mut self) {
        self.level = 0.0;
    }
}

/// The kit's shared body: see the module's words. Made once, run a sample
/// at a time; nothing is allocated, then or after.
#[derive(Clone, Debug)]
pub struct KitBody {
    rate: f64,
    dt: f32,
    couplings: Couplings,
    tuning: Tuning,
    heads: [Skin; HEADS],
    shared: [Mode; 4],
    /// What the heads gave the shared modes last sample.
    back: f64,
    strands: [Strand; STRANDS],
    /// Whether the wires are on the head (the lever up).
    snares: bool,
    /// What a landing's speed is counted in: the lower head's own pitch.
    slap: f32,
    rattle_fall: f32,
    band: Mode,
    noise: White,
    seed: u32,
    /// The rattle's loudness at this rate (the band keeps the same share
    /// of it at any).
    hiss: f32,
    hats: Motion,
    cymbals: Motion,
    /// The loudest stroke on a drum it remembers, and what that falls by
    /// a sample.
    level: f32,
    level_fall: f32,
    /// How the lower head moved a sample ago, and how many steps a sample
    /// is cut into for the strands.
    head_was: f32,
    steps: u8,
    added: [f32; PIECES],
    rings: [f32; HEADS],
}

impl KitBody {
    /// A kit's body at `rate`, its heads tuned as `tuning` says, the
    /// wires' rattle drawn from `seed`: the lever up, the couplings a
    /// kit's own ([`Couplings::KIT`]).
    pub fn new(rate: f32, tuning: Tuning, seed: u32) -> KitBody {
        let rate32 = crate::rate(rate);
        let rate = f64::from(rate32);
        let mut heads = [Skin::new(rate, 100.0, 10.0); HEADS];
        for ((head, hz), q) in heads.iter_mut().zip(tuning.heads()).zip(SHARP) {
            *head = Skin::new(rate, hz, q);
        }
        let mut shared = [Mode::new(rate, 100.0, 10.0); 4];
        for (mode, (hz, q, _)) in shared.iter_mut().zip(SHARED) {
            *mode = Mode::new(rate, hz, q);
        }
        let mut strands = [Strand::new(0, rate32); STRANDS];
        for (k, strand) in strands.iter_mut().enumerate() {
            *strand = Strand::new(k, rate32);
        }
        let mut body = KitBody {
            rate,
            dt: 1.0 / rate32,
            couplings: Couplings::KIT,
            tuning,
            heads,
            shared,
            back: 0.0,
            strands,
            snares: true,
            slap: 0.0,
            rattle_fall: (-1.0 / (RATTLE * rate32)).exp().min(1.0 - f32::EPSILON),
            band: Mode::new(rate, BAND.0, BAND.1),
            noise: White::new(seed),
            seed,
            hiss: (rate32 / 48_000.0).sqrt(),
            hats: Motion::new(rate32),
            cymbals: Motion::new(rate32),
            level: 0.0,
            level_fall: (-1.0 / (REMEMBERED * rate32)).exp().min(1.0 - f32::EPSILON),
            head_was: 0.0,
            steps: (STEPPED / rate32).ceil().clamp(1.0, 8.0) as u8,
            added: [0.0; PIECES],
            rings: [0.0; HEADS],
        };
        body.tune(tuning);
        body
    }

    /// How much of each shared behaviour it has, from the next sample.
    pub fn set(&mut self, couplings: Couplings) {
        self.couplings = couplings.held();
    }

    pub fn couplings(&self) -> Couplings {
        self.couplings
    }

    /// The heads tuned again (a kit's tuning moved): each keeps what it
    /// holds and rings on at its new pitch.
    pub fn tune(&mut self, tuning: Tuning) {
        self.tuning = tuning;
        for ((head, hz), q) in self.heads.iter_mut().zip(tuning.heads()).zip(SHARP) {
            head.tune(self.rate, hz, q);
        }
        let snare = if tuning.snare.is_finite() {
            tuning.snare.clamp(20.0, 2000.0)
        } else {
            Tuning::STAGE.snare
        };
        self.slap = std::f32::consts::TAU * snare;
    }

    pub fn tuning(&self) -> Tuning {
        self.tuning
    }

    /// The snare's lever: up (`true`) the wires lie on the lower head,
    /// down they hang clear of it and nothing throws them. What they
    /// still rattle dies away.
    pub fn snares(&mut self, on: bool) {
        self.snares = on;
        if !on {
            for strand in &mut self.strands {
                (strand.gap, strand.speed) = (0.0, 0.0);
            }
        }
    }

    /// One sample: what each piece sounds ([`Piece::ALL`]'s order), and
    /// what is heard of each with the rest of the kit's doing added. What
    /// is no number is heard as silence.
    pub fn run(&mut self, heard: [f32; PIECES]) -> [f32; PIECES] {
        let heard = heard.map(|x| if x.is_finite() { x } else { 0.0 });
        let push = heard.map(|x| f64::from(x.clamp(-LOUDEST, LOUDEST)));
        let [_, _, hats, _, cymbals, _] = heard;
        self.hats.hear(hats);
        self.cymbals.hear(cymbals);
        // How hard the kit is being played: its loudest stroke of late on
        // a drum (a cymbal is no measure of that).
        let [kick, snare, _, toms, _, _] = push;
        let loud = kick.abs().max(snare.abs()).max(toms.abs()) as f32;
        let sounds = push.iter().any(|x| *x != 0.0);
        self.level = (self.level * self.level_fall).max(loud);

        // The shells, the stands and the floor.
        let mut shake = self.back;
        for (share, x) in FLOOR.iter().zip(&push) {
            shake += share * x;
        }
        let mut body = 0.0;
        for (mode, (_, _, share)) in self.shared.iter_mut().zip(SHARED) {
            body += share * mode.run(shake);
        }

        // The heads, each by the air from the others and by its stand.
        let mut rings = [0.0f64; HEADS];
        for ((head, near), ring) in self.heads.iter_mut().zip(&NEAR).zip(&mut rings) {
            let mut on_it = STAND * body;
            for (n, x) in near.iter().zip(&push) {
                on_it += n * x;
            }
            *ring = head.run(on_it);
        }
        let [kick, bottom, high, mid, floor] = rings;
        self.back = HEADS_TO_BODY * (kick + bottom + high + mid + floor);

        let buzz = self.wires(bottom as f32);
        let c = self.couplings;
        let (sympathy, common) = (f64::from(c.sympathy), f64::from(c.common) * body / 3.0);
        let added = [
            sympathy * kick + common,
            sympathy * bottom + common + f64::from(c.wires * buzz),
            0.0,
            sympathy * (high + mid + floor) + common,
            0.0,
            0.0,
        ]
        .map(|x| x as f32);
        if !added.iter().all(|x| x.is_finite()) {
            self.still();
            return heard;
        }
        self.added = added;
        self.rings = rings.map(|x| x as f32);
        // (A kit in which nothing moves any more has forgotten how hard
        // it was played: its next stroke is its measure.)
        if !sounds && self.settled() {
            self.level = 0.0;
        }
        // (A piece nothing was added to is handed back as it came, to the
        // bit.)
        let mut out = heard;
        for (o, a) in out.iter_mut().zip(added) {
            if a != 0.0 {
                *o += a;
            }
        }
        out
    }

    /// [`KitBody::run`] for pieces heard in stereo, as a kit's node gives
    /// them: the kit is moved by the middle of each, and what is added is
    /// added to both sides alike.
    pub fn run_stereo(&mut self, heard: [(f32, f32); PIECES]) -> [(f32, f32); PIECES] {
        let clean = |x: f32| if x.is_finite() { x } else { 0.0 };
        let heard = heard.map(|(l, r)| (clean(l), clean(r)));
        self.run(heard.map(|(l, r)| 0.5 * (l + r)));
        let mut out = heard;
        for ((l, r), a) in out.iter_mut().zip(self.added) {
            if a != 0.0 {
                *l += a;
                *r += a;
            }
        }
        out
    }

    /// A sample of the wires on a head moving by `head`: their rattle, in
    /// its band, before [`Couplings::wires`].
    fn wires(&mut self, head: f32) -> f32 {
        let measure = self.measure();
        let (rest, stays) = (self.couplings.rest * measure, STAYS * measure);
        let (was, steps) = (self.head_was, f32::from(self.steps));
        self.head_was = head;
        let dt = self.dt / steps;
        let mut rattle = 0.0f32;
        for strand in &mut self.strands {
            if self.snares {
                let mut landed = 0.0;
                for k in 1..=self.steps {
                    let between = was + (head - was) * (f32::from(k) / steps);
                    landed += strand.run(between, rest, stays, dt);
                }
                if landed > 0.0 {
                    strand.rattle = (strand.rattle + landed * self.slap).min(MOST);
                }
            }
            let now = strand.rattle * self.rattle_fall;
            strand.rattle = if now < 1e-9 { 0.0 } else { now };
            rattle += strand.rattle;
        }
        let hiss = if rattle > 0.0 {
            rattle * self.hiss * self.noise.sample()
        } else {
            0.0
        };
        self.band.run(f64::from(hiss)) as f32
    }

    /// What the last sample added to each piece ([`Piece::ALL`]'s order).
    pub fn added(&self) -> [f32; PIECES] {
        self.added
    }

    /// How each head moved last sample ([`Head::ALL`]'s order), before
    /// [`Couplings::sympathy`]: for whoever measures.
    pub fn rings(&self) -> [f32; HEADS] {
        self.rings
    }

    /// The loudest stroke the kit remembers on a drum (the kick, the
    /// snare, the toms). It rises with a stroke at once, falls to 1/e in
    /// three seconds, and is nothing once the whole kit is at rest.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// What the wires' rest is a share of: [`KitBody::level`], and never
    /// less than [`WIRES_FLOOR`] of a full stroke ([`Couplings::full`]).
    pub fn measure(&self) -> f32 {
        self.level.max(WIRES_FLOOR * self.couplings.full)
    }

    /// How many strands of the wires are off the head now.
    pub fn flying(&self) -> usize {
        self.strands.iter().filter(|s| !s.on_head()).count()
    }

    /// How much `piece` is still moving, 0 to 1 ([`Motion::moving`]): the
    /// hats' and the cymbals', 0 for a drum.
    pub fn moving(&self, piece: Piece) -> f32 {
        self.motion(piece).map_or(0.0, Motion::moving)
    }

    /// What a stroke on `piece` now should be scaled by
    /// ([`Motion::answer`]): no change for a drum.
    pub fn answer(&self, piece: Piece) -> Answer {
        self.motion(piece).map_or(
            Answer {
                attack: 1.0,
                wash: 1.0,
            },
            Motion::answer,
        )
    }

    fn motion(&self, piece: Piece) -> Option<&Motion> {
        match piece {
            Piece::Hats => Some(&self.hats),
            Piece::Cymbals => Some(&self.cymbals),
            _ => None,
        }
    }

    /// Whether everything in it is at rest: from here silence in is
    /// silence out and changes nothing.
    pub fn quiet(&self) -> bool {
        self.level == 0.0 && self.settled()
    }

    /// Whether nothing in it moves (it may still remember a stroke).
    fn settled(&self) -> bool {
        self.back == 0.0
            && self.band.quiet()
            && self.shared.iter().all(Mode::quiet)
            && self.heads.iter().all(|h| h.modes.iter().all(Mode::quiet))
            && self.strands.iter().all(|s| s.on_head() && s.rattle == 0.0)
            && self.hats.quiet()
            && self.cymbals.quiet()
    }

    /// Everything stopped where it is, the wires' rattle drawn from its
    /// seed again: as it was made (its tuning, couplings and lever kept).
    pub fn still(&mut self) {
        for head in &mut self.heads {
            for mode in &mut head.modes {
                mode.still();
            }
        }
        for mode in &mut self.shared {
            mode.still();
        }
        for strand in &mut self.strands {
            strand.still();
        }
        self.band.still();
        self.back = 0.0;
        self.noise = White::new(self.seed);
        self.hats.still();
        self.cymbals.still();
        self.level = 0.0;
        self.head_was = 0.0;
        self.added = [0.0; PIECES];
        self.rings = [0.0; HEADS];
    }
}
