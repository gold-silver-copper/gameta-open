use super::atlas::{By, Fleet, Place, Power, atlas};
use super::bots::Style;
use super::chart::NEVER;
use super::desk::{Desk, Reach, Source};
use super::game::{Game, Save};
use super::orders::{Channel, Mark, Order, Page, Story};
use super::rules::{self, DAY, Outcome, Resolve, Rules, SEASON, Temper};

fn table(seed: u64, styles: [Style; 4]) -> Game {
    Game::with(seed, By(styles.map(Some)), Rules::default(), true)
}

fn quiet(seed: u64) -> Game {
    table(seed, [Style::Idle; 4])
}

fn at(name: &str) -> Place {
    atlas().find(name).unwrap()
}

fn squadron(name: &str) -> Fleet {
    let a = atlas();
    a.fleets().find(|f| a.squadron(*f).name == name).unwrap()
}

fn send(f: Fleet, to: Place) -> Order {
    Order::Sail {
        fleet: f,
        to,
        quiet: false,
        page: Page::default(),
        channel: Channel::Fastest,
    }
}

#[test]
fn every_name_in_the_tables_is_a_place() {
    assert_eq!(atlas().unknown, Vec::<&str>::new());
}

#[test]
fn every_port_can_be_reached_by_ship_and_by_letter() {
    let g = quiet(1);
    for p in Power::ALL {
        let d = g.world.desk(p);
        let home = d.fleets[0].at;
        for q in atlas().places() {
            assert!(d.chart().post.ticks(d.capital(), q) < NEVER);
            if atlas().is_port(q) {
                assert!(d.chart().fast.ticks(home, q) < NEVER);
            }
        }
    }
}

#[test]
fn an_order_is_as_slow_as_the_way_it_goes() {
    let mut g = quiet(3);
    let f = squadron("Indian Ocean Division");
    let before = g.world.desk(Power::France).courier(f, false).unwrap();
    let own = g.world.desk(Power::France).courier(f, true).unwrap();
    assert!(before.arrives > g.world.now());
    assert!(
        own.arrives > before.arrives,
        "without British wires it is slower"
    );
    assert!(g.world.order(Power::France, send(f, at("Djibouti"))));
    // Until a letter could have come back, the desk has no answer.
    while g.world.now() + 1 < before.arrives {
        g.tick();
        assert!(
            g.world
                .desk(Power::France)
                .own(f)
                .unwrap()
                .pending
                .is_some()
        );
    }
    for _ in 0..80 {
        g.tick();
    }
    let o = g.world.desk(Power::France).own(f).unwrap();
    assert!(o.pending.is_none());
}

/// The separation of truth and belief: change something nobody has seen, and
/// no rival desk can tell.
#[test]
fn what_nobody_has_reported_no_rival_desk_knows() {
    let mut a = quiet(5);
    for _ in 0..10 {
        a.tick();
    }
    let mut b = a.clone();
    let f = squadron("Channel Squadron");
    assert!(b.world.order(Power::Britain, send(f, at("Halifax"))));
    // The order is written, and he has not sailed.
    for p in [Power::France, Power::Germany, Power::Russia] {
        assert_eq!(a.world.desk(p), b.world.desk(p));
    }
    assert_ne!(a.world.desk(Power::Britain), b.world.desk(Power::Britain));
}

#[test]
fn the_same_seed_is_the_same_campaign() {
    let styles = [Style::Fox, Style::Sceptic, Style::Raider, Style::Wire];
    let run = |seed| {
        let mut g = table(seed, styles);
        g.finish();
        let r = g.reveal().unwrap().clone();
        (r.standing, r.moments, r.days)
    };
    assert_eq!(run(11), run(11));
    assert_ne!(run(11), run(12));
}

#[test]
fn a_saved_campaign_comes_back_the_same() {
    let mut g = Game::new(21, Power::Germany);
    let f = squadron("Home Squadron");
    for t in 0..SEASON + 50 {
        if t == 9 {
            assert!(g.order(send(f, at("Horta"))));
        }
        if t == 100 {
            g.order(Order::Alarm(80));
        }
        g.tick();
    }
    let text = serde_json::to_string(&g.save()).unwrap();
    let back: Save = serde_json::from_str(&text).unwrap();
    let h = Game::load(&back).unwrap();
    assert_eq!(g.desk(), h.desk());
    let mut two = [g, h];
    for g in &mut two {
        g.finish();
    }
    assert_eq!(
        two[0].reveal().unwrap().standing,
        two[1].reveal().unwrap().standing
    );
}

#[test]
fn the_truth_stays_shut_until_the_end() {
    let mut g = Game::new(2, Power::France);
    assert!(g.reveal().is_none() && g.cabinets().is_none());
    g.finish();
    let r = g.reveal().unwrap();
    assert!(!r.days.is_empty() && !r.moments.is_empty());
}

#[test]
fn copies_of_a_lie_add_up_until_one_is_traced() {
    let mut g = quiet(7);
    for _ in 0..5 {
        g.tick();
    }
    let f = squadron("Toulon Squadron");
    let lie = Story {
        fleet: f,
        at: at("Gibraltar"),
        strength: 8,
        bound: Some(at("Tangier")),
    };
    assert!(g.world.order(Power::France, Order::Plant(lie)));
    for _ in 0..30 {
        g.tick();
    }
    let fooled: Vec<Power> = Power::France
        .rivals()
        .filter(|p| {
            let d = g.world.desk(*p);
            d.reports
                .iter()
                .any(|r| r.sight.fleet == f && r.source != Source::Annual)
        })
        .collect();
    assert!(!fooled.is_empty(), "somebody read the story");
    for p in fooled {
        let d = g.world.desk(p);
        let told = d
            .reports
            .iter()
            .filter(|r| r.sight.fleet == f && matches!(r.source, Source::Press(_)))
            .map(|r| r.id)
            .next()
            .unwrap();
        assert!(g.world.order(p, Order::Trace { report: told }));
        for _ in 0..60 {
            g.tick();
        }
        let b = g.world.desk(p).belief(f).unwrap();
        assert!(!b.because.contains(&told), "a traced lie holds nothing up");
        assert!(
            g.world
                .desk(p)
                .echoes(g.world.desk(p).report(told).unwrap())
                .all(|r| r.found.is_some())
        );
    }
}

#[test]
fn doubting_every_report_of_a_story_drops_it() {
    let mut g = table(9, [Style::Idle, Style::Nelson, Style::Mahan, Style::Wire]);
    for _ in 0..120 {
        g.tick();
    }
    let me = Power::Britain;
    let b = g
        .world
        .desk(me)
        .beliefs()
        .iter()
        .find(|b| b.because.len() > 1)
        .cloned()
        .unwrap();
    for id in &b.because {
        assert!(g.world.order(
            me,
            Order::Mark {
                report: *id,
                mark: Mark::Doubted
            }
        ));
    }
    let after = g.world.desk(me).belief(b.fleet);
    assert!(after.is_none_or(|a| a.because.iter().all(|i| !b.because.contains(i))));
}

#[test]
fn a_squadron_too_far_away_cannot_be_a_threat_in_time() {
    let g = quiet(4);
    let d = g.world.desk(Power::Britain);
    let baltic = squadron("Baltic Fleet");
    let t = d.threats(at("Apia"), 20 * DAY, By([3; 4]));
    let t = t.iter().find(|t| t.fleet == baltic).unwrap();
    assert_eq!(t.reach, Reach::Cannot);
    let t = d.threats(at("Canea"), 60 * DAY, By([3; 4]));
    assert!(
        t.iter()
            .any(|t| t.fleet == baltic && t.reach == Reach::Could)
    );
}

#[test]
fn a_commander_does_what_his_page_says() {
    for temper in [Temper::Bold, Temper::Steady, Temper::Careful] {
        assert!(rules::stands(Resolve::Stand, temper, 1, 9, 9));
        assert!(!rules::stands(Resolve::GiveWay, temper, 9, 0, 0));
        assert!(rules::stands(Resolve::UnlessSeen, temper, 3, 3, 9));
        assert!(!rules::stands(Resolve::UnlessSeen, temper, 3, 4, 4));
        assert!(!rules::stands(Resolve::UnlessTold, temper, 3, 3, 9));
    }
    // Only temper differs between these.
    assert!(rules::stands(Resolve::UnlessTold, Temper::Bold, 4, 2, 6));
    assert!(!rules::stands(Resolve::UnlessTold, Temper::Steady, 4, 2, 6));
    assert!(!rules::stands(
        Resolve::UnlessTold,
        Temper::Careful,
        4,
        2,
        4
    ));
}

#[test]
fn odds_and_losses_are_sane() {
    for a in 0..=20 {
        for b in 0..=20 {
            let (p, q) = (rules::odds(a, b), rules::odds(b, a));
            assert!((998..=1000).contains(&(p + q)));
            assert!(a <= b || p >= 500);
            let (w, l) = rules::losses(a, b);
            assert!(w >= 0 && l >= 0 && l <= b && w <= a);
        }
    }
}

#[test]
fn nobody_gains_by_losing() {
    for stake in 5..15 {
        for interest in 1..=3 {
            let v = |o, stood| rules::verdict(o, Power::France, stood, true, stake, interest);
            let won = v(Outcome::Unopposed(Power::France), true);
            let lost = v(
                Outcome::Battle {
                    winner: Power::Russia,
                    loser: Power::France,
                },
                true,
            );
            let left = v(Outcome::Unopposed(Power::Russia), false);
            assert!(won > left && left > lost);
        }
    }
}

#[test]
fn an_alert_station_is_harder_to_take_than_a_sleeping_one() {
    let take = |awake: bool| {
        (0..20)
            .filter(|seed| {
                let mut g = quiet(*seed);
                if awake {
                    assert!(g.world.order(
                        Power::Britain,
                        Order::Alert {
                            place: at("Gibraltar")
                        }
                    ));
                }
                g.world.order(
                    Power::France,
                    Order::Sail {
                        fleet: squadron("Toulon Squadron"),
                        to: at("Gibraltar"),
                        quiet: false,
                        page: Page {
                            descend: true,
                            ..Page::default()
                        },
                        channel: Channel::Fastest,
                    },
                );
                for _ in 0..14 * DAY {
                    g.tick();
                }
                g.world.autopsy().taken > 0
            })
            .count()
    };
    assert!(take(false) > take(true));
}

#[test]
fn a_desk_never_holds_a_report_before_it_could_have_come() {
    let mut g = table(31, [Style::Fox, Style::Nelson, Style::Raider, Style::Mahan]);
    for _ in 0..SEASON - 1 {
        g.tick();
        for p in Power::ALL {
            let d: &Desk = g.world.desk(p);
            for r in &d.reports {
                assert!(r.sent <= r.received && r.received <= d.now);
            }
        }
    }
}

#[test]
fn campaigns_end_with_every_number_in_range() {
    for seed in 0..6 {
        let mut g = table(
            seed,
            [Style::Random, Style::Raider, Style::Fox, Style::Random],
        );
        g.finish();
        let r = g.reveal().unwrap();
        for p in Power::ALL {
            assert!((0..400).contains(&r.standing[p]));
        }
        for d in &r.days {
            assert!(
                d.truth
                    .iter()
                    .all(|f| (0..=9).contains(&f.strength) && f.part <= 1000)
            );
        }
    }
}
