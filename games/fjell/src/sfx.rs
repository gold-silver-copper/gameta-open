//! The mountain's one-shot clips. Wind, steps and continuous snow contact
//! are shared with Antarctica through `audio/sfx`.
use dsp::{OnePole, Part, Svf};
use synth::play::{Clip, SR};
use seed::Rng;

/// The one-shot sounds, rendered once at start.
pub struct Clips {
    pub axe_ice: Clip,
    pub axe_rock: Clip,
    pub land: Clip,
    pub crash: Clip,
    pub piton: Clip,
    pub cairn: Clip,
    pub click: Clip,
    pub crack: Clip,
}

fn env(t: f32, attack: f32, decay: f32) -> f32 {
    if t < attack {
        t / attack
    } else {
        (-(t - attack) / decay).exp()
    }
}

impl Clips {
    pub fn new() -> Clips {
        let mut rng = Rng::new(77);
        let noise = move || rng.bipolar();
        let axe_ice = {
            let mut n = noise;
            let mut bp = Svf::new(SR, 3800.0, 3.0);
            Clip::render(0.35, move |t| {
                let ring = (t * 2630.0 * std::f32::consts::TAU).sin() * 0.3
                    + (t * 4210.0 * std::f32::consts::TAU).sin() * 0.2;
                (bp.outputs(n()).band * 1.5 * env(t, 0.001, 0.03) + ring * env(t, 0.001, 0.08))
                    * 0.7
            })
        };
        let axe_rock = {
            let mut n = noise;
            let mut bp = Svf::new(SR, 1500.0, 1.5);
            Clip::render(0.25, move |t| {
                let ring = (t * 1820.0 * std::f32::consts::TAU).sin() * 0.25;
                (bp.outputs(n()).band * 1.6 * env(t, 0.001, 0.02) + ring * env(t, 0.001, 0.05))
                    * 0.7
            })
        };
        let land = {
            let mut n = noise;
            let mut lp = OnePole::new(SR, 500.0);
            Clip::render(0.5, move |t| {
                let thump =
                    (t * (90.0 - 50.0 * t) * std::f32::consts::TAU).sin() * env(t, 0.002, 0.08);
                (thump * 0.9 + lp.run(n()) * 2.0 * env(t, 0.005, 0.12)) * 0.8
            })
        };
        let crash = {
            let mut n = noise;
            let mut lp = OnePole::new(SR, 900.0);
            Clip::render(1.0, move |t| {
                let thump =
                    (t * (70.0 - 30.0 * t) * std::f32::consts::TAU).sin() * env(t, 0.002, 0.15);
                (thump + lp.run(n()) * 2.5 * env(t, 0.01, 0.3)) * 0.8
            })
        };
        let piton = Clip::render(0.9, |t| {
            let partials = [(1870.0, 1.0), (3920.0, 0.5), (5610.0, 0.3)];
            partials
                .iter()
                .map(|(f, a)| (t * f * std::f32::consts::TAU).sin() * a * env(t, 0.001, 0.12 / a))
                .sum::<f32>()
                * 0.4
        });
        let cairn = Clip::render(5.0, |t| {
            // a deep, cold bell: inharmonic partials, long tail
            let partials = [
                (110.0, 1.0, 3.5),
                (220.7, 0.6, 2.5),
                (293.0, 0.45, 2.0),
                (414.0, 0.35, 1.4),
                (587.0, 0.25, 1.0),
                (880.0, 0.12, 0.6),
            ];
            partials
                .iter()
                .map(|(f, a, d)| (t * f * std::f32::consts::TAU).sin() * a * env(t, 0.003, *d))
                .sum::<f32>()
                * 0.35
        });
        let click = Clip::render(0.05, |t| {
            (t * 2000.0 * std::f32::consts::TAU).sin() * env(t, 0.001, 0.008) * 0.3
        });
        let crack = {
            let mut n = noise;
            let mut hp = OnePole::new(SR, 600.0);
            Clip::render(2.5, move |t| {
                // a slab breaks: a sharp crack, then a settling whump
                let c = hp.high(n()) * env(t, 0.0005, 0.04) * 2.0;
                let whump = (t * 45.0 * std::f32::consts::TAU).sin()
                    * env(t - 0.05, 0.2, 0.7)
                    * if t > 0.05 { 1.0 } else { 0.0 };
                c + whump * 0.8
            })
        };
        Clips {
            axe_ice,
            axe_rock,
            land,
            crash,
            piton,
            cairn,
            click,
            crack,
        }
    }
}

#[cfg(test)]
mod tests {
    use synth::play::Source;
    use compose::door::sfx::snow::{Foley, FoleyKnobs};

    /// The foley synth runs on the audio callback: it must not allocate.
    #[test]
    fn foley_does_not_allocate() {
        let k = FoleyKnobs::default();
        k.ski.set(20.0);
        k.carve.set(1.0);
        k.rumble.set(1.0);
        k.volume.set(1.0);
        let mut f = Foley::new(k);
        let mut buf = vec![0.0f32; 1024];
        assert_no_alloc::assert_no_alloc(|| {
            for _ in 0..50 {
                f.add(&mut buf);
            }
        });
        assert!(buf.iter().all(|x| x.is_finite()));
    }
}
