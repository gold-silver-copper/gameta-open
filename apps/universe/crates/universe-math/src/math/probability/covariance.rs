use super::{mean_of, thrown};
use crate::Count;
use crate::Range;
use crate::Row;
use crate::Slider;
use crate::algebra::Build;
use crate::algebra::Letter;
use crate::algebra::N;
use crate::algebra::{self, Algebra, Form, Run, Spec, Stat};
use crate::math::number::square_root;
use crate::math::probability::ensemble::{again_at, columns_of, count_rounds, log_rising};
use crate::math::pure;
use crate::units::Pure;
use crate::units::{One, Unit};
use crate::{Anchor, Axis, Lens, Observable, Param, Plot, Series, Stage, Trace, ink, short};

const X: Letter<Pure> = Letter::new("X");
const Y: Letter<Pure> = Letter::new("Y");
const C_X: Letter<Pure> = Letter::new("c·X");
const S_2V_MINUS_1: Letter<Pure> = Letter::new("s·(2V − 1)");
const E_X: Letter<Pure> = Letter::new("E[X]");
const E_Y: Letter<Pure> = Letter::new("E[Y]");
const E_XY: Letter<Pure> = Letter::new("E[XY]");
const COVARIANCE_NODE: Letter<Pure> = Letter::new("covariance");
const CORRELATION: Letter<Pure> = Letter::new("correlation");

const HOW_Y_FOLLOWS_X: Slider<Pure> =
    Slider::new(0, Range::new("how y follows x", -1., 1., 0.8).sym("c"));
const Y_S_OWN_SCATTER: Slider<Pure> =
    Slider::new(1, Range::new("y's own scatter", 0.1, 1., 0.5).sym("s"));

pub const COV_PARAMS: &[Param] = &[HOW_Y_FOLLOWS_X.param, Y_S_OWN_SCATTER.param];
/// The pairs drawn each round.
const COV_PAIRS: usize = 300;
/// The time between rounds, s.
const COV_TICK: f64 = 0.25;
/// The rounds before all start again.
pub const COV_ROUNDS: f64 = 160.;
/// The square the pairs are drawn in: x from 0 to 2 across, y from −YS to YS up.
const COV_BOX: ([f32; 2], [f32; 2]) = ([0.3, 0.1], [1.06, 0.86]);
const YS: f64 = 3.;

/// The mean of `x` over every member and every round so far: each member's sum of `x` held,
/// over its rounds `rounds`, and the mean of those over the members.
fn running_mean<'b, T: Unit>(
    b: &'b Build<T>,
    x: N<'b, One>,
    rounds: N<'b, One>,
    held: &'static str,
    name: &'static str,
) -> N<'b, One> {
    let h = b.hold::<Pure>(None, held);
    b.next(h, h + x);
    b.hush(h);
    mean_of(b, h / rounds, name)
}

/// The covariance from the means of X, Y and X·Y: E[XY] − E[X]·E[Y].
fn covariance_from<'b>(ex: N<'b, One>, ey: N<'b, One>, exy: N<'b, One>) -> N<'b, One> {
    exy - ex * ey
}

/// The covariance's own law, as a part of another lens's form (an ensemble whose members
/// draw a pair every round): E[XY] − E[X]·E[Y] over every pair so far, marked there as this
/// lens.
pub fn covariance_of<'b, T: Unit>(b: &'b Build<T>, x: N<'b, One>, y: N<'b, One>) -> N<'b, One> {
    b.entry("covariance", || {
        let rounds = b.hold::<Pure>(None, "pairs a member");
        b.next(rounds, rounds + b.number(1.));
        let ex = running_mean(b, x, rounds, "Σx a member", "E[x]");
        let ey = running_mean(b, y, rounds, "Σy a member", "E[y]");
        let exy = running_mean(b, x * y, rounds, "Σxy a member", "E[xy]");
        let c = covariance_from(ex, ey, exy);
        b.mark(c, "the covariance", 0., Some("covariance"));
        c
    })
}

static LAW: crate::law::Law = crate::law::Law::new("covariance");

/// The covariance's own law, as a law called: E[XY] − E[X]·E[Y] over the pairs `xs`, `ys`
/// (the shorter's length; 0 for none).
pub fn covariance(xs: &[f64], ys: &[f64]) -> f64 {
    let n = xs.len().min(ys.len()).max(1) as f64;
    let mean = |v: &mut dyn Iterator<Item = f64>| v.sum::<f64>() / n;
    let ex = mean(&mut xs.iter().copied());
    let ey = mean(&mut ys.iter().copied());
    let exy = mean(&mut xs.iter().zip(ys).map(|(x, y)| x * y));
    LAW.gives(exy - ex * ey)
}

/// [`covariance_of`], called once ([`crate::Lens::offer`]).
fn offered() -> Form {
    let b = Build::<Pure>::new();
    let (u, v) = (b.draw(None, "u"), b.draw(None, "v"));
    covariance_of(&b, u, v);
    b.finish()
}

/// One pair's formulas, run as an ensemble of pairs drawn each round: X = 2U (its mean 1), and
/// Y = c·X + s·(2V − 1) from a second draw; each pair adds up X, Y, X·Y, X² and Y²; over
/// every pair, the means, the covariance E[XY] − E[X]E[Y] and the correlation, the
/// covariance over both spreads.
pub fn cov_form() -> Form {
    let b = Build::<Pure>::new();
    let c = b.slider(HOW_Y_FOLLOWS_X, Letter::new("c"));
    let s = b.slider(Y_S_OWN_SCATTER, Letter::new("s"));
    b.many(COV_PAIRS, crate::step!(COV_TICK));
    let who = b.site();
    let u = thrown(&b, Some(who), "U");
    let v = thrown(&b, Some(who), "V");
    b.hush(v);
    b.join(v, u);
    let one = b.number(1.);
    let two = b.number(2.);
    let x = b.named(two * u, X);
    let own = two * v - one;
    let follows = b.named(c * x, C_X);
    b.term(follows, "y following x");
    let scatter = b.named(s * own, S_2V_MINUS_1);
    b.term(scatter, "y's own scatter");
    let y = b.named(follows + scatter, Y);
    let xy = b.name::<Pure>(x * y, "X·Y");
    let rounds = count_rounds(&b);
    let pairs = b.gather(Stat::Sum, rounds, "pairs");
    b.hush(pairs);
    let ex = running_mean(&b, x, rounds, "ΣX, a pair", E_X.name);
    let ey = running_mean(&b, y, rounds, "ΣY, a pair", E_Y.name);
    let exy = running_mean(&b, xy, rounds, "ΣXY, a pair", E_XY.name);
    let exx = running_mean(&b, x * x, rounds, "ΣX², a pair", "E[X²]");
    let eyy = running_mean(&b, y * y, rounds, "ΣY², a pair", "E[Y²]");
    for m in [ey, exy, exx, eyy] {
        b.join(m, ex);
    }
    b.hush(exx);
    b.hush(eyy);
    let cov = b.named(covariance_from(ex, ey, exy), COVARIANCE_NODE);
    let vx = b.name::<Pure>(covariance_from(ex, ex, exx), "variance of X");
    let vy = b.name::<Pure>(covariance_from(ey, ey, eyy), "variance of Y");
    let root = square_root(&b, vx * vy);
    b.named(cov / root, CORRELATION);
    b.root(cov);
    b.finish()
}

pub fn cov_law(c: f64, s: f64) -> (f64, f64) {
    let cov = c / 3.;
    let r = c / (c * c + s * s).sqrt();
    (cov, r)
}

fn law_of(run: &Run) -> (f64, f64) {
    cov_law(run.get_param(0), run.get_param(1))
}

fn cov_after(run: &mut Run) {
    again_at(run, "rounds", COV_ROUNDS);
    let n = run.get("pairs");
    log_rising(run, n, COVARIANCE_NODE.name);
}

fn cov_rows(run: &Run) -> Vec<Observable> {
    let (c, s) = (run.get_param(0), run.get_param(1));
    let (cov, r) = law_of(run);
    let n = run.get("pairs").max(1.);
    // The spread of the mean of X·Y about its law: Var(XY) = E[X²Y²] − Cov², with
    // E[X²Y²] = c²E[X⁴] + s²E[X²]E[W²] = c²/5 + s²/9 for X and W taken from their means,
    // each uniform on −1..1.
    let var_xy = (c * c / 5. + s * s / 9. - cov * cov).max(0.);
    vec![
        Row::new("covariance", run.q(COVARIANCE_NODE))
            .against(pure(cov))
            .spread(pure((var_xy / n).sqrt()))
            .row(),
        Row::new("correlation", run.q(CORRELATION))
            .against(pure(r))
            .spread(pure(((1. - r * r).max(0.01) / n).sqrt() * 1.5))
            .row(),
        Count::new("pairs", (run.get("pairs")).round().max(0.) as u64, "pairs").row(),
    ]
}

/// Where the pair (x, y) sits in the box.
fn at_xy(x: f64, y: f64) -> [f32; 2] {
    let (min, max) = COV_BOX;
    let fx = (x / 2.).clamp(-0.05, 1.05) as f32;
    let fy = ((y + YS) / (2. * YS)).clamp(-0.05, 1.05) as f32;
    [
        min[0] + (max[0] - min[0]) * fx,
        max[1] - (max[1] - min[1]) * fy,
    ]
}

fn cov_draw(run: &Run, stage: &mut Stage) {
    let (min, max) = COV_BOX;
    stage.rect(min, max, 0.002, ink::WALL, 0.9, 0.);
    let (mx, my) = (run.get(E_X.name), run.get(E_Y.name));
    let centre = at_xy(mx, my);
    stage.line(
        [centre[0], min[1]],
        [centre[0], max[1]],
        0.0015,
        ink::MUTED,
        0.7,
        0.,
    );
    stage.line(
        [min[0], centre[1]],
        [max[0], centre[1]],
        0.0015,
        ink::MUTED,
        0.7,
        0.,
    );
    // This round's pairs, gold where (x − E[X])(y − E[Y]) is positive, cool where negative.
    let [xs, ys] = columns_of(run, [X.name, Y.name]);
    for (x, y) in xs.iter().zip(&ys) {
        let up = (x - mx) * (y - my) > 0.;
        stage.disc(
            at_xy(*x, *y),
            0.006,
            if up { ink::GOLD } else { ink::COOL },
            0.85,
            0.3,
        );
    }
    // The line through the means whose slope is the covariance over x's variance.
    let vx = run.get("variance of X");
    if vx > 1e-9 {
        let slope = run.get(COVARIANCE_NODE.name) / vx;
        stage.line(
            at_xy(0., my - slope * mx),
            at_xy(2., my + slope * (2. - mx)),
            0.0025,
            ink::VIOLET,
            0.9,
            0.3,
        );
    }
    let (cov, r) = law_of(run);
    let x = max[0] + 0.06;
    stage.tag(
        [x, 0.3],
        format!("covariance {}", short(run.get(COVARIANCE_NODE.name))),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [x, 0.36],
        format!("law {}", short(cov)),
        ink::MUTED,
        Anchor::Start,
    );
    stage.tag(
        [x, 0.48],
        format!("correlation {}", short(run.get(CORRELATION.name))),
        ink::INK,
        Anchor::Start,
    );
    stage.tag(
        [x, 0.54],
        format!("law {}", short(r)),
        ink::MUTED,
        Anchor::Start,
    );
    stage.tag([min[0], max[1] + 0.05], "0", ink::MUTED, Anchor::Middle);
    stage.tag([max[0], max[1] + 0.05], "2", ink::MUTED, Anchor::Middle);
    stage.tag(
        [(min[0] + max[0]) / 2., max[1] + 0.05],
        "x",
        ink::MUTED,
        Anchor::Middle,
    );
    stage.tag([min[0] - 0.02, min[1] + 0.01], "3", ink::MUTED, Anchor::End);
    stage.tag([min[0] - 0.02, max[1]], "−3", ink::MUTED, Anchor::End);
    stage.tag(
        [min[0] - 0.02, (min[1] + max[1]) / 2.],
        "y",
        ink::MUTED,
        Anchor::End,
    );
}

fn cov_plot(run: &Run) -> Plot {
    let (cov, _) = law_of(run);
    Plot {
        x: Axis::new("pairs", 0., COV_ROUNDS * COV_PAIRS as f64),
        y: Axis::new("covariance", -0.6, 0.6),
        series: vec![
            Series::measured("so far", Trace::Line, run.log.clone(), ink::VIOLET),
            Series::theory("c/3", Trace::Level, vec![[0., cov]]),
        ],
    }
}

fn cov_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (min, max) = COV_BOX;
    let (mx, my) = (run.get(E_X.name), run.get(E_Y.name));
    let c = run.get_param(0);
    let x = max[0] + 0.12;
    algebra::places(
        run,
        &[
            X.at(at_xy(1.8, my - 1.8)),
            Y.at(at_xy(0.1, my + 1.8)),
            C_X.at(at_xy(1.7, c * 1.7)),
            S_2V_MINUS_1.at(at_xy(0.4, 0.4 * c - 0.6)),
            E_X.at([at_xy(mx, my)[0], max[1]]),
            E_Y.at([min[0], at_xy(mx, my)[1]]),
            E_XY.at(at_xy(mx, my)),
            COVARIANCE_NODE.at([x, 0.3]),
            CORRELATION.at([x, 0.48]),
        ],
    )
}

pub static COV_SPEC: Spec = Spec {
    after: Some(cov_after),
    ..Spec::new(cov_form, cov_rows, cov_draw, cov_plot, cov_places)
};

pub const COVARIANCE: Lens = Lens {
    params: COV_PARAMS,
    switches: algebra::FROM_PARTS,
    offer: Some(offered),
    poke: Some("Start again"),
    ..crate::math::spine::lens_of("covariance", |seed| {
        Box::new(Algebra::seeded(&COV_SPEC, COV_PARAMS, seed))
    })
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    fn ran(values: &[f64], rounds: f64, seed: u64) -> Algebra {
        let mut m = Algebra::seeded(&COV_SPEC, COV_PARAMS, seed);
        m.set(values);
        m.run
            .step(crate::Dt::new(rounds * COV_TICK + 1e-9).unwrap());
        m
    }

    #[test]
    fn the_covariance_and_correlation_come_to_the_law() {
        for (k, &(c, s)) in [(1., 0.6), (-1., 0.2), (0.2, 1.)].iter().enumerate() {
            let m = ran(&[c, s], 150., 4 + k as u64);
            let n = 150. * COV_PAIRS as f64;
            assert_eq!(m.run.get("pairs"), n);
            // X uniform on 0..2 has variance 1/3; Y = cX + sW gives Cov = c/3 and
            // Var Y = (c² + s²)/3.
            let cov = c / 3.;
            let r = cov / ((1. / 3.) * (c * c + s * s) / 3.).sqrt();
            let got = m.run.get("covariance");
            assert!((got - cov).abs() < 0.02, "{c} {s}: {got} vs {cov}");
            let rr = m.run.get("correlation");
            assert!((rr - r).abs() < 0.03, "{c} {s}: {rr} vs {r}");
            assert!((m.run.get("variance of X") - 1. / 3.).abs() < 0.01);
        }
    }
}
