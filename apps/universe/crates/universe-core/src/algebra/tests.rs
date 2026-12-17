//! The algebra's laws: composed forms equal their closed forms, the gradient is the
//! derivative, a part taken away changes what the form does, and runs repeat.
// The untyped form machinery is tested here by itself.
#![allow(deprecated)]

use super::*;

fn at<'a>(here: [f64; 3], params: &'a [f64], state: &'a [f64], weight: &'a [f64]) -> At<'a> {
    At {
        t: 0.3,
        here,
        params,
        state,
        site: 0,
        weight,
        chance: Chance::NONE,
    }
}

/// φ = k·q1/|r − r1| + k·q2/|r − r2|, each charge's term a part.
fn two_charges(q: [f64; 2], c: [[f64; 3]; 2]) -> Form {
    let mut f = Form::new();
    let k = f.constant(8.99e9, "k");
    let mut terms = Vec::new();
    for (i, (q, c)) in q.iter().zip(c).enumerate() {
        let qn = f.c(*q);
        let d: Vec<usize> = (0..3)
            .map(|a| {
                let x = f.axis(a);
                let ca = f.c(c[a]);
                let d = f.difference(x, ca);
                f.square(d)
            })
            .collect();
        let r2 = f.sum(&d);
        let r = f.sqrt(r2);
        let kq = f.product(&[k, qn]);
        let phi = f.quotient(kq, r);
        f.term(phi, if i == 0 { "charge 1" } else { "charge 2" });
        terms.push(phi);
    }
    let total = f.sum(&terms);
    f.name(total, "φ");
    f
}

#[test]
fn the_gradient_is_the_derivative_and_two_charges_are_the_sum_of_their_fields() {
    let (q, c) = ([2e-9, -1e-9], [[-0.5, 0., 0.], [0.5, 0.2, 0.]]);
    let f = two_charges(q, c);
    assert_eq!(f.check(), Ok(()));
    let w = vec![1.; f.nodes.len()];
    for here in [[0.1, 0.3, 0.2], [-1.2, 0.5, -0.4], [0.7, -0.6, 0.9]] {
        let v = f.eval_grad(&at(here, &[], &[], &w));
        let (phi, g) = v.get(f.root).copied().unwrap_or((0., [0.; 3]));
        // The closed form: the sum of k q / r, and −∇φ the sum of k q (r − ri)/|r − ri|³.
        let mut want = 0.;
        let mut e = [0.; 3];
        for (q, c) in q.iter().zip(c) {
            let d = [here[0] - c[0], here[1] - c[1], here[2] - c[2]];
            let r = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            want += 8.99e9 * q / r;
            for a in 0..3 {
                e[a] += 8.99e9 * q * d[a] / r.powi(3);
            }
        }
        assert!(
            (phi - want).abs() < 1e-9 * want.abs().max(1.),
            "{phi} {want}"
        );
        for a in 0..3 {
            assert!(
                (-g[a] - e[a]).abs() < 1e-9 * e[a].abs().max(1.),
                "{a}: {} {}",
                -g[a],
                e[a]
            );
        }
        // And the value alone is the same as with its gradient.
        let plain = f.eval(&at(here, &[], &[], &w));
        assert_eq!(plain.get(f.root).copied(), Some(phi));
    }
    // Charge 2 taken away: φ is charge 1's alone, everywhere.
    let mut w = vec![1.; f.nodes.len()];
    if let Some(&p) = f.parts().get(1) {
        w[p] = 0.;
    }
    let here = [0.1, 0.3, 0.2];
    let alone = f.eval(&at(here, &[], &[], &w))[f.root];
    let d = ((0.6f64).powi(2) + 0.09 + 0.04).sqrt();
    assert!((alone - 8.99e9 * 2e-9 / d).abs() < 1e-9);
}

#[test]
fn two_slits_are_the_sum_of_two_waves_and_one_closed_loses_the_fringes() {
    // ψ = cos(k r1 − ω t) + cos(k r2 − ω t), r_i the distance from slit i (in the plane).
    let (k, d) = (2. * std::f64::consts::PI / 0.5, 2.);
    let mut f = Form::new();
    let kk = f.constant(k, "k");
    let t = f.t();
    let wt = f.product(&[t, kk]);
    let mut waves = Vec::new();
    for s in [-d / 2., d / 2.] {
        let x = f.axis(0);
        let y = f.axis(1);
        let sy = f.c(s);
        let dy = f.difference(y, sy);
        let x2 = f.square(x);
        let y2 = f.square(dy);
        let r2 = f.sum(&[x2, y2]);
        let r = f.sqrt(r2);
        let kr = f.product(&[kk, r]);
        let ph = f.difference(kr, wt);
        let w = f.cos(ph);
        f.term(w, "a slit");
        waves.push(w);
    }
    let psi = f.sum(&waves);
    f.root = psi;
    let ones = vec![1.; f.nodes.len()];
    // The brightness across a far screen at x = 20 m, averaged over a period.
    let bright = |weight: &[f64], y: f64| -> f64 {
        (0..32)
            .map(|n| {
                let a = At {
                    t: n as f64 / 32. * 0.5,
                    here: [20., y, 0.],
                    params: &[],
                    state: &[],
                    site: 0,
                    weight,
                    chance: Chance::NONE,
                };
                f.eval(&a)[psi].powi(2)
            })
            .sum::<f64>()
            / 32.
    };
    for y in [0f64, 0.7, 1.9, 3.3] {
        // The closed form: the sum of the two waves.
        let r1 = (400f64 + (y + 1f64).powi(2)).sqrt();
        let r2 = (400f64 + (y - 1f64).powi(2)).sqrt();
        let a = At {
            t: 0.1,
            here: [20., y, 0.],
            params: &[],
            state: &[],
            site: 0,
            weight: &ones,
            chance: crate::algebra::Chance::NONE,
        };
        let want = (k * r1 - k * 0.1).cos() + (k * r2 - k * 0.1).cos();
        assert!((f.eval(&a)[psi] - want).abs() < 1e-9);
    }
    let contrast = |w: &[f64]| {
        let b: Vec<f64> = (0..200).map(|i| bright(w, -5. + i as f64 * 0.05)).collect();
        let (lo, hi) = b
            .iter()
            .fold((f64::INFINITY, 0f64), |(l, u), v| (l.min(*v), u.max(*v)));
        (hi - lo) / (hi + lo)
    };
    let mut one = ones.clone();
    if let Some(&p) = f.parts().get(1) {
        one[p] = 0.;
    }
    let (two, single) = (contrast(&ones), contrast(&one));
    assert!(two > 0.9 && single < 0.3, "{two} {single}");
}

/// x'' = −ω² x from x = A, at rest: x = ∫v dt, v = ∫(−ω²·x) dt.
fn oscillator(a: f64, w: f64) -> Form {
    let mut f = Form::new();
    let start = f.constant(a, "A");
    let x = f.integral(Some(start));
    f.name(x, "x");
    let v = f.integral(None);
    f.name(v, "v");
    let w2 = f.constant(-w * w, "−ω²");
    let acc = f.product(&[w2, x]);
    f.name(acc, "a");
    f.term(acc, "the pull back");
    f.feed(v, acc);
    f.feed(x, v);
    f.root = x;
    f
}

#[test]
fn the_composed_oscillator_is_a_cos_omega_t_and_stops_without_its_pull() {
    let (a, w) = (0.3, 2.);
    let mut run = Run::new(oscillator(a, w), &[], crate::step!(1e-3));
    for _ in 0..1200 {
        run.step(crate::dt!(1. / 60.));
        let t = run.t();
        let x = run.value(run.form.root);
        assert!((x - a * (w * t).cos()).abs() < 1e-6, "{t}: {x}");
    }
    let s = run.swing(run.form.root).map_or(0., |s| s.period);
    assert!((s / (std::f64::consts::TAU / w) - 1.).abs() < 1e-3, "{s}");
    // Without the pull back it stays where it was let go.
    let mut run = Run::new(oscillator(a, w), &[], crate::step!(1e-3));
    run.weigh(0, 0.);
    run.step(crate::dt!(5.));
    assert!((run.value(run.form.root) - a).abs() < 1e-12);
    assert!(run.swing(run.form.root).is_none());
}

#[test]
fn a_part_taken_away_is_its_neutral_value_in_the_gradient_too_even_when_it_is_not_finite() {
    let mut f = Form::new();
    let wild = f.constant(f64::INFINITY, "∞");
    f.term(wild, "a term that runs off");
    let one = f.constant(1., "1");
    let sum = f.sum(&[wild, one]);
    f.root = sum;
    let mut weight = vec![1.; f.nodes.len()];
    if let Some(w) = weight.get_mut(wild) {
        *w = 0.;
    }
    let here = at([0.; 3], &[], &[], &weight);
    let (plain, grad) = (f.eval(&here), f.eval_grad(&here));
    assert_eq!(plain.get(sum), Some(&1.));
    assert_eq!(grad.get(sum), Some(&(1., [0.; 3])), "{grad:?}");
}

#[test]
fn only_an_integral_or_a_held_value_is_fed() {
    let mut f = Form::new();
    let (a, b) = (f.constant(2., "a"), f.constant(3., "b"));
    let sum = f.sum(&[a, b]);
    let before = f.nodes.get(sum).map(|n| n.args.clone());
    f.feed(sum, b);
    assert_eq!(f.nodes.get(sum).map(|n| n.args.clone()), before);
    let x = f.integral(None);
    f.feed(x, a);
    assert_eq!(
        f.nodes.get(x).and_then(|n| n.args.first().copied()),
        Some(a)
    );
}

#[test]
fn an_ensemble_made_smaller_watches_one_of_its_members() {
    let mut f = Form::new();
    f.many(10, crate::step!(1.));
    let u = f.draw(None, "");
    let x = f.hold(None, "x");
    let nx = f.sum(&[x, u]);
    f.feed(x, nx);
    let mut run = Run::new(f, &[], crate::step!(0.1));
    run.watch(8);
    run.resize(3);
    assert!(run.watched() < 3, "{}", run.watched());
    // What it shows is that member's own value.
    let cols = run.columns(&[x]);
    let own = cols.first().and_then(|c| c.get(run.watched()).copied());
    assert_eq!(Some(run.value(x)), own);
}

#[test]
fn a_letter_reads_its_own_nodes_history_and_one_naming_no_node_reads_none() {
    use crate::units::Pure;
    let mut run = Run::new(oscillator(0.3, 2.), &[], crate::step!(1e-3));
    run.step(crate::dt!(1.));
    let (x, v) = (Letter::<Pure>::new("x"), Letter::<Pure>::new("v"));
    let (xs, vs) = (run.history_of(x), run.history_of(v));
    assert!(!xs.is_empty() && xs != vs);
    let pairs = run.paired_history(x, v);
    assert!(
        pairs
            .iter()
            .zip(xs.iter().zip(&vs))
            .all(|(p, (a, b))| *p == [a[1], b[1]])
    );
    // Node 0 has a history; a letter that names no node must not read it.
    assert!(!run.history(0).is_empty());
    assert!(
        run.history_of(Letter::<Pure>::new("no such node"))
            .is_empty()
    );
}

#[test]
fn a_run_is_the_same_twice_and_a_form_reads_only_what_came_before() {
    let go = || {
        let mut r = Run::new(oscillator(0.2, 3.), &[], crate::step!(1e-3));
        for _ in 0..100 {
            r.step(crate::dt!(1. / 60.));
        }
        r.values().to_vec()
    };
    assert_eq!(go(), go());
    let mut bad = Form::new();
    let x = bad.integral(None);
    assert!(bad.check().is_err(), "an integral never fed");
    let y = bad.sin(x);
    bad.feed(x, y);
    assert_eq!(bad.check(), Ok(()));
}

#[test]
fn the_printed_formula_is_what_the_code_evaluates() {
    let f = oscillator(0.3, 2.);
    let shown: Vec<String> = (0..f.nodes.len())
        .filter(|&i| !f.nodes[i].name.is_empty())
        .map(|i| f.show(i))
        .collect();
    assert!(shown.contains(&"x = ∫v dt".to_owned()), "{shown:?}");
    assert!(shown.contains(&"a = −ω²·x".to_owned()), "{shown:?}");
}

#[test]
fn a_neighbour_however_far_back_is_printed_with_its_distance() {
    let mut f = Form::new();
    f.lattice(3);
    let x = f.integral(None);
    let far = f.neighbour(x, i32::MIN, "far");
    assert!(f.show(far).ends_with("(j − 2147483648)"), "{}", f.show(far));
}

#[test]
fn the_shader_reads_every_input_at_its_slot() {
    let f = two_charges([1e-9, -1e-9], [[-0.5, 0., 0.], [0.5, 0., 0.]]);
    let slots = f.slots(4, 0);
    // Two parts, two weights; no integrals.
    assert_eq!(slots.weight.iter().flatten().count(), 2);
    assert_eq!(slots.end, 4 + 1 + 2);
    let src = f.wgsl("phi", f.root, &slots);
    assert!(src.starts_with("fn phi(p: vec3<f32>) -> vec4<f32>"));
    for s in slots.weight.iter().flatten() {
        assert!(src.contains(&format!("D({s})")), "{src}");
    }
    let mut out = Vec::new();
    let w = vec![1.; f.nodes.len()];
    f.pack(&slots, &at([0.; 3], &[], &[], &w), &mut out);
    assert_eq!(out.len(), slots.end);
    assert_eq!(out.get(slots.time).copied(), Some(0.3));
}

#[test]
fn draws_are_uniform_unrelated_and_the_same_for_the_same_seed() {
    // 40000 draws: the mean ½ and the share below 0.2 within four of their chance spreads,
    // and one draw beside the next unrelated (their correlation within its spread).
    let n = 40_000;
    let xs: Vec<f64> = (0..n).map(|m| uniform(5, m as u64, 3, 7, 1)).collect();
    let nf = n as f64;
    assert!((Stat::Mean.of(&xs) - 0.5).abs() < 4. * (1. / 12. / nf).sqrt());
    let low = xs.iter().filter(|x| **x < 0.2).count() as f64 / nf;
    assert!((low - 0.2).abs() < 4. * (0.16 / nf).sqrt());
    let lag: f64 = xs
        .windows(2)
        .map(|w| (w[0] - 0.5) * (w[1] - 0.5))
        .sum::<f64>()
        / nf;
    assert!((lag * 12.).abs() < 4. / nf.sqrt(), "{lag}");
    let ticks: Vec<f64> = (0..n).map(|t| uniform(5, 1, t as u64, 7, 1)).collect();
    assert!((Stat::Mean.of(&ticks) - 0.5).abs() < 4. * (1. / 12. / nf).sqrt());
    assert_eq!(uniform(5, 1, 3, 7, 1), uniform(5, 1, 3, 7, 1));
    assert_ne!(uniform(5, 1, 3, 7, 1), uniform(6, 1, 3, 7, 1));
}

#[test]
fn a_gathered_value_is_its_statistic_of_every_member_and_members_meet_in_pairs() {
    let mut f = Form::new();
    f.many(101, crate::step!(1.));
    let u = f.draw(None, "");
    let x = f.hold(None, "x");
    let nx = f.sum(&[x, u]);
    f.feed(x, nx);
    let p = f.partner();
    let px = f.other(x, p, "");
    let mean = f.gather(Stat::Mean, x, "mean");
    let spread = f.gather(Stat::Spread, x, "spread");
    let met = f.gather(Stat::Sum, px, "met");
    assert!(f.check().is_ok());
    let mut run = Run::new(f.clone(), &[], crate::step!(0.1));
    run.step(crate::dt!(3.));
    assert_eq!(run.tick, 3);
    let cols = run.columns(&[x, p]);
    let (xs, ps) = (&cols[0], &cols[1]);
    assert!((run.value(mean) - Stat::Mean.of(xs)).abs() < 1e-12);
    assert!((run.value(spread) - Stat::Spread.of(xs)).abs() < 1e-12);
    // Every member meets one other and is met back (one of 101 meets itself), so the
    // partners' values add up to the members'.
    assert!((run.value(met) - Stat::Sum.of(xs)).abs() < 1e-9);
    let alone = (0..101).filter(|&j| ps[j] as usize == j + 1).count();
    assert_eq!(alone, 1);
    for (j, q) in ps.iter().enumerate() {
        assert_eq!(ps[*q as usize - 1] as usize, j + 1);
    }
    // A gathered value of a gathered value is refused.
    let twice = f.gather(Stat::Mean, mean, "twice");
    let _ = twice;
    assert!(f.check().is_err());
}

/// The value of a form of the axes x and y at (`x`, `y`), with its gradient.
fn of_xy(build: impl Fn(&mut Form, usize, usize) -> usize, x: f64, y: f64) -> (f64, [f64; 3]) {
    let mut f = Form::new();
    let (ax, ay) = (f.axis(0), f.axis(1));
    let r = build(&mut f, ax, ay);
    let w = vec![1.; f.nodes.len()];
    let v = f.eval_grad(&at([x, y, 0.], &[], &[], &w));
    v.get(r).copied().unwrap_or((f64::NAN, [0.; 3]))
}

#[test]
fn a_remainder_is_what_whole_divisions_leave_and_its_whole_part_rebuilds_the_number() {
    for (a, b) in [
        (17., 5.),
        (-17., 5.),
        (17., -5.),
        (7.5, 2.),
        (0.3, 0.1),
        (4., 4.),
    ] {
        let (r, g) = of_xy(|f, x, y| f.remainder(x, y), a, b);
        let (q, _) = of_xy(
            |f, x, y| {
                let d = f.quotient(x, y);
                f.floor(d)
            },
            a,
            b,
        );
        // a = b·q + r, q whole, r between 0 and b (on b's side).
        assert!((b * q + r - a).abs() < 1e-12, "{a} mod {b}");
        assert_eq!(q, q.round());
        assert!(r * b >= 0. && r.abs() < b.abs(), "{a} mod {b} = {r}");
        // Between jumps it moves one for one with a, and −q with b.
        assert_eq!(g, [1., -q, 0.]);
    }
    assert_eq!(of_xy(|f, x, y| f.remainder(x, y), 3., 0.).0, 3.);
    // A remainder of a length by a time does not run.
    let mut f = Form::new();
    let (a, b) = (f.param(0, "a"), f.param(1, "b"));
    if let Some(n) = f.nodes.get_mut(a) {
        n.unit = Measure {
            dim: crate::units::Dim::new([1, 0, 0, 0, 0, 0, 0]),
            scale: 1.,
            symbol: "m",
            ..Measure::PURE
        };
    }
    if let Some(n) = f.nodes.get_mut(b) {
        n.unit = Measure {
            dim: crate::units::Dim::new([0, 0, 1, 0, 0, 0, 0]),
            scale: 1.,
            symbol: "s",
            ..Measure::PURE
        };
    }
    f.remainder(a, b);
    assert!(f.check_units().is_err());
}

#[test]
fn choosing_keeps_pascals_rule_and_the_factorials_and_its_slope_is_the_derivative() {
    let ch = |r: f64, k: f64| of_xy(|f, x, y| f.choose(x, y), r, k).0;
    let fact = |n: f64| of_xy(|f, x, _| f.factorial(x), n, 0.).0;
    assert_eq!(fact(0.), 1.);
    assert_eq!(fact(5.), 120.);
    for n in 1..20 {
        let n = f64::from(n);
        for k in 1..20 {
            let k = f64::from(k);
            // Pascal: C(n, k) = C(n−1, k−1) + C(n−1, k).
            assert!(
                (ch(n, k) - ch(n - 1., k - 1.) - ch(n - 1., k)).abs() < 1e-6 * ch(n, k).max(1.)
            );
            let closed = if k > n {
                0.
            } else {
                fact(n) / (fact(k) * fact(n - k))
            };
            assert!(
                (ch(n, k) - closed).abs() < 1e-9 * closed.max(1.),
                "C({n},{k})"
            );
        }
    }
    // Any r: C(−1, k) = (−1)ᵏ, C(½, 2) = −⅛.
    for k in 0..10 {
        assert!((ch(-1., f64::from(k)) - (-1f64).powi(k)).abs() < 1e-12);
    }
    assert!((ch(0.5, 2.) + 0.125).abs() < 1e-12);
    // The slope in r against a central difference, through a factor's zero too.
    for (r, k) in [(2.3, 4.), (3., 5.), (-1.7, 3.), (0.5, 6.)] {
        let (_, g) = of_xy(|f, x, y| f.choose(x, y), r, k);
        let h = 1e-5;
        let fd = (ch(r + h, k) - ch(r - h, k)) / (2. * h);
        assert!(
            (g[0] - fd).abs() < 1e-5 * fd.abs().max(1.),
            "C'({r},{k}) {} {fd}",
            g[0]
        );
        assert_eq!(g[1], 0.);
    }
}

#[test]
fn a_definite_integral_is_the_area_its_antiderivative_gives_and_moves_with_its_bounds() {
    // ∫ₐᵇ x² dx = (b³ − a³)/3 and ∫ₐᵇ sin x dx = cos a − cos b, the bounds the axes y and z,
    // so the gradient is how the area moves with each bound: −f(a) and f(b).
    let square = |f: &mut Form, x: usize| f.square(x);
    let sine = |f: &mut Form, x: usize| f.sin(x);
    for (body, anti, df) in [
        (
            &square as &dyn Fn(&mut Form, usize) -> usize,
            (|x: f64| x.powi(3) / 3.) as fn(f64) -> f64,
            (|x: f64| x * x) as fn(f64) -> f64,
        ),
        (&sine, |x: f64| -x.cos(), |x: f64| x.sin()),
    ] {
        for (lo, hi) in [(0., 1.), (-1.3, 2.4), (2., -1.), (0.5, 0.5)] {
            let mut f = Form::new();
            let (x, a, b) = (f.axis(0), f.axis(1), f.axis(2));
            let y = body(&mut f, x);
            let r = f.definite(y, 0, a, b);
            let w = vec![1.; f.nodes.len()];
            let v = f.eval_grad(&at([7., lo, hi], &[], &[], &w));
            let (s, g) = v[r];
            assert!((s - (anti(hi) - anti(lo))).abs() < 1e-9, "{lo}..{hi}: {s}");
            assert!((g[0]).abs() < 1e-12, "the variable is integrated out");
            assert!(
                (g[1] + df(lo)).abs() < 1e-9 && (g[2] - df(hi)).abs() < 1e-9,
                "{g:?}"
            );
            assert_eq!(f.eval(&at([7., lo, hi], &[], &[], &w))[r], s);
        }
    }
}

#[test]
fn an_integrand_of_another_coordinate_keeps_its_slope_and_its_units_multiply() {
    // ∫₀¹ y·x dx = y/2: its slope in y is ½.
    let mut f = Form::new();
    let (x, y) = (f.axis(0), f.axis(1));
    let (zero, one) = (f.c(0.), f.c(1.));
    let xy = f.product(&[y, x]);
    let r = f.definite(xy, 0, zero, one);
    let w = vec![1.; f.nodes.len()];
    let (s, g) = f.eval_grad(&at([0.3, 3., 0.], &[], &[], &w))[r];
    assert!(
        (s - 1.5).abs() < 1e-12 && (g[1] - 0.5).abs() < 1e-12,
        "{s} {g:?}"
    );
    // Bounds of different units do not run.
    let mut f = Form::new();
    let x = f.axis(0);
    let (a, b) = (f.param(0, "a"), f.param(1, "b"));
    if let Some(n) = f.nodes.get_mut(b) {
        n.unit = Measure {
            dim: crate::units::Dim::new([0, 0, 1, 0, 0, 0, 0]),
            scale: 1.,
            symbol: "s",
            ..Measure::PURE
        };
    }
    f.definite(x, 0, a, b);
    assert!(f.check_units().is_err());
}

#[test]
fn a_limit_node_settles_where_the_function_goes_and_says_why_when_it_does_not() {
    let w = |f: &Form| vec![1.; f.nodes.len()];
    // sin x / x → 1 as x → 0 (x the axis, the point and reach given numbers).
    let mut f = Form::new();
    let x = f.axis(0);
    let s = f.sin(x);
    let q = f.quotient(s, x);
    let (zero, one) = (f.c(0.), f.c(1.));
    let l = f.limit(q, 0, false, zero, Some(one));
    let v = f.eval(&at([5., 0., 0.], &[], &[], &w(&f)));
    assert!((v[l] - 1.).abs() < 1e-6, "{}", v[l]);
    assert_eq!(f.show(l), "lim x→0 sin(x)/x");
    // |x|/x at 0: each side settles, apart: no limit, and the verdict says the sides differ.
    let mut f = Form::new();
    let x = f.axis(0);
    let a = f.abs(x);
    let q = f.quotient(a, x);
    let zero = f.c(0.);
    let l = f.limit(q, 0, false, zero, None);
    let v = f.eval(&at([0.; 3], &[], &[], &w(&f)));
    assert!(v[l].is_nan());
    let r = Run::new(f, &[], crate::step!(1e-3));
    assert!(matches!(
        r.limit(l).map(|l| l.verdict),
        Some(Verdict::SidesDiffer(..))
    ));
    assert_eq!(super::board::value_text(&r, l), "none: the sides differ");
    // 1 + 1/x → 1 as x grows, from 1.
    let mut f = Form::new();
    let x = f.axis(0);
    let one = f.c(1.);
    let inv = f.quotient(one, x);
    let g = f.sum(&[one, inv]);
    let l = f.limit(g, 0, true, one, None);
    let v = f.eval(&at([0.; 3], &[], &[], &w(&f)));
    assert!((v[l] - 1.).abs() < 1e-9, "{}", v[l]);
}

#[test]
fn an_object_is_the_size_of_its_parts_and_every_new_card_draws_its_picture() {
    let mut f = Form::new();
    let (x, y, z) = (f.axis(0), f.axis(1), f.axis(2));
    let c = f.object(Pack::Complex, &[x, y]);
    let v3 = f.object(Pack::Vector, &[x, y, z]);
    let m2 = f.object(Pack::Matrix(2), &[x, y, z, x]);
    let m23 = f.object(Pack::Matrix(2), &[x, y, z, x, y, z]);
    let ny = f.neg(y);
    let cneg = f.object(Pack::Complex, &[x, ny]);
    let sq = f.square(x);
    let zero = f.c(0.);
    let area = f.definite(sq, 0, zero, y);
    let s = f.sin(x);
    let q = f.quotient(s, x);
    let lim = f.limit(q, 0, false, zero, None);
    let far = f.limit(q, 0, true, y, None);
    let here = [3., -4., 12.];
    let wt = vec![1.; f.nodes.len()];
    let vg = f.eval_grad(&at(here, &[], &[], &wt));
    assert!((vg[c].0 - 5.).abs() < 1e-12 && (vg[v3].0 - 13.).abs() < 1e-12);
    // d|v| = v/|v|.
    assert!((vg[v3].1[2] - 12. / 13.).abs() < 1e-12);
    assert_eq!(f.show(c), "x + yi");
    assert_eq!(f.show(cneg), "x − yi");
    assert_eq!(f.show(m2), "[x y; z x]");
    for (i, n) in f.nodes.iter_mut().enumerate() {
        if [c, v3, m2, m23, cneg, area, lim, far].contains(&i) {
            n.name = "q";
        }
    }
    let run = Run::new(f, &[], crate::step!(1e-3));
    // An object's card shows its parts.
    let mut g = Form::new();
    let (re, im) = (g.param(0, "a"), g.param(1, "b"));
    let z = g.object(Pack::Complex, &[re, im]);
    assert_eq!(
        super::board::value_text(&Run::new(g, &[3., -4.], crate::step!(1e-3)), z),
        "3 − 4i"
    );
    for i in [c, v3, m2, m23, cneg, area, lim, far] {
        let mut st = crate::Stage::default();
        super::glyph::glyph(&run, i, &mut st, [0.1, 0.1], [0.3, 0.25], crate::ink::INK);
        assert!(!st.sprites.is_empty(), "node {i} drew nothing");
        assert!(
            st.sprites
                .iter()
                .all(|s| s.a.iter().chain(&s.b).all(|c| c.is_finite())),
            "node {i}"
        );
    }
}

#[test]
fn a_formula_names_a_power_raised_and_brackets_a_part_named_as_a_formula() {
    let mut f = Form::new();
    let (x, a, n, m) = (
        f.param(0, "x"),
        f.param(1, "a"),
        f.param(2, "n"),
        f.param(3, "m"),
    );
    let xn = f.pow(x, n);
    let an = f.pow(a, n);
    let top = f.difference(xn, an);
    f.name(top, "xⁿ − aⁿ");
    let bottom = f.difference(x, a);
    f.name(bottom, "x − a");
    let q = f.quotient(top, bottom);
    let xm = f.pow(x, m);
    let two = f.c(2.);
    let sum = f.sum(&[x, a]);
    let s2 = f.pow(sum, two);
    let nm = f.sum(&[n, m]);
    let odd = f.pow(x, nm);
    assert_eq!(f.show(q), "(xⁿ − aⁿ)/(x − a)");
    assert_eq!(f.show(xn), "xⁿ");
    assert_eq!(f.show(xm), "x^m");
    assert_eq!(f.show(s2), "(x + a)²");
    assert_eq!(f.show(odd), "x^(n + m)");
}

/// Halving finds a root at an end of its bracket where the equation only touches 0 there, with
/// no sign change across the bracket: (x + 1)² on [−1, 1] is 0 at −1 (inverse trig's arcsin of −1,
/// sin x + 1 on [−π/2, π/2], read +π/2 when halving ran to the upper end).
#[test]
fn halving_finds_a_root_at_an_end_of_its_bracket_with_no_sign_change() {
    let mut f = Form::new();
    let x = f.axis(0);
    let one = f.c(1.);
    let shifted = f.sum(&[x, one]);
    let g = f.square(shifted);
    let (lo, hi) = (f.c(-1.), f.c(1.));
    let bi = f.bisect(g, 0, lo, hi, None);
    let (lo2, hi2) = (f.c(-3.), f.c(-1.));
    let at_hi = f.bisect(g, 0, lo2, hi2, None);
    let w = vec![1.; f.nodes.len()];
    let v = f.eval(&at([0.3, 0., 0.], &[], &[], &w));
    assert!((v[bi] + 1.).abs() < 1e-12, "{}", v[bi]);
    assert!((v[at_hi] + 1.).abs() < 1e-12, "{}", v[at_hi]);
}

#[test]
fn a_root_by_newtons_steps_or_by_halving_solves_its_equation_and_moves_as_the_equation_does() {
    // g = x² − 2 − y: the root √(2 + y), and d(root)/dy = 1/(2·root).
    let mut f = Form::new();
    let (x, y) = (f.axis(0), f.axis(1));
    let sq = f.square(x);
    let two = f.c(2.);
    let rhs = f.sum(&[two, y]);
    let g = f.difference(sq, rhs);
    let (start, lo, hi) = (f.c(1.), f.c(0.), f.c(4.));
    let nw = f.newton(g, 0, start, None);
    let bi = f.bisect(g, 0, lo, hi, None);
    let five = f.c(5.);
    let few = f.newton(g, 0, start, Some(five));
    let w = vec![1.; f.nodes.len()];
    for yv in [0., 1.5, 7.] {
        let r = (2f64 + yv).sqrt();
        let vg = f.eval_grad(&at([0.3, yv, 0.], &[], &[], &w));
        for i in [nw, bi] {
            let (v, gr) = vg[i];
            assert!((v - r).abs() < 1e-9, "{i}: {v} against {r}");
            assert!((gr[1] - 0.5 / r).abs() < 1e-6 && gr[0] == 0., "{gr:?}");
        }
        assert_eq!(f.eval(&at([0.3, yv, 0.], &[], &[], &w))[nw], vg[nw].0);
    }
    // Five Newton steps from 1 reach √2 to within the quadratic convergence's reach, and the
    // steps are recorded, each closer.
    let run = Run::new(f, &[], crate::step!(1e-3));
    let steps = run.solve_steps(few);
    assert_eq!(steps.len(), 5);
    let err: Vec<f64> = steps.iter().map(|s| (s[0] - 2f64.sqrt()).abs()).collect();
    assert!(
        err.windows(2).all(|p| p[1] < p[0] || p[1] < 1e-15),
        "{err:?}"
    );
    assert!((run.value(few) - 2f64.sqrt()).abs() < 1e-12);
    let mut st = crate::Stage::default();
    for i in [nw, bi] {
        super::glyph::glyph(&run, i, &mut st, [0.1, 0.1], [0.3, 0.25], crate::ink::INK);
    }
    assert!(st.sprites.len() > 10);
}

#[test]
fn a_quantity_named_by_its_own_formula_is_written_once() {
    let mut f = Form::new();
    let (a, x) = (f.param(0, "a"), f.param(1, "x"));
    let ax = f.product(&[a, x]);
    f.name(ax, "a·x");
    let xa = f.product(&[x, a]);
    f.name(xa, "y");
    assert_eq!(f.show(ax), "a·x");
    assert_eq!(f.show(xa), "y = x·a");
}

#[test]
fn a_negative_factor_is_bracketed_and_never_follows_a_minus_bare() {
    // Lorentz's determinant, γ·γ − (−γβ)·(−γβ): two signs never stand side by side.
    let mut f = Form::new();
    let (g, b) = (f.param(0, "γ"), f.param(1, "β"));
    let gg = f.product(&[g, g]);
    let gb = f.product(&[g, b]);
    let m = f.neg(gb);
    let mm = f.product(&[m, m]);
    let det = f.difference(gg, mm);
    assert_eq!(f.show(det), "γ·γ − (−γ·β)·(−γ·β)");
    let less = f.difference(g, m);
    assert_eq!(f.show(less), "γ − (−γ·β)");
}

#[test]
fn a_partial_derivative_is_the_gradient_and_a_second_is_the_gradient_of_the_first() {
    // f = sin(x·y) + x³/y + e^(x)·√(y² + 1) + |x − y| + atan2(y, x) + x^y
    let mut f = Form::new();
    let (x, y) = (f.axis(0), f.axis(1));
    let xy = f.product(&[x, y]);
    let s = f.sin(xy);
    let three = f.c(3.);
    let x3 = f.pow(x, three);
    let q = f.quotient(x3, y);
    let e = f.exp(x);
    let y2 = f.square(y);
    let one = f.c(1.);
    let r = f.sum(&[y2, one]);
    let rt = f.sqrt(r);
    let er = f.product(&[e, rt]);
    let dxy = f.difference(x, y);
    let ab = f.abs(dxy);
    let an = f.atan2(y, x);
    let pw = f.pow(x, y);
    let g = f.sum(&[s, q, er, ab, an, pw]);
    let gx = f.partial(g, 0);
    let gy = f.partial(g, 1);
    let gxx = f.partial(gx, 0);
    let gxy = f.partial(gx, 1);
    let w = vec![1.; f.nodes.len()];
    for p in [[0.7, 1.3, 0.], [1.9, 0.4, 0.], [1.2, 2.2, 0.]] {
        let v = f.eval_grad(&at(p, &[], &[], &w));
        let (_, grad) = v[g];
        assert!((v[gx].0 - grad[0]).abs() < 1e-9 && (v[gy].0 - grad[1]).abs() < 1e-9);
        // The second derivatives are the first's own gradients, and they commute.
        assert!((v[gxx].0 - v[gx].1[0]).abs() < 1e-9);
        assert!(
            (v[gxy].0 - v[gy].1[0]).abs() < 1e-8,
            "{} {}",
            v[gxy].0,
            v[gy].1[0]
        );
    }
    assert_eq!(f.show(gx).chars().next(), Some('∂'));
    assert_eq!(f.check_units(), Ok(()));
}

#[test]
fn a_grid_spreads_heat_to_its_four_neighbours_and_its_middle_settles_to_their_mean() {
    // u_t = u(i+1, j) + u(i−1, j) + u(i, j+1) + u(i, j−1) − 4u on a 5 by 5 grid whose edge
    // pieces are held at their column: the steady state is harmonic, each inner piece the mean
    // of its four neighbours, and with edges linear in the column, the middle is its column.
    let (w, h) = (5, 5);
    let mut f = Form::new();
    f.grid(w, h);
    let (i, j) = (f.place(0), f.place(1));
    let u = f.integral(None);
    f.name(u, "u");
    let ns: Vec<usize> = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .map(|&(dx, dy)| f.beside(u, dx, dy, "u(beside)"))
        .collect();
    let s = f.sum(&ns);
    let four = f.c(4.);
    let fu = f.product(&[four, u]);
    let lap = f.difference(s, fu);
    // Edges: pulled hard toward their column.
    let one = f.c(1.);
    let edge = |f: &mut Form, x: usize, n: usize| {
        let (lo, hi) = (f.c(1.5), f.c(n as f64 - 0.5));
        let a = f.less(x, lo);
        let b = f.less(hi, x);
        f.sum(&[a, b])
    };
    let ei = edge(&mut f, i, w);
    let ej = edge(&mut f, j, h);
    let on_edge = f.sum(&[ei, ej]);
    let half = f.c(0.5);
    let inner = f.less(on_edge, half);
    let pull = f.difference(i, u);
    let k = f.c(50.);
    let kp = f.product(&[k, pull]);
    let outer = f.difference(one, inner);
    let a = f.product(&[inner, lap]);
    let b = f.product(&[outer, kp]);
    let rate = f.sum(&[a, b]);
    f.feed(u, rate);
    assert_eq!(f.check(), Ok(()));
    assert_eq!(f.show(ns[2]), "u(i, j + 1)");
    assert_eq!(f.show(ns[1]), "u(i − 1, j)");
    let mut run = Run::new(f, &[], crate::step!(1e-2));
    for _ in 0..400 {
        run.step(crate::dt!(0.05));
    }
    // The middle piece (column 3, row 3) is the mean of its neighbours: its column, 3.
    let middle = run.piece_value(u, 2 * w + 2);
    assert!((middle - 3.).abs() < 1e-3, "{middle}");
    let left = run.piece_value(u, 2 * w + 1);
    assert!((left - 2.).abs() < 1e-3, "{left}");
}

#[test]
fn the_discrete_fourier_transform_finds_the_frequency_a_sequence_turns_at() {
    // x(k) = a·cos(2π·3·(k − 1)/N) + b·sin(2π·5·(k − 1)/N), N = 16: X(3) = aN/2, X(5) = −i·bN/2,
    // every other X(m) for m < N/2 nothing.
    let (a, b, big_n) = (1.5, 0.7, 16.);
    let mut f = Form::new();
    let k = f.index();
    let one = f.c(1.);
    let k1 = f.difference(k, one);
    let n = f.c(big_n);
    let tau = f.c(std::f64::consts::TAU);
    let wave = |f: &mut Form, freq: f64| {
        let fr = f.c(freq);
        let top = f.product(&[tau, fr, k1]);
        f.quotient(top, n)
    };
    let p3 = wave(&mut f, 3.);
    let p5 = wave(&mut f, 5.);
    let (ca, cb) = (f.c(a), f.c(b));
    let c3 = f.cos(p3);
    let s5 = f.sin(p5);
    let t1 = f.product(&[ca, c3]);
    let t2 = f.product(&[cb, s5]);
    let x = f.sum(&[t1, t2]);
    let m = f.param(0, "m");
    let [re, im, z] = f.transform(x, n, m);
    for mv in 0..8 {
        let w = vec![1.; f.nodes.len()];
        let v = f.eval(&at([0.; 3], &[f64::from(mv)], &[], &w));
        let (want_re, want_im) = match mv {
            3 => (a * big_n / 2., 0.),
            5 => (0., -b * big_n / 2.),
            _ => (0., 0.),
        };
        assert!(
            (v[re] - want_re).abs() < 1e-9 && (v[im] - want_im).abs() < 1e-9,
            "m {mv}: {} {}",
            v[re],
            v[im]
        );
        assert!((v[z] - want_re.hypot(want_im)).abs() < 1e-9);
    }
}

#[test]
fn a_value_elsewhere_is_what_the_whole_form_gives_there() {
    // A field of the axes with an integral in it: its value at other points, read from what
    // it is made of alone, against the whole form evaluated there.
    let mut f = Form::new();
    let (x, y) = (f.axis(0), f.axis(1));
    let s = f.sin(x);
    let xy = f.product(&[s, y]);
    let zero = f.c(0.);
    let sq = f.square(x);
    let area = f.definite(sq, 0, zero, y);
    let k = f.index();
    let term = f.product(&[k, x]);
    let three = f.c(3.);
    let sum = f.series(three, term);
    let top = f.sum(&[xy, area, sum]);
    let run = Run::new(f, &[], crate::step!(1e-3));
    for p in [[0.3, 1.2, 0.], [-2., 0.5, 0.], [1.1, -0.7, 0.]] {
        let w = vec![1.; run.form.nodes.len()];
        let whole = run.form.eval(&at(p, &[], &[], &w))[top];
        assert!((run.value_at(top, p) - whole).abs() < 1e-12);
    }
}

#[test]
fn an_integral_over_a_named_coordinate_is_written_with_its_name() {
    let mut f = Form::new();
    let t = f.axis(1);
    f.name(t, "t");
    let x = f.param(0, "x");
    let zero = f.c(0.);
    let sq = f.square(t);
    let area = f.definite(sq, 1, zero, x);
    assert_eq!(f.show(area), "∫0..x t² dt");
}

/// A series' running term and an iterate's last step vary as the run goes, so a part marked on
/// them is not "a node of fixed numbers"; a node of numbers alone is.
#[test]
fn a_series_index_and_an_iterates_step_are_not_fixed_numbers() {
    let mut f = Form::new();
    let tenth = f.c(0.1);
    let k = f.index();
    let place = f.pow(tenth, k);
    let x = f.prev("x");
    let one = f.c(1.);
    let step = f.op(Op::Sum, &[x, one]);
    let fixed = f.pow(tenth, one);
    assert!(!f.is_constant(place));
    assert!(!f.is_constant(step));
    assert!(f.is_constant(fixed));
}

/// A node joined to a part is that part: one switch, and taking it away takes both nodes away.
#[test]
fn a_joined_node_goes_with_its_part() {
    let mut f = Form::new();
    let t = f.t();
    let x = f.op(Op::Sin, &[t]);
    let y = f.op(Op::Cos, &[t]);
    f.mark(x, "the turn", 0., None);
    f.join(y, x);
    let sum = f.op(Op::Sum, &[x, y]);
    f.root = sum;
    assert_eq!(f.parts(), vec![x]);
    let mut run = Run::new(f, &[], crate::step!(0.01));
    let on = run.values().get(sum).copied().unwrap_or(f64::NAN);
    run.weigh(0, 0.);
    let off = run.values().get(sum).copied().unwrap_or(f64::NAN);
    assert!(on.abs() > 0.1, "{on}");
    assert_eq!(off, 0.);
}

/// A node marked as a lens's part is evaluated wrong while the gate asks that lens's law
/// wrong, and right otherwise: the form's part is proven the way a called law is.
#[test]
fn a_part_marked_as_a_lens_is_wrong_while_its_law_is_asked_wrong() {
    let mut f = Form::new();
    let t = f.op(Op::Const(0.7), &[]);
    let x = f.op(Op::Sin, &[t]);
    f.mark(x, "the sine", 0., Some("fixture-sine"));
    let two = f.op(Op::Const(2.), &[]);
    let root = f.op(Op::Quotient, &[two, x]);
    f.root = root;
    let value = || {
        f.eval(&at([0.; 3], &[], &[], &[]))
            .get(root)
            .copied()
            .unwrap_or(f64::NAN)
    };
    let right = value();
    assert!((right - 2. / 0.7f64.sin()).abs() < 1e-12);
    let wrong = crate::law::wrong("fixture-sine", value);
    assert!(
        (wrong - right / crate::law::WRONG_BY).abs() < 1e-12,
        "{wrong}"
    );
    assert_eq!(crate::law::wrong("another", value), right);
}

#[test]
fn the_cards_a_formula_reads_are_found_once_however_often_its_parts_are_shared() {
    // Thirty rounds of x ← x + x·x, none named: each round reads the last three times, so a
    // walk that does not remember what it passed takes 3³⁰ steps.
    let mut f = Form::new();
    let a = f.param(0, "a");
    f.name(a, "a");
    let mut x = a;
    for _ in 0..30 {
        let xx = f.product(&[x, x]);
        x = f.sum(&[x, xx]);
    }
    f.name(x, "x");
    f.root = x;
    let mut out = Vec::new();
    super::board::feeders(&f, x, &mut out);
    assert!(out.is_empty(), "{out:?}");
}

/// A part made by `Build::part` is marked where `part` is called, each call its own place (the
/// gate knows a law's entry points by where their marks are made).
#[test]
fn a_part_is_marked_where_part_is_called() {
    let b = Build::<crate::units::Pure>::new();
    let first = b.part("power", "first", 1., || b.square(b.number(2.))).id;
    let second = b.part("power", "second", 1., || b.square(b.number(3.))).id;
    let f = b.finish();
    let at = |i: usize| f.nodes.get(i).and_then(|n| n.part).map(|p| p.at);
    let (Some(a), Some(c)) = (at(first), at(second)) else {
        panic!("both are marked")
    };
    assert_eq!(a.file(), file!(), "marked in the file that calls part");
    assert_eq!(c.line(), a.line() + 1, "each call its own place");
}

/// A run that builds up is not judged before its clock has moved: a step of no time (a paused
/// frame) leaves its rows waiting; the first step that moves it measures.
#[test]
fn a_step_of_no_time_measures_nothing() {
    use crate::Model;
    fn grows() -> Form {
        let mut f = Form::new();
        let x = f.integral(None);
        let rate = f.op(Op::Const(1.), &[]);
        f.feed(x, rate);
        f.name(x, "x");
        f.root = x;
        f
    }
    static GROWS: Spec = Spec::new(
        grows,
        |run| vec![crate::Observable::bare("x", run.get("x")).scored(run.t())],
        |_, _| {},
        |_| {
            crate::kit::LawPlot::new(crate::Axis::new("", 0., 1.), crate::Axis::new("", 0., 1.))
                .done()
        },
        |_| Vec::new(),
    );
    let mut m = Algebra::new(&GROWS, &[]);
    let waiting = |m: &Algebra| m.observables().iter().all(crate::Observable::is_waiting);
    assert!(waiting(&m));
    m.step(crate::dt!(0.));
    assert!(waiting(&m), "a step of no time measured");
    // A step shorter than the integrator's own moves no time either: kept for later.
    m.step(crate::dt!(1e-9));
    assert!(waiting(&m), "a step shorter than the integrator's measured");
    m.step(crate::dt!(0.1));
    assert!(!waiting(&m));
}

/// X1: a frame of a time that is not a finite span of none or more is no step: none can be
/// made, so it neither moves the clock of a run with no integrals nor lets its rows be judged;
/// the next frame of a time measures. A step scaled by a pace that makes it none is none.
#[test]
fn a_frame_of_no_number_measures_nothing() {
    use crate::Model;
    fn draws() -> Form {
        let mut f = Form::new();
        let u = f.draw(None, "u");
        f.root = u;
        f
    }
    static DRAWS: Spec = Spec::new(
        draws,
        |run| vec![crate::Observable::bare("u", run.get("u")).scored(0.5)],
        |_, _| {},
        |_| {
            crate::kit::LawPlot::new(crate::Axis::new("", 0., 1.), crate::Axis::new("", 0., 1.))
                .done()
        },
        |_| Vec::new(),
    );
    let mut m = Algebra::new(&DRAWS, &[]);
    let waiting = |m: &Algebra| m.observables().iter().all(crate::Observable::is_waiting);
    for bad in [f64::NAN, f64::INFINITY, -1.] {
        if let Some(dt) = crate::Dt::new(bad) {
            m.step(dt);
        }
    }
    assert!(waiting(&m), "a frame of no number measured");
    assert_eq!(m.run.t(), 0., "the clock moved");
    m.step(crate::dt!(0.1));
    assert!(m.run.t().is_finite() && m.run.t() > 0., "{}", m.run.t());
    assert!(!waiting(&m));
    let mut run = Run::new(draws(), &[], crate::step!(0.01));
    for pace in [f64::NAN, f64::INFINITY, -1.] {
        run.step(crate::dt!(0.1) * pace);
    }
    assert_eq!(run.t(), 0., "the run's clock moved");
}

/// `Run::set` with new parameters starts the run again at them: its clock at zero and its
/// state from the new start, with no holder's help; the same parameters change nothing.
#[test]
fn a_run_set_anew_starts_again_at_its_new_parameters() {
    let mut f = Form::new();
    let x0 = f.param(0, "x0");
    let x = f.integral(Some(x0));
    let rate = f.op(Op::Const(1.), &[]);
    f.feed(x, rate);
    f.name(x, "x");
    f.root = x;
    let mut run = Run::new(f, &[2.], crate::step!(0.01));
    run.step(crate::dt!(0.5));
    assert!(!run.set(&[2.]), "the same parameters changed something");
    assert!(run.t() > 0.4);
    assert!(run.set(&[5.]));
    assert_eq!(run.t(), 0.);
    assert!((run.get("x") - 5.).abs() < 1e-12, "{}", run.get("x"));
}

/// Y5, by the range of a time: a run's clock of the largest steps stays a number, as a run
/// with no integrals keeps its clock by itself.
#[test]
fn a_run_clock_of_the_largest_steps_stays_finite() {
    let mut f = Form::new();
    let u = f.op(Op::Const(1.), &[]);
    f.root = u;
    let mut run = Run::new(f, &[], crate::step!(0.01));
    run.step(crate::tests::largest(crate::Dt::new));
    run.step(crate::tests::largest(crate::Dt::new));
    assert!(run.t().is_finite(), "{}", run.t());
}

/// A part's weight of no number is none (the part taken away), never a value of no number.
#[test]
fn a_weight_of_no_number_is_none() {
    let a = 0.3;
    let mut run = Run::new(oscillator(a, 2.), &[], crate::step!(1e-3));
    run.weigh(0, f64::NAN);
    run.step(crate::dt!(5.));
    assert!((run.value(run.form.root) - a).abs() < 1e-12);
}
