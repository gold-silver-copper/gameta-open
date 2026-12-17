use crate::Switch;
use crate::kit::{self, Graph};
use crate::math::trigonometry::arcsine;
use crate::phys::Fermat;
use crate::units::*;
use crate::{
    Anchor, Axis, Lens, Model, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};

/// Light inside a glass fibre: at the wall, a ray steeper than the steepest that can still
/// get out is turned back whole.
#[derive(Clone)]
pub struct Fibre {
    /// The wall, seen by the refraction lens: light from the core to a place far along the
    /// cladding. The ray it finds is the steepest that still gets out.
    pub wall: Fermat,
    pub core: Q<Pure>,
    pub cladding: Q<Pure>,
    /// The ray's angle from the wall's normal.
    pub angle: Q<Degree>,
    pub lower: bool,
    /// The wall's search for the least-time path (off: the ray it started from stays).
    pub searching: bool,
    pub clock: Q<Second>,
}

/// The sliders, each in its unit.
const CORE: Slider<Pure> = Slider::new(0, Range::new("core's index", 1.3, 1.7, 1.5).sym("n_1"));
const CLADDING: Slider<Pure> =
    Slider::new(1, Range::new("cladding's index", 1., 1.5, 1.4).sym("n_2"));
const RAY: Slider<Degree> = Slider::new(
    2,
    Range::new("ray's angle from the wall's normal", 20., 89., 75.),
);

pub const FIBRE_PARAMS: &[Param] = &[CORE.param, CLADDING.param, RAY.param];

/// The whole of the light, and a degree: the units a share kept and an angle out are read in.
const WHOLE: Q<Pure> = Q::new(1.);
const DEGREE: Q<Degree> = Q::new(1.);

/// The critical angle from the normal past which light in a medium of index `n1` is turned
/// back whole at one of index `n2`: sin θc = n₂/n₁ (none when n₂ ≥ n₁).
pub fn critical_angle(n1: Q<Pure>, n2: Q<Pure>) -> Option<Q<Degree>> {
    (n2 < n1).then(|| Q::<Radian>::from_si((n2 / n1).to::<Pure>().value().asin()).to())
}

impl Fibre {
    pub(crate) fn new() -> Self {
        let mut f = Self {
            wall: Fermat::new(),
            core: CORE.start(),
            cladding: CLADDING.start(),
            angle: RAY.start(),
            lower: true,
            searching: true,
            clock: Q::new(0.),
        };
        f.tune();
        f
    }
    pub fn outside(&self) -> Q<Pure> {
        if self.lower { self.cladding } else { self.core }
    }
    pub fn tune(&mut self) {
        self.wall.n1 = self.core;
        self.wall.n2 = self.outside();
        // A place so far along the wall that the ray out runs along it.
        self.wall.target = Q::new(60.);
        self.wall.s.restart(vec![-0.3]);
        for _ in 0..if self.searching { 400 } else { 0 } {
            self.wall.advance(crate::dt!(0.1));
        }
    }
    /// The law: the critical angle, asin(n₂/n₁), degrees (none unless the core is denser).
    pub fn law(&self) -> Option<Q<Degree>> {
        critical_angle(self.core, self.cladding)
    }
    /// The steepest ray that still gets out, from the normal: found by the wall, its angle
    /// back from its sine.
    pub fn steepest(&self) -> Q<Degree> {
        Q::<Radian>::from_si(arcsine(self.wall.sines().0.clamp(-1., 1.))).to()
    }
    /// This ray's [`bounce_at`] the wall.
    pub fn bounce(&self) -> (f64, Option<f64>) {
        bounce_at(self.core, self.outside(), self.angle)
    }
}

/// The share of the light of a ray at `angle` from the normal in a medium of index `n1`
/// turned back at one of index `n2` (light swinging along the wall), and the angle of what
/// gets out, degrees.
pub fn bounce_at(n1: Q<Pure>, n2: Q<Pure>, angle: Q<Degree>) -> (f64, Option<f64>) {
    let (n1, n2) = (n1.value(), n2.value());
    let a = angle.to::<Radian>().value();
    let s2 = n1 * a.sin() / n2;
    if s2 >= 1. {
        return (1., None);
    }
    let (c1, c2) = (a.cos(), (1. - s2 * s2).sqrt());
    let r = ((n1 * c1 - n2 * c2) / (n1 * c1 + n2 * c2)).powi(2);
    (r, Some(s2.asin().to_degrees()))
}

impl Model for Fibre {
    fn set(&mut self, values: &[f64]) {
        let v = (CORE.read(values), CLADDING.read(values), RAY.read(values));
        let retune = (v.0, v.1) != (self.core, self.cladding);
        (self.core, self.cladding, self.angle) = v;
        if retune {
            self.tune();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.lower {
            self.lower = on;
            self.tune();
        }
        if index == 1 && on != self.searching {
            self.searching = on;
            self.tune();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        self.clock = self.clock + Q::<Second>::from_si(dt.s());
        if self.searching {
            self.wall.advance(dt);
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let (kept, out) = self.bounce();
        let steepest = Row::new("steepest ray that gets out", self.steepest());
        let mut all = vec![
            match self.law() {
                Some(c) => steepest.against(c).row(),
                None => steepest.row(),
            },
            Row::new("this ray", self.angle).row(),
            Row::new("turned back at each meeting", WHOLE * kept).row(),
            Row::new("left after ten meetings", WHOLE * kept.powi(10)).row(),
        ];
        if let Some(a) = out {
            all.push(Row::new("what gets out leaves at", DEGREE * a).row());
        }
        all
    }
    fn draw(&self, stage: &mut Stage) {
        let (top, bottom) = (0.36f32, 0.64f32);
        stage.rect([0.05, top - 0.12], [1.55, top], 0., ink::COOL, 0.1, 0.);
        stage.rect(
            [0.05, bottom],
            [1.55, bottom + 0.12],
            0.,
            ink::COOL,
            0.1,
            0.,
        );
        stage.rect([0.05, top], [1.55, bottom], 0., ink::COOL, 0.28, 0.);
        for y in [top, bottom] {
            stage.line([0.05, y], [1.55, y], 0.002, ink::COOL, 0.8, 0.2);
        }
        // The ray zigzags along; at each meeting what the model says is turned back goes on.
        let a = self.angle.to::<Radian>().value() as f32;
        let (kept, out) = self.bounce();
        let mut x = 0.05f32;
        let mut up = true;
        let mut light = 1f32;
        let mut y = 0.5f32;
        let mut n = 0;
        while x < 1.55 && n < 400 && light > 0.01 {
            let wall = if up { top } else { bottom };
            let reach = (wall - y).abs() * a.tan();
            let end = [(x + reach).min(1.55), wall];
            let cut = if x + reach > 1.55 {
                let f = (1.55 - x) / reach.max(1e-6);
                [1.55, y + (wall - y) * f]
            } else {
                end
            };
            stage.line([x, y], cut, 0.003, ink::GOLD, light, 0.6 * light);
            if x + reach > 1.55 {
                break;
            }
            if let Some(o) = out {
                let o = (o as f32).to_radians();
                let dir = if up { -1. } else { 1. };
                let leak = [end[0] + 0.1 * o.sin(), wall + dir * 0.1 * o.cos()];
                stage.line(end, leak, 0.002, ink::GOLD, light * (1. - kept as f32), 0.2);
            }
            light *= kept as f32;
            (x, y, up) = (end[0], wall, !up);
            n += 1;
        }
        // The lamp the ray comes from, and at the far end a detector lit by what is left.
        kit::ball(stage, [0.05, 0.5], 0.02, ink::GOLD, 1.2);
        kit::block(stage, [1.53, 0.44], [1.58, 0.56], ink::DIM, 0.);
        stage.disc(
            [1.535, 0.5],
            0.03,
            ink::GOLD,
            light.clamp(0., 1.),
            1.5 * light.clamp(0., 1.),
        );
        stage.tag(
            [1.5, 0.62],
            format!("{}% arrives", crate::short(100. * light.clamp(0., 1.))),
            ink::GOLD,
            Anchor::End,
        );
        kit::outline(
            stage,
            [0.05, top - 0.12],
            [1.55, bottom + 0.12],
            kit::pen::FINE,
            kit::light(ink::COOL, 0.3),
            0.7,
        );
        stage.tag([0.08, top - 0.06], "cladding", ink::MUTED, Anchor::Start);
        stage.tag([0.08, 0.5], "core", ink::MUTED, Anchor::Start);
        stage.tag(
            [0.08, 0.1],
            match out {
                None => "turned back whole at every meeting",
                Some(_) => "some gets out at every meeting",
            },
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        // The share turned back against the ray's angle, with the law's angle ruled.
        let (kept, _) = self.bounce();
        let mut plot = Graph::<Degree, Pure>::new(
            Axis::new("ray's angle from the wall's normal", 20., 90.),
            Axis::new("share turned back", 0., 1.05),
        )
        .measured(
            "this ray",
            Trace::Dots,
            [(self.angle, WHOLE * kept)],
            ink::GOLD,
        )
        .law_named("share turned back", |deg| {
            WHOLE * bounce_at(self.core, self.outside(), deg.min(Q::new(89.))).0
        })
        .done();
        if let Some(c) = self.law() {
            plot.series.push(Series::theory(
                "the law's angle",
                Trace::Rule,
                vec![[c.value(), 0.]],
            ));
        }
        plot
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.8, 0.36])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("refraction", &self.wall)]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_state())
    }
    crate::inside!(wall);
}

/// The fibre's scene: its half length and the core's and cladding's radii.
pub const FIBRE_HALF: f64 = 2.;
pub const FIBRE_CORE: f64 = 0.25;
pub const FIBRE_CLAD: f64 = 0.4;

impl Fibre {
    /// The ray's pieces along the fibre, in the scene: from the lamp, each to the next
    /// meeting with the wall, as bright as the light the model keeps at every meeting
    /// before; at each meeting what leaks out, as much and along where the model sends it.
    /// Each piece: [from x, from y, to x, to y, brightness, leak, leak's x, leak's y].
    pub fn pieces(&self) -> Vec<[f64; 8]> {
        let (kept, out) = self.bounce();
        let tan = self.angle.to::<Radian>().value().tan();
        let (end, r) = (FIBRE_HALF, FIBRE_CORE);
        let (mut x, mut y, mut up, mut light) = (-end, 0., true, 1.);
        let mut v = Vec::new();
        while x < end && v.len() < 48 && light > 0.01 {
            let wall = if up { r } else { -r };
            let reach = (wall - y).abs() * tan;
            if x + reach > end {
                let f = (end - x) / reach.max(1e-9);
                v.push([x, y, end, y + (wall - y) * f, light, 0., 0., 0.]);
                break;
            }
            let (leak, lx, ly) = match out {
                Some(o) => {
                    let o = o.to_radians();
                    (light * (1. - kept), o.sin(), o.cos() * wall.signum())
                }
                None => (0., 0., 0.),
            };
            v.push([x, y, x + reach, wall, light, leak, lx, ly]);
            light *= kept;
            (x, y, up) = (x + reach, wall, !up);
        }
        v
    }
    /// The share of the light that reaches the far end.
    pub fn arrives(&self) -> f64 {
        let pieces = self.pieces();
        match pieces.last() {
            Some(p) if (p[2] - FIBRE_HALF).abs() < 1e-9 => p[4],
            _ => 0.,
        }
    }
    /// The fibre in three dimensions: a glass core in its cladding between a lamp and a
    /// detector; the ray zigzagging along the core, as bright as the light the model keeps
    /// at every meeting with the wall, what leaks out at each meeting, the detector lit by
    /// what arrives.
    pub fn solid_state(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "fibre",
            View {
                at: [0., 0., 0.],
                distance: 4.6,
                yaw: 0.3,
                pitch: 0.3,
            },
        );
        s.put(0, FIBRE_HALF as f32);
        s.put(1, FIBRE_CORE as f32);
        s.put(2, FIBRE_CLAD as f32);
        let arrives = self.arrives();
        s.put(3, arrives as f32);
        let pieces = self.pieces();
        s.put(4, pieces.len() as f32);
        for (i, p) in pieces.iter().enumerate() {
            for (j, v) in p.iter().enumerate() {
                s.put(16 + 8 * i + j, *v as f32);
            }
        }
        let h = FIBRE_HALF as f32;
        s.label(
            [h + 0.1, 0.45, 0.],
            format!("{}% arrives", crate::short(100. * arrives)),
            ink::GOLD,
        );
        s.label(
            [-h * 0.5, (FIBRE_CLAD + 0.12) as f32, 0.],
            format!(
                "core {}, cladding {}",
                crate::short(self.core.value()),
                crate::short(self.cladding.value())
            ),
            ink::COOL,
        );
        kit::note(
            &mut s.flat,
            format!(
                "a ray {}° from the wall's normal",
                crate::short(self.angle.value())
            ),
        );
        s.spots = vec![Some([-h * 0.5, FIBRE_CORE as f32, 0.])];
        s
    }
}

pub const FIBRE: Lens = Lens {
    scale: Some(-5),
    formula: Some("critical-angle"),
    params: FIBRE_PARAMS,
    switches: &[
        Switch::term(
            "the cladding's lower index",
            &["steepest ray that gets out"],
        ),
        Switch::part(
            "the least-time path",
            "refraction",
            &["steepest ray that gets out"],
        ),
    ],
    ..crate::phys::spine::lens_of("fibre", "4D", |_| Box::new(Fibre::new()))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_fibre_scene_holds_the_rays_pieces_and_what_arrives() {
        let f = Fibre::new();
        let s = f.solid_state();
        let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(f32::NAN));
        let (kept, _) = f.bounce();
        let pieces = f.pieces();
        assert_eq!(d(4) as usize, pieces.len());
        // Each piece is as bright as the light kept at every meeting before it.
        for (i, p) in pieces.iter().enumerate() {
            assert!((d(20 + 8 * i) - kept.powi(i as i32)).abs() < 1e-5, "{i}");
            assert!((p[4] - kept.powi(i as i32)).abs() < 1e-9);
        }
        assert!((d(3) - f.arrives()).abs() < 1e-6);
    }
    #[test]
    fn the_steepest_ray_out_of_a_fibre_is_at_the_critical_angle() {
        let mut f = Fibre::new();
        let law = f.law().map_or(f64::NAN, Q::value);
        assert!((law - (1.4f64 / 1.5).asin().to_degrees()).abs() < 1e-9);
        let steepest = f.steepest().value();
        assert!((steepest / law - 1.).abs() < 0.01, "{steepest} {law}");
        // Steeper than that, all of it is turned back; shallower, some gets out by Snell.
        f.set(&[1.5, 1.4, 80.]);
        assert_eq!(f.bounce(), (1., None));
        f.set(&[1.5, 1.4, 40.]);
        let (kept, out) = f.bounce();
        let a = out.unwrap_or(f64::NAN).to_radians();
        assert!(kept < 0.01 && (1.4 * a.sin() - 1.5 * 40f64.to_radians().sin()).abs() < 1e-9);
        // With no lower index outside nothing is kept.
        f.switch(0, false);
        assert!(f.steepest().value() > law + 5. && f.bounce().0 < 1e-12);
    }
}
