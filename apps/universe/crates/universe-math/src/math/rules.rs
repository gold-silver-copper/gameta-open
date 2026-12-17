//! The facts of mathematics the symbolic core rewrites with, as data: each rule lives at the
//! rung (the lens of mathematics) where it is first true of what that lens shows, and every
//! one is checked by sampled equality and by units (`crate::sym::check_rule`).

use crate::sym::{Rule, When};

const X: &[When] = &[When::Symbol("x")];
const X_C: &[When] = &[When::Symbol("x"), When::FreeOf("c", "x")];
const WHOLE_MN: &[When] = &[When::Whole("m"), When::Whole("n")];

/// Every rule of mathematics: those here, then each branch's own, in the spine's order. A
/// writer adds a rule to its branch's `RULES`, at the lens where it is first true.
pub fn all() -> &'static [Rule] {
    static ALL: std::sync::OnceLock<Vec<Rule>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        [
            RULES,
            super::number::RULES,
            super::algebra::RULES,
            super::functions::RULES,
            super::trigonometry::RULES,
            super::calculus::RULES,
            super::series::RULES,
            super::linear::RULES,
            super::differential::RULES,
            super::probability::RULES,
            super::statistics::RULES,
            super::networks::RULES,
            super::vector_calculus::RULES,
            super::fourier_pde::RULES,
        ]
        .concat()
    })
}

/// Every rule, by rung: sums (addition), products over sums (multiplication), taking away
/// (negatives), powers (power), square roots (the quadratic), the exponential (growth), the
/// logarithm, the sine, the integral (accumulation), the derivative (small-step).
pub static RULES: &[Rule] = &[
    // Sums: counting on in any order.
    Rule::eq("a + b = b + a", "addition", "(+ ?a ?b)", "(+ ?b ?a)"),
    Rule::eq(
        "(a + b) + c = a + (b + c)",
        "addition",
        "(+ (+ ?a ?b) ?c)",
        "(+ ?a (+ ?b ?c))",
    ),
    Rule::to("a + 0 = a", "addition", "(+ ?a 0)", "?a"),
    // Products, and a product over a sum.
    Rule::eq("a·b = b·a", "multiplication", "(* ?a ?b)", "(* ?b ?a)"),
    Rule::eq(
        "(a·b)·c = a·(b·c)",
        "multiplication",
        "(* (* ?a ?b) ?c)",
        "(* ?a (* ?b ?c))",
    ),
    Rule::to("1·a = a", "multiplication", "(* 1 ?a)", "?a"),
    Rule::to("0·a = 0", "multiplication", "(* 0 ?a)", "0"),
    Rule::eq(
        "a·(b + c) = a·b + a·c",
        "multiplication",
        "(* ?a (+ ?b ?c))",
        "(+ (* ?a ?b) (* ?a ?c))",
    ),
    Rule::eq("a + a = 2·a", "multiplication", "(+ ?a ?a)", "(* 2 ?a)"),
    Rule::to(
        "a + n·a = (1 + n)·a",
        "multiplication",
        "(+ ?a (* ?n ?a))",
        "(* (+ 1 ?n) ?a)",
    )
    .when(&[When::Number("n")]),
    Rule::to("a − a = 0", "negatives", "(+ ?a (* -1 ?a))", "0"),
    // Powers.
    Rule::eq("a·a = a²", "power", "(* ?a ?a)", "(^ ?a 2)"),
    Rule::to("a¹ = a", "power", "(^ ?a 1)", "?a"),
    Rule::to("a⁰ = 1", "power", "(^ ?a 0)", "1").when(&[When::NotZero("a")]),
    Rule::eq(
        "aᵐ·aⁿ = aᵐ⁺ⁿ",
        "power",
        "(* (^ ?a ?m) (^ ?a ?n))",
        "(^ ?a (+ ?m ?n))",
    )
    .when(WHOLE_MN),
    Rule::to(
        "a·aⁿ = aⁿ⁺¹",
        "power",
        "(* ?a (^ ?a ?n))",
        "(^ ?a (+ ?n 1))",
    )
    .when(&[When::Whole("n")]),
    Rule::eq(
        "(a·b)ⁿ = aⁿ·bⁿ",
        "power",
        "(^ (* ?a ?b) ?n)",
        "(* (^ ?a ?n) (^ ?b ?n))",
    )
    .when(&[When::Whole("n")]),
    Rule::eq(
        "(aᵐ)ⁿ = aᵐⁿ",
        "power",
        "(^ (^ ?a ?m) ?n)",
        "(^ ?a (* ?m ?n))",
    )
    .when(WHOLE_MN),
    Rule::to("√(a²) = a, a > 0", "roots", "(^ (^ ?a 2) 1/2)", "?a").when(&[When::Positive("a")]),
    Rule::to("(√a)² = a", "roots", "(^ (^ ?a 1/2) 2)", "?a"),
    Rule::to("√a·√a = a", "roots", "(* (^ ?a 1/2) (^ ?a 1/2))", "?a"),
    // The exponential.
    Rule::eq(
        "eᵃ·eᵇ = eᵃ⁺ᵇ",
        "exponential-function",
        "(* (exp ?a) (exp ?b))",
        "(exp (+ ?a ?b))",
    ),
    Rule::to("e⁰ = 1", "exponential-function", "(exp 0)", "1"),
    Rule::eq(
        "(eᵃ)ⁿ = eⁿᵃ",
        "exponent-laws",
        "(^ (exp ?a) ?n)",
        "(exp (* ?n ?a))",
    )
    .when(&[When::Whole("n")]),
    // The logarithm.
    Rule::to("ln eᵃ = a", "log-function", "(ln (exp ?a))", "?a"),
    Rule::to("ln 1 = 0", "log-function", "(ln 1)", "0"),
    Rule::to("e^(ln a) = a, a > 0", "log-function", "(exp (ln ?a))", "?a")
        .when(&[When::Positive("a")]),
    Rule::eq(
        "ln(a·b) = ln a + ln b, a, b > 0",
        "log-function",
        "(ln (* ?a ?b))",
        "(+ (ln ?a) (ln ?b))",
    )
    .when(&[When::Positive("a"), When::Positive("b")]),
    // The sine and cosine.
    Rule::to(
        "sin²a + cos²a = 1",
        "sine",
        "(+ (^ (sin ?a) 2) (^ (cos ?a) 2))",
        "1",
    ),
    Rule::to("sin 0 = 0", "sine", "(sin 0)", "0"),
    Rule::to("cos 0 = 1", "sine", "(cos 0)", "1"),
    Rule::eq(
        "sin(−a) = −sin a",
        "sine",
        "(sin (* -1 ?a))",
        "(* -1 (sin ?a))",
    ),
    Rule::to("cos(−a) = cos a", "sine", "(cos (* -1 ?a))", "(cos ?a)"),
    Rule::to(
        "sin(a + b) = sin a cos b + cos a sin b",
        "sine",
        "(sin (+ ?a ?b))",
        "(+ (* (sin ?a) (cos ?b)) (* (cos ?a) (sin ?b)))",
    ),
    Rule::to(
        "cos(a + b) = cos a cos b − sin a sin b",
        "sine",
        "(cos (+ ?a ?b))",
        "(+ (* (cos ?a) (cos ?b)) (* -1 (* (sin ?a) (sin ?b))))",
    ),
    // Antiderivatives: the table, each checked by its derivative.
    Rule::to("∫c dx = c·x", "accumulation", "(int ?x ?c)", "(* ?c ?x)").when(X_C),
    Rule::to(
        "∫x dx = x²/2",
        "accumulation",
        "(int ?x ?x)",
        "(* 1/2 (^ ?x 2))",
    )
    .when(X),
    Rule::to(
        "∫xⁿ dx = xⁿ⁺¹/(n + 1)",
        "antiderivatives",
        "(int ?x (^ ?x ?n))",
        "(* (^ (+ ?n 1) -1) (^ ?x (+ ?n 1)))",
    )
    .when(&[When::Symbol("x"), When::Whole("n"), When::Not("n", -1)]),
    Rule::to(
        "∫sin x dx = −cos x",
        "antiderivatives",
        "(int ?x (sin ?x))",
        "(* -1 (cos ?x))",
    )
    .when(X),
    Rule::to(
        "∫cos x dx = sin x",
        "antiderivatives",
        "(int ?x (cos ?x))",
        "(sin ?x)",
    )
    .when(X),
    Rule::to(
        "∫eˣ dx = eˣ",
        "antiderivatives",
        "(int ?x (exp ?x))",
        "(exp ?x)",
    )
    .when(X),
    Rule::to(
        "∫e^(c·x) dx = e^(c·x)/c",
        "antiderivatives",
        "(int ?x (exp (* ?c ?x)))",
        "(* (^ ?c -1) (exp (* ?c ?x)))",
    )
    .when(&[
        When::Symbol("x"),
        When::FreeOf("c", "x"),
        When::NotZero("c"),
    ]),
    Rule::to(
        "∫sin(c·x) dx = −cos(c·x)/c",
        "antiderivatives",
        "(int ?x (sin (* ?c ?x)))",
        "(* (* -1 (^ ?c -1)) (cos (* ?c ?x)))",
    )
    .when(&[
        When::Symbol("x"),
        When::FreeOf("c", "x"),
        When::NotZero("c"),
    ]),
    Rule::to(
        "∫cos(c·x) dx = sin(c·x)/c",
        "antiderivatives",
        "(int ?x (cos (* ?c ?x)))",
        "(* (^ ?c -1) (sin (* ?c ?x)))",
    )
    .when(&[
        When::Symbol("x"),
        When::FreeOf("c", "x"),
        When::NotZero("c"),
    ]),
    Rule::to(
        "∫(u + v) dx = ∫u dx + ∫v dx",
        "antiderivatives",
        "(int ?x (+ ?u ?v))",
        "(+ (int ?x ?u) (int ?x ?v))",
    )
    .when(X),
    Rule::to(
        "∫c·u dx = c·∫u dx",
        "antiderivatives",
        "(int ?x (* ?c ?u))",
        "(* ?c (int ?x ?u))",
    )
    .when(X_C),
    // The derivative.
    Rule::to("dx/dx = 1", "small-step", "(d ?x ?x)", "1").when(X),
    Rule::to("dc/dx = 0", "small-step", "(d ?x ?c)", "0").when(X_C),
    Rule::to(
        "d(u + v) = du + dv",
        "small-step",
        "(d ?x (+ ?u ?v))",
        "(+ (d ?x ?u) (d ?x ?v))",
    )
    .when(X),
    Rule::to(
        "d(c·u) = c·du",
        "small-step",
        "(d ?x (* ?c ?u))",
        "(* ?c (d ?x ?u))",
    )
    .when(X_C),
    Rule::to(
        "d(u·v) = du·v + u·dv",
        "derivative-rules",
        "(d ?x (* ?u ?v))",
        "(+ (* (d ?x ?u) ?v) (* ?u (d ?x ?v)))",
    )
    .when(X),
    Rule::to(
        "d(uⁿ) = n·uⁿ⁻¹·du",
        "derivative-rules",
        "(d ?x (^ ?u ?n))",
        "(* (* ?n (^ ?u (+ ?n -1))) (d ?x ?u))",
    )
    .when(&[When::Symbol("x"), When::Number("n")]),
    Rule::to(
        "d sin u = cos u·du",
        "trig-derivatives",
        "(d ?x (sin ?u))",
        "(* (cos ?u) (d ?x ?u))",
    )
    .when(X),
    Rule::to(
        "d cos u = −sin u·du",
        "trig-derivatives",
        "(d ?x (cos ?u))",
        "(* (* -1 (sin ?u)) (d ?x ?u))",
    )
    .when(X),
    Rule::to(
        "d eᵘ = eᵘ·du",
        "growth",
        "(d ?x (exp ?u))",
        "(* (exp ?u) (d ?x ?u))",
    )
    .when(X),
    Rule::to(
        "d ln u = du/u",
        "logarithm",
        "(d ?x (ln ?u))",
        "(* (^ ?u -1) (d ?x ?u))",
    )
    .when(X),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sym::{self, Book, Dice, Limits, Purpose, Tree, check_rule, compile, sampled_equal};

    #[test]
    fn every_rule_holds_at_sampled_points_keeps_its_units_and_lives_at_a_lens_of_mathematics() {
        let rules = compile(all()).unwrap();
        for (i, r) in rules.iter().enumerate() {
            check_rule(r, 7 + i as u64).unwrap();
            assert!(
                super::super::lenses().any(|l| l.key == r.rule.rung),
                "{}: no lens {}",
                r.rule.name,
                r.rule.rung
            );
        }
    }

    #[test]
    fn the_spring_s_closed_form_solves_its_equation_symbolically() {
        // x = A·cos(ω·t): d²x/dt² + ω²·x comes to 0 by the rules alone.
        let rules = compile(all()).unwrap();
        let mut b = Book::new();
        let t = Tree::parse(
            &mut b,
            "(+ (d t (d t (* A (cos (* w t))))) (* (^ w 2) (* A (cos (* w t)))))",
        )
        .unwrap();
        let (best, steps) = sym::simplify(&t, &rules, Purpose::Read, Limits::SMALL);
        assert_eq!(best.show(&b), "0");
        let mut dice = Dice(1);
        for s in &steps {
            sampled_equal(&t, &s.tree, &b, 10, 1e-5, &mut dice).unwrap();
        }
        for s in &steps {
            eprintln!("{:<40} {}", sym::reason(&rules, s.why), s.tree.show(&b));
        }
        assert!(steps.len() > 4);
    }

    #[test]
    fn taylor_antiderivatives_and_the_range_of_an_approximation() {
        let rules = compile(all()).unwrap();
        let mut b = Book::new();
        let x = Tree::parse(&mut b, "x").unwrap();
        let sym::S::Var(xv) = x.op else { panic!() };
        // sin x about 0 to the third power: x − x³/6.
        let sin = Tree::parse(&mut b, "(sin x)").unwrap();
        let t = sym::taylor(&sin, xv, &Tree::int(0), 3, &rules).unwrap();
        let want = Tree::parse(&mut b, "(- x (/ (^ x 3) 6))").unwrap();
        sampled_equal(&t, &want, &b, 20, 1e-9, &mut Dice(4)).unwrap();
        // Antiderivatives come from the table and check by their derivative.
        for e in [
            "(* 3 (^ x 2))",
            "(+ (cos x) (exp (* 2 x)))",
            "(* 5 (sin (* 3 x)))",
            "(^ x 3)",
        ] {
            let f = Tree::parse(&mut b, e).unwrap();
            let g = sym::antiderivative(&f, xv, &rules, &b).unwrap_or_else(|| panic!("{e}"));
            let back = sym::derivative(&g, xv, &rules).unwrap();
            sampled_equal(&f, &back, &b, 20, 1e-7, &mut Dice(5)).unwrap();
        }
        // sin θ ≈ θ to 1% of the swing: measured, about 0.245 rad either side.
        let a = sym::approximate(
            &sin,
            sym::About {
                x: xv,
                at: 0.,
                order: 1,
                tol: 0.01,
                reach: 3.,
            },
            &rules,
            &b,
        )
        .unwrap();
        assert!(
            (a.within.1 - 0.245).abs() < 0.01 && (a.within.0 + 0.245).abs() < 0.01,
            "{a:?}"
        );
    }

    #[test]
    fn a_morse_well_s_harmonic_part_and_where_it_holds() {
        // V = D(1 − e^(−a(r − 1)))², about r = 1 to the second power: D·a²·(r − 1)²; it holds
        // to 1% over a measured range, about |a·(r − 1)| ≲ 1%: narrower on the pressed side,
        // where the well's x³ and x⁴ terms add (on the stretched side they partly cancel).
        let rules = compile(all()).unwrap();
        let mut b = Book::new();
        let v = Tree::parse(&mut b, "(* D (^ (- 1 (exp (* -1 (* a (- r 1))))) 2))").unwrap();
        for (name, value) in [("D", 4.0), ("a", 2.0), ("r", 1.0)] {
            if let Some(s) = b.find(name).and_then(|i| b.symbols.get_mut(i)) {
                s.value = value;
            }
        }
        let r = b.find("r").unwrap() as u16;
        let about = sym::About {
            x: r,
            at: 1.,
            order: 2,
            tol: 0.01,
            reach: 1.,
        };
        let h = sym::approximate(&v, about, &rules, &b).unwrap();
        let want = Tree::parse(&mut b, "(* D (* (^ a 2) (^ (- r 1) 2)))").unwrap();
        sampled_equal(&h.form, &want, &b, 20, 1e-9, &mut Dice(6)).unwrap();
        let (lo, hi) = (1. - h.within.0, h.within.1 - 1.);
        assert!(lo > 0. && hi > lo && hi < 0.01, "{h:?}");
    }

    #[test]
    fn derivatives_come_out_without_a_d_and_agree_with_the_difference_quotient() {
        let rules = compile(all()).unwrap();
        let mut b = Book::new();
        for e in [
            "(d x (* (exp (* -1 x)) (sin (* 3 x))))",
            "(d x (ln (+ (^ x 2) 1)))",
            "(d x (^ (+ x 1) 1/2))",
            "(d x (* x (cos x)))",
        ] {
            let t = Tree::parse(&mut b, e).unwrap();
            let (best, _) = sym::simplify(&t, &rules, Purpose::Read, Limits::SMALL);
            let mut has_d = false;
            best.walk(&mut |n| has_d |= n.op == sym::S::D);
            assert!(!has_d, "{e}: {}", best.show(&b));
            sampled_equal(&t, &best, &b, 20, 1e-6, &mut Dice(2)).unwrap();
        }
    }
}
