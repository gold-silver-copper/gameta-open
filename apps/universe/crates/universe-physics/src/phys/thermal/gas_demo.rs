//! A gas of molecules that collide in pairs met by chance: one molecule's formulas, run as an
//! ensemble. Every tick each molecule meets a partner; the pair keeps its centre's velocity
//! and its relative speed, and turns its relative velocity to a direction drawn by chance
//! (the same draw for both, from the dice of the pair's lower number), so momentum and energy
//! are kept exactly. Started all at one speed, the speeds spread into Maxwell's law.

use crate::algebra::{Algebra, Build, Form, N, Run, Spec, Stat, ensemble};
use crate::kit::Graph;
use crate::units::*;
use crate::{Anchor, Axis, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink, kit};
use std::f64::consts::{PI, TAU};

pub const MOLECULES: usize = 1200;
/// The time between collisions, s: about a molecule's free time in air.
pub const FREE_TIME: f64 = 2e-10;
/// The box's side, m.
pub const BOX: f64 = 1e-6;

/// The slider: the speed every molecule starts at.
const STARTING_SPEED: Slider<MetrePerSecond> =
    Slider::new(0, Range::new("starting speed", 100., 1000., 500.));

pub const GAS_PARAMS: &[Param] = &[STARTING_SPEED.param];
/// Its letter.
const V0: crate::algebra::Letter<MetrePerSecond> = crate::algebra::Letter::new("v₀");

/// x ← x + vx·τ, kept in the box by wrapping: across a wall it comes in at the other.
fn wrapped<'b>(
    b: &'b Build<Second>,
    x: N<'b, Length>,
    v: N<'b, Velocity>,
    tau: N<'b, Time>,
    side: N<'b, Length>,
) -> N<'b, Length> {
    let step = b.mul(v, tau);
    let moved = b.sum(&[x, step]);
    let zero = b.constant::<Metre>(0., "");
    let out = b.less(side, moved);
    let under = b.less(moved, zero);
    let back = b.mul(side, out);
    let on = b.mul(side, under);
    let a = moved - back;
    b.sum(&[a, on])
}

/// One molecule's formulas.
pub fn gas_form() -> Form {
    let b = Build::<Second>::new();
    b.with(|f| f.many(MOLECULES, crate::step!(FREE_TIME)));
    let v0 = b.slider(STARTING_SPEED, V0);
    let tau = b.constant::<Second>(FREE_TIME, "τ");
    let side = b.constant::<Metre>(BOX, "L");
    let (one, two, half) = (b.number(1.), b.number(2.), b.number(0.5));
    let turn = b.constant::<Pure>(TAU, "2π");
    // Each starts at v₀ in a direction of its own, somewhere in the box.
    let (a0, b0) = (b.draw(None, ""), b.draw(None, ""));
    let c0 = {
        let t = b.mul(two, a0);
        t - one
    };
    let s0 = {
        let c2 = b.square(c0);
        let r = one - c2;
        b.sqrt(r)
    };
    let p0 = b.mul(turn, b0);
    let (cp, sp) = (b.cos(p0), b.sin(p0));
    let start = [b.mul3(v0, s0, cp), b.mul3(v0, s0, sp), b.mul(v0, c0)];
    let vx = b.hold::<MetrePerSecond>(Some(start[0]), "vx");
    let vy = b.hold::<MetrePerSecond>(Some(start[1]), "vy");
    let vz = b.hold::<MetrePerSecond>(Some(start[2]), "vz");
    let (u3, u4) = (b.draw(None, ""), b.draw(None, ""));
    let x0 = b.mul(side, u3);
    let y0 = b.mul(side, u4);
    let x = b.hold::<Metre>(Some(x0), "x");
    let y = b.hold::<Metre>(Some(y0), "y");
    // The partner met this tick, and its velocity.
    let j = b.site();
    let i = b.partner();
    let p = [b.other(vx, i, ""), b.other(vy, i, ""), b.other(vz, i, "")];
    let v = [vx, vy, vz];
    let centre: Vec<N<'_, Velocity>> = v
        .iter()
        .zip(&p)
        .map(|(&a, &q)| {
            let s = b.sum(&[a, q]);
            b.mul(half, s)
        })
        .collect();
    if let Some(&ux) = centre.first() {
        b.name::<MetrePerSecond>(ux, "ux");
    }
    let rel: Vec<N<'_, Velocity>> = v.iter().zip(&p).map(|(&a, &q)| a - q).collect();
    for (&w, name) in rel.iter().zip(["wx", "wy", "wz"]) {
        b.name::<MetrePerSecond>(w, name);
    }
    let sq: Vec<_> = rel.iter().map(|&r| b.square(r)).collect();
    let g2 = b.sum(&sq);
    let g = b.name::<MetrePerSecond>(b.sqrt(g2), "g");
    // The new direction, drawn once for the pair: from the dice of its lower number.
    let lower = b.less(j, i);
    let gap = j - i;
    let low = b.mul(gap, lower);
    let pair = b.sum(&[i, low]);
    let (ua, ub) = (b.draw(Some(pair), ""), b.draw(Some(pair), ""));
    let c = {
        let t = b.mul(two, ua);
        t - one
    };
    b.name::<Pure>(c, "cos θ");
    let s = {
        let c2 = b.square(c);
        let r = one - c2;
        b.sqrt(r)
    };
    let phi = b.name::<Radian>(b.mul(turn, ub), "φ");
    let (cf, sf) = (b.cos(phi), b.sin(phi));
    let n = [b.mul(s, cf), b.mul(s, sf), c];
    b.name::<Pure>(n[0], "nx");
    // One of the pair goes +g/2 along it, the other −g/2.
    let twice = b.mul(two, lower);
    let sign = twice - one;
    b.name::<Pure>(sign, "s");
    let hg = b.mul3(half, g, sign);
    let kappa = b.constant::<Pure>(1., "κ");
    b.term(kappa, "collisions");
    for ((&vk, &nk), &ck) in v.iter().zip(&n).zip(&centre) {
        let turned = b.mul(hg, nk);
        let after = b.sum(&[ck, turned]);
        let change = after - vk;
        let kept = b.mul(kappa, change);
        let next = b.sum(&[vk, kept]);
        b.next(vk, next);
    }
    let nx = wrapped(&b, x, vx, tau, side);
    b.next(x, nx);
    let ny = wrapped(&b, y, vy, tau, side);
    b.next(y, ny);
    let squares: Vec<_> = v.iter().map(|&q| b.square(q)).collect();
    let v2 = b.sum(&squares);

    let speed = b.name::<MetrePerSecond>(b.sqrt(v2), "v");
    let mean2 = b.gather(Stat::Mean, v2, "mean v²");
    let mean = b.gather(Stat::Mean, speed, "mean speed");
    let _ = mean;
    // The board: vx stands for vy and vz, which move alike; the places are the picture's.
    for q in [vy, vz] {
        b.hush(q);
    }
    for q in [x, y] {
        b.hush(q);
    }
    b.hush(i);
    for q in rel.iter().skip(1) {
        b.hush(*q);
    }
    b.root(mean2);
    b.finish()
}

/// Maxwell's density of speeds at v for a gas whose mean square speed is `mean2`:
/// √(2/π)·v²/σ³·exp(−v²/2σ²), σ² = kT/m = mean v²/3.
pub fn maxwell(v: f64, mean2: f64) -> f64 {
    let s2 = (mean2 / 3.).max(1e-30);
    (2. / PI).sqrt() * v * v / (s2 * s2.sqrt()) * (-v * v / (2. * s2)).exp()
}

/// Maxwell's mean speed, √(8kT/πm), and the chance spread of a mean of n speeds.
pub fn maxwell_mean(mean2: f64, n: f64) -> (f64, f64) {
    let s2 = mean2 / 3.;
    let mean = (8. * s2 / PI).sqrt();
    (mean, ((3. - 8. / PI) * s2 / n).sqrt())
}

/// The box on the stage: its corner and side.
const STAGE_BOX: ([f32; 2], f32) = ([0.08, 0.14], 0.78);

fn in_box(x: f64, y: f64) -> [f32; 2] {
    let (o, s) = STAGE_BOX;
    [o[0] + (x / BOX) as f32 * s, o[1] + (y / BOX) as f32 * s]
}

fn gas_after(run: &mut Run) {
    let (Some(x), Some(y)) = (run.form.named("x"), run.form.named("y")) else {
        return;
    };
    let c = run.columns(&[x, y]);
    let (xs, ys) = (c.first(), c.get(1));
    run.spots = xs
        .into_iter()
        .flatten()
        .zip(ys.into_iter().flatten())
        .map(|(x, y)| in_box(*x, *y))
        .collect();
}

/// Ten free times of the gas a second of the viewer's.
fn gas_pace(_: &Run) -> f64 {
    10. * FREE_TIME
}

fn gas_rows(run: &Run) -> Vec<Observable> {
    let m2 = run.get("mean v²");
    let (law, sd) = maxwell_mean(m2, run.members() as f64);
    let speed = Q::<MetrePerSecond>::new;
    vec![
        Row::new("mean speed", speed(run.get("mean speed")))
            .against(speed(law))
            .spread(speed(sd))
            .row(),
        Row::new("root mean square speed", speed(m2.sqrt()))
            .against(run.q(V0))
            .row(),
        // The kernel's number, in a pure number (SI by construction).
        Row::new("collisions each", Q::<Pure>::from_si(run.tick as f64)).row(),
    ]
}

/// The bins of the speeds: 0 to three times the starting speed.
fn speed_bins(run: &Run) -> (f64, usize) {
    (3. * run.get_param(0), 30)
}

fn gas_draw(run: &Run, stage: &mut Stage) {
    let (o, s) = STAGE_BOX;
    stage.rect(o, [o[0] + s, o[1] + s], 0.0015, ink::WALL, 0.08, 0.);
    let v0 = run.get_param(0);
    let speeds = run
        .form
        .named("v")
        .map(|v| run.columns(&[v]).remove(0))
        .unwrap_or_default();
    let watched = run.watched();
    for (k, p) in run.spots.iter().enumerate() {
        if k == watched {
            continue;
        }
        let v = speeds.get(k).copied().unwrap_or(0.);
        let c = ink::mix(ink::COOL, ink::HOT, (v / (2. * v0)).clamp(0., 1.) as f32);
        stage.disc(*p, 0.0045, c, 0.9, 0.4);
    }
    // The watched molecule, and the partner it meets next.
    if let Some(p) = run.spots.get(watched) {
        let partner = run.get("partner") as usize;
        if let Some(q) = partner.checked_sub(1).and_then(|k| run.spots.get(k)) {
            stage.line(*p, *q, kit::pen::HAIR, ink::GOLD, 0.6, 0.);
            stage.ring(*q, 0.01, 0.0015, ink::GOLD, 0.8, 0.3);
        }
        kit::ball(stage, *p, 0.009, ink::GOLD, 0.6);
    }
    // The speeds' bars against Maxwell's law at the gas's own mean square speed.
    let (top, bins) = speed_bins(run);
    let counts = ensemble::count(&speeds, 0., top, bins);
    let m2 = run.get("mean v²");
    let n = speeds.len() as f64;
    let w = top / bins as f64;
    let law = |v: f64| n * w * maxwell(v, m2);
    let peak = counts
        .iter()
        .copied()
        .chain((0..60).map(|k| law(top * k as f64 / 60.)))
        .fold(1e-9, f64::max);
    let (a, b) = ([0.95, 0.3], [1.55, 0.86]);
    ensemble::bars(stage, a, b, &counts, &[], ink::WARM);
    ensemble::law_curve(stage, a, b, (0., top), peak, law);
    stage.tag([a[0], 0.91], "0", ink::MUTED, Anchor::Middle);
    stage.tag(
        [b[0], 0.91],
        format!("{top} m/s", top = crate::short(top)),
        ink::MUTED,
        Anchor::Middle,
    );
    kit::note(
        stage,
        format!("{} molecules, pairs met by chance collide", run.members()),
    );
}

fn gas_plot(run: &Run) -> Plot {
    let (top, bins) = speed_bins(run);
    let speeds = run
        .form
        .named("v")
        .map(|v| run.columns(&[v]).remove(0))
        .unwrap_or_default();
    let m2 = run.get("mean v²");
    let bars = ensemble::density_bars(&speeds, 0., top, bins);
    Graph::<MetrePerSecond, SecondPerMetre>::new(
        Axis::new("speed", 0., top),
        Axis::new("share a m/s", 0., 1.6 * maxwell((2. * m2 / 3.).sqrt(), m2)),
    )
    .measured(
        "molecules",
        Trace::Bars,
        // Speeds in m/s, shares a m/s.
        crate::phys::kinematics::measure::pairs(&bars),
        ink::WARM,
    )
    // The kernel's number is in SI by construction.
    .law_named("Maxwell", |v| Q::from_si(maxwell(v.value(), m2)))
    .done()
}

fn gas_places(run: &Run) -> Vec<(usize, [f32; 2])> {
    let me = run.spots.get(run.watched()).copied().unwrap_or([0.4, 0.5]);
    // The meeting: halfway to the partner, where the pair's formulas are at work.
    let mid = (run.get("partner") as usize)
        .checked_sub(1)
        .and_then(|k| run.spots.get(k))
        .map_or(me, |q| [(me[0] + q[0]) / 2., (me[1] + q[1]) / 2.]);
    let bars = [1.25, 0.6];
    let n = |name: &str, q: [f32; 2]| run.form.named(name).map(|i| (i, q));
    // Leaders from a few cards only: the molecule's own velocity and speed, and the
    // pair's centre and relative speed at the meeting.
    ["vx", "v"]
        .iter()
        .filter_map(|k| n(k, me))
        .chain(["ux", "g"].iter().filter_map(|k| n(k, mid)))
        .chain(n("mean v²", [1.45, 0.62]))
        .chain(n("mean speed", bars))
        .collect()
}

pub static GAS_SPEC: Spec = Spec {
    h: crate::step!(FREE_TIME),
    pace: gas_pace,
    after: Some(gas_after),
    ..Spec::new(gas_form, gas_rows, gas_draw, gas_plot, gas_places)
};

/// The gas, to be looked at (not one of the app's lenses): shown when the app is started
/// with `UNIVERSE_DEMOS` set.
pub const GAS: crate::Lens = crate::Lens {
    formula: Some("maxwell-boltzmann"),
    params: GAS_PARAMS,
    switches: crate::algebra::FROM_PARTS,
    poke: Some("Start again"),
    ..crate::Lens::new(
        "demo-gas",
        "Gas: molecules colliding in pairs",
        crate::Level::Physics,
        "4B",
        |seed| Box::new(Algebra::seeded(&GAS_SPEC, GAS_PARAMS, seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Model;

    #[test]
    fn colliding_molecules_spread_into_maxwells_speeds() {
        let mut m = Algebra::seeded(&GAS_SPEC, GAS_PARAMS, 17);
        let v0 = 500.;
        // Every speed v₀ at the start: nothing like Maxwell's spread.
        assert!((m.run.get("mean speed") - v0).abs() < 1e-9);
        m.run.step(crate::dt!(12. * FREE_TIME * (1. + 1e-9)));
        assert_eq!(m.run.tick, 12);
        let n = MOLECULES as f64;
        // Momentum and energy are kept by every collision.
        let m2 = m.run.get("mean v²");
        assert!((m2 / (v0 * v0) - 1.).abs() < 1e-9, "{m2}");
        let vs = m
            .run
            .form
            .named("vx")
            .map(|i| m.run.columns(&[i]).remove(0))
            .unwrap();
        let p: f64 = vs.iter().sum();
        let fresh = Algebra::seeded(&GAS_SPEC, GAS_PARAMS, 17);
        let p0: f64 = fresh
            .run
            .form
            .named("vx")
            .map(|i| fresh.run.columns(&[i]).remove(0))
            .unwrap()
            .iter()
            .sum();
        assert!((p - p0).abs() < 1e-6 * v0 * n, "{p} {p0}");
        // Each bar of speeds holds Maxwell's share, judged by its own chance spread.
        let speeds = m
            .run
            .form
            .named("v")
            .map(|i| m.run.columns(&[i]).remove(0))
            .unwrap();
        let (top, bins) = (1500., 15);
        let w = top / bins as f64;
        let counts = ensemble::count(&speeds, 0., top, bins);
        for (k, c) in counts.iter().enumerate() {
            // The bar's chance from the density, by Simpson's rule over the bar.
            let (a, b) = (k as f64 * w, (k + 1) as f64 * w);
            let q = (maxwell(a, m2) + 4. * maxwell((a + b) / 2., m2) + maxwell(b, m2)) * w / 6.;
            let sd = (n * q * (1. - q)).sqrt().max(1.);
            assert!((c - n * q).abs() < 4. * sd, "{k}: {c} vs {}", n * q);
        }
        let (law, sd) = maxwell_mean(m2, n);
        assert!((m.run.get("mean speed") - law).abs() < 3. * sd);
        // Without collisions every molecule keeps v₀.
        m.switch(0, false);
        m.run.step(crate::dt!(12. * FREE_TIME * (1. + 1e-9)));
        assert!((m.run.get("mean speed") - v0).abs() < 1e-6);
        // The same seed, the same gas.
        let mut a = Algebra::seeded(&GAS_SPEC, GAS_PARAMS, 17);
        a.run.step(crate::dt!(3. * FREE_TIME * (1. + 1e-9)));
        let mut b = Algebra::seeded(&GAS_SPEC, GAS_PARAMS, 17);
        b.run.step(crate::dt!(3. * FREE_TIME * (1. + 1e-9)));
        assert_eq!(a.run.held, b.run.held);
    }
}
