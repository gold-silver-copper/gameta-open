//! A plucked or driven string (Karplus-Strong waveguide).

use crate::noise::White;
use crate::rest::{fallen, kept};
use crate::ring::{Ring, lagrange};
use std::f32::consts::{PI, TAU};

/// What of how far a string has swung is left a sample on: it comes back to where it
/// lies in some tens of milliseconds, whatever an edge has held.
const SETTLES: f32 = 0.9995;

/// An edge near a string's bridge that the string lies on when it swings low: a flat
/// bridge's (a sitar's, a tanpura's, its thread), a leaf's of metal (a kora's). It
/// touches only while the string is on it and only stops it there, so every swing it
/// cuts off is sharp: the low partials' motion goes over into the high ones, and the
/// note buzzes for as long as it swings that low.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edge {
    /// Where it is, as a part of the string from the bridge.
    pub place: f32,
    /// How far under the string at rest (0: it lies on it), against how far a string
    /// swings there.
    pub under: f32,
    /// How firmly it holds the string down on it: 0 not at all, 1 dead still (harsh:
    /// at some 0.7 a note keeps its pitch and its length).
    pub holds: f32,
}

impl Edge {
    pub const NONE: Edge = Edge {
        place: 0.0,
        under: 0.0,
        holds: 0.0,
    };
}
crate::restore_copy!(Edge);

/// First-order allpasses in the loop that give a string its stiffness.
const STIFF: usize = 4;

crate::restored! {
    /// A string: a delay loop one period long with a loss and a low-pass in it.
    /// Pluck it ([`KsString::pulse`]) or drive it with a signal
    /// (bowing, feedback, a resonator for any input). Tuned to a fraction of a
    /// sample with an allpass, so high notes are in tune. A steel string is
    /// stiff ([`KsString::stiffen`]): its upper partials run sharp, as a
    /// piano's and a guitar's do; and a magnetic pickup can hear it from its
    /// place along it ([`KsString::listen`]).
    #[derive(Clone, Debug)]
    pub struct KsString {
        rate: f32,
        /// The string: the last samples it carried.
        ring: Ring<f32>,
        /// Where its join is ([`KsString::join`]), as asked and in samples from the
        /// bridge (0: at the bridge).
        joined: f32,
        bridge: usize,
        /// With its join away from the bridge, a stroke is heard from its start only
        /// if it comes in where it is heard, over one period: how far from the join
        /// that is (samples; 0: at the join), what is yet to come in, from `next` on
        /// and round, and how much of that there is.
        near: usize,
        stroke: Vec<f32>,
        next: usize,
        left: usize,
        /// Whole samples of loop delay, and the allpass that adds the fraction.
        whole: usize,
        ap: f32,
        ap_x: f32,
        ap_y: f32,
        /// The stiffness asked for: the inharmonicity B (partial n at
        /// n f sqrt((1 + B n²) / (1 + B))), the coefficient of the allpasses
        /// that give it (0: none), and their state.
        stiff: f32,
        disperse: f32,
        disperse_x: [f32; STIFF],
        disperse_y: [f32; STIFF],
        /// The loop's two-tap low-pass weight on the previous sample (0..0.5):
        /// as asked by the brightness, and as used at this note.
        dark: f32,
        damp: f32,
        prev: f32,
        /// A palm on the string by the bridge: a one-pole low-pass in the loop
        /// (its coefficient, 1 for no palm) and its state.
        palm: f32,
        palm_y: f32,
        /// What it wears off its top ([`KsString::wear`]): dB a second at 1 kHz,
        /// the one-pole low-pass in the loop that does it at this note (its
        /// coefficient, 1 for none) and its state.
        worn: f32,
        wear: f32,
        wear_y: f32,
        /// Gain per pass through the loop.
        loss: f32,
        follow: f32,
        follow_fall: f32,
        /// This sample's wave as it reached the end, and as the end gives
        /// it back.
        arrived: f32,
        back: f32,
        /// The note and ring time asked for.
        freq: f32,
        t60: f32,
        /// Where a pickup's coils are, if it has them, and where in the wave that
        /// is as it is tuned now: whole samples, and the parts of one more. (Kept
        /// apart, not a pair a coil: read four numbers at a time, a pair's whole
        /// number got in among the fractions, where it is a number next to nothing,
        /// and those cost some machines more than all the rest of the string.)
        coils: Option<([f32; 2], f32)>,
        ears: ([usize; 2], [f32; 2]),
        /// The edge it lies on, and how high it is over it as it swings.
        edge: Edge,
        low: f32,
        /// How long after the wave passes a coil it passes it again, turned over
        /// (samples).
        wide: [f32; 2],
        noise: White,
    }
}

impl KsString {
    /// A string that can sound down to `lowest` Hz, set to `freq`, ringing
    /// for `t60` seconds (to -60 dB), `bright` 0 (dull) .. 1 (bright).
    pub fn new(rate: f32, lowest: f32, freq: f32, t60: f32, bright: f32, seed: u32) -> KsString {
        let rate = crate::rate(rate);
        // (Half a period over the longest line: what a pickup hears
        // arrived as far back as that.)
        let len = ((1.5 * rate / lowest.max(1.0)) as usize + 4).max(8);
        let mut s = KsString {
            rate,
            ring: Ring::new(len),
            joined: 0.0,
            bridge: 0,
            near: 0,
            stroke: Vec::new(),
            next: 0,
            left: 0,
            whole: 2,
            ap: 0.0,
            ap_x: 0.0,
            ap_y: 0.0,
            stiff: 0.0,
            disperse: 0.0,
            disperse_x: [0.0; STIFF],
            disperse_y: [0.0; STIFF],
            dark: 0.0,
            damp: 0.0,
            prev: 0.0,
            palm: 1.0,
            palm_y: 0.0,
            worn: 0.0,
            wear: 1.0,
            wear_y: 0.0,
            loss: 1.0,
            follow: 0.0,
            arrived: 0.0,
            back: 0.0,
            follow_fall: (-1.0 / (0.05 * rate)).exp(),
            freq,
            t60,
            coils: None,
            ears: ([1; 2], [0.0; 2]),
            edge: Edge::NONE,
            low: 0.0,
            wide: [0.0; 2],
            noise: White::new(seed),
        };
        s.set_bright(bright);
        s
    }

    /// Where its join is: the place on it where a wave meets all it loses, its
    /// stiffness and its tuning, `part` of the way from the bridge (0, as made) to
    /// its far end (1). Those hold a wave back, so what hears or touches a string
    /// between the join and the bridge is as far off its place as they do: at the
    /// far end nothing is but what lies there. The same string, and as loud.
    /// Allocates: for one that is being made.
    pub fn join(&mut self, part: f32) {
        self.joined = crate::unit(part);
        self.stroke = vec![
            0.0;
            if self.joined > 0.0 {
                self.ring.len()
            } else {
                0
            }
        ];
        self.tune(self.freq, self.t60);
        self.place();
    }

    /// The pickup's place in the ring, its two ways to the bridge as long as each
    /// other. (Moved only as a stroke lands: moved as a note bends, all of it would
    /// come a sample sooner or later.)
    fn place(&mut self) {
        let far = self.bridge > 0 && self.coils.is_some();
        self.near = if far {
            let gap = (self.wide[0] + self.wide[1]) / 4.0;
            (self.bridge as f32 - gap).max(1.0) as usize
        } else {
            0
        };
        self.hear();
    }

    /// Retunes (a slide or a new note) keeping what rings. The note rings
    /// for `t60` seconds at any pitch and brightness (a high, dark note is
    /// brightened as much as that needs).
    /// Retuned to `freq` keeping its ring time (a bend of what rings).
    pub fn retune(&mut self, freq: f32) {
        self.tune(freq, self.t60);
    }

    pub fn tune(&mut self, freq: f32, t60: f32) {
        self.freq = freq;
        self.t60 = t60;
        let freq = if freq.is_finite() { freq.max(1.0) } else { 1.0 };
        let period = self.rate / freq;
        // The loss per pass the ring time asks for. The loop's low-pass may
        // take no more than that at the note (the loss can't be above 1,
        // or the lows would grow without end), so on high notes a dark
        // string is made only as dark as its ring time allows.
        let want = 0.001f32.powf(1.0 / (t60.max(0.001) * freq));
        let w = std::f32::consts::TAU * freq / self.rate;
        let c = (1.0 - want * want) / (2.0 * (1.0 - w.cos())).max(1e-9);
        let most = if c >= 0.25 {
            0.5
        } else {
            0.5 * (1.0 - (1.0 - 4.0 * c).sqrt())
        };
        self.damp = self.dark.min(most);
        self.wear = self.wearing(freq);
        self.disperse = self.dispersion(period, w);
        // The low-pass delays the loop by `damp` samples, the palm and the
        // stiffness by their own; the allpass makes up 0.5..1.5 samples,
        // where its delay is flattest.
        let max = self.ring.len().saturating_sub(2) as f32;
        // (With none, the allpasses are left out of the loop altogether.)
        let stiff = if self.disperse == 0.0 {
            0.0
        } else {
            STIFF as f32 * delay(self.disperse, w)
        };
        let rest = (period - self.damp - self.palm_at(w).1 - pole(self.wear, w).1 - stiff)
            .min(max)
            .max(2.5);
        let rest = if rest.is_finite() { rest } else { 2.5 };
        let whole = (rest - 0.5).floor();
        let frac = rest - whole;
        self.whole = whole as usize;
        self.bridge = (0.5 * self.joined * whole) as usize;
        self.ap = (1.0 - frac) / (1.0 + frac);
        self.loss = self.loss_for(want, w);
        self.hear();
    }

    /// Steel's stiffness: the string's inharmonicity `b` (a guitar's
    /// strings 2e-5..3e-4, a bass's 1e-5..1.5e-4, a piano's 1.5e-4 in the
    /// tenor to 1e-2 at the top; at most 1.5e-2; 0, the default, a string
    /// with none, its partials whole multiples). Its partial n sounds at
    /// n times the note times sqrt((1 + b n²) / (1 + b)): the note in
    /// tune, the partials above it ever sharper. Retunes.
    pub fn stiffen(&mut self, b: f32) {
        self.stiff = if b.is_finite() {
            b.clamp(0.0, 1.5e-2)
        } else {
            0.0
        };
        self.tune(self.freq, self.t60);
    }

    /// The coefficient of the stiffness allpasses for a period of
    /// `period` samples at `w` rad/sample: the loop must be shorter for
    /// partial k than for the note by what [`KsString::stiffen`] says,
    /// with k the partial near 1.2 kHz (3..12, under the Nyquist), and
    /// the allpasses' delay falls with frequency, so the one that falls by
    /// that much between the two is found (by halves, on the side of 0
    /// where it falls the more the further from 0). What the note delays
    /// is taken from the loop by [`KsString::tune`]: the note is in tune.
    /// Never more than the loop has to give.
    fn dispersion(&self, period: f32, w: f32) -> f32 {
        let b = self.stiff;
        if b <= 0.0 || !w.is_finite() || w <= 0.0 || !period.is_finite() {
            return 0.0;
        }
        let stretch = |k: f32| ((1.0 + b * k * k) / (1.0 + b)).sqrt();
        let mut k = (1200.0 * TAU / (w * self.rate)).round().clamp(3.0, 12.0);
        while k > 2.0 && w * k * stretch(k) > 0.8 * PI {
            k -= 1.0;
        }
        let high = w * k * stretch(k);
        if high > 0.8 * PI {
            return 0.0;
        }
        let want = period * (1.0 - 1.0 / stretch(k)) / STIFF as f32;
        let room = ((period - self.damp - 4.0) / STIFF as f32).max(0.0);
        let spread = |a: f32| delay(a, w) - delay(a, high);
        let (mut near, mut far) = (0.0f32, 0.0f32);
        for j in 1..=24 {
            let a = 0.5f32.powf(j as f32 / 2.0) - 1.0;
            if delay(a, w) > room || spread(a) < spread(near) {
                return near;
            }
            if spread(a) >= want {
                far = a;
                break;
            }
            near = a;
        }
        if far == 0.0 {
            return near;
        }
        for _ in 0..16 {
            let mid = 0.5 * (near + far);
            if spread(mid) < want {
                near = mid;
            } else {
                far = mid;
            }
        }
        0.5 * (near + far)
    }

    /// The higher, the sooner gone: a string loses to the air and inside its
    /// own metal more of a partial the higher that is. `db` a second at 1 kHz
    /// beside what its ring time takes of all of it, four times that at 2 kHz
    /// (less than so far up), whatever the note; 0, the default, none.
    /// (Measured on an electric bass's low strings: 7, 14, 29 and 53 dB a
    /// second at 350, 750, 1500 and 2500 Hz.) Retunes.
    pub fn wear(&mut self, db: f32) {
        self.worn = if db.is_finite() {
            db.clamp(0.0, 100.0)
        } else {
            0.0
        };
        self.tune(self.freq, self.t60);
    }

    /// The low-pass that wears so much off at `freq`, a pass being a period
    /// of it: far under its corner a one-pole of coefficient a loses
    /// 4.34 w² (1 - a) / a² dB.
    fn wearing(&self, freq: f32) -> f32 {
        if self.worn <= 0.0 {
            return 1.0;
        }
        let w = TAU * 1000.0 / self.rate;
        let c = self.worn / (freq * 4.343 * w * w);
        (((1.0 + 4.0 * c).sqrt() - 1.0) / (2.0 * c)).clamp(0.02, 1.0)
    }

    /// The loss per pass that, with the loop's low-pass and the palm,
    /// gives `want` at `w` rad/sample (never a gain: under a heavy palm a
    /// note rings as long as the palm lets it).
    fn loss_for(&self, want: f32, w: f32) -> f32 {
        let d = self.damp;
        let filter = ((1.0 - d) * (1.0 - d) + d * d + 2.0 * d * (1.0 - d) * w.cos()).sqrt();
        (want / (filter * self.palm_at(w).0 * pole(self.wear, w).0).max(1e-3)).min(1.0)
    }

    /// The palm's gain and its delay in samples at `w` rad/sample.
    fn palm_at(&self, w: f32) -> (f32, f32) {
        pole(self.palm, w)
    }

    /// The side of the picking hand laid on the string by the bridge: each
    /// pass round the loop loses what is above about `hz` (a one-pole
    /// low-pass, 6 dB an octave), so the top of the note is gone in a few
    /// passes and its low partials ring on, in tune. `None` lifts the hand.
    pub fn palm(&mut self, hz: Option<f32>) {
        self.lay(hz);
        self.palm_y = 0.0;
        self.tune(self.freq, self.t60);
    }

    /// [`KsString::palm`] on a string that rings and is to ring on: the
    /// flesh on it moves or changes (a finger come down on a sounding
    /// string), and what it has taken of the wave so far stays taken.
    pub fn palm_on(&mut self, hz: Option<f32>) {
        let was = self.palm;
        self.lay(hz);
        // (Laid on a string that rings: it takes over from where that is.)
        if was >= 1.0 {
            self.palm_y = self.prev;
        }
        self.tune(self.freq, self.t60);
    }

    fn lay(&mut self, hz: Option<f32>) {
        self.palm = match hz {
            Some(hz) if hz.is_finite() && self.rate > 0.0 => {
                (1.0 - (-std::f32::consts::TAU * hz.max(1.0) / self.rate).exp()).clamp(1e-4, 1.0)
            }
            _ => 1.0,
        };
    }

    /// A finger (or palm) on the string: it now rings for `t60` from where
    /// it is, with no retuning, so it can be called every sample. Lift the
    /// finger with [`KsString::tune`] or a new pluck's `tune`.
    pub fn damp(&mut self, t60: f32) {
        let freq = if self.freq.is_finite() {
            self.freq.max(1.0)
        } else {
            1.0
        };
        let want = 0.001f32.powf(1.0 / (t60.max(0.001) * freq));
        self.loss = self.loss_for(want, std::f32::consts::TAU * freq / self.rate);
    }

    /// Stops it dead: nothing on it, nothing in its filters.
    pub fn silence(&mut self) {
        self.ring.clear();
        (self.ap_x, self.ap_y, self.prev, self.palm_y) = (0.0, 0.0, 0.0, 0.0);
        self.wear_y = 0.0;
        (self.disperse_x, self.disperse_y) = ([0.0; STIFF], [0.0; STIFF]);
        (self.follow, self.arrived, self.back) = (0.0, 0.0, 0.0);
        self.stroke.fill(0.0);
        (self.left, self.low) = (0, 0.0);
    }

    /// The wave that went out `ago` samples ago (0: the last): what passes a
    /// place on its way back from the far end.
    pub(crate) fn sent(&self, ago: usize) -> f32 {
        self.ring.back(ago)
    }

    /// How loud it rings now (a peak follower with a 50 ms fall), to know
    /// when a voice is free.
    pub fn level(&self) -> f32 {
        self.follow
    }

    /// Brightness 0 (dull, a palm mute or felt) .. 1 (bright, a pick or a
    /// quill); retunes so the pitch and ring time hold.
    pub fn set_bright(&mut self, bright: f32) {
        self.dark = 0.5 * (1.0 - bright.clamp(0.0, 1.0));
        self.tune(self.freq, self.t60);
    }

    /// Start the scrape of a new stroke. Does not disturb the wave.
    pub(crate) fn pick_noise(&mut self, seed: u32) {
        self.noise = White::new(seed);
    }

    /// The wave that will be heard `i` samples from now: what is on the string of
    /// it, or (`yet`) what is still to come in.
    fn wave(&self, yet: bool, i: usize) -> f32 {
        if yet {
            let at = (self.next + i) % self.stroke.len().max(1);
            self.stroke.get(at).copied().unwrap_or(0.0)
        } else {
            self.ring.back(self.whole.saturating_sub(1 + i))
        }
    }

    fn lay_wave(&mut self, yet: bool, i: usize, x: f32) {
        if yet {
            let at = (self.next + i) % self.stroke.len().max(1);
            if let Some(slot) = self.stroke.get_mut(at) {
                *slot = x;
            }
            self.left = self.left.max(i + 1);
        } else {
            self.ring.put(self.whole.saturating_sub(1 + i), x);
        }
    }

    /// Replay the seeded stroke after finding its centre and peak. Only
    /// the second pass advances the real noise source. `keep` of the old
    /// motion is left ([`dragged`]), and release adds the new wave.
    fn excite(
        &mut self,
        amp: f32,
        keep: f32,
        mut wave: impl FnMut(usize, &mut White) -> f32 + Clone,
    ) {
        let len = self.whole;
        let mut probe = wave.clone();
        let mut noise = self.noise;
        let (mut lo, mut hi, mut sum) = (f32::INFINITY, f32::NEG_INFINITY, 0.0);
        for i in 0..len {
            let x = probe(i, &mut noise);
            lo = lo.min(x);
            hi = hi.max(x);
            sum += x;
        }
        let mean = sum / len.max(1) as f32;
        let peak = (hi - mean).max(mean - lo);
        let scale = if peak > 0.0 && amp.is_finite() {
            amp / peak
        } else {
            0.0
        };
        self.place();
        let yet = self.near > 0;
        for i in 0..len {
            let added = (wave(i, &mut self.noise) - mean) * scale;
            if yet {
                self.lay_wave(false, i, keep * self.wave(false, i));
            }
            self.lay_wave(yet, i, keep * self.wave(yet, i) + added);
        }
        self.prev *= keep;
        self.palm_y *= keep;
        self.wear_y *= keep;
        self.ap_x *= keep;
        self.ap_y *= keep;
        for x in self.disperse_x.iter_mut().chain(&mut self.disperse_y) {
            *x *= keep;
        }
        self.follow = (self.follow * keep).max(if scale != 0.0 { amp.abs() } else { 0.0 });
    }

    /// A pick as a magnetic pickup hears it, at `position` (0..0.5 of the
    /// string from the bridge) with `hardness` 0 (soft, round) .. 1 (hard,
    /// sharp). The string is pulled aside there and let go; a pickup
    /// follows the string's speed, and that is a pulse as wide as the pick
    /// is far from the bridge, once a period: every harmonic in step at
    /// the start (the click of a pick), level up to harmonic
    /// 1 / (2 `position`) and falling 6 dB an octave above it, with none
    /// where the pick sits on a node. A soft pick rounds the pulse's
    /// corners; a hard one also scrapes (a little seeded noise, so no two
    /// picks are the same).
    pub fn pulse(&mut self, amp: f32, position: f32, hardness: f32) {
        self.let_go(amp, position, hardness, 0.0, dragged(crate::unit(hardness)));
    }

    /// [`KsString::pulse`] by a plectrum with a tip of its own: the string
    /// slides off it in a time, 60 us off a hard tip, twice that for every
    /// 0.4 of hardness less, and what is quicker than that is rounded off
    /// the wave (12 dB an octave from some 1.3 kHz for a middling pick).
    /// `slow` is times that (1: a guitar pick; 0: at once).
    /// `lain`: the pick has lain on the string first ([`KsString::brush`]),
    /// so what it left of the old wave rings on under the new one.
    /// (The times are fitted. At 2 to 4 kHz a string let go at once has 14
    /// dB less than the whole; low mutes of three players' electrics, on
    /// the direct signal, 38 to 51; a mixed bag of playing 15 to 50.)
    pub fn plectrum(&mut self, amp: f32, position: f32, hardness: f32, slow: f32, lain: bool) {
        let hard = crate::unit(hardness);
        let slip = slow * 60e-6 * 2f32.powf((1.0 - hard) / 0.4);
        let keep = if lain { 1.0 } else { dragged(hard) };
        self.let_go(amp, position, hardness, slip, keep);
    }

    /// One sample of a pick lying on the ringing string at `position`,
    /// before it lets go; after each [`KsString::run`]. Where it lies, the
    /// wave going out and the one coming back give each other `grip` of
    /// their difference, which is the string's speed there: at 0 nothing,
    /// at 0.5 the pick takes in all that moves it, at 1 it holds the string
    /// still and its two parts ring apart. Never a gain; a partial with a
    /// node under the pick rings on, and the others go the faster the more
    /// they move there. (The damping and the short ringing heard before a
    /// string is plucked again: Pluta, Tokarczyk and Wiciak 2022.) On a string whose
    /// join is at its far end ([`KsString::join`]): at the bridge it would put the
    /// pick off its place.
    pub fn brush(&mut self, position: f32, grip: f32) {
        if let Some(at) = self.across(position) {
            self.hold(at, self.speed(at), grip);
        }
    }

    /// The four samples a place lies between, on the wave's way to the bridge and on
    /// its way back, and the share of each in the string's speed there. None where
    /// it is not between the join and the bridge.
    fn across(&self, position: f32) -> Option<[(usize, f32); 4]> {
        let half = 0.5 * position.clamp(0.0, 1.0) * self.whole as f32;
        let (k, w) = (half as usize, half.fract());
        let to = self.bridge.checked_sub(k + 1)?;
        let from = self.bridge + k;
        Some([(to + 1, 1.0 - w), (to, w), (from, w - 1.0), (from + 1, -w)])
    }

    fn speed(&self, at: [(usize, f32); 4]) -> f32 {
        at.iter()
            .map(|(ago, part)| part * self.ring.back(*ago))
            .sum()
    }

    /// The string held there by `grip` (0..1) of its `speed`. Never a gain.
    fn hold(&mut self, at: [(usize, f32); 4], speed: f32, grip: f32) {
        let grip = crate::unit(grip);
        // (What of a push there it feels at once itself.)
        let own = 0.5 * at.iter().map(|(_, part)| part * part).sum::<f32>();
        let given = grip * speed / (1.0 - grip * (1.0 - own));
        for (ago, part) in at {
            self.ring.put(ago, self.ring.back(ago) - part * given);
        }
    }

    /// Laid on an edge by its bridge, for good: a sitar's, a tanpura's. Its join is
    /// then at its far end ([`KsString::join`]).
    pub fn lay_on(&mut self, edge: Edge) {
        self.edge = Edge {
            place: crate::held(edge.place, 0.0, 0.5, 0.0),
            under: crate::held(edge.under, 0.0, 1.0, 0.0),
            holds: crate::unit(edge.holds),
        };
    }

    /// One sample of the edge: where the string has come down on it and moves on
    /// down, it is held; on its way up it is let go.
    fn graze(&mut self) {
        let Edge {
            place,
            under,
            holds,
        } = self.edge;
        let Some(at) = self.across(place) else {
            return;
        };
        let mut speed = self.speed(at);
        if speed < 0.0 && self.low + speed < -under * place * self.whole as f32 {
            self.hold(at, speed, holds);
            speed *= 1.0 - holds;
        }
        self.low = kept(SETTLES * (self.low + speed));
    }

    fn let_go(&mut self, amp: f32, position: f32, hardness: f32, slip: f32, keep: f32) {
        let hardness = crate::unit(hardness);
        let position = if position.is_finite() {
            position.clamp(0.02, 0.5)
        } else {
            0.5
        };
        let soft = 0.05 + 0.95 * hardness;
        let scrape = 0.06 * hardness;
        let len = self.whole;
        let shape = |i: usize| {
            if (i as f32) < position * len as f32 {
                1.0
            } else {
                -position / (1.0 - position)
            }
        };
        // (No slip: let go at once, both poles wide open.)
        let slide = if slip > 0.0 {
            1.0 - (-1.0 / (slip * self.rate)).exp()
        } else {
            1.0
        };
        // Once round first (and again for a short string under a slow
        // pick), so the rounding has no seam where the loop closes.
        let (mut lp, mut a, mut b) = (0.0, 0.0, 0.0);
        for i in 0..if slip > 0.0 { 3 * len } else { len } {
            lp += soft * (shape(i % len) - lp);
            a += slide * (lp - a);
            b += slide * (a - b);
        }
        // A string at rest starts from rest: the wave begins where it rises
        // through nothing, not half way up (a step, heard as a click).
        let mut from = 0;
        while slip > 0.0 && from < len {
            let was = b;
            lp += soft * (shape(from) - lp);
            a += slide * (lp - a);
            b += slide * (a - b);
            from += 1;
            if was < 0.0 && b >= 0.0 {
                break;
            }
        }
        self.excite(amp, keep, move |i, noise| {
            lp += soft * (shape((from + i) % len) + scrape * noise.sample() - lp);
            a += slide * (lp - a);
            b += slide * (a - b);
            b
        });
    }

    /// A fingertip moving the string at the far end. Its short velocity
    /// pulse reaches the bridge half a cycle later. Equal positive and
    /// negative areas leave no DC, and no pick scrape or contact damping
    /// is applied to the wave already in flight.
    pub(crate) fn fingertip(&mut self, amplitude: f32, seconds: f32) {
        self.place();
        let yet = self.near > 0;
        let n = ((self.rate * seconds) as usize).min(self.whole);
        // (Half a period from now.)
        let last = self.whole.saturating_sub(1 + (self.whole - n) / 2);
        for i in 0..n {
            // (Flesh: it comes on and off as softly as it moves. 1.54 gives
            // back the peak that takes.)
            let at = (i as f32 + 0.5) / n as f32;
            let wave = 1.54 * (TAU * at).sin() * (PI * at).sin().powi(2);
            let i = last.saturating_sub(i);
            self.lay_wave(yet, i, self.wave(yet, i) + amplitude * wave);
        }
        self.follow = self.follow.max(amplitude.abs());
    }

    /// A finger laid lightly on the ringing string at one `node`-th of its
    /// length and lifted: a harmonic. The finger takes out every wave that
    /// moves there, and what is left is what stands still there, the
    /// partials `node`, 2 `node`, 3 `node`...: the note sounds `node`
    /// times its pitch, on the whole string, as long as an open one. (The
    /// wave on the string becomes the mean of its `node` equal parts.)
    pub fn touch(&mut self, node: u32) {
        let len = self.whole;
        let node = node.clamp(1, 16) as usize;
        if node < 2 || len < node {
            return;
        }
        let part = len as f32 / node as f32;
        let place = |i: usize, k: usize| (i + (k as f32 * part) as usize) % len;
        for yet in [false, true] {
            if yet && self.near == 0 {
                break;
            }
            for i in 0..len.div_ceil(node) {
                let sum: f32 = (0..node).map(|k| self.wave(yet, place(i, k))).sum();
                for k in 0..node {
                    self.lay_wave(yet, place(i, k), sum / node as f32);
                }
            }
        }
    }

    /// One sample: `input` is added into the loop.
    pub fn run(&mut self, input: f32) -> f32 {
        self.arrive();
        self.leave(input)
    }

    /// The first half of a sample: the wave that reaches the string's
    /// end, as the end gives it back (its loss, its tuning). With
    /// [`KsString::leave`], which must follow, it is [`KsString::run`]
    /// in two steps, for strings on one bridge: what they all bring to
    /// it is known before the bridge answers any of them.
    pub fn arrive(&mut self) -> f32 {
        let out = self.ring.back(self.whole.saturating_sub(1));
        let lp = (1.0 - self.damp) * out + self.damp * self.prev;
        self.prev = out;
        // (No palm: the string exactly as it is.)
        let lp = if self.palm < 1.0 {
            self.palm_y = kept(self.palm_y + self.palm * (lp - self.palm_y));
            self.palm_y
        } else {
            lp
        };
        // (Nothing worn: the loop as it was.)
        let lp = if self.wear < 1.0 {
            self.wear_y = kept(self.wear_y + self.wear * (lp - self.wear_y));
            self.wear_y
        } else {
            lp
        };
        let mut y = kept(self.ap * lp + self.ap_x - self.ap * self.ap_y);
        self.ap_x = lp;
        self.ap_y = y;
        // (No stiffness: the loop as it was.)
        if self.disperse != 0.0 {
            let a = self.disperse;
            for (x1, y1) in self.disperse_x.iter_mut().zip(&mut self.disperse_y) {
                let x = y;
                y = kept(a * x + *x1 - a * *y1);
                (*x1, *y1) = (x, y);
            }
        }
        self.follow = out.abs().max(fallen(self.follow, self.follow_fall));
        self.arrived = out;
        if self.bridge > 0 {
            self.ring.push(kept(self.loss * y));
            if self.left > 0 {
                let x = self.ring.back(self.near) + self.wave(true, 0);
                self.ring.put(self.near, x);
                self.lay_wave(true, 0, 0.0);
                self.next = (self.next + 1) % self.stroke.len().max(1);
                self.left -= 1;
            }
            if self.edge.holds > 0.0 {
                self.graze();
            }
            y = self.ring.back(self.bridge);
        }
        self.back = y;
        y
    }

    /// A magnetic pickup's two coils put at `places` (parts, from the bridge, of the
    /// string as it sounds `open` Hz: 0.08 a bridge pickup .. 0.28 a neck one), for
    /// good. Each hears the string's speed over it: the wave that arrived less the
    /// one that arrived `place` of `open`'s period before it (what the bridge turned
    /// back over since), so the partials with a node over the pickup are not heard
    /// and the ones under 1 / (2 `place`) are thinner the nearer it is to the
    /// bridge. A pickup is screwed to the body: however short a finger makes the
    /// string, it is as far from the bridge, and a high note is the rounder for it.
    /// Where that is in the wave moves only as it is tuned.
    pub fn listen(&mut self, places: [f32; 2], open: f32) {
        self.coils = Some((places, open));
        self.hear();
    }

    /// Where its coils hear the wave, as it is tuned.
    fn hear(&mut self) {
        let Some((places, open)) = self.coils else {
            return;
        };
        self.wide = places.map(|place| self.gap(place, open));
        // (Both taps on the same side of the join (or what it holds back would move
        // the comb's nulls). With the join at the bridge: behind the sample `run` just
        // read, `whole` back from the one it wrote, the buffer holds what arrived
        // before it, up to where it writes next: `whole` and more back from the
        // latest.)
        let from = if self.near > 0 { self.near } else { self.whole } as f32;
        let most = self.ring.len().saturating_sub(3) as f32;
        let agos = self.wide.map(|gap| (from + gap).max(1.0).min(most));
        let wholes = agos.map(|ago| ago as usize);
        self.ears = (
            wholes,
            [agos[0] - wholes[0] as f32, agos[1] - wholes[1] as f32],
        );
    }

    /// What the coils put on it by [`KsString::listen`] hear together of the sample
    /// [`KsString::run`] just gave: the mean of the two.
    pub fn heard(&self) -> f32 {
        let came = if self.near > 0 {
            self.ring.back(self.near)
        } else {
            self.arrived
        };
        let ([a, b], [x, y]) = self.ears;
        let one = |whole: usize, frac: f32| came - lagrange(self.ring.taps(whole), frac);
        0.5 * (one(a, x) + one(b, y))
    }

    /// How long after the wave passes a coil at `place` on its way to the bridge it
    /// passes it again (samples).
    fn gap(&self, place: f32, open: f32) -> f32 {
        let place = if place.is_finite() {
            place.clamp(0.02, 0.5)
        } else {
            0.5
        };
        let freq = if self.freq.is_finite() {
            self.freq.max(1.0)
        } else {
            1.0
        };
        let room = self.ring.len().saturating_sub(self.whole + 2) as f32;
        // (Of no string in particular: of whatever sounds.)
        let open = if open.is_finite() {
            open.max(1.0)
        } else {
            freq
        };
        // (Never past the middle of what sounds: from there on it hears what
        // it would as far from the other end.)
        (place * self.rate / open)
            .min(0.5 * self.rate / freq)
            .clamp(0.0, room)
    }

    /// The wave that comes to the bridge now, where its join is away from there. (Against
    /// a wall the join hears the same, half a period later, and has read it already:
    /// what [`KsString::run`] gives.)
    pub fn at_bridge(&self) -> f32 {
        self.ring.back(self.bridge)
    }

    /// The second half: the wave goes back along the string with
    /// `input` added to it. What [`KsString::run`] gives.
    pub fn leave(&mut self, input: f32) -> f32 {
        // (What is no number is silence: it would ring in the loop for
        // good.)
        let input = if input.is_finite() { input } else { 0.0 };
        if self.bridge == 0 {
            self.ring.push(kept(self.loss * self.back + input));
        } else if input != 0.0 {
            self.ring.put(self.bridge, kept(self.back + input));
        }
        self.arrived
    }
}

/// What a stroke of this hardness leaves of the wave it lands on, all of it
/// at once. A lumped approximation to pick drag: 0.7 ms amplitude time
/// constant, a hard stroke slipping free in 0.7 ms, a soft one held for
/// 2 ms (estimates, not measured).
fn dragged(hardness: f32) -> f32 {
    (-(2.0 - 1.3 * hardness) / 0.7).exp()
}

/// The gain and the delay in samples of the one-pole low-pass of coefficient
/// `a` at `w` rad/sample (1: none).
fn pole(a: f32, w: f32) -> (f32, f32) {
    let b = 1.0 - a;
    if b <= 0.0 || w <= 0.0 || !w.is_finite() {
        return (1.0, 0.0);
    }
    let (re, im) = (1.0 - b * w.cos(), b * w.sin());
    (a / (re * re + im * im).sqrt().max(1e-6), im.atan2(re) / w)
}

/// How many samples the allpass (a + z⁻¹) / (1 + a z⁻¹) delays a sine of
/// `w` rad/sample: (1 - a) / (1 + a) at no frequency, less above.
fn delay(a: f32, w: f32) -> f32 {
    if w > 0.0 {
        1.0 - 2.0 * (a * w.sin()).atan2(1.0 + a * w.cos()) / w
    } else {
        (1.0 - a) / (1.0 + a).max(1e-6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Rand;

    /// What holds a string takes of its motion and never adds to it, however it moves,
    /// wherever between two samples it is held and however firmly.
    #[test]
    fn nothing_that_holds_a_string_drives_it() {
        let mut rand = Rand::new(7);
        let mut string = KsString::new(44_100.0, 40.0, 110.0, 4.0, 0.8, 1);
        string.join(1.0);
        let energy = |s: &KsString| -> f64 {
            (0..s.whole)
                .map(|k| f64::from(s.ring.back(k)).powi(2))
                .sum()
        };
        let mut taken = 0.0;
        for _ in 0..4000 {
            for k in 0..string.whole {
                string.ring.put(k, rand.in_(-1.0, 1.0));
            }
            let (place, grip) = (rand.in_(0.0, 0.9), rand.in_(0.0, 1.0));
            let before = energy(&string);
            string.brush(place, grip);
            let after = energy(&string);
            assert!(
                after <= before * (1.0 + 1e-6),
                "{place}, {grip}: {before} to {after}"
            );
            taken += before - after;
        }
        assert!(taken > 1.0, "it holds nothing");
    }
}
