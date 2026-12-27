//! A tonewheel organ and the speaker that turns before it. Ninety-one steel
//! wheels turn on one motor, each a near sine by its pickup, geared to the
//! scale by whole teeth (so each is a little off, always the same). A key has
//! nine contacts, one a drawbar, that close one after another onto wheels
//! that are already turning: what a wheel is at as its contact closes is the
//! key's click. The manual has one percussion, a condenser that every key
//! drains and that fills again only when none is down. Then a scanner that
//! swirls it, a valve, and the speaker: a horn over 800 Hz and a drum under
//! it, turning opposite ways, each quick to start by its weight, heard by two
//! microphones straight and off the cabinet's walls.
//!
//! Gears as on a Hammond B-3. A rotor heard as a delay that its geometry
//! moves: J. O. Smith et al., "Doppler Simulation and the Leslie" (2002). How
//! big the speaker is, where the microphones stand and how fast it turns are
//! estimates, from no measurement.

use crate::filter::Biquad;
use crate::held;
use crate::noise::White;
use crate::osc::sin_turns;
use crate::part::Part;
use crate::ring::Ring;
use crate::shape::soft;
use crate::tube::{self, own, pole};

/// Its keys (MIDI): sixty-one, C2 to C7.
pub const RANGE: (f32, f32) = (36.0, 96.0);
/// Keys it holds at once.
pub const KEYS: usize = 16;
/// Its drawbars.
pub const BARS: usize = 9;

/// How far from the key each drawbar sounds (half steps): 16', 5 1/3', 8',
/// 4', 2 2/3', 2', 1 3/5', 1 1/3', 1'.
const AWAY: [i32; BARS] = [-12, 7, 0, 12, 19, 24, 28, 31, 36];
/// The drawbar whose wheel is the percussion's: the third harmonic's.
const PING_BAR: usize = 4;

/// Each note's gears, C to B: the motor turns twenty times a second, and a
/// wheel of two teeth more an octave is that times this.
const GEARS: [(f64, f64); 12] = [
    (85.0, 104.0),
    (71.0, 82.0),
    (67.0, 73.0),
    (105.0, 108.0),
    (69.0, 67.0),
    (84.0, 77.0),
    (74.0, 64.0),
    (98.0, 80.0),
    (96.0, 74.0),
    (88.0, 64.0),
    (67.0, 46.0),
    (108.0, 70.0),
];
const MOTOR: f64 = 20.0;
/// The wheels there are, and the lowest a manual's contacts are wired to.
const WHEELS: i32 = 91;
const LOWEST: i32 = 13;

/// How far apart a key's nine contacts close, pressed slowly and fast, and
/// how far apart they open (s).
const APART: (f32, f32) = (0.006, 0.0015);
const OPENS: f32 = 0.002;
/// How quickly a contact is through, and what it would be without its click
/// (s).
const THROUGH: f32 = 0.000_08;
const GENTLE: f32 = 0.004;
/// A worn contact opens again so long after it has closed, for so long (s).
const BOUNCE: (f32, f32) = (0.000_9, 0.000_5);
/// What keys that share a wheel take from each other.
const ROBS: f32 = 0.18;
/// How loud the percussion is against a full drawbar, how long it falls (s to
/// -60 dB) and how soon it is full again with no key down (s).
const PING: (f32, f32, f32) = (0.9, 0.9, 0.03);
/// The scanner: turns a second, and its line's longest (s).
const SCANNER: (f32, f32) = (6.87, 0.001_05);
/// What is heard of the wheels no key asks for, against a full drawbar.
const LEAKS: f32 = 0.003;
const LEAKY: [i32; 8] = [22, 35, 41, 50, 58, 63, 70, 79];

/// Where the horn takes over from the drum (Hz).
const CROSSES: f32 = 800.0;
/// Turns a second, slow and fast: the horn, the drum.
const HORN: (f32, f32) = (0.8, 6.8);
const DRUM: (f32, f32) = (0.67, 5.7);
/// How soon they get up and down to it (s to within a third).
const HORN_TAKES: (f32, f32) = (0.45, 0.6);
const DRUM_TAKES: (f32, f32) = (1.9, 1.6);
/// How far out they sound (m; estimates).
const HORN_REACH: f32 = 0.19;
const DRUM_REACH: f32 = 0.12;
/// How far to either side of the speaker the two microphones are (m), how far
/// before it they stand near and far, what of the way there they go between two
/// looks, and what one hears a metre off (it is turned up as it is further). Then the cabinet's back and side walls.
const WIDE: f32 = 0.45;
const STAND: (f32, f32) = (0.55, 2.2);
const WALKS: f32 = 0.002;
const HEARS: f32 = 0.844;
const BACK: f32 = -0.33;
const SIDE: f32 = 0.38;
/// Samples between two looks at where the speaker has turned to.
const LOOKS: u32 = 16;
const SOUND: f32 = 343.0;

/// How far the valve's own rise is taken back as it is driven.
const EVENS: f32 = 0.35;

const GAIN: f32 = 0.0211;

/// Wheel `n`'s pitch (Hz), 1 to 91. The last seven have 192 teeth, and the
/// gears of the notes a fourth over theirs.
pub fn wheel(n: i32) -> f64 {
    let n = n.clamp(1, WHEELS) - 1;
    let (teeth, gears) = if n < 84 {
        (f64::from(2 << (n / 12)), n % 12)
    } else {
        (192.0, n - 84 + 5)
    };
    let (drives, driven) = GEARS.get(gears as usize).copied().unwrap_or((1.0, 1.0));
    MOTOR * teeth * drives / driven
}

/// The wheel drawbar `bar` of key `note` is wired to: where there is none so
/// low or so high, the one an octave in.
pub fn wired(note: i32, bar: usize) -> i32 {
    let mut n = note - RANGE.0 as i32 + LOWEST + AWAY.get(bar).copied().unwrap_or(0);
    while n < LOWEST {
        n += 12;
    }
    while n > WHEELS {
        n -= 12;
    }
    n
}

/// What a player sets on it, sounding or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drawn {
    /// How far each drawbar is out (0 to 1: eight steps of 3 dB).
    pub bars: [f32; BARS],
    /// How much of the percussion there is (0 to 2, 1 its own).
    pub ping: f32,
    /// How long that rings, how quick the scanner is and how quick the speaker,
    /// times their own (0.2 to 4, 0.25 to 3, 0.4 to 2).
    pub rings: f32,
    pub swirls: f32,
    pub turns: f32,
    /// How deep the scanner swirls it (0 to 1).
    pub chorus: f32,
    /// How fast the speaker turns (0 slow, 1 fast), and whether it sees to
    /// that itself: fast under three keys and more.
    pub spin: f32,
    pub auto: bool,
    /// How far from the speaker it is heard (0 near, 1 across the room).
    pub far: f32,
    /// How hard the valve is driven (dB, 0 to 36).
    pub drive: f32,
    /// How loud its keys click, times their own (0 to 4).
    pub knock: f32,
    /// -1 new, 0 its own, 1 worn: what leaks, and contacts that bounce.
    pub age: f32,
}

impl Drawn {
    /// Jazz's: the first three out, the speaker slow.
    pub const JAZZ: Drawn = Drawn {
        bars: [1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        ping: 1.0,
        rings: 1.0,
        swirls: 1.0,
        turns: 1.0,
        chorus: 0.0,
        spin: 0.0,
        auto: false,
        far: 0.0,
        drive: 0.0,
        knock: 1.0,
        age: 0.0,
    };

    fn held(self) -> Drawn {
        Drawn {
            bars: self.bars.map(|b| held(b, 0.0, 1.0, 0.0)),
            ping: held(self.ping, 0.0, 2.0, 1.0),
            rings: held(self.rings, 0.2, 4.0, 1.0),
            swirls: held(self.swirls, 0.25, 3.0, 1.0),
            turns: held(self.turns, 0.4, 2.0, 1.0),
            chorus: held(self.chorus, 0.0, 1.0, 0.0),
            spin: held(self.spin, 0.0, 1.0, 0.0),
            auto: self.auto,
            far: held(self.far, 0.0, 1.0, 0.0),
            drive: held(self.drive, 0.0, 36.0, 0.0),
            knock: held(self.knock, 0.0, 4.0, 1.0),
            age: held(self.age, -1.0, 1.0, 0.0),
        }
    }
}

/// How loud a drawbar drawn so far is: 3 dB a step of its eight, and nothing
/// when it is in.
fn loud(bar: f32) -> f32 {
    // (Under the first step it slides in.)
    let step = (bar * 8.0).clamp(0.0, 8.0);
    10f32.powf(-3.0 * (8.0 - step.max(1.0)) / 20.0) * step.min(1.0)
}

/// One of a key's contacts.
#[derive(Clone, Copy, Debug, Default)]
struct Contact {
    wheel: i32,
    phase: f32,
    turns: f32,
    /// How loud its wheel is, what other keys leave of it, and how far it is
    /// from a sine.
    loud: f32,
    left: f32,
    bent: f32,
    /// Samples after its key that it closes, and opens.
    closes: u32,
    opens: u32,
    sharp: f32,
    gentle: f32,
    /// Samples its wheel has turned unheard since `phase`.
    unheard: u32,
}

#[derive(Clone, Copy, Debug)]
struct Key {
    owner: Option<u64>,
    held: bool,
    /// Samples since it went down, or came up.
    since: u32,
    age: u64,
    contacts: [Contact; BARS],
    /// How far the swell pedal is down for it: a little of its touch.
    swell: f32,
    /// The note's own: a bend (half steps, and as a ratio), a level and a tilt.
    asked: f32,
    bend: f32,
    gain: f32,
    tilt: f32,
    dark: f32,
}

impl Key {
    const STILL: Key = Key {
        owner: None,
        held: false,
        since: 0,
        age: 0,
        contacts: [Contact {
            wheel: 0,
            phase: 0.0,
            turns: 0.0,
            loud: 0.0,
            left: 1.0,
            bent: 0.0,
            closes: 0,
            opens: 0,
            sharp: 0.0,
            gentle: 0.0,
            unheard: 0,
        }; BARS],
        swell: 1.0,
        asked: 0.0,
        bend: 1.0,
        gain: 1.0,
        tilt: 0.0,
        dark: 0.0,
    };

    fn sounds(&self) -> bool {
        self.held || self.contacts.iter().any(|c| c.gentle > 1e-5)
    }
}

/// One way the sound takes from a rotor to a microphone, now and by how much
/// it changes a sample.
#[derive(Clone, Copy, Debug, Default)]
struct Path {
    delay: (f32, f32),
    gain: (f32, f32),
    /// How much of its top is left.
    open: (f32, f32),
    dull: f32,
}

crate::restored! {
    /// A horn or a drum that turns.
    #[derive(Clone, Debug)]
    struct Rotor {
        turns: f32,
        speed: f32,
        air: Ring<f32>,
        far: f32,
        /// To each microphone: straight, off the back, off the side.
        paths: [[Path; 3]; 2],
    }
}

/// How a rotor is made.
struct Build {
    reach: f32,
    speeds: (f32, f32),
    takes: (f32, f32),
    /// Which way round it goes.
    way: f32,
    /// What is heard of it from behind, and off a wall (scattered: a wall that
    /// gave back more would put a pure tone out altogether as it turns).
    behind: f32,
    walls: f32,
}

impl Build {
    /// Where it is sent: turns a second.
    fn to(&self, spin: f32, quick: f32) -> f32 {
        quick * (self.speeds.0 + (self.speeds.1 - self.speeds.0) * spin)
    }
}

const HORN_BUILD: Build = Build {
    reach: HORN_REACH,
    speeds: HORN,
    takes: HORN_TAKES,
    way: 1.0,
    behind: 0.55,
    walls: 0.12,
};
const DRUM_BUILD: Build = Build {
    reach: DRUM_REACH,
    speeds: DRUM,
    takes: DRUM_TAKES,
    way: -1.0,
    behind: 0.8,
    walls: 0.12,
};

impl Rotor {
    fn new(rate: f32, build: &Build, turns: f32, far: f32) -> Rotor {
        let mut rotor = Rotor {
            turns,
            speed: build.speeds.0,
            // (Off the far wall is under 2 m longer than straight.)
            air: Ring::new((rate * (STAND.1 + 2.0) / SOUND) as usize + 8),
            far,
            paths: [[Path::default(); 3]; 2],
        };
        rotor.look(rate, build);
        for path in rotor.paths.iter_mut().flatten() {
            path.delay = (path.delay.0 + LOOKS as f32 * path.delay.1, 0.0);
            path.gain = (path.gain.0 + LOOKS as f32 * path.gain.1, 0.0);
            path.open = (path.open.0 + LOOKS as f32 * path.open.1, 0.0);
        }
        rotor
    }

    /// Turns it on by the samples between two looks, and sees where that
    /// leaves every path.
    fn turn(&mut self, rate: f32, build: &Build, (spin, quick): (f32, f32)) {
        let to = build.to(spin, quick);
        let takes = if to > self.speed {
            build.takes.0
        } else {
            build.takes.1
        };
        let part = LOOKS as f32 / rate;
        self.speed += (to - self.speed) * (part / takes).min(1.0);
        self.turns = (self.turns + build.way * self.speed * part).rem_euclid(1.0);
        self.look(rate, build);
    }

    fn look(&mut self, rate: f32, build: &Build) {
        let (sin, cos) = (sin_turns(self.turns), sin_turns(self.turns + 0.25));
        let at = (build.reach * cos, build.reach * sin);
        let step = 1.0 / LOOKS as f32;
        let loud = HEARS * WIDE.hypot(self.far);
        for (ways, way) in self.paths.iter_mut().zip([-1.0, 1.0]) {
            let (mic, side) = ((way * WIDE, self.far), way * SIDE);
            // (A wall is a second speaker behind it, turning the other way:
            // the back, and the side nearer this microphone.)
            let images = [
                (at, (cos, sin), 1.0),
                ((at.0, 2.0 * BACK - at.1), (cos, -sin), build.walls),
                ((2.0 * side - at.0, at.1), (-cos, sin), build.walls),
            ];
            for (path, (from, faces, gives)) in ways.iter_mut().zip(images) {
                let (x, y) = (mic.0 - from.0, mic.1 - from.1);
                let far = x.hypot(y).max(0.05);
                let facing = 0.5 + 0.5 * (x * faces.0 + y * faces.1) / far;
                let to = (
                    far / SOUND * rate,
                    gives * (loud / far) * (build.behind + (1.0 - build.behind) * facing),
                    0.25 + 0.75 * facing,
                );
                path.delay.1 = (to.0 - path.delay.0) * step;
                path.gain.1 = (to.1 - path.gain.0) * step;
                path.open.1 = (to.2 - path.open.0) * step;
            }
        }
    }

    fn run(&mut self, x: f32, dulls: f32) -> [f32; 2] {
        self.air.push(x);
        let air = &self.air;
        self.paths.each_mut().map(|ways| {
            let mut y = 0.0;
            for p in ways {
                p.delay.0 += p.delay.1;
                p.gain.0 += p.gain.1;
                p.open.0 += p.open.1;
                let came = air.read(p.delay.0);
                p.dull += dulls * (came - p.dull);
                y += p.gain.0 * (p.dull + p.open.0 * (came - p.dull));
            }
            y
        })
    }
}

crate::restored! {
    /// The speaker: a horn and a drum that turn, heard by two microphones.
    #[derive(Clone, Debug)]
    pub struct Speaker {
        rate: f32,
        low: Biquad,
        high: Biquad,
        voice: Biquad,
        horn: Rotor,
        drum: Rotor,
        looks: u32,
        dulls: (f32, f32),
        /// How fast it is sent to turn, 0 slow to 1 fast: it takes its time.
        pub spin: f32,
        /// Its speeds, times their own.
        pub quick: f32,
        /// How far from it the microphones are sent (0 to 1).
        pub far: f32,
    }
}

impl Speaker {
    /// Heard by two microphones `far` from it (0 near, 1 across the room): near,
    /// it swings from side to side; further off it does so less, and still
    /// swells.
    pub fn new(rate: f32, far: f32) -> Speaker {
        let at = STAND.0 + (STAND.1 - STAND.0) * far;
        let rate = tube::rate(rate);
        let half = std::f32::consts::FRAC_1_SQRT_2;
        Speaker {
            rate,
            low: Biquad::lowpass(rate, CROSSES, half),
            high: Biquad::highpass(rate, CROSSES, half),
            voice: Biquad::lowpass(rate, 5200.0, 0.9),
            horn: Rotor::new(rate, &HORN_BUILD, 0.0, at),
            drum: Rotor::new(rate, &DRUM_BUILD, 0.3, at),
            looks: 0,
            dulls: (pole(rate, 1800.0), pole(rate, 400.0)),
            spin: 0.0,
            quick: 1.0,
            far,
        }
    }

    /// As if it had long been turning as it is sent to.
    fn settle(&mut self) {
        let at = |b: &Build| b.to(self.spin, self.quick);
        (self.horn.speed, self.drum.speed) = (at(&HORN_BUILD), at(&DRUM_BUILD));
        self.horn.far = STAND.0 + (STAND.1 - STAND.0) * self.far;
    }

    /// One sample in, left and right out.
    pub fn run(&mut self, x: f32) -> (f32, f32) {
        if self.looks == 0 {
            self.looks = LOOKS;
            let at = STAND.0 + (STAND.1 - STAND.0) * self.far;
            self.horn.far += WALKS * (at - self.horn.far);
            self.drum.far = self.horn.far;
            self.horn
                .turn(self.rate, &HORN_BUILD, (self.spin, self.quick));
            self.drum
                .turn(self.rate, &DRUM_BUILD, (self.spin, self.quick));
        }
        self.looks -= 1;
        let high = self.high.run(x);
        let high = self.voice.run(high);
        let low = self.low.run(x);
        let [hl, hr] = self.horn.run(high, self.dulls.0);
        let [dl, dr] = self.drum.run(low, self.dulls.1);
        // (A horn is louder than a cone behind a drum.)
        (1.3 * hl + dl, 1.3 * hr + dr)
    }
}

crate::restored! {
    /// The organ. Nothing allocates after it is made.
    #[derive(Clone, Debug)]
    pub struct Tonewheels {
        rate: f32,
        seed: u32,
        /// Samples its motor has turned.
        clock: u64,
        keys: [Key; KEYS],
        pressed: u64,
        drawn: Drawn,
        /// Its drawbars and its drive as factors, and as they are now.
        to_bars: [f32; BARS],
        to_drive: (f32, f32),
        /// Nothing has been heard of it since it was made: what is set is so at
        /// once.
        fresh: bool,
        bars: [f32; BARS],
        set: f32,
        knock: f32,
        age: f32,
        /// The percussion's condenser, and what of it is heard.
        charge: f32,
        ping: f32,
        falls: f32,
        fills: f32,
        leak: f32,
        leaks: [(f32, f32); LEAKY.len()],
        through: f32,
        gentle: f32,
        /// How long three keys have been down.
        chord: u32,
        /// The scanner's line, how far round it is, how deep it is.
        line: Ring<f32>,
        scans: f32,
        chorus: f32,
        lined: f32,
        line_pole: f32,
        drive: (f32, f32),
        blocked: f32,
        blocks: f32,
        tilts: f32,
        speaker: Speaker,
        hiss: White,
    }
}

impl Tonewheels {
    pub fn new(rate: f32, seed: u32) -> Tonewheels {
        let rate = tube::rate(rate);
        let leaks = LEAKY.map(|n| (own(seed, n as u32, 3), (wheel(n) / f64::from(rate)) as f32));
        Tonewheels {
            rate,
            seed,
            clock: 0,
            keys: [Key::STILL; KEYS],
            pressed: 0,
            drawn: Drawn::JAZZ,
            to_bars: Drawn::JAZZ.bars.map(loud),
            to_drive: (1.0, 1.0),
            fresh: true,
            bars: Drawn::JAZZ.bars.map(loud),
            set: pole(rate, 30.0),
            knock: 1.0,
            age: 0.0,
            charge: 1.0,
            ping: 0.0,
            falls: 0.001f32.powf(1.0 / (PING.1 * rate)),
            fills: 1.0 / (PING.2 * rate),
            leak: 0.0,
            leaks,
            through: 1.0 - (-1.0 / (THROUGH * rate)).exp(),
            gentle: 1.0 - (-1.0 / (GENTLE * rate)).exp(),
            chord: 0,
            line: Ring::new((SCANNER.1 * rate) as usize + 8),
            scans: 0.0,
            chorus: 0.0,
            lined: 0.0,
            line_pole: pole(rate, 5500.0),
            drive: (1.0, 1.0),
            blocked: 0.0,
            blocks: pole(rate, 18.0),
            tilts: pole(rate, 1500.0),
            speaker: Speaker::new(rate, 0.0),
            hiss: White::new(seed ^ 0x5EED),
        }
    }

    /// What its player has set, from now.
    pub fn draw(&mut self, drawn: Drawn) {
        let drawn = drawn.held();
        if drawn != self.drawn {
            self.drawn = drawn;
            self.falls = 0.001f32.powf(1.0 / (PING.1 * drawn.rings * self.rate));
            self.to_bars = drawn.bars.map(loud);
            // (Driven, it is about as loud, and breaks up.)
            let drive = 10f32.powf(drawn.drive / 20.0);
            self.to_drive = (drive, drive.powf(-EVENS));
        }
        if self.fresh {
            self.settle();
        }
    }

    /// All that is set, reached: the speaker has long been turning.
    fn settle(&mut self) {
        let d = self.drawn;
        self.bars = self.to_bars;
        (self.knock, self.age, self.chorus) = (d.knock, d.age, d.chorus);
        self.drive = self.to_drive;
        self.speaker.spin = if d.auto { 0.0 } else { d.spin };
        (self.speaker.far, self.speaker.quick) = (d.far, d.turns);
        self.speaker.settle();
    }

    /// A key goes down (`false` where it has none so low or high): `vel` is
    /// how fast, which its click hears, and the swell pedal a little. One that has long been down
    /// (`entered`) neither clicks nor pings.
    pub fn play(&mut self, note: f32, vel: f32, owner: u64, entered: bool) -> bool {
        if !(RANGE.0 - 0.5..RANGE.1 + 0.5).contains(&note) {
            return false;
        }
        self.fresh = false;
        self.pressed += 1;
        let quiet = self.keys.iter().position(|k| !k.sounds());
        let oldest = || {
            let all = self.keys.iter().enumerate();
            all.min_by_key(|(_, k)| (k.held, k.age)).map(|(k, _)| k)
        };
        let Some(at) = quiet.or_else(oldest) else {
            return false;
        };
        let vel = if vel.is_finite() {
            vel.clamp(0.0, 1.0)
        } else {
            0.7
        };
        let (rate, seed, clock) = (self.rate, self.seed, self.clock);
        let key = note.round();
        // (A key between two is the nearer one's, bent.)
        let off = ((note - key) / 12.0).exp2();
        let apart = (APART.0 + (APART.1 - APART.0) * vel) * rate;
        let Some(k) = self.keys.get_mut(at) else {
            return false;
        };
        let already = if entered { 1.0 } else { 0.0 };
        *k = Key {
            owner: Some(owner),
            held: true,
            since: if entered { rate as u32 } else { 0 },
            age: self.pressed,
            swell: 0.7 + 0.3 * vel,
            ..Key::STILL
        };
        for (bar, c) in k.contacts.iter_mut().enumerate() {
            let n = wired(key as i32, bar);
            let hz = wheel(n);
            let place = key as u32 * 16 + bar as u32;
            // (Where the wheel is by now, wherever it began.)
            let turned = (clock as f64 * hz / f64::from(rate)).fract();
            // (A low wheel is hardly filtered; every one is set by hand, to a
            // decibel or so; the top falls away.)
            let low = ((30 - n) as f32 / 18.0).clamp(0.0, 1.0);
            let top = ((n - 60) as f32 / 31.0).clamp(0.0, 1.0);
            *c = Contact {
                wheel: n,
                phase: (turned as f32 + own(seed, n as u32, 1)).fract(),
                turns: (hz / f64::from(rate)) as f32 * off,
                loud: (1.0 - 0.35 * top) * (0.9 + 0.2 * own(seed, n as u32, 2)),
                left: 1.0,
                bent: 0.02 + 0.1 * low,
                closes: (apart * own(seed, place, 4)) as u32,
                opens: (OPENS * rate * own(seed, place, 5)) as u32,
                sharp: already,
                gentle: already,
                unheard: 0,
            };
        }
        self.rob();
        true
    }

    /// `owner`'s key comes up.
    pub fn let_go(&mut self, owner: u64) -> bool {
        let of = |k: &&mut Key| k.held && k.owner == Some(owner);
        let Some(k) = self.keys.iter_mut().find(of) else {
            return false;
        };
        (k.held, k.since) = (false, 0);
        self.rob();
        true
    }

    /// Whether `owner`'s key is down.
    pub fn holds(&self, owner: u64) -> bool {
        self.keys.iter().any(|k| k.held && k.owner == Some(owner))
    }

    /// The newest key still down, whoever's it is.
    pub fn newest(&self) -> Option<u64> {
        let held = self.keys.iter().filter(|k| k.held);
        held.max_by_key(|k| k.age).and_then(|k| k.owner)
    }

    /// Keys on one wheel share what it gives.
    fn rob(&mut self) {
        let mut on = [0u8; WHEELS as usize + 1];
        for c in (self.keys.iter().filter(|k| k.held)).flat_map(|k| &k.contacts) {
            if let Some(n) = on.get_mut(c.wheel.max(0) as usize) {
                *n += 1;
            }
        }
        for c in (self.keys.iter_mut().filter(|k| k.held)).flat_map(|k| &mut k.contacts) {
            let n = on.get(c.wheel.max(0) as usize).copied().unwrap_or(1);
            c.left = 1.0 / (1.0 + ROBS * (f32::from(n) - 1.0).max(0.0));
        }
    }

    /// What each key's owner asks of it now: a bend (half steps), a level (a
    /// factor), a tilt (-1 dark, 1 bright).
    pub fn express(&mut self, mut of: impl FnMut(u64) -> (f32, f32, f32)) {
        for k in self.keys.iter_mut().filter(|k| k.held) {
            let Some(owner) = k.owner else { continue };
            let (bend, gain, tilt) = of(owner);
            Self::ask(k, bend, gain, tilt);
        }
    }

    /// The same of one key, as it is let go.
    pub fn express_one(&mut self, owner: u64, (bend, gain, tilt): (f32, f32, f32)) {
        let of = |k: &&mut Key| k.held && k.owner == Some(owner);
        if let Some(k) = self.keys.iter_mut().find(of) {
            Self::ask(k, bend, gain, tilt);
        }
    }

    fn ask(k: &mut Key, bend: f32, gain: f32, tilt: f32) {
        if bend.to_bits() != k.asked.to_bits() {
            k.asked = bend;
            k.bend = if bend.is_finite() {
                (bend.clamp(-24.0, 24.0) / 12.0).exp2()
            } else {
                1.0
            };
        }
        k.gain = held(gain, 0.0, f32::MAX, 1.0);
        k.tilt = held(tilt, -1.0, 1.0, 0.0);
    }

    /// Whether no key is down and none still sounds.
    pub fn quiet(&self) -> bool {
        !self.keys.iter().any(Key::sounds) && self.leak < 1e-5
    }

    /// How fast the horn and the drum turn (Hz).
    pub fn speeds(&self) -> (f32, f32) {
        (self.speaker.horn.speed, self.speaker.drum.speed)
    }

    /// One sample, left and right.
    pub fn run(&mut self) -> (f32, f32) {
        let rate = self.rate;
        self.clock += 1;
        let d = self.drawn;
        for (now, to) in self.bars.iter_mut().zip(self.to_bars) {
            *now += self.set * (to - *now);
        }
        self.knock += self.set * (d.knock - self.knock);
        self.age += self.set * (d.age - self.age);
        self.chorus += self.set * (d.chorus - self.chorus);
        // The percussion: every key down drains one condenser.
        let down = self.keys.iter().filter(|k| k.held).count();
        let heard = if down > 0 { self.charge * d.ping } else { 0.0 };
        self.ping += 0.05 * (heard - self.ping);
        if down > 0 {
            self.charge *= self.falls;
        } else {
            self.charge += self.fills * (1.0 - self.charge);
        }
        // The keys.
        let (through, gentle, knock) = (self.through, self.gentle, self.knock);
        let worn = self.age.max(0.0);
        let bounces = (
            (BOUNCE.0 * rate) as u32,
            ((BOUNCE.0 + BOUNCE.1 * worn) * rate) as u32,
        );
        let settled = ((APART.0 + BOUNCE.0 + BOUNCE.1 + 8.0 * GENTLE) * rate) as u32;
        let pinged = PING.0 * self.ping;
        let mut sum = 0.0;
        for k in &mut self.keys {
            if !k.held && k.owner.is_none() {
                continue;
            }
            let mut y = 0.0;
            let mut left = false;
            // (Its contacts have long been closed.)
            let closed = k.held && k.since > settled;
            for (bar, (c, bar_loud)) in k.contacts.iter_mut().zip(self.bars).enumerate() {
                if closed {
                    (c.sharp, c.gentle) = (1.0, 1.0);
                } else {
                    let on = if k.held {
                        let since = k.since.wrapping_sub(c.closes);
                        k.since >= c.closes && !(bounces.0..bounces.1).contains(&since)
                    } else {
                        k.since < c.opens
                    };
                    let to = if on { 1.0 } else { 0.0 };
                    c.sharp += through * (to - c.sharp);
                    c.gentle += gentle * (to - c.gentle);
                    left |= c.gentle > 1e-5;
                }
                let ping = if bar == PING_BAR { pinged } else { 0.0 };
                let of = bar_loud * c.left + ping;
                c.unheard = c.unheard.saturating_add(1);
                if of > 1e-5 {
                    c.phase += c.unheard as f32 * c.turns * k.bend;
                    c.phase -= c.phase.floor();
                    c.unheard = 0;
                    let s = sin_turns(c.phase);
                    let shaped = s * (1.0 + c.bent * s * (0.4 + s));
                    let on = c.gentle + knock * (c.sharp - c.gentle);
                    y += of * c.loud * on * shaped;
                }
            }
            k.since = k.since.saturating_add(1);
            k.dark += self.tilts * (y - k.dark);
            if k.tilt != 0.0 {
                y = k.dark + (1.0 + k.tilt) * (y - k.dark);
            }
            sum += k.swell * k.gain * y;
            if !k.held && !left {
                k.owner = None;
            }
        }
        // The wheels nobody asks for, and the hiss, through what is closed.
        let leaks = if down > 0 {
            LEAKS * (4.0 * self.age).exp2() * (down as f32).sqrt()
        } else {
            0.0
        };
        self.leak += gentle * (leaks - self.leak);
        if self.leak > 1e-6 {
            let mut y = 0.3 * self.hiss.sample();
            for (at, by) in &mut self.leaks {
                *at += *by;
                *at -= at.floor();
                y += sin_turns(*at);
            }
            sum += self.leak * y;
        }
        // The scanner: a line of coils and condensers, read back and forth.
        self.lined += self.line_pole * (sum - self.lined);
        self.line.push(self.lined);
        self.scans += SCANNER.0 * d.swirls / rate;
        self.scans -= self.scans.floor();
        if self.chorus > 1e-4 {
            let far = SCANNER.1 * rate * (0.5 + 0.45 * sin_turns(self.scans));
            let mix = 0.5 * self.chorus;
            sum = (1.0 - mix) * sum + mix * self.line.read(far + 1.0);
        }
        // The valve: one half of the wave gives way before the other.
        self.drive.0 += self.set * (self.to_drive.0 - self.drive.0);
        self.drive.1 += self.set * (self.to_drive.1 - self.drive.1);
        let push = 0.22 * self.drive.0;
        let lean = 0.18;
        let y = (soft(push * sum + lean) - soft(lean)) * self.drive.1 / 0.22;
        self.blocked += self.blocks * (y - self.blocked);
        let y = y - self.blocked;
        // (By itself it is fast once three keys have been down half a second.)
        self.chord = if down >= 3 {
            self.chord.saturating_add(1)
        } else {
            0
        };
        self.speaker.spin = match d.auto {
            true => f32::from(self.chord as f32 > 0.5 * rate),
            false => d.spin,
        };
        (self.speaker.far, self.speaker.quick) = (d.far, d.turns);
        let (l, r) = self.speaker.run(y);
        (GAIN * l, GAIN * r)
    }
}

crate::restore_copy!(Key, Path, Drawn);
