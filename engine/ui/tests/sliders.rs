//! Sliders: a press sets the value under the pointer, a drag goes on until
//! the button is let go wherever the pointer is, the wheel moves it a step;
//! and what of that is one step to undo.
#![allow(clippy::panic)]

mod kit;

use gpu::{Paint, Rect};
use kit::{Mouse, THEME, centre, drawn, ink, paint};
use ui::keep::History;
use ui::{Event, Kind, Ui, WHEEL_STEP};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Volume,
    Other,
}

const SLIDER: Rect = Rect {
    x: 100.0,
    y: 200.0,
    w: 400.0,
    h: 30.0,
};
const OTHER: Rect = Rect {
    x: 100.0,
    y: 300.0,
    w: 400.0,
    h: 100.0,
};

/// A frame with the slider at `value` and something else to click under it.
fn draw(ui: &mut Ui<Act>, value: f32, readout: &str) -> Paint {
    let mut p = paint(2.0);
    ui.begin();
    ui.slider(&mut p, SLIDER, "volume", value, readout, Act::Volume);
    ui.area(OTHER, Act::Other);
    p
}

fn kinds(events: &[Event<Act>]) -> Vec<(Act, Kind)> {
    events.iter().map(|e| (e.action, e.kind)).collect()
}

/// The value a press at `x` on the slider sets.
fn set_at(x: f32, readout: &str) -> f32 {
    let mut ui = Ui::new(THEME);
    draw(&mut ui, 0.5, readout);
    let got = Mouse::default().click(&mut ui, (x, SLIDER.y + 15.0));
    match kinds(&got).as_slice() {
        [(Act::Volume, Kind::Set(v))] => *v,
        other => panic!("a press at {x} gave {other:?}"),
    }
}

/// The value under `x` as the drawn slider shows it: how far along the
/// track's bar (the one thing drawn in the line colour) `x` is, 0 before
/// it and 1 past it. Worked out from the picture, not asked of the widget.
fn on_track(x: f32) -> f32 {
    let mut ui = Ui::new(THEME);
    let p = draw(&mut ui, 0.5, "50%");
    let bar = ink(&p, 0, |c| c == drawn(THEME.line)).unwrap_or_default();
    assert!(bar.w > 100.0 && bar.x > SLIDER.x && bar.right() < SLIDER.right());
    ((x - bar.x) / bar.w).clamp(0.0, 1.0)
}

/// The one event of a drag frame: the slider's, dragged to this value.
fn dragged_to(events: &[Event<Act>]) -> f32 {
    match kinds(events).as_slice() {
        [(Act::Volume, Kind::Drag(v))] => *v,
        other => panic!("not one drag of the slider: {other:?}"),
    }
}

/// Whether a value is the one expected, to a hundredth (the bar is drawn
/// on whole pixels).
fn near(got: f32, want: f32) -> bool {
    (got - want).abs() < 0.01
}

/// Where the filled part of the slider drawn at `value` ends.
fn filled_to(value: f32) -> Option<f32> {
    let mut ui = Ui::new(THEME);
    let p = draw(&mut ui, value, "50%");
    ink(&p, 0, |c| c == drawn(THEME.accent)).map(|r| r.right())
}

/// A press anywhere on the slider sets it: 0 from its left end, 1 at its
/// right end, never less from further right, and in between the value that
/// draws the filled track up to the pointer.
#[test]
fn a_press_sets_the_value_under_the_pointer() {
    let mut last = 0.0;
    let mut between = 0;
    for step in 0..400 {
        let x = SLIDER.x + step as f32;
        let v = set_at(x, "50%");
        assert!((0.0..=1.0).contains(&v), "{v} at {x}");
        assert!(v >= last, "{v} at {x} after {last}");
        assert!(
            near(v, on_track(x)),
            "{v} at {x}, the bar says {}",
            on_track(x)
        );
        last = v;
        if v > 0.02 && v < 1.0 {
            between += 1;
            let end = filled_to(v).unwrap();
            assert!((end - x).abs() <= 1.0, "set at {x}, filled to {end}");
        }
    }
    assert_eq!(set_at(SLIDER.x, "50%"), 0.0);
    assert_eq!(last, 1.0);
    assert!(between > 100, "only {between} pixels of track");
}

/// A slider is drawn full at 1, empty at 0, and a value outside 0..=1 as
/// the nearest end; its name and readout fit.
#[test]
fn a_slider_is_drawn_as_full_as_its_value() {
    let full = filled_to(1.0).unwrap();
    let half = filled_to(0.5).unwrap();
    assert_eq!(filled_to(0.0), None);
    assert!(half < full && full <= SLIDER.right());
    // Full is the whole bar, half its middle (the bar from the line colour).
    assert!(near(on_track(full), 1.0) && near(on_track(half), 0.5));
    assert_eq!(filled_to(7.0), Some(full));
    assert_eq!(filled_to(-3.0), None);
    let mut ui = Ui::new(THEME);
    draw(&mut ui, 0.5, "50%");
    assert_eq!(ui.clipped(), 0);
}

/// Without a readout the track takes its room: values past where the
/// readout's track ended are still under 1.
#[test]
fn a_slider_without_a_readout_has_a_longer_track() {
    let end = |readout: &str| {
        (0..400)
            .map(|s| SLIDER.x + s as f32)
            .find(|x| set_at(*x, readout) >= 1.0)
            .unwrap()
    };
    assert!(end("") > end("50%") + 20.0);
}

/// A press begins a drag that follows the pointer wherever it goes (over
/// other widgets, past the ends, out of the window) and ends when the
/// button is let go: `Set`, then `Drag`s, then one `Release`. Nothing else
/// is clicked on the way, and each value is where the pointer is along the drawn bar.
#[test]
fn a_drag_goes_on_until_the_button_is_let_go() {
    let mut ui = Ui::new(THEME);
    draw(&mut ui, 0.5, "50%");
    let mut mouse = Mouse::default();
    assert!(!ui.dragging());

    let down = mouse.to((300.0, SLIDER.y + 15.0)).down().frame(&mut ui);
    let set = match kinds(&down).as_slice() {
        [(Act::Volume, Kind::Set(v))] => *v,
        other => panic!("a press gave {other:?}"),
    };
    assert!(near(set, on_track(300.0)), "{set}");
    assert!(
        set > 0.2 && set < 0.5,
        "300 is left of the bar's middle: {set}"
    );
    assert!(ui.dragging());

    // Held still: the drag goes on with the same value.
    let still = mouse.frame(&mut ui);
    assert!(near(dragged_to(&still), on_track(300.0)));

    for x in [350.0, 280.0, 411.0] {
        let over_other = mouse.to((x, OTHER.y + 50.0)).frame(&mut ui);
        assert!(near(dragged_to(&over_other), on_track(x)), "at {x}");
        assert_eq!(over_other[0].at, (x, OTHER.y + 50.0));
    }
    let right = mouse.to((5000.0, -40.0)).frame(&mut ui);
    assert_eq!(kinds(&right), [(Act::Volume, Kind::Drag(1.0))]);
    let left = mouse.to((-5000.0, 900.0)).frame(&mut ui);
    assert_eq!(kinds(&left), [(Act::Volume, Kind::Drag(0.0))]);

    // The wheel does not fight a drag.
    let wheel = mouse.to(centre(SLIDER)).wheel(3.0).frame(&mut ui);
    assert_eq!(wheel.len(), 1);
    assert!(matches!(wheel[0].kind, Kind::Drag(_)));

    // Out of the window there is nothing to say, and the drag waits.
    assert_eq!(mouse.away().frame(&mut ui), []);
    assert!(ui.dragging());

    let up = mouse.to(centre(OTHER)).up().frame(&mut ui);
    assert_eq!(kinds(&up), [(Act::Volume, Kind::Release)]);
    assert!(!ui.dragging());
    assert_eq!(mouse.frame(&mut ui), []);
    assert_eq!(mouse.to(centre(SLIDER)).frame(&mut ui), []);
}

/// A drag is the slider's that the press began on, whatever is drawn
/// afterwards: frames drawn again, the slider gone, the button let go
/// outside the window. It always ends with its `Release`.
#[test]
fn a_drag_outlives_what_was_drawn() {
    let mut ui = Ui::new(THEME);
    draw(&mut ui, 0.5, "50%");
    let mut mouse = Mouse::default();
    mouse.to(centre(SLIDER)).down().frame(&mut ui);

    draw(&mut ui, 0.7, "70%");
    let again = mouse.to((310.0, 10.0)).frame(&mut ui);
    assert!(near(dragged_to(&again), on_track(310.0)));

    ui.begin();
    let gone = mouse.to((320.0, 10.0)).frame(&mut ui);
    assert!(near(dragged_to(&gone), on_track(320.0)));

    let up = mouse.away().up().frame(&mut ui);
    assert_eq!(kinds(&up), [(Act::Volume, Kind::Release)]);
    assert!(!ui.dragging());
}

/// While it is dragged a slider is drawn as pointed at, though the pointer
/// is elsewhere.
#[test]
fn a_dragged_slider_stays_lit() {
    let rest = drawn(THEME.accent.mix(THEME.text, 0.4));
    let mut ui = Ui::new(THEME);
    let p = draw(&mut ui, 0.5, "50%");
    assert!(ink(&p, 0, |c| c == rest).is_some(), "a knob at rest");

    let mut mouse = Mouse::default();
    mouse.to(centre(SLIDER)).down().frame(&mut ui);
    mouse.to(centre(OTHER)).frame(&mut ui);
    let p = draw(&mut ui, 0.5, "50%");
    assert_eq!(
        ink(&p, 0, |c| c == rest),
        None,
        "the knob of a dragged slider"
    );

    mouse.up().frame(&mut ui);
    let p = draw(&mut ui, 0.5, "50%");
    assert!(ink(&p, 0, |c| c == rest).is_some());
}

/// The wheel over a slider sets it a step per line from the value it was
/// drawn with, within 0..=1, and begins no drag; over anything else it is
/// a scroll.
#[test]
fn the_wheel_moves_a_slider_a_step_a_line() {
    let wheel = |value: f32, lines: f32, at: (f32, f32)| {
        let mut ui = Ui::new(THEME);
        draw(&mut ui, value, "");
        let got = Mouse::default().to(at).wheel(lines).frame(&mut ui);
        assert!(!ui.dragging());
        kinds(&got)
    };
    let on = centre(SLIDER);
    assert_eq!(
        wheel(0.5, 1.0, on),
        [(Act::Volume, Kind::Set(0.5 + WHEEL_STEP))]
    );
    assert_eq!(
        wheel(0.5, -3.0, on),
        [(Act::Volume, Kind::Set(0.5 - 3.0 * WHEEL_STEP))]
    );
    assert_eq!(wheel(0.99, 2.0, on), [(Act::Volume, Kind::Set(1.0))]);
    assert_eq!(wheel(0.01, -2.0, on), [(Act::Volume, Kind::Set(0.0))]);
    // Drawn past an end, it steps from that end.
    assert_eq!(
        wheel(9.0, -1.0, on),
        [(Act::Volume, Kind::Set(1.0 - WHEEL_STEP))]
    );
    assert_eq!(wheel(0.5, 0.0, on), []);
    assert_eq!(
        wheel(0.5, -1.0, centre(OTHER)),
        [(Act::Other, Kind::Scroll(-1.0))]
    );
    // The same anywhere on it: the wheel does not read the pointer's place.
    for at in [
        (SLIDER.x + 2.0, SLIDER.y + 2.0),
        (SLIDER.right() - 2.0, SLIDER.bottom() - 2.0),
    ] {
        assert_eq!(
            wheel(0.5, 1.0, at),
            [(Act::Volume, Kind::Set(0.5 + WHEEL_STEP))]
        );
    }
}

/// An app that notes every slider event in a history, a drag as "more",
/// undoes a whole press-and-drag in one step, and each wheel line or new
/// press in its own.
#[test]
fn a_press_and_its_drag_are_one_step_to_undo() {
    let mut ui = Ui::new(THEME);
    let mut history = History::new();
    let mut volume = 0.5_f32;
    let mut mouse = Mouse::default();
    let mut frame = |mouse: &mut Mouse, volume: &mut f32, history: &mut History<f32>| {
        draw(&mut ui, *volume, "");
        for e in mouse.frame(&mut ui) {
            let before = *volume;
            match e.kind {
                Kind::Set(v) => {
                    *volume = v;
                    history.note(before, volume, false);
                }
                Kind::Drag(v) => {
                    *volume = v;
                    history.note(before, volume, true);
                }
                _ => {}
            }
        }
    };

    // A press, a drag through many values, let go.
    mouse.to((250.0, SLIDER.y + 10.0)).down();
    frame(&mut mouse, &mut volume, &mut history);
    for x in (260..420).step_by(7) {
        mouse.to((x as f32, 500.0));
        frame(&mut mouse, &mut volume, &mut history);
    }
    mouse.up();
    frame(&mut mouse, &mut volume, &mut history);
    let dragged = volume;
    // The drag's last frame had the pointer at 414. With no readout the
    // track is what the name (a 34 % of the 400) leaves, less 6 pixels at
    // each end: from 242, 252 long. (414 - 242) / 252 = 0.6825.
    assert!(near(dragged, 0.6825), "{dragged}");
    assert!(dragged != 0.5);

    // Two lines of the wheel, a frame each.
    for _ in 0..2 {
        mouse.to(centre(SLIDER)).wheel(-1.0);
        frame(&mut mouse, &mut volume, &mut history);
    }
    let wheeled = volume;
    assert!((wheeled - (dragged - 2.0 * WHEEL_STEP)).abs() < 1e-6);

    // A second press and drag.
    mouse.to((300.0, SLIDER.y + 10.0)).down();
    frame(&mut mouse, &mut volume, &mut history);
    mouse.to((330.0, SLIDER.y + 10.0));
    frame(&mut mouse, &mut volume, &mut history);
    mouse.up();
    frame(&mut mouse, &mut volume, &mut history);

    let mut back = Vec::new();
    while let Some(v) = history.undo(volume) {
        volume = v;
        back.push(v);
    }
    assert_eq!(
        back,
        [wheeled, dragged - WHEEL_STEP, dragged, 0.5],
        "four steps: the second drag, two wheel lines, the first drag"
    );
}

/// A press a quarter, a half and three quarters along the track sets just
/// that, to a thousandth, and a press past either end of it 0 and 1.
///
/// The track by hand, for a slider 400 wide from x = 100 at a dot of 2,
/// with a readout: the name takes the left 34 % (136 pixels, to 236), the
/// readout the right 16 % (64 pixels, from 436), and the track keeps 3
/// dots (6 pixels) clear of both: from 242 to 430, 188 long. A quarter of
/// 188 is 47: the quarters are at 289, 336 and 383.
#[test]
fn a_press_a_quarter_along_the_track_sets_a_quarter() {
    for (x, want) in [(289.0, 0.25), (336.0, 0.5), (383.0, 0.75)] {
        let v = set_at(x, "50%");
        assert!((v - want).abs() < 0.001, "a press at {x} set {v}");
    }
    // A pixel before the track and a pixel after it.
    assert_eq!(set_at(241.0, "50%"), 0.0);
    assert_eq!(set_at(431.0, "50%"), 1.0);
}
