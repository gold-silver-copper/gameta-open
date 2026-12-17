// Small untyped lenses made up to test the relations by themselves.
#![allow(deprecated)]

use super::*;
use atlas_format::{ConceptKey, Math};

fn pack() -> Pack {
    Pack::from_bytes(include_bytes!("../../../../content/atlas.pack"))
        .unwrap_or_else(|e| panic!("{e}"))
}

fn lens(key: &str) -> &'static Lens {
    crate::lens(key).unwrap_or_else(|| panic!("no lens {key}"))
}

#[test]
fn a_change_reads_the_law_at_both_settings_from_the_model_and_the_runs_agree() {
    let l = lens("nernst");
    let values = l.defaults();
    let (i, from, to) = tenfold(l, &values).unwrap_or_else(|| panic!("no tenfold"));
    assert_eq!(l.params[i].name(), "K⁺ outside");
    assert!((to / from - 10.).abs() < 1e-12);
    let c = changes_when(l, &values, i, 10.).unwrap_or_else(|| panic!("no change"));
    // The law's values are the row's own law in a fresh run at each setting.
    let law_at = |v: f64| {
        let mut vals = values.clone();
        vals[i] = v;
        let mut m = l.start(1);
        m.set(&vals);
        m.observables()
            .into_iter()
            .find(|o| o.name() == c.row)
            .and_then(|o| o.predicted())
            .unwrap_or(f64::NAN)
    };
    assert_eq!(c.law_read, LawRead::Start);
    assert_eq!(c.law, (law_at(from), law_at(to)));
    // And they are the pinned law at the held temperature and the model's own charge.
    let held = |n: &str| c.held.iter().find(|s| s.name == n).map(|s| s.value);
    let (t, z) = (
        held("temperature").unwrap_or(0.),
        held("ion's charge").unwrap_or(0.),
    );
    let expect = crate::GAS * t / (z * crate::CHARGE * crate::AVOGADRO) * 10f64.ln() * 1000.;
    assert!(
        (c.law_change() - expect).abs() < 1e-6,
        "{} {expect}",
        c.law_change()
    );
    assert!((c.law_change() - 61.5).abs() < 0.1);
    // The runs: signed like the law, close to it.
    assert!(c.run_change() > 0.);
    assert!(c.agrees(), "{c:?}");
    // The same run twice is the same change.
    assert_eq!(changes_when(l, &values, i, 10.), Some(c));
}

/// A row whose law is known only at its start: its value follows its input, its law is gone
/// after the first step.
struct Fading {
    x: f64,
    t: f64,
}

impl Model for Fading {
    fn set(&mut self, v: &[f64]) {
        self.x = v.first().copied().unwrap_or(1.);
    }
    fn step(&mut self, dt: crate::Dt) {
        self.t += dt.s();
    }
    fn observables(&self) -> Vec<Observable> {
        let o = Observable::new("level", self.x);
        vec![if self.t == 0. { o.against(self.x) } else { o }]
    }
    fn draw(&self, _: &mut crate::Stage) {}
    fn plot(&self) -> crate::Plot {
        use crate::{Axis, kit::LawPlot};
        LawPlot::new(Axis::new("", 0., 1.), Axis::new("", 0., 1.)).done()
    }
}

static FADING: Lens = Lens {
    params: &[crate::Param::new("level", 1., 100., 2.)],
    ..Lens::new("fading", "fading", Level::Mathematics, "M", |_| {
        Box::new(Fading { x: 2., t: 0. })
    })
};

/// Item 9 of the review: a row whose law is missing over the runs never shows a law of zero;
/// the change is unavailable.
#[test]
fn a_law_missing_over_the_runs_is_unavailable_never_zero() {
    let c = changes_when(&FADING, &[2.], 0, 10.);
    assert_eq!(c, None, "a law read where it was missing");
}

/// A row whose law is lost for one sample in a hundred, in the run at the larger setting only.
struct Flicker {
    x: f64,
    n: u64,
}

impl Model for Flicker {
    fn set(&mut self, v: &[f64]) {
        self.x = v.first().copied().unwrap_or(1.);
    }
    fn step(&mut self, _: crate::Dt) {
        self.n += 1;
    }
    fn observables(&self) -> Vec<Observable> {
        let o = Observable::new("level", self.x);
        vec![if self.x < 10. || self.n % 100 != 50 {
            o.against(self.x)
        } else {
            o
        }]
    }
    fn draw(&self, _: &mut crate::Stage) {}
    fn plot(&self) -> crate::Plot {
        use crate::{Axis, kit::LawPlot};
        LawPlot::new(Axis::new("", 0., 1.), Axis::new("", 0., 1.)).done()
    }
}

static FLICKER: Lens = Lens {
    params: &[crate::Param::new("level", 1., 100., 2.)],
    ..Lens::new("flicker", "flicker", Level::Mathematics, "M", |_| {
        Box::new(Flicker { x: 2., n: 0 })
    })
};

/// Round 2, E: a stretch where one run lost its law for one sample is not read, though every
/// other sample of both runs has it: the change is unavailable.
#[test]
fn a_law_lost_for_one_sample_of_one_run_is_unavailable() {
    assert_eq!(changes_when(&FLICKER, &[2.], 0, 10.), None);
}

/// A level read through a gain: the law is their product, held at every step.
struct Gained {
    x: f64,
    gain: f64,
}

impl Model for Gained {
    fn set(&mut self, v: &[f64]) {
        (self.x, self.gain) = (
            v.first().copied().unwrap_or(1.),
            v.get(1).copied().unwrap_or(1.),
        );
    }
    fn step(&mut self, _: crate::Dt) {}
    fn observables(&self) -> Vec<Observable> {
        vec![Observable::new("level", self.x * self.gain).against(self.x * self.gain)]
    }
    fn draw(&self, _: &mut crate::Stage) {}
    fn plot(&self) -> crate::Plot {
        use crate::{Axis, kit::LawPlot};
        LawPlot::new(Axis::new("", 0., 1.), Axis::new("", 0., 1.)).done()
    }
}

static GAINED: Lens = Lens {
    params: &[
        crate::Param::new("level", 1., 100., 2.),
        crate::Param::new("gain", 1., 5., 3.),
    ],
    ..Lens::new("gained", "gained", Level::Mathematics, "M", |_| {
        Box::new(Gained { x: 2., gain: 3. })
    })
};

/// A level that waits twelve seconds before its first measurement (read as nothing till
/// then), then reads its input, the law.
struct Delayed {
    x: f64,
    t: f64,
}

impl Model for Delayed {
    fn set(&mut self, v: &[f64]) {
        self.x = v.first().copied().unwrap_or(1.);
    }
    fn step(&mut self, dt: crate::Dt) {
        self.t += dt.s();
    }
    fn observables(&self) -> Vec<Observable> {
        let waiting = self.t < 12.;
        let value = if waiting { 0. } else { self.x };
        vec![
            Observable::new("level", value)
                .against(self.x)
                .waiting_if(waiting),
        ]
    }
    fn draw(&self, _: &mut crate::Stage) {}
    fn plot(&self) -> crate::Plot {
        use crate::{Axis, kit::LawPlot};
        LawPlot::new(Axis::new("", 0., 1.), Axis::new("", 0., 1.)).done()
    }
}

static DELAYED: Lens = Lens {
    params: &[crate::Param::new("level", 1., 100., 2.)],
    ..Lens::new("delayed", "delayed", Level::Mathematics, "M", |_| {
        Box::new(Delayed { x: 2., t: 0. })
    })
};

/// The runs of a change are measured over what they measured: stretches a row waited through
/// (read as nothing yet) neither count in its mean nor make it look at rest.
#[test]
fn a_change_is_measured_over_what_the_runs_measured() {
    let c = changes_when(&DELAYED, &[2.], 0, 10.).map(|c| c.runs.means);
    assert_eq!(c, Some((2., 20.)));
}

/// An input not given is held at its slider's start, never at zero.
#[test]
fn an_input_not_given_is_held_at_its_start() {
    let c = changes_when(&GAINED, &[2.], 0, 10.).map(|c| c.law);
    assert_eq!(c, Some((6., 60.)));
}

#[test]
fn a_setting_that_leaves_the_range_moves_inside_it_or_is_none() {
    let l = lens("nernst");
    let v = l.defaults();
    // K⁺ outside starts at 5 mM, its top is 40: ×10 runs 4 → 40.
    assert_eq!(settings(l, &v, 1, 10.), Some((4., 40.)));
    // The temperature cannot be multiplied by ten anywhere in 273..320 K.
    assert_eq!(settings(l, &v, 2, 10.), None);
}

#[test]
fn rows_measured_against_their_laws_are_the_rows_with_a_law() {
    let l = lens("nernst");
    let mut m = l.start(1);
    for _ in 0..60 {
        m.step(crate::dt!(1. / 60.));
    }
    let got = measured_against(m.as_ref());
    let rows: Vec<_> = m
        .observables()
        .into_iter()
        .filter(|o| o.predicted().is_some())
        .collect();
    assert_eq!(got.len(), rows.len());
    for (g, r) in got.iter().zip(&rows) {
        assert_eq!((g.row, Some(g.law)), (*r, r.predicted()));
    }
}

#[test]
fn an_ingredient_taken_away_breaks_as_the_gate_judges_it() {
    for key in ["nernst", "enzyme", "radioactive-decay"] {
        let l = lens(key);
        let v = gate::judge(l);
        // A part run as a law called has nothing to take away: the gate asks it wrong instead,
        // and "breaks without" is about what can be taken away (a switch, or one inside a part).
        let takeable = l.switches.len() + l.inside.len();
        for (k, j) in v.switches.iter().enumerate().filter(|(k, _)| *k < takeable) {
            let b = breaks_without(l, k).unwrap_or_else(|| panic!("{key} {k}"));
            assert_eq!(b.breaks(), j.faults.is_empty(), "{key} switch {k}: {b:?}");
        }
    }
}

#[test]
fn helpers_are_machinery_never_foundations() {
    for key in ["nernst", "enzyme"] {
        let l = lens(key);
        let f = foundations(l);
        let v = gate::judge(l);
        for (p, _) in &f.proven {
            assert!(v.proven.contains(&p.key) && !gate::HELPERS.contains(&p.key));
        }
        for m in &f.machinery {
            assert!(gate::HELPERS.contains(&m.key));
        }
        let all = f.proven.len() + f.machinery.len() + f.unproven.len();
        assert_eq!(all, l.built_from.len());
    }
    // The Nernst lens: the machinery that steps its hops, and its proven foundation, the
    // Boltzmann factor that leans each hop (and the root that splits it between the two ways).
    let f = foundations(lens("nernst"));
    let keys = |v: &[&Lens]| v.iter().map(|l| l.key).collect::<Vec<_>>();
    let proven: Vec<&str> = f.proven.iter().map(|(l, _)| l.key).collect();
    assert_eq!(proven, ["boltzmann-factor", "roots"]);
    assert_eq!(keys(&f.machinery), ["mass-action"]);
}

#[test]
fn a_chain_runs_from_its_foot_up_to_the_lens() {
    let c = chain(lens("enzyme"));
    assert_eq!(c.last().map(|(l, _)| l.key), Some("enzyme"));
    for w in c.windows(2) {
        let (lo, hi) = (w[0].0, w[1].0);
        assert!(hi.built_from.contains(&lo.key), "{} {}", lo.key, hi.key);
        assert!(lo.level <= hi.level);
    }
}

#[test]
fn a_quantity_appears_where_the_pack_pins_it_never_by_its_letter() {
    let p = pack();
    let concept = |q: u64| {
        p.concepts
            .iter()
            .position(|c| c.key == ConceptKey::Wikidata(q))
            .map(|i| ConceptId(i as u32))
            .unwrap_or_else(|| panic!("no Q{q}"))
    };
    // Thermodynamic temperature, T in the Nernst equation.
    let t = concept(264647);
    assert_eq!(letter_concept(&p, "nernst-membrane", "T"), Some(t));
    let occ = quantity_occurrences(&p, t);
    assert!(occ.iter().any(|o| o.formula == "nernst-membrane"));
    for o in &occ {
        let f = p
            .formulas
            .iter()
            .find(|f| f.key == o.formula)
            .unwrap_or_else(|| panic!());
        assert!(
            f.symbols
                .iter()
                .any(|s| s.concept == t && s.symbol == o.letter)
        );
        assert!(!o.lenses.is_empty());
    }
    // A law that prints T for another quantity is not among them.
    for f in &p.formulas {
        if f.symbols.iter().any(|s| s.symbol == "T" && s.concept != t) {
            assert!(occ.iter().all(|o| o.formula != f.key), "{}", f.key);
        }
    }
    // From mathematics up, across the sciences that state it.
    let levels: Vec<_> = occ.iter().map(Occurrence::level).collect();
    assert!(levels.windows(2).all(|w| w[0] <= w[1]));
    let all: std::collections::BTreeSet<Level> = occ
        .iter()
        .flat_map(|o| o.lenses.iter().map(|(l, _)| l.level))
        .collect();
    assert!(all.len() >= 3, "{all:?}");
    // The Nernst law's E is pinned to nothing: the membrane potential's defining formula is
    // another equation (E_eq,K⁺ of the potassium ion's brackets), and its source names no E.
    assert_eq!(letter_concept(&p, "nernst-membrane", "E"), None);
}

#[test]
fn the_exponential_family_is_found_with_its_roles_and_rewrites() {
    let p = pack();
    let fam = form_family(&p, "radioactive-decay").unwrap_or_else(|| panic!("no family"));
    let key = |k: &str| fam.iter().find(|m| m.formula == k);
    let decay = key("radioactive-decay").unwrap_or_else(|| panic!("decay"));
    assert_eq!(
        (
            decay.shape.y.as_str(),
            decay.shape.y0.as_str(),
            decay.shape.rate.as_str()
        ),
        ("N_t", "N_0", "λ")
    );
    assert!(decay.shape.rewrites.is_empty());
    let first = key("first-order-rate").unwrap_or_else(|| panic!("first order"));
    assert_eq!(
        (first.shape.y.as_str(), first.shape.rate.as_str()),
        ("[A]_t", "k")
    );
    // A capacitor filling is of the form only by its gap left, and says so.
    let rc = key("rc-charging").unwrap_or_else(|| panic!("rc"));
    assert_eq!(rc.shape.y, "u");
    assert!(
        rc.shape.rewrites.iter().any(|r| r.starts_with("u = ")),
        "{:?}",
        rc.shape
    );
    // The exponential function by its base rewritten.
    let f = key("exponential-function").unwrap_or_else(|| panic!("ab^x"));
    assert_eq!(f.shape.var, "x");
    assert!(!f.shape.rewrites.is_empty());
    // Every member checked at its points; from mathematics up.
    for m in &fam {
        assert!(m.shape.checked.0 >= 8 && m.shape.checked.1 < 1e-9);
    }
    let levels: Vec<_> = fam
        .iter()
        .map(|m| m.lenses.first().map(|l| l.level))
        .collect();
    assert!(levels.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(levels.first().copied().flatten(), Some(Level::Mathematics));
    // Arrhenius's exponent is not in time, the reaction quotient's x is a power: not members.
    assert!(key("arrhenius").is_none());
    assert!(key("reaction-quotient").is_none());
}

#[test]
fn a_non_linear_exponent_is_never_the_exponential_form() {
    let id = |s: &str| Math::Ident(s.into());
    let op = |s: &str| Math::Operator(s.into());
    let eq = |sup: Math| {
        Math::Row(vec![
            id("y"),
            op("="),
            id("a"),
            Math::Sup {
                base: Box::new(id("e")),
                sup: Box::new(sup),
            },
        ])
    };
    let lin = eq(Math::Row(vec![op("−"), id("k"), id("t")]));
    assert!(form::exponential(&lin, &["t"]).is_some());
    let square = eq(Math::Row(vec![
        op("−"),
        id("k"),
        Math::Sup {
            base: Box::new(id("t")),
            sup: Box::new(Math::Number("2".into())),
        },
    ]));
    assert!(form::exponential(&square, &["t"]).is_none());
    let inverse = eq(Math::Row(vec![
        op("−"),
        Math::Fraction {
            over: Box::new(id("k")),
            under: Box::new(id("t")),
        },
    ]));
    assert!(form::exponential(&inverse, &["t"]).is_none());
    // Two exponentials of different rates are not one.
    let two = Math::Row(vec![
        id("y"),
        op("="),
        Math::Sup {
            base: Box::new(id("e")),
            sup: Box::new(Math::Row(vec![op("−"), id("t")])),
        },
        op("+"),
        Math::Sup {
            base: Box::new(id("e")),
            sup: Box::new(Math::Row(vec![op("−"), id("k"), id("t")])),
        },
    ]);
    assert!(form::exponential(&two, &["t"]).is_none());
}

/// Item 10 of the review: the left side is one output letter (or a function of the variable
/// matched); `2y = a e^(−kt)` would make y ↔ 2y, and `f(x) = a e^(−kt)` is not a law in t.
#[test]
fn the_left_side_is_one_output_letter_or_a_function_of_the_variable() {
    let id = |s: &str| Math::Ident(s.into());
    let op = |s: &str| Math::Operator(s.into());
    let decay = || Math::Sup {
        base: Box::new(id("e")),
        sup: Box::new(Math::Row(vec![op("−"), id("k"), id("t")])),
    };
    let with_left = |left: Vec<Math>| {
        let mut v = left;
        v.extend([op("="), id("a"), decay()]);
        Math::Row(v)
    };
    let doubled = with_left(vec![Math::Number("2".into()), id("y")]);
    assert_eq!(form::exponential(&doubled, &["t"]), None);
    let of_x = with_left(vec![id("f"), op("("), id("x"), op(")")]);
    assert_eq!(form::exponential(&of_x, &["t"]), None);
    // The function of the variable matched, and a letter alone, are read.
    let of_t = with_left(vec![id("f"), op("("), id("t"), op(")")]);
    assert_eq!(
        form::exponential(&of_t, &["t"]).map(|e| e.y),
        Some("f".into())
    );
    let alone = with_left(vec![id("y")]);
    assert_eq!(
        form::exponential(&alone, &["t"]).map(|e| e.y),
        Some("y".into())
    );
}

#[test]
fn search_finds_a_law_by_its_names_and_a_code_from_mathematics_up() {
    let p = pack();
    // By title; a key typed whole first.
    let n = find(&p, "nernst");
    assert_eq!(n.first().map(|f| f.lens.key), Some("nernst"));
    for l in crate::lenses() {
        assert_eq!(find(&p, l.key).first().map(|f| f.lens.key), Some(l.key));
    }
    // By the pinned law's eponym, saying so.
    let m = find(&p, "michaelis");
    let first = m.first().unwrap_or_else(|| panic!("nothing for michaelis"));
    assert_eq!(first.lens.key, "enzyme");
    assert!(matches!(&first.why, Why::Law(n) if n.to_lowercase().contains("michaelis")));
    // A code lists its lenses from mathematics up, each serving it.
    let c = find(&p, "4C");
    assert!(!c.is_empty());
    assert!(
        c.iter()
            .all(|f| f.lens.topic == "4C" && f.why == Why::Code("4C"))
    );
    let levels: Vec<_> = c.iter().map(|f| f.lens.level).collect();
    assert!(levels.windows(2).all(|w| w[0] <= w[1]));
    // Every lens found holds every word where it says it does.
    for f in find(&p, "potential") {
        let t = match &f.why {
            Why::Title => format!("{} {}", f.lens.title, f.lens.key),
            Why::Law(n) | Why::Section(n) => n.clone(),
            Why::Code(c) => (*c).to_owned(),
        };
        assert!(t.to_lowercase().contains("potential"), "{t}");
    }
}

/// A slider is found for a law's letter by the card's rule, so a letter that means another
/// thing in its law is set by no slider though one is written alike: the divergence theorem's
/// `s` (a slider) is not the `s` of Green's flux law (its arc length).
#[test]
fn a_letter_that_means_another_thing_is_set_by_no_slider_written_alike() {
    let l = lens("divergence-theorem");
    let m = l.start(1);
    let alike =
        (0..l.params.len()).any(|i| crate::letters::same(slider_letter(l, m.as_ref(), i), "s"));
    assert!(alike, "no slider of divergence-theorem is written s");
    assert_eq!(slider_of(l, m.as_ref(), "greens-theorem-flux", "s"), None);
}

/// A quantity's page finds its letter's slider by the card's rule: in a pack that pins
/// Green's flux law's `s` (its arc length) to a quantity, the divergence theorem is listed
/// on that quantity's page with no slider, though one of its sliders is written `s`.
#[test]
fn a_quantity_page_sets_no_letter_by_a_slider_written_alike() {
    let mut p = pack();
    let concept = ConceptId(0);
    let f = p
        .formulas
        .iter_mut()
        .find(|f| f.key == "greens-theorem-flux")
        .unwrap_or_else(|| panic!("no greens-theorem-flux"));
    f.symbols.retain(|s| s.symbol != "s");
    f.symbols.push(atlas_format::Symbol {
        symbol: "s".into(),
        concept,
        evidence: Vec::new(),
    });
    let occ = quantity_occurrences(&p, concept);
    let o = occ
        .iter()
        .find(|o| o.formula == "greens-theorem-flux")
        .unwrap_or_else(|| panic!("the pinned s is on no page"));
    let set: Vec<_> = o.lenses.iter().map(|(l, i)| (l.key, *i)).collect();
    assert!(set.contains(&("divergence-theorem", None)), "{set:?}");
}

/// A level whose row at each time `t` is written by a script from its input `x`.
struct Scripted {
    x: f64,
    t: f64,
    row: fn(f64, f64) -> Observable,
}

impl Model for Scripted {
    fn set(&mut self, v: &[f64]) {
        self.x = v.first().copied().unwrap_or(1.);
    }
    fn step(&mut self, dt: crate::Dt) {
        self.t += dt.s();
    }
    fn observables(&self) -> Vec<Observable> {
        vec![(self.row)(self.t, self.x)]
    }
    fn draw(&self, _: &mut crate::Stage) {}
    fn plot(&self) -> crate::Plot {
        use crate::{Axis, kit::LawPlot};
        LawPlot::new(Axis::new("", 0., 1.), Axis::new("", 0., 1.)).done()
    }
}

macro_rules! scripted {
    ($name:ident, $row:expr) => {
        static $name: Lens = Lens {
            params: &[crate::Param::new("level", 1., 100., 2.)],
            ..Lens::new("scripted", "scripted", Level::Mathematics, "M", |_| {
                Box::new(Scripted {
                    x: 2.,
                    t: 0.,
                    row: $row,
                })
            })
        };
    };
}

// None found for six seconds, then a bound past its law for six, then readings of the law.
scripted!(UNREAD, |t, x| {
    let row = Observable::new("level", if t < 6. { 0. } else { 2. * x }).against(x);
    if t < 6. {
        row.found_none()
    } else if t < 12. {
        row.not_by()
    } else {
        Observable::new("level", x).against(x)
    }
});

/// A change's runs are means of readings only: none found (read as 0) and a bound past its
/// law are no measurements.
#[test]
fn a_change_takes_only_readings() {
    let c = changes_when(&UNREAD, &[2.], 0, 10.).map(|c| c.runs.means);
    assert_eq!(c, Some((2., 20.)));
}

/// The rows a mean may take are the readings: a row waiting, a bound and none found are not.
#[test]
fn rows_read_against_their_laws_are_readings() {
    let rows = [
        Observable::new("waiting", 0.).against(1.).waiting(),
        Observable::new("bound", 2.).against(1.).not_by(),
        Observable::new("none", 0.).against(1.).found_none(),
        Observable::new("read", 1.).against(1.),
    ];
    let names: Vec<_> = rows
        .iter()
        .filter(|r| r.is_read())
        .map(|r| r.name())
        .collect();
    assert_eq!(names, ["read"]);
    let mut m = UNREAD.start(1);
    assert!(read_against(m.as_ref()).is_empty());
    for _ in 0..(13 * 60) {
        m.step(crate::dt!(1. / 60.));
    }
    assert_eq!(read_against(m.as_ref()).len(), 1);
}

// Waiting (its law then 0) the first half of every second, reading its law the rest.
scripted!(HALF_WAITING, |t, x| {
    if t.fract() < 0.5 {
        Observable::new("level", 0.).against(0.).waiting()
    } else {
        Observable::new("level", x).against(x)
    }
});

/// A change's law is averaged on the frames its reading is: frames waited, with whatever law
/// they had, are in neither.
#[test]
fn a_change_reads_its_law_on_the_frames_it_measured() {
    let c = changes_when(&HALF_WAITING, &[2.], 0, 10.).map(|c| c.law);
    assert_eq!(c, Some((2., 20.)));
}

// Its law for five seconds, waiting five, its law five more, then twice it from then on.
scripted!(GAPPED, |t, x| {
    match t {
        t if t < 4.9 => Observable::new("level", x).against(x),
        t if t < 10.1 => Observable::new("level", 0.).against(x).waiting(),
        t if t < 15.1 => Observable::new("level", x).against(x),
        _ => Observable::new("level", 2. * x).against(x),
    }
});

/// Rest is two stretches one after the other alike: two alike with a stretch waited between
/// them are not rest (the readings after them move on).
#[test]
fn rest_is_not_found_across_a_stretch_waited() {
    let c = changes_when(&GAPPED, &[2.], 0, 10.).map(|c| c.runs.means);
    assert_eq!(c, Some((4., 40.)));
}

/// What the review called a check standing in: the row `level` read against its law at the
/// smaller setting, at the larger only a theorem's check of the same name.
fn level_or_its_check(x: f64) -> Observable {
    let row = crate::Row::new("level", crate::units::Q::<crate::units::Pure>::new(x))
        .against(crate::units::Q::new(x.min(9.)));
    if x < 10. {
        row.row()
    } else {
        row.checks("a theorem").row()
    }
}
scripted!(CHECKED_ABOVE, |_, x| level_or_its_check(x));

/// A change is of one row in both runs, by its name and what it checks: a theorem's check of
/// its name at the other setting is not it, so there is no change to say.
#[test]
fn a_change_is_of_one_row_not_of_one_name() {
    assert_eq!(changes_when(&CHECKED_ABOVE, &[2.], 0, 10.), None);
}

/// `level` against its law with its one ingredient there; with it taken away, only a
/// theorem's check of the same name.
struct Dropped {
    on: bool,
}

impl Model for Dropped {
    fn set(&mut self, _: &[f64]) {}
    fn switch(&mut self, _: usize, on: bool) {
        self.on = on;
    }
    fn step(&mut self, _: crate::Dt) {}
    fn observables(&self) -> Vec<Observable> {
        vec![level_or_its_check(if self.on { 2. } else { 20. })]
    }
    fn draw(&self, _: &mut crate::Stage) {}
    fn plot(&self) -> crate::Plot {
        use crate::{Axis, kit::LawPlot};
        LawPlot::new(Axis::new("", 0., 1.), Axis::new("", 0., 1.)).done()
    }
}

static DROPPED: Lens = Lens {
    switches: &[crate::Switch::term("its ingredient", &["level"])],
    ..Lens::new("dropped", "dropped", Level::Mathematics, "M", |_| {
        Box::new(Dropped { on: true })
    })
};

/// What breaks without an ingredient pairs each row with itself in the run without it, as the
/// gate does: a row gone is not broken by a theorem's check that took its name.
#[test]
fn a_row_gone_is_not_broken_by_a_check_of_its_name() {
    let b = breaks_without(&DROPPED, 0).map(|b| b.rows);
    assert_eq!(b.map(|r| r.len()), Some(0));
}

/// `level` against its law, broken without its ingredient, beside a theorem's check of the
/// same name that reads in both runs.
struct Shared {
    on: bool,
}

impl Model for Shared {
    fn set(&mut self, _: &[f64]) {}
    fn switch(&mut self, _: usize, on: bool) {
        self.on = on;
    }
    fn step(&mut self, _: crate::Dt) {}
    fn observables(&self) -> Vec<Observable> {
        let pure = crate::units::Q::<crate::units::Pure>::new;
        let level = crate::Row::new("level", pure(if self.on { 2. } else { 20. }));
        let check = crate::Row::new("level", pure(9.)).against(pure(9.));
        vec![
            level.against(pure(2.)).row(),
            check.checks("a theorem").row(),
        ]
    }
    fn draw(&self, _: &mut crate::Stage) {}
    fn plot(&self) -> crate::Plot {
        use crate::{Axis, kit::LawPlot};
        LawPlot::new(Axis::new("", 0., 1.), Axis::new("", 0., 1.)).done()
    }
}

static SHARED: Lens = Lens {
    switches: &[crate::Switch::term("its ingredient", &["level"])],
    ..Lens::new("shared", "shared", Level::Mathematics, "M", |_| {
        Box::new(Shared { on: true })
    })
};

/// A name an ingredient breaks that two rows share (a row and a theorem's check of its name)
/// names no one row, as the gate finds: neither is shown as what breaks without it.
#[test]
fn a_name_two_rows_share_names_neither() {
    let b = breaks_without(&SHARED, 0).map(|b| b.rows.len());
    assert_eq!(b, Some(0));
}
