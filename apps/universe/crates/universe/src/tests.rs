//! The contracts every lens keeps, and the laws of the hierarchy itself.
use crate::*;
use std::collections::HashSet;

fn run(m: &mut dyn Model, steps: usize) {
    for _ in 0..steps {
        m.step(crate::dt!(1. / 60.));
    }
}

#[test]
fn keys_are_unique_and_every_built_from_names_a_lens() {
    let mut seen = HashSet::new();
    for l in lenses() {
        assert!(seen.insert(l.key), "{} twice", l.key);
        for k in l.built_from {
            assert!(
                lens(k).is_some(),
                "{} is built from {k}, no such lens",
                l.key
            );
        }
    }
}

#[test]
fn a_lens_is_built_only_from_its_own_level_or_purer_and_never_from_itself() {
    for l in lenses() {
        for k in l.built_from {
            let below = lens(k).map(|b| b.level);
            assert!(below.is_some_and(|b| b <= l.level), "{} on {k}", l.key);
            assert_ne!(*k, l.key);
        }
    }
}

#[test]
fn the_graph_has_no_cycles() {
    // Repeatedly take away lenses with nothing left beneath them; all must go.
    let mut left: Vec<&Lens> = lenses();
    let mut gone: HashSet<&str> = HashSet::new();
    while !left.is_empty() {
        let before = left.len();
        let ready: Vec<&str> = left
            .iter()
            .filter(|l| l.built_from.iter().all(|k| gone.contains(k)))
            .map(|l| l.key)
            .collect();
        gone.extend(ready);
        left.retain(|l| !gone.contains(l.key));
        assert!(
            left.len() < before,
            "a cycle among {:?}",
            left.iter().map(|l| l.key).collect::<Vec<_>>()
        );
    }
}

/// What a lens rests on: what it is made of.
fn rests_on(key: &str) -> Vec<&'static str> {
    lens(key).map_or(Vec::new(), |l| l.built_from.to_vec())
}

#[test]
fn everything_that_is_not_mathematics_rests_on_mathematics() {
    for l in lenses() {
        if l.level == Level::Mathematics {
            assert!(l.scale.is_none(), "{}", l.key);
            continue;
        }
        assert!(!rests_on(l.key).is_empty(), "{} rests on nothing", l.key);
        assert!(l.scale.is_some(), "{} has no size", l.key);
        // What it is made of or uses, and what those rest on, down to mathematics.
        let (mut seen, mut open) = (HashSet::new(), vec![l.key]);
        while let Some(k) = open.pop() {
            for r in rests_on(k) {
                if seen.insert(r) {
                    open.push(r);
                }
            }
        }
        assert!(
            seen.iter()
                .any(|k| lens(k).is_some_and(|b| b.level == Level::Mathematics)),
            "{} does not reach mathematics",
            l.key
        );
    }
}

#[test]
fn every_declaration_is_true_the_model_holds_and_runs_what_it_is_built_from() {
    for l in lenses() {
        // A part run as a law it calls (`universe_core::law`) is run, not held: called as the
        // model is built (a constant of the form made by a lower concept's law) or as it runs.
        let (mut m, called) = crate::law::tally(|| {
            let mut m = l.start(11);
            run(m.as_mut(), 30);
            let _ = m.observables();
            m
        });
        let held: HashSet<&str> = m.parts().iter().map(|(k, _)| *k).collect();
        let mut runs: HashSet<&str> = held
            .iter()
            .copied()
            .chain(called.iter().map(|a| a.key))
            .collect();
        let declared: HashSet<&str> = l.built_from.iter().copied().collect();
        // A law some row calls only once the run has settled (a resistance measured after
        // enough electrons crossed, a line once both its levels are found) is heard over the
        // gate's twenty seconds, on a run of its own: the parts are watched moving on this one.
        if !declared.is_subset(&runs) {
            let ((), later) = crate::law::tally(|| {
                let mut m = l.start(11);
                for _ in 0..20 * 60 {
                    run(m.as_mut(), 1);
                    let _ = m.observables();
                }
            });
            runs.extend(later.iter().map(|a| a.key));
        }
        assert!(
            held.is_subset(&declared) && declared.is_subset(&runs),
            "{}: holds {held:?}, calls {:?}, declares {declared:?}",
            l.key,
            called.iter().map(|a| a.key).collect::<Vec<_>>()
        );
        // Each part is the lens it says it is, and it is run: its picture or numbers move.
        let before: Vec<(Vec<Observable>, Stage)> = m
            .parts()
            .iter()
            .map(|(_, p)| {
                let mut s = Stage::default();
                p.draw(&mut s);
                (p.observables(), s)
            })
            .collect();
        let mut moved = vec![false; before.len()];
        for _ in 0..120 {
            run(m.as_mut(), 1);
            for (((_, p), (obs, stage)), seen) in m.parts().iter().zip(&before).zip(&mut moved) {
                let mut s = Stage::default();
                p.draw(&mut s);
                *seen |= p.observables() != *obs || s != *stage;
            }
        }
        for ((key, p), seen) in m.parts().iter().zip(&moved) {
            let mut s = Stage::default();
            p.draw(&mut s);
            assert!(!s.sprites.is_empty(), "{} > {key} draws nothing", l.key);
            assert!(seen, "{} does not run its {key}", l.key);
        }
    }
}

#[test]
fn every_lens_runs_finite_and_the_same_twice() {
    for l in lenses() {
        let go = || {
            let mut m = l.start(7);
            run(m.as_mut(), 200);
            m.poke();
            run(m.as_mut(), 100);
            let mut stage = Stage::default();
            m.draw(&mut stage);
            (m.observables(), stage, m.plot())
        };
        let (obs, stage, plot) = go();
        assert!(!obs.is_empty() && !stage.sprites.is_empty(), "{}", l.key);
        for o in &obs {
            assert!(
                o.value().is_finite(),
                "{}: {} is {}",
                l.key,
                o.name(),
                o.value()
            );
            assert!(
                o.predicted().is_none_or(f64::is_finite),
                "{}: {}",
                l.key,
                o.name()
            );
        }
        for s in &stage.sprites {
            let all = [s.a[0], s.a[1], s.b[0], s.b[1], s.size, s.alpha, s.glow];
            assert!(all.iter().all(|v| v.is_finite()), "{}: {s:?}", l.key);
        }
        assert!(
            plot.x.max > plot.x.min && plot.y.max > plot.y.min,
            "{}",
            l.key
        );
        assert!(
            plot.series.iter().any(|s| s.theory),
            "{}: no law to compare with",
            l.key
        );
        for s in &plot.series {
            assert!(
                s.points.iter().flatten().all(|v| v.is_finite()),
                "{}: {}",
                l.key,
                s.name
            );
        }
        assert!(
            (obs, stage, plot) == go(),
            "{} differs on a second run",
            l.key
        );
    }
}

/// A switch sent in the state it is already in changes nothing: the run does not start again.
/// Each switch of every lens is sent on, the run goes on (8 s: long enough that what a run keeps,
/// a dose response's tried doses after 6 s, is there), then each is sent on again.
#[test]
fn a_switch_sent_in_the_state_it_is_in_changes_nothing() {
    let mut moved = Vec::new();
    for lens in lenses() {
        let mut m = (lens.make)(1);
        for i in 0..lens.switches.len() {
            m.switch(i, true);
        }
        for _ in 0..160 {
            m.step(crate::dt!(0.05));
        }
        let before = format!("{:?}", m.observables());
        for i in 0..lens.switches.len() {
            m.switch(i, true);
        }
        if format!("{:?}", m.observables()) != before {
            moved.push(lens.key);
        }
    }
    assert!(moved.is_empty(), "{moved:?}");
}

/// A frame of no time keeps nothing more: every measured curve of a lens's plot, and of each
/// part's inside it, has the points it had, but for its newest (which a frame may bring up to
/// date, never add to); every law's curve as many points (a law kept as it runs adds none);
/// every scene holds as much as it did; and once brought up to date, every row reads as it did
/// (a history, a trace, a sample or a count is kept only as the model's own time goes on).
#[test]
fn a_frame_of_no_time_keeps_nothing_more() {
    // Each curve's points but its newest, and their count; each scene's size (as printed, so
    // a value that is not a number is the same as itself).
    fn kept(m: &dyn Model, out: &mut Vec<String>) {
        for s in m.plot().series {
            let n = s.points.len();
            // A law's curve may be drawn afresh from the state; it is counted, not compared.
            let old = (!s.theory).then(|| s.points.get(..n.saturating_sub(1)).unwrap_or_default());
            out.push(format!("{} {n} {old:?}", s.name));
        }
        out.push(format!("{:?}", m.solid().map(|s| s.data.len())));
        for (_, p) in m.parts() {
            kept(p, out);
        }
    }
    fn rows(m: &dyn Model, out: &mut Vec<String>) {
        out.push(format!("{:?}", m.observables()));
        for (_, p) in m.parts() {
            rows(p, out);
        }
    }
    let mut more = Vec::new();
    for l in lenses() {
        let mut m = l.start(9);
        run(m.as_mut(), 120);
        let (mut before, mut after) = (Vec::new(), Vec::new());
        kept(m.as_ref(), &mut before);
        for _ in 0..5 {
            m.step(crate::dt!(0.));
        }
        kept(m.as_ref(), &mut after);
        // Its rows (and every part's), brought up to date by the frames of no time above, read
        // the same after more of them.
        let (mut read, mut again) = (Vec::new(), Vec::new());
        rows(m.as_ref(), &mut read);
        for _ in 0..5 {
            m.step(crate::dt!(0.));
        }
        rows(m.as_ref(), &mut again);
        if before != after || read != again {
            more.push(l.key);
        }
    }
    assert!(more.is_empty(), "kept more with no time: {more:?}");
}

/// A run started again owes nothing of the last run's trial: on every lens that carries the
/// part of a trial or a tick to the next frame, a little over half a trial's time, the
/// lens's push (a fresh run), then half a trial's time read as the push then half a trial's
/// time from the start (no trial yet), never as the carried part made whole (one trial).
/// Each lens with its trials a second at its start.
#[test]
fn a_run_started_again_owes_no_part_of_a_trial() {
    let lenses_and_rates: &[(&str, f64)] = &[
        ("entropy-of-mixing", 60. * 400.),
        ("moles", 40.),
        ("titration", 8.),
        ("copying-cycles", 1.6),
        ("linkage", 30.),
        ("three-forms", 12.),
        ("x-linked", 12.),
        ("cell-cycle", 150.),
        ("cell-size", 600.),
        ("endocrine-axis", 120.),
        ("gene-expression", 200.),
        ("lac-operon", 200.),
        ("recency", 6.),
        ("spacing", 3.),
        ("conformity", 90.),
        ("signal-detection", 120.),
        ("weber", 2400.),
        ("absolute-threshold", 60.),
        ("blocking", 4.),
        ("learning", 4.),
        ("paired-tone", 240.),
        ("recognition", 3.),
        ("renewal", 10.),
        ("visual-search", 240.),
        ("decision", 120.),
        ("hick", 240.),
        ("screening", 400.),
        ("agreement", 12.),
        ("mobility", 2.5),
        ("walking-town", 36.),
        ("crowd", 30.),
        ("inequality", 400_000.),
        ("voters", 6000.),
        ("cascade", 5.),
        ("screening-access", 400.),
        ("coin", 30.),
        ("random-walk", 24.),
        ("fick", 240.),
        ("sound", 100_000.),
        ("ohm", 240.),
        ("polariser", 120.),
        ("mass-spec", 40.),
        ("membrane-potential", 250.),
        ("bond-enthalpy", 100.),
        ("electron-geometry", 80.),
    ];
    let mut owed = Vec::new();
    for (key, rate) in lenses_and_rates {
        let Some(l) = lens(key) else {
            owed.push(format!("{key}: no such lens"));
            continue;
        };
        // In steps of no more than a twentieth of a second (a frame takes at most a tenth).
        let go = |m: &mut dyn Model, secs: f64| {
            let n = (secs / 0.05).ceil().max(1.);
            for _ in 0..n as usize {
                m.step(crate::Dt::new(secs / n).unwrap());
            }
        };
        let half = 0.5 / rate;
        let mut carried = (l.make)(1);
        go(carried.as_mut(), 1.2 * half);
        carried.poke();
        go(carried.as_mut(), half);
        let mut fresh = (l.make)(1);
        fresh.poke();
        go(fresh.as_mut(), half);
        let (a, b) = (
            format!("{:?}{:?}", carried.observables(), carried.plot()),
            format!("{:?}{:?}", fresh.observables(), fresh.plot()),
        );
        if a != b {
            owed.push((*key).to_owned());
        }
    }
    assert!(owed.is_empty(), "{owed:?}");
}

#[test]
fn every_corner_of_every_lens_and_every_switch_runs() {
    // Every lens is run to its end, and every one that fails is named.
    let mut wrong = Vec::new();
    for l in lenses() {
        assert!(!l.title.is_empty());
        for p in l.params {
            assert!(
                p.min() < p.max() && (p.min()..=p.max()).contains(&p.start()),
                "{}: {}",
                l.key,
                p.name()
            );
        }
        let n_params = l.params.len().min(4);
        let all_hi = (1usize << n_params).saturating_sub(1);
        let even_hi = 0b0101 & all_hi;
        let odd_hi = 0b1010 & all_hi;
        let mut corners = vec![0usize];
        for c in [all_hi, even_hi, odd_hi] {
            if !corners.contains(&c) { corners.push(c); }
        }
        for corner in corners {
            let values: Vec<f64> = l
                .params
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    if corner >> i & 1 == 1 {
                        p.max()
                    } else {
                        p.min()
                    }
                })
                .collect();
            let mut m = l.start(3);
            m.set(&values);
            for s in 0..l.switches.len() {
                m.switch(s, corner % 2 == 0);
            }
            run(m.as_mut(), 15);
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let plot = m.plot();
            let finite = m
                .observables()
                .iter()
                .all(|o| o.value().is_finite() && o.predicted().is_none_or(f64::is_finite));
            let ranged = plot.x.max > plot.x.min && plot.y.max > plot.y.min;
            let drawn = stage.sprites.iter().all(|s| {
                [s.a[0], s.a[1], s.b[0], s.b[1], s.size, s.alpha, s.glow]
                    .iter()
                    .all(|v| v.is_finite())
            });
            for (ok, what) in [
                (finite, "a row not finite"),
                (ranged, "a plot with no range"),
                (drawn, "a sprite not finite"),
            ] {
                if !ok {
                    wrong.push(format!("{} at {values:?}: {what}", l.key));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_hand_on_the_stage_takes_hold_of_a_real_parameter() {
    for l in lenses() {
        let m = l.start(2);
        for i in 0..=16 {
            for j in 0..=10 {
                if let Some((index, v)) = m.grab([0.1 * i as f32, 0.1 * j as f32]) {
                    assert!(index < l.params.len() && v.is_finite(), "{}", l.key);
                }
            }
        }
    }
}

#[test]
fn no_concept_of_physics_has_the_key_of_another_levels_lens() {
    for c in crate::phys::spine::SPINE {
        if let Some(l) = crate::lens(c.key) {
            assert_eq!(
                l.level,
                Level::Physics,
                "{} is a key of {:?}",
                c.key,
                l.level
            );
        }
    }
}

#[test]
fn each_level_lists_only_its_own_lenses() {
    let math = crate::math::LENSES.iter().map(|l| (*l, Level::Mathematics));
    let phys = crate::phys::LENSES.iter().map(|l| (*l, Level::Physics));
    for (list, level) in math.chain(phys).chain([
        (crate::chem::LENSES, Level::Chemistry),
        (crate::bio::LENSES, Level::Biology),
        (crate::psych::LENSES, Level::Psychology),
        (crate::socio::LENSES, Level::Sociology),
    ]) {
        for l in list {
            assert_eq!(l.level, level, "{}", l.key);
        }
    }
}

#[test]
fn every_lens_serves_one_topic_and_mathematics_is_its_own() {
    for l in lenses() {
        assert!(
            TOPICS.iter().any(|(t, _)| *t == l.topic),
            "{}: {}",
            l.key,
            l.topic
        );
        assert_eq!(l.level == Level::Mathematics, l.topic == "M", "{}", l.key);
    }
}

#[test]
fn there_are_many_lenses_at_the_bottom() {
    let count = |level| lenses().iter().filter(|l| l.level == level).count();
    assert!(count(Level::Mathematics) >= 12);
}

/// Follow a chain of keys down through the parts of a running model.
fn chain(top: &str, keys: &[&str]) -> bool {
    let Some(l) = lens(top) else { return false };
    let mut m = l.start(5);
    run(m.as_mut(), 10);
    fn down(m: &dyn Model, keys: &[&str]) -> bool {
        match keys.split_first() {
            None => true,
            Some((k, rest)) => m.parts().iter().any(|(key, p)| key == k && down(*p, rest)),
        }
    }
    down(m.as_ref(), keys)
}

#[test]
fn the_long_chains_are_there_in_the_running_world() {
    assert!(chain(
        "drug-clearance",
        &["first-order", "radioactive-decay", "exponential"]
    ));
    assert!(chain(
        "inhibition",
        &[
            "enzyme",
            "equilibrium",
            "meetings",
            "gas-speeds",
            "collisions",
            "vector-sum"
        ]
    ));
    assert!(chain(
        "synapses",
        &[
            "action-potential",
            "membrane-potential",
            "nernst",
            "mass-action",
            "small-step"
        ]
    ));
    assert!(chain(
        "osmosis",
        &["pressure", "gas-speeds", "collisions", "vector-sum"]
    ));
    assert!(!chain("drug-clearance", &["meetings"]));
}

/// Run a lens with one ingredient taken away; the largest relative miss of a prediction.
fn miss(key: &str, switch: usize, on: bool, steps: usize) -> f64 {
    let Some(l) = lens(key) else { return f64::NAN };
    let mut m = l.start(9);
    m.switch(switch, on);
    run(m.as_mut(), steps);
    m.observables()
        .iter()
        .filter_map(|o| {
            o.predicted()
                .map(|p| (o.value() - p).abs() / p.abs().max(o.value().abs()).max(1e-9))
        })
        .fold(0., f64::max)
}

#[test]
fn taking_an_ingredient_away_breaks_the_law_above_it() {
    for (key, steps) in [
        ("equilibrium", 1200),
        ("beer-lambert", 600),
        ("haemoglobin", 900),
        ("double-slit", 60),
    ] {
        // The double slit's second slit, by its name: the parts before it move as it grows.
        let form = phys::optics::double_slit_form();
        let slit = (key == "double-slit")
            .then(|| {
                form.parts().iter().position(|&i| {
                    form.nodes
                        .get(i)
                        .and_then(|n| n.part)
                        .is_some_and(|p| p.name == "second slit")
                })
            })
            .flatten()
            .unwrap_or(0);
        let (with, without) = (miss(key, slit, true, steps), miss(key, slit, false, steps));
        assert!(
            without > 0.1 && without > 2. * with,
            "{key}: {with} with, {without} without"
        );
    }
}

/// Every part a lens reaches can have its own ingredients taken away inside the running lens,
/// and the lens runs on finite.
#[test]
fn ingredients_taken_away_inside_keep_every_lens_finite() {
    fn paths(m: &dyn Model, here: &[usize], out: &mut Vec<(Vec<usize>, &'static str)>) {
        if here.len() >= 3 {
            return;
        }
        for (i, (k, p)) in m.parts().iter().enumerate() {
            let next = [here, &[i]].concat();
            out.push((next.clone(), k));
            paths(*p, &next, out);
        }
    }
    let mut reached = 0;
    for l in lenses() {
        let mut m = l.start(5);
        let mut found = Vec::new();
        paths(m.as_ref(), &[], &mut found);
        for (path, key) in found {
            if !reaches(m.as_ref(), &path, Hand::Switch) {
                continue;
            }
            let Some(part) = lens(key) else { continue };
            for i in 0..part.switches.len() {
                reached += 1;
                assert!(
                    change_inside(
                        m.as_mut(),
                        &path,
                        Change::Switch {
                            index: i,
                            on: false
                        }
                    ),
                    "{} {path:?} {i}",
                    l.key
                );
                run(m.as_mut(), 30);
                for o in m.observables() {
                    assert!(
                        o.value().is_finite(),
                        "{} {path:?} {i}: {}",
                        l.key,
                        o.name()
                    );
                }
                assert!(change_inside(
                    m.as_mut(),
                    &path,
                    Change::Switch { index: i, on: true }
                ));
            }
        }
    }
    assert!(reached >= 10, "{reached}");
}

/// Each printed starting value is the slider's start, and the pinned text says it.
#[test]
fn printed_defaults_are_the_sources_numbers() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../corpus/openstax/");
    for (key, source, values) in PRINTED {
        let l = lens(key).unwrap_or_else(|| panic!("{key}"));
        let mut names = source.split(':').skip(1);
        let (book, module) = (
            names.next().unwrap_or_default(),
            names.next().unwrap_or_default(),
        );
        let path = format!("{root}{book}/{module}.cnxml");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        for (name, words) in *values {
            assert!(text.contains(words), "{source}: {words}");
            let p = l
                .params
                .iter()
                .find(|p| p.name() == *name)
                .unwrap_or_else(|| panic!("{name}"));
            let number: f64 = words
                .split_whitespace()
                .find_map(|w| w.parse().ok())
                .unwrap_or_else(|| panic!("{words}"));
            assert_eq!(p.start(), number, "{key}: {name}");
        }
    }
}

#[test]
#[allow(deprecated)] // an observable of no unit, to judge by itself
fn counted_values_are_judged_by_their_chance_spread() {
    // 28 counted where 21 are expected is 1.5 standard deviations of chance: agreement.
    let o = Observable::new("count", 28.)
        .against(21.)
        .spread(21f64.sqrt());
    assert!(o.off().is_some_and(|f| f <= 0.05));
    // Ten standard deviations off is not, and without a spread the share is used.
    let far = Observable::new("count", 21. + 10. * 21f64.sqrt())
        .against(21.)
        .spread(21f64.sqrt());
    assert!(far.off().is_some_and(|f| f > 0.2));
    let plain = Observable::new("x", 1.1).against(1.);
    assert!(plain.off().is_some_and(|f| (f - 0.1 / 1.1).abs() < 1e-12));
}

/// A part's place in the picture is inside the picture, and there are no more places than parts.
#[test]
fn every_place_where_a_part_is_at_work_is_in_the_picture() {
    let mut placed = 0;
    for l in lenses() {
        let mut m = l.start(4);
        run(m.as_mut(), 20);
        let spots = m.spots();
        assert!(spots.len() <= m.parts().len(), "{}", l.key);
        for [x, y] in spots.into_iter().flatten() {
            placed += 1;
            assert!(
                (0. ..=WIDTH).contains(&x) && (0. ..=HEIGHT).contains(&y),
                "{}: {x} {y}",
                l.key
            );
        }
    }
    assert!(placed >= 50, "{placed}");
}

/// The link gate over every lens: each switch breaks the rows it names, against a prediction
/// that does not read it, and every part above mathematics (not a helper) is removed by one.
/// The exemptions are exactly the lenses that fail, so the list can only shrink. Checked in
/// [`PARTS`] parts of the lenses, each its own test, so each stays under ten minutes.
fn links_of_part_are_proven_or_listed_unproven(part: usize) {
    // The registry first: run alone, nothing else in this process has filled it.
    let all = lenses();
    let verdicts = crate::gate::judge_part(part, PARTS);
    assert_eq!(
        verdicts.len(),
        (all.len() + PARTS - 1 - part) / PARTS,
        "every lens of the part is judged"
    );
    let mut wrong = Vec::new();
    for v in verdicts {
        let listed = crate::gate::UNPROVEN.iter().any(|(k, _)| *k == v.key);
        match (v.passes(), listed) {
            (true, true) => wrong.push(format!("{}: passes, take it off UNPROVEN", v.key)),
            (false, false) => wrong.push(format!("{}: {}", v.key, v.faults().join("; "))),
            _ => {}
        }
    }
    for (k, _) in crate::gate::UNPROVEN {
        assert!(lens(k).is_some(), "{k}");
    }
    println!("{} lenses exempted", crate::gate::UNPROVEN.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// A part a form is made of is that part's own law running, marked at the one place the part
/// offers its law (`Lens::offer`, `gate::refused_marks`): a mark on fixed numbers, on a
/// slider, or on arithmetic typed again is refused (the core's fixtures,
/// `gate::tests::a_part_marked_*`), and no lens has one.
#[test]
fn a_part_is_marked_only_where_its_own_law_runs() {
    // The registry first: the gate finds a part's own lens there.
    let all = lenses();
    let mut wrong = Vec::new();
    for l in all {
        for (_, k, why) in crate::gate::refused_marks(l) {
            wrong.push(format!("{} {k}: {why}", l.key));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Every part node of every form is read by a row ([`crate::gate::instances_unread`]): asked
/// wrong alone, some row leaves its law; a part run for nothing but the picture or a card is
/// no part. No lens is excepted. In [`PARTS`] parts, each its own test.
fn instances_of_part_are_read(part: usize) {
    // The registry first: run alone, nothing else in this process has filled it, and the rule
    // would judge no lens and pass.
    let all = lenses();
    let judged = crate::gate::instances_unread_part(part, PARTS);
    assert_eq!(
        judged.len(),
        (all.len() + PARTS - 1 - part) / PARTS,
        "every lens of the part is judged"
    );
    let found: Vec<_> = judged.into_iter().filter(|(_, n)| *n > 0).collect();
    assert!(found.is_empty(), "unread part nodes, by lens: {found:?}");
}

/// How many parts the long checks over every lens (the link gate, the slider check) are run in.
pub const PARTS: usize = 16;

macro_rules! part_tests {
    ($fn:ident; $($name:ident => $i:expr),+ $(,)?) => {
        $(#[test] fn $name() { $fn($i); })+
    };
}

part_tests!(instances_of_part_are_read;
    every_part_node_is_read_by_a_row_part_1_of_16 => 0,
    every_part_node_is_read_by_a_row_part_2_of_16 => 1,
    every_part_node_is_read_by_a_row_part_3_of_16 => 2,
    every_part_node_is_read_by_a_row_part_4_of_16 => 3,
    every_part_node_is_read_by_a_row_part_5_of_16 => 4,
    every_part_node_is_read_by_a_row_part_6_of_16 => 5,
    every_part_node_is_read_by_a_row_part_7_of_16 => 6,
    every_part_node_is_read_by_a_row_part_8_of_16 => 7,
    every_part_node_is_read_by_a_row_part_9_of_16 => 8,
    every_part_node_is_read_by_a_row_part_10_of_16 => 9,
    every_part_node_is_read_by_a_row_part_11_of_16 => 10,
    every_part_node_is_read_by_a_row_part_12_of_16 => 11,
    every_part_node_is_read_by_a_row_part_13_of_16 => 12,
    every_part_node_is_read_by_a_row_part_14_of_16 => 13,
    every_part_node_is_read_by_a_row_part_15_of_16 => 14,
    every_part_node_is_read_by_a_row_part_16_of_16 => 15,
);

part_tests!(links_of_part_are_proven_or_listed_unproven;
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_1_of_16 => 0,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_2_of_16 => 1,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_3_of_16 => 2,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_4_of_16 => 3,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_5_of_16 => 4,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_6_of_16 => 5,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_7_of_16 => 6,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_8_of_16 => 7,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_9_of_16 => 8,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_10_of_16 => 9,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_11_of_16 => 10,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_12_of_16 => 11,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_13_of_16 => 12,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_14_of_16 => 13,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_15_of_16 => 14,
    every_link_is_proven_by_taking_its_part_away_or_is_listed_unproven_part_16_of_16 => 15,
);

/// The gate refuses a lens that types a lower concept's law again in its own file instead of
/// calling it (the census's `inline-law`), unless a rule of `census/honest.tsv` for that very
/// lens and operation says why no call there could be proven.
#[test]
fn no_lens_types_a_lower_concepts_law_again_unless_it_says_why() {
    let paths = census::source::paths().unwrap_or_default();
    let mut refused = Vec::new();
    for l in census::covered() {
        let Some(path) = paths.get(l.key) else {
            continue;
        };
        let m = l.start(1);
        for (what, n) in census::inline_laws(m.as_ref(), l.key, path) {
            let what = format!("{what} ×{n}");
            if census::honest("inline-law", l.key, &what).is_none() {
                refused.push(format!(
                    "{}: {what}: call its concept's entry or law",
                    l.key
                ));
            }
        }
    }
    assert!(!paths.is_empty(), "no lens files found");
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

/// Every bind names a part the lens is built from and parameters both lenses have, and a value
/// carried down and back up comes back to itself.
#[test]
fn every_bind_joins_real_parameters_and_carries_both_ways() {
    let mut binds = 0;
    for l in lenses() {
        for b in l.binds {
            binds += 1;
            assert!(l.built_from.contains(&b.part), "{}: {}", l.key, b.part);
            let part = lens(b.part).unwrap_or_else(|| panic!("{}", b.part));
            assert!(
                b.low < part.params.len() && b.high < l.params.len(),
                "{}",
                l.key
            );
            let values = l.defaults();
            let down = b.lower(&values).unwrap_or(f64::NAN);
            let up = b.higher(down, &values).unwrap_or(f64::NAN);
            let start = values.get(b.high).copied().unwrap_or(f64::NAN);
            assert!(
                (up / start - 1.).abs() < 1e-3,
                "{}: {start} -> {down} -> {up}",
                l.key
            );
        }
    }
    assert!(binds >= 3, "{binds}");
}

/// Predictions of a model's rows, by name.
fn predictions(m: &dyn Model) -> Vec<(&'static str, f64)> {
    m.observables()
        .iter()
        .filter_map(|o| o.predicted().map(|p| (o.name(), p)))
        .collect()
}

fn moved(before: &[(&str, f64)], after: &[(&str, f64)], by: f64) -> bool {
    before.iter().any(|(n, b)| {
        after
            .iter()
            .any(|(m, a)| m == n && (a - b).abs() > by * b.abs().max(1e-12))
    })
}

/// A part's slider changed from inside the running lens: where the lens binds it, the change
/// comes up to the lens's own value, the lens's rows change, and the part inside runs at it.
#[test]
fn a_part_changed_from_inside_carries_up_to_the_lens() {
    for (key, part, low, to, high, expect) in [
        ("pressure", "gas-speeds", 0, 600., 0, 600.),
        (
            "first-order",
            "radioactive-decay",
            0,
            2.,
            0,
            std::f64::consts::LN_2 / 2.,
        ),
        ("inhibition", "enzyme", 0, 80., 0, 80.),
    ] {
        let l = lens(key).unwrap_or_else(|| panic!("{key}"));
        let mut m = l.start(3);
        run(m.as_mut(), 600);
        let values = l.defaults();
        let at = m
            .parts()
            .iter()
            .position(|(k, _)| *k == part)
            .unwrap_or_else(|| panic!("{key} holds no {part}"));
        assert!(
            reaches(m.as_ref(), &[at], Hand::Set),
            "{key} cannot set its {part}"
        );
        let before = predictions(m.as_ref());
        let part_before = m
            .parts()
            .get(at)
            .map(|(_, p)| predictions(*p))
            .unwrap_or_default();
        let mut inner = l.part_values(part, &values, None);
        if let Some(v) = inner.get_mut(low) {
            *v = to;
        }
        let lifted = l.lifted(part, &values, &inner);
        let got = lifted.get(high).copied().unwrap_or(f64::NAN);
        assert!(
            (got / expect - 1.).abs() < 1e-9,
            "{key}: {got} for {expect}"
        );
        m.set(&lifted);
        assert!(change_inside(m.as_mut(), &[at], Change::Set(&inner)));
        run(m.as_mut(), 1800);
        let after = predictions(m.as_ref());
        assert!(
            moved(&before, &after, 0.2),
            "{key}: {before:?} -> {after:?}"
        );
        let part_after = m
            .parts()
            .get(at)
            .map(|(_, p)| predictions(*p))
            .unwrap_or_default();
        assert!(moved(&part_before, &part_after, 0.2), "{key} > {part}");
        // And back down: the lens's new value gives the part the value set inside.
        let back = l.part_values(part, &lifted, Some(&inner));
        assert!((back.get(low).copied().unwrap_or(f64::NAN) / to - 1.).abs() < 1e-6);
    }
}

/// A part's own parameter the lens does not bind is set on the very instance inside it.
#[test]
fn a_parameter_only_the_part_has_is_set_on_the_instance_inside() {
    let Some(l) = lens("inhibition") else { return };
    let mut m = l.start(3);
    run(m.as_mut(), 600);
    let before = predictions(m.as_ref());
    let mut inner = l.part_values("enzyme", &l.defaults(), None);
    if let Some(kcat) = inner.get_mut(1) {
        *kcat = 30.;
    }
    assert!(change_inside(m.as_mut(), &[0], Change::Set(&inner)));
    run(m.as_mut(), 1200);
    assert!(moved(&before, &predictions(m.as_ref()), 0.5));
}

/// Every lens of mathematics and of physics stands on exactly one branch of its level, every
/// branch's key is a lens of that level, every lens has a shelf that exists, and the shelves'
/// names are all different (the map finds a sector by its name).
#[test]
fn every_lens_has_one_shelf_and_mathematics_and_physics_one_branch() {
    let levels = [
        (crate::Level::Mathematics, crate::math::branches()),
        (crate::Level::Physics, crate::phys::branches()),
    ];
    for l in crate::lenses() {
        for (level, branches) in &levels {
            let on: Vec<&str> = branches
                .iter()
                .filter(|(_, keys)| keys.contains(&l.key))
                .map(|(b, _)| *b)
                .collect();
            let want = usize::from(l.level == *level);
            assert_eq!(on.len(), want, "{}: {on:?}", l.key);
        }
        assert!(crate::shelf(l) < crate::shelves().len(), "{}", l.key);
        let (_, name) = crate::shelves()
            .get(crate::shelf(l))
            .copied()
            .unwrap_or_default();
        let branch = match l.level {
            crate::Level::Mathematics => crate::math::branches(),
            crate::Level::Physics => crate::phys::branches(),
            _ => &[],
        };
        if let Some((b, _)) = branch.iter().find(|(_, keys)| keys.contains(&l.key)) {
            assert_eq!(name, *b, "{}", l.key);
        } else {
            assert_eq!(name, l.level.name(), "{}", l.key);
        }
    }
    for (level, branches) in &levels {
        for (_, keys) in *branches {
            for k in keys {
                assert!(crate::lens(k).is_some_and(|l| l.level == *level), "{k}");
            }
        }
    }
    let names: Vec<&str> = crate::shelves().iter().map(|(_, n)| *n).collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len(), "{names:?}");
}

/// Brackets only where a looser formula sits in a tighter one, never doubled, in the formed
/// lenses of mathematics.
#[test]
fn the_printed_formula_of_a_formed_lens_has_no_doubled_brackets() {
    for f in [
        math::fourier_form(),
        math::geometric_form(),
        math::wave_form(),
    ] {
        let all: Vec<String> = (0..f.nodes.len()).map(|i| f.show(i)).collect();
        assert!(all.iter().all(|s| !algebra_doubled(s)), "{all:?}");
        assert!(
            all.iter().any(|s| s == "a(k) = 4/(π·(2·k − 1))"
                || s == "δ²u = u(j − 1) + u(j + 1) − 2·u"
                || s.starts_with("x = x(n+1) after")),
            "{all:?}"
        );
    }
}

fn algebra_doubled(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    let close = |from: usize| {
        let mut depth = 0;
        for (k, ch) in c.iter().enumerate().skip(from) {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(k);
                    }
                }
                _ => {}
            }
        }
        None
    };
    (0..c.len().saturating_sub(1)).any(|k| {
        c[k] == '(' && c[k + 1] == '(' && close(k + 1).is_some_and(|e| close(k) == Some(e + 1))
    })
}

#[test]
fn every_ensemble_runs_the_same_for_the_same_seed_and_otherwise_not() {
    use crate::Model;
    use crate::math::{BELL_SPEC, COUNT_SPEC, GALTON_SPEC, MEANS_SPEC, SETTLE_SPEC, WALK_SPEC};
    let specs: [(&'static algebra::Spec, &[crate::Param]); 8] = [
        (&WALK_SPEC, crate::math::RANDOM_WALK.params),
        (&BELL_SPEC, crate::math::GAUSSIAN.params),
        (&GALTON_SPEC, crate::math::BINOMIAL.params),
        (&MEANS_SPEC, crate::math::SAMPLE_MEANS.params),
        (&SETTLE_SPEC, crate::math::LARGE_NUMBERS.params),
        (&COUNT_SPEC, crate::math::POISSON.params),
        (&phys::gas_demo::GAS_SPEC, phys::gas_demo::GAS_PARAMS),
        (&socio::town_demo::TOWN_SPEC, socio::town_demo::TOWN_PARAMS),
    ];
    for (spec, params) in specs {
        let run = |seed: u64| {
            let mut m = algebra::Algebra::seeded(spec, params, seed);
            for _ in 0..90 {
                m.step(crate::dt!(1. / 60.));
            }
            (m.run.tick, m.run.held.clone(), m.observables())
        };
        let (a, b, c) = (run(3), run(3), run(4));
        assert!(a.0 > 0, "{}", spec.h.s());
        assert_eq!(a, b);
        assert_ne!((a.1, a.2), (c.1, c.2));
    }
}

/// A part that names its lens is offered as that lens: the holder's parts carry it, it runs
/// with the holder, and taking it away breaks a row the gate reads, so the link is proven.
#[test]
fn a_part_that_names_its_lens_is_that_lens_and_its_link_is_proven() {
    use crate::Removes;
    for (key, part) in [
        ("terminal-speed", "weight"),
        ("potential-energy", "weight"),
        ("free-fall", "constant-acceleration"),
        ("orbit", "universal-gravitation"),
    ] {
        let lens = crate::lens(key).unwrap_or_else(|| panic!("{key}"));
        assert!(lens.built_from.contains(&part), "{key}");
        let mut m = lens.start(5);
        let before = m
            .parts()
            .iter()
            .find(|(k, _)| *k == part)
            .map(|(_, p)| p.observables());
        assert!(before.is_some(), "{key} offers no {part}");
        for _ in 0..60 {
            m.step(crate::dt!(1. / 60.));
        }
        let after = m
            .parts()
            .iter()
            .find(|(k, _)| *k == part)
            .map(|(_, p)| p.observables());
        assert_ne!(before, after, "{key}: its {part} does not run");
        let v = crate::gate::judge(lens);
        assert!(
            v.switches
                .iter()
                .any(|s| s.removes == Removes::Part(part) && s.faults.is_empty()),
            "{key} > {part}: {:?}",
            v.switches.iter().map(|s| &s.faults).collect::<Vec<_>>()
        );
    }
}

/// The ladder of crates, lowest first: each may depend only on crates before it.
const LADDER: [&str; 8] = [
    "universe-core",
    "universe-math",
    "universe-physics",
    "universe-chemistry",
    "universe-biology",
    "universe-psychology",
    "universe-sociology",
    "universe",
];

/// Every dependency of a crate on the ladder points down it: an edge to the same or a higher
/// rung is named. `graph` is each package's name with the names of its dependencies.
fn ladder_points_down(graph: &[(String, Vec<String>)]) -> Result<(), String> {
    let rank = |name: &str| LADDER.iter().position(|l| *l == name);
    for (package, deps) in graph {
        let Some(own) = rank(package) else { continue };
        for d in deps {
            if rank(d).is_some_and(|r| r >= own) {
                return Err(format!("{package} depends on {d}, not below it"));
            }
        }
    }
    Ok(())
}

fn workspace_graph() -> Vec<(String, Vec<String>)> {
    let out = std::process::Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--offline",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo metadata runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("metadata is JSON");
    v["packages"]
        .as_array()
        .expect("packages")
        .iter()
        .map(|p| {
            let deps = p["dependencies"]
                .as_array()
                .map(|d| {
                    d.iter()
                        .filter_map(|d| d["name"].as_str().map(str::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            (p["name"].as_str().unwrap_or("").to_owned(), deps)
        })
        .collect()
}

#[test]
fn the_crate_graph_only_points_down_the_ladder() {
    let graph = workspace_graph();
    for rung in LADDER {
        assert!(
            graph.iter().any(|(n, _)| n == rung),
            "{rung} is not in the workspace"
        );
    }
    assert_eq!(ladder_points_down(&graph), Ok(()));
    // Each level stands on the one just below it.
    for pair in LADDER.windows(2).skip(1).take(6) {
        let deps = &graph.iter().find(|(n, _)| n == pair[1]).expect("rung").1;
        assert!(
            deps.iter().any(|d| d == pair[0]),
            "{} is not on {}",
            pair[1],
            pair[0]
        );
    }
    // An upward edge injected anywhere fails it, and so does a level on itself.
    for (low, high) in [
        ("universe-math", "universe-physics"),
        ("universe-core", "universe-math"),
        ("universe-chemistry", "universe-biology"),
        ("universe-psychology", "universe-sociology"),
        ("universe-biology", "universe-biology"),
    ] {
        let mut bad = graph.clone();
        if let Some((_, deps)) = bad.iter_mut().find(|(n, _)| n == low) {
            deps.push(high.to_owned());
        }
        assert!(ladder_points_down(&bad).is_err(), "{low} -> {high} passed");
    }
}

/// Every lens made of a form, its board at 1280 by 800 and at the big screen's size:
/// the cards inside the board, apart from each other and from the object's box, and
/// grown, the grown card apart from the other cards and the object.
#[test]
fn cards_never_overlap_each_other_or_the_object() {
    let apart = |a: ([f32; 2], [f32; 2]), b: ([f32; 2], [f32; 2])| {
        a.1[0] <= b.0[0] + 1e-4
            || b.1[0] <= a.0[0] + 1e-4
            || a.1[1] <= b.0[1] + 1e-4
            || b.1[1] <= a.0[1] + 1e-4
    };
    let mut width = |t: &str, size: f32| t.chars().count() as f32 * size * 0.55;
    let mut seen = 0;
    for lens in lenses() {
        let model = (lens.make)(0);
        let Some(a) = model.algebra() else { continue };
        seen += 1;
        let plan = algebra::board::plan(a);
        let root = a.run.form.root;
        let panel = (plan.cards.contains(&root)
            && a.run.form.copies <= 1
            && a.run.form.every.is_none())
        .then(|| algebra::derived::size(&derivation(&a.run, root), &a.run.form, &mut width));
        for (bw, px) in [(932. / 640., 640.), (595. / 484., 484.)] {
            for (e, picked, panel) in [
                (0., None, None),
                (1., plan.cards.first().copied(), None),
                (1., Some(root), panel),
            ] {
                let b = algebra::board::layout(
                    &a.run.form,
                    &plan,
                    bw,
                    px,
                    &mut width,
                    e,
                    picked.map(|p| (p, panel)),
                );
                assert_eq!(b.cards.len(), plan.cards.len(), "{}", lens.key);
                for (k, c) in b.cards.iter().enumerate() {
                    assert!(
                        c.min[0] >= -1e-4
                            && c.min[1] >= -1e-4
                            && c.max[0] <= bw + 1e-4
                            && c.max[1] <= 1. + 1e-4,
                        "{} card {} out of the board",
                        lens.key,
                        c.node
                    );
                    assert!(
                        apart((c.min, c.max), b.fit.to),
                        "{} card {} on the object",
                        lens.key,
                        c.node
                    );
                    for d in b.cards.iter().skip(k + 1) {
                        assert!(
                            apart((c.min, c.max), (d.min, d.max)),
                            "{} {bw} {e}: cards {} and {} overlap",
                            lens.key,
                            c.node,
                            d.node
                        );
                    }
                }
            }
        }
    }
    assert!(seen >= 5);
}

#[test]
fn every_lens_has_a_key_and_a_title() {
    assert!(
        lenses()
            .iter()
            .all(|l| !l.key.is_empty() && !l.title.is_empty())
    );
}

/// Every place a formed lens gives by its letters ([`algebra::places`]) names a node of its
/// form: a letter that names none would leave its formula with no place on the stage.
#[test]
fn every_place_named_by_a_letter_is_a_node_of_the_form() {
    let mut missed = Vec::new();
    for l in lenses() {
        let mut m = l.start(1);
        m.step(crate::dt!(0.5));
        let Some(a) = m.algebra() else { continue };
        let ((), names) = algebra::missing_places(|| {
            (a.spec.places)(&a.run);
        });
        missed.extend(names.into_iter().map(|n| format!("{}: {n}", l.key)));
    }
    assert!(missed.is_empty(), "{missed:#?}");
}

/// Every lens made of a form: each node's unit is what its formula makes of its arguments'
/// units (the units the builder's types left, checked again at run time), and in physics and
/// above the named quantities carry units.
#[test]
fn every_formed_lens_has_units_that_fit_its_formulas() {
    let mut seen = 0;
    let mut with_units = 0;
    for l in lenses() {
        let m = (l.make)(0);
        let Some(a) = m.algebra() else { continue };
        seen += 1;
        let form = &a.run.form;
        assert_eq!(form.check_units(), Ok(()), "{}", l.key);
        let named: Vec<_> = form.nodes.iter().filter(|n| !n.name.is_empty()).collect();
        if l.level == Level::Mathematics {
            // A count's word and an angle's unit are mathematics' own; no other unit is.
            let own = |k: crate::units::Kind| {
                matches!(
                    k,
                    crate::units::Kind::Counted(_) | crate::units::Kind::Angle
                )
            };
            assert!(
                named
                    .iter()
                    .all(|n| n.unit.dim.is_one() && (n.unit.symbol.is_empty() || own(n.unit.kind))),
                "{}: mathematics names a unit",
                l.key
            );
        } else if named.iter().any(|n| !n.unit.dim.is_one()) {
            with_units += 1;
        }
    }
    assert!(seen >= 25, "{seen}");
    assert!(with_units >= 11, "{with_units}");
}

/// Every formed lens read by the symbolic core: each computed quantity's formula, as a tree in
/// the symbols it reads, has the value the run gives it and the dimension its type left.
#[test]
fn every_formed_lens_reads_as_trees_with_its_values_and_units() {
    use universe_core::sym;
    let mut checked = 0;
    for l in lenses() {
        let mut m = (l.make)(0);
        for _ in 0..30 {
            m.step(crate::dt!(1. / 60.));
        }
        let Some(a) = m.algebra() else { continue };
        let form = &a.run.form;
        if form.copies > 1 || form.every.is_some() {
            continue;
        }
        let values = a.run.values();
        for (i, n) in form.nodes.iter().enumerate() {
            let plain = !n.name.is_empty()
                && !matches!(
                    n.op,
                    algebra::Op::Integral
                        | algebra::Op::Param(_)
                        | algebra::Op::Const(_)
                        | algebra::Op::Hold
                );
            if !plain
                || form.below(i).iter().any(|&j| {
                    form.nodes.get(j).is_some_and(|b| {
                        matches!(
                            b.op,
                            algebra::Op::Axis(_)
                                | algebra::Op::Draw
                                | algebra::Op::Series
                                | algebra::Op::Iterate
                        )
                    })
                })
            {
                continue;
            }
            let mut book = sym::Book::new();
            let t = sym::formula(form, i, values, &mut book);
            let got = t.eval(&book.values());
            let want = values.get(i).copied().unwrap_or(f64::NAN);
            assert!(
                (got - want).abs() <= 1e-9 * want.abs().max(1.),
                "{} {}: {} = {got}, the run {want}",
                l.key,
                n.name,
                t.show(&book)
            );
            assert!(
                sym::fits(&t, &book, n.unit.dim),
                "{} {}: {}",
                l.key,
                n.name,
                t.show(&book)
            );
            checked += 1;
        }
    }
    assert!(checked >= 60, "{checked}");
}

/// A form wired while the program runs is held to its units: a length and a time added, the
/// sine of a length, an integral fed a rate of the wrong dimension, a sum of metres and
/// centimetres are each refused.
#[test]
#[allow(deprecated)] // an untyped parameter, given a wrong unit by hand
fn a_form_wired_at_run_time_is_checked_against_its_units() {
    use units::{Centimetre, Metre, MetrePerSecond, Second, measure};
    let leaf = |f: &mut algebra::Form, i: usize, u: units::Measure| {
        let n = f.param(i, "q");
        if let Some(node) = f.nodes.get_mut(n) {
            node.unit = u;
        }
        n
    };
    let fresh = || {
        let mut f = algebra::Form::new();
        f.time = measure::<Second>();
        f
    };
    // A length and a time.
    let mut f = fresh();
    let (x, t) = (leaf(&mut f, 0, measure::<Metre>()), f.t());
    f.sum(&[x, t]);
    assert!(f.check_units().is_err());
    // The sine of a length.
    let mut f = fresh();
    let x = leaf(&mut f, 0, measure::<Metre>());
    f.sin(x);
    assert!(f.check_units().is_err());
    // A speed fed a speed.
    let mut f = fresh();
    let v = f.integral(None);
    if let Some(n) = f.nodes.get_mut(v) {
        n.unit = measure::<MetrePerSecond>();
    }
    let w = leaf(&mut f, 0, measure::<MetrePerSecond>());
    f.feed(v, w);
    assert!(f.check_units().is_err());
    // Metres and centimetres.
    let mut f = fresh();
    let (a, b) = (
        leaf(&mut f, 0, measure::<Metre>()),
        leaf(&mut f, 1, measure::<Centimetre>()),
    );
    f.sum(&[a, b]);
    assert!(f.check_units().is_err());
    // And the same wired right passes: metres and metres, a speed fed an acceleration.
    let mut f = fresh();
    let (a, b) = (
        leaf(&mut f, 0, measure::<Metre>()),
        leaf(&mut f, 1, measure::<Metre>()),
    );
    let s = f.sum(&[a, b]);
    if let Some(n) = f.nodes.get_mut(s) {
        n.unit = measure::<Metre>();
    }
    assert_eq!(f.check_units(), Ok(()));
}

/// Every formed lens's object derived from its parts: each state's equations fit their units,
/// and a closed form, where one is found, follows the run.
#[test]
fn every_formed_lens_derives_its_object_and_each_closed_form_follows_the_run() {
    let mut solved = Vec::new();
    let mut derived = 0;
    for l in lenses() {
        let m = (l.make)(0);
        let Some(a) = m.algebra() else { continue };
        if a.run.form.copies > 1 || a.run.form.every.is_some() {
            continue;
        }
        let root = a.run.form.root;
        let d = derivation(&a.run, root);
        assert!(!d.states.is_empty(), "{}", l.key);
        derived += 1;
        for s in &d.states {
            for e in &s.eqs {
                let (x, y) = (e.lhs.dim(&d.book), e.rhs.dim(&d.book));
                assert!(
                    matches!((&x, &y), (Ok(a), Ok(b)) if a.is_none() || b.is_none() || a == b),
                    "{} {:?}: {} = {} ({x:?} {y:?})",
                    l.key,
                    s.how,
                    e.lhs.show(&d.book),
                    e.rhs.show(&d.book)
                );
            }
        }
        let Some(last) = d.states.last() else {
            continue;
        };
        let sym::How::Solved { rung, proved } = &last.how else {
            eprintln!("{}: {} states, {:?}", l.key, d.states.len(), last.how);
            continue;
        };
        let Some(e) = last.eqs.first() else { continue };
        let line = d.states.iter().find_map(|s| match s.how {
            sym::How::Linearized { within, .. } => Some(within),
            _ => None,
        });
        eprintln!(
            "{}: solved at {rung} (proved {proved}): {} = {}",
            l.key,
            e.lhs.show(&d.book),
            e.rhs.show(&d.book)
        );
        // The run against the closed form for three seconds, from the start.
        let mut m = (l.make)(0);
        let mut worst: f64 = 0.;
        let mut size: f64 = 0.;
        let mut started_in: Option<bool> = None;
        for _ in 0..60 {
            m.step(crate::dt!(1. / 60.));
            let Some(a) = m.algebra() else { break };
            let mut d2 = d.clone();
            d2.refresh(a.run.values(), a.run.t());
            let (want, got) = (a.run.value(root), d2.value(&e.rhs));
            // A straight line about a point is held to the run only where it was measured to
            // hold, and only on a path that starts there (from outside, the run has gone its own
            // way before it comes in).
            if let Some((lo, hi)) = line {
                started_in.get_or_insert((lo..=hi).contains(&want));
                if started_in == Some(false) || !(lo..=hi).contains(&want) {
                    continue;
                }
            }
            worst = worst.max((want - got).abs());
            size = size.max(want.abs());
        }
        // A lens that steps coarsely on purpose (its lesson is the step's error) is held to
        // what its step allows.
        let coarse = m.algebra().is_some_and(|a| a.run.steps.h.s() > 0.01);
        let share = if coarse { 0.1 } else { 0.02 };
        assert!(
            worst <= share * size.max(1e-9),
            "{}: off by {worst} of {size}",
            l.key
        );
        solved.push(l.key);
    }
    eprintln!("derived {derived}, solved {}: {solved:?}", solved.len());
    assert!(solved.contains(&"hanging-spring"), "{solved:?}");
}

/// A slider's letter is written as a student reads it, a law's subscript as the card reads it:
/// a₁ is the law's a_1, v₀ its v_0; a₁ is not a_12, nor a.
#[test]
fn a_letter_with_a_subscript_digit_is_the_laws_letter_with_its_subscript() {
    use crate::letters::same;
    assert!(same("a₁", "a_1") && same("θ₁₂", "θ_12") && same("v₀", "v_0") && same("x", "x"));
    assert!(!same("a₁", "a_12") && !same("a₁", "a") && !same("a", "a_1"));
}

/// A theorem runs as a live check: the fundamental theorem calls the mean value theorem's own
/// code on its run, shows the c it finds and checks A's slope there against the mean rise the
/// theorem promises, worked apart. With the theorem's code finding a wrong c, the shown check
/// leaves its law (the gate's proof of the link), and the theorem is heard as one.
#[test]
fn a_theorem_run_as_a_check_fails_its_shown_check_when_its_code_is_wrong() {
    let Some(ft) = lens("fundamental-theorem") else {
        panic!("no fundamental-theorem");
    };
    let still = |_: &mut dyn Model, _: bool| {};
    let check = |rows: &[Observable]| {
        rows.iter()
            .find(|o| o.name() == "f(c), A's slope at c")
            .and_then(Observable::off)
    };
    let (right, heard) = crate::law::tally(|| gate::observe(ft, &still, true, 3.));
    assert!(
        heard.iter().any(|a| a.key == "mean-value" && a.theorem),
        "{heard:?}"
    );
    assert!(check(&right).is_some_and(|off| off <= 0.05), "{right:?}");
    let wrong = crate::law::wrong("mean-value", || gate::observe(ft, &still, true, 3.));
    assert!(check(&wrong).is_some_and(|off| off > 0.1), "{wrong:?}");
    assert!(gate::called_faults(ft, "mean-value").is_empty());
}

/// A lens's offered entries mark only that lens (a part's own parts inside its entry are
/// its, never its caller's switches), and each law called answers through its own key: asked
/// wrong, it is wrong by the gate's factor, and right again after.
#[test]
fn every_entry_marks_only_its_own_lens_and_every_law_called_answers_as_its_own() {
    for l in lenses() {
        let Some(offer) = l.offer else { continue };
        let marks: Vec<_> = offer()
            .nodes
            .iter()
            .filter_map(|n| n.part.and_then(|p| p.lens))
            .collect();
        assert!(!marks.is_empty(), "{} offers no mark", l.key);
        assert!(marks.iter().all(|k| *k == l.key), "{}: {marks:?}", l.key);
    }
    use crate::math::*;
    type Called = (&'static str, fn() -> f64);
    let laws: [Called; 22] = [
        ("power", || power_of(1.5, 3)),
        ("power", || real_power(2., 0.5)),
        ("roots", || root_of(27., 3)),
        ("roots", || square_root_of(2.)),
        ("order", || size(-2.)),
        ("ratio", || ratio(3., 4.)),
        ("sums", || sum_of([1., 2., 3.])),
        ("choosing", || ways(5, 2)),
        ("exponential-function", || exp(0.5)),
        ("log-function", || ln(2.)),
        ("sine", || sin(0.5)),
        ("cosine-tangent", || cos(0.5)),
        ("cosine-tangent", || tan(0.5)),
        ("inverse-trig", || angle(1., 2.)),
        ("pythagoras", || long_side(3., 4.)),
        ("cross-product", || cross_of([1., 0., 0.], [0., 1., 0.])[2]),
        ("partial-derivative", || {
            slope_along(|p| p[0] * p[0], [1., 0., 0.], 0)
        }),
        ("coin", || throw(&mut crate::Dice::new(3))),
        ("expectation", || variance(&[1., 2., 4.])),
        ("accumulation", || area_of(|x| x, 0., 1., 10)),
        ("vector-sum", || sum_of_arrows(&[[1., 2.], [3., 4.]])[1]),
        ("dot-product", || dot_of([1., 2.], [3., 4.])),
    ];
    for (key, f) in laws {
        let right = f();
        let wrong = crate::law::wrong(key, f);
        assert!(
            (wrong - right * crate::law::WRONG_BY).abs() <= 1e-9 * right.abs().max(1.),
            "{key}: {right} asked wrong gives {wrong}"
        );
        assert_eq!(f(), right, "{key}");
    }
    assert!((ways(5, 2) - 10.).abs() < 1e-12 && ways(2, 5) == 0.);
    assert!((root_of(27., 3) - 3.).abs() < 1e-12);
}

/// No row is scored before it is measured: a row that reads exactly 0 against a law that is
/// not 0 has measured nothing yet (a swing not yet timed, a share of no trials), and is shown
/// red although nothing disagrees. Looked at as a lens opens (before its first step and half a
/// second in), and right after and half a second after each slider is moved to its other end
/// on a lens paused five seconds in (a form started or set from outside is judged on nothing
/// until its next step: `Observable::waiting`).
#[test]
fn no_row_is_scored_before_it_is_measured() {
    let unmeasured = |m: &dyn Model, out: &mut Vec<&'static str>| {
        for o in m.observables() {
            if o.value() == 0.
                && o.off().is_some()
                && o.predicted().is_some_and(|p| p != 0. && p.is_finite())
            {
                out.push(o.name());
            }
        }
    };
    let mut wrong = Vec::new();
    for l in lenses() {
        let mut found = Vec::new();
        let mut m = l.start(9);
        unmeasured(m.as_ref(), &mut found);
        run(m.as_mut(), 30);
        unmeasured(m.as_ref(), &mut found);
        let start: Vec<f64> = l.params.iter().map(|p| p.start()).collect();
        for (i, p) in l.params.iter().enumerate() {
            let mut v = start.clone();
            if let Some(x) = v.get_mut(i) {
                *x = if p.start() == p.max() {
                    p.min()
                } else {
                    p.max()
                };
            }
            let mut paused = l.start(9);
            run(paused.as_mut(), 300);
            paused.set(&v);
            unmeasured(paused.as_ref(), &mut found);
            run(paused.as_mut(), 30);
            unmeasured(paused.as_ref(), &mut found);
        }
        found.sort_unstable();
        found.dedup();
        if !found.is_empty() {
            wrong.push(format!("{}: {found:?}", l.key));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// No row is scored while its reading still relaxes toward its law: a model right from the
/// start is never red. A row the lens scores red (more than four spreads, or a fifth, off) at
/// some moment of its opening seconds that agrees with its law once the run has settled was
/// scored before its reading had settled: it waits (unscored) until the lens's own sign that
/// it has (the lens's state no longer moving, its flask reacted, its sample filled). And a
/// sign must come true: no row with a law still waits after a minute of the opening, so
/// waiting for ever cannot pass.
#[test]
fn no_row_is_scored_while_it_relaxes_toward_its_law() {
    let mut wrong = Vec::new();
    for l in lenses() {
        let mut m = l.start(9);
        let mut red: Vec<&'static str> = Vec::new();
        let mut at = 0;
        // The opening frames, then each second up to the fourteenth.
        for frame in [1, 15, 60].into_iter().chain((2..=14).map(|s| s * 60)) {
            run(m.as_mut(), frame - at);
            at = frame;
            for o in m.observables() {
                if o.off().is_some_and(|off| off > 0.2) && !red.contains(&o.name()) {
                    red.push(o.name());
                }
            }
        }
        run(m.as_mut(), 900 - at);
        let rows = m.observables();
        let settled: Vec<&'static str> = rows
            .iter()
            .filter(|o| o.off().is_some_and(|off| off <= 0.05))
            .map(|o| o.name())
            .filter(|n| red.contains(n))
            .collect();
        if !settled.is_empty() {
            wrong.push(format!("{}: scored before settled {settled:?}", l.key));
        }
        let waits = |m: &dyn Model| -> Vec<&'static str> {
            m.observables()
                .iter()
                .filter(|o| o.predicted().is_some() && o.is_waiting())
                .map(|o| o.name())
                .collect()
        };
        // A lens whose own settling is slower than 15 s (a light damping's start dying to a
        // hundredth) is run on to a minute.
        if !waits(m.as_ref()).is_empty() {
            run(m.as_mut(), 3600 - 900);
            let waiting = waits(m.as_ref());
            if !waiting.is_empty() {
                wrong.push(format!("{}: still waiting at 60 s {waiting:?}", l.key));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} lenses\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Every scored row is of a size the judge can see: a row is judged as a share of the larger
/// of its value and its law, no less than 1e-12 (`Observable::off`), so a row and law both
/// under 1e-9 of their unit (a moment of 4e-24 J/T, a momentum's spread of 3e-25 kg·m/s) always
/// agree, whatever they are. Such a row is shown in a unit of its size. Looked at half a
/// second and five seconds into a run.
#[test]
fn every_scored_row_is_of_a_size_the_judge_can_see() {
    let mut wrong = Vec::new();
    for l in lenses() {
        let mut found = Vec::new();
        let mut m = l.start(9);
        for steps in [30, 90] {
            run(m.as_mut(), steps);
            for o in m.observables() {
                let Some(p) = o.predicted() else { continue };
                let most = p.abs().max(o.value().abs()).max(o.size());
                if most > 0. && most < 1e-9 {
                    found.push(o.name());
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        if !found.is_empty() {
            wrong.push(format!("{}: {found:?}", l.key));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// The significant figures of each plain number written in `text` (digits and one point; a
/// whole number's trailing zeros not counted, as 86400 is 864 hundreds).
fn figures_shown(text: &str) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    let mut word = String::new();
    for c in text.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() || (c == '.' && !word.is_empty() && !word.contains('.')) {
            word.push(c);
            continue;
        }
        let w = word.trim_end_matches('.');
        if !w.is_empty() {
            let digits = if w.contains('.') {
                w.replace('.', "").trim_start_matches('0').len()
            } else {
                w.trim_start_matches('0').trim_end_matches('0').len()
            };
            out.push((w.to_string(), digits));
        }
        word.clear();
    }
    out
}

#[test]
fn figures_shown_are_counted_as_a_reader_counts_them() {
    let f = |t: &str| {
        figures_shown(t)
            .into_iter()
            .map(|w| w.1)
            .collect::<Vec<_>>()
    };
    assert_eq!(f("f = 9203.248, ft = 5.6234×10²⁰ s"), [7, 5, 1]);
    assert_eq!(f("t½ = 1728658045 years"), [10]);
    assert_eq!(f("0.00123 and 86400 s, 1.20"), [3, 3, 3]);
    assert_eq!(f("⁴⁰K → ⁴⁰Ca: the end."), Vec::<usize>::new());
}

#[test]
fn no_caption_or_note_shows_a_number_of_more_than_four_figures() {
    // Seen in a real window: beta-decay's note wrote t½ = 1728658045 years. Every number in a
    // picture's caption, label or note is written as the rows write theirs.
    let mut wrong = Vec::new();
    for l in lenses() {
        let start: Vec<f64> = l.params.iter().map(|p| p.start()).collect();
        let mut settings = vec![("start".to_string(), start.clone())];
        for (i, p) in l.params.iter().enumerate() {
            let mid = (p.min() + p.max()) / 2.;
            for (end, v) in [("min", p.min()), ("middle", mid), ("max", p.max())] {
                let mut s = start.clone();
                if let Some(slot) = s.get_mut(i) {
                    *slot = v;
                }
                settings.push((format!("{} {end}", p.name()), s));
            }
        }
        for (at, values) in settings {
            let mut m = l.start(3);
            m.set(&values);
            run(m.as_mut(), 60);
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let mut texts: Vec<String> = stage.tags.into_iter().map(|t| t.text).collect();
            if let Some(s) = m.solid() {
                texts.extend(s.labels.into_iter().map(|t| t.text));
                texts.extend(s.flat.tags.into_iter().map(|t| t.text));
            }
            for t in texts {
                if figures_shown(&t).iter().any(|w| w.1 > 4) {
                    wrong.push(format!("{} ({at}): {t}", l.key));
                }
            }
        }
    }
    wrong.dedup();
    assert!(
        wrong.is_empty(),
        "{} captions:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
