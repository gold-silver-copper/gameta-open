use super::*;
use board::Play;

fn play(size: &str) -> Play<App> {
    Play::new(setup(), || Ok(App::new(1)), size.parse().unwrap(), false).unwrap()
}

fn press(p: &mut Play<App>, label: &str) {
    p.say(&format!("cursor #{}", label.replace(' ', "_")))
        .unwrap();
    p.say("mouse tap left").unwrap();
    p.say("frames 2").unwrap();
}

#[test]
fn a_stranger_can_begin_and_send_an_order_by_mouse() {
    let mut p = play("1280x800");
    p.say("frames 3").unwrap();
    press(&mut p, "France");
    press(&mut p, "Begin");
    assert_eq!(p.game().screen, Screen::Room);
    assert_eq!(p.game().me, Power::France);
    press(&mut p, "Go on");
    p.say("frames 900").unwrap();
    // The first quarrel stopped the clock.
    assert!(
        p.game().paused && !p.game().notices.is_empty(),
        "{}",
        p.game().status()
    );
    press(&mut p, "Look at it");
    assert!(matches!(p.game().pick, Some(Pick::Quarrel(_))));
    press(&mut p, "Go on");
    p.say("key tap Space").unwrap();
    p.say("frames 2").unwrap();
    assert!(p.game().paused);
}

/// Everything drawn at every stage of a whole campaign, in the least window,
/// with every kind of thing picked.
#[test]
fn a_whole_campaign_can_be_played_to_its_ending() {
    let mut p = play("960x600");
    p.say("frames 2").unwrap();
    press(&mut p, "Begin");
    let mut app = App::new(5);
    app.me = Power::Germany;
    app.begin();
    app.autopause = false;
    let mut ui = Ui::new(THEME);
    let mut n = 0;
    while app.screen != Screen::Ending {
        if app.screen == Screen::Year {
            panels::year(&app, &mut ui);
            app.screen = Screen::Room;
        }
        app.step();
        n += 1;
        if n % 40 == 0 {
            let picks = [
                Pick::Own(Fleet(9)),
                Pick::Rival(Fleet((n / 40 % 9) as u8)),
                Pick::Port(Place((n / 40 % 60) as u8)),
                Pick::Wire((n / 40 % 60) as u8),
            ];
            app.choose(picks[n / 40 % 4]);
            app.tab = [Tab::Telegrams, Tab::Treasury, Tab::Secret][n / 40 % 3];
            app.tale = app.new_tale();
            app.read = app.desk().and_then(|d| d.reports.last()).map(|r| r.id);
            panels::room(&app, &mut ui);
        }
        assert!(n < 4000);
    }
    let e = app.ending.as_ref().unwrap();
    assert!(e.worst.len() <= 3);
}

#[test]
fn the_dates_of_a_season_fit_the_calendar() {
    assert_eq!(words::date(0), "1 April");
    assert_eq!(words::date(30 * DAY), "1 May");
    assert_eq!(words::date(SEASON - 1), "15 June");
}
