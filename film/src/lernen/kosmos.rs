//! KOSMOS's instruments. Cosmic pads on the chord that bloom as structure
//! forms (more voices, a filter opening, wider); pulsar clicks, exactly
//! periodic, sounding with the events (and always in the pulsar's scene,
//! four to a beat); a supernova's roar that swells with its explosion; and
//! KOSMOS's own leitmotif (theme.rs), from one note in the first instant
//! to the whole theme held at the finale, on a soft horn with a bell.

use super::ensemble::{Hear, Line, fall};
use super::quanten::Bells;
use super::{OPEN, Osc, SR, hash};
use dsp::osc::sin_turns;
use crate::dsp_ext::{Brown, SvfExt};
use dsp::{Smoother, Svf, hz};

const SUPERNOVA: usize = 9;
const PULSAR: usize = 10;

pub(super) struct Kit {
    index: usize,
    pads: [Osc; 8],
    gain: [Smoother; 8],
    bloom: Svf,
    click: f32,
    last_click: i64,
    tick: Svf,
    clicks: u32,
    roar: Smoother,
    hiss: Svf,
    brown: Brown,
    line: Line,
    horn: Svf,
    bell: Bells,
    held: bool,
}

impl Kit {
    pub fn new(index: usize, seed: u32) -> Kit {
        let osc = |k: u32| Osc(hash(seed, 600 + k));
        Kit {
            index,
            pads: std::array::from_fn(|k| osc(k as u32)),
            gain: std::array::from_fn(|_| Smoother::new(SR, 1.5, 0.0)),
            bloom: Svf::new(SR, 300.0, 0.8),
            click: 0.0,
            last_click: -1,
            tick: Svf::new(SR, 3500.0, 3.0),
            clicks: 0,
            roar: Smoother::new(SR, 1.2, 0.0),
            hiss: Svf::new(SR, 400.0, 0.7),
            brown: Brown::new(SR, seed ^ 0xC05),
            line: Line::new(0.08, 0.3, 1.4),
            horn: Svf::new(SR, 900.0, 0.8),
            bell: Bells::new(3.5),
            held: false,
        }
    }

    /// A pulsar click's period (s) in a scene of `beat` s: a quarter beat
    /// in the pulsar's scene, a beat elsewhere.
    pub fn period(&self, beat: f32) -> f32 {
        if self.index == PULSAR { 0.25 * beat } else { beat }
    }

    /// Clicks so far (for the test of their period).
    #[cfg(test)]
    pub fn clicks(&self) -> u32 {
        self.clicks
    }

    /// A note of the scene's idea: the horn, a star's bell over it. The
    /// finale's last note, on the final downbeat, holds to the end.
    pub fn note(&mut self, note: f32, seconds: f32, h: &Hear) {
        let hold = self.index == 11 && h.t >= h.downbeat() - 0.01;
        self.held |= hold;
        self.line.play(note, h.t, if hold { f32::INFINITY } else { seconds * 0.92 });
        self.bell.strike(note + 24.0, 0.025 * (0.4 + h.acc), 2.5, 0.35, 0.3 + 0.4 * hash(note as u32, 61));
    }

    pub fn update(&mut self, note: f32, level: f32, h: &Hear) {
        self.bell.strike(note + 24.0, 0.012 * level, 1.2, 0.5 * h.tension, hash(note as u32, 62));
    }

    pub fn run(&mut self, h: &Hear) -> (f32, f32) {
        let (t, tension, acc, root, noise, event) = (h.t, h.tension, h.acc, h.root, h.noise, h.event);
        // The pads: two voices always, the rest entering as structure
        // forms; the filter opens with it, and the voices spread.
        let (mut l, mut r) = (0.0, 0.0);
        for (k, (o, g)) in self.pads.iter_mut().zip(self.gain.iter_mut()).enumerate() {
            let on = g.next((acc * 8.0 - k as f32 + 2.0).clamp(0.0, 1.0));
            let tone = OPEN.get(k % 5).copied().unwrap_or(0.0) + if k >= 5 { 12.0 } else { 0.0 };
            let cents = (hash(k as u32, 6) - 0.5) * (6.0 + 20.0 * tension);
            let sway = 0.6 + 0.4 * sin_turns(t * (0.04 + 0.023 * k as f32) + 0.17 * k as f32);
            let x = on * sway * (0.7 * o.sine(hz(root + tone) * (cents / 1200.0).exp2()) + 0.3 * o.tri(0.0));
            let pan = 0.5 + (k as f32 / 7.0 - 0.5) * (0.3 + 0.7 * acc);
            l += x * (1.0 - pan);
            r += x * pan;
        }
        let cutoff = 250.0 + 3200.0 * acc * acc + 600.0 * (1.0 - tension);
        let mid = 0.5 * (l + r);
        let bloom = self.bloom.tick(SR, cutoff, 0.8, mid).low;
        let side = 0.5 * (l - r);
        let (pl, pr) = (0.035 * (bloom + side), 0.035 * (bloom - side));

        // The pulsar: a click on every period exactly, with the events.
        let period = self.period(h.beat).max(1e-3);
        let n = (t / period).floor() as i64;
        if n != self.last_click {
            self.last_click = n;
            self.clicks += 1;
            self.click = if self.index == PULSAR { 0.6 + 0.4 * acc } else { event * event };
        }
        let c = fall(&mut self.click, 0.004);
        let tick = c * (self.tick.outputs(noise).band + 0.5 * sin_turns(t * hz(root + 48.0)));
        let tick = 0.25 * tick;

        // The supernova's roar: swelling with the explosion (its scene's
        // accuracy and events), elsewhere only on the greatest events.
        let target = if self.index == SUPERNOVA { acc * acc * (0.6 + 0.4 * event) } else { 0.15 * event.powi(4) };
        let roar = self.roar.next(target);
        let rumble = self.brown.sample() + 0.3 * noise;
        let roar = 0.14 * roar * self.hiss.tick(SR, 120.0 + 3500.0 * roar, 0.7, rumble).low;

        // The leitmotif: a soft horn, two saws and a sine through a filter.
        let (f, e) = self.line.tick(t);
        let [a, b, s] = &mut self.line.osc;
        let horn = 0.5 * (a.saw(f) + b.saw(f * 1.003)) + s.sine(f);
        let lead = 0.05 * e * self.horn.tick(SR, 400.0 + 1800.0 * e + 1000.0 * acc, 0.8, horn).low;
        let (bl, br) = self.bell.run();
        (pl + tick + roar + lead + bl, pr + tick + roar + lead * 0.9 + br)
    }
}
