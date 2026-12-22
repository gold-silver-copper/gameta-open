//! What we hear through the airframe or the floor, distinct from the exhaust.
//! A blade displaces air, a grouser strikes the ice, a tread block scuffs it.
//! Their common clock is the passage of one element, not the throttle lever.

use crate::{cat, cockpit::Cab, flight, rover};
use dsp::{OnePole, Part, Smoother, White};
use synth::play::{Knob, SR, Source};
use compose::door::sfx::EngineNote;

#[derive(Clone, Default)]
pub(super) struct Motion {
    rate: Knob,
    beat: Knob,
    grit: Knob,
    pub(super) impact: Knob,
}

impl Motion {
    pub(super) fn set(&self, cab: Cab, note: EngineNote, speed: f32, level: f32) {
        let load = note.load.clamp(0., 1.);
        let speed = speed.abs();
        let shaft = note.revs / 60.;
        let (rate, beat, grit) = match cab {
            Cab::Heli => (
                shaft * 2. / flight::REDUCTION,
                0.32 + 0.68 * load,
                0.12 + 0.38 * load + 0.12 * (speed / 40.).min(1.),
            ),
            Cab::Plane => (
                shaft * 2.,
                0.1 + 0.36 * load,
                0.12 + 0.26 * load + 0.24 * (speed / 60.).min(1.),
            ),
            Cab::Cat => {
                let roll = (speed / 4.).min(1.);
                (
                    speed * cat::SHOES as f32 / cat::BELT,
                    0.66 * roll,
                    0.8 * roll,
                )
            }
            Cab::Rover => {
                let roll = (speed / 10.).min(1.);
                (
                    speed * rover::LUGS as f32 / (std::f32::consts::TAU * rover::RADIUS),
                    0.12 * roll,
                    0.55 * roll,
                )
            }
        };
        self.rate.set(rate);
        self.beat.set(beat * level);
        self.grit.set(grit * level);
    }

    pub(super) fn quiet(&self) {
        self.beat.set(0.);
        self.grit.set(0.);
    }
}

pub(super) struct Running {
    motion: Motion,
    noise: White,
    skin: OnePole,
    floor: OnePole,
    dc: OnePole,
    hz: Smoother,
    beat: Smoother,
    grit: Smoother,
    phase: f32,
    crush: f32,
    frame: OnePole,
}

impl Running {
    pub(super) fn new(motion: Motion) -> Self {
        Self {
            motion,
            noise: White::new(37),
            skin: OnePole::new(SR, 950.),
            floor: OnePole::new(SR, 135.),
            dc: OnePole::new(SR, 32.),
            hz: Smoother::new(SR, 0.05, 0.),
            beat: Smoother::new(SR, 0.028, 0.),
            grit: Smoother::new(SR, 0.028, 0.),
            phase: 0.,
            crush: 0.,
            frame: OnePole::new(SR, 170.),
        }
    }
}

impl Source for Running {
    fn add(&mut self, out: &mut [f32]) {
        let beat = self.motion.beat.get();
        let grit = self.motion.grit.get();
        self.crush = self.crush.max(self.motion.impact.take());
        if beat == 0.
            && grit == 0.
            && self.crush < 1e-6
            && self.beat.value().max(self.grit.value()) < 1e-6
        {
            return;
        }
        let rate = self.motion.rate.get();
        for [l, r] in out.as_chunks_mut::<2>().0 {
            self.phase = (self.phase + self.hz.next(rate) / SR).fract();
            // A rounded pressure front and an irregular wake. High-pass
            // the thud so even a crawling track cannot push the cone off centre.
            let edge = 1. - (2. * self.phase - 1.).abs();
            let push = edge * edge * edge * edge;
            let thud = self.dc.high(self.floor.run(push)) * self.beat.next(beat);
            let noise = self.noise.sample();
            let air = self.skin.run(noise);
            let wash = air * self.grit.next(grit) * (0.22 + 0.78 * push);
            // A short tearing attack followed by the deeper, longer decay
            // of the frame. The engine can cut out without cutting the tail.
            let mut x = 0.44 * thud + wash;
            if self.crush > 1e-6 {
                let crack = 0.37 * self.crush.powi(5) * noise;
                x += crack + self.crush * self.frame.run(noise) * 1.35;
                self.crush *= 1. - 6.5 / SR;
            }
            *l += x;
            *r += x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(cab: Cab, rpm: f32, load: f32, speed: f32) -> (f32, f32) {
        let mut sound = Running::new(Motion::default());
        let note = EngineNote {
            revs: rpm,
            load,
            ..EngineNote::default()
        };
        sound.motion.set(cab, note, speed, 0.35);
        let mut audio = vec![0.; SR as usize * 2];
        sound.add(&mut audio);
        assert!(audio.iter().all(|x| x.is_finite() && x.abs() < 0.6));
        let power = audio.iter().map(|x| x * x).sum::<f32>() / audio.len() as f32;
        let rate = sound.motion.rate.get();
        sound.motion.quiet();
        audio.fill(0.);
        sound.add(&mut audio);
        assert!(audio.iter().rev().take(2048).all(|x| x.abs() < 1e-6));
        (rate, power)
    }

    #[test]
    fn impact_rings_out_once_even_with_the_engine_off() {
        let mut sound = Running::new(Motion::default());
        sound.motion.impact.set(1.);
        sound.motion.quiet();
        let mut audio = vec![0.; SR as usize * 2];
        sound.add(&mut audio);
        assert!(audio.iter().all(|x| x.is_finite()));
        let power = |a: &[f32]| a.iter().map(|x| x * x).sum::<f32>();
        let early = power(&audio);
        audio.fill(0.);
        sound.add(&mut audio);
        assert!(early > 0.01 && power(&audio) < early * 0.001);
    }

    #[test]
    fn parked_treads_do_not_follow_engine_speed() {
        for cab in [Cab::Cat, Cab::Rover] {
            assert_eq!(render(cab, 2000., 0.5, 0.).1, 0.);
            let (slow, level) = render(cab, 1200., 0.2, 3.);
            let (fast, louder) = render(cab, 1200., 0.2, -6.);
            assert!((2. * slow - fast).abs() < 1e-4 && louder > level && level > 0.);
        }
    }

    #[test]
    fn blade_passes_are_audible_at_rest_and_follow_the_shaft() {
        let (rotor, idle) = render(Cab::Heli, 2600., 0., 0.);
        let (prop, _) = render(Cab::Plane, 2600., 0., 0.);
        assert!(idle > 0. && render(Cab::Heli, 2600., 1., 0.).1 > idle);
        assert!(prop > rotor && (prop - 2. * 2600. / 60.).abs() < 1e-4);
        let (rate, slipstream) = render(Cab::Plane, 1600., 0., 55.);
        let (same, taxi) = render(Cab::Plane, 1600., 0., 5.);
        assert!(rate == same && slipstream > taxi);
    }
}
