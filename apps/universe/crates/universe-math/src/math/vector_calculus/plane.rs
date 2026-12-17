//! The square of the plane the branch's lenses draw their fields on: x and y from −span to
//! span, drawn as a square on the stage.

use crate::algebra::Run;
use crate::{Axis, Plot, Rgb, Series, Stage, Trace, ink, kit};

#[derive(Clone, Copy)]
pub(crate) struct Plane {
    /// The square's top-left corner on the stage, and its side.
    pub corner: [f32; 2],
    pub side: f32,
    /// The coordinates reach this far from 0 either way.
    pub span: f64,
}

impl Plane {
    /// The square in the stage's middle, coordinates reaching `span` either way.
    pub const fn middle(span: f64) -> Self {
        Self {
            corner: [0.3, 0.12],
            side: 0.76,
            span,
        }
    }
    /// The point (x, y) on the stage.
    pub fn at(&self, x: f64, y: f64) -> [f32; 2] {
        let fx = ((x + self.span) / (2. * self.span)) as f32;
        let fy = ((y + self.span) / (2. * self.span)) as f32;
        [
            self.corner[0] + self.side * fx,
            self.corner[1] + self.side * (1. - fy),
        ]
    }
    /// A length of the plane, on the stage.
    pub fn len(&self, d: f64) -> f32 {
        self.side * (d / (2. * self.span)) as f32
    }
    /// The square's edge.
    pub fn frame(&self, stage: &mut Stage) {
        let (a, b) = (
            self.at(-self.span, self.span),
            self.at(self.span, -self.span),
        );
        kit::outline(stage, a, b, kit::pen::FINE, ink::WALL, 0.9);
    }
    /// `f` as cells `n` by `n`, dim at 0, cool below and hot above, `top` the size that is
    /// fullest (by the square root of the share, so small values still show).
    pub fn heat(&self, stage: &mut Stage, n: usize, top: f64, f: impl Fn(f64, f64) -> f64) {
        let cell = 2. * self.span / n as f64;
        for i in 0..n {
            for j in 0..n {
                let (x, y) = (
                    -self.span + (i as f64 + 0.5) * cell,
                    -self.span + (j as f64 + 0.5) * cell,
                );
                let v = (f(x, y) / top.max(1e-12)).clamp(-1., 1.) as f32;
                let a = self.at(x - cell / 2., y + cell / 2.);
                let b = self.at(x + cell / 2., y - cell / 2.);
                let far = if v >= 0. { ink::HOT } else { ink::COOL };
                stage.rect(a, b, 0., ink::mix(ink::DIM, far, v.abs().sqrt()), 0.85, 0.);
            }
        }
    }
    /// Arrows of the field `(p, q)` on an `n` by `n` grid, each as long as the field is strong
    /// (`unit` of the field to a cell), in `c`.
    pub fn arrows(
        &self,
        stage: &mut Stage,
        n: usize,
        unit: f64,
        c: Rgb,
        field: impl Fn(f64, f64) -> (f64, f64),
    ) {
        let cell = 2. * self.span / n as f64;
        for i in 0..n {
            for j in 0..n {
                let (x, y) = (
                    -self.span + (i as f64 + 0.5) * cell,
                    -self.span + (j as f64 + 0.5) * cell,
                );
                let (p, q) = field(x, y);
                if !(p.is_finite() && q.is_finite()) {
                    continue;
                }
                let k = 0.45 * cell / unit.max(1e-12);
                let (dx, dy) = ((p * k).clamp(-cell, cell), (q * k).clamp(-cell, cell));
                stage.arrow(
                    self.at(x - dx / 2., y - dy / 2.),
                    self.at(x + dx / 2., y + dy / 2.),
                    kit::pen::FINE,
                    c,
                    0.85,
                    0.2,
                );
            }
        }
    }
}

/// The value of node `name` at the point (x, y).
pub(crate) fn field(run: &Run, name: &str, x: f64, y: f64) -> f64 {
    run.form
        .named(name)
        .map_or(0., |i| run.value_at(i, [x, y, 0.]))
}

/// The square the theorems of a region's edge draw on.
pub(crate) const SQUARE: Plane = Plane::middle(3.);
/// The middle of the square the theorems of the square go round: off the origin, so no part
/// of the field along a side adds up to nothing by its oddness alone.
pub(crate) const MIDDLE: [f64; 2] = [0.5, 0.3];

/// How a theorem of the square takes the field at its edge: out through it (Gauss's) or along
/// it, the right way round (Stokes').
#[derive(Clone, Copy)]
pub(crate) enum Edge {
    Out,
    Round,
}

/// The square of half side `l` (slider 3) on the field F = (P, Q): `inside` (the node added up
/// over it) as heat, `top` its fullest, F as arrows, the edge, and F at points along each side
/// as `edge` takes it, hot where it goes the theorem's way.
pub(crate) fn square_theorem(run: &Run, stage: &mut Stage, inside: &str, top: f64, edge: Edge) {
    let l = run.get_param(3);
    let [mx, my] = MIDDLE;
    SQUARE.heat(stage, 30, top.max(0.05), |x, y| {
        if (x - mx).abs() <= l && (y - my).abs() <= l {
            field(run, inside, x, y)
        } else {
            0.
        }
    });
    SQUARE.frame(stage);
    SQUARE.arrows(stage, 12, 1.5, ink::MUTED, |x, y| {
        (field(run, "P", x, y), field(run, "Q", x, y))
    });
    let (a, b) = (SQUARE.at(mx - l, my + l), SQUARE.at(mx + l, my - l));
    kit::outline(stage, a, b, kit::pen::LINE, ink::GOLD, 0.95);
    for k in 0..8 {
        let t = -l + 2. * l * (f64::from(k) + 0.5) / 8.;
        for (x, y, n) in [
            (mx + l, my + t, [1., 0.]),
            (mx - l, my + t, [-1., 0.]),
            (mx + t, my + l, [0., 1.]),
            (mx + t, my - l, [0., -1.]),
        ] {
            let [dx, dy] = match edge {
                Edge::Out => n,
                Edge::Round => [-n[1], n[0]],
            };
            let along = field(run, "P", x, y) * dx + field(run, "Q", x, y) * dy;
            let len = 0.3 * along;
            let c = if along >= 0. { ink::HOT } else { ink::COOL };
            let (from, to) = (SQUARE.at(x, y), SQUARE.at(x + dx * len, y + dy * len));
            stage.arrow(from, to, kit::pen::FINE, c, 0.95, 0.3);
        }
    }
}

/// The integral `name` round the square's edge now, against the theorem's law `law` (named
/// `law_name`) over the half side.
pub(crate) fn square_theorem_plot(
    run: &Run,
    name: &'static str,
    law_name: &'static str,
    law: impl Fn(f64) -> f64,
) -> Plot {
    Plot {
        x: Axis::new("half the square's side", 0., 2.3),
        y: Axis::around(name, (0..=20).map(|i| law(2.3 * f64::from(i) / 20.))),
        series: vec![
            Series::measured(
                "the edge",
                Trace::Dots,
                vec![[run.get_param(3), run.get(name)]],
                ink::GOLD,
            ),
            Series::law(law_name, 0., 2.3, 80, law),
        ],
    }
}

/// The field the divergence and curl lenses share, F = (P, Q) with
/// P = s·sin(a·x) − c·sin(a·y) and Q = s·sin(a·y) + c·sin(a·x): its spreading part s and its
/// turning part c, at the place (`x`, `y`) (nodes of the form); each sine by the sine's own law,
/// gathered in `sines` for the caller to make one part.
pub(crate) fn spread_and_turn<'b>(
    b: &'b crate::algebra::Build<crate::units::Pure>,
    [a, s, c]: [crate::algebra::N<'b, crate::units::One>; 3],
    x: crate::algebra::N<'b, crate::units::One>,
    y: crate::algebra::N<'b, crate::units::One>,
    sines: &mut Vec<crate::algebra::N<'b, crate::units::One>>,
) -> (
    crate::algebra::N<'b, crate::units::One>,
    crate::algebra::N<'b, crate::units::One>,
) {
    let sx = crate::math::trigonometry::sine(b, a * x);
    let sy = crate::math::trigonometry::sine(b, a * y);
    sines.push(sx);
    sines.push(sy);
    (s * sx - c * sy, s * sy + c * sx)
}

/// The shared field by hand, apart from any form: (P, Q) = (s·sin ax − c·sin ay, s·sin ay +
/// c·sin ax) at (`x`, `y`).
pub(crate) fn field_law(a: f64, s: f64, c: f64, x: f64, y: f64) -> (f64, f64) {
    let (sx, sy) = ((a * x).sin(), (a * y).sin());
    (s * sx - c * sy, s * sy + c * sx)
}

/// The shared field's slopes by hand at (`x`, `y`): [[∂P/∂x, ∂P/∂y], [∂Q/∂x, ∂Q/∂y]] =
/// [[a·s·cos ax, −a·c·cos ay], [a·c·cos ax, a·s·cos ay]].
pub(crate) fn slopes_law(a: f64, s: f64, c: f64, x: f64, y: f64) -> [[f64; 2]; 2] {
    let (cx, cy) = (a * (a * x).cos(), a * (a * y).cos());
    [[s * cx, -c * cy], [c * cx, s * cy]]
}

/// The flow at the square's corner, `l` up and across from its middle, from the form's P and Q (the field of the plane at
/// coordinates 0 and 1), each against the field by hand.
pub(crate) fn corner_rows(run: &Run, [a, s, c]: [f64; 3], l: f64) -> [crate::Observable; 2] {
    let [mx, my] = MIDDLE;
    let (x, y) = (mx + l, my + l);
    let (p, q) = field_law(a, s, c, x, y);
    [
        crate::Row::new(
            "P at the square's corner",
            crate::math::pure(field(run, "P", x, y)),
        )
        .against(crate::math::pure(p))
        .row(),
        crate::Row::new(
            "Q at the square's corner",
            crate::math::pure(field(run, "Q", x, y)),
        )
        .against(crate::math::pure(q))
        .row(),
    ]
}

/// The square's sides in the order round it, bottom, right, top, left: each the flow along it
/// the right way round and the flow out through it, by name.
pub(crate) const SIDES: [(&str, &str); 4] = [
    ("along the bottom", "out the bottom"),
    ("up the right", "out the right"),
    ("back along the top", "out the top"),
    ("down the left", "out the left"),
];

/// Each side of the square of half side `l` about [`MIDDLE`], from the form, against the
/// shared field's integral along it by hand: (∫P, ∫Q) along a side, its way round and its
/// outward normal taken of them. Along y = Y, ∫P dx = s·Iₓ − c·sin aY·2L and ∫Q dx =
/// s·sin aY·2L + c·Iₓ with Iₓ = (cos a(x₀ − L) − cos a(x₀ + L))/a; the upright sides alike.
pub(crate) fn side_rows(run: &Run, [a, s, c]: [f64; 3], l: f64) -> Vec<crate::Observable> {
    let [mx, my] = MIDDLE;
    let across = ((a * (mx - l)).cos() - (a * (mx + l)).cos()) / a;
    let up = ((a * (my - l)).cos() - (a * (my + l)).cos()) / a;
    let flat = |y: f64| {
        [
            s * across - c * (a * y).sin() * 2. * l,
            s * (a * y).sin() * 2. * l + c * across,
        ]
    };
    let upright = |x: f64| {
        [
            s * (a * x).sin() * 2. * l - c * up,
            s * up + c * (a * x).sin() * 2. * l,
        ]
    };
    let sides = [
        (flat(my - l), [1., 0.], [0., -1.]),
        (upright(mx + l), [0., 1.], [1., 0.]),
        (flat(my + l), [-1., 0.], [0., 1.]),
        (upright(mx - l), [0., -1.], [-1., 0.]),
    ];
    let mut out = Vec::new();
    for ((along, outward), ([ip, iq], way, normal)) in SIDES.into_iter().zip(sides) {
        for (name, d) in [(along, way), (outward, normal)] {
            out.push(
                crate::Row::new(name, crate::math::pure(run.get(name)))
                    .against(crate::math::pure(ip * d[0] + iq * d[1]))
                    .row(),
            );
        }
    }
    out
}

/// Nodes of a form made one part: each joined to the first and its card left to it.
pub(crate) fn joined_as_one<'b, T: crate::units::Unit, D>(
    b: &'b crate::algebra::Build<T>,
    nodes: &[crate::algebra::N<'b, D>],
) {
    if let Some((first, rest)) = nodes.split_first() {
        for n in rest {
            b.join(*n, *first);
            b.hush(*n);
        }
    }
}

/// Nodes of a form made one part, lens `key`'s: the first marked `what` (0 when taken away),
/// the rest [`joined_as_one`] with it. The mark is placed where this is called (a part is
/// refused when marked anywhere its own lens does not offer it).
#[track_caller]
pub(crate) fn marked_as_one<'b, T: crate::units::Unit, D>(
    b: &'b crate::algebra::Build<T>,
    nodes: &[crate::algebra::N<'b, D>],
    what: &'static str,
    key: &'static str,
) {
    if let Some(first) = nodes.first() {
        b.mark(*first, what, 0., Some(key));
    }
    joined_as_one(b, nodes);
}

/// The shared field's divergence and curl by hand: s·a(cos ax + cos ay) and c·a(cos ax + cos ay).
pub(crate) fn spread_and_turn_law(a: f64, s: f64, c: f64, x: f64, y: f64) -> (f64, f64) {
    let k = a * ((a * x).cos() + (a * y).cos());
    (s * k, c * k)
}

/// Each part of the lens `lens` (its form `spec` at `params`) moves some row off its law: taken
/// away, or (a part its form cannot do without, differentiated or integrated through) with its
/// law giving a wrong answer.
#[cfg(test)]
pub(crate) fn every_part_moves_a_row(
    lens: &'static crate::Lens,
    spec: &'static crate::algebra::Spec,
    params: &'static [crate::Param],
) {
    use crate::Model;
    let off = |i: Option<usize>| {
        let mut m = crate::algebra::Algebra::new(spec, params);
        if let Some(i) = i {
            m.switch(i, false);
        }
        for _ in 0..20 {
            m.step(crate::dt!(0.05));
        }
        m.observables()
            .iter()
            .any(|o| o.off().is_some_and(|d| d > 0.05))
    };
    let switches = crate::algebra::derived(lens).switches;
    assert!(!switches.is_empty());
    for (i, s) in switches.iter().enumerate() {
        let moved = off(Some(i))
            || match s.removes {
                crate::Removes::Part(key) => crate::law::wrong(key, || off(None)),
                crate::Removes::Term => false,
            };
        assert!(moved, "{}: switch {i}", lens.key);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_part_marked_as_one_is_marked_on_the_line_that_asks() {
        let b = crate::algebra::Build::<crate::units::Pure>::new();
        let xs = [b.number(1.), b.number(2.), b.number(3.)];
        let line = line!() + 1;
        super::marked_as_one(&b, &xs, "all three", "vector");
        let form = b.finish();
        let firsts: Vec<_> = form
            .nodes
            .iter()
            .filter_map(|n| n.part)
            .filter(|p| p.with.is_none())
            .collect();
        assert_eq!(firsts.len(), 1);
        let at = firsts.first().map(|p| (p.at.file(), p.at.line()));
        assert_eq!(at, Some((file!(), line)));
        let joined = form.nodes.iter().filter_map(|n| n.part?.with).count();
        assert_eq!(joined, 2);
    }
}
