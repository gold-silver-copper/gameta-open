//! The air near the hull, the bank hurrying past and the fibres of the
//! line. One continuous instrument, excited by noise rather than an
//! oscillator tied to the speedometer. All field queries and mechanics
//! stay on the game thread. The callback only gets numbers.

use crate::game::Run;
use crate::hook::{self, Hook, M};
use crate::place::Place;
use glam::Vec3;
use synth::play::{Knob, Out, SR};
use std::sync::{
    Arc,
    atomic::{AtomicU32, AtomicU64, Ordering},
};

pub struct Wake {
    drive: Arc<Drive>,
    enabled: bool,
    _voice: synth::play::Sound,
    out: Out,
}

#[derive(Default)]
struct Drive {
    generation: AtomicU32,
    air: [Knob; 2],
    spray: [Knob; 2],
    draw: Knob,
    bearing: Knob,
    cast: Trigger,
    catch: Trigger,
    loose: Trigger,
    strike: Trigger,
}

/// One peak per event, like Knob::raise, but only a callback that
/// started in this generation may take it. The upper word is the cut
/// generation, the lower a positive float (bits ordered by amplitude).
#[derive(Default)]
struct Trigger(AtomicU64);

impl Trigger {
    fn raise(&self, generation: u32, level: f32) {
        if level > 0. && level.is_finite() {
            let word = (u64::from(generation) << 32) | u64::from(level.to_bits());
            self.0.fetch_max(word, Ordering::Relaxed);
        }
    }

    fn take(&self, generation: u32) -> f32 {
        let word = self.0.load(Ordering::Relaxed);
        // Don't retry on the audio thread: a stronger or newer pulse
        // racing this take stays pending, even across mute and resume.
        if word == 0 || word >> 32 != u64::from(generation) {
            return 0.;
        }
        self.0
            .compare_exchange(word, 0, Ordering::Relaxed, Ordering::Relaxed)
            .map_or(0., |taken| f32::from_bits(taken as u32))
    }
}

impl Wake {
    pub fn new(out: Out) -> Self {
        let drive = Arc::new(Drive::default());
        let voice = out.add(Voice::new(drive.clone()));
        Self {
            drive,
            enabled: true,
            _voice: voice,
            out,
        }
    }

    /// Decide before the simulation ticks: a muted throw is not a sound
    /// to save for later, even if the device has stopped calling us.
    pub fn volume(&mut self, volume: f32) {
        if volume > 0. {
            self.enabled = true;
            self.out.volume(volume);
        } else {
            self.quiet();
        }
    }

    pub fn quiet(&mut self) {
        if !self.enabled {
            return;
        }
        self.enabled = false;
        self.out.volume(0.);
        let d = &self.drive;
        d.flow(0., 0., [0.; 2]);
        d.draw.set(0.);
        d.bearing.set(0.);
        for trigger in [&d.cast, &d.catch, &d.loose, &d.strike] {
            trigger.0.store(0, Ordering::Relaxed);
        }
        // Only the game thread publishes. Clear before advancing, so
        // even when the counter wraps there are no old peaks to beat.
        d.generation.fetch_add(1, Ordering::Release);
    }

    /// Between the rope's tick and the body's we know the velocity
    /// `towed`. Separate the pull on the line from hitting a wall.
    pub fn tick(&self, run: &Run, towed: Vec3, bitten: bool, releasing: bool) {
        if !self.enabled {
            return;
        }
        let d = &self.drive;
        let generation = d.generation.load(Ordering::Relaxed);
        if run.intent.throw {
            d.cast.raise(generation, 1.);
        }
        if releasing {
            d.loose
                .raise(generation, 0.35 + 0.65 * (run.vel().length() / 65.).min(1.));
        }
        let impact = run.body.vel.distance(towed) / M;
        // Don't give every little hop or change of facet a percussion hit.
        d.strike
            .raise(generation, ((impact - 11.) / 34.).clamp(0., 1.));
        if let Hook::Bitten { anchor, .. } = run.hook {
            let cord = (anchor - hook::tie(&run.body)) / M;
            let axis = cord.normalize_or_zero();
            d.bearing
                .set(axis.dot(run.view(1., run.intent.pitch).right()));
            if bitten {
                d.catch.raise(generation, 1. / (1. + cord.length() / 240.));
            }
            let load = towed.distance(run.prev.vel) / (M * run.cv.interval());
            let feed = run.vel().dot(axis).max(0.);
            // A stationary rider hanging from a taut line makes no rasp.
            let moving = (run.vel().length() / 9.).min(1.);
            d.draw
                .set((0.65 * (load / 70.).min(1.) + 0.35 * (feed / 40.).min(1.)) * moving);
        } else {
            d.draw.set(0.);
        }
    }

    pub fn frame(&self, run: &Run, place: &Place) {
        if !self.enabled {
            return;
        }
        let velocity = run.vel();
        let right = run.view(1., run.intent.pitch).right();
        let speed = ((velocity.length() - 1.) / 72.).clamp(0., 1.1);
        let room = if speed > 0. {
            place.clearance(run.pos() + Vec3::Y * 0.9, right)
        } else {
            [f32::INFINITY; 2]
        };
        self.drive
            .flow(speed, velocity.normalize_or_zero().dot(right), room);
    }
}

impl Drive {
    fn flow(&self, speed: f32, side: f32, room: [f32; 2]) {
        for (((wind, spray), ear), gap) in self.air.iter().zip(&self.spray).zip([-1., 1.]).zip(room)
        {
            let near = (1. - gap / 9.).clamp(0., 1.);
            wind.set(speed * (1. + 0.23 * ear * side));
            spray.set(speed * near * near);
        }
    }
}

/// First-order filters, gains and envelopes all use the same recurrence.
fn follow(value: &mut f32, target: f32, rate: f32) -> f32 {
    *value += rate * (target - *value);
    // End inaudible tails instead of following them into subnormals.
    if value.abs() < 1e-10 {
        *value = 0.;
    }
    *value
}

#[derive(Default)]
struct Ear {
    speed: f32,
    close: f32,
    drift: f32,
    sub: f32,
    low: f32,
    mid: f32,
    high: f32,
    veil: f32,
}

impl Ear {
    fn wash(&mut self, noise: f32, speed: f32, close: f32, cast: f32, loose: f32) -> f32 {
        let wind = follow(&mut self.speed, speed, 0.001);
        let water = follow(&mut self.close, close, 0.0016);
        // The low, shared buffeting opens into a brighter stereo spray
        // at a surface. Slow eddies break up even a constant-speed glide.
        let drift = follow(&mut self.drift, noise, 0.0004);
        let sub = follow(&mut self.sub, noise, 0.006);
        let low = follow(&mut self.low, noise, 0.022 + 0.022 * wind);
        let mid = follow(&mut self.mid, noise, 0.10 + 0.11 * wind);
        let high = follow(&mut self.high, noise, 0.33 + 0.26 * wind);
        let gust = (1. + 16. * drift).clamp(0.55, 1.5);
        let wash = (low - sub) * (0.44 * wind + 0.45 * loose)
            + (mid - low) * (0.083 * wind + 0.43 * water + 0.46 * cast)
            + (high - mid) * (0.20 * water + 0.17 * loose);
        // Roll the spray off above 5 kHz. Leave the line attack clear.
        follow(&mut self.veil, gust * wash, 0.5)
    }
}

/// A broad noise resonance, not a continuously sounding note.
#[derive(Default)]
struct Band {
    low: f32,
    band: f32,
}

impl Band {
    fn ring(&mut self, noise: f32, hz: f32) -> f32 {
        let step = std::f32::consts::TAU * hz / SR;
        self.low += step * self.band;
        self.band += step * (noise - self.low - 0.58 * self.band);
        self.band
    }
}

#[derive(Default)]
struct Puff {
    peak: f32,
    level: f32,
}

impl Puff {
    fn sample(&mut self, seconds: f32) -> f32 {
        let peak = follow(&mut self.peak, 0., 1. / (SR * seconds));
        follow(&mut self.level, peak, 0.023)
    }
}

struct Voice {
    drive: Arc<Drive>,
    noise: seed::Rng,
    mix: Mix,
}

#[derive(Default)]
struct Mix {
    generation: u32,
    ears: [Ear; 2],
    fibre: Band,
    weight: Band,
    tension: f32,
    bearing: f32,
    cast: Puff,
    catch: Puff,
    loose: Puff,
    strike: Puff,
}

impl Voice {
    fn new(drive: Arc<Drive>) -> Self {
        Self {
            drive,
            noise: seed::Rng::new(0x0F0A_57EA),
            mix: Mix::default(),
        }
    }

    fn begin_block(&mut self) {
        let generation = self.drive.generation.load(Ordering::Acquire);
        if self.mix.generation != generation {
            self.mix = Mix {
                generation,
                ..Mix::default()
            };
        }
    }
}

impl synth::play::Source for Voice {
    fn add(&mut self, out: &mut [f32]) {
        self.begin_block();
        self.mix.add(&self.drive, &mut self.noise, out);
    }
}

impl Mix {
    fn add(&mut self, d: &Drive, noise: &mut seed::Rng, out: &mut [f32]) {
        let air = d.air.each_ref().map(Knob::get);
        let spray = d.spray.each_ref().map(Knob::get);
        let load = d.draw.get();
        let pan = d.bearing.get();
        let mut playing = load > 0. || self.tension > 0.;
        for (puff, event) in [
            (&mut self.cast, &d.cast),
            (&mut self.catch, &d.catch),
            (&mut self.loose, &d.loose),
            (&mut self.strike, &d.strike),
        ] {
            puff.peak = puff.peak.max(event.take(self.generation));
            playing |= puff.peak > 0. || puff.level > 0.;
        }
        // Leave the mixer alone at the title or at rest. The noise
        // sequence then starts with play, independent of the load time.
        if !playing
            && air == [0.; 2]
            && spray == [0.; 2]
            && self.ears.iter().all(|e| e.speed == 0. && e.close == 0.)
        {
            return;
        }
        for frame in out.as_chunks_mut::<2>().0 {
            let cast = self.cast.sample(0.066);
            let catch = self.catch.sample(0.042);
            let loose = self.loose.sample(0.084);
            let strike = self.strike.sample(0.060);
            let pull = follow(&mut self.tension, load, 0.0012);
            let side = follow(&mut self.bearing, pan, 0.003);
            let common = noise.bipolar();
            let body = self.weight.ring(common, 105. + 170. * (catch + strike));
            let rope = self.fibre.ring(
                noise.bipolar(),
                340. + 940. * pull + 1350. * (catch + loose),
            );
            let line = rope * (0.14 * pull + 0.36 * catch + 0.17 * loose) + 0.95 * body * catch;
            for ((ear, sample), ((wind, bank), pan)) in self
                .ears
                .iter_mut()
                .zip(frame)
                .zip(air.into_iter().zip(spray).zip([-0.6, 0.6]))
            {
                let hiss = 0.58 * common + 0.79 * noise.bipolar();
                let wash = ear.wash(hiss, wind, bank, cast, loose);
                *sample += wash + 0.74 * body * strike + line * (1. + pan * side);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn power(samples: &[f32]) -> [f32; 2] {
        let mut ears = [0., 0.];
        for frame in samples.as_chunks::<2>().0 {
            for (s, sum) in frame.iter().zip(&mut ears) {
                *sum += s * s;
            }
        }
        ears.map(|x| x * 2. / samples.len() as f32)
    }

    #[test]
    fn a_bank_passes_the_nearer_ear_and_opens_the_high_end() {
        let hear = |speed, room| {
            let out = Out::manual();
            let sound = Wake::new(out.clone());
            sound.drive.flow(speed, 0., room);
            out.advance(22_050)
        };
        let air = [f32::INFINITY; 2];
        let glide = hear(0.8, air);
        let pass = hear(0.8, [0., 0.]);
        let [distant, _] = power(&glide);
        assert!(distant > 4. * power(&hear(0.3, air))[0]);
        assert!(power(&pass)[0] > 2. * distant);
        let brightness = |samples: &[f32]| {
            let change: f32 = samples.windows(3).map(|s| (s[2] - s[0]).powi(2)).sum();
            change / samples.iter().map(|s| s * s).sum::<f32>()
        };
        assert!(brightness(&pass) > 2. * brightness(&glide));
        let [left, right] = power(&hear(0.8, [0., 12.]));
        assert!(left > right * 2.);
        let [left, right] = power(&hear(0.8, [12., 0.]));
        assert!(right > left * 2.);
    }

    #[test]
    fn a_pull_is_spatial_and_a_slack_line_goes_quiet() {
        let out = Out::manual();
        let sound = Wake::new(out.clone());
        let mut run = Run::new();
        run.intent.yaw = 0.;
        run.hook = Hook::Bitten {
            anchor: hook::tie(&run.body) + Vec3::X * 50. * M,
            length: None,
        };
        // Moving across the anchor, first without tension and then
        // receiving an impulse from the rope, not the terrain.
        run.body.vel = Vec3::NEG_Z * 30. * M;
        run.prev = run.body;
        sound.tick(&run, run.body.vel, false, false);
        assert!(power(&out.advance(4096))[0] < 1e-12);
        run.prev.vel.x -= 60. * run.cv.interval() * M;
        sound.tick(&run, run.body.vel, true, false);
        let catch = power(&out.advance(2048));
        out.advance(16_000);
        // The initial snap dies back to a rasp under load.
        let [left, right] = power(&out.advance(8192));
        assert!(catch[1] > right && right > 4. * left && right > 1e-5);
        run.hook.let_go();
        sound.tick(&run, run.body.vel, false, true);
        assert!(power(&out.advance(3528))[0] > left);
        out.advance(SR as usize);
        assert!(power(&out.advance(4096)).into_iter().all(|p| p < 1e-10));
    }

    #[test]
    fn muted_ticks_cannot_queue_a_cast_for_later() {
        let out = Out::manual();
        let mut run = Run::new();
        run.sound = Some(Wake::new(out.clone()));
        run.sound.as_mut().unwrap().quiet();
        run.intent.throw = true;
        run.step();
        run.intent.throw = false;
        run.hook.let_go();
        // A suspended device hasn't consumed a single frame.
        run.sound.as_mut().unwrap().volume(1.);
        let pending = power(&out.advance(2048));
        assert!(
            pending.into_iter().all(|p| p < 1e-12),
            "stale cast: {pending:?}"
        );
    }

    #[test]
    fn a_relaunch_cuts_a_partly_rendered_envelope() {
        let out = Out::manual();
        let mut run = Run::new();
        run.sound = Some(Wake::new(out.clone()));
        run.intent.throw = true;
        run.step();
        assert!(power(&out.advance(256))[0] > 1e-6);
        run.put_at(Vec3::ZERO, 0.);
        run.sound.as_mut().unwrap().volume(1.);
        let tail = power(&out.advance(2048));
        assert!(
            tail.into_iter().all(|p| p < 1e-12),
            "old envelope: {tail:?}"
        );
    }

    #[test]
    fn a_cut_discards_only_preexisting_triggers() {
        let out = Out::manual();
        let mut run = Run::new();
        run.sound = Some(Wake::new(out.clone()));
        run.intent.throw = true;
        run.step();
        let sound = run.sound.as_mut().unwrap();
        sound.quiet();
        sound.volume(1.);
        assert!(power(&out.advance(2048))[0] < 1e-12);
        // The first callback after a second cut should still hear a
        // throw that happened *after* resuming.
        sound.quiet();
        sound.volume(1.);
        run.step();
        assert!(power(&out.advance(2048))[0] > 1e-6);
    }

    #[test]
    fn a_block_straddling_a_cut_leaves_the_new_cast_for_the_next_block() {
        use synth::play::Source;
        let mut wake = Wake::new(Out::manual());
        let mut voice = Voice::new(wake.drive.clone());
        let mut run = Run::new();
        run.intent.throw = true;
        // Stop the old callback immediately after it checks for a cut.
        voice.begin_block();
        wake.quiet();
        wake.volume(1.);
        wake.tick(&run, run.body.vel, false, false);
        let mut first = [0.; 2];
        voice.mix.add(&voice.drive, &mut voice.noise, &mut first);
        let mut next = [0.; 4096];
        voice.add(&mut next);
        let attack = power(&next)[0];
        assert!(attack > 1e-6, "fresh cast truncated: power {attack}");
        assert!(first.iter().all(|s| s.abs() < 1e-6));
    }

    #[test]
    fn overlapping_impulses_stay_bounded_and_leave_no_drone() {
        let out = Out::manual();
        let sound = Wake::new(out.clone());
        let d = &sound.drive;
        let mut block = [0.; 2 * 441];
        for i in 0..200 {
            let side = if i % 2 == 0 { -1. } else { 1. };
            d.flow(1.1, side, [0., 0.]);
            d.draw.set(1.);
            d.bearing.set(side);
            for k in [&d.strike, &d.catch, &d.cast, &d.loose] {
                k.raise(d.generation.load(Ordering::Relaxed), 1.);
            }
            out.advance_into(&mut block);
            assert!(block.iter().all(|s| s.is_finite() && s.abs() < 1.));
        }
        assert!(power(&block)[0] > 1e-4);
        d.flow(0., 0., [0., 0.]);
        d.draw.set(0.);
        out.advance(2 * SR as usize);
        assert!(power(&out.advance(4096)).into_iter().all(|p| p < 1e-12));
    }
}
