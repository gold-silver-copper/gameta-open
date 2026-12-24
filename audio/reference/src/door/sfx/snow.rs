//! Continuous snow contact: skis hissing and carving, an avalanche's roar.
use dsp::{OnePole, Part, Pink, Smoother, Svf, White, soft};
use synth::play::{Knob, SR, Source};

/// The game's handles on the foley synth.
#[derive(Clone, Debug, Default)]
pub struct FoleyKnobs {
    /// Ski speed on the snow, m/s (0 when not skiing or airborne).
    pub ski: Knob,
    /// How hard the edges bite, 0..1.
    pub carve: Knob,
    /// The snow under the skis: 0..1 powder, 0..1 ice (else packed).
    pub powder: Knob,
    pub ice: Knob,
    /// 0..1: an avalanche's loudness where you are.
    pub rumble: Knob,
    /// Effects volume (settings).
    pub volume: Knob,
}

pub struct Foley {
    k: FoleyKnobs,
    white: White,
    rumble_noise: Pink,
    hiss: Svf,
    scrape: Svf,
    rumble_lp: OnePole,
    rumble_lp2: OnePole,
    s_ski: Smoother,
    s_carve: Smoother,
    s_rumble: Smoother,
    s_vol: Smoother,
}

impl Foley {
    pub fn new(k: FoleyKnobs) -> Foley {
        Foley {
            k,
            white: White::new(12),
            rumble_noise: Pink::new(13),
            hiss: Svf::new(SR, 3000.0, 0.8),
            scrape: Svf::new(SR, 1200.0, 2.0),
            rumble_lp: OnePole::new(SR, 120.0),
            rumble_lp2: OnePole::new(SR, 80.0),
            s_ski: Smoother::new(SR, 0.08, 0.0),
            s_carve: Smoother::new(SR, 0.08, 0.0),
            s_rumble: Smoother::new(SR, 0.3, 0.0),
            s_vol: Smoother::new(SR, 0.2, 0.8),
        }
    }
}

impl Source for Foley {
    fn add(&mut self, out: &mut [f32]) {
        let ski_t = self.k.ski.get().clamp(0.0, 100.0);
        let carve_t = self.k.carve.get().clamp(0.0, 1.0);
        let powder = self.k.powder.get().clamp(0.0, 1.0);
        let ice = self.k.ice.get().clamp(0.0, 1.0);
        let rumble_t = self.k.rumble.get().clamp(0.0, 1.0);
        let vol_t = self.k.volume.get().clamp(0.0, 1.5);
        for (i, frame) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            if i % crate::door::sfx::BLOCK == 0 {
                // filters move at a control rate
                let ski = self.s_ski.value();
                // powder: a low soft hush; ice: a bright hard rasp
                self.hiss
                    .set(&[1800.0 + 120.0 * ski - 900.0 * powder + 900.0 * ice, 0.7]);
                self.scrape
                    .set(&[700.0 + 50.0 * ski, 1.5 + 3.0 * self.s_carve.value()]);
            }
            let ski = self.s_ski.next(ski_t);
            let carve = self.s_carve.next(carve_t);
            let rumble = self.s_rumble.next(rumble_t);
            let vol = self.s_vol.next(vol_t);

            let w = self.white.sample();

            let ski_amt = (ski / 20.0).min(1.2);
            let hiss =
                self.hiss.outputs(w).band * ski_amt * (0.25 + 0.2 * carve) * (1.0 - 0.45 * powder);
            let scrape = self.scrape.outputs(w).band
                * ski_amt
                * carve
                * 0.5
                * (1.0 - 0.6 * powder + 1.2 * ice);

            let rn = self.rumble_noise.sample();
            let rum = self.rumble_lp2.run(self.rumble_lp.run(rn * 6.0)) * rumble * 1.2;

            let c = hiss + scrape;
            let x = soft((c + rum) * vol) * 0.6;
            frame[0] += x;
            frame[1] += x;
        }
    }
}
