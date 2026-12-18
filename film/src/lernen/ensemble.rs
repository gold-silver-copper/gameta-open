//! The instruments of LERNEN's own scenes, each after what its picture
//! does: relays and motors for the Mark I, a vast drone with rivers for
//! the loss landscape, a rising choir, space pads, an organ, a harp,
//! footsteps, engines, a voice, noise resolving, and an ensemble that
//! breathes like Lenia's creatures. Each plays its scene's idea of the
//! leitmotif (`note`), sounds the updates (`update`), and runs its bed.

use super::{OPEN, Osc, SR, hash};
use dsp::osc::sin_turns;
use dsp::{Adsr, Brown, Formant, Kick, KsString, Organ, Press, Registration, Rotary, Smoother, Svf, hz};

/// What the learning measures, as one sample hears it.
pub(super) struct Hear {
    /// Seconds into the shot, its length, and a beat's length.
    pub t: f32,
    pub len: f32,
    pub beat: f32,
    pub tension: f32,
    pub acc: f32,
    pub event: f32,
    pub root: f32,
    pub noise: f32,
}

impl Hear {
    /// The start of the shot's last bar: the finale's final downbeat.
    pub fn downbeat(&self) -> f32 {
        self.len - 4.0 * self.beat
    }
}

/// A monophonic line: its pitch (gliding), its envelope, and when its note ends.
pub(super) struct Line {
    freq: Smoother,
    env: Adsr,
    off_at: f32,
    target: f32,
    pub osc: [Osc; 3],
}

impl Line {
    pub fn new(glide: f32, attack: f32, release: f32) -> Line {
        Line { freq: Smoother::new(SR, glide, 220.0), env: Adsr::new(SR, attack, 0.2, 0.8, release), off_at: 0.0, target: 220.0, osc: [Osc(0.0), Osc(0.31), Osc(0.67)] }
    }
    pub fn play(&mut self, note: f32, t: f32, seconds: f32) {
        if self.env.done() {
            self.freq.set(hz(note));
        }
        self.target = hz(note);
        self.off_at = t + seconds;
        self.env.gate(true);
    }
    /// This sample's pitch (Hz) and level.
    pub fn tick(&mut self, t: f32) -> (f32, f32) {
        if t >= self.off_at {
            self.env.gate(false);
        }
        (self.freq.next(self.target), self.env.sample())
    }
}

/// A sound that falls away from 1.
pub(super) fn fall(x: &mut f32, seconds: f32) -> f32 {
    *x *= (-1.0 / (seconds * SR)).exp();
    *x
}

#[allow(clippy::large_enum_variant)]
pub(super) enum Kit {
    /// The title: a low drone, and one neuron's note.
    Title { drone: [Osc; 3], line: Line },
    /// The Mark I Perceptron: relays clacking at each correction, the
    /// potentiometers' motors whining while they turn, a buzzer's line.
    Relays { motors: [Osc; 3], run: f32, clack: f32, release: f32, contact: [Svf; 2], line: Line, buzz: Svf },
    /// The loss landscape: a vast drone that opens as the loss falls;
    /// rivers of arpeggios running downhill; a horn with the question.
    Landscape { drone: [Osc; 6], low: Svf, brown: Brown, rivers: [Osc; 2], river: [f32; 2], river_note: [f32; 2], last: i64, line: Line, horn: Svf },
    /// The neural field painting: a choir that rises, a voice more at a
    /// time and higher as the field fills in, and its lead singing.
    /// Its singers are saws in pairs, apart by the loss and in unison
    /// once it is learned, each through a vowel filter.
    Field { pad: [[Osc; 2]; 4], vowels: [Formant; 4], gain: [Smoother; 4], line: Line, mouth: Formant, tick: u8 },
    /// The galaxies: shimmering space pads, high stars twinkling the theme.
    Galaxies { pads: [Osc; 8], shimmer: [Osc; 4], line: Line },
    /// The CNN cathedral and its deep dream: a pipe organ, pedal and
    /// manual, through a turning speaker that spins faster as it dreams.
    Cathedral { pedal: Organ, pedal_on: bool, manual: [Organ; 3], held: [f32; 3], melody: Organ, off_at: f32, rotary: Rotary },
    /// The SOM cloth: a harp.
    Harp { strings: [KsString; 8], next: usize, pan: [f32; 8] },
    /// The walking creatures: footsteps, stumbling at first, finding a groove.
    Steps { feet: [Kick; 2], scuff: Svf, scuffed: f32, last: i64, marimba: Line },
    /// The race cars: engines revving through their gears, locking into
    /// the beat as the policy learns.
    Engines { cars: [[Osc; 2]; 3], rpm: [Smoother; 3], tone: [Svf; 3], line: Line },
    /// The transformer: a vocoder's voice, a whisper of noise at first,
    /// then syllables sung on the theme.
    Voice { formant: Formant, whisper: Formant, line: Line, vowel: Smoother, syllable: f32, tick: u8 },
    /// Diffusion: noise through resonators that ring into a chord.
    Diffusion { rings: [Svf; 5], tones: [Osc; 5], line: Line },
    /// Lenia: an ensemble swelling and breathing like its creatures, the
    /// whole theme in the brass, and one chord held on the final downbeat.
    Lenia { voices: [Osc; 10], breath: [Osc; 5], tone: Svf, line: Line, brass: Svf, boom: Kick, held: bool },
    /// QUANTEN's scenes (quanten.rs).
    Quanten(Box<super::quanten::Kit>),
    /// SCHWARZES LOCH's scenes (loch.rs).
    Loch(Box<super::loch::Kit>),
    /// KOSMOS's scenes (kosmos.rs).
    Kosmos(Box<super::kosmos::Kit>),
}

impl Kit {
    /// The kit of instrument `scene` in its film's scene `index`.
    pub fn new(scene: usize, index: usize, seed: u32) -> Option<Kit> {
        let osc = |k: u32| Osc(hash(seed, 300 + k));
        let kit = match scene {
            super::QUANTEN => Kit::Quanten(Box::new(super::quanten::Kit::new(index, seed))),
            super::LOCH => Kit::Loch(Box::new(super::loch::Kit::new(index, seed))),
            super::KOSMOS => Kit::Kosmos(Box::new(super::kosmos::Kit::new(index, seed))),
            0 => Kit::Title { drone: std::array::from_fn(|k| osc(k as u32)), line: Line::new(0.05, 0.8, 1.5) },
            1 => Kit::Relays {
                motors: std::array::from_fn(|k| osc(k as u32)),
                run: 0.0,
                clack: 0.0,
                release: -1.0,
                contact: [Svf::new(SR, 2300.0, 6.0), Svf::new(SR, 5100.0, 9.0)],
                line: Line::new(0.01, 0.005, 0.08),
                buzz: Svf::new(SR, 1200.0, 0.8),
            },
            2 => Kit::Landscape {
                drone: std::array::from_fn(|k| osc(k as u32)),
                low: Svf::new(SR, 200.0, 0.9),
                brown: Brown::new(SR, seed ^ 0x55),
                rivers: [osc(10), osc(11)],
                river: [0.0; 2],
                river_note: [0.0; 2],
                last: -1,
                line: Line::new(0.12, 0.6, 1.2),
                horn: Svf::new(SR, 700.0, 0.8),
            },
            3 => Kit::Field {
                pad: std::array::from_fn(|k| [osc(2 * k as u32), osc(2 * k as u32 + 1)]),
                vowels: std::array::from_fn(|_| Formant::new(SR, 4.0)),
                gain: std::array::from_fn(|_| Smoother::new(SR, 1.2, 0.0)),
                line: Line::new(0.06, 0.25, 0.6),
                mouth: Formant::new(SR, 0.0),
                tick: 0,
            },
            4 => Kit::Galaxies { pads: std::array::from_fn(|k| osc(k as u32)), shimmer: std::array::from_fn(|k| osc(20 + k as u32)), line: Line::new(0.02, 0.01, 2.5) },
            5 => {
                let pedal = Organ::new(SR, Registration::PEDAL);
                let manual = std::array::from_fn(|_| Organ::new(SR, Registration::PADS));
                let melody = Organ::new(SR, Registration::ORGAN);
                Kit::Cathedral { pedal, pedal_on: false, manual, held: [-99.0; 3], melody, off_at: f32::INFINITY, rotary: Rotary::new(SR) }
            }
            6 => Kit::Harp {
                strings: std::array::from_fn(|k| KsString::new(SR, 60.0, 220.0, 3.5, 0.55, seed + 80 + k as u32)),
                next: 0,
                pan: std::array::from_fn(|k| 0.15 + 0.7 * hash(seed, 90 + k as u32)),
            },
            7 => {
                let feet = std::array::from_fn(|k| {
                    let mut kick = Kick::new(SR, seed + 100 + k as u32);
                    kick.tune = if k == 0 { 55.0 } else { 90.0 };
                    kick.punch = 0.4;
                    kick.decay = 0.18;
                    kick.click = 0.2;
                    kick.drive = 0.1;
                    kick
                });
                Kit::Steps { feet, scuff: Svf::new(SR, 900.0, 1.5), scuffed: 0.0, last: -1, marimba: Line::new(0.005, 0.003, 0.15) }
            }
            8 => Kit::Engines {
                cars: std::array::from_fn(|k| [osc(2 * k as u32), osc(2 * k as u32 + 1)]),
                rpm: std::array::from_fn(|_| Smoother::new(SR, 0.05, 0.0)),
                tone: std::array::from_fn(|_| Svf::new(SR, 400.0, 2.0)),
                line: Line::new(0.04, 0.01, 0.1),
            },
            9 => Kit::Voice { formant: Formant::new(SR, 0.0), whisper: Formant::new(SR, 2.0), line: Line::new(0.03, 0.02, 0.12), vowel: Smoother::new(SR, 0.04, 0.0), syllable: 0.0, tick: 0 },
            10 => Kit::Diffusion { rings: std::array::from_fn(|_| Svf::new(SR, 200.0, 1.0)), tones: std::array::from_fn(|k| osc(k as u32)), line: Line::new(0.05, 0.4, 1.0) },
            11 => {
                let mut boom = Kick::new(SR, seed + 110);
                boom.tune = 41.0;
                boom.decay = 2.5;
                boom.punch = 0.5;
                boom.click = 0.1;
                Kit::Lenia {
                    voices: std::array::from_fn(|k| osc(k as u32)),
                    breath: std::array::from_fn(|k| osc(30 + k as u32)),
                    tone: Svf::new(SR, 600.0, 0.9),
                    line: Line::new(0.06, 0.08, 0.5),
                    brass: Svf::new(SR, 900.0, 1.2),
                    boom,
                    held: false,
                }
            }
            _ => return None,
        };
        Some(kit)
    }

    /// A note of the scene's idea: MIDI `note`, `seconds` long.
    pub fn note(&mut self, note: f32, seconds: f32, h: &Hear) {
        let t = h.t;
        match self {
            Kit::Title { line, .. } | Kit::Field { line, .. } | Kit::Relays { line, .. } | Kit::Landscape { line, .. } | Kit::Engines { line, .. } | Kit::Diffusion { line, .. } => line.play(note, t, seconds * 0.9),
            Kit::Galaxies { line, .. } => line.play(note, t, 0.05),
            Kit::Cathedral { melody, off_at, .. } => {
                let hold = (seconds * 0.95 * SR).max(1.0) as u64;
                melody.play(Press::Note, hz(note), hold);
                *off_at = t + seconds * 0.95;
            }
            Kit::Harp { .. } => self.pluck(note, 0.5),
            Kit::Steps { marimba, .. } => marimba.play(note, t, 0.05),
            Kit::Voice { line, syllable, .. } => {
                line.play(note, t, seconds * 0.85);
                *syllable += 1.0;
            }
            Kit::Lenia { line, held, .. } => {
                // The theme's last note, on the final downbeat, is held to the end.
                let hold = t >= h.downbeat() - 0.01;
                line.play(note, t, if hold { f32::INFINITY } else { seconds * 0.92 });
                *held |= hold;
            }
            Kit::Quanten(k) => k.note(note, seconds, h),
            Kit::Loch(k) => k.note(note, seconds, h),
            Kit::Kosmos(k) => k.note(note, seconds, h),
        }
    }

    /// How much of the rest of the voice (its chord and updates) is heard
    /// under this kit: 1, but nearly nothing past an event horizon.
    pub fn hush(&self) -> f32 {
        match self {
            Kit::Loch(k) => k.hush(),
            _ => 1.0,
        }
    }

    /// An update of the learning, as the scene's own instrument sounds it:
    /// MIDI `note`, `level` 0..1.
    pub fn update(&mut self, note: f32, level: f32, h: &Hear) {
        match self {
            Kit::Relays { clack, release, run, .. } => {
                *clack = 1.0;
                *release = h.t + 0.045;
                *run = 1.0;
            }
            Kit::Harp { .. } => self.pluck(note, 0.35 * level),
            Kit::Quanten(k) => k.update(note, level, h),
            Kit::Loch(k) => k.update(note, level, h),
            Kit::Kosmos(k) => k.update(note, level, h),
            _ => {}
        }
    }

    fn pluck(&mut self, note: f32, amp: f32) {
        if let Kit::Harp { strings, next, .. } = self {
            if let Some(s) = strings.get_mut(*next % 8) {
                s.tune(hz(note), 3.5);
                s.pick(amp, 0.12, 0.35);
            }
            *next += 1;
        }
    }

    /// One sample: left, right.
    pub fn run(&mut self, h: &Hear) -> (f32, f32) {
        let (t, tension, acc, root, noise) = (h.t, h.tension, h.acc, h.root, h.noise);
        match self {
            Kit::Title { drone: [o0, o1, o2], line } => {
                let d = 0.08 * (o0.sine(hz(root - 12.0)) + 0.5 * o1.sine(hz(root - 5.0)) * (0.5 + 0.5 * o2.sine(0.07)));
                let (f, e) = line.tick(t);
                let [a, b, _] = &mut line.osc;
                // One neuron: a sine, and its octave as it grows sure.
                let n = 0.09 * e * (a.sine(f) + 0.3 * acc * b.sine(2.0 * f));
                (d + n, d + n)
            }
            Kit::Relays { motors: [m0, m1, m2], run, clack, release, contact, line, buzz } => {
                // The relay: a clack as it pulls in, a lighter one as it lets go.
                if *release >= 0.0 && t >= *release {
                    *release = -1.0;
                    *clack = 0.55;
                }
                let c = fall(clack, 0.004);
                let [c0, c1] = contact;
                let click = c * (c0.outputs(noise).band + 0.6 * c1.outputs(noise).band);
                // The motors: a whine that runs on after each correction, its
                // pitch off the chord while the line is wrong.
                let r = fall(run, 0.35);
                let mf = hz(root - 12.0) * (1.0 + 0.06 * tension * m1.sine(3.0));
                let motor = 0.05 * r * (m0.tri(mf) + 0.3 * m2.sine(2.0 * mf));
                // The buzzer's line: a pulse through a soft filter.
                let (f, e) = line.tick(t);
                let [a, _, _] = &mut line.osc;
                let p = a.saw(f);
                let lead = 0.05 * e * buzz.tick(600.0 + 1800.0 * acc, 0.8, p).low;
                (0.7 * click + motor + lead, 0.5 * click + motor + lead)
            }
            Kit::Landscape { drone, low, brown, rivers, river, river_note, last, line, horn } => {
                // The drone: saws on the root two octaves down, its fifth and
                // octave, through a low-pass that opens as the loss falls.
                let mut d = 0.0;
                for (k, o) in drone.iter_mut().enumerate() {
                    let tone = [-24.0, -24.0, -17.0, -12.0, -12.0, -5.0].get(k).copied().unwrap_or(0.0);
                    let cents = (k as f32 - 2.5) * (3.0 + 12.0 * tension);
                    d += o.saw(hz(root + tone) * (cents / 1200.0).exp2());
                }
                let rumble = 0.4 * brown.sample() * (0.3 + tension);
                let d = 0.035 * low.tick(90.0 + 900.0 * (1.0 - tension) + 400.0 * acc, 0.9, d + rumble).low;
                // The rivers: sixteenths running down the chord, two streams,
                // faster and fuller as the descent goes on.
                let n = (t / (h.beat * 0.25)).floor() as i64;
                if n != *last {
                    *last = n;
                    let k = n.rem_euclid(12) as usize;
                    let tones = [31.0, 28.0, 24.0, 19.0, 16.0, 12.0];
                    for (s, (level, note)) in river.iter_mut().zip(river_note.iter_mut()).enumerate() {
                        let at = (k + 3 * s) % tones.len();
                        let wrong = tension * (2.0 * hash(n as u32, s as u32) - 1.0);
                        *note = root + tones.get(at).copied().unwrap_or(12.0) + wrong;
                        if hash(n as u32, 7 + s as u32) < 0.35 + 0.6 * h.event.max(acc) {
                            *level = 1.0;
                        }
                    }
                }
                let mut r = [0.0; 2];
                for ((o, level), (note, out)) in rivers.iter_mut().zip(river.iter_mut()).zip(river_note.iter().zip(r.iter_mut())) {
                    let e = fall(level, 0.09);
                    *out = 0.045 * e * o.tri(hz(*note));
                }
                // The horn: the question, slow.
                let (f, e) = line.tick(t);
                let [a, b, _] = &mut line.osc;
                let h = 0.06 * e * horn.tick(300.0 + 900.0 * e, 0.8, a.saw(f) + b.saw(f * 1.003)).low;
                let [r0, r1] = r;
                (d + h + r0 + 0.3 * r1, d + h + 0.3 * r0 + r1)
            }
            Kit::Field { pad, vowels, gain, line, mouth, tick } => {
                // A voice enters for each quarter of the field painted, each
                // higher than the last: the choir rises, from "oo" to "ah".
                let retune = (*tick & 63) == 0;
                *tick = tick.wrapping_add(1);
                let mut s = 0.0;
                for (k, ((pair, vowel), g)) in pad.iter_mut().zip(vowels.iter_mut()).zip(gain.iter_mut()).enumerate() {
                    let on = g.next(if acc * 4.0 > k as f32 - 0.2 { 1.0 } else { 0.0 });
                    let tone = [0.0, 7.0, 12.0, 19.0].get(k).copied().unwrap_or(0.0);
                    let f = hz(root + 12.0 + tone);
                    let apart = 1.0 + 0.012 * tension * (1.0 + k as f32 * 0.3);
                    let [a, b] = pair;
                    let x = a.saw(f) + b.saw(f * apart);
                    if retune {
                        vowel.set(4.0 - 4.0 * acc, (f / 220.0).powf(0.15));
                    }
                    s += on * vowel.run(x);
                }
                let (f, e) = line.tick(t);
                let [a, _, _] = &mut line.osc;
                if retune {
                    mouth.set(1.0 - acc, (f / 220.0).powf(0.15));
                }
                let l = 0.05 * e * mouth.run(a.saw(f));
                (0.02 * s + l, 0.02 * s + l * 0.9)
            }
            Kit::Galaxies { pads, shimmer, line } => {
                // Wide pads on the chord, each swaying at its own slow rate,
                // spread across the sky; a shimmer two octaves above.
                let (mut l, mut r) = (0.0, 0.0);
                for (k, o) in pads.iter_mut().enumerate() {
                    let tone = OPEN.get(k % 5).copied().unwrap_or(0.0) + 12.0 * (k / 5) as f32;
                    let cents = (hash(k as u32, 5) - 0.5) * 30.0 * tension;
                    let sway = 0.5 + 0.5 * sin_turns(t * (0.05 + 0.03 * k as f32) + 0.13 * k as f32);
                    let x = 0.02 * sway * o.sine(hz(root + tone + cents * 0.01));
                    let pan = k as f32 / 7.0;
                    l += x * (1.0 - pan);
                    r += x * pan;
                }
                for (k, o) in shimmer.iter_mut().enumerate() {
                    let tone = [24.0, 31.0, 36.0, 43.0].get(k).copied().unwrap_or(24.0);
                    let flicker = (0.5 + 0.5 * sin_turns(t * (1.3 + 0.7 * k as f32))).powi(3);
                    let x = 0.008 * (0.3 + acc) * flicker * o.sine(hz(root + tone));
                    if k % 2 == 0 { l += x } else { r += x }
                }
                let (f, e) = line.tick(t);
                let [a, b, _] = &mut line.osc;
                let star = 0.05 * e * (a.sine(f) + 0.25 * b.sine(f * 4.0));
                (l + star * 0.7, r + star)
            }
            Kit::Cathedral { pedal, pedal_on, manual, held, melody, off_at, rotary } => {
                // The pedal holds the root; the manual the chord's voices, a
                // voice entering with each third learned; the melody the
                // chorale. The speaker turns fast while the dream runs.
                if !*pedal_on {
                    *pedal_on = true;
                    pedal.play(Press::Note, hz(root - 12.0), u64::MAX / 2);
                }
                let chord = super::chord(tension);
                let mut s = pedal.run() * 0.7;
                for (k, (o, h)) in manual.iter_mut().zip(held.iter_mut()).enumerate() {
                    let want = if acc * 3.0 > k as f32 - 0.3 { root + 12.0 + chord.get(k + 1).copied().unwrap_or(0.0) } else { -99.0 };
                    if (want - *h).abs() > 0.5 {
                        *h = want;
                        if want > 0.0 { o.play(Press::Note, hz(want.round()), u64::MAX / 2) } else { o.let_go() }
                    }
                    s += 0.45 * o.run();
                }
                if t >= *off_at {
                    melody.let_go();
                    *off_at = f32::INFINITY;
                }
                s += 0.6 * melody.run();
                rotary.fast = t > 0.5 * h.len && tension > 0.15;
                let (l, r) = rotary.run(0.22 * s);
                (l, r)
            }
            Kit::Harp { strings, pan, .. } => {
                let (mut l, mut r) = (0.0, 0.0);
                for (s, p) in strings.iter_mut().zip(pan.iter()) {
                    let x = 0.5 * s.run(0.0);
                    l += x * (1.0 - p);
                    r += x * p;
                }
                (l, r)
            }
            Kit::Steps { feet, scuff, scuffed, last, marimba } => {
                // Eight feet a bar; each lands off the grid by up to a third
                // of a beat while it stumbles, on it once it walks, and the
                // groove's accents come in as it learns.
                let grid = h.beat * 0.5;
                let n = (t / grid).floor() as i64;
                let k = n.rem_euclid(8) as usize;
                let late = tension * 0.33 * h.beat * hash(n as u32, 3);
                let within = t - n as f32 * grid;
                if n != *last && within >= late {
                    *last = n;
                    let accent = [1.0, 0.2, 0.55, 0.3, 0.85, 0.2, 0.6, 0.45].get(k).copied().unwrap_or(0.5);
                    let land = acc * accent + (1.0 - acc) * 0.6;
                    if hash(n as u32, 4) < 0.4 + 0.6 * land {
                        let foot = usize::from(k % 2 == 1);
                        if let Some(f) = feet.get_mut(foot) {
                            f.hit(0.4 + 0.6 * land);
                        }
                        *scuffed = 0.5 + 0.5 * tension;
                    }
                }
                let thud = feet.iter_mut().map(Kick::run).sum::<f32>();
                let sc = fall(scuffed, 0.03) * scuff.outputs(noise).band;
                let (f, e) = marimba.tick(t);
                let [a, b, _] = &mut marimba.osc;
                let m = 0.08 * e * (a.sine(f) + 0.3 * b.sine(4.0 * f));
                let s = 0.25 * thud + 0.12 * sc;
                (s + m * 0.8, s * 0.9 + m)
            }
            Kit::Engines { cars, rpm, tone, line } => {
                // Each car revs up through its gear and shifts: at random
                // while the policy is poor, on the bar once it drives well;
                // its pitch a chord tone's harmonic once in gear.
                let (mut l, mut r) = (0.0, 0.0);
                for (k, ((osc, sm), filter)) in cars.iter_mut().zip(rpm.iter_mut()).zip(tone.iter_mut()).enumerate() {
                    let bar = 4.0 * h.beat;
                    let locked = (t / bar + 0.25 * k as f32).fract();
                    let free = (t * (0.37 + 0.21 * k as f32 + 0.3 * hash(k as u32, (t * 0.5) as u32))).fract();
                    let phase = locked * acc + free * (1.0 - acc);
                    let base = hz(root - 12.0 + OPEN.get(k).copied().unwrap_or(0.0));
                    let f = sm.next(base * (1.0 + 0.6 * phase));
                    let [a, b] = osc;
                    let x = a.saw(f) + 0.6 * b.saw(0.5 * f);
                    // The rhythm: the exhaust's throb, on the sixteenths once locked.
                    let throb = 1.0 - 0.6 * acc * (0.5 + 0.5 * sin_turns(t / (0.25 * h.beat)));
                    let y = 0.035 * throb * filter.tick(f * (2.0 + 4.0 * phase), 1.5, x).low;
                    let pan = 0.2 + 0.3 * k as f32;
                    l += y * (1.0 - pan);
                    r += y * pan;
                }
                let (f, e) = line.tick(t);
                let [a, b, _] = &mut line.osc;
                let lead = 0.04 * e * (a.saw(f) + b.saw(f * 1.005));
                (l + lead, r + lead)
            }
            Kit::Voice { formant, whisper, line, vowel, syllable, tick } => {
                // The carrier: a buzz on the theme's note; the vowel moves
                // with each syllable once it speaks; while the head is wrong
                // it is mostly a whisper, its vowels at random.
                let retune = (*tick & 63) == 0;
                *tick = tick.wrapping_add(1);
                let (f, e) = line.tick(t);
                let [a, b, _] = &mut line.osc;
                let buzz = a.saw(f) + 0.5 * b.saw(2.0 * f);
                let speech = hash(*syllable as u32, 9) * 4.0;
                let drift = 2.0 + 2.0 * sin_turns(t * 0.9);
                let v = vowel.next(acc * speech + (1.0 - acc) * drift);
                if retune {
                    formant.set(v, 1.0);
                    whisper.set(4.0 - v, 1.0 + 0.2 * tension);
                }
                let sung = 0.09 * e * formant.run(buzz * (1.0 - 0.7 * tension) + noise * 0.3 * tension);
                let hush = 0.03 * tension * whisper.run(noise);
                (sung + hush, sung + 0.8 * hush)
            }
            Kit::Diffusion { rings, tones, line } => {
                let q = 0.8 + 80.0 * (1.0 - tension).powi(2);
                let mut s = 0.0;
                for (k, (ring, o)) in rings.iter_mut().zip(tones.iter_mut()).enumerate() {
                    let f = hz(root + 12.0 + OPEN.get(k).copied().unwrap_or(0.0));
                    s += 0.1 * ring.tick(f, q, noise).band * (0.4 + tension) + 0.025 * (1.0 - tension) * o.sine(f);
                }
                s += 0.04 * tension * noise;
                let (f, e) = line.tick(t);
                let [a, b, _] = &mut line.osc;
                let lead = 0.06 * e * (1.0 - tension) * (a.sine(f) + 0.2 * b.sine(2.0 * f));
                (s + lead, s + lead)
            }
            Kit::Lenia { voices, breath, tone, line, brass, boom, held } => {
                // Ten voices on the chord, pairs breathing at their own slow
                // rates like the creatures' pulse; fuller and brighter as the
                // world fills. From the final downbeat all of them hold.
                let hold = t >= h.downbeat();
                if hold && !*held {
                    *held = true;
                    boom.hit(1.0);
                }
                let mut s = 0.0;
                for (k, o) in voices.iter_mut().enumerate() {
                    let tone_k = OPEN.get(k % 5).copied().unwrap_or(0.0) + if k >= 5 { 12.0 } else { 0.0 };
                    let swell = breath.get_mut(k % 5).map_or(1.0, |b| 0.5 + 0.5 * b.sine(0.11 + 0.047 * (k % 5) as f32));
                    let swell = if hold { 1.0 } else { swell * (0.3 + 0.7 * acc) };
                    s += swell * o.saw(hz(root + tone_k) * (1.0 + 0.0015 * (k as f32 - 4.5)));
                }
                let bright = if hold { 1.0 } else { acc };
                let s = 0.022 * tone.tick(300.0 + 2500.0 * bright, 0.8, s).low;
                let (f, e) = line.tick(t);
                let [a, b, c] = &mut line.osc;
                let horn = a.saw(f) + b.saw(f * 1.004) + 0.5 * c.saw(f * 0.5);
                let lead = 0.045 * e * brass.tick(500.0 + 3000.0 * e, 1.0, horn).low;
                let boom = 0.35 * boom.run();
                (s + lead + boom, s + lead * 0.9 + boom)
            }
            Kit::Quanten(k) => k.run(h),
            Kit::Loch(k) => k.run(h),
            Kit::Kosmos(k) => k.run(h),
        }
    }
}
