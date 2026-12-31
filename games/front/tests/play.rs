//! The game played through its own window, with no display and no GPU.
#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use board::{Play, Setup};
use engine::geo::{Projection, Side};
use front::game::{Front, Screen};
use front::layer::BOUNDS;
use front::screen::{TABLE, THEME};
use front::sim::Rules;
use front::war::War;
use window::Pixels;

fn play() -> Play<Front> {
    let setup = Setup {
        view: Side {
            zoom: 3.35,
            ..Side::new(Projection::Lambert, 48.5, 14.0)
        },
        zoom: [2.9, 6.5],
        bounds: Some([61.0, 36.0, -9.0, 43.0]),
        close: Some(BOUNDS),
        style: TABLE,
        theme: THEME,
        ..Setup::new("front", "FRONT")
    };
    let mut play = Play::new(
        setup,
        || Front::new(36),
        Pixels::new([1600, 1000], 1.0).unwrap(),
        false,
    )
    .unwrap();
    play.say("frames 3").unwrap();
    play
}

fn press(play: &mut Play<Front>, label: &str) {
    play.say(&format!("cursor #{}", label.replace(' ', "_")))
        .unwrap();
    play.say("mouse tap left").unwrap();
    play.say("frames 2").unwrap();
}

#[test]
fn a_stranger_can_draw_order_and_launch_an_offensive_by_mouse() {
    let mut play = play();
    press(&mut play, "Go to war");
    assert_eq!(play.game().screen, Screen::War);
    play.say("frames 100").unwrap();
    press(&mut play, "Next");
    play.say("frames 2").unwrap();
    // The lesson shows a stroke to trace.
    let hint = play.game().hint.clone().unwrap();
    let first = hint[0];
    play.say(&format!("cursor @{},{}", first.0, first.1))
        .unwrap();
    play.say("mouse down left").unwrap();
    for p in &hint {
        play.say(&format!("cursor @{},{}", p.0, p.1)).unwrap();
        play.say("frames 3").unwrap();
    }
    play.say("mouse up left").unwrap();
    play.say("frames 3").unwrap();
    let draft = play.game().draft.clone().unwrap();
    assert!(draft.plan.is_ok(), "{:?}", draft.plan);
    press(&mut play, "Order it");
    assert_eq!(play.game().sim.running(play.game().me), 1);
    press(&mut play, "Go");
    play.say("frames 3000").unwrap();
    let game = play.game();
    assert!(game.sim.day > 40, "{}", game.sim.day);
    assert!(
        game.sim
            .news
            .iter()
            .any(|n| n.who == game.me && n.kind == front::sim::Kind::Launch)
    );
}

#[test]
fn a_saved_war_goes_on_as_the_war_itself_would() {
    let land = front::ground::land().unwrap();
    let mut war = War::new(land.clone(), Rules::default(), 12, 1, War::rivals(12));
    for _ in 0..90 {
        war.day();
    }
    let mut back = War::load(land, &war.save().unwrap()).unwrap();
    assert_eq!(back.sim().owner, war.sim().owner);
    for _ in 0..60 {
        war.day();
        back.day();
    }
    assert_eq!(back.sim().day, war.sim().day);
    assert_eq!(back.sim().mass, war.sim().mass);
    assert_eq!(back.film.frames.len(), war.film.frames.len());
}

#[test]
fn a_war_left_alone_comes_to_its_ending_and_its_moments() {
    let mut play = play();
    press(&mut play, "Go to war");
    press(&mut play, "rush");
    for _ in 0..12 {
        play.say("frames 2000").unwrap();
        if play.game().screen == Screen::End {
            break;
        }
        // (An offer stops the clock.)
        if play.game().paused {
            press(&mut play, "Go");
        }
    }
    let game = play.game();
    assert_eq!(game.screen, Screen::End);
    assert!(!game.film.moments.is_empty());
}
