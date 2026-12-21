use play::{Knob, Out, Source};
pub struct Sound {
    pub rain: Knob,
    pub step: Knob,
    pub shot: Knob,
    pub bell: Knob,
    _voice: play::Sound,
    _out: Out,
}
impl Sound {
    pub fn new() -> Self {
        Self::on(Out::start())
    }
    fn on(out: Out) -> Self {
        let rain = Knob::default();
        let step = Knob::default();
        let shot = Knob::default();
        let bell = Knob::default();
        let voice = out.add(Ridge {
            rain: rain.clone(),
            step: step.clone(),
            shot: shot.clone(),
            bell: bell.clone(),
            bell_env: 0.,
            bell_time: 0.,
            seed: 17,
            low: 0.,
            step_env: 0.,
            shot_env: 0.,
            phase: 0.,
        });
        Self {
            rain,
            step,
            shot,
            bell,
            _voice: voice,
            _out: out,
        }
    }
}
struct Ridge {
    rain: Knob,
    step: Knob,
    shot: Knob,
    bell: Knob,
    bell_env: f32,
    bell_time: f32,
    seed: u32,
    low: f32,
    step_env: f32,
    shot_env: f32,
    phase: f32,
}
impl Source for Ridge {
    fn add(&mut self, out: &mut [f32]) {
        let rain = self.rain.get();
        if self.bell.take() > 0. {
            self.bell_env = 1.;
            self.bell_time = 0.;
        }
        self.step_env = self.step_env.max(self.step.take());
        self.shot_env = self.shot_env.max(self.shot.take());
        for pair in out.as_chunks_mut::<2>().0 {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let n = (self.seed >> 8) as f32 / 8388608. - 1.;
            self.low += 0.083 * (n - self.low);
            self.phase = (self.phase + 82.41 / play::SR).fract();
            let ring = (self.phase * std::f32::consts::TAU).sin();
            let mut bell = 0.;
            if self.bell_env > 0.0001 {
                let a = self.bell_time * std::f32::consts::TAU * 196.;
                bell = 0.083
                    * self.bell_env
                    * (a.sin() + 0.55 * (a * 2.01).sin() + 0.27 * (a * 2.397).sin());
                self.bell_time += 1. / play::SR;
                self.bell_env *= 0.999981;
            }
            let sample = bell
                + rain * (0.034 * n + 0.062 * self.low)
                + self.step_env * (0.13 * self.low + 0.06 * ring)
                + self.shot_env * (0.44 * n + 0.22 * ring);
            self.shot_env *= 0.99945;
            self.step_env *= 0.9991;
            for s in pair {
                *s += sample;
            }
        }
    }
}

#[test]
fn the_bell_fades_and_shelter_attenuates_rain() {
    let energy = |frames: Vec<f32>| {
        assert!(frames.iter().all(|x| x.is_finite() && x.abs() <= 1.));
        frames.iter().map(|x| x * x).sum::<f32>()
    };
    let s = Sound::on(Out::manual());
    s.rain.set(gunfight_sim::hearing::rain_bed(1., true));
    let outside = energy(s._out.advance(44100));
    s.rain.set(gunfight_sim::hearing::rain_bed(1., false));
    let inside = energy(s._out.advance(44100));
    assert!(outside > inside * 4. && inside > 0.);
    s.rain.set(0.);
    s.bell.raise(1.);
    let strike = energy(s._out.advance(44100));
    let tail = energy(s._out.advance(44100));
    assert!(strike > tail && tail > 0.);
}
