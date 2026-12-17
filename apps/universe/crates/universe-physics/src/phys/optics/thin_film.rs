use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::Superposition;
use crate::math::trigonometry::cos_difference;
use crate::phys::constants::LIGHT;
use crate::phys::optics::speed_in;
use crate::phys::waves::phase_apart;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};
use std::f64::consts::PI;

/// Light off a thin film: one wave comes back from the film's top and one from its
/// bottom, and they add as two turning vectors.
#[derive(Clone)]
pub struct ThinFilm {
    /// The two waves coming back: from the top, from the bottom.
    pub waves: Superposition,
    pub thick: Q<Nanometre>,
    pub wavelength: Q<Nanometre>,
    pub index: Q<Pure>,
    pub flip: bool,
}

/// The sliders, each in its unit.
const THICKNESS: Slider<Nanometre> =
    Slider::new(0, Range::new("film's thickness", 0., 800., 100.).sym("t"));
const WAVELENGTH: Slider<Nanometre> = Slider::new(
    1,
    Range::new("wavelength in air", 400., 700., 550.).sym("λ"),
);
const INDEX: Slider<Pure> = Slider::new(2, Range::new("film's index", 1.2, 1.6, 1.33).sym("n"));

/// The most that can come back: the unit what comes back is read in.
const MOST: Q<Pure> = Q::new(1.);

pub const FILM_PARAMS: &[Param] = &[THICKNESS.param, WAVELENGTH.param, INDEX.param];

/// A film of index `n` in air sends back most where 2 n t = (m + ½) λ and none where
/// 2 n t = m λ: the thinnest of each, λ/(4n) and λ/(2n).
pub fn thinnest(lambda: Q<Nanometre>, n: Q<Pure>, most: bool) -> Q<Nanometre> {
    lambda / (n.value() * if most { 4. } else { 2. })
}

impl ThinFilm {
    pub(crate) fn new() -> Self {
        let mut f = Self {
            waves: Superposition::new(),
            thick: THICKNESS.start(),
            wavelength: WAVELENGTH.start(),
            index: INDEX.start(),
            flip: true,
        };
        f.waves.a.frequency = 1.;
        f.waves.b.frequency = 1.;
        f.tune();
        f
    }
    /// How far the bottom's wave lags the top's: twice across the film, in the film's own
    /// shorter waves (light slowed in it to c/n, refraction's own law, its waves as much
    /// shorter), the turns that path makes (interference's own law).
    pub fn lag(&self) -> f64 {
        let slowed = (speed_in(self.index.value()) / LIGHT).to::<Pure>().value();
        let inside = self.wavelength.to::<Metre>().value() * slowed;
        phase_apart(2. * self.thick.to::<Metre>().value(), inside)
    }
    pub fn tune(&mut self) {
        // In air, the wave off the top comes back turned half round; the one off the bottom does not.
        self.waves.a.phase = if self.flip { PI } else { 0. };
        self.waves.b.phase = -self.lag();
    }
    /// What comes back, as a share of the most that can: the two waves' sum, squared.
    pub fn back(&self) -> f64 {
        self.waves.length().powi(2)
    }
    /// The law, for a film in air: sin² (2π n t / λ).
    pub fn law_at(&self, thick: f64) -> f64 {
        (2. * PI * self.index.value() * thick / self.wavelength.value())
            .sin()
            .powi(2)
    }
}

/// The soap film's scene: the ring's radius, and how many heights its colour is given at.
pub const FILM_RING: f64 = 0.9;
pub const FILM_COLOURS: usize = 96;

impl ThinFilm {
    /// The height in the ring where the film is `thick` nm thick (none at the top, 800 nm at
    /// the bottom).
    pub fn film_height(thick: f64) -> f64 {
        FILM_RING * (1. - 2. * thick / 800.)
    }
    /// The film in three dimensions: upright in a wire ring and thickening downward from
    /// nothing to 800 nm, at each height the colour the model's two waves send back in white
    /// light there; a gold line at the thickness set, where a beam of the model's light
    /// strikes it and comes back as bright as the two waves add up to.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "film",
            View {
                at: [0., 0.05, 0.],
                distance: 3.6,
                yaw: -0.55,
                pitch: 0.15,
            },
        );
        s.put(0, FILM_RING as f32);
        s.put(1, FILM_COLOURS as f32);
        let y = Self::film_height(self.thick.value());
        s.put(2, y as f32);
        let c = crate::phys::wavelength_color(self.wavelength.value());
        s.put(3, c[0]);
        s.put(4, c[1]);
        s.put(5, c[2]);
        s.put(6, self.back() as f32);
        for i in 0..FILM_COLOURS {
            let t = 800. * i as f64 / (FILM_COLOURS - 1) as f64;
            for (j, v) in self.white_at(t).iter().enumerate() {
                s.put(16 + 3 * i + j, *v);
            }
        }
        let r = FILM_RING as f32;
        s.label([r + 0.1, r, 0.], "0 nm", ink::DIM);
        s.label([r + 0.1, -r, 0.], "800 nm", ink::DIM);
        s.label(
            [-(r + 0.1), y as f32, 0.],
            format!("{} nm", crate::short(self.thick.value())),
            ink::GOLD,
        );
        s.label(
            [1.4, y as f32 + 0.15, 1.1],
            format!("{} back", crate::short(self.back())),
            c,
        );
        kit::note(
            &mut s.flat,
            format!(
                "a soap film in white light, thickening downward; a beam of {} nm light",
                crate::short(self.wavelength.value())
            ),
        );
        s.spots = vec![Some([0., y as f32, 0.])];
        s
    }
}

/// The wedge's ends on the stage.
const FILM_X0: f32 = 0.15;
const FILM_X1: f32 = 1.45;

impl ThinFilm {
    /// What comes back at thickness `thick` nm in light of `wavelength` nm, as a share of the
    /// most: the two waves as the model turns them (the top's half turn while it is there,
    /// the bottom's lag), added.
    pub fn back_at(&self, thick: f64, wavelength: f64) -> f64 {
        let lag = 4. * PI * self.index.value() * thick / wavelength;
        let top = if self.flip { PI } else { 0. };
        0.5 + 0.5 * (top + lag).cos()
    }
    /// The colour the film looks at thickness `thick` in white light: each colour from 400
    /// to 700 nm as much as comes back.
    pub fn white_at(&self, thick: f64) -> crate::Rgb {
        let mut c = [0f32; 3];
        let n = 13;
        for i in 0..n {
            let l = 400. + 300. * f64::from(i) / f64::from(n - 1);
            let b = self.back_at(thick, l) as f32;
            let w = crate::phys::wavelength_color(l);
            for (o, v) in c.iter_mut().zip(w) {
                *o += v * b / n as f32 * 1.6;
            }
        }
        c.map(|v| v.min(1.))
    }
}

impl Model for ThinFilm {
    fn set(&mut self, values: &[f64]) {
        self.thick = THICKNESS.read(values);
        self.wavelength = WAVELENGTH.read(values);
        self.index = INDEX.read(values);
        self.tune();
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 {
            self.flip = on;
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.waves.step(dt);
    }
    fn observables(&self) -> Vec<Observable> {
        let (lambda, n) = (self.wavelength, self.index);
        // The two waves' sum by the identity: ½ + ½·cos(half a turn + the lag), the cosine of
        // a sum as cos a·cos b + sin a·sin b (the identities' own law).
        let top = if self.flip { PI } else { 0. };
        let by_identity = 0.5 + 0.5 * cos_difference(top, -self.lag());
        vec![
            Row::new("comes back, of the most", MOST * self.back())
                .against(MOST * self.law_at(self.thick.value()))
                .row(),
            Row::new("comes back, by the identity", MOST * by_identity)
                .against(MOST * self.law_at(self.thick.value()))
                .row(),
            Row::new(
                "thinnest film that sends back most",
                thinnest(lambda, n, true),
            )
            .row(),
            Row::new("thinnest that sends back none", thinnest(lambda, n, false)).row(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        // Above, the film in cross-section, drawn as thick as it is: the ray in, the ray off
        // its top and the ray off its bottom, as bright as they come back together. Below,
        // a wedge of the same film thickening from 0 to 800 nm, seen in white light (each
        // colour as much as comes back at that thickness) and in this light alone, with the
        // film's thickness now marked on both.
        let (x0, x1) = (FILM_X0, FILM_X1);
        let top = 0.36f32;
        let deep = 0.02 + 0.16 * (self.thick.value() / 800.) as f32;
        let color = crate::phys::wavelength_color(self.wavelength.value());
        kit::wash(stage, [x0, top], [x1, top + deep], ink::COOL, 0.35);
        stage.line([x0, top], [x1, top], kit::pen::FINE, ink::COOL, 0.9, 0.3);
        stage.line(
            [x0, top + deep],
            [x1, top + deep],
            kit::pen::FINE,
            ink::COOL,
            0.9,
            0.3,
        );
        let hit = [0.45f32, top];
        stage.arrow([0.25, 0.08], hit, 0.003, color, 0.9, 0.4);
        let bright = self.back() as f32;
        let low = [hit[0] + 0.3 * deep / 0.4, top + deep];
        stage.line(hit, low, 0.002, color, 0.6, 0.1);
        let out = [low[0] + 0.3 * deep / 0.4, top];
        stage.line(low, out, 0.002, color, 0.6, 0.1);
        for from in [hit, out] {
            stage.arrow(
                from,
                [from[0] + 0.2, 0.08],
                0.003,
                color,
                0.3 + 0.7 * bright,
                bright,
            );
        }
        stage.disc([1.25, 0.18], 0.06, color, 0.1 + 0.9 * bright, 1.5 * bright);
        kit::readout(
            stage,
            [1.25, 0.28],
            format!("{} back", crate::short(self.back())),
            color,
        );
        // The wedge, in white light and in this light.
        let (w0, w1, m0, m1) = (0.64f32, 0.74f32, 0.8f32, 0.88f32);
        let n = 160;
        for i in 0..n {
            let t = 800. * (f64::from(i) + 0.5) / f64::from(n);
            let xa = x0 + (x1 - x0) * i as f32 / n as f32;
            let xb = x0 + (x1 - x0) * (i + 1) as f32 / n as f32 + 0.001;
            let white = self.white_at(t);
            stage.rect([xa, w0], [xb, w1], 0., white, 1., 0.);
            let b = self.back_at(t, self.wavelength.value()) as f32;
            stage.rect([xa, m0], [xb, m1], 0., color, 0.05 + 0.95 * b, 0.);
        }
        kit::outline(stage, [x0, w0], [x1, w1], kit::pen::HAIR, ink::DIM, 1.);
        kit::outline(stage, [x0, m0], [x1, m1], kit::pen::HAIR, ink::DIM, 1.);
        let xt = x0 + (x1 - x0) * (self.thick.value() / 800.) as f32;
        stage.line(
            [xt, w0 - 0.02],
            [xt, m1 + 0.02],
            kit::pen::LINE,
            ink::INK,
            0.9,
            0.3,
        );
        stage.tag([x1, w0 - 0.03], "in white light", ink::MUTED, Anchor::End);
        stage.tag(
            [x1, m0 - 0.015],
            format!("in {} nm light", crate::short(self.wavelength.value())),
            ink::MUTED,
            Anchor::End,
        );
        stage.tag(
            [xt, m1 + 0.045],
            format!("{} nm", crate::short(self.thick.value())),
            ink::INK,
            Anchor::Middle,
        );
    }
    fn plot(&self) -> Plot {
        let mut plot = Graph::<Nanometre, Pure>::new(
            Axis::new("film's thickness", 0., 800.),
            Axis::new("comes back, of the most", 0., 1.05),
        )
        .measured(
            "the two waves added",
            Trace::Dots,
            [(self.thick, MOST * self.back())],
            ink::GOLD,
        )
        .law(|t| MOST * self.law_at(t.value()))
        .done();
        plot.y = plot.y.word("share");
        plot
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.6, 0.52])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("superposition", &self.waves)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
    crate::inside!(waves);
}

pub const THIN_FILM: Lens = Lens {
    scale: Some(-7),
    params: FILM_PARAMS,
    switches: &[Switch::term(
        "the half turn at the top",
        &["comes back, of the most"],
    )],
    inside: &[crate::Inside::new(
        "superposition",
        0,
        &["comes back, of the most"],
    )],
    ..crate::phys::spine::lens_of("thin-film", "4D", |_| Box::new(ThinFilm::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_film_a_quarter_wave_thick_sends_back_most_and_a_half_wave_none() {
        let mut f = ThinFilm::new();
        let quarter = 550. / (4. * 1.33);
        f.set(&[quarter, 550., 1.33]);
        assert!((f.back() - 1.).abs() < 1e-9 && (f.law_at(quarter) - 1.).abs() < 1e-9);
        f.set(&[2. * quarter, 550., 1.33]);
        assert!(f.back() < 1e-9);
        for t in [40., 130., 370., 640.] {
            f.set(&[t, 550., 1.33]);
            assert!((f.back() - f.law_at(t)).abs() < 1e-9, "{t}");
        }
        // Without the half turn at the top, the thinnest film is bright instead of dark.
        f.switch(0, false);
        f.set(&[1., 550., 1.33]);
        assert!(f.back() > 0.99 && f.law_at(1.) < 0.01);
    }

    #[test]
    fn the_soap_film_holds_the_models_colours_line_and_beam() {
        let mut f = ThinFilm::new();
        f.step(crate::dt!(0.5));
        let s = f.solid_state();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        assert!((d(2) - ThinFilm::film_height(f.thick.value())).abs() < 1e-6);
        assert!((d(6) - f.back()).abs() < 1e-6);
        for i in 0..FILM_COLOURS {
            let t = 800. * i as f64 / (FILM_COLOURS - 1) as f64;
            let w = f.white_at(t);
            assert!((0..3).all(|j| (d(16 + 3 * i + j) - f64::from(w[j])).abs() < 1e-6));
        }
        // The top of the film, thinner than any wave, is dark: the half turn at the top.
        assert!((0..3).all(|j| d(16 + j) < 0.02));
    }
    #[test]
    fn the_wedge_shows_what_the_two_waves_send_back_at_each_thickness() {
        let mut f = ThinFilm::new();
        for flip in [true, false] {
            f.switch(0, flip);
            for t in [0., 90., 210., 555., 800.] {
                f.set(&[t, 480., 1.4]);
                f.step(crate::dt!(0.37));
                assert!((f.back_at(t, 480.) - f.back()).abs() < 1e-9, "{t} {flip}");
            }
        }
        // A film far thinner than any wave looks dark in white light with the half turn.
        f.switch(0, true);
        assert!(f.white_at(1.).iter().all(|c| *c < 0.02));
    }
}
