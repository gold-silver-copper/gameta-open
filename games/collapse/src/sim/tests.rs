//! Laws of the simulation: what must hold in every century.

use super::bots::{self, Bot, Style};
use super::*;
use crate::evidence::{company, play};

fn century(seed: u64) -> World {
    play(World::new(seed, Rules::default()), &company(seed), |_| {})
}

#[test]
fn the_same_seed_gives_the_same_century() {
    assert_eq!(century(5), century(5));
    assert_ne!(century(5), century(6));
}

#[test]
fn a_saved_world_goes_on_as_the_original() {
    let company = company(8);
    let mut w = World::new(8, Rules::default());
    for _ in 0..40 {
        bots::year(&mut w, &company, None);
    }
    let text = serde_json::to_string(&w).unwrap();
    let back: World = serde_json::from_str(&text).unwrap();
    assert_eq!(play(back, &company, |_| {}), play(w, &company, |_| {}));
}

#[test]
fn numbers_stay_in_their_bounds() {
    for seed in 0..12 {
        play(World::new(seed, Rules::default()), &company(seed), |w| {
            for (seat, p) in w.palaces.iter() {
                assert!(
                    p.people().is_finite() && p.people() >= 0.0,
                    "{seat:?} {}",
                    w.year
                );
                assert!(
                    p.store.iter().all(|(_, v)| v.is_finite() && *v >= -1e-3),
                    "{seat:?} {:?}",
                    p.store
                );
                assert!((0.0..=1.0).contains(&p.bronze));
                assert!(p.provinces.iter().all(|v| v.households.is_sorted()));
            }
            assert!(
                w.trust
                    .iter()
                    .all(|(_, t)| t.iter().all(|(_, v)| (0.0..=1.0).contains(v)))
            );
        });
    }
}

#[test]
fn stone_is_finite() {
    for seed in 0..12 {
        let stone = |w: &World| {
            Seats::from_fn(|s| {
                let p = &w.palaces[s];
                u32::from(p.walls) + u32::from(p.quarry) + p.monuments.len() as u32
            })
        };
        let mut before = stone(&World::new(seed, Rules::default()));
        play(World::new(seed, Rules::default()), &company(seed), |w| {
            let now = stone(w);
            assert!(Seat::ALL.iter().all(|s| now[*s] <= before[*s]));
            before = now;
        });
    }
}

#[test]
fn everyone_on_the_road_came_from_a_palace() {
    let start: f32 = Seat::ALL.iter().map(|s| s.site().people).sum();
    for seed in 0..8 {
        play(World::new(seed, Rules::default()), &company(seed), |w| {
            let all = w.palaces.iter().map(|(_, p)| p.people()).sum::<f32>()
                + w.bands.iter().map(Band::people).sum::<f32>();
            assert!(all < start * 1.3, "people out of nowhere: {all}");
        });
    }
}

#[test]
fn a_court_does_not_see_what_it_could_not() {
    let mut w = World::new(3, Rules::default());
    let company = company(3);
    for _ in 0..30 {
        bots::year(&mut w, &company, None);
    }
    let me = Seat::Ugarit;
    let (a, b) = (w.seen_by(me, 1), w.with_future(9).seen_by(me, 1));
    // Two worlds that differ only in their future look the same from inside, but for rumour.
    assert_eq!(a.palaces[me], b.palaces[me]);
    assert_eq!(a.omens, w.omens);
    let hidden = |v: &Province| v.asked.is_none();
    assert!(a.palaces[Seat::Babylon].provinces.iter().all(hidden));
    assert!(
        a.tablets
            .iter()
            .all(|t| t.fired() || t.has(me) || t.from.between(t.to).contains(&me))
    );
}

#[test]
fn a_wet_tablet_can_be_changed_and_a_fired_one_cannot() {
    let mut w = World::new(4, Rules::default());
    let t = w.desk(Seat::Mycenae).next().unwrap().clone();
    assert!(w.give(
        Seat::Mycenae,
        &Order::Amend {
            tablet: t.id,
            give: 1,
            take: 6
        }
    ));
    w.give(Seat::Mycenae, &Order::Fire { tablet: t.id });
    assert!(!w.tablet(t.id).unwrap().fired());
    w.give(Seat::Enkomi, &Order::Fire { tablet: t.id });
    assert!(w.tablet(t.id).unwrap().fired());
    assert_eq!(
        w.legal(
            Seat::Mycenae,
            &Order::Amend {
                tablet: t.id,
                give: 1,
                take: 9
            }
        ),
        Err(Refusal::AlreadyFired)
    );
    let before = w.trust[Seat::Mycenae][Seat::Enkomi];
    w.give(Seat::Mycenae, &Order::Break { tablet: t.id });
    assert!(w.trust[Seat::Mycenae][Seat::Enkomi] < before - 0.3);
}

#[test]
fn the_kiln_shows_a_changed_figure() {
    let mut w = World::new(4, Rules::default());
    let t = w.desk(Seat::Mycenae).next().unwrap().id;
    w.tablet_mut_for_test(t).skim = Some(Seat::Knossos);
    let before = w.trust[Seat::Knossos][Seat::Enkomi];
    w.give(Seat::Mycenae, &Order::Fire { tablet: t });
    w.give(Seat::Enkomi, &Order::Fire { tablet: t });
    assert_eq!(w.tablet(t).unwrap().skim, None);
    assert!(w.trust[Seat::Knossos][Seat::Enkomi] < before);
}

impl World {
    fn tablet_mut_for_test(&mut self, id: u32) -> &mut Tablet {
        self.tablets.iter_mut().find(|t| t.id == id).unwrap()
    }
}

#[test]
fn equal_loyalty_can_hide_different_provinces() {
    let ladder = Province {
        grievance: 0.36,
        households: std::array::from_fn(|k| 0.35 + 0.06 * k as f32),
        asked: None,
        lost: 0,
    };
    let gap = Province {
        households: std::array::from_fn(|k| if k < 3 { 0.386 } else { 0.72 }),
        ..ladder
    };
    assert!((ladder.loyalty() - gap.loyalty()).abs() < 0.01);
    assert_eq!(ladder.risen(0.0), HOUSEHOLDS);
    assert!(gap.risen(0.03) < HOUSEHOLDS / 2);
}

#[test]
fn the_tip_is_where_half_of_it_rises() {
    let w = World::new(2, Rules::default());
    for (_, p) in w.palaces.iter() {
        for v in &p.provinces {
            let need = v.tip() - v.grievance;
            assert!(v.risen(need + 0.001) >= HOUSEHOLDS / 2);
            assert!(v.risen(need - 0.001) < HOUSEHOLDS / 2);
        }
    }
}

#[test]
fn a_burned_palace_keeps_its_wet_clay_and_a_living_one_does_not() {
    let mut w = World::new(7, Rules::default());
    let wet = |w: &World| {
        w.finds(Seat::Enkomi)
            .iter()
            .filter(|f| matches!(&f.what, remains::What::Tablet { tablet, .. } if !tablet.fired()))
            .count()
    };
    assert_eq!(wet(&w), 0);
    let ids: Vec<u32> = w.desk(Seat::Enkomi).map(|t| t.id).collect();
    for mut t in w
        .tablets
        .extract_if(.., |t| ids.contains(&t.id))
        .collect::<Vec<_>>()
    {
        t.end = Some((0, End::Fell(Seat::Enkomi)));
        w.archive.push(t);
    }
    w.palaces[Seat::Enkomi].fate = Some((0, Fate::Burned));
    assert_eq!(wet(&w), ids.len());
}

#[test]
fn neither_measure_alone_is_a_legacy() {
    let s = |lived, remembered| remains::Score { lived, remembered }.legacy();
    assert_eq!(s(100.0, 0.0), 0.0);
    assert_eq!(s(0.0, 100.0), 0.0);
    assert!(s(50.0, 50.0) > s(90.0, 10.0));
}

#[test]
fn roads_lead_everywhere() {
    for a in Seat::ALL {
        for b in a.neighbours() {
            assert!(b.neighbours().contains(&a), "{a:?} {b:?}");
        }
        for b in Seat::ALL {
            assert!(a.between(b).len() < 5);
        }
    }
    assert_eq!(Seat::Hattusa.between(Seat::Enkomi), [Seat::Troy]);
}

#[test]
fn every_bot_plays_a_whole_century_legally() {
    for bot in [Bot::Idle, Bot::Random]
        .into_iter()
        .chain(Style::ALL.map(Bot::Style))
    {
        let mut w = World::new(11, Rules::default());
        let all = Seats::from_fn(|_| bot);
        while !w.done() {
            let year = w.year;
            bots::year(&mut w, &all, None);
            assert_eq!(w.year, year + 1);
        }
    }
}

#[test]
fn what_a_court_offers_the_other_would_take() {
    let w = World::new(9, Rules::default());
    let l = Ledger::of(&w);
    for a in Seat::ALL {
        for b in Seat::ALL.into_iter().filter(|b| *b != a) {
            if let Some((pact, gain)) = w.suggest(&l, a, b) {
                assert!(gain > 0.0 && w.leaning(&l, b, a, &pact, false) > 0.0);
            }
        }
    }
}

#[test]
fn what_is_kept_back_is_kept_back_for_one_year() {
    let mut w = World::new(4, Rules::default());
    let (me, id) = (Seat::Babylon, w.desk(Seat::Babylon).next().unwrap().id);
    let owed = |w: &World| w.forecast(me).owed;
    let before = owed(&w);
    assert!(before > 0.0);
    assert!(w.give(me, &Order::Withhold { tablet: id }));
    assert!(owed(&w) < before);
    let mut quiet = Seats::from_fn(|_| Vec::new());
    quiet[me] = vec![Order::Withhold { tablet: id }];
    let mut w = World::new(4, Rules::default());
    w.step(&quiet);
    assert_eq!(
        owed(&w),
        before,
        "the ledger forgets a promise that is owed"
    );
}

/// With the omens made true and nobody giving orders, the ledger's word is what happens.
#[test]
fn the_forecast_is_the_year() {
    for seed in 0..10 {
        let w = World::new(seed, Rules::default());
        for me in Seat::ALL {
            let mut w = w.seen_by(me, seed);
            let said = w.forecast(me);
            w.step(&Seats::from_fn(|_| Vec::new()));
            let was = w.palaces[me].books;
            assert!((said.harvest - was.harvest).abs() < 0.01, "{me:?}");
            assert!(
                (said.hunger - was.hunger).abs() < 0.08,
                "{me:?} {} {}",
                said.hunger,
                was.hunger
            );
        }
    }
}
