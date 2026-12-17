//! Rays sent every way from a point, a square window facing it catching the share of all the
//! directions its solid angle takes; the share falls as the square of the distance grows.

use super::{cosine, pi_of, pure, sine};
use crate::algebra::{self, Build, Form, Letter, Run, Spec, Stat};
use crate::math::number::{formed, less_than, remainder_of, size_of, square_root, squared, whole};
use crate::units::{Pure, Q};
use crate::{
    Anchor, Axis, Count, Lens, Observable, Param, Plot, Range, Row, Series, Slider, Stage, Trace,
    ink,
};
use std::f64::consts::PI;

const DISTANCE: Slider<Pure> = Slider::new(0, Range::new("distance", 1., 5., 2.).sym("r"));
const WINDOW: Slider<Pure> = Slider::new(1, Range::new("window's side", 0.2, 1., 0.5).sym("s"));

pub const SPREAD_PARAMS: &[Param] = &[DISTANCE.param, WINDOW.param];

const R: Letter<Pure> = Letter::new("r");
const S: Letter<Pure> = Letter::new("s");
const SHARE: Letter<Pure> = Letter::new("share caught");
const SHARE_R2: Letter<Pure> = Letter::new("share × r²");
const R2: Letter<Pure> = Letter::new("r²");
const PHI: Letter<Pure> = Letter::new("φ");
const Z: Letter<Pure> = Letter::new("z");
const CAUGHT: Letter<Pure> = Letter::new("caught");

/// The golden share of a turn between rays one apart in height, and the share of a turn the
/// whole set turns on at each tick.
const GOLDEN: f64 = 0.618_033_988_749_894_9;
const TURNED: f64 = 0.754_877_666_246_692_8;

/// Rays sent together each tick, and the tick.
const RAYS: usize = 1000;
const TICK: f64 = 1. / 30.;
/// How far the picture reaches.
pub const FAR: f64 = 5.5;

/// The share of all directions a square window of side `s`, face on at `r`, takes: its solid
/// angle over 4π.
pub fn spread_law(s: f64, r: f64) -> f64 {
    let q = s * s / (s * s + 4. * r * r);
    q.asin() / PI
}

/// One ray's formulas, run as an ensemble of rays sent each tick, the rays spread evenly over
/// the sphere: ray j of N at the height z = 1 − (2j − 1)/N, turned round by φ = 2π·(j·g + m·γ)
/// (g the golden share, so neighbours in height point far apart, and the whole set turned on
/// by γ of a turn at each tick m), (x, y) = √(1 − z²)(cos φ, sin φ); caught when it goes
/// forward and passes inside the window at distance r: |y|·r < (s/2)·x and |z|·r < (s/2)·x.
/// Every ray counted; the share caught, and that share times r².
pub fn spread_form() -> Form {
    let b = Build::<Pure>::new();
    b.many(RAYS, crate::step!(TICK));
    let r = b.slider(DISTANCE, R);
    let s = b.slider(WINDOW, S);
    let one = b.number(1.);
    let j = b.site();
    let n = b.number(RAYS as f64);
    let z = b.named(one - (b.number(2.) * j - one) / n, Z);
    // A whole turn as the circle lens finds it: twice its π.
    let turn = b.name::<Pure>(b.number(2.) * pi_of(&b, r), "2π");
    let ticks = b.t() / b.number(TICK);
    // The share of a turn: what is left of the shares added once the whole turns are taken
    // out, division's own law.
    let round = remainder_of(&b, j * b.number(GOLDEN) + ticks * b.number(TURNED), one);
    let phi = b.named(turn * round, PHI);
    let z2 = squared(&b, z);
    let rho = square_root(&b, one - z2);
    let x = b.name::<Pure>(rho * cosine(&b, phi), "x");
    let y = b.name::<Pure>(rho * sine(&b, phi), "y");
    b.hush(x);
    b.hush(y);
    // Forward, and inside the window both ways: order's own law, one part.
    let ahead = less_than(&b, b.number(0.), x);
    let reach = b.mul3(b.number(0.5), s, x);
    let ay = size_of(&b, y);
    let az = size_of(&b, z);
    let inside_y = less_than(&b, ay * r, reach);
    let inside_z = less_than(&b, az * r, reach);
    for o in [ay, az, inside_y, inside_z] {
        b.join(o, ahead);
        b.hush(o);
    }
    b.hush(z2);
    let hit = b.named(b.mul3(ahead, inside_y, inside_z), CAUGHT);
    let h = b.hold::<Pure>(None, "h");
    b.next(h, h + hit);
    let n = b.hold::<Pure>(None, "n");
    b.next(n, n + one);
    b.hush(h);
    b.hush(n);
    let caught = b.gather(Stat::Sum, h, "rays caught");
    b.hush(caught);
    let sent = b.gather(Stat::Sum, n, "rays sent");
    // Each ray's height squared, added: on a sphere filled evenly a third of each ray's
    // length squared is along z.
    let zh = b.hold::<Pure>(None, "z² so far");
    b.next(zh, zh + z2);
    b.hush(zh);
    let z2s = b.gather(Stat::Sum, zh, "z² added");
    b.hush(z2s);
    b.name::<Pure>(z2s / sent, "mean z²");
    let share = b.named(caught / sent, SHARE);
    let r2 = b.named(squared(&b, r), R2);
    b.join(r2, z2);
    b.named(share * r2, SHARE_R2);
    b.root(share);
    b.finish()
}

const ONE: Q<Pure> = Q::new(1.);

fn spread_rows(run: &Run) -> Vec<Observable> {
    let (r, s) = (run.slider(DISTANCE), run.slider(WINDOW));
    let law = pure(spread_law(s.value(), r.value()));
    let sent = whole(run.get("rays sent"), usize::MAX);
    let sd = (law * (ONE - law) / sent.max(1) as f64).sqrt().to::<Pure>();
    let r2: Q<Pure> = (r * r).to();
    vec![
        Row::new("share caught", run.q(SHARE))
            .against(law)
            .spread(sd)
            .row(),
        // The rays spread evenly obey the solid angle at every distance; far off, it goes to
        // the window over the whole sphere, s²/4π.
        Row::new("share × distance²", run.q(SHARE_R2))
            .against((law * r2).to())
            .spread((sd * r2).to())
            .row(),
        // The rays' z = 1 − (2j − 1)/N, j = 1 … N: their squares' mean (N² − 1)/(3N²); none
        // before a ray is sent.
        {
            let mean = Row::new("the rays' mean z²", pure(run.get("mean z²")))
                .against(pure({
                    let n = RAYS as f64;
                    (n * n - 1.) / (3. * n * n)
                }))
                .row();
            if sent == 0 { mean.waiting() } else { mean }
        },
        Count::new("rays sent", sent as u64, "rays").row(),
    ]
}

/// Where a distance along the picture's axis is on the stage.
pub fn px(m: f64) -> f32 {
    0.12 + (m / FAR) as f32 * 1.4
}

/// How many of the rays not caught are drawn: the first members' directions now.
const SHOWN: usize = 160;

fn spread_draw(run: &Run, stage: &mut Stage) {
    let (r, s) = (run.slider(DISTANCE).value(), run.slider(WINDOW).value());
    let c = [px(0.), 0.5];
    for k in 1..=5 {
        stage.ring(c, px(f64::from(k)) - px(0.), 0.0015, ink::WALL, 1., 0.);
        stage.tag(
            [px(f64::from(k)), 0.93],
            k.to_string(),
            ink::DIM,
            Anchor::Middle,
        );
    }
    let nodes: Vec<usize> = ["x", "y", "caught"]
        .iter()
        .filter_map(|n| run.form.named(n))
        .collect();
    if let [xs, ys, hits] = run.columns(&nodes).as_slice() {
        // Every ray caught this tick, and the first few of the rest.
        let rays = xs.iter().zip(ys).zip(hits).enumerate();
        for (i, ((x, y), hit)) in rays {
            let caught = *hit > 0.5;
            if !caught && i >= SHOWN {
                continue;
            }
            let a = y.atan2(*x);
            let len = if caught { px(r) - px(0.) } else { 0.75 };
            let end = [c[0] + len * a.cos() as f32, c[1] - len * a.sin() as f32];
            if caught {
                stage.line(c, end, 0.003, ink::GOLD, 1., 0.6);
            } else {
                stage.line(c, end, 0.0015, ink::DIM, 0.5, 0.);
            }
        }
    }
    stage.disc(c, 0.02, ink::GOLD, 1., 2.);
    let half = (s / 2. / FAR) as f32 * 1.4;
    stage.rect(
        [px(r) - 0.006, 0.5 - half],
        [px(r) + 0.006, 0.5 + half],
        0.003,
        ink::COOL,
        1.,
        0.8,
    );
    stage.tag(
        [0.06, 0.06],
        format!(
            "{} of {} rays caught",
            crate::short(run.get("rays caught")),
            crate::short(run.get("rays sent"))
        ),
        ink::GOLD,
        Anchor::Start,
    );
}

fn spread_plot(run: &Run) -> Plot {
    let (r, s) = (run.slider(DISTANCE).value(), run.slider(WINDOW).value());
    Plot {
        x: Axis::new("distance", 0., 5.),
        y: Axis::new("share caught", 0., spread_law(s, 1.) * 1.1),
        series: vec![
            Series::law("solid angle / 4π", 0.5, 5., 100, |d| spread_law(s, d)),
            Series::measured(
                "caught",
                Trace::Dots,
                vec![[r, run.get("share caught")]],
                ink::COOL,
            ),
        ],
    }
}

fn spread_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let (r, s) = (run.slider(DISTANCE).value(), run.slider(WINDOW).value());
    let half = (s / 2. / FAR) as f32 * 1.4;
    let c = [px(0.), 0.5];
    algebra::places(
        run,
        &[
            R.at([(c[0] + px(r)) / 2., 0.5]),
            S.at([px(r), 0.5 - half]),
            SHARE.at([px(r) + 0.04, 0.5]),
            SHARE_R2.at([px(r) + 0.08, 0.5 + half]),
            R2.at([px(r) * 0.75, 0.6]),
            PHI.at([c[0] + 0.05, 0.45]),
            Z.at([c[0] + 0.05, 0.55]),
            CAUGHT.at([px(r) - 0.05, 0.5]),
        ],
    )
}

pub static SPREAD_SPEC: Spec = Spec::new(
    spread_form,
    spread_rows,
    spread_draw,
    spread_plot,
    spread_places,
);

pub const SPREAD: Lens = Lens {
    params: SPREAD_PARAMS,
    switches: algebra::FROM_PARTS,
    poke: Some("Count again"),
    ..crate::math::spine::lens_of("spread", |_| formed(&SPREAD_SPEC, SPREAD_PARAMS))
};
