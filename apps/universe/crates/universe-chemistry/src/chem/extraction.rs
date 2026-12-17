//! A solute shared between two liquids that do not mix: water below, an organic solvent above,
//! shaken in a separatory funnel. Each solute molecule crosses the boundary by chance, as often
//! as it finds the boundary from its layer (the smaller the layer, the oftener); a crossing into
//! the organic layer leans against a crossing back by the Boltzmann factor of the energy the
//! molecule loses there, split evenly between the two ways. Where the crossings balance, the
//! concentrations stand in the partition coefficient K = [S]org/[S]aq = e^(ΔG/RT).

use crate::math::TwoState;
use crate::math::number::square_root_of;
use crate::phys::constants::GAS;
use crate::phys::thermal::boltzmann;
use crate::units::*;
use crate::{
    Anchor, Axis, Count, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage,
    Switch, Trace, ink,
};

const GAIN: Slider<KilojoulePerMole> = Slider::new(
    0,
    Range::new("solute's energy lower in the organic layer", 0., 8., 4.).sym("ΔG"),
);
const ORGANIC: Slider<Millilitre> =
    Slider::new(1, Range::new("organic layer", 10., 100., 50.).sym("V_org"));
const PARAMS: &[Param] = &[GAIN.param, ORGANIC.param];
/// The water layer; the funnel's temperature; the solute molecules.
const WATER: Q<Millilitre> = Q::new(50.);
const WARM: Q<Kelvin> = Q::new(298.15);
const SOLUTE: u64 = 600;
/// How often a molecule finds the boundary: this volume of its layer a second, shaken.
const SHAKEN: Q<MillilitrePerSecond> = Q::new(25.);
/// The crossings settle for this long before they are averaged, and are averaged this long
/// more before they are read.
const SETTLE: Q<Second> = Q::new(4.);
const AVERAGED: Q<Second> = Q::new(2.);
const SECOND: Q<Second> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
const KJ: Q<KilojoulePerMole> = Q::new(1.);
const SHARE: &str = "share in the organic layer";
const K: &str = "partition coefficient K";

struct Extraction {
    /// The solute's molecules: in the water (off) or in the organic layer (on).
    crowd: TwoState,
    gain: Q<KilojoulePerMole>,
    organic: Q<Millilitre>,
    /// Whether the layers pull on the solute differently (the lean of the crossings).
    pulled: bool,
    /// The share in the organic layer, averaged since the crossings settled.
    mean: Q<Pure>,
    since: Q<Second>,
    tried: Vec<[f64; 2]>,
}

/// The law worked apart: K = e^(ΔG/RT).
fn k_law(gain: Q<KilojoulePerMole>) -> Q<Pure> {
    let rt: Q<JoulePerMole> = (GAS * WARM).to();
    ONE * (gain.to::<JoulePerMole>().value() / rt.value()).exp()
}

/// The share of the solute in the organic layer the law gives: K V_org / (K V_org + V_aq).
fn share_law(gain: Q<KilojoulePerMole>, organic: Q<Millilitre>) -> Q<Pure> {
    let k = k_law(gain).value();
    let (o, w) = (organic.value(), WATER.value());
    ONE * (k * o / (k * o + w))
}

impl Extraction {
    fn new(seed: u64) -> Self {
        let mut crowd = TwoState::new(seed);
        crowd.n = SOLUTE;
        crowd.held = true;
        let mut e = Self {
            crowd,
            gain: GAIN.start(),
            organic: ORGANIC.start(),
            pulled: true,
            mean: Q::new(0.),
            since: SECOND * 0.,
            tried: Vec::new(),
        };
        e.shake();
        e
    }

    /// The funnel filled again: all the solute in the water, none crossed yet.
    fn shake(&mut self) {
        self.crowd.e.refill(&[SOLUTE, 0]);
        (self.mean, self.since) = (Q::new(0.), SECOND * 0.);
    }

    /// Each molecule's crossings a second, into the organic layer and back: as often as it
    /// finds the boundary from its layer, leaning by the Boltzmann factor of the energy it
    /// loses going in (one call, its root each way).
    fn rates(&self) -> (Q<PerSecond>, Q<PerSecond>) {
        let lean = if self.pulled {
            let rt: Q<JoulePerMole> = (GAS * WARM).to();
            square_root_of(boltzmann(
                -self.gain.to::<JoulePerMole>().value(),
                rt.value(),
            ))
        } else {
            1.
        };
        let finds = |v: Q<Millilitre>| -> Q<PerSecond> { (SHAKEN / v).to() };
        (finds(WATER) * lean, finds(self.organic) / lean)
    }

    fn share_now(&self) -> Q<Pure> {
        ONE * self.crowd.share_on()
    }

    fn read(&self) -> bool {
        self.since > SETTLE + AVERAGED
    }

    /// The partition coefficient measured: the two layers' concentrations from the averaged
    /// share.
    fn k_measured(&self) -> Q<Pure> {
        self.k_of(self.mean)
    }

    /// The partition coefficient of a share in the organic layer: the two layers'
    /// concentrations.
    fn k_of(&self, share: Q<Pure>) -> Q<Pure> {
        let p = share.value().clamp(1e-9, 1. - 1e-9);
        ONE * ((p / self.organic.value()) / ((1. - p) / WATER.value()))
    }

    /// The spread chance alone gives the averaged share: each molecule's place forgets itself
    /// at the two crossing rates together, so over a time T its share averages T (a + b)/2
    /// fresh looks of the crowd.
    fn spread(&self) -> Q<Pure> {
        let p = share_law(self.gain, self.organic).value();
        let (a, b) = self.rates();
        let looks = ((self.since - SETTLE).value() * (a + b).value() / 2.).max(1.);
        ONE * (p * (1. - p) / SOLUTE as f64 / looks).sqrt()
    }

    fn advance(&mut self, dt: Q<Second>) {
        let left = crate::Dt::new(dt.value()).unwrap_or_default();
        let mut left = crate::bounded(left, crate::step!(0.05));
        while left.s() > 1e-12 {
            let h = left.at_most(0.05);
            left -= h;
            // The crowd's own hops: one taken away happens at no rate.
            let (a, b) = self.rates();
            let [on, back] = self.crowd.hops;
            self.crowd.e.set_rate(0, if on { a.value() } else { 0. });
            self.crowd.e.set_rate(1, if back { b.value() } else { 0. });
            self.crowd.e.advance(h, 100_000);
            self.since = self.since + SECOND * h.s();
            if self.since > SETTLE {
                let w = h.s() / (self.since - SETTLE).value().max(h.s());
                self.mean = self.mean + (self.share_now() - self.mean) * w;
            }
        }
        if self.read() {
            let g = self.gain.value();
            crate::kit::keep(&mut self.tried, [g, self.mean.value()], 0.2);
        }
    }

    /// The funnel's half width a share `u` of the way up its body (0 its stem, 1 its shoulder):
    /// a pear, narrow below.
    fn half(u: f32) -> f32 {
        let u = u.clamp(0., 1.);
        0.012 + 0.2 * u.powf(0.6) * (1. - 0.55 * u.powi(5))
    }

    /// Where on the body (a share of its height) a volume `share` of the whole fill ends, the
    /// fill up to `top`: the slices' areas added up from the stem.
    fn up_to(share: f64, top: f32) -> f32 {
        let n = 200;
        let slice = |i: usize| Self::half(top * (i as f32 + 0.5) / n as f32).powi(2);
        let whole: f32 = (0..n).map(slice).sum();
        let mut sum = 0.;
        for i in 0..n {
            sum += slice(i);
            if f64::from(sum / whole) >= share {
                return top * (i as f32 + 1.) / n as f32;
            }
        }
        top
    }
}

/// The funnel's body: from its stem at y 0.74 up to its shoulder at 0.2, centred at x 0.6.
const STEM: f32 = 0.74;
const TALL: f32 = 0.54;
const MID: f32 = 0.6;
/// The fill reaches this share of the body.
const FILL: f32 = 0.86;

impl Model for Extraction {
    fn set(&mut self, values: &[f64]) {
        let (gain, organic) = (GAIN.read(values), ORGANIC.read(values));
        if (gain, organic) != (self.gain, self.organic) {
            (self.gain, self.organic) = (gain, organic);
            self.shake();
        }
    }

    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.pulled {
            self.pulled = on;
            self.tried.clear();
            self.shake();
        }
        // The molecules crossing: the crowd's own hops, both ways.
        if index == 1 && self.crowd.hops != [on; 2] {
            self.crowd.switch(0, on);
            self.crowd.switch(1, on);
            self.shake();
        }
    }

    fn step(&mut self, dt: crate::Dt) {
        self.advance(SECOND * dt.at_most(0.1).s());
    }

    fn observables(&self) -> Vec<Observable> {
        let (share, k) = (share_law(self.gain, self.organic), k_law(self.gain));
        let p = share.value();
        let sd = self.spread();
        // K measured moves with the share by K / (p (1 − p)) of it.
        let k_sd = k * (sd.value() / (p * (1. - p)).max(1e-9));
        let (share_row, k_row) = if self.read() {
            (
                Row::new(SHARE, self.mean).against(share).spread(sd).row(),
                Row::new(K, self.k_measured()).against(k).spread(k_sd).row(),
            )
        } else {
            (
                Row::new(SHARE, self.share_now()).row(),
                Row::new(K, self.k_of(self.share_now())).row(),
            )
        };
        vec![
            share_row,
            k_row,
            Count::new(
                "molecules in the organic layer",
                self.crowd.e.count(1),
                "molecules",
            )
            .row(),
        ]
    }

    fn conditions(&self) -> Vec<Observable> {
        vec![
            Row::new("water layer", WATER).row(),
            Row::new("temperature", WARM).row(),
        ]
    }

    /// A separatory funnel on its stand, stoppered: the water below (blue), the organic layer
    /// above (gold) in their volumes, the solute's molecules where the crowd has them, the
    /// stopcock shut at its stem.
    fn draw(&self, stage: &mut Stage) {
        use super::bench::{Glyph, bench, stand};
        use crate::kit::{pen, spread};
        bench(stage, 0.04, 1.56, 0.92);
        stand(
            stage,
            0.24,
            0.92,
            0.12,
            [MID - Self::half(0.95) - 0.02, 0.26],
        );
        let y = |u: f32| STEM - u * TALL;
        let (w, o) = (WATER.value(), self.organic.value());
        let boundary = Self::up_to(w / (w + o), FILL);
        // The layers, slice by slice.
        let n = 60;
        for i in 0..n {
            let (u0, u1) = (FILL * i as f32 / n as f32, FILL * (i + 1) as f32 / n as f32);
            let h = Self::half((u0 + u1) * 0.5) - 0.005;
            let tint = if (u0 + u1) * 0.5 < boundary {
                ink::COOL
            } else {
                ink::GOLD
            };
            stage.rect(
                [MID - h, y(u1)],
                [MID + h, y(u0) + 0.001],
                0.,
                tint,
                0.22,
                0.,
            );
        }
        let hb = Self::half(boundary);
        stage.line(
            [MID - hb, y(boundary)],
            [MID + hb, y(boundary)],
            pen::FINE,
            ink::INK,
            0.5,
            0.2,
        );
        // The solute: each molecule in its layer, at a place of its own.
        let place = |k: usize, lo: f32, hi: f32| {
            let [a, b] = spread(k);
            let u = lo + (hi - lo) * (0.06 + 0.88 * b);
            let h = (Self::half(u) - 0.012).max(0.);
            [MID + (a * 2. - 1.) * h, y(u)]
        };
        let (water, organic) = (self.crowd.e.count(0), self.crowd.e.count(1));
        for i in 0..water as usize {
            Glyph::Ball(ink::GREEN).draw(stage, place(i * 2, 0.04, boundary), 0.006, 0.);
        }
        for i in 0..organic as usize {
            Glyph::Ball(ink::GREEN).draw(stage, place(i * 2 + 1, boundary, FILL), 0.006, 0.);
        }
        // The glass, its stem and stopcock, its stopper.
        for side in [-1f32, 1.] {
            let pts: Vec<[f32; 2]> = (0..=30)
                .map(|i| {
                    let u = i as f32 / 30.;
                    [MID + side * Self::half(u), y(u)]
                })
                .collect();
            stage.path(&pts, pen::LINE, ink::COOL, 0.5, 0.);
        }
        stage.line([MID, STEM], [MID, 0.86], pen::LINE, ink::COOL, 0.6, 0.);
        stage.rect(
            [MID - 0.03, 0.78],
            [MID + 0.03, 0.8],
            0.004,
            ink::WALL,
            1.,
            0.,
        );
        stage.rect(
            [MID - 0.018, y(1.) - 0.03],
            [MID + 0.018, y(1.)],
            0.004,
            ink::WALL,
            1.,
            0.,
        );
        stage.tag(
            [MID + Self::half(0.7) + 0.04, y((boundary + FILL) * 0.5)],
            format!("organic {} mL: {organic} molecules", crate::short(o)),
            ink::GOLD,
            Anchor::Start,
        );
        stage.tag(
            [MID + Self::half(0.3) + 0.04, y(boundary * 0.5)],
            format!("water {w} mL: {water} molecules", w = crate::short(w)),
            ink::COOL,
            Anchor::Start,
        );
        if self.read() {
            stage.tag(
                [1.54, 0.07],
                format!("K measured {}", crate::short(self.k_measured().value())),
                ink::INK,
                Anchor::End,
            );
        }
    }

    fn plot(&self) -> Plot {
        let (g0, g1) = (GAIN.min().value(), GAIN.max().value());
        let organic = self.organic;
        Plot {
            x: Axis::new("energy lower in the organic layer", g0, g1)
                .of::<crate::units::KilojoulePerMole>(),
            y: Axis::new(SHARE, 0., 1.05),
            series: vec![
                Series::law("the law", g0, g1, 60, move |g| {
                    share_law(KJ * g, organic).value()
                }),
                Series::measured("measured", Trace::Dots, self.tried.clone(), ink::GREEN),
            ],
        }
    }

    fn poke(&mut self) {
        self.shake();
    }

    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([MID, STEM - 0.5 * TALL])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("two-state", &self.crowd)]
    }
    // The gate's and a viewer's hand on the crowd: its hops taken away, not its sliders (the
    // funnel sets its rates and its count).
    crate::inside!(switch: crowd);
}

pub const LENS: Lens = Lens {
    scale: Some(-6),
    formula: Some("partition-coefficient"),
    params: PARAMS,
    switches: &[
        Switch::term("the layers pulling differently", &[SHARE, K]),
        Switch::part("the molecules crossing", "two-state", &[SHARE, K]),
    ],
    poke: Some("Fill and shake again"),
    ..super::spine::lens_of("extraction", "5C", |seed| Box::new(Extraction::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crossings_balance_where_the_concentrations_stand_in_k() {
        // At balance n_org b = n_aq a, so [S]org/[S]aq = (a / b)(V_aq / V_org): K = e^(ΔG/RT),
        // worked apart; no pull, K = 1.
        let mut e = Extraction::new(1);
        for (gain, organic) in [(4., 50.), (6., 20.), (0., 80.)] {
            e.set(&[gain, organic]);
            let (a, b) = e.rates();
            let k = a.value() / b.value() * WATER.value() / organic;
            let apart = (gain * 1e3 / (8.314_462_618 * 298.15)).exp();
            assert!((k / apart - 1.).abs() < 1e-9, "{k} {apart}");
        }
        assert!((k_law(Q::new(0.)).value() - 1.).abs() < 1e-12);
        e.switch(0, false);
        let (a, b) = e.rates();
        assert!((a.value() * WATER.value() - b.value() * 80.).abs() < 1e-9);
    }

    #[test]
    fn the_measured_share_agrees_with_the_law_within_its_spread() {
        // Over many funnels the share's miss in its own spreads has a root mean square near one.
        let (mut sum, n) = (0., 40);
        for seed in 0..n {
            let mut e = Extraction::new(900 + seed);
            e.advance(SECOND * 30.);
            let o = e.observables();
            let z = o
                .first()
                .and_then(|r| Some((r.value() - r.predicted()?) / r.sd()?))
                .unwrap_or(f64::INFINITY);
            sum += z * z;
        }
        let rms = (sum / n as f64).sqrt();
        assert!((0.65..1.5).contains(&rms), "{rms}");
    }

    #[test]
    fn the_funnel_shows_each_layers_molecules_and_volume() {
        let mut e = Extraction::new(4);
        e.advance(SECOND * 10.);
        let mut stage = Stage::default();
        e.draw(&mut stage);
        let has = |t: String| stage.tags.iter().any(|x| x.text == t);
        assert!(has(format!(
            "organic 50 mL: {} molecules",
            e.crowd.e.count(1)
        )));
        assert!(has(format!(
            "water 50 mL: {} molecules",
            e.crowd.e.count(0)
        )));
        // Equal volumes meet where half the fill's volume lies below.
        let b = Extraction::up_to(0.5, FILL);
        assert!(b > 0.4 * FILL && b < FILL, "{b}");
    }
}
