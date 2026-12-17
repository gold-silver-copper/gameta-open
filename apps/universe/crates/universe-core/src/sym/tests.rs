// The untyped form machinery is tested here by itself.
#![allow(deprecated)]
use super::*;
use crate::units::Dim;

static RULES: &[Rule] = &[
    Rule::eq("a + b = b + a", "t", "(+ ?a ?b)", "(+ ?b ?a)"),
    Rule::eq("a · b = b · a", "t", "(* ?a ?b)", "(* ?b ?a)"),
    Rule::eq(
        "(a + b) + c = a + (b + c)",
        "t",
        "(+ (+ ?a ?b) ?c)",
        "(+ ?a (+ ?b ?c))",
    ),
    Rule::eq(
        "(a · b) · c = a · (b · c)",
        "t",
        "(* (* ?a ?b) ?c)",
        "(* ?a (* ?b ?c))",
    ),
    Rule::to("a + 0 = a", "t", "(+ ?a 0)", "?a"),
    Rule::to("1 · a = a", "t", "(* 1 ?a)", "?a"),
    Rule::eq(
        "a·(b + c) = a·b + a·c",
        "t",
        "(* ?a (+ ?b ?c))",
        "(+ (* ?a ?b) (* ?a ?c))",
    ),
    Rule::to(
        "d/dx sin u = cos u · du/dx",
        "t",
        "(d ?x (sin ?u))",
        "(* (cos ?u) (d ?x ?u))",
    )
    .when(&[When::Symbol("x")]),
    Rule::to("d/dx x = 1", "t", "(d ?x ?x)", "1").when(&[When::Symbol("x")]),
    Rule::to(
        "d/dx (u·v) = u′v + uv′",
        "t",
        "(d ?x (* ?u ?v))",
        "(+ (* (d ?x ?u) ?v) (* ?u (d ?x ?v)))",
    )
    .when(&[When::Symbol("x")]),
    Rule::to("d/dx c = 0", "t", "(d ?x ?c)", "0")
        .when(&[When::Symbol("x"), When::FreeOf("c", "x")]),
    Rule::to(
        "d/dx (u + v) = du/dx + dv/dx",
        "t",
        "(d ?x (+ ?u ?v))",
        "(+ (d ?x ?u) (d ?x ?v))",
    )
    .when(&[When::Symbol("x")]),
];

static WRONG: Rule = Rule::eq("a + a = a", "t", "(+ ?a ?a)", "?a");
static WRONG_UNITS: Rule = Rule::eq("a·a = a", "t", "(* ?a ?a)", "(* (* ?a ?a) 1)");
static BAD_DIM: Rule = Rule::to("a·b/b = a·1", "t", "(* ?a (* ?b (^ ?b -1)))", "(* ?a 1)");
static UNSOUND_UNITS: Rule = Rule::eq("sin a = a·sin 1", "t", "(sin ?a)", "(* ?a (sin 1))");

fn rules() -> Vec<Rewrite> {
    compile(RULES).unwrap()
}

#[test]
fn every_test_rule_passes_its_sampled_and_unit_checks() {
    for (i, r) in rules().iter().enumerate() {
        check_rule(r, i as u64).unwrap();
    }
}

#[test]
fn a_false_rule_and_a_rule_that_changes_a_dimension_are_refused() {
    assert!(check_rule(&WRONG.compile().unwrap(), 1).is_err());
    // a·a = a·a·1 holds; a·b·b⁻¹ = a holds (b ≠ 0) and keeps a's dimension.
    assert!(check_rule(&WRONG_UNITS.compile().unwrap(), 1).is_ok());
    assert!(check_rule(&BAD_DIM.compile().unwrap(), 1).is_ok());
    // sin a = a·sin 1 is false; and with a a length its right side is a length.
    let e = check_rule(&UNSOUND_UNITS.compile().unwrap(), 1).unwrap_err();
    assert!(e.contains("sin a"), "{e}");
}

#[test]
fn a_rule_whose_units_do_not_fit_is_refused_even_where_the_numbers_agree() {
    // x = x·1 with the 1 written as a symbolless number is fine; x + x·0 adds a quantity to
    // a zero (any dimension) and is fine; but a + 1 − 1 = a adds a pure number to a.
    static R: Rule = Rule::eq("a + 1 − 1 = a", "t", "(+ (+ ?a 1) -1)", "?a");
    let e = check_rule(&R.compile().unwrap(), 2).unwrap_err();
    assert!(e.contains("does not fit"), "{e}");
}

#[test]
fn printing_reads_as_a_student_writes() {
    let mut b = Book::new();
    let t = Tree::parse(&mut b, "(- (* k x))").unwrap();
    assert_eq!(t.show(&b), "−k·x");
    let t = Tree::parse(&mut b, "(/ (* 2 x) (* k m))").unwrap();
    assert_eq!(t.show(&b), "2·x/(k·m)");
    let t = Tree::parse(&mut b, "(- (sqrt (/ k m)) (^ x 2))").unwrap();
    assert_eq!(t.show(&b), "√(k/m) − x²");
    let t = Tree::parse(&mut b, "(* x (+ x 1))").unwrap();
    assert_eq!(t.show(&b), "x·(x + 1)");
}

#[test]
fn a_size_keeps_its_unit_and_its_rule_holds() {
    let mut b = Book::new();
    let len = Dim::new([1, 0, 0, 0, 0, 0, 0]);
    b.var("x", len, -2.);
    let t = Tree::parse(&mut b, "(abs (* x 3))").unwrap();
    assert_eq!(t.show(&b), "|3·x|");
    assert_eq!(t.dim(&b).unwrap(), Some(len));
    assert_eq!(t.eval(&[-2.]), 6.);
    static R: Rule = Rule::to(
        "|a·b| = |a|·|b|",
        "t",
        "(abs (* ?a ?b))",
        "(* (abs ?a) (abs ?b))",
    );
    check_rule(&R.compile().unwrap(), 3).unwrap();
    static FALSE: Rule = Rule::eq(
        "|a + b| = |a| + |b|",
        "t",
        "(abs (+ ?a ?b))",
        "(+ (abs ?a) (abs ?b))",
    );
    assert!(check_rule(&FALSE.compile().unwrap(), 3).is_err());
}

#[test]
fn saturation_finds_the_simplest_form_and_a_derivative() {
    let rs = rules();
    let mut b = Book::new();
    let t = Tree::parse(&mut b, "(+ (* 1 (+ x 0)) 0)").unwrap();
    let (best, steps) = simplify(&t, &rs, Purpose::Read, Limits::SMALL);
    assert_eq!(best.show(&b), "x");
    assert!(steps.len() >= 2);
    // d/dx sin(x·x) = cos(x·x)·(x + x), checked at points.
    let t = Tree::parse(&mut b, "(d x (sin (* x x)))").unwrap();
    let (best, _) = simplify(&t, &rs, Purpose::Read, Limits::SMALL);
    let mut dice = Dice(3);
    sampled_equal(&t, &best, &b, 30, 1e-6, &mut dice).unwrap();
    let mut has_d = false;
    best.walk(&mut |n| has_d |= n.op == S::D);
    assert!(!has_d, "{}", best.show(&b));
}

#[test]
fn every_step_of_a_derivation_is_one_rule_and_keeps_the_value() {
    let rs = rules();
    let mut b = Book::new();
    b.var("k", Dim::ONE, 2.);
    let t = Tree::parse(&mut b, "(d x (* k (sin x)))").unwrap();
    let mut g = EGraph::new();
    let start = g.add_tree(&t);
    g.run(&rs, Limits::SMALL);
    let end = g.extract(start, Purpose::Read);
    let steps = g.explain(start, end, 4000).unwrap();
    assert_eq!(steps.first().unwrap().tree, t);
    assert_eq!(steps.last().unwrap().tree, g.term(end));
    let mut dice = Dice(5);
    for s in &steps {
        sampled_equal(&t, &s.tree, &b, 12, 1e-6, &mut dice).unwrap();
    }
    for s in steps.iter().skip(1) {
        assert!(matches!(s.why, Why::Rule(..) | Why::Count), "{:?}", s.why);
        assert!(!reason(&rs, s.why).is_empty());
    }
    // Same run, same derivation.
    let mut h = EGraph::new();
    let s2 = h.add_tree(&t);
    h.run(&rs, Limits::SMALL);
    let e2 = h.extract(s2, Purpose::Read);
    let again: Vec<Tree> = h
        .explain(s2, e2, 4000)
        .unwrap()
        .into_iter()
        .map(|s| s.tree)
        .collect();
    assert_eq!(
        again,
        steps.iter().map(|s| s.tree.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn purposes_pick_different_forms_of_one_class() {
    let rs = rules();
    let mut b = Book::new();
    let t = Tree::parse(&mut b, "(* x (+ y 1))").unwrap();
    let mut g = EGraph::new();
    let i = g.add_tree(&t);
    g.run(&rs, Limits::SMALL);
    let read = g.best(i, Purpose::Read);
    let spread = g.best(i, Purpose::Spread);
    assert_eq!(read.show(&b), "x·(y + 1)");
    assert_ne!(read, spread);
    assert!(!spread.show(&b).contains('('), "{}", spread.show(&b));
}

#[test]
fn units_of_a_tree_follow_its_symbols() {
    let mut b = Book::new();
    let len = Dim::new([1, 0, 0, 0, 0, 0, 0]);
    let time = Dim::new([0, 0, 1, 0, 0, 0, 0]);
    b.var("x", len, 1.);
    b.var("t", time, 1.);
    let v = Tree::parse(&mut b, "(d t x)").unwrap();
    assert_eq!(v.dim(&b).unwrap(), Some(len.per(time)));
    assert!(Tree::parse(&mut b, "(+ x t)").unwrap().dim(&b).is_err());
    assert!(Tree::parse(&mut b, "(sin x)").unwrap().dim(&b).is_err());
    assert_eq!(
        Tree::parse(&mut b, "(sqrt (* x x))")
            .unwrap()
            .dim(&b)
            .unwrap(),
        Some(len)
    );
}

#[test]
fn a_form_reads_as_its_formulas_with_their_dimensions() {
    use crate::algebra::Form;
    // x = ∫v, v = ∫a, a = F/m, F = −k·x, all pure here; the reading stops at names.
    let mut f = Form::new();
    let k = f.param(0, "k");
    let m = f.param(1, "m");
    let x = f.op(crate::algebra::Op::Integral, &[]);
    f.nodes.get_mut(x).unwrap().name = "x";
    let kx = f.op(crate::algebra::Op::Product, &[k, x]);
    let pull = f.op(crate::algebra::Op::Neg, &[kx]);
    f.nodes.get_mut(pull).unwrap().name = "F";
    let a = f.op(crate::algebra::Op::Quotient, &[pull, m]);
    f.nodes.get_mut(a).unwrap().name = "a";
    let values = vec![2.; f.nodes.len()];
    let mut b = Book::new();
    assert_eq!(formula(&f, pull, &values, &mut b).show(&b), "−k·x");
    assert_eq!(formula(&f, a, &values, &mut b).show(&b), "F/m");
    assert!(fits(&formula(&f, a, &values, &mut b), &b, Dim::ONE));
}

#[test]
fn the_hydrogen_scene_runs_the_programs_this_module_writes() {
    let scene = include_str!("../solid/hydrogen.wgsl");
    assert!(scene.contains(&program::wgsl("hy_psi", 8)));
    // A program agrees with its tree at points.
    let mut b = Book::new();
    let t = Tree::parse(
        &mut b,
        "(* (exp (* -1/2 (sqrt (+ (^ x 2) (+ (^ y 2) (^ z 2)))))) (+ z (* 3 (^ x -2))))",
    )
    .unwrap();
    let (x, y, z) = (0u16, 1u16, 2u16);
    let p = program::compile(&t, [x, y, z], &b.values()).unwrap();
    for q in [[0.3, -1.2, 0.8], [1.5, 0.2, -0.7], [-2., 1., 0.1]] {
        let want = t.eval(&q);
        let got = program::run(&p, q);
        assert!(
            (want - got).abs() <= 1e-6 * want.abs().max(1.),
            "{want} {got}"
        );
    }
}

#[test]
fn the_normal_form_decides_zero_with_a_root() {
    let mut b = Book::new();
    // x²/r² + y²/r² + z²/r² − 1 = 0, r = √(x² + y² + z²); and r·r − x² − y² − z² = 0.
    let s = Tree::parse(&mut b, "(+ (^ x 2) (+ (^ y 2) (^ z 2)))").unwrap();
    let n = Normal::root(&s).unwrap();
    let zero = Tree::parse(
        &mut b,
        "(- (+ (/ (^ x 2) (^ (sqrt (+ (^ x 2) (+ (^ y 2) (^ z 2)))) 2)) (+ (/ (^ y 2) (^ (sqrt (+ (^ x 2) (+ (^ y 2) (^ z 2)))) 2)) (/ (^ z 2) (^ (sqrt (+ (^ x 2) (+ (^ y 2) (^ z 2)))) 2)))) 1)",
    )
    .unwrap();
    assert_eq!(n.is_zero(&zero), Some(true));
    let not = Tree::parse(&mut b, "(- (sqrt (+ (^ x 2) (+ (^ y 2) (^ z 2)))) x)").unwrap();
    assert_eq!(n.is_zero(&not), Some(false));
    // exp(a)·exp(b) − exp(a + b) is 0.
    let e = Tree::parse(&mut b, "(- (* (exp x) (exp (* 2 y))) (exp (+ x (* 2 y))))").unwrap();
    assert_eq!(Normal::new().is_zero(&e), Some(true));
}

/// √ takes one argument: a second is refused, never dropped.
#[test]
fn a_square_root_takes_one_argument() {
    let mut b = Book::new();
    assert!(Tree::parse(&mut b, "(sqrt x)").is_ok());
    assert!(Tree::parse(&mut b, "(sqrt x 4)").is_err());
}

/// Tidying keeps a product or sum of two numbers too large to work out exactly as it is,
/// never turns it into 0.
#[test]
fn tidying_never_turns_an_overflowing_number_into_zero() {
    let big = Tree::int(i64::MAX);
    for op in [S::Mul, S::Add] {
        let t = Tree::node(op, vec![big.clone(), big.clone()]).tidy();
        assert_ne!(t.num(), Some(Rat::ZERO), "{op:?}");
        assert_eq!(t.size(), 3, "{op:?}");
    }
}

/// Tidying keeps a sum, product or power it leaves as it is under its tag, as every other
/// piece is kept: a derivation following a term by its tag does not lose it there.
#[test]
fn tidying_keeps_the_tag_of_what_it_leaves() {
    let x = Tree::leaf(S::Var(0));
    for op in [S::Add, S::Mul, S::Pow] {
        let t = Tree {
            op,
            kids: vec![x.clone(), Tree::leaf(S::Var(1))],
            tag: 7,
        };
        assert_eq!(t.tidy().tag, 7, "{op:?}");
    }
}
