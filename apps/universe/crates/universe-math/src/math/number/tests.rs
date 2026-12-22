//! The rung's laws, each against its closed form computed apart (that every slider visibly
//! changes what is seen is `universe::sliders`'s test, over every lens).
use super::*;
use crate::Model;
use crate::math::{LINEAR, QUADRATIC};

/// A lens of the rung at `values`, run `seconds` of the viewer's time.
fn ran(lens: &Lens, values: &[f64], seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    m.set(values);
    for _ in 0..(seconds * 60.) as usize {
        m.step(crate::dt!(1. / 60.));
    }
    m
}

/// A lens of the rung at its start with its part named `part` taken away, run `seconds`.
fn without(lens: &Lens, part: &str, seconds: f64) -> Box<dyn Model> {
    let mut m = lens.start(1);
    let at = m.algebra().map_or(Vec::new(), |a| {
        let form = &a.run.form;
        form.parts()
            .iter()
            .enumerate()
            .filter(|(_, i)| {
                form.nodes
                    .get(**i)
                    .and_then(|n| n.part)
                    .is_some_and(|p| p.name == part)
            })
            .map(|(k, _)| k)
            .collect()
    });
    assert!(!at.is_empty(), "{}: no part {part}", lens.key);
    for k in at {
        m.switch(k, false);
    }
    for _ in 0..(seconds * 60.) as usize {
        m.step(crate::dt!(1. / 60.));
    }
    m
}

fn get(m: &dyn Model, name: &str) -> f64 {
    m.algebra().map_or(f64::NAN, |a| a.run.get(name))
}

#[test]
fn each_operation_built_from_the_one_beneath_reaches_its_closed_form() {
    for to in 1..=20 {
        let m = ran(&COUNTING, &[f64::from(to)], 12.);
        assert_eq!(get(m.as_ref(), "count"), f64::from(to));
    }
    for a in 0..=10 {
        for b in 1..=10 {
            let (a, b) = (f64::from(a), f64::from(b));
            assert_eq!(get(ran(&ADDITION, &[a, b], 6.).as_ref(), "sum"), a + b);
            if a >= 1. {
                let m = ran(&MULTIPLICATION, &[a, b], 6.);
                assert_eq!(get(m.as_ref(), "total"), a * b);
            }
            let m = ran(&NEGATIVES, &[a, b + 5.], 8.);
            assert_eq!(get(m.as_ref(), "where"), a - b - 5.);
        }
    }
    for b in 2..=4 {
        for e in 1..=5 {
            let m = ran(&POWER, &[f64::from(b), f64::from(e)], 16.);
            assert_eq!(get(m.as_ref(), "b to the n"), f64::from(b).powi(e));
        }
    }
    for q in 1..=12 {
        for p in 1..=24 {
            let m = ran(&FRACTIONS, &[f64::from(q), f64::from(p)], 13.);
            let v = get(m.as_ref(), "taken");
            assert!(
                (v - f64::from(p) / f64::from(q)).abs() < 1e-12,
                "{p}/{q}: {v}"
            );
            // q parts of 1/q make one whole.
            let whole = ran(&FRACTIONS, &[f64::from(q), f64::from(q)], 7.);
            assert!((get(whole.as_ref(), "taken") - 1.).abs() < 1e-12);
        }
    }
}

#[test]
fn the_linear_answer_satisfies_the_equation_and_the_roots_satisfy_vieta() {
    for &a in &[0.5, 1., 2.5, 5.] {
        for &b in &[-5., -1., 0., 3.] {
            for &c in &[-10., 0., 4., 10.] {
                let m = ran(&LINEAR, &[a, b, c], 0.1);
                let x = get(m.as_ref(), "answer");
                assert!((a * x + b - c).abs() < 1e-12);
            }
        }
    }
    for &a in &[0.25, 1., 2.] {
        for &b in &[-3., 0., 1., 3.] {
            for &c in &[-5., -2., -0.5] {
                let m = ran(&QUADRATIC, &[a, b, c], 0.1);
                let (x1, x2) = (get(m.as_ref(), "x₁"), get(m.as_ref(), "x₂"));
                assert!(x1 < x2);
                for x in [x1, x2] {
                    assert!((a * x * x + b * x + c).abs() < 1e-9);
                }
                assert!((x1 + x2 + b / a).abs() < 1e-9);
                assert!((x1 * x2 - c / a).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn taking_the_lower_operation_away_breaks_the_closed_form() {
    let m = without(&COUNTING, "one more", 10.);
    assert_eq!(get(m.as_ref(), "count"), 0.);
    // Without counting on, adding again adds nothing.
    let m = without(&MULTIPLICATION, "counted on", 10.);
    assert_eq!(get(m.as_ref(), "total"), 0.);
    // Without one more, every step of counting on lands on 0.
    let m = without(&ADDITION, "one more", 10.);
    assert_eq!(get(m.as_ref(), "sum"), 0.);
    // Without adding again, each power step is 0.
    let m = without(&POWER, "added again", 10.);
    assert_eq!(get(m.as_ref(), "b to the n"), 0.);
    let mut m = LINEAR.start(1);
    m.switch(1, false);
    m.step(crate::dt!(0.1));
    // Without dividing by a the answer is c − b: a·(c − b) + b misses c.
    let x = get(m.as_ref(), "answer");
    assert_eq!(x, 9. - 3.);
}

#[test]
fn order_decimals_and_ratio_reach_their_closed_forms() {
    for a in -8..=8 {
        for b in -8..=8 {
            let (a, b) = (f64::from(a), f64::from(b));
            let m = ran(&ORDER, &[a, b], 0.1);
            assert_eq!(get(m.as_ref(), "|b − a|"), (b - a).abs());
            assert_eq!(get(m.as_ref(), "|a|"), a.abs());
            assert_eq!(get(m.as_ref(), "a < b"), f64::from(u8::from(a < b)));
            // The size of a product is the product of the sizes.
            assert_eq!(
                (a * b).abs(),
                get(m.as_ref(), "|a|") * get(m.as_ref(), "|b|")
            );
        }
    }
    for digits in [
        [3., 1., 4., 2.],
        [0., 0., 0., 9.],
        [9., 9., 9., 9.],
        [7., 0., 5., 0.],
    ] {
        let m = ran(&DECIMALS, &digits, 6.);
        let [w, d1, d2, d3] = digits;
        // The digits read as one whole number of thousandths.
        let thousandths = w * 1000. + d1 * 100. + d2 * 10. + d3;
        let v = get(m.as_ref(), "the number");
        assert!((v * 1000. - thousandths).abs() < 1e-9, "{digits:?}: {v}");
        assert_eq!(get(m.as_ref(), "n"), 3.);
    }
    for a in 1..=6 {
        for b in 1..=6 {
            for g in 1..=6 {
                let (a, b, g) = (f64::from(a), f64::from(b), f64::from(g));
                let m = ran(&RATIO, &[a, b, g], 14.);
                let (first, second) = (
                    get(m.as_ref(), "first in all"),
                    get(m.as_ref(), "second in all"),
                );
                assert_eq!(first, g * a);
                // In proportion: second over first is b over a, crosswise first·b = second·a.
                assert!((second * a - first * b).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn taking_the_step_the_place_or_the_ratio_away_breaks_them() {
    // Without the opposite of a the distance from −3 to 5 reads |5|, not 8.
    let m = without(&ORDER, "the opposite", 0.1);
    assert_eq!(get(m.as_ref(), "|b − a|"), 5.);
    // Without one part of each place each digit is worth itself: 3 + 1 + 4 + 2.
    let m = without(&DECIMALS, "one part", 6.);
    assert_eq!(get(m.as_ref(), "the number"), 10.);
    // Without the places' powers of ten each digit is worth itself: 3 + 1 + 4 + 2.
    let m = without(&DECIMALS, "multiplied again", 6.);
    assert_eq!(get(m.as_ref(), "the number"), 10.);
    // Without b parts of 1/a the second is never taken: 0, not 12.
    let m = without(&RATIO, "parts taken", 10.);
    assert_eq!(get(m.as_ref(), "second in all"), 0.);
}

#[test]
fn the_steps_close_in_on_their_real_number_and_the_root_undoes_its_power() {
    for c in 1..=6 {
        let c = f64::from(c);
        let m = ran(&REAL_NUMBERS, &[c, 14.], 8.);
        // x = 1 + c/x at the end: x² − x − c = 0, its positive root.
        let end = (1. + (1. + 4. * c).sqrt()) / 2.;
        let x = get(m.as_ref(), "x");
        assert!((x - end).abs() < 0.02 * end, "c = {c}: {x} against {end}");
        // Each step's interval holds the end, and narrows.
        let w = get(m.as_ref(), "|x(n+1) − x(n)|");
        assert!((x - end).abs() <= w, "c = {c}");
    }
    for s in [2., 7., 10., 33.3, 60.] {
        for p in [2., 3.] {
            let m = ran(&ROOTS, &[s, p, 8.], 10.);
            let r = get(m.as_ref(), "r");
            assert!((r.powf(p) / s - 1.).abs() < 1e-9, "{s}, {p}: {r}");
            assert!((r - s.powf(1. / p)).abs() < 1e-9);
        }
    }
}

#[test]
fn taking_the_one_added_or_the_last_side_away_breaks_them() {
    // Without the one added, x = 1/x from 1 stays at 1, never near the golden 1.618….
    let m = without(&REAL_NUMBERS, "the one added", 10.);
    assert_eq!(get(m.as_ref(), "x"), 1.);
    // Without the last side every step shrinks x by half: far below √10.
    let m = without(&ROOTS, "the last side, a/x(k)^(n−1)", 10.);
    assert!(get(m.as_ref(), "r") < 1.);
}

#[test]
fn division_primes_and_the_common_divisor_reach_their_whole_answers() {
    for a in 1..=40u32 {
        for b in 1..=9u32 {
            let m = ran(&DIVISION, &[f64::from(a), f64::from(b)], 25.);
            assert_eq!(get(m.as_ref(), "q"), f64::from(a / b));
            assert_eq!(get(m.as_ref(), "r"), f64::from(a % b));
            // Every group taken away: what is left is the remainder.
            assert_eq!(get(m.as_ref(), "left"), f64::from(a % b), "{a} {b}");
        }
    }
    for n in 2..=60u32 {
        let m = ran(&PRIMES, &[f64::from(n)], 0.1);
        let smallest = (2..=n).find(|d| n.is_multiple_of(*d)).unwrap_or(n);
        assert_eq!(
            get(m.as_ref(), "smallest factor"),
            f64::from(smallest),
            "{n}"
        );
        assert_eq!(get(m.as_ref(), "prime"), f64::from(u8::from(smallest == n)));
    }
    for a in 1..=60u32 {
        for b in [1u32, 7, 12, 24, 35, 60] {
            let m = ran(&COMMON_DIVISOR, &[f64::from(a), f64::from(b)], 0.1);
            let g = get(m.as_ref(), "greatest common divisor");
            // It divides both, and a over it and b over it share no factor but 1.
            let (x, y) = (f64::from(a) / g, f64::from(b) / g);
            assert!(x.fract() == 0. && y.fract() == 0., "{a} {b} {g}");
            assert!(
                (2..=60u32).all(|d| !(x as u32).is_multiple_of(d) || !(y as u32).is_multiple_of(d))
            );
        }
    }
}

#[test]
fn taking_away_the_group_or_the_remainder_breaks_them() {
    // Without the group's opposite nothing is taken away: all 23 are left, not 3.
    let m = without(&DIVISION, "the opposite", 10.);
    assert_eq!(get(m.as_ref(), "left"), 23.);
    // Without the remainder the trying never moves past 2: 46 = 2·23, but 23's smallest
    // factor reads 2, and the factors found stop at 2.
    let m = without(&PRIMES, "what is left", 0.1);
    let factors = m
        .observables()
        .iter()
        .find(|o| o.name() == "the factors multiplied")
        .map(|o| o.value());
    assert_eq!(factors, Some(2.));
    // Without any remainder every d divides: the divisor is the smaller number, 24, not 6.
    let m = without(&COMMON_DIVISOR, "what is left", 0.1);
    assert_eq!(get(m.as_ref(), "greatest common divisor"), 24.);
}

/// Before any group is taken both totals are 0, so the first's share of the whole is 0/0: no
/// share is shown. By hand at a = 2, b = 3 the share a group holds is 2/(2 + 3) = 0.4, which
/// a share of the whole must not show at zero groups. Once groups are taken, the share of
/// the totals is the share of a group: 4 groups hold 8 and 12, and 8/20 = 0.4.
#[test]
fn the_share_of_the_whole_is_read_from_the_totals_once_there_are_any() {
    let m = RATIO.start(1);
    let rows = m.observables();
    let first = rows.iter().find(|o| o.name() == "first in all");
    assert_eq!(first.map(|o| o.value()), Some(0.));
    assert!(
        !rows
            .iter()
            .any(|o| o.name() == "first's share of the whole"),
        "a share of a whole of nothing is shown"
    );
    let m = ran(&RATIO, &[2., 3., 4.], 14.);
    let rows = m.observables();
    let share = rows
        .iter()
        .find(|o| o.name() == "first's share of the whole")
        .map(|o| (o.value(), o.predicted()));
    assert_eq!(share, Some((8. / 20., Some(0.4))));
}

/// Each law the rung offers as a law called gives its closed form, and asked wrong by the
/// gate it is wrong by the gate's factor, through its own key only.
#[test]
fn each_law_called_gives_its_closed_form_and_answers_wrong_when_asked() {
    type Called = (&'static str, fn() -> f64, f64);
    let laws: [Called; 9] = [
        ("counting", || count_up(5), 5.),
        ("addition", || counted_on(3., 4), 7.),
        ("multiplication", || times_of(3, 4), 12.),
        ("negatives", || negative(3.), -3.),
        ("fractions", || parts_taken(3, 4.), 0.75),
        ("division", || divided(23, 5).1, 3.),
        ("division", || floor(2.5), 2.),
        ("decimals", || to_places(5.43219, 3), 5.432),
        (
            "real-numbers",
            || closes_in(&[1., 1.9, 2. - 1e-12], &[3., 2.1, 2. + 1e-12]).unwrap_or(0.),
            2.,
        ),
    ];
    for (key, f, closed) in laws {
        let right = f();
        assert!((right - closed).abs() < 1e-6, "{key}: {right}");
        let wrong = crate::law::wrong(key, f);
        assert!(
            (wrong - right * crate::law::WRONG_BY).abs() < 1e-6,
            "{key}: asked wrong gives {wrong}"
        );
    }
    assert_eq!(divided(23, 5), (4., 3.));
    // Brackets that do not nest, or stay wide, close on no number.
    assert_eq!(closes_in(&[1., 0.5], &[3., 2.]), None);
    assert_eq!(closes_in(&[1., 1.5], &[3., 2.5]), None);
    assert_eq!(divided(-7, 3), (-3., 2.));
}

/// The whole-number laws widened to real quantities: on whole numbers each gives what the
/// lens teaches (counting on, adding again, parts taken, steps back); on reals of any one
/// dimension it gives the sum, product, quotient and opposite; asked wrong, each is wrong
/// through its own key only.
#[test]
fn the_number_laws_run_on_real_quantities_and_agree_with_counting_on_whole_numbers() {
    use crate::units::{Pure, Q};
    type Called = (&'static str, fn() -> f64, f64);
    fn q(v: f64) -> Q<Pure> {
        Q::new(v)
    }
    for a in 0..6u32 {
        for k in 1..6u32 {
            let (af, kf) = (f64::from(a), f64::from(k));
            assert_eq!(plus(q(af), q(kf)).value(), counted_on(af, k));
            assert_eq!(product(q(af), q(kf)).value(), times_of(a, k));
            assert!((fraction(q(af), q(kf)).value() - parts_taken(a, kf)).abs() < 1e-12);
            assert_eq!(negative(q(af)).value(), -af);
        }
    }
    let laws: [Called; 4] = [
        ("addition", || plus(q(1.25), q(-0.5)).value(), 0.75),
        ("multiplication", || product(q(1.5), q(-2.5)).value(), -3.75),
        ("fractions", || fraction(q(1.), q(0.4)).value(), 2.5),
        ("negatives", || negative(q(0.3)).value(), -0.3),
    ];
    for (key, f, closed) in laws {
        assert!((f() - closed).abs() < 1e-12, "{key}: {}", f());
        let wrong = crate::law::wrong(key, f);
        assert!(
            (wrong - closed * crate::law::WRONG_BY).abs() < 1e-12,
            "{key}: {wrong}"
        );
        assert!(
            (crate::law::wrong("another", f) - closed).abs() < 1e-12,
            "{key}"
        );
    }
}

/// No row of the number, algebra, functions, trigonometry, calculus, series and differential
/// lenses is red at its defaults: a count, a sum, a polygon or an approach still being made is
/// not yet measured (shown waiting, its law beside it); a method is scored against its own
/// steps, a law against the law; once made, each agrees. Every frame of each lens's first
/// 25 s, as it opens.
#[test]
fn no_row_is_red_at_its_defaults() {
    let mut red = std::collections::BTreeMap::new();
    for l in [
        crate::math::number::LENSES,
        crate::math::algebra::LENSES,
        crate::math::functions::LENSES,
        crate::math::trigonometry::LENSES,
        crate::math::calculus::LENSES,
        crate::math::series::LENSES,
        crate::math::differential::LENSES,
    ]
    .into_iter()
    .flatten()
    {
        let mut m = l.start(1);
        for frame in 0..600 {
            if frame % 5 == 0 {
                for o in m.observables() {
                    if o.off().is_some_and(|off| off > 0.05) {
                        red.entry((l.key, o.name())).or_insert(frame);
                    }
                }
            }
            m.step(crate::dt!(1. / 60.));
        }
    }
    assert!(red.is_empty(), "first red frame: {red:#?}");
}

/// After its fewest steps a lens's value is what those steps make, not the number they close in
/// on: at the steps slider's least (real numbers' 2, roots' 1, circle's 0 doublings) every
/// scored row agrees, 15 s in.
#[test]
fn a_value_after_few_steps_is_the_steps_not_the_limit() {
    let mut red = Vec::new();
    for (l, slider) in [
        (&REAL_NUMBERS, 1),
        (&ROOTS, 2),
        (&crate::math::trigonometry::CIRCLE, 1),
    ] {
        let mut v: Vec<f64> = l.params.iter().map(|p| p.start()).collect();
        if let (Some(x), Some(p)) = (v.get_mut(slider), l.params.get(slider)) {
            *x = p.min();
        }
        let m = ran(l, &v, 15.);
        for o in m.observables() {
            if o.off().is_some_and(|off| off > 0.05) {
                red.push(format!(
                    "{}: {} {} against {:?}",
                    l.key,
                    o.name(),
                    o.value(),
                    o.predicted()
                ));
            }
        }
    }
    assert!(red.is_empty(), "{red:#?}");
}
