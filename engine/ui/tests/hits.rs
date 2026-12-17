//! Who gets the press: the widget drawn last where the pointer is, and what
//! is drawn over the screen (a list, a help sheet) before anything under it.

mod kit;

use gpu::{Paint, Rect};
use kit::{Dice, Mouse, Rng, SCREEN, THEME, centre, drawn, ink, paint, within};
use ui::{Kind, Ui};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    Under(usize),
    Item(usize),
    Close,
}

/// The kinds of what a click at `at` did, with the action each was for.
fn click(ui: &mut Ui<Act>, at: (f32, f32)) -> Vec<(Act, Kind)> {
    Mouse::default()
        .click(ui, at)
        .into_iter()
        .map(|e| (e.action, e.kind))
        .collect()
}

/// Where two areas overlap the one drawn last takes the click, alone; where
/// only one is, that one does; where none is, nothing happens.
#[test]
fn the_widget_drawn_last_takes_the_press() {
    let mut ui = Ui::new(THEME);
    ui.begin();
    ui.area(Rect::new(100.0, 100.0, 200.0, 200.0), Act::Under(0));
    ui.area(Rect::new(200.0, 200.0, 200.0, 200.0), Act::Under(1));
    assert_eq!(
        click(&mut ui, (150.0, 150.0)),
        [(Act::Under(0), Kind::Click)]
    );
    assert_eq!(
        click(&mut ui, (250.0, 250.0)),
        [(Act::Under(1), Kind::Click)]
    );
    assert_eq!(
        click(&mut ui, (350.0, 350.0)),
        [(Act::Under(1), Kind::Click)]
    );
    assert_eq!(click(&mut ui, (50.0, 50.0)), []);
    assert_eq!(click(&mut ui, (450.0, 150.0)), []);
}

/// An event says where the pointer was, and each button and the wheel has
/// its own kind; a pointer that only moves, or is outside the window, does
/// nothing.
#[test]
fn a_press_a_right_press_and_the_wheel_are_told_apart() {
    let mut ui = Ui::new(THEME);
    ui.begin();
    ui.area(Rect::new(10.0, 10.0, 100.0, 100.0), Act::Under(7));
    let mut mouse = Mouse::default();
    let at = (40.0, 60.0);

    assert_eq!(mouse.to(at).frame(&mut ui), []);
    let left = mouse.down().frame(&mut ui);
    assert_eq!(left.len(), 1);
    assert_eq!(
        (left[0].action, left[0].kind, left[0].at),
        (Act::Under(7), Kind::Click, at)
    );
    // Held is not pressed again.
    assert_eq!(mouse.frame(&mut ui), []);
    mouse.up();

    let right = mouse.right().frame(&mut ui);
    assert_eq!(right.len(), 1);
    assert_eq!(right[0].kind, Kind::RightClick);

    let wheel = mouse.wheel(-2.0).frame(&mut ui);
    assert_eq!(wheel.len(), 1);
    assert_eq!(
        (wheel[0].action, wheel[0].kind),
        (Act::Under(7), Kind::Scroll(-2.0))
    );

    assert_eq!(mouse.away().down().wheel(1.0).frame(&mut ui), []);
}

/// `begin` forgets the last frame: what is not drawn again can't be clicked.
#[test]
fn a_widget_not_drawn_again_is_gone() {
    let mut ui = Ui::new(THEME);
    let r = Rect::new(10.0, 10.0, 100.0, 100.0);
    ui.begin();
    ui.area(r, Act::Under(0));
    assert_eq!(ui.targets().count(), 1);
    ui.begin();
    assert_eq!(ui.targets().count(), 0);
    assert_eq!(click(&mut ui, centre(r)), []);
}

/// The pointer is over the topmost widget under it and no other: that one
/// is `hovered`, and `over` says whether there is one at all.
#[test]
fn only_the_topmost_widget_under_the_pointer_is_hovered() {
    let mut ui = Ui::new(THEME);
    let (low, high) = (
        Rect::new(0.0, 0.0, 300.0, 300.0),
        Rect::new(100.0, 100.0, 100.0, 100.0),
    );
    ui.begin();
    ui.area(low, Act::Under(0));
    ui.area(high, Act::Under(1));
    let mut mouse = Mouse::default();
    assert!(!ui.over());

    mouse.to((150.0, 150.0)).frame(&mut ui);
    assert!(ui.over() && ui.hovered(high) && !ui.hovered(low));
    mouse.to((50.0, 50.0)).frame(&mut ui);
    assert!(ui.over() && ui.hovered(low) && !ui.hovered(high));
    mouse.to((500.0, 500.0)).frame(&mut ui);
    assert!(!ui.over() && !ui.hovered(low) && !ui.hovered(high));
    mouse.to((50.0, 50.0)).frame(&mut ui);
    mouse.away().frame(&mut ui);
    assert!(!ui.over());
}

/// Every widget that draws is clickable where it drew: a click anywhere in
/// a button's or a row's rectangle is its click, both buttons of a stepper
/// are there with the lower one on the left, and all of them put something
/// in the paint.
#[test]
fn what_is_drawn_can_be_clicked() {
    let mut ui = Ui::new(THEME);
    let mut p = paint(2.0);
    let (button, row, stepper) = (
        Rect::new(20.0, 20.0, 160.0, 40.0),
        Rect::new(20.0, 80.0, 300.0, 30.0),
        Rect::new(20.0, 130.0, 400.0, 36.0),
    );
    ui.begin();
    ui.button(&mut p, button, "play", false, Act::Under(0));
    let after_button = p.marks.len();
    ui.row(&mut p, row, "a row", false, Act::Under(1));
    let after_row = p.marks.len();
    ui.stepper(
        &mut p,
        stepper,
        "tempo",
        "120",
        Act::Under(2),
        Act::Under(3),
    );
    assert!(0 < after_button && after_button < after_row && after_row < p.marks.len());
    assert_eq!(ui.clipped(), 0);

    for (r, want) in [(button, Act::Under(0)), (row, Act::Under(1))] {
        for (fx, fy) in [(0.0, 0.0), (0.5, 0.5), (0.99, 0.99), (0.99, 0.0)] {
            let got = click(&mut ui, (r.x + r.w * fx, r.y + r.h * fy));
            assert_eq!(got, [(want, Kind::Click)]);
        }
    }
    let side = |a: Act| ui.targets().find(|(_, t)| **t == a).map(|(r, _)| r);
    let (down, up) = (side(Act::Under(2)).unwrap(), side(Act::Under(3)).unwrap());
    assert!(within(down, stepper, 0.01) && within(up, stepper, 0.01));
    assert!(down.right() <= up.x, "down {down:?} is left of up {up:?}");
    assert_eq!(click(&mut ui, centre(down)), [(Act::Under(2), Kind::Click)]);
    assert_eq!(click(&mut ui, centre(up)), [(Act::Under(3), Kind::Click)]);
    // The name and the value between them are not for clicking.
    assert_eq!(click(&mut ui, (stepper.x + 5.0, stepper.y + 18.0)), []);
}

/// `targets` gives every clickable rectangle bottom first, and `smaller`
/// those under a least size in either direction.
#[test]
fn targets_are_listed_bottom_first_and_the_small_ones_found() {
    let mut ui = Ui::new(THEME);
    ui.begin();
    let rects = [
        Rect::new(0.0, 0.0, 50.0, 50.0),
        Rect::new(60.0, 0.0, 23.0, 50.0),
        Rect::new(120.0, 0.0, 50.0, 23.5),
        Rect::new(180.0, 0.0, 24.0, 24.0),
    ];
    for (i, r) in rects.iter().enumerate() {
        ui.area(*r, Act::Under(i));
    }
    let all: Vec<(Rect, Act)> = ui.targets().map(|(r, a)| (r, *a)).collect();
    let want: Vec<(Rect, Act)> = rects
        .iter()
        .enumerate()
        .map(|(i, r)| (*r, Act::Under(i)))
        .collect();
    assert_eq!(all, want);
    let small: Vec<Act> = ui.smaller(24.0).map(|(_, a)| *a).collect();
    assert_eq!(small, [Act::Under(1), Act::Under(2)]);
    assert_eq!(ui.smaller(1.0).count(), 0);
}

/// A button shows its state: lit when on, and marked while the pointer is
/// over it, each a different drawing of the same shape.
#[test]
fn a_button_shows_that_it_is_on_or_pointed_at() {
    let r = Rect::new(20.0, 20.0, 160.0, 40.0);
    let fill = |on: bool, point: bool| {
        let mut ui = Ui::new(THEME);
        let mut p = paint(2.0);
        ui.begin();
        ui.button(&mut p, r, "play", on, Act::Under(0));
        if point {
            Mouse::default().to(centre(r)).frame(&mut ui);
        }
        let mut p = paint(2.0);
        ui.begin();
        ui.button(&mut p, r, "play", on, Act::Under(0));
        (p.marks[0].color, p.marks.len())
    };
    let (plain, n) = fill(false, false);
    let (on, n_on) = fill(true, false);
    let (hot, n_hot) = fill(false, true);
    assert_eq!(plain, drawn(THEME.panel));
    assert!(on != plain && hot != plain && on != hot);
    assert_eq!((n, n), (n_on, n_hot));
}

/// A row shows that it is picked or pointed at by drawing more under its
/// text; `list` lights the picked row only.
#[test]
fn a_list_lights_its_picked_row() {
    let r = Rect::new(20.0, 20.0, 300.0, 120.0);
    let items = ["one", "two", "three", "four"];
    let lit = |picked: Option<usize>| {
        let mut ui = Ui::new(THEME);
        let mut p = paint(2.0);
        ui.begin();
        ui.list(&mut p, r, 30.0, &items, picked, Act::Item);
        ink(&p, 0, |c| c == drawn(THEME.accent))
    };
    assert_eq!(lit(None), None);
    for i in 0..items.len() {
        let mark = lit(Some(i)).unwrap();
        let row = Rect::new(r.x, r.y + i as f32 * 30.0, r.w, 30.0);
        assert!(within(mark, row, 0.5), "row {i}: {mark:?} not in {row:?}");
    }

    // Pointed at, a row that is not picked draws something under its text.
    let count = |point: bool| {
        let mut ui = Ui::new(THEME);
        ui.begin();
        ui.list(&mut paint(2.0), r, 30.0, &items, None, Act::Item);
        if point {
            Mouse::default().to((r.x + 5.0, r.y + 5.0)).frame(&mut ui);
        }
        let mut p = paint(2.0);
        ui.begin();
        ui.list(&mut p, r, 30.0, &items, None, Act::Item);
        p.marks.len()
    };
    assert!(count(true) > count(false));
}

/// `list` draws as many rows as fit its height (a list sized for its rows
/// keeps them all), top down, each its own item's click, and says how many.
#[test]
fn a_list_draws_the_rows_that_fit_and_says_how_many() {
    let mut rng = Rng::new(11);
    for _ in 0..60 {
        let items: Vec<String> = (0..rng.int(0, 12)).map(|i| format!("item {i}")).collect();
        let row_h = rng.quarter(12.0, 40.0);
        let fit = rng.int(0, 14) as usize;
        // Sized for `fit` rows and a part of one more.
        let r = Rect::new(
            rng.quarter(0.0, 100.0),
            rng.quarter(0.0, 100.0),
            rng.quarter(80.0, 400.0),
            fit as f32 * row_h + rng.quarter(0.0, row_h - 1.0),
        );
        let mut ui = Ui::new(THEME);
        let mut p = paint(2.0);
        ui.begin();
        let n = ui.list(&mut p, r, row_h, &items, None, Act::Item);
        assert_eq!(n, fit.min(items.len()), "{} items in {r:?}", items.len());

        let rows: Vec<(Rect, Act)> = ui.targets().map(|(r, a)| (r, *a)).collect();
        assert_eq!(rows.len(), n);
        for (i, (row, act)) in rows.iter().enumerate() {
            assert_eq!(*act, Act::Item(i));
            assert!(within(*row, r, 0.01), "row {row:?} outside {r:?}");
            assert!((row.y - (r.y + i as f32 * row_h)).abs() < 0.01 && row.h == row_h);
            assert_eq!(click(&mut ui, centre(*row)), [(Act::Item(i), Kind::Click)]);
        }
    }
}

/// A frame with buttons under an open list of `n` items.
fn open(ui: &mut Ui<Act>, n: usize) -> Paint {
    let mut p = paint(2.0);
    let items: Vec<String> = (0..n).map(|i| format!("song {i}")).collect();
    ui.begin();
    for (i, r) in under().into_iter().enumerate() {
        ui.button(&mut p, r, "under", false, Act::Under(i));
    }
    ui.pick(&mut p, SCREEN, "songs", &items, None, Act::Item, Act::Close);
    p
}

/// Buttons all over the screen, for a list to cover.
fn under() -> Vec<Rect> {
    let mut all = Vec::new();
    for ix in 0..8 {
        for iy in 0..6 {
            all.push(Rect::new(
                ix as f32 * 100.0,
                iy as f32 * 100.0,
                100.0,
                100.0,
            ));
        }
    }
    all
}

/// The card of the list drawn in `p`: what its outline goes round.
fn card(p: &Paint) -> Rect {
    ink(p, 0, |c| c == drawn(THEME.accent)).unwrap_or_default()
}

/// The items the open list shows now, top down.
fn shown(ui: &Ui<Act>) -> Vec<usize> {
    ui.targets()
        .filter_map(|(_, a)| match a {
            Act::Item(i) => Some(*i),
            _ => None,
        })
        .collect()
}

/// A list over the screen covers it: no click reaches a button under it,
/// wherever it lands. A click on a row picks that item, off the card it
/// closes the list, and nowhere does one click do two things.
#[test]
fn an_open_list_covers_everything_under_it() {
    for n in [0, 3, 40] {
        let mut ui = Ui::new(THEME);
        let p = open(&mut ui, n);
        let card = card(&p);
        assert!(within(card, SCREEN, 0.5) && card.w > 100.0 && card.h > 50.0);
        let mut picked = Vec::new();
        for ix in 0..80 {
            for iy in 0..60 {
                let at = (ix as f32 * 10.0 + 5.0, iy as f32 * 10.0 + 5.0);
                let got = click(&mut ui, at);
                assert!(got.len() <= 1, "{at:?}: {got:?}");
                match got.first() {
                    Some((Act::Under(_), _)) => panic!("{at:?} reached {got:?}"),
                    Some((Act::Item(i), kind)) => {
                        assert_eq!(*kind, Kind::Click);
                        assert!(card.contains(at));
                        picked.push(*i);
                    }
                    Some((Act::Close, kind)) => assert_eq!(*kind, Kind::Click),
                    None => assert!(card.contains(at), "{at:?} off the card did nothing"),
                }
                if !card.shrink(-2.0).contains(at) {
                    assert_eq!(got, [(Act::Close, Kind::Click)], "{at:?} is off the card");
                }
            }
        }
        picked.dedup();
        assert_eq!(picked.is_empty(), n == 0);
        if n == 3 {
            picked.sort_unstable();
            picked.dedup();
            assert_eq!(picked, [0, 1, 2]);
        }
    }
}

/// "Clicking off the card closes it": a click on the card, anywhere but its
/// close button, leaves the list open: on its title and its edge too.
#[test]
fn a_click_on_the_card_does_not_close_the_list() {
    for n in [0, 3, 40] {
        let mut ui = Ui::new(THEME);
        let p = open(&mut ui, n);
        let card = card(&p).shrink(3.0);
        let shut: Vec<Rect> = ui
            .targets()
            .filter(|(r, a)| **a == Act::Close && *r != SCREEN && r.h < 60.0 && r.w < card.w / 3.0)
            .map(|(r, _)| r)
            .collect();
        let mut closing = Vec::new();
        for ix in 0..=40 {
            for iy in 0..=40 {
                let at = (
                    card.x + card.w * ix as f32 / 40.0 * 0.999,
                    card.y + card.h * iy as f32 / 40.0 * 0.999,
                );
                let got = click(&mut ui, at);
                if got == [(Act::Close, Kind::Click)] && !shut.iter().any(|r| r.contains(at)) {
                    closing.push(at);
                }
            }
        }
        assert!(
            closing.is_empty(),
            "{n} items, card {card:?}: {} points on the card close the list, the first {:?}",
            closing.len(),
            closing.first()
        );
    }
}

/// A list with a few items shows them all, in order, and its close button
/// closes it.
#[test]
fn a_short_list_shows_every_item() {
    let mut ui = Ui::new(THEME);
    let p = open(&mut ui, 5);
    assert_eq!(shown(&ui), [0, 1, 2, 3, 4]);
    assert_eq!(ui.clipped(), 0);
    // The close button: the one small target on the card that closes.
    let card = card(&p);
    let shut: Vec<Rect> = ui
        .targets()
        .filter(|(r, a)| **a == Act::Close && r.w < card.w / 3.0 && r.h < 60.0)
        .map(|(r, _)| r)
        .collect();
    assert_eq!(shut.len(), 1, "{shut:?}");
    assert!(within(shut[0], card, 0.5));
    assert_eq!(click(&mut ui, centre(shut[0])), [(Act::Close, Kind::Click)]);
    // The wheel has nothing to turn.
    let mut mouse = Mouse::default();
    assert_eq!(mouse.to(centre(card)).wheel(-3.0).frame(&mut ui), []);
    open(&mut ui, 5);
    assert_eq!(shown(&ui), [0, 1, 2, 3, 4]);
}

/// A list too long for its card shows a run of items in order from the
/// top; the wheel over it turns it line by line (a small turn is a line),
/// down and back up, never past either end, and tells the app nothing.
#[test]
fn the_wheel_turns_a_long_list_within_its_ends() {
    let n = 40;
    let mut ui = Ui::new(THEME);
    let p = open(&mut ui, n);
    let card = card(&p);
    let first = shown(&ui);
    let rows = first.len();
    assert!(rows > 1 && rows < n);
    assert_eq!(first, (0..rows).collect::<Vec<_>>());
    assert_eq!(ui.clipped(), 0);

    let mut mouse = Mouse::default();
    mouse.to(centre(card));
    let mut turn = |ui: &mut Ui<Act>, lines: f32| {
        assert_eq!(mouse.wheel(lines).frame(ui), []);
        open(ui, n);
        shown(ui)
    };
    assert_eq!(turn(&mut ui, 1.0), first, "up at the top stays");
    assert_eq!(turn(&mut ui, -0.2), (1..=rows).collect::<Vec<_>>());
    assert_eq!(turn(&mut ui, -3.0), (4..rows + 4).collect::<Vec<_>>());
    assert_eq!(turn(&mut ui, 2.0), (2..rows + 2).collect::<Vec<_>>());
    assert_eq!(turn(&mut ui, -1000.0), (n - rows..n).collect::<Vec<_>>());
    assert_eq!(turn(&mut ui, -1.0), (n - rows..n).collect::<Vec<_>>());
    assert_eq!(turn(&mut ui, 1000.0), first);
}

/// Where a click turns the list of `n` items shown from its top instead of
/// telling the app: the arrows, by how many rows each moves it from row 1,
/// the one that moves it up first.
fn arrows(n: usize) -> Vec<((f32, f32), i64)> {
    let mut found = Vec::new();
    let mut probe = Ui::new(THEME);
    let p = open(&mut probe, n);
    let spots: Vec<(f32, f32)> = probe
        .targets()
        .filter(|(r, a)| **a == Act::Close && *r != SCREEN && within(*r, card(&p), 0.5))
        .map(|(r, _)| centre(r))
        .collect();
    for at in spots {
        let mut ui = Ui::new(THEME);
        open(&mut ui, n);
        let mut mouse = Mouse::default();
        mouse.to(centre(card(&p))).wheel(-1.0).frame(&mut ui);
        open(&mut ui, n);
        let before = shown(&ui);
        let got = click(&mut ui, at);
        open(&mut ui, n);
        let after = shown(&ui);
        if let (Some(a), Some(b)) = (before.first(), after.first())
            && a != b
        {
            assert_eq!(got, [], "a click that turns the list tells the app nothing");
            found.push((at, *b as i64 - *a as i64));
        }
    }
    found.sort_by_key(|(_, rows)| *rows);
    found
}

/// A long list has two arrows that move it a page (the rows shown) up and
/// down; paging down from the top shows every item, each page following
/// the last with none skipped, and the last page ends with the last item.
#[test]
fn the_arrows_page_through_every_item() {
    for n in [14, 25, 40, 97] {
        let mut ui = Ui::new(THEME);
        open(&mut ui, n);
        let rows = shown(&ui).len();
        assert!(rows < n, "{n} items fit: no pages to test");
        let found = arrows(n);
        assert_eq!(found.len(), 2, "{n}: {found:?}");
        let (up, down) = (found[0], found[1]);
        assert!(up.1 < 0 && down.1 > 0, "{found:?}");
        assert!(up.0.0 < down.0.0, "up is left of down");

        let mut seen = shown(&ui);
        for _ in 0..n {
            assert_eq!(click(&mut ui, down.0), []);
            open(&mut ui, n);
            let page = shown(&ui);
            assert_eq!(page.len(), rows);
            // Every row of every page is its own item's click.
            let on_page: Vec<(Rect, Act)> = ui
                .targets()
                .filter(|(_, a)| matches!(a, Act::Item(_)))
                .map(|(r, a)| (r, *a))
                .collect();
            for (k, (r, act)) in on_page.into_iter().enumerate() {
                assert_eq!(act, Act::Item(page[0] + k));
                assert_eq!(click(&mut ui, centre(r)), [(act, Kind::Click)]);
            }
            assert!(page.windows(2).all(|w| w[0] + 1 == w[1]), "{page:?}");
            let last = *seen.last().unwrap();
            assert!(page[0] <= last + 1, "{n}: a page skipped after {last}");
            seen.extend(page.into_iter().filter(|i| *i > last));
        }
        assert_eq!(seen, (0..n).collect::<Vec<_>>());
        assert_eq!(shown(&ui).last(), Some(&(n - 1)));
        // A row of a later page is still that item's click.
        let (row, _) = ui.targets().find(|(_, a)| **a == Act::Item(n - 1)).unwrap();
        assert_eq!(
            click(&mut ui, centre(row)),
            [(Act::Item(n - 1), Kind::Click)]
        );

        for _ in 0..n {
            click(&mut ui, up.0);
            open(&mut ui, n);
        }
        assert_eq!(shown(&ui), (0..rows).collect::<Vec<_>>());
    }
}

/// A list that was closed opens at its top the next time; one that stays
/// open keeps its place from frame to frame, and a list that got shorter
/// while open still ends with its last item.
#[test]
fn a_closed_list_opens_at_its_top_again() {
    let n = 40;
    let mut ui = Ui::new(THEME);
    let p = open(&mut ui, n);
    let top = shown(&ui);
    assert_eq!(top.first(), Some(&0));
    let mut mouse = Mouse::default();
    mouse.to(centre(card(&p))).wheel(-7.0).frame(&mut ui);
    open(&mut ui, n);
    let moved = shown(&ui);
    assert_eq!(moved.first(), Some(&7));
    open(&mut ui, n);
    assert_eq!(shown(&ui), moved, "an open list stays where it is");

    mouse.wheel(-1000.0).frame(&mut ui);
    open(&mut ui, 20);
    let fewer = shown(&ui);
    assert_eq!(fewer.len(), moved.len());
    assert_eq!(fewer.last(), Some(&19), "a shorter list ends at its end");

    // A frame without the list: it is closed.
    ui.begin();
    open(&mut ui, n);
    assert_eq!(shown(&ui), top);
}

/// A help sheet covers the whole screen: a click anywhere closes it and
/// reaches nothing under it, and its text fits its card.
#[test]
fn a_click_anywhere_closes_a_help_sheet() {
    let mut ui = Ui::new(THEME);
    let mut p = paint(2.0);
    ui.begin();
    for (i, r) in under().into_iter().enumerate() {
        ui.button(&mut p, r, "under", false, Act::Under(i));
    }
    let from = p.marks.len();
    let help =
        "space plays and stops\nthe wheel over a slider moves it a little\n\nescape closes this";
    ui.sheet(&mut p, SCREEN, help, Act::Close);
    assert_eq!(ui.clipped(), 0);
    let text = ink(&p, from, |c| c == drawn(THEME.text)).unwrap();
    let card = ink(&p, from, |c| c == drawn(THEME.accent)).unwrap();
    assert!(
        within(text, card, 0.0),
        "{text:?} outside the card {card:?}"
    );
    assert!(within(card, SCREEN, 0.0));
    // From the top of the card, not centred: it reads like a page.
    assert!(text.y - card.y < card.bottom() - text.bottom());

    let mut rng = Rng::new(5);
    for _ in 0..200 {
        let at = (rng.quarter(0.0, 800.0), rng.quarter(0.0, 600.0));
        assert_eq!(click(&mut ui, at), [(Act::Close, Kind::Click)], "{at:?}");
    }
}

/// A help text too long for the screen is counted, not drawn past its card.
#[test]
fn a_help_sheet_that_cannot_fit_is_counted() {
    let mut ui = Ui::new(THEME);
    let mut p = paint(2.0);
    ui.begin();
    let long = Rng::new(3).text(4000, 9);
    ui.sheet(&mut p, SCREEN, &long, Act::Close);
    assert_eq!(ui.clipped(), 1);
    ui.begin();
    assert_eq!(ui.clipped(), 0, "a new frame counts from nothing");
}

/// However many items, when they all fit every one has a row to click (a
/// list of one once lost its row to rounding): on two window sizes and at
/// the sizes of text they have room for, top down in order, each inside the screen.
#[test]
fn every_item_of_a_list_that_fits_has_its_row() {
    let (small, large) = (
        Rect::new(0.0, 0.0, 1280.0, 694.0),
        Rect::new(0.0, 0.0, 1920.0, 1054.0),
    );
    // Eleven rows at dot 3 make a card 627 high (33 a line: 1.6 lines of
    // title, 1.5 a row, 30 around), more than the 85 % of the small screen.
    for (screen, dots) in [(small, &[1.0, 2.0][..]), (large, &[1.0, 2.0, 3.0][..])] {
        for &dot in dots {
            for n in 1..12 {
                let mut ui = Ui::new(THEME);
                let mut p = Paint::new(screen, dot);
                let items: Vec<String> = (0..n).map(|i| format!("save {i}")).collect();
                ui.begin();
                ui.pick(&mut p, screen, "load", &items, None, Act::Item, Act::Close);
                assert_eq!(
                    shown(&ui),
                    (0..n).collect::<Vec<_>>(),
                    "{n} items at dot {dot} on {screen:?}"
                );
                let rows: Vec<Rect> = ui
                    .targets()
                    .filter(|(_, a)| matches!(a, Act::Item(_)))
                    .map(|(r, _)| r)
                    .collect();
                assert!(rows.iter().all(|r| within(*r, screen, 0.0)));
                assert!(rows.windows(2).all(|w| w[0].bottom() <= w[1].y + 0.01));
            }
        }
    }
}

/// A list over the screen that is given the choice as it is now lights
/// that row and no other, opens showing it however far down it is, turns
/// from there as any list, and opens at it again after it was closed.
#[test]
fn a_list_over_the_screen_lights_the_choice_as_it_is_and_opens_at_it() {
    let n = 40;
    let items: Vec<String> = (0..n).map(|i| format!("sound {i}")).collect();
    let open = |ui: &mut Ui<Act>, picked: Option<usize>| {
        let mut p = paint(2.0);
        ui.begin();
        ui.pick(&mut p, SCREEN, "on", &items, picked, Act::Item, Act::Close);
        p
    };
    // The items whose rows have the mark of a lit row in them: something
    // in the accent's own colour (its bar at the left edge).
    let lit = |ui: &Ui<Act>, p: &Paint| -> Vec<usize> {
        let rows = ui.targets().filter_map(|(r, a)| match a {
            Act::Item(i) => Some((*i, r)),
            _ => None,
        });
        let inside = |r: Rect, [x, y]: [f32; 2]| {
            (r.x - 0.5..=r.right() + 0.5).contains(&x)
                && (r.y - 0.5..=r.bottom() + 0.5).contains(&y)
        };
        let marked = |r: Rect| {
            let mut accent = p.marks.iter().filter(|m| m.color == drawn(THEME.accent));
            accent.any(|m| m.corners().all(|c| inside(r, c)))
        };
        rows.filter(|(_, r)| marked(*r)).map(|(i, _)| i).collect()
    };
    let mut ui = Ui::new(THEME);
    let p = open(&mut ui, None);
    let rows = shown(&ui).len();
    assert!(rows > 1 && rows < n);
    assert_eq!(lit(&ui, &p), [], "no choice, and a row is lit");
    for k in [0, 1, rows - 1, rows, 2 * rows + 1, n - 1] {
        let mut ui = Ui::new(THEME);
        let p = open(&mut ui, Some(k));
        assert!(
            shown(&ui).contains(&k),
            "opened at {:?}, not {k}",
            shown(&ui)
        );
        assert_eq!(shown(&ui).len(), rows);
        assert_eq!(lit(&ui, &p), [k]);
        // Turned away from it, it is not lit; turned back, it is.
        let was = shown(&ui);
        let mut mouse = Mouse::default();
        mouse.to(centre(card(&p)));
        let away = if k < n / 2 { -1000.0 } else { 1000.0 };
        mouse.wheel(away).frame(&mut ui);
        let p = open(&mut ui, Some(k));
        assert!(!shown(&ui).contains(&k) && lit(&ui, &p).is_empty());
        // Closed and opened: at the choice again.
        ui.begin();
        let p = open(&mut ui, Some(k));
        assert_eq!((shown(&ui), lit(&ui, &p)), (was, vec![k]));
    }
}
