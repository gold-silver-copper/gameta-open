use super::*;
use crate::bots::{Style, Table, ideas};
use crate::ground;

fn war(seed: u64) -> Sim {
    Sim::new(ground::land().unwrap(), Arc::new(Rules::default()), seed)
}

fn table(seed: u64) -> Table {
    Table::new(war(seed), [Style::Hammer, Style::Spear, Style::Jackal, Style::Random].map(Some))
}

/// Divisions under arms, dead or prisoner: nothing else may become of them.
fn accounted(sim: &Sim) -> f32 {
    let alive: f32 = (0..POWERS as u8).map(|p| sim.army(p)).sum();
    alive + sim.powers.iter().map(|p| p.lost).sum::<f32>()
}

#[test]
fn the_same_seed_and_orders_make_the_same_war() {
    let (mut a, mut b) = (table(7), table(7));
    for _ in 0..200 {
        a.day();
        b.day();
    }
    assert_eq!(a.sim.owner, b.sim.owner);
    assert_eq!(a.sim.mass, b.sim.mass);
    let mut c = table(8);
    for _ in 0..200 {
        c.day();
    }
    assert_ne!(a.sim.mass, c.sim.mass);
}

#[test]
fn every_city_stands_on_its_owners_ground_and_every_neighbour_agrees() {
    let land = ground::land().unwrap();
    for c in &land.cities {
        let cell = land.cell(usize::from(c.cell));
        assert_eq!(land.cities[usize::from(cell.region)].name, c.name);
    }
    for i in 0..land.len() {
        for (d, j) in land.near(i) {
            let back = land.cell(j).near[land::facing(d)];
            assert_eq!(usize::from(back), i, "side {d} of {i}");
            let wet = |a: usize, d: usize| land.cell(a).river & (1 << d) != 0;
            assert_eq!(wet(i, d), wet(j, land::facing(d)));
        }
    }
}

#[test]
fn men_are_only_made_by_the_barracks_and_only_lost_in_war() {
    let mut t = table(3);
    let mut before = accounted(&t.sim);
    let most = GREAT as f32 * t.sim.rules.recruits * 2.0;
    for _ in 0..300 {
        let fallen = t.sim.powers.iter().filter(|p| p.fallen).count();
        t.day();
        let now = accounted(&t.sim);
        // (A country that falls sends its army home.)
        if t.sim.powers.iter().filter(|p| p.fallen).count() == fallen {
            assert!(now >= before - 0.05, "day {}: {before} to {now}", t.sim.day);
            assert!(now <= before + most, "day {}: {before} to {now}", t.sim.day);
        }
        before = now;
    }
}

#[test]
fn every_value_stays_finite_and_in_its_range() {
    let mut t = table(5);
    for _ in 0..400 {
        t.day();
    }
    for i in 0..t.sim.land.len() {
        assert!(t.sim.mass.at(i).is_finite() && t.sim.mass.at(i) >= 0.0);
        assert!(t.sim.armour.at(i).is_finite() && t.sim.armour.at(i) >= 0.0);
        for f in [&t.sim.ready, &t.sim.stock, &t.sim.supply, &t.sim.hold, &t.sim.track] {
            assert!((-0.001..=1.001).contains(&f.at(i)));
        }
    }
}

#[test]
fn an_arrow_gathers_men_at_its_point_from_its_tail() {
    let mut sim = war(11);
    let p = 0;
    let idea = ideas(&sim, p, 5, 12.0, false).into_iter().max_by(|a, b| a.manned.total_cmp(&b.manned)).unwrap();
    let plan = sim.plan(p, &idea.stroke, 5).unwrap();
    let men = |sim: &Sim, cells: &[usize]| cells.iter().map(|i| sim.mass.at(*i)).sum::<f32>();
    let stage: Vec<usize> = plan.lane.iter().map(|l| usize::from(l.0)).filter(|i| sim.owner.at(*i) == p).collect();
    let tail: Vec<usize> = plan.tail.iter().map(|i| usize::from(*i)).collect();
    let (stage_was, tail_was) = (men(&sim, &stage), men(&sim, &tail));
    sim.order(p, &Order::Attack { path: idea.stroke, width: 5, wait: 40 }).unwrap();
    for _ in 0..36 {
        sim.tick();
    }
    assert!(men(&sim, &stage) > 1.8 * stage_was, "{stage_was} to {}", men(&sim, &stage));
    assert!(men(&sim, &tail) < tail_was);
}

#[test]
fn troops_cut_off_starve_and_troops_at_home_do_not() {
    let mut sim = war(2);
    let land = sim.land.clone();
    let (p, q) = (0u8, sim.enemies(0).next().unwrap());
    // A garrison of p's set down deep in q's country.
    let far = (0..land.len())
        .filter(|i| sim.owner.at(*i) == q && land.cell(*i).city == u8::MAX && land.near(*i).count() >= 6)
        .max_by(|a, b| {
            let d = |i: usize| (0..land.len()).filter(|j| sim.owner.at(*j) == p).map(|j| land.far(i, j)).fold(f32::MAX, f32::min);
            d(*a).total_cmp(&d(*b))
        })
        .unwrap();
    sim.owner.set(far, p);
    sim.mass.set(far, 3.0);
    for _ in 0..60 {
        sim.tick();
    }
    assert!(sim.owner.at(far) != p || sim.mass.at(far) < 0.6, "a pocket held {} for 60 days", sim.mass.at(far));
    let home = usize::from(land.capitals[0]);
    assert!(sim.stock.at(home) > 0.9);
}

#[test]
fn a_treaty_gives_what_the_stroke_cuts_off_and_ends_the_war() {
    let mut sim = war(4);
    let (p, q) = (0u8, sim.enemies(0).next().unwrap());
    let as_it_stands = sim.deal(p, q, &[]);
    assert!(as_it_stands.swaps.is_empty());
    // A line round a city of q's near the front, from front to front.
    let deals = ideas(&sim, p, 4, 8.0, false).into_iter().map(|i| {
        let at = sim.land.latlon(usize::from(sim.land.cities[i.city].cell));
        let from = *i.stroke.iter().rev().nth(1).unwrap();
        let (dy, dx) = (at.0 - from.0, at.1 - from.1);
        let line = vec![
            (from.0 - dx, from.1 + dy),
            (at.0 + dy * 0.6 - dx, at.1 + dx * 0.6 + dy),
            (at.0 + dy * 0.6 + dx, at.1 + dx * 0.6 - dy),
            (from.0 + dx, from.1 - dy),
        ];
        sim.deal(p, q, &line)
    });
    let deal = deals.max_by_key(|d| d.swaps.len()).unwrap();
    assert!(!deal.swaps.is_empty());
    let offer = Offer { from: p, to: q, deal: deal.clone(), until: 99 };
    sim.sign(&offer);
    assert!(!sim.at_war(p, q));
    for (i, to) in deal.swaps {
        assert_eq!(sim.owner.at(usize::from(i)), to);
        assert_eq!(sim.title.at(usize::from(i)), to);
    }
    assert!(sim.order(p, &Order::War { on: q }).is_err(), "a truce holds");
}

#[test]
fn a_campaign_always_ends_with_every_great_power_ranked() {
    let sim = table(6).finish();
    let end = sim.over.unwrap();
    assert!(end.day <= Rules::default().days as u32);
    assert_eq!(end.order.len(), GREAT);
    assert!(end.order.windows(2).all(|w| w[0].1 >= w[1].1));
}

#[test]
fn a_rule_can_be_changed_by_name_and_a_wrong_name_is_refused() {
    let rules = Rules::default().with("fog=0.5").unwrap();
    assert_eq!(rules.fog, 0.5);
    assert!(Rules::default().with("frog=1").is_err());
    assert!(Rules::default().with("fog").is_err());
}

#[test]
fn the_calendar_starts_in_april_and_knows_the_new_year() {
    assert_eq!(date(0), "1 April 1936");
    assert_eq!(date(275), "1 January 1937");
    assert_eq!(date(365), "1 April 1937");
}
