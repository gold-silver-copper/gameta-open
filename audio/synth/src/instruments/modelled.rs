//! What each instrument sounds like: the sound a stroke makes as a
//! [`Patch`] (modes of a membrane, a bar, a kettle or a bell; a string; a
//! filtered noise; a tone). Percussion first: most instruments are modelled
//! bodies struck by a hand, a stick or a padded beater.

use crate::instruments::Model as Instr;
use crate::instruments::synth::Pass;
use crate::instruments::synth::{Mode, NoiseLayer, Patch, StringLayer, Tone, Wave, m};
use dsp::Part as _;
use dsp::{AdaaTanh, Compressor, DrumTone, MetalTone, OnePole, Reverb};
use seed::Rng;

/// Ideal circular membrane: the first ten mode ratios.
const MEMB: [f32; 10] = dsp::MEMBRANE;

/// One stroke to sound.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub stroke: u8,
    /// 0..1.2: how hard.
    pub vel: f32,
    /// The pitch for pitched instruments, the head's tuning for drums.
    pub hz: f32,
    /// How long the step lasts in seconds (holds, tremolo, strums).
    pub dur: f32,
}

/// A note an instrument asks for: a patch, a delay in seconds, a gain.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub patch: Patch,
    pub delay: f32,
    pub gain: f32,
}

fn body(freq: f32, mallet: f32, modes: &[Mode]) -> Patch {
    Patch {
        freq,
        mallet,
        ..Patch::SILENT
    }
    .with_modes(modes)
}

fn membrane(freq: f32, t60: f32, tilt: f32, count: usize) -> Patch {
    let mut modes = [Mode::default(); 10];
    for (i, (slot, r)) in modes.iter_mut().zip(MEMB).enumerate().take(count) {
        let k = i as f32;
        *slot = m(
            r,
            (1.0 / (1.0 + k * tilt)) * if i == 0 { 1.0 } else { 0.7 },
            t60 / (1.0 + k * 0.5),
        );
    }
    body(freq, 0.004, &modes)
}

fn noise(amp: f32, pass: Pass, cut: f32, q: f32, attack: f32, decay: f32) -> NoiseLayer {
    NoiseLayer {
        amp,
        attack,
        decay,
        pass,
        cut,
        q,
        bursts: 1,
        gap: 0.0,
        grain: 0.0,
        circle: 0.0,
    }
}

fn string(freq: f32, t60: f32, bright: f32, pos: f32) -> Patch {
    Patch {
        freq,
        string: StringLayer {
            amp: 1.0,
            t60,
            bright,
            pos,
        },
        ..Patch::SILENT
    }
}

/// A cowbell's modes (ratio to its lowest, amplitude), and an iron bell's
/// (an agogo's, a gankogui's): what a kit's bells strike too.
pub(crate) const COWBELL: [(f32, f32); 5] = [
    (1.0, 1.0),
    (1.504, 0.7),
    (2.03, 0.45),
    (2.93, 0.25),
    (3.62, 0.12),
];
pub(crate) const IRON_BELL: [(f32, f32); 5] = [
    (1.0, 1.0),
    (2.41, 0.5),
    (3.94, 0.25),
    (5.33, 0.12),
    (6.9, 0.06),
];

fn bell(freq: f32, mallet: f32, t: f32, ratios: &[(f32, f32)]) -> Patch {
    let mut modes = [Mode::default(); 10];
    for (i, (slot, (r, a))) in modes.iter_mut().zip(ratios).enumerate() {
        *slot = m(*r, *a, t / (1.0 + i as f32 * 0.4));
    }
    body(freq, mallet, &modes)
}

/// A kick or a snare: the head's note in Hz, the seconds it rings (a
/// kick's body, a snare's wires), and how much it snaps (the beater's
/// click, the wires' crack), 1 the studio kit's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub hz: f32,
    pub ring: f32,
    pub snap: f32,
}

/// How a kit's drums are kept, against the studio kit's at 1: how much
/// its heads are damped (tape, a pillow, old heads: over 1 the high modes
/// are gone sooner and the drum is drier; under 1 they ring on in an open
/// shell), and how dull what strikes them is (felt and soft tips over 1,
/// wood and hard plastic under).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    pub damp: f32,
    pub dull: f32,
}

/// The room, compressor and tape a whole kit is printed through
/// ([`Glued`]): a break lifted off a record is the kit as one sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glue {
    /// The room: its size against [`dsp::Reverb`]'s, the seconds it rings,
    /// and how loud it is against the kit.
    pub size: f32,
    pub ring: f32,
    pub room: f32,
    /// The compressor: the level it presses from, how many to one, and
    /// the seconds it takes to press and to let go. What it takes off a
    /// kick it takes off the hats with it, and the room comes up between
    /// strokes as it lets go.
    pub threshold: f32,
    pub ratio: f32,
    pub attack: f32,
    pub release: f32,
    /// How much of the kit goes through the compressor, against straight
    /// to the tape beside it (1: all of it): what goes straight keeps the
    /// stick's crack and the beater's click whole.
    pub pressed: f32,
    /// How loud it comes out, and the level the tape flattens toward.
    pub makeup: f32,
    pub ceiling: f32,
}

impl Glue {
    /// The break kit's: a small dead room under the kit (its return
    /// all over 350 Hz), a compressor slow enough to let the crack
    /// through before it presses and quick enough to let go between
    /// sixteenths at 175 bpm, with the kit straight beside it, and warm
    /// tape.
    pub const BREAK: Glue = Glue {
        size: 0.7,
        ring: 0.24,
        room: 0.55,
        threshold: 0.38,
        ratio: 3.2,
        attack: 0.013,
        release: 0.065,
        pressed: 0.65,
        makeup: 1.23,
        ceiling: 2.4,
    };

    /// The same with every number one a bus can run at: what is no
    /// number is nothing asked for (no room, nothing pressed, as loud out
    /// as in, tape that flattens toward full scale), and what is without
    /// end the most there is of it.
    fn sane(self) -> Glue {
        let number = |x: f32, or: f32, low: f32, high: f32| {
            if x.is_nan() { or } else { x.clamp(low, high) }
        };
        Glue {
            size: number(self.size, 1.0, 0.1, 2.0),
            ring: number(self.ring, 0.01, 0.01, 10.0),
            room: number(self.room, 0.0, 0.0, 16.0),
            threshold: number(self.threshold, 1.0, 1e-4, 16.0),
            ratio: number(self.ratio, 1.0, 1.0, 100.0),
            attack: number(self.attack, 0.0, 0.0, 10.0),
            release: number(self.release, 0.0, 0.0, 10.0),
            pressed: number(self.pressed, 1.0, 0.0, 1.0),
            makeup: number(self.makeup, 1.0, 0.0, 16.0),
            ceiling: number(self.ceiling, 1.0, 1e-3, 100.0),
        }
    }
}

/// A kit's bus, sounding ([`Glue`]): the two sides of the kit in, the two
/// sides of the record out. The room hears the kit as one microphone in
/// the middle of it does and is nearly as narrow; the compressor follows
/// the low end of the two sides together and presses both alike; the
/// tape (a tanh that does not alias) rounds what is still over. It makes
/// its room once and allocates nothing after.
#[derive(Clone)]
pub struct Glued {
    glue: Glue,
    rate: f32,
    room: Reverb,
    comp: Compressor,
    /// What keeps the room's return over [`ROOM_LOW`] (each side), and
    /// what the compressor listens through.
    low: [OnePole; 2],
    key: [OnePole; 2],
    tape: [AdaaTanh; 2],
    /// How much of it is heard (1, but while it is hushed), what that
    /// falls by a sample while it is hushed, and whether it has fallen
    /// to nothing: then it is shut until the kit is struck again.
    fade: f32,
    fade_step: f32,
    shut: bool,
    /// Frames run, the room's clock: it keeps time while the bus is shut,
    /// so its wander is where it would have been.
    frames: u64,
}

/// Seconds a hushed bus takes to fall silent: as long as its kit's
/// voices take.
const HUSH: f32 = 0.04;

/// How much of the room's side is heard against its middle (it is one
/// microphone's room, and narrow), and the Hz under which none of its
/// return is: the kick and the snare's body stay dry, and in the middle.
const ROOM_WIDTH: f32 = 0.5;
const ROOM_LOW: f32 = 350.0;
/// Hz over which the compressor hears less and less: it is the kick and
/// the snare's head that press the kit, not a cymbal that presses itself.
const KEYED: f32 = 500.0;

impl Glued {
    pub fn new(rate: f32, glue: Glue) -> Glued {
        let glue = glue.sane();
        let rate = if rate.is_finite() && rate > 0.0 {
            rate
        } else {
            dsp::SR
        };
        let mut room = Reverb::new(rate);
        // (A bright room with little low end: what rings on in it is the
        // kit's crack and hiss, not a cymbal's lowest modes.)
        room.set(&[
            glue.ring.clamp(0.1, 30.0),
            0.35,
            0.6,
            0.006,
            0.9,
            350.0,
            0.0,
            glue.size,
        ]);
        Glued {
            glue,
            rate,
            room,
            comp: Glued::comp(rate, glue),
            low: [OnePole::new(rate, ROOM_LOW); 2],
            key: [OnePole::new(rate, KEYED); 2],
            tape: [AdaaTanh::default(); 2],
            fade: 1.0,
            fade_step: 0.0,
            shut: false,
            frames: 0,
        }
    }

    fn comp(rate: f32, glue: Glue) -> Compressor {
        let mut c = Compressor::new(rate);
        let threshold = (20.0 * glue.threshold.max(1e-3).log10()).clamp(-60.0, 0.0);
        c.set(&[
            threshold,
            glue.ratio.clamp(1.0, 30.0),
            glue.attack.clamp(0.000_1, 0.5),
            glue.release.clamp(0.005, 3.0),
            6.0,
            0.0,
        ]);
        c
    }

    /// Lets go of what sounds in it: it falls silent over `HUSH`
    /// seconds (no click), then is empty (no room left ringing, nothing
    /// still pressed) and shut until [`Glued::wake`]. It allocates
    /// nothing.
    pub fn hush(&mut self) {
        if !self.shut && self.fade_step == 0.0 {
            self.fade_step = 1.0 / (HUSH * self.rate);
        }
    }

    /// Whether it has fallen silent and is shut.
    pub fn shut(&self) -> bool {
        self.shut
    }

    /// Shut at once (silent until [`Glued::wake`]).
    pub fn close(&mut self) {
        self.shut = true;
    }

    /// Opens it for a new stroke: one hushed (falling still, or shut) is
    /// as when it was made, so the stroke is in an empty room and under a
    /// compressor that presses nothing yet. Nothing to one never hushed.
    pub fn wake(&mut self) {
        if self.shut || self.fade_step > 0.0 {
            self.reset();
        }
    }

    /// At rest, as when it was made (but the room's wander, which keeps
    /// its time), and open.
    fn reset(&mut self) {
        self.room.reset();
        self.comp = Glued::comp(self.rate, self.glue);
        self.low = [OnePole::new(self.rate, ROOM_LOW); 2];
        self.key = [OnePole::new(self.rate, KEYED); 2];
        self.tape = [AdaaTanh::default(); 2];
        (self.fade, self.fade_step, self.shut) = (1.0, 0.0, false);
    }

    /// One sample of the kit, left and right, through it. (A sample that
    /// is no number is silence.)
    pub fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        let now = self.frames;
        self.frames += 1;
        if self.shut {
            return (0.0, 0.0);
        }
        self.room.clock(now);
        let g = self.glue;
        let sound = |x: f32| if x.is_finite() { x } else { 0.0 };
        let (l, r) = (sound(l), sound(r));
        let m = 0.5 * (l + r);
        let [wl, wr] = self.room.run([m, m]);
        let [low_l, low_r] = &mut self.low;
        let (wl, wr) = (low_l.high(wl), low_r.high(wr));
        let (middle, side) = (0.5 * (wl + wr), 0.5 * (wl - wr) * ROOM_WIDTH);
        let (l, r) = (l + g.room * (middle + side), r + g.room * (middle - side));
        let [first, second] = &mut self.key;
        let heard = second.run(first.run(0.5 * (l + r)));
        // (The compressor's gain: what it makes of full scale, keyed by what it hears.)
        let [pressed, _] = self.comp.run_keyed([1.0, 1.0], [heard, heard]);
        let gain = (1.0 - g.pressed + g.pressed * pressed) * g.makeup;
        let ceiling = g.ceiling;
        let [tl, tr] = &mut self.tape;
        let fade = self.fade;
        let out = (
            tl.run(l * gain / ceiling) * ceiling * fade,
            tr.run(r * gain / ceiling) * ceiling * fade,
        );
        if self.fade_step > 0.0 {
            self.fade = (fade - self.fade_step).max(0.0);
            if self.fade == 0.0 {
                self.reset();
                self.shut = true;
            }
        }
        out
    }
}

/// The drums a kit is made of. Every kit plays the same strokes (kick,
/// snare, ghost, hat, open hat, ride, crash, china, high/mid/floor toms);
/// which drums they land on is this.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drums {
    pub kick: Skin,
    pub snare: Skin,
    pub shell: Shell,
    /// What the whole kit is printed through, if anything.
    pub glue: Option<Glue>,
    /// Nominal pitches (Hz) of high, middle and floor toms.
    pub toms: [f32; 3],
    /// The war drum (a big low drum, marched on) and the kettle drum (a
    /// timpani, tuned by the stroke): `snap` is how hard the mallet is.
    pub war: Skin,
    pub kettle: Skin,
    pub hat: MetalTone,
    pub ride: MetalTone,
    pub crash: MetalTone,
    pub china: MetalTone,
}

impl Drums {
    /// "drum kit": a 22 inch kick, a 14 inch snare tuned in the middle,
    /// 14 inch hats, a 20 inch ride, a 17 inch crash, a 16 inch china.
    pub const STUDIO: Drums = Drums {
        kick: Skin {
            hz: 56.0,
            ring: 0.40,
            snap: 1.0,
        },
        snare: Skin {
            hz: 195.0,
            ring: 0.20,
            snap: 1.0,
        },
        shell: Shell {
            damp: 1.0,
            dull: 1.0,
        },
        glue: None,
        toms: crate::instruments::storm::TOMS,
        war: Skin {
            hz: 72.0,
            ring: 0.9,
            snap: 1.0,
        },
        kettle: Skin {
            hz: crate::instruments::storm::KETTLE,
            ring: 2.6,
            snap: 1.0,
        },
        hat: MetalTone::HAT,
        ride: MetalTone::RIDE,
        crash: MetalTone::CRASH,
        china: MetalTone::CHINA,
    };
    /// "deep kit": everything a size up and tuned down, in open shells
    /// under soft beaters. A 24 inch kick that booms, a deep snare with
    /// loose wires, big thin dark cymbals that wash and ring on (doom,
    /// slow thall).
    pub const DEEP: Drums = Drums {
        kick: Skin {
            hz: 44.0,
            ring: 0.62,
            snap: 0.75,
        },
        snare: Skin {
            hz: 155.0,
            ring: 0.30,
            snap: 0.75,
        },
        shell: Shell {
            damp: 0.65,
            dull: 1.3,
        },
        glue: None,
        toms: [138.0, 98.0, 68.0],
        war: Skin {
            hz: 60.0,
            ring: 1.3,
            snap: 0.7,
        },
        kettle: Skin {
            hz: crate::instruments::storm::KETTLE,
            ring: 3.4,
            snap: 0.7,
        },
        hat: MetalTone {
            wash: 0.65,
            sizzle: 0.35,
            ..MetalTone::HAT.sized(1.22)
        },
        ride: MetalTone {
            clang: 0.2,
            stick: 1.2,
            ..MetalTone::RIDE.sized(1.18)
        },
        crash: MetalTone {
            wash: 0.72,
            ..MetalTone::CRASH.sized(1.28)
        },
        china: MetalTone::CHINA.sized(1.22),
    };
    /// "snap kit": small and tight, its heads taped down under hard
    /// beaters. A short kick that is mostly beater, a high snare that
    /// cracks, small thick bright cymbals out of the way at once (fast,
    /// dense riffs).
    pub const SNAP: Drums = Drums {
        kick: Skin {
            hz: 68.0,
            ring: 0.25,
            snap: 1.35,
        },
        snare: Skin {
            hz: 235.0,
            ring: 0.13,
            snap: 1.35,
        },
        shell: Shell {
            damp: 1.5,
            dull: 0.75,
        },
        glue: None,
        toms: [180.0, 132.0, 96.0],
        war: Skin {
            hz: 86.0,
            ring: 0.6,
            snap: 1.4,
        },
        kettle: Skin {
            hz: crate::instruments::storm::KETTLE,
            ring: 1.7,
            snap: 1.4,
        },
        hat: MetalTone {
            wash: 0.42,
            ..MetalTone::HAT.sized(0.84)
        },
        ride: MetalTone {
            wash: 0.18,
            stick: 2.3,
            ..MetalTone::RIDE.sized(0.78)
        },
        crash: MetalTone {
            trash: 0.15,
            ..MetalTone::CRASH.sized(0.80)
        },
        china: MetalTone::CHINA.sized(0.76),
    };
    /// "break kit": a funk break off a record, pitched up for breakcore
    /// and jungle — a small old kit with dry taped heads (short punchy
    /// kick, tight snare cracking around 220 Hz and 2–5 kHz, crisp hats,
    /// bright tight ride), all of it in one small room, pressed by a
    /// compressor and printed to tape ([`Glue::BREAK`]).
    pub const BREAK: Drums = Drums {
        kick: Skin {
            hz: 76.0,
            ring: 0.21,
            snap: 1.55,
        },
        snare: Skin {
            hz: 222.0,
            ring: 0.11,
            snap: 1.3,
        },
        shell: Shell {
            damp: 1.9,
            dull: 0.85,
        },
        glue: Some(Glue::BREAK),
        toms: [210.0, 155.0, 112.0],
        war: Skin {
            hz: 96.0,
            ring: 0.45,
            snap: 1.5,
        },
        kettle: Skin {
            hz: crate::instruments::storm::KETTLE,
            ring: 1.4,
            snap: 1.5,
        },
        hat: MetalTone {
            ring: 0.06,
            wash: 0.45,
            ..MetalTone::HAT.sized(0.74)
        },
        ride: MetalTone {
            ring: 0.62,
            wash: 0.52,
            clang: 0.02,
            stick: 1.6,
            ..MetalTone::RIDE.sized(0.72)
        },
        crash: MetalTone {
            ring: 1.2,
            ..MetalTone::CRASH.sized(0.72)
        },
        china: MetalTone {
            ring: 0.65,
            ..MetalTone::CHINA.sized(0.72)
        },
    };

    /// The kits by the names the instrument list gives them, after "drum
    /// kit" ([`Drums::STUDIO`]).
    pub const KITS: [(&'static str, Drums); 3] = [
        ("deep kit", Drums::DEEP),
        ("snap kit", Drums::SNAP),
        ("break kit", Drums::BREAK),
    ];

    /// The drums a kit has beside its strokes' ([`Drums::march`]), by the
    /// names a player would say.
    pub const MARCH: [&'static str; 2] = ["war drum", "kettle drum"];

    /// The named high, middle and floor toms added after [`Drums::MARCH`]
    /// so every earlier word number (0..=10) keeps its saved meaning, and
    /// after them the snare played with wire brushes ([`Drums::brush`]):
    /// its tap and its sweep.
    pub const EXTRA: [&'static str; 7] = [
        "war drum",
        "kettle drum",
        "high tom",
        "middle tom",
        "floor tom",
        "brush",
        "sweep",
    ];

    /// Where the brushes' two strokes are in [`Drums::EXTRA`].
    pub const BRUSHES: usize = 5;

    /// The snare played with wire brushes, tuned `tune` times its pitch:
    /// `sweep` false a tap (the fan of wires slapped on the head: the
    /// head's low modes barely rung, no stick's crack, the wires' splash
    /// of noise and the snares' buzz under it, short), true a sweep (the
    /// wires drawn round the head: no strike at all, a band of noise
    /// swelling in and lifting off over most of a beat while its colour
    /// goes round with the circle).
    pub fn brush(&self, sweep: bool, tune: f32) -> Patch {
        let tune = if tune.is_finite() && tune > 0.0 {
            tune
        } else {
            1.0
        };
        let Skin { hz, snap, .. } = self.snare;
        let hz = hz * tune;
        if sweep {
            return Patch {
                freq: hz,
                noise: NoiseLayer {
                    circle: 2.2,
                    ..noise(0.5, Pass::Band, 3800.0 * tune.sqrt(), 0.8, 0.16, 0.2)
                },
                pan: 0.05,
                gain: BRUSH_LEVEL,
                ..Patch::SILENT
            };
        }
        let mut modes = [Mode::default(); 10];
        for (i, (slot, r)) in modes.iter_mut().zip(MEMB).enumerate().take(5) {
            let k = i as f32;
            *slot = m(r, 0.5 / (1.0 + k), 0.09 / (1.0 + k * 0.6));
        }
        Patch {
            mallet: 0.006,
            rattle: 0.35,
            noise: noise(
                1.0,
                Pass::Band,
                5200.0,
                0.6,
                0.0015,
                0.06 * snap.clamp(0.6, 1.4).recip(),
            ),
            pan: 0.05,
            gain: BRUSH_LEVEL,
            ..body(hz, 0.006, &modes)
        }
    }

    /// The sound of named tom `which` (0 = high, 1 = middle, 2 = floor),
    /// scaled by `tune` (a ratio from `base_hz == 1.0`).
    pub fn tom(&self, which: usize, tune: f32) -> Patch {
        let base = self.toms.get(which).copied().unwrap_or(self.toms[2]);
        self.tom_patch(base, tune)
    }

    fn tom_patch(&self, base: f32, hz: f32) -> Patch {
        let ratio = if hz.is_finite() && hz > 0.0 { hz } else { 1.0 };
        let tom_hz = if ratio >= 20.0 { ratio } else { base * ratio }.clamp(40.0, 800.0);
        let tom = DrumTone::TOM;
        let sized = tom.sized(tom.hz / tom_hz).tuned(tom_hz);
        let Shell { damp, dull } = self.shell;
        // Keep the shell ring full on higher toms so rapid multi-tom fills
        // match the single-tom baseline crest factor and peak ceiling (a
        // damped kit's ring is shorter all the same).
        let ring = sized.ring.max(tom.ring) / damp.max(0.1).sqrt();
        // The toms stand in a row from the high one to the floor tom.
        let [high, _, floor] = self.toms;
        let along = (high / tom_hz).ln() / (high / floor).max(1.01).ln();
        let pan = TOMS_PAN.0 + (TOMS_PAN.1 - TOMS_PAN.0) * along.clamp(-0.2, 1.2);
        Patch {
            pan,
            ..struck(
                DrumTone {
                    ring,
                    damp: sized.damp * damp,
                    dull: sized.dull * dull,
                    stick: sized.stick * 0.80,
                    ..sized
                },
                TOM_LEVEL,
            )
        }
    }

    /// The sound of drum `which` of [`Drums::MARCH`], tuned `tune` times
    /// its pitch (the kettle drum is tuned to the chord): struck heads
    /// with a mallet, no pitch drop to speak of. The war drum is a big
    /// head ([`dsp::Drum`]); the kettle drum a kettle's modes, near
    /// 1 : 1.5 : 2 : 2.5, which is what gives it a note.
    pub fn march(&self, which: usize, tune: f32) -> Patch {
        let tune = if tune.is_finite() && tune > 0.0 {
            tune
        } else {
            1.0
        };
        if which == 0 {
            let Skin { hz, ring, snap } = self.war;
            return struck(
                DrumTone {
                    hz: hz * tune,
                    ring,
                    contact: WAR.contact / snap.max(0.1),
                    stick: WAR.stick * snap,
                    ..WAR
                },
                WAR_LEVEL,
            );
        }
        let Skin { hz, ring, snap } = self.kettle;
        let mallet = 0.006 / snap.max(0.1);
        Patch {
            mallet,
            glide: 1.015,
            glide_time: 0.2,
            ..body(
                hz * tune,
                mallet,
                &[
                    m(1.0, 1.0, ring),
                    m(1.5, 0.6, ring * 0.77),
                    m(1.98, 0.4, ring * 0.62),
                    m(2.44, 0.25, ring * 0.46),
                    m(2.94, 0.15, ring * 0.35),
                ],
            )
        }
    }

    /// The sound of its stroke `stroke` (one of the kit's letters,
    /// [`crate::instruments::Model::strokes`]), a tom scaled by `hz` (a tuning ratio
    /// from [`crate::instruments::Model::Kit`]'s `base_hz == 1.0`, or an explicit pitch
    /// in Hz when `>= 20.0`).
    pub fn stroke(&self, stroke: char, hz: f32) -> Patch {
        // A plate `level` times as loud as the others for the studio kit's
        // (which rings `full` seconds): a smaller, shorter one is struck
        // nearer and heard as loud, by the root of how much sooner it is
        // gone.
        let plate = |tone: MetalTone, level: f32, full: f32, pan: f32| Patch {
            cymbal: Some(tone),
            gain: level * (full / tone.ring.max(1e-3)).sqrt().clamp(0.85, 1.35),
            pan,
            ..Patch::SILENT
        };
        let Shell { damp, dull } = self.shell;
        match stroke {
            // Kick: a big damped head under a felt beater, and the
            // beater's click.
            'k' => {
                let Skin { hz, ring, snap } = self.kick;
                let kick = DrumTone::KICK;
                // (A short kick is that much louder for as long as it is.)
                let level = KICK_LEVEL * (1.3 - 0.75 * ring).clamp(1.0, 1.2);
                struck(
                    DrumTone {
                        hz,
                        ring,
                        damp: kick.damp * damp,
                        dull: kick.dull * dull,
                        contact: (kick.contact / snap.sqrt().max(0.5)).clamp(0.0008, 0.0022),
                        stick: kick.stick * snap,
                        knock: (kick.knock * (0.7 + 0.3 * snap)).clamp(2400.0, 4600.0),
                        ..kick
                    },
                    level,
                )
            }
            // Snare: the head's modes (150–250 Hz body) and the wires
            // under it, which every kit's snare has and the head throws:
            // tighter and louder the more the drum snaps, with no step
            // from one kit to the next.
            's' | 'g' => {
                let Skin { hz, ring, snap } = self.snare;
                let snare = DrumTone::SNARE;
                let s = snap.clamp(0.4, 2.0);
                // 0 the loosest snare, 1 the tightest.
                let tight = ((s - 0.7) / 0.9).clamp(0.0, 1.0);
                let level = SNARE_LEVEL * (0.8 + 0.3 * tight);
                struck(
                    DrumTone {
                        hz,
                        ring: (0.56 / s.sqrt()).clamp(0.28, 0.58),
                        damp: (1.6 - 0.3 * s) * damp.sqrt(),
                        dull: (1.5 / s).clamp(0.9, 2.0) * dull.sqrt(),
                        stick: 0.14 * s,
                        knock: (snare.knock * (0.7 + 0.3 * s)).clamp(1700.0, 3500.0),
                        wires: WIRES.0 + (WIRES.1 - WIRES.0) * tight,
                        rattle: ring,
                        ..snare
                    },
                    if stroke == 'g' { level * 0.28 } else { level },
                )
            }
            // The cymbals, as a drummer has them, near the middle: hats a
            // little left, the crash over them, the ride and china a little
            // right.
            'h' => plate(self.hat, 0.44, MetalTone::HAT.ring, HAT_PAN),
            'o' => plate(self.hat.open(), 0.55, MetalTone::HAT.open().ring, HAT_PAN),
            'r' => plate(self.ride, 0.51, MetalTone::RIDE.ring, RIDE_PAN),
            'c' => plate(self.crash, 1.15, MetalTone::CRASH.ring, CRASH_PAN),
            'x' => plate(self.china, 0.76, MetalTone::CHINA.ring, CHINA_PAN),
            // Tom ('t'): tuned from the kit's floor-tom pitch (or explicit Hz).
            _ => self.tom_patch(self.toms[2], hz),
        }
    }
}

/// How loud a snare's wires are against its head, from the loosest snare
/// to the tightest.
const WIRES: (f32, f32) = (0.45, 0.85);

/// Where the pieces of a kit stand (-1 left to 1 right), as the drummer
/// has them: the kick and the snare in the middle, the hats a little to
/// the left, the toms in a row from the high one on the left to the floor
/// tom on the right; the cymbals near the middle, as a break is heard: the
/// hats a little left and the ride as little right (each keeps time, and
/// each holds the other's side up: off to one side, one leans the whole
/// top of a mix there), the china a little further right, the crash left.
const HAT_PAN: f32 = -0.1;
const TOMS_PAN: (f32, f32) = (-0.3, 0.4);
const CRASH_PAN: f32 = -0.2;
const RIDE_PAN: f32 = 0.1;
const CHINA_PAN: f32 = 0.15;

/// A big low drum marched on with a mallet: a wide head that thuds.
const WAR: DrumTone = DrumTone {
    hz: 72.0,
    damp: 0.5,
    dull: 0.6,
    bend: 0.03,
    contact: 0.003,
    stick: 0.35,
    knock: 900.0,
    ..DrumTone::TOM
};

/// How loud each drum of a kit is against a stroke's loudness: about as
/// loud in a song as the drum it took the place of was on average (that
/// one was 14 to 20 dB louder or softer from one stroke to the next at
/// one velocity: the stroke's noise rang its head by chance; measured in
/// the PR that made them heads), as far as its hardest stroke has room.
const KICK_LEVEL: f32 = 5.0;
const SNARE_LEVEL: f32 = 4.1;
const TOM_LEVEL: f32 = 3.9;
const WAR_LEVEL: f32 = 4.5;
/// A brush's stroke against a stick's: well under the snare (measured:
/// its tap 10 to 12 dB under the snare struck as hard, its sweep at
/// its loudest 6 dB under the tap).
const BRUSH_LEVEL: f32 = 0.65;

/// The patch that is the drum `tone`, `level` times as loud (under 1: a
/// stroke that much softer).
fn struck(tone: DrumTone, level: f32) -> Patch {
    Patch {
        drum: Some(tone),
        gain: level,
        ..Patch::SILENT
    }
}

/// Which sounding voices a new stroke damps on the same modelled instrument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choke {
    /// Rings freely alongside earlier strokes.
    None,
    /// Hi-hats: damps only earlier `Hat` voices (closed chokes open), never
    /// kick, snare, crash, ride, or toms on the same kit pool.
    Hat,
    /// Monophonic string or synth: damps every earlier voice on this pool.
    Mono,
    /// A kit's kick: a new stroke damps the kick before it over
    /// [`KICK_CHOKE`] seconds (a beater driven back into a head still
    /// swinging), so a double kick is strokes and not a swelling boom of
    /// tails beating against each other.
    Kick,
}

/// Seconds a kick still ringing takes to fade out under the next.
pub const KICK_CHOKE: f32 = 0.03;

impl Choke {
    /// Numeric voice-pool tag for [`crate::instruments::synth::Voice::group`].
    pub const fn group(self) -> u8 {
        match self {
            Choke::None => 0,
            Choke::Hat => 1,
            Choke::Mono => 2,
            Choke::Kick => 3,
        }
    }
}

/// What each instrument sounds like.
pub trait Strike {
    /// The choke group of a stroke: [`Choke::Hat`] hi-hats (closed chokes
    /// open), [`Choke::Kick`] a kit's kick, [`Choke::Mono`] one voice at a
    /// time on this part (a string, a mono synth), [`Choke::None`] none.
    fn choke(self, stroke: u8) -> Choke;
    /// A drum's natural head pitch (pitched instruments take theirs from the scale).
    fn base_hz(self) -> f32;
    /// The sound of `hit`: one or more parts.
    fn strike(self, hit: Hit, chord: &[f32], rng: &mut Rng, emit: &mut impl FnMut(Part));
}

impl Strike for Instr {
    fn choke(self, stroke: u8) -> Choke {
        use Instr::*;
        match self {
            Hat | OpenHat => Choke::Hat,
            Kit if matches!(self.stroke_name(stroke), 'h' | 'o') => Choke::Hat,
            Kit if self.stroke_name(stroke) == 'k' => Choke::Kick,
            Bass | Reese | Lead | Acid | Sub => Choke::Mono,
            _ => Choke::None,
        }
    }

    fn base_hz(self) -> f32 {
        use Instr::*;
        match self {
            Conga => 190.0,
            Bongo => 420.0,
            Cowbell => 560.0,
            Clave => 2300.0,
            Tabla => 300.0,
            Kethuk => 260.0,
            Kendang => 140.0,
            Gankogui => 720.0,
            Kagan => 520.0,
            Kidi => 330.0,
            Sogo => 220.0,
            Atsimevu => 160.0,
            Kick => 48.0,
            Tapan => 72.0,
            Bodhran => 82.0,
            Darbuka => 120.0,
            Cajon => 88.0,
            Surdo => 56.0,
            Caixa => 210.0,
            Tamborim => 640.0,
            Agogo => 880.0,
            Repinique => 380.0,
            Woodblock => 820.0,
            Mokugyo => 430.0,
            Kit | Kettles => 1.0,
            _ => 220.0,
        }
    }

    fn strike(self, hit: Hit, chord: &[f32], rng: &mut Rng, emit: &mut impl FnMut(Part)) {
        use Instr::*;
        let f = hit.hz;
        let v = hit.vel;
        let s = hit.stroke;
        let one = |emit: &mut dyn FnMut(Part), patch: Patch, gain: f32| {
            emit(Part {
                patch,
                delay: 0.0,
                gain,
            })
        };
        // A kettle's roll: the mallets by turns, 60 ms apart at most, four
        // strokes at most over the note (Modelled drives a roll held
        // longer), each the patch `patch` makes of its mallet.
        let roll = |emit: &mut dyn FnMut(Part), rng: &mut Rng, patch: &dyn Fn(f32) -> Patch| {
            let span = hit.dur.max(0.05);
            let step = 0.060;
            let count = ((span / step).floor() as usize)
                .saturating_add(1)
                .clamp(1, 4);
            let each = if count > 1 {
                (span / count as f32).min(step)
            } else {
                0.0
            };
            for i in 0..count {
                let alt = if i % 2 == 0 { 1.0 } else { 0.92 };
                let mallet = 0.0055 * (1.0 + 0.08 * rng.range(-1.0, 1.0));
                emit(Part {
                    patch: patch(mallet),
                    delay: i as f32 * each,
                    gain: v * 0.68 * alt,
                });
            }
        };
        // Harder strokes are brighter: shorter contact.
        let hard = 1.0 / (0.6 + v);
        match self {
            Conga | Bongo => {
                let short = if self == Bongo { 0.6 } else { 1.0 };
                let open = membrane(f, 0.45 * short, 0.9, 7);
                // (A conga's slap is more crack than head, and its fingertips are heard.)
                let (slap, crack, tip, nail) = match self {
                    Bongo => (1.0, 0.35, 0.45, 0.004),
                    _ => (0.56, 1.2, 1.4, 0.002),
                };
                let p = match s {
                    0 => Patch {
                        mallet: 0.0035 * hard,
                        strike_noise: 0.15,
                        ..open
                    },
                    1 => Patch {
                        freq: f * 1.04,
                        mallet: 0.0012,
                        strike_noise: 1.4,
                        gain: slap,
                        noise: noise(crack, Pass::Band, 2600.0, 1.2, 0.0005, 0.05),
                        ..membrane(f * 1.04, 0.12 * short, 0.2, 8)
                    },
                    2 => Patch {
                        mallet: 0.003,
                        strike_noise: 0.3,
                        ..open.damped(0.15)
                    },
                    3 => Patch {
                        mallet: 0.009,
                        gain: 0.6,
                        ..membrane(f * 0.92, 0.18, 1.5, 3)
                    },
                    _ => Patch {
                        mallet: nail,
                        gain: tip,
                        ..open.damped(0.2)
                    },
                };
                one(emit, p, v);
            }
            Cowbell | Agogo | Gankogui => {
                let ratios: &[(f32, f32)] = match self {
                    Cowbell => &COWBELL,
                    _ => &IRON_BELL,
                };
                let (hz, t) = match (self, s) {
                    (Cowbell, 0) => (f, 0.35),
                    (Cowbell, _) => (f * 1.18, 0.12),
                    (_, 0) => (f, 0.9),
                    _ => (f * 1.42, 0.7),
                };
                let mut p = bell(hz, 0.0007, t, ratios);
                p.strike_noise = 0.4;
                one(emit, p, v * 0.7);
            }
            Clave => {
                let p = body(
                    f * rng.range(0.995, 1.005),
                    0.0005,
                    &[m(1.0, 1.0, 0.13), m(2.72, 0.18, 0.04)],
                );
                one(emit, p, v * 0.8);
            }
            Woodblock | Mokugyo => {
                let hz = if s == 1 { f * 0.78 } else { f };
                let t = if self == Mokugyo { 0.16 } else { 0.08 };
                let p = body(
                    hz,
                    0.0009,
                    &[m(1.0, 1.0, t), m(2.31, 0.3, t * 0.4), m(3.9, 0.1, t * 0.2)],
                );
                one(emit, p, v * 0.75);
            }
            Guiro => {
                let mut n = noise(
                    0.7,
                    Pass::Band,
                    3200.0,
                    2.5,
                    0.01,
                    if s == 0 { 0.16 } else { 0.035 },
                );
                n.grain = 70.0;
                one(
                    emit,
                    Patch {
                        noise: n,
                        ..Patch::SILENT
                    },
                    v * 0.6,
                );
            }
            Axatse | Chocalho => {
                let (cut, decay) = if s == 0 {
                    (4200.0, 0.08)
                } else {
                    (6500.0, 0.04)
                };
                // (Tuned: its rattle's band moves with the stroke's pitch.)
                let tuned = f / self.base_hz().max(1.0);
                let mut p = Patch {
                    noise: noise(0.8, Pass::Band, cut * tuned, 0.9, 0.006, decay),
                    ..Patch::SILENT
                };
                if self == Chocalho {
                    p = p.with_modes(&[
                        m(4100.0 / 220.0, 0.12, 0.07),
                        m(5300.0 / 220.0, 0.1, 0.06),
                        m(6900.0 / 220.0, 0.08, 0.05),
                    ]);
                    p.mallet = 0.001;
                }
                one(emit, p, v * 0.5);
            }
            Tabla => {
                let dayan = |kind: u8| -> Patch {
                    let harm = [
                        m(1.0, 1.0, 0.9),
                        m(2.0, 0.6, 0.7),
                        m(3.0, 0.45, 0.5),
                        m(4.0, 0.25, 0.4),
                        m(5.0, 0.15, 0.3),
                        m(1.5, 0.08, 0.2),
                    ];
                    match kind {
                        // na / ta: on the rim, bright and ringing
                        0 => Patch {
                            mallet: 0.0011,
                            strike_noise: 0.35,
                            ..body(f, 0.0011, &harm)
                        },
                        // tin: open centre, the fundamental
                        1 => Patch {
                            mallet: 0.0028,
                            ..body(f, 0.0028, &harm[..3])
                        },
                        // te: closed, a click
                        _ => Patch {
                            strike_noise: 0.6,
                            gain: 0.5,
                            ..body(f, 0.0015, &harm).damped(0.08)
                        },
                    }
                };
                let bayan = |open: bool| -> Patch {
                    let b = membrane(f / 3.2, 0.9, 1.4, 4);
                    if open {
                        Patch {
                            glide: 0.86,
                            glide_time: 0.12,
                            mallet: 0.006,
                            gain: 1.2,
                            ..b
                        }
                    } else {
                        Patch {
                            strike_noise: 0.5,
                            mallet: 0.004,
                            gain: 0.6,
                            ..b.damped(0.08)
                        }
                    }
                };
                let parts: [Option<Patch>; 2] = match s {
                    0 => [Some(dayan(0)), Some(bayan(true))],
                    1 => [Some(dayan(1)), Some(bayan(true))],
                    2 | 4 => [Some(dayan(0)), None],
                    3 => [Some(dayan(1)), None],
                    5 => [Some(bayan(true)), None],
                    6 => [Some(bayan(false)), None],
                    _ => [Some(dayan(2)), None],
                };
                for p in parts.into_iter().flatten() {
                    one(emit, p, v * 0.8);
                }
            }
            Bass => {
                let t = if s == 1 { 0.18 } else { 1.6 };
                let mut p = string(f, t, 0.28, 0.22);
                p.tone = Tone {
                    amp: 0.35,
                    wave: Wave::Sine,
                    hold: (hit.dur * 0.8).min(t),
                    release: 0.08,
                    cut: 400.0,
                    ..Tone::NONE
                };
                one(emit, p, v * 0.8);
            }
            Kethuk => {
                let p = body(f, 0.006, &[m(1.0, 1.0, 0.25), m(2.6, 0.2, 0.08)]);
                one(emit, p, v * 0.6);
            }
            Kendang => {
                let p = match s {
                    0 => Patch {
                        glide: 1.12,
                        glide_time: 0.06,
                        ..membrane(f, 0.4, 1.0, 5)
                    },
                    // (A slap: the palm cracks on the small head.)
                    1 => Patch {
                        strike_noise: 1.4,
                        mallet: 0.0012,
                        gain: 0.56,
                        noise: noise(1.2, Pass::Band, 3200.0, 1.0, 0.0005, 0.04),
                        ..membrane(f * 2.6, 0.08, 0.3, 6)
                    },
                    2 => Patch {
                        gain: 1.2,
                        mallet: 0.002,
                        ..membrane(f * 2.2, 0.1, 0.5, 5)
                    },
                    _ => Patch {
                        glide: 0.88,
                        glide_time: 0.1,
                        mallet: 0.007,
                        ..membrane(f * 0.6, 0.5, 1.6, 3)
                    },
                };
                one(emit, p, v * 0.8);
            }
            Kagan | Kidi | Sogo | Atsimevu | Repinique | Tamborim => {
                let t = match self {
                    Kagan => 0.18,
                    Kidi => 0.3,
                    Sogo => 0.4,
                    Atsimevu => 0.55,
                    Repinique => 0.3,
                    _ => 0.09,
                };
                let stick = matches!(self, Kagan | Kidi | Sogo | Repinique | Tamborim);
                let mallet = if stick { 0.0009 } else { 0.0035 * hard };
                let base = Patch {
                    mallet,
                    strike_noise: if stick { 0.5 } else { 0.2 },
                    ..membrane(f, t, 0.9, 7)
                };
                let c = self.stroke_name(s);
                let p = match c {
                    'p' | 'm' => Patch {
                        freq: f * 1.07,
                        ..base.damped(0.18)
                    },
                    's' => Patch {
                        strike_noise: 1.3,
                        mallet: 0.001,
                        noise: noise(0.3, Pass::Band, 2400.0, 1.0, 0.0005, 0.05),
                        ..base.damped(0.3)
                    },
                    'b' => Patch {
                        glide: 0.92,
                        glide_time: 0.05,
                        ..base
                    },
                    // The talking drum's squeeze: pitch rising after the stroke.
                    'g' => Patch {
                        glide: 0.75,
                        glide_time: 0.09,
                        ..base
                    },
                    // A stick on the shell.
                    'k' => body(f * 5.2, 0.0006, &[m(1.0, 1.0, 0.05), m(2.4, 0.3, 0.02)]),
                    _ => base,
                };
                one(emit, p, v * 0.75);
            }
            Kick => {
                let p = Patch {
                    glide: 3.4,
                    glide_time: 0.028,
                    mallet: 0.0011,
                    strike_noise: 0.25,
                    ..body(f, 0.0011, &[m(1.0, 1.0, 0.5), m(1.5, 0.08, 0.1)])
                };
                one(emit, p, v * 1.3);
            }
            Clap | Palmas => {
                let (cut, q, decay, bursts) = match (self, s) {
                    (Clap, _) => (1250.0, 1.3, 0.14, 4),
                    (_, 0) => (2100.0, 1.1, 0.05, 1),
                    _ => (850.0, 0.8, 0.045, 1),
                };
                let tuned = f / self.base_hz().max(1.0);
                let mut n = noise(
                    1.0,
                    Pass::Band,
                    cut * tuned * rng.range(0.94, 1.06),
                    q,
                    0.0008,
                    decay,
                );
                n.bursts = bursts;
                n.gap = 0.0085;
                one(
                    emit,
                    Patch {
                        noise: n,
                        ..Patch::SILENT
                    },
                    v * if self == Clap { 0.8 } else { 0.55 },
                );
            }
            Hat | OpenHat => {
                let open = self == OpenHat || s == 1;
                let decay = if open { 0.32 } else { 0.035 + 0.02 * v };
                let ratios = [1.0, 1.342, 1.6, 1.83, 2.1, 2.48];
                let mut modes = [Mode::default(); 6];
                for (slot, r) in modes.iter_mut().zip(ratios) {
                    *slot = m(r, 0.12, decay * 1.2);
                }
                let tuned = f / self.base_hz().max(1.0);
                let p = Patch {
                    noise: noise(0.55, Pass::High, 7600.0 * tuned, 0.8, 0.0004, decay),
                    ..body(3150.0 * tuned, 0.0004, &modes)
                };
                one(emit, p, v * 0.45);
            }
            Acid => {
                let accent = s == 1 || v > 0.95;
                let p = Patch {
                    freq: f,
                    tone: Tone {
                        amp: 0.62,
                        cut: 340.0,
                        q: 6.5,
                        fenv: if accent { 10.5 } else { 8.0 },
                        fdecay: if accent { 0.22 } else { 0.14 },
                        attack: 0.002,
                        hold: (hit.dur * 0.7).max(0.04),
                        release: 0.04,
                        ..Tone::NONE
                    },
                    ..Patch::SILENT
                };
                one(emit, p, v * 0.7);
            }
            Sub => {
                let p = Patch {
                    freq: f,
                    tone: Tone {
                        amp: 0.9,
                        wave: Wave::Sine,
                        cut: 300.0,
                        attack: 0.004,
                        hold: (hit.dur * 0.85).max(0.05),
                        release: 0.05,
                        ..Tone::NONE
                    },
                    ..Patch::SILENT
                };
                one(emit, p, v * 0.75);
            }
            Stab | Pad => {
                let pad = self == Pad;
                for (i, hz) in chord.iter().enumerate() {
                    let p = Patch {
                        freq: *hz,
                        tone: Tone {
                            amp: 0.35,
                            wave: Wave::Saw,
                            detune: if pad { 9.0 } else { 14.0 },
                            cut: if pad { 700.0 } else { 900.0 },
                            q: if pad { 0.8 } else { 1.6 },
                            fenv: if pad { 1.6 } else { 4.0 },
                            fdecay: if pad { 1.5 } else { 0.07 },
                            attack: if pad { 0.9 } else { 0.003 },
                            hold: if pad { hit.dur * 0.9 } else { 0.04 },
                            release: if pad { 2.2 } else { 0.18 },
                            vib: if pad { 4.0 } else { 0.0 },
                            vib_rate: 0.3 + i as f32 * 0.07,
                        },
                        ..Patch::SILENT
                    };
                    emit(Part {
                        patch: p,
                        delay: 0.0,
                        // (A stab is there and gone: as loud as a struck
                        // chord's attack is, which is louder than a held pad.)
                        gain: v * if pad { 0.22 } else { 0.6 },
                    });
                }
            }
            Tapan => {
                let p = if s == 0 {
                    Patch {
                        mallet: 0.007,
                        strike_noise: 0.2,
                        ..membrane(f, 0.55, 1.1, 6)
                    }
                } else {
                    Patch {
                        noise: noise(0.5, Pass::Band, 3200.0, 1.4, 0.0005, 0.05),
                        ..body(f * 9.0, 0.0006, &[m(1.0, 0.4, 0.05), m(1.6, 0.2, 0.03)])
                    }
                };
                one(emit, p, v * if s == 0 { 1.1 } else { 0.6 });
            }
            Bodhran => {
                // One goatskin head on a shallow wooden hoop, open at the back
                // (under: 0), the left hand inside bending and damping it,
                // struck by either end of a rounded wooden tipper.
                let tip = rng.range(-1.0, 1.0);
                let skin = DrumTone {
                    under: 0.0,
                    wires: 0.0,
                    rattle: 0.0,
                    beater: 0.0,
                    press: 0.0,
                    ..DrumTone::TOM
                };
                let (tone, level) = match s {
                    0 => (
                        DrumTone {
                            hz: f,
                            ring: 0.44,
                            damp: 1.0,
                            dull: 0.58,
                            bend: 0.075,
                            drop: 0.24,
                            drop_time: 0.042,
                            contact: 0.0020 * (1.0 + 0.12 * tip),
                            stick: 0.58,
                            knock: 850.0 * (1.0 + 0.10 * tip),
                            place: 0.26,
                            ..skin
                        },
                        4.5,
                    ),
                    1 => (
                        DrumTone {
                            hz: f * 1.95,
                            ring: 0.20,
                            damp: 1.05,
                            dull: 0.42,
                            bend: 0.045,
                            drop: 0.12,
                            drop_time: 0.024,
                            contact: 0.0013 * (1.0 + 0.10 * tip),
                            stick: 0.72,
                            knock: 1400.0 * (1.0 + 0.10 * tip),
                            place: 0.48,
                            ..skin
                        },
                        4.6,
                    ),
                    _ => (
                        DrumTone {
                            hz: f * 4.6,
                            ring: 0.075,
                            damp: 0.85,
                            dull: 0.32,
                            bend: 0.0,
                            drop: 0.0,
                            drop_time: 0.01,
                            contact: 0.0005,
                            stick: 1.15,
                            knock: 2200.0,
                            place: 0.88,
                            ..skin
                        },
                        3.6,
                    ),
                };
                one(emit, struck(tone, level), v);
            }
            Darbuka => {
                let p = match s {
                    0 => Patch {
                        mallet: 0.004,
                        strike_noise: 0.1,
                        ..membrane(f, 0.55, 1.2, 5)
                    },
                    _ => {
                        let hz = if s == 1 { f * 4.6 } else { f * 3.8 };
                        Patch {
                            noise: noise(0.4, Pass::Band, 4200.0, 1.0, 0.0004, 0.03),
                            strike_noise: 0.6,
                            gain: if s == 1 { 1.0 } else { 0.9 },
                            ..membrane(hz, 0.08, 0.4, 7)
                        }
                    }
                };
                one(emit, p, v * 0.8);
            }
            Cajon => {
                let p = match s {
                    0 => Patch {
                        mallet: 0.006,
                        ..body(
                            f,
                            0.006,
                            &[m(1.0, 1.0, 0.28), m(1.72, 0.3, 0.12), m(2.6, 0.12, 0.06)],
                        )
                    },
                    _ => Patch {
                        noise: noise(
                            if s == 1 { 0.6 } else { 0.3 },
                            Pass::Band,
                            3000.0,
                            0.7,
                            0.001,
                            0.13,
                        ),
                        strike_noise: 0.8,
                        gain: if s == 1 { 1.0 } else { 0.45 },
                        ..body(f * 4.0, 0.0012, &[m(1.0, 0.5, 0.06), m(1.6, 0.3, 0.04)])
                    },
                };
                one(emit, p, v * 0.9);
            }
            Surdo => {
                let p = Patch {
                    mallet: 0.011,
                    strike_noise: 0.15,
                    ..membrane(f, 1.1, 1.3, 5)
                };
                one(emit, if s == 1 { p.damped(0.15) } else { p }, v * 1.1);
            }
            Caixa => {
                let p = Patch {
                    mallet: 0.0014,
                    noise: noise(0.7, Pass::Band, 3600.0, 0.6, 0.001, 0.16),
                    ..membrane(f, 0.14, 0.6, 6)
                };
                one(emit, p, v * if s == 1 { 0.3 } else { 0.6 });
            }
            Kit => {
                let studio = crate::instruments::modelled::Drums::STUDIO;
                one(emit, studio.stroke(self.stroke_name(s), f), v);
            }
            Reese | Lead => {
                let tone = match self {
                    Reese => Tone {
                        amp: 0.52,
                        detune: 24.0,
                        cut: 1150.0,
                        q: 1.4,
                        fenv: 2.2,
                        fdecay: 0.4,
                        attack: 0.008,
                        hold: hit.dur * 0.95,
                        release: 0.08,
                        ..Tone::NONE
                    },
                    _ => Tone {
                        amp: 0.4,
                        wave: Wave::Square,
                        detune: 7.0,
                        cut: 2600.0,
                        q: 2.0,
                        fenv: 2.4,
                        fdecay: 0.15,
                        attack: 0.004,
                        hold: hit.dur * 0.9,
                        release: 0.15,
                        vib: 14.0,
                        vib_rate: 5.6,
                    },
                };
                let p = Patch {
                    freq: f,
                    tone,
                    ..Patch::SILENT
                };
                one(emit, p, v * 0.6);
            }
            Timpani => {
                let kettle = |freq: f32, mallet: f32, ring: f32| Patch {
                    mallet,
                    glide: 1.018,
                    glide_time: 0.16,
                    ..body(
                        freq,
                        mallet,
                        &[
                            m(1.0, 1.0, ring),
                            m(1.5, 0.62, ring * 0.77),
                            m(1.98, 0.42, ring * 0.62),
                            m(2.44, 0.26, ring * 0.46),
                            m(2.94, 0.16, ring * 0.35),
                        ],
                    )
                };
                match s {
                    // Alternating orchestral mallet roll (Modelled drives sustained
                    // rolls across any duration; direct callers get a 4-stroke roll).
                    1 => roll(emit, rng, &|mallet| kettle(f, mallet, 1.35)),
                    // Hand-damped kettle stroke.
                    2 => one(emit, kettle(f, 0.0055 * hard, 0.42), v * 0.85),
                    // Open resonant orchestral kettle strike.
                    _ => one(emit, kettle(f, 0.0055 * hard, 2.8), v * 0.92),
                }
            }
            Kettles => {
                let ratio = if f.is_finite() && f > 0.0 { f } else { 1.0 };
                let hz = (crate::instruments::storm::KETTLE * ratio).clamp(32.0, 320.0);
                match s {
                    // Tuned orchestral kettle drum roll.
                    1 => roll(emit, rng, &|mallet| Patch {
                        mallet,
                        glide: 1.018,
                        glide_time: 0.16,
                        ..body(
                            hz,
                            mallet,
                            &[
                                m(1.0, 1.0, 1.35),
                                m(1.5, 0.62, 1.04),
                                m(1.98, 0.42, 0.83),
                                m(2.44, 0.26, 0.62),
                                m(2.94, 0.16, 0.47),
                            ],
                        )
                    }),
                    // Orchestral bass / war drum.
                    2 => one(
                        emit,
                        struck(
                            DrumTone {
                                hz: (65.0 * ratio).clamp(36.0, 200.0),
                                ring: 1.15,
                                ..WAR
                            },
                            WAR_LEVEL,
                        ),
                        v,
                    ),
                    // Open resonant orchestral kettle drum.
                    _ => {
                        let mallet = 0.0055 * hard;
                        let p = Patch {
                            mallet,
                            glide: 1.018,
                            glide_time: 0.16,
                            ..body(
                                hz,
                                mallet,
                                &[
                                    m(1.0, 1.0, 2.8),
                                    m(1.5, 0.62, 2.15),
                                    m(1.98, 0.42, 1.72),
                                    m(2.44, 0.26, 1.28),
                                    m(2.94, 0.16, 0.98),
                                ],
                            )
                        };
                        one(emit, p, v * 0.92);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kettle_rolls_bound_extreme_durations() {
        for model in [Instr::Timpani, Instr::Kettles] {
            for (dur, expected) in [(f32::MAX, 4), (f32::INFINITY, 4), (f32::NAN, 1)] {
                let mut rng = Rng::new(7);
                let mut parts = Vec::new();
                model.strike(
                    Hit {
                        stroke: 1,
                        vel: 0.8,
                        hz: 110.0,
                        dur,
                    },
                    &[],
                    &mut rng,
                    &mut |p| parts.push(p),
                );
                assert_eq!(parts.len(), expected);
                assert!(parts.iter().all(|p| p.delay.is_finite() && p.delay >= 0.0));
            }
        }
    }
}
dsp::restore_fields!(Glued {
    glue,
    rate,
    room,
    comp,
    low,
    key,
    tape,
    fade,
    fade_step,
    shut,
    frames
});
dsp::restore_copy!(Glue);
