//! Offline modal transients plus a continuous weather / movement synth. All
//! state crossing onto play's real-time thread is a clip or an atomic knob.
//! The bed is always environmental: wind, rain, room hum, the player's own
//! breath and clothing. Music (`music.rs`) is silent unless a mode asks for it.
mod design;
mod music;
mod rooms;
use crate::api::Mat;
use crate::sim::Sim;
pub use design::{Palette, Score};
use glam::Vec3;
use play::{Clip, Hear, Knob, Out, SR, Sound, Source};
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum Cue {
    Pulse,
    Bot,
    Link,
    Reset,
    Drain,
    Step,
    Hop,
    Door,
    Bump,
    Dash,
    Glass,
    Bell,
    Menu,
}
use Cue::*;

impl Cue {
    pub const ALL: [Self; 13] = [
        Pulse, Bot, Link, Reset, Drain, Step, Hop, Door, Bump, Dash, Glass, Bell, Menu,
    ];
}

pub struct Note(pub Cue, pub Vec3, pub f32, pub f32);

pub fn surface(m: Mat) -> f32 {
    match m {
        Mat::Metal | Mat::Glass => 1.64,
        Mat::Wood | Mat::Paper => 0.83,
        Mat::Carpet | Mat::Fabric | Mat::Leather => 0.54,
        Mat::Tile | Mat::Stone => 1.25,
        _ => 1.0,
    }
}

// End inaudible tails before repeated multiplications (notably kick^6)
// can leave the callback processing subnormal floats.
fn tail(x: f32) -> f32 {
    if x.abs() < 1.0e-6 { 0.0 } else { x }
}

fn noise(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    (*seed >> 8) as f32 / 8_388_608.0 - 1.0
}

fn make(cue: Cue, tone: Option<design::Tone>) -> Clip {
    let (hz, bend, length, grit, overtone): (f32, f32, f32, f32, f32) = match cue {
        Pulse => (184.0, 635.0, 0.18, 0.07, 2.02),
        Bot => (323.0, -152.0, 0.32, 0.04, 2.53),
        Link => (660.0, 290.0, 0.13, 0.06, 1.5),
        Reset => (392.0, 55.0, 0.63, 0.14, 1.5),
        Drain => (73.0, 202.0, 0.41, 0.39, 1.52),
        Step => (91.0, 71.0, 0.19, 0.85, 3.47),
        Hop => (82.0, 73.0, 0.26, 0.96, 3.16),
        Door => (123.0, -17.0, 0.42, 0.46, 5.6),
        Bump => (65.0, 60.0, 0.24, 0.47, 3.2),
        Dash => (137.0, -87.0, 0.36, 0.79, 2.0),
        Glass => (1734.0, 235.0, 0.52, 0.65, 1.72),
        Bell => (523.25, 0.0, 0.81, 0.01, 1.499),
        Menu => (494.0, 105.0, 0.068, 0.01, 1.98),
    };
    let (hz, bend, length, grit, overtone, gain) = tone
        .map_or((hz, bend, length, grit, overtone, 1.0), |t| {
            (t.hz, t.bend, t.seconds, t.grit, t.overtone, t.gain)
        });
    let mut seed = 71;
    let mut low = 0.0;
    let mut phase = 0.0;
    Clip::render(length, move |t| {
        let x = t / length;
        let n = noise(&mut seed);
        low += (n - low) * (0.04 + 0.32 * (1.0 - x).powi(6));
        phase += TAU / SR * (hz + bend * (-12.0 * x).exp());
        let ring = phase.sin() + 0.36 * (phase * overtone).sin();
        let env = (1.0 - x).powi(3) * (t * 600.0).min(1.0);
        let dust = low * 1.9 + n * 0.19;
        tail((ring * (1.0 - grit) + grit * dust) * env * 0.43 * gain)
    })
}

#[derive(Clone, Default)]
struct Mix {
    wind: Knob,
    rain: Knob,
    room: Knob,
    drive: Knob,
    music: Knob,
    controls: design::Controls,
    attenuation: Knob,
    rate_bias: Knob,
    hits: Knob,
    bus: rooms::Bus,
}

#[derive(Default)]
struct Air {
    mix: Mix,
    music: music::Music,
    bed: rooms::Bed,
    seed: u32,
    low: f32,
    mid: f32,
    side: f32,
    slow: f32,
    phase: f32,
    carrier: f32,
    /// `mix.hits` is a running total written by the game thread; the
    /// difference since the last block becomes heat, which decays here.
    seen: f32,
    heat: f32,
    effort: f32,
    breath: f32,
    stride: f32,
}

impl Source for Air {
    fn add(&mut self, out: &mut [f32]) {
        let wind = self.mix.wind.get();
        let rain = self.mix.rain.get();
        let room = self.mix.room.get();
        let drive = tail(self.mix.drive.get());
        let music = self.mix.music.get();
        let mut tuning = self.mix.controls.read();
        tuning.gain *= 1.0 - self.mix.attenuation.get();
        tuning.rate *= 1.0 + self.mix.rate_bias.get();
        let hits = self.mix.hits.get();
        self.heat = (self.heat + (hits - self.seen).max(0.0)).min(1.0);
        self.seen = hits;
        self.bed.begin(&self.mix.bus, out.len() / 2);
        let dt = TAU / SR;
        for [l, r] in out.as_chunks_mut::<2>().0 {
            // Two noise streams so rain and cloth are not the same in both ears.
            let n = noise(&mut self.seed);
            let m = noise(&mut self.seed);
            self.low += (n - self.low) * 0.012;
            self.mid += (n - self.mid) * 0.17;
            self.side += (m - self.side) * 0.17;
            self.slow += (n - self.slow) * 0.001;
            self.phase = (self.phase + dt * 0.21) % TAU;
            self.carrier = (self.carrier + dt * 50.0) % TAU;
            self.heat = tail(self.heat * 0.99996);
            // Breath: exertion builds and fades over seconds; it quickens
            // the cycle and the out-breath is louder than the in-breath.
            self.effort += (drive - self.effort) * 0.00001;
            if drive == 0.0 {
                self.effort = tail(self.effort);
            }
            self.breath = (self.breath + dt * (0.24 + 0.55 * self.effort)) % TAU;
            let lung = self.breath.sin();
            let air = lung * lung * if lung > 0.0 { 1.0 } else { 0.45 };
            let breath = (self.mid - self.low) * air * (0.004 + 0.034 * self.effort);
            // Clothing: a swish per stride, alternating sides with the legs.
            self.stride = (self.stride + dt * 1.9 * drive) % TAU;
            let leg = self.stride.sin();
            let swish = leg.powi(4) * drive;
            let cloth = ((n - self.mid) * 0.016 + (m - self.side) * 0.006) * swish;
            let rush = (self.low - self.slow) * (0.06 + wind * 0.46);
            let fall = rain * 0.048;
            let hum = self.bed.hum(self.carrier);
            let (left, right) = self.music.tick(music::Cues {
                mode: music,
                tuning,
                drive,
                heat: self.heat,
                room,
            });
            let (a, b) = self
                .bed
                .tick(n, m, self.low, self.mid, self.side, self.phase);
            let bed = hum + rush + breath;
            *l += a + bed + left + (self.mid + n * 0.19) * fall + cloth * (1.0 + 0.5 * leg);
            *r += b
                + bed
                + right
                + (self.side + m * 0.19) * fall
                + cloth * (1.0 - 0.5 * leg)
                + self.slow * wind * 0.12;
        }
    }
}

pub struct Audio {
    _air: Sound,
    out: Out,
    mix: Mix,
    clips: Vec<(Cue, Clip)>,
    palette: Option<Palette>,
    score: Option<Score>,
    scene: rooms::Scene,
}

impl Audio {
    pub fn new() -> Self {
        let out = if window::scripted() {
            Out::manual()
        } else {
            Out::start()
        };
        out.volume(0.0);
        let mix = Mix::default();
        let air = out.add(Air {
            mix: mix.clone(),
            ..Air::default()
        });
        let clips = Cue::ALL.into_iter().map(|c| (c, make(c, None))).collect();
        Self {
            _air: air,
            out,
            mix,
            clips,
            palette: None,
            score: None,
            scene: rooms::Scene::default(),
        }
    }
    pub fn configure(
        &mut self,
        palette: Option<&Palette>,
        score: Option<&Score>,
        volume: u8,
        rate: u8,
    ) {
        self.mix
            .attenuation
            .set(1.0 - f32::from(volume.min(100)) / 100.0);
        self.mix
            .rate_bias
            .set(f32::from(rate.clamp(75, 125)) / 100.0 - 1.0);
        if self.score.as_ref() != score {
            self.mix.controls.select(score);
            self.score = score.cloned();
        }
        if self.palette.as_ref() == palette {
            return;
        }
        // Render only changed cues here on the game thread. Existing voices
        // finish playing their old clips; Out retires those off the callback.
        for (cue, clip) in &mut self.clips {
            let key = *cue;
            let tone = |p: &Palette| p.cues.iter().find(|t| t.cue == key).copied();
            let next = palette.and_then(tone);
            if next != self.palette.as_ref().and_then(tone) {
                *clip = make(*cue, next);
            }
        }
        self.palette = palette.cloned();
    }
    pub fn mix(&mut self, sim: &Sim, moving: bool, volume: f32, music: u8, eye: Vec3, right: Vec3) {
        self.scene.update(sim, moving, eye, right, &self.mix.bus);
        let speed = if moving { sim.w.speed() } else { 0.0 };
        let exposure = self.scene.room.exposure();
        self.out.volume(volume);
        self.mix.wind.set((speed / 24.0 + 0.13 * exposure).min(1.0));
        self.mix.rain.set(if sim.map == crate::maps::Map::Resort {
            0.0
        } else {
            sim.w.rules.rain * exposure
        });
        self.mix.room.set(if moving {
            sim.enclosure
        } else {
            self.scene.room.shelter
        });
        self.mix.drive.set((speed / 12.0).min(1.0));
        self.mix.music.set(music as f32);
    }
    pub fn play(&mut self, note: Note, eye: Vec3, right: Vec3, space: &crate::space::Space) {
        let Note(cue, pos, gain, pitch) = note;
        let d = pos - eye;
        let Some((_, clip)) = self.clips.iter().find(|(c, _)| *c == cue) else {
            return;
        };
        // Left/right from the pan; front/back from a duller, quieter rear;
        // distance from level and the time sound takes to arrive.
        let (far, dir) = (d.length(), d.normalize_or_zero());
        let behind = Vec3::Y.cross(right).dot(dir).min(0.0).abs();
        let room = &self.scene.room;
        let mut hear = Hear {
            gain: gain / (1.0 + far * far * 0.024) * (1.0 - 0.28 * behind),
            pan: right.dot(dir).clamp(-0.92, 0.92),
            pitch: pitch * (1.0 - 0.035 * behind),
            delay: (far / 343.0).min(0.25),
        };
        if cue != Menu && self.scene.rays > 0 && (2.5..32.0).contains(&far) {
            self.scene.rays -= 1;
            if space.ray(eye, dir * (far - 0.3)).blocked {
                hear.gain *= 0.38;
                hear.pitch *= 0.94;
            }
        }
        self.out.play(clip, hear);
        let level = self
            .palette
            .as_ref()
            .and_then(|p| p.cues.iter().find(|t| t.cue == cue))
            .map_or(hear.gain, |t| hear.gain * t.gain)
            .clamp(0.0, 1.0);
        if cue == Step {
            self.mix.bus.kit.raise(level * self.scene.kit);
            if room.powder {
                self.mix.bus.crunch.raise(level);
            }
        }
        if cue != Menu && room.wet > 0.02 {
            self.mix.bus.wash.raise(level * room.wet);
            let pan = room.pan(right);
            let reflection = Hear {
                pan: pan * 0.65 - hear.pan * 0.35,
                gain: hear.gain * room.wet * 0.33,
                delay: hear.delay + room.delay,
                pitch: hear.pitch * (0.94 + room.hard * 0.06),
            };
            self.out.play(clip, reflection);
            self.out.play(
                clip,
                Hear {
                    pan: -reflection.pan * 0.75,
                    gain: reflection.gain * room.hard * 0.67,
                    delay: hear.delay + 2.7 * room.delay,
                    pitch: reflection.pitch * 0.98,
                },
            );
        }
        // What the player does stirs the score.
        let stir = match cue {
            Pulse | Link => 0.12,
            Reset => 0.45,
            Dash | Hop => 0.2,
            Drain => 0.3,
            Glass => 0.25,
            _ => 0.0,
        };
        if stir > 0.0 {
            self.mix.hits.set(self.mix.hits.get() + stir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synth_stays_finite_without_allocating() {
        let mut air = Air::default();
        air.mix.music.set(2.0);
        air.mix.drive.set(1.0);
        let score: Score = ron::from_str(
            r#"(id:"fast",rate:1.5,transpose:12,organ:1.0,
            drums:1.0,echo:1.0,gain:0.8)"#,
        )
        .unwrap();
        air.mix.controls.select(Some(&score));
        let mut samples = [0.0; 2048];
        for i in 0..640 {
            if i == 128 {
                air.mix.drive.set(0.0);
                air.mix.hits.set(1.0);
            }
            samples.fill(0.0);
            assert_no_alloc::assert_no_alloc(|| air.add(&mut samples));
            assert!(samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        }
        assert_eq!(air.heat, 0.0);
    }

    /// Runs a fresh score for `seconds`; returns (rms, peak, sixteenths, sections seen).
    fn run(mode: f32, drive: f32, seconds: f32) -> (f32, f32, u32, u32) {
        let mut score = music::Music::default();
        let cues = music::Cues {
            mode,
            tuning: design::Controls::default().read(),
            drive,
            heat: drive,
            room: 0.5,
        };
        let (mut sum, mut peak, mut seen) = (0.0_f64, 0.0_f32, 0_u32);
        let count = (seconds * SR) as u32;
        assert_no_alloc::assert_no_alloc(|| {
            for _ in 0..count {
                let (l, r) = score.tick(cues);
                assert!(l.is_finite() && r.is_finite());
                sum += (l * l + r * r) as f64;
                peak = peak.max(l.abs()).max(r.abs());
                seen |= 1 << (score.section * 8 + score.key);
            }
        });
        (
            (sum / (2.0 * count as f64)).sqrt() as f32,
            peak,
            score.step,
            seen.count_ones(),
        )
    }

    #[test]
    fn simulation_mode_has_no_music() {
        assert_eq!(run(0.0, 1.0, 2.0).1, 0.0);
    }

    #[test]
    fn both_moods_sound_bounded_and_extreme_is_the_denser_one() {
        let (calm, calm_peak, calm_steps, _) = run(1.0, 0.2, 20.0);
        let (wild, wild_peak, wild_steps, _) = run(2.0, 1.0, 20.0);
        assert!(
            calm > 0.004 && wild > calm * 1.2,
            "rms calm {calm}, extreme {wild}"
        );
        assert!(calm_peak <= 0.24 && wild_peak <= 0.24);
        assert!(
            calm_steps == 0 && wild_steps > 150,
            "only the extreme mood runs the drum clock"
        );
    }

    #[test]
    fn extreme_follows_the_player_and_keeps_changing() {
        let (_, _, slow, _) = run(2.0, 0.0, 30.0);
        let (_, _, fast, states) = run(2.0, 1.0, 60.0);
        assert!(
            fast > slow * 2 + slow / 16,
            "tempo rises with speed: {slow} then {fast} sixteenths"
        );
        assert!(states >= 4, "only {states} section/key states in a minute");
        // Same-run determinism: two fresh scores given the same cues agree.
        assert_eq!(run(2.0, 0.7, 3.0), run(2.0, 0.7, 3.0));
    }
}
