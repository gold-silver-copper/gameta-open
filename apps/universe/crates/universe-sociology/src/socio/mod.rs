//! Sociology: many people at once, each built from the chance, the walks and the
//! minds beneath.

pub mod age_standardization;
pub mod agreement;
pub mod cascade;
pub mod claim_pool;
pub mod crowd;
pub mod epidemic;
pub mod friend_paradox;
pub mod herd_immunity;
pub mod idea;
pub mod inequality;
pub mod jury;
pub mod length_bias;
pub mod mobility;
pub mod population;
pub mod recall_bias;
pub mod rumour;
pub mod screening_access;
pub mod sorting;
pub mod town;
pub mod town_demo;
pub mod voters;
pub mod walking_town;
pub mod ward_beds;

use crate::Lens;

pub static LENSES: &[Lens] = &[
    epidemic::EPIDEMIC,
    walking_town::WALKING_TOWN,
    herd_immunity::HERD,
    crowd::CROWD,
    jury::JURY,
    cascade::CASCADE,
    voters::VOTERS,
    agreement::AGREEMENT,
    sorting::SORTING,
    rumour::RUMOUR,
    idea::IDEA,
    population::POPULATION,
    inequality::INEQUALITY,
    mobility::MOBILITY,
    screening_access::LENS,
    recall_bias::LENS,
    age_standardization::LENS,
    claim_pool::LENS,
    length_bias::LENS,
    ward_beds::LENS,
    friend_paradox::LENS,
];

/// The demonstrations made of ensembles at this level: not lenses of the app, shown only when
/// it is started with `UNIVERSE_DEMOS` set.
pub static DEMOS: &[Lens] = &[town_demo::TOWN];

#[cfg(test)]
mod tests {
    use crate::{Change, Hand, Lens, Param, change_inside, psych};

    /// A part a viewer is given sliders on inside a running lens of psychology or sociology
    /// takes them: set inside to the ends of its own sliders, its rows move. A holder that
    /// sets the part itself each step, or only keeps counts in it, gives no slider hand.
    #[test]
    fn every_part_given_sliders_inside_moves_with_them() {
        let lists: Vec<&'static [Lens]> = crate::math::LENSES
            .iter()
            .chain(crate::phys::LENSES)
            .copied()
            .chain([
                crate::chem::LENSES,
                crate::bio::LENSES,
                psych::LENSES,
                super::LENSES,
            ])
            .collect();
        crate::install(&lists);
        let mut still = Vec::new();
        for l in lists.iter().flat_map(|l| l.iter()) {
            let start = l.start(9);
            for (at, (key, _)) in start.parts().iter().enumerate() {
                let Some(part) = crate::lens(key).filter(|_| start.hand(at) == Some(Hand::Set))
                else {
                    continue;
                };
                let rows = |values: Option<Vec<f64>>| {
                    let mut m = l.start(9);
                    if let Some(v) = &values {
                        assert!(change_inside(m.as_mut(), &[at], Change::Set(v)));
                    }
                    for _ in 0..60 {
                        m.step(crate::dt!(0.05));
                    }
                    let parts = m.parts();
                    let rows = parts.get(at).map(|(_, p)| p.observables());
                    rows.map(|r| r.iter().map(|o| o.value().to_bits()).collect::<Vec<_>>())
                };
                let ends = |end: fn(&Param) -> f64| Some(part.params.iter().map(end).collect());
                let base = rows(None);
                if rows(ends(Param::min)) == base && rows(ends(Param::max)) == base {
                    still.push(format!("{} {at} ({key})", l.key));
                }
            }
        }
        assert!(
            still.is_empty(),
            "sliders inside that move nothing: {still:?}"
        );
    }
}

#[cfg(test)]
mod runs {
    /// Each run of time the pass changed does at most a frame's work, counted in its own time:
    /// asked for 2.7 frames' most (100,000 steps each; not a whole number of them, so a run that
    /// repeats does not come round to where it was) it runs what it runs asked for two (the
    /// most, both), asked for the largest time the same; a time that is not finite or less than
    /// none is no step of time, so none can ask it. Counted in model time, never timed, so no
    /// load on the machine decides it.
    #[test]
    fn an_advance_of_any_time_returns() {
        type Run = (&'static str, fn() -> f64, fn(f64) -> Vec<u64>);
        let runs: [Run; 3] = [
            (
                "idea",
                || 0.02,
                |t| {
                    let mut m = super::idea::Idea::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "population",
                || 0.25,
                |t| {
                    let mut m = super::population::Population::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
            (
                "rumour",
                || 0.02,
                |t| {
                    let mut m = super::rumour::Rumour::new(1);
                    m.advance(crate::Dt::new(t).unwrap());
                    crate::kit::shown_bits(&m)
                },
            ),
        ];
        std::thread::scope(|s| {
            for (name, step, run) in runs {
                s.spawn(move || {
                    let most = run(200_000. * step());
                    assert_eq!(
                        run(271_828. * step()),
                        most,
                        "{name}: ran past a frame's most"
                    );
                    assert_eq!(run(crate::Dt::MOST.s()), most, "{name}: the largest time");
                    for t in [f64::INFINITY, f64::NAN, -1.] {
                        assert_eq!(crate::Dt::new(t), None, "{name}: {t}");
                    }
                });
            }
        });
    }
}
