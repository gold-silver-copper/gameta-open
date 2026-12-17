use crate::algebra::{self, Algebra, Build, Form, Letter, Run, Spec};
use crate::kit::{self, LawPlot};
use crate::math::calculus::grow;
use crate::math::differential::separated;
use crate::math::pure;
use crate::units::Pure;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink};

const GROWTH_RATE: Slider<Pure> = Slider::new(0, Range::new("growth rate", 0.2, 2., 0.8).sym("r"));
const ROOM_FOR: Slider<Pure> = Slider::new(1, Range::new("room for", 50., 1000., 500.).sym("K"));
const AT_THE_START: Slider<Pure> =
    Slider::new(2, Range::new("at the start", 1., 50., 5.).sym("N₀"));

const LOG_PARAMS: &[Param] = &[GROWTH_RATE.param, ROOM_FOR.param, AT_THE_START.param];

const N: Letter<Pure> = Letter::new("N");
const DN_OVER_DT: Letter<Pure> = Letter::new("dN/dt");
const N_OVER_K: Letter<Pure> = Letter::new("N/K");
const ROOM_LEFT: Letter<Pure> = Letter::new("room left");

/// Growth slowed by crowding as a form: N = ∫ r·N·(1 − N/K) dt from N₀; the crowding
/// factor (1 − N/K) is a part: taken away, the growth is exponential; the growth r·N is a
/// part too, the growth lens.
pub fn logistic_form() -> Form {
    let typed = Build::<Pure>::new();
    let r = typed.slider(GROWTH_RATE, Letter::new("r")).id;
    let k = typed.slider(ROOM_FOR, Letter::new("K")).id;
    let n0 = typed.slider(AT_THE_START, Letter::new("N₀")).id;
    let mut f = typed.finish();
    let n = f.integral(Some(n0));
    f.name(n, "N");
    let one = f.c(1.);
    let share = f.quotient(n, k);
    f.name(share, "N/K");
    let room = f.difference(one, share);
    f.name(room, "room left");
    f.factor(room, "crowding");
    // Made after the crowding, so the crowding stays the first part a holder switches.
    let grow = f.product(&[r, n]);
    f.name(grow, "r·N");
    f.mark(grow, "growth", 0., None);
    let rate = f.product(&[grow, room]);
    f.name(rate, "dN/dt");
    f.feed(n, rate);
    f.root = n;
    f
}

/// The law: K / (1 + (K/N₀ − 1)·e^(−r·t)), read from the sliders, not the switch.
fn logistic_law(run: &Run, t: f64) -> f64 {
    let (r, k, n0) = (run.get_param(0), run.get_param(1), run.get_param(2));
    k / (1. + (k / n0.max(1e-9) - 1.) * (-r * t).exp())
}

fn logistic_end(run: &Run) -> f64 {
    (12. / run.get_param(0).max(1e-3)).min(40.)
}

fn logistic_pace(run: &Run) -> f64 {
    logistic_end(run) / 8.
}

/// From the start again once the time is up.
fn logistic_after(run: &mut Run) {
    if run.t() > logistic_end(run) {
        run.restart();
    }
}

/// The number now from dN/(N·(1 − N/K)) = r·dt, by the separable equation's own law.
fn separated_n(run: &Run) -> f64 {
    let (r, k, n0) = (run.get_param(0), run.get_param(1), run.get_param(2));
    separated(|_| r, |n| n * (1. - n / k), n0, 0., run.t())
}

/// The number by the closed form K/(1 + (K/N₀ − 1)·e^(−r·t)), its gap shrinking by growth's
/// own law at the rate −r.
fn by_growth(run: &Run) -> f64 {
    let (r, k, n0) = (run.get_param(0), run.get_param(1), run.get_param(2));
    k / (1. + (k / n0.max(1e-9) - 1.) * grow(1., -r, run.t()))
}

fn logistic_rows(run: &Run) -> Vec<Observable> {
    let t = run.t();
    vec![
        Row::new("number, its gap shrinking by growth", pure(by_growth(run)))
            .against(pure(run.get("N")))
            .row(),
        Row::new("number", run.q(N))
            .against(pure(logistic_law(run, t)))
            .row(),
        Row::new("number by separating", pure(separated_n(run)))
            .against(pure(logistic_law(run, t)))
            .row(),
        Row::new("time", pure(t)).row(),
    ]
}

/// The room as a circle whose area is the room; the number as a disc of that area, with
/// a ring where it stood at each whole second.
const ROOM: ([f32; 2], f32) = ([0.8, 0.53], 0.3);

fn logistic_draw(run: &Run, stage: &mut Stage) {
    let (c, room_r) = ROOM;
    let cap = run.get_param(1);
    let radius = |n: f64| (room_r * (n.max(0.) / cap.max(1.)).sqrt() as f32).min(0.46);
    let n = run.get("N");
    let r = radius(n);
    let over = n > cap;
    stage.disc(c, r, kit::shade(ink::VIOLET, 0.55), 0.9, 0.);
    stage.disc(c, r * 0.97, kit::shade(ink::VIOLET, 0.35), 0.5, 0.);
    let mut next = 1.;
    for p in run.history(run.form.root) {
        if p[0] >= next {
            next = p[0].floor() + 1.;
            let col = if p[1] > cap {
                ink::HOT
            } else {
                kit::light(ink::VIOLET, 0.4)
            };
            stage.ring(c, radius(p[1]), 0.0018, col, 0.75, 0.3);
        }
    }
    stage.ring(
        c,
        r,
        0.0025,
        if over { ink::HOT } else { ink::VIOLET },
        1.,
        0.15,
    );
    stage.ring(c, room_r, 0.003, ink::INK, 0.85, 0.);
    stage.tag(
        [c[0] + room_r * 0.72 + 0.03, c[1] - room_r * 0.72 - 0.02],
        format!("room for {cap}", cap = crate::short(cap)),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [c[0], c[1] + room_r + 0.08],
        format!(
            "{n} at {} s · a ring each second",
            crate::short(run.t()),
            n = crate::short(n)
        ),
        ink::MUTED,
        Anchor::Middle,
    );
}

fn logistic_plot(run: &Run) -> Plot {
    let end = logistic_end(run);
    let cap = run.get_param(1);
    LawPlot::new(
        Axis::new("time", 0., end),
        Axis::new("number", 0., cap * 1.3),
    )
    .law(|t| logistic_law(run, t))
    .measured(
        "number",
        Trace::Line,
        run.history(run.form.root),
        ink::VIOLET,
    )
    .done()
}

/// The number at the disc's edge, the room left at the room's edge, the rate between.
fn logistic_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (c, room_r) = ROOM;
    let cap = run.get_param(1).max(1.);
    let r = (room_r * (run.get("N").max(0.) / cap).sqrt() as f32).min(0.46);
    algebra::places(
        run,
        &[
            N.at([c[0] - r, c[1]]),
            DN_OVER_DT.at([c[0], c[1] - r]),
            N_OVER_K.at([c[0] + r * 0.7, c[1] + r * 0.7]),
            ROOM_LEFT.at([c[0] + room_r, c[1]]),
        ],
    )
}

pub static LOGISTIC_SPEC: Spec = Spec {
    pace: logistic_pace,
    after: Some(logistic_after),
    ..Spec::new(
        logistic_form,
        logistic_rows,
        logistic_draw,
        logistic_plot,
        logistic_places,
    )
};

/// The logistic as a lens that holds it keeps it: no clock of its own, moved on by its
/// holder and never started again but by it.
pub static HELD_LOGISTIC_SPEC: Spec = Spec::new(
    logistic_form,
    logistic_rows,
    logistic_draw,
    logistic_plot,
    logistic_places,
);

/// A logistic a lens holds.
pub fn crowded() -> Algebra {
    Algebra::new(&HELD_LOGISTIC_SPEC, LOG_PARAMS)
}

/// What a lens holding a logistic does with it.
pub trait Crowded {
    /// From `n0` again, growing at `r` into room for `cap`, crowded or not.
    fn grows(&mut self, r: f64, cap: f64, n0: f64, crowding: bool);
    /// On by `dt` of its own time.
    fn advance(&mut self, dt: crate::Dt);
    /// The law: K / (1 + (K/N₀ − 1)·e^(−r·t)).
    fn law(&self, t: f64) -> f64;
    /// How fast each of `n` grows, its own form's dN/dt at N = n over n: r·(1 − n/K), or r
    /// with the crowding taken away (and whatever else is taken away inside it).
    fn per_head(&self, n: f64) -> f64;
}

impl Crowded for Algebra {
    fn grows(&mut self, r: f64, cap: f64, n0: f64, crowding: bool) {
        self.run.params = vec![r, cap, n0];
        self.run.weigh(0, if crowding { 1. } else { 0. });
        self.run.restart();
    }
    fn advance(&mut self, dt: crate::Dt) {
        self.run.step(dt);
    }
    fn law(&self, t: f64) -> f64 {
        logistic_law(&self.run, t)
    }
    fn per_head(&self, n: f64) -> f64 {
        let form = &self.run.form;
        let (Some(at_n), Some(rate)) = (form.named("N"), form.named("dN/dt")) else {
            return 0.;
        };
        let mut state = vec![0.; form.nodes.len() * form.pieces()];
        if let Some(s) = state.get_mut(at_n) {
            *s = n;
        }
        let values = form.eval(&self.run.at_here(&state, [0.; 3]));
        values.get(rate).copied().unwrap_or(0.) / n.max(1e-12)
    }
}

pub const LOGISTIC: crate::Lens = crate::Lens {
    formula: Some("logistic"),
    params: LOG_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("From the start"),
    ..crate::math::spine::lens_of("logistic", |_| {
        Box::new(Algebra::new(&LOGISTIC_SPEC, LOG_PARAMS))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;
    #[test]
    fn the_formed_logistic_is_the_closed_form_and_without_crowding_runs_away() {
        let mut l = Algebra::new(&LOGISTIC_SPEC, LOG_PARAMS);
        for _ in 0..200 {
            l.run.step(crate::dt!(0.05));
            let t = l.run.t();
            let law = logistic_law(&l.run, t);
            assert!((l.run.get("N") / law - 1.).abs() < 1e-4, "{t}");
        }
        l.switch(0, false);
        l.run.step(crate::dt!(3.));
        let exp = 5. * (0.8f64 * l.run.t()).exp();
        assert!((l.run.get("N") / exp - 1.).abs() < 1e-4);
    }

    #[test]
    fn a_held_logistic_runs_past_its_lens_end_and_starts_again_only_when_told() {
        let mut l = crowded();
        l.grows(0.5, 1e4, 3., true);
        Crowded::advance(&mut l, crate::dt!(60.));
        assert!((l.run.t() - 60.).abs() < 0.02);
        assert!((l.run.get("N") / Crowded::law(&l, l.run.t()) - 1.).abs() < 1e-4);
        l.grows(0.5, 1e4, 3., false);
        assert_eq!(l.run.t(), 0.);
        Crowded::advance(&mut l, crate::dt!(2.));
        assert!((l.run.get("N") / (3. * (0.5 * l.run.t()).exp()) - 1.).abs() < 1e-4);
    }
}
