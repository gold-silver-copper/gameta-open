//! The game itself, played by mouse and key without a window or a GPU.
#![allow(clippy::unwrap_used)]

use board::Play;
use collapse::game::{Game, Stage, setup};
use collapse::sim::{Clay, Seat};

fn game() -> Play<Game> {
    let pixels = "1600x1000".parse().unwrap();
    let mut p = Play::new(setup(""), || Ok(Game::new(7)), pixels, false).unwrap();
    p.say("frames 3").unwrap();
    p
}

fn press(p: &mut Play<Game>, button: &str) {
    p.say(&format!("cursor #{}", button.replace(' ', "_")))
        .unwrap();
    p.say("mouse tap left").unwrap();
    p.say("frames 2").unwrap();
}

fn place(p: &mut Play<Game>, seat: Seat) {
    let s = seat.site();
    p.say(&format!("cursor @{},{}", s.lat, s.lon)).unwrap();
    p.say("mouse tap left").unwrap();
    p.say("frames 2").unwrap();
}

fn key(p: &mut Play<Game>, key: &str) {
    p.say(&format!("key tap {key}")).unwrap();
    p.say("frames 2").unwrap();
}

#[test]
fn a_stranger_can_follow_the_lessons() {
    let mut p = game();
    press(&mut p, "Begin the century");
    assert_eq!(p.game().c.lesson, 0);
    let other = p.game().c.teacher();
    p.say("frames 120").unwrap();
    place(&mut p, other);
    assert_eq!(p.game().c.court, Some(other));
    press(&mut p, "Write a tablet");
    assert!(p.game().c.draft.is_some());
    press(&mut p, "Press your seal");
    assert_eq!(
        (p.game().c.orders.len(), p.game().c.lesson),
        (1, 3),
        "{}",
        p.game().c.notice
    );
    key(&mut p, "Enter");
    assert_eq!(p.game().c.lesson, 4);
    key(&mut p, "Enter");
    let c = &p.game().c;
    let sealed = c
        .world
        .desk(c.me)
        .any(|t| t.from == c.me && t.to == other && t.clay == Clay::Wet);
    assert!(sealed, "the offer the lesson suggests was refused");
}

#[test]
fn a_century_ends_in_a_dig_and_the_dig_in_a_verdict() {
    let mut p = game();
    press(&mut p, "Begin the century");
    for _ in 0..100 {
        key(&mut p, "Enter");
        if p.game().c.over() {
            break;
        }
    }
    if p.game().c.over() && !matches!(p.game().stage, Stage::Dig(_)) {
        press(&mut p, "Let the centuries pass");
    }
    assert!(matches!(p.game().stage, Stage::Dig(_)));
    press(&mut p, "Dig out the rest");
    press(&mut p, "Close the dig: what was it worth?");
    let ended = matches!(&p.game().stage, Stage::Dig(d) if d.ended && d.found() == d.finds.len());
    assert!(ended);
    press(&mut p, "Another century");
    assert!(matches!(p.game().stage, Stage::Title));
    press(&mut p, "Begin the century");
    assert_eq!(p.game().c.world.year, 0);
}

#[test]
fn time_runs_only_when_asked_and_orders_can_be_taken_back() {
    let mut p = game();
    press(&mut p, "Begin the century");
    p.say("frames 300").unwrap();
    assert_eq!(p.game().c.world.year, 0);
    key(&mut p, "KeyH");
    press(&mut p, "Go on");
    press(&mut p, "Half rations");
    assert_eq!(p.game().c.orders.len(), 1);
    press(&mut p, "Half rations");
    assert!(p.game().c.orders.is_empty());
    press(&mut p, "5x");
    p.say("frames 400").unwrap();
    assert!(p.game().c.world.year > 0);
}

#[test]
fn every_court_can_be_played() {
    for seat in Seat::ALL {
        let mut p = game();
        place(&mut p, seat);
        assert_eq!(p.game().pick, seat);
        press(&mut p, "Begin the century");
        for _ in 0..12 {
            key(&mut p, "Enter");
        }
        assert_eq!((p.game().c.me, p.game().c.world.year), (seat, 12));
    }
}
