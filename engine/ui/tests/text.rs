//! Text that fits: on one line at the paint's dot, else wrapped, else at a
//! smaller dot, else clipped to its rectangle and counted; and the helpers
//! an app lays text out with (`wrap`, `cut`, `fits`, `one_size`).

mod kit;

use gpu::{Paint, Rect, rgb};
use kit::{Dice, Rng, SCREEN, THEME, ink, paint, places, within};
use ui::{Align, Ui, cut, fits, one_size, wrap};
use window::font;

/// A label of `text` in `r` on a new paint at `dot`: the paint, how many
/// texts were clipped, and the box around what was drawn.
fn label(dot: f32, floor: f32, r: Rect, text: &str, align: Align) -> (Paint, usize, Option<Rect>) {
    let mut ui: Ui<()> = Ui::new(THEME);
    ui.floor = floor;
    let mut p = paint(dot);
    ui.begin();
    ui.label(&mut p, r, text, THEME.text, align);
    let drawn = ink(&p, 0, |_| true);
    (p, ui.clipped(), drawn)
}

/// How many marks `text` takes drawn plainly on one line: the same at
/// any dot, and however its words are spread over lines.
fn letters(text: &str) -> usize {
    let mut p = paint(1.0);
    p.text(10.0, 10.0, text, rgb(0xffffff));
    p.marks.len()
}

/// A rectangle that holds exactly `cols` characters on `rows` lines at `dot`.
fn room(cols: usize, rows: usize, dot: f32) -> Rect {
    Rect::new(
        40.0,
        50.0,
        (cols * font::ADVANCE - 1) as f32 * dot,
        (rows * font::LINE - 2) as f32 * dot,
    )
}

const TEXT: &str = "tempo and swing";

/// How many letters go on a line `w` pixels wide at dot `d`: a letter is 5
/// dots and 1 of spacing, which the last one does not need.
fn columns(w: f32, d: f32) -> usize {
    (1..).take_while(|n| (n * 6 - 1) as f32 * d <= w).count()
}

/// How many lines go in `h` pixels at dot `d`: a line is 9 dots and 2 of
/// gap, which the last one does not need.
fn lines_in(h: f32, d: f32) -> usize {
    (1..).take_while(|n| (n * 11 - 2) as f32 * d <= h).count()
}

/// The plainest wrapping there is, to hold `wrap` against: each word goes
/// on the last line if it fits there after a space, else on a new one, in
/// pieces of a full line when it is longer than a line.
fn naive_lines(text: &str, cols: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let mut rest: Vec<char> = word.chars().collect();
        if let Some(last) = lines.last_mut()
            && last.chars().count() + 1 + rest.len() <= cols
        {
            last.push(' ');
            last.extend(rest);
            continue;
        }
        while rest.len() > cols {
            lines.push(rest.drain(..cols).collect());
        }
        lines.push(rest.into_iter().collect());
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// The dot the crate's rules give `text` in `r` on a paint at `dot`, worked
/// out the long way: the largest whole dot, the paint's at most and `floor`
/// at least, at which it fits with every word whole; failing that at every
/// dot, the largest at which it fits with words `broken`; else none.
fn dot_for(dot: f32, floor: f32, r: Rect, text: &str, broken: bool) -> Option<f32> {
    let top = dot.floor().max(1.0) as u32;
    let low = (floor.ceil().max(1.0) as u32).min(top);
    let longest = text.split_whitespace().map(|w| w.chars().count()).max();
    let fits_at = |d: u32, whole: bool| {
        let cols = columns(r.w, d as f32);
        cols > 0
            && !(whole && longest.is_some_and(|n| n > cols))
            && naive_lines(text, cols).len() <= lines_in(r.h, d as f32)
    };
    (low..=top)
        .rev()
        .find(|d| fits_at(*d, true))
        .or_else(|| (low..=top).rev().find(|d| broken && fits_at(*d, false)))
        .map(|d| d as f32)
}

/// A text with room for it is drawn on one line at the paint's dot.
#[test]
fn a_label_with_room_is_one_line_at_the_paints_dot() {
    for dot in [1.0, 2.0, 3.0, 5.0] {
        for align in [Align::Left, Align::Centre] {
            let r = room(TEXT.len(), 1, dot);
            let (p, clipped, ink) = label(dot, 1.0, r, TEXT, align);
            let ink = ink.unwrap();
            assert_eq!(clipped, 0);
            assert_eq!(p.smallest_text, dot);
            assert!(ink.h <= font::H as f32 * dot, "{ink:?} is one line");
            assert!(within(ink, r, 0.5));
            assert_eq!(p.marks.len(), letters(TEXT));
        }
    }
}

/// Too wide for one line, a text with room below is wrapped at the same
/// dot: more lines, nothing smaller, no letter lost.
#[test]
fn a_label_too_wide_for_a_line_is_wrapped_before_it_is_made_smaller() {
    for dot in [1.0, 2.0, 4.0] {
        // Room for "tempo and" and "swing", but not for the whole line.
        let r = room(9, 2, dot);
        let (p, clipped, ink) = label(dot, 1.0, r, TEXT, Align::Left);
        let ink = ink.unwrap();
        assert_eq!(clipped, 0);
        assert_eq!(p.smallest_text, dot);
        assert!(ink.h > font::LINE as f32 * dot, "{ink:?} is two lines");
        assert!(within(ink, r, 0.5));
        assert_eq!(p.marks.len(), letters(TEXT));
    }
}

/// With no room to wrap at the paint's dot, a text is drawn at the largest
/// whole dot at which it fits, whole.
#[test]
fn a_label_with_no_room_at_the_paints_dot_is_drawn_smaller() {
    // One line at dot 2 exactly.
    let r = room(TEXT.len(), 1, 2.0);
    for dot in [3.0, 4.0, 6.5] {
        let (p, clipped, ink) = label(dot, 1.0, r, TEXT, Align::Centre);
        assert_eq!(clipped, 0);
        assert_eq!(p.smallest_text, 2.0, "from a paint at {dot}");
        assert!(within(ink.unwrap(), r, 0.5));
        assert_eq!(p.marks.len(), letters(TEXT));
        assert_eq!(p.dot, dot, "the paint keeps its dot");
    }
}

/// A text that fits at no dot is drawn at 1 clipped to its rectangle (no
/// batch of it may show outside) and counted; the next frame counts anew.
#[test]
fn a_label_that_cannot_fit_is_clipped_and_counted() {
    let mut ui: Ui<()> = Ui::new(THEME);
    let mut p = paint(3.0);
    ui.begin();
    let r = Rect::new(100.0, 100.0, 40.0, 12.0);
    ui.label(
        &mut p,
        r,
        "a text much too long for a place this small",
        THEME.text,
        Align::Left,
    );
    assert_eq!(ui.clipped(), 1);
    assert_eq!(p.smallest_text, 1.0);
    assert!(!p.batches.is_empty());
    for b in &p.batches {
        assert!(within(b.clip, r, 0.0), "{:?} shows outside {r:?}", b.clip);
    }
    assert_eq!(p.clip(), SCREEN, "the clip ends with the label");
    assert_eq!(p.dot, 3.0);

    ui.label(
        &mut p,
        r,
        "and another one that is far too long as well",
        THEME.text,
        Align::Centre,
    );
    ui.label(&mut p, room(4, 1, 3.0), "fits", THEME.text, Align::Centre);
    assert_eq!(ui.clipped(), 2);
    ui.begin();
    assert_eq!(ui.clipped(), 0);
}

/// Whatever the text, the rectangle and the dot: a label that is not
/// counted as clipped is drawn inside its rectangle with every letter, at a
/// whole dot no larger than the paint's and never under the floor; one that
/// is counted shows nothing outside its rectangle.
#[test]
fn a_label_is_inside_its_rectangle_or_counted() {
    let mut rng = Rng::new(2026);
    let (mut fitted, mut cut_off) = (0, 0);
    for case in 0..600 {
        let words = rng.int(1, 9);
        let text = rng.text(words, 11);
        let dot = [1.0, 2.0, 2.5, 3.0, 4.0][rng.int(0, 4) as usize];
        let floor = [1.0, 1.0, 2.0, 0.0, 9.0][rng.int(0, 4) as usize];
        let r = Rect::new(
            rng.quarter(0.0, 300.0),
            rng.quarter(0.0, 300.0),
            rng.quarter(4.0, 420.0),
            rng.quarter(4.0, 160.0),
        );
        let align = if case % 2 == 0 {
            Align::Left
        } else {
            Align::Centre
        };
        let (p, clipped, ink) = label(dot, floor, r, &text, align);
        let d = p.smallest_text;
        let least = floor.clamp(1.0, dot.floor());
        assert!(
            d.fract() == 0.0 && d >= least && d <= dot,
            "{text:?} at {d}"
        );
        let want = dot_for(dot, floor, r, &text, true);
        assert_eq!(clipped == 0, want.is_some(), "{text:?} in {r:?} at {dot}");
        assert_eq!(d, want.unwrap_or(least), "{text:?} in {r:?} at {dot}");
        if clipped == 0 {
            fitted += 1;
            let ink = ink.unwrap();
            assert!(within(ink, r, 1.0), "{text:?} drawn {ink:?} outside {r:?}");
            assert_eq!(p.marks.len(), letters(&text), "{text:?} in {r:?}");
        } else {
            cut_off += 1;
            assert_eq!(clipped, 1);
            assert_eq!(d, least, "a clipped text is at the least dot");
            assert!(p.batches.iter().all(|b| within(b.clip, r, 0.0)));
        }
    }
    assert!(
        fitted > 40 && cut_off > 40,
        "{fitted} fitted, {cut_off} clipped"
    );
}

/// A centred label has as much room left of its text as right of it, and a
/// left one starts at the rectangle's left edge; both are centred in its
/// height.
#[test]
fn a_label_is_placed_by_its_alignment() {
    let r = Rect::new(100.0, 100.0, 300.0, 60.0);
    // Letters that between them fill the line's width and height.
    let (_, _, left) = label(2.0, 1.0, r, "HppH", Align::Left);
    let (_, _, mid) = label(2.0, 1.0, r, "HppH", Align::Centre);
    let (left, mid) = (left.unwrap(), mid.unwrap());
    assert!((left.x - r.x).abs() <= 1.0, "{left:?}");
    assert!(
        ((mid.x - r.x) - (r.right() - mid.right())).abs() <= 2.0,
        "{mid:?}"
    );
    for ink in [left, mid] {
        assert!(
            ((ink.y - r.y) - (r.bottom() - ink.bottom())).abs() <= 2.0,
            "{ink:?}"
        );
    }
}

/// With the floor at the paint's dot an app has one size of text: what
/// does not fit at it is cut and counted, never made smaller. A floor over
/// the paint's dot is the paint's dot.
#[test]
fn a_floor_keeps_text_from_being_made_smaller() {
    let r = room(TEXT.len(), 1, 2.0);
    for floor in [3.0, 2.5, 40.0] {
        let (p, clipped, _) = label(3.0, floor, r, TEXT, Align::Left);
        assert_eq!((clipped, p.smallest_text), (1, 3.0), "floor {floor}");
    }
    let (p, clipped, _) = label(3.0, 2.0, r, TEXT, Align::Left);
    assert_eq!((clipped, p.smallest_text), (0, 2.0));
    // What fits at the floor is untouched by it.
    let (p, clipped, _) = label(3.0, 3.0, room(TEXT.len(), 1, 3.0), TEXT, Align::Left);
    assert_eq!((clipped, p.smallest_text), (0, 3.0));
}

/// A word too long for the rectangle at any dot is broken rather than
/// clipped; `fits` says no to it, as it is for text worth showing only whole.
#[test]
fn a_long_word_is_broken_only_as_a_last_resort() {
    let word = "incomprehensibilities";
    let narrow = room(7, 3, 1.0);
    let p = paint(3.0);
    assert!(!fits(&p, narrow, word));
    let (drawn, clipped, ink) = label(3.0, 1.0, narrow, word, Align::Left);
    assert_eq!(clipped, 0);
    assert!(within(ink.unwrap(), narrow, 0.5));
    assert_eq!(drawn.marks.len(), letters(word));

    // Words that can go whole on lines are never broken to stay larger.
    // (Broken in two, each word would fit this at dot 3.)
    let r = Rect::new(40.0, 50.0, 58.0, 192.0);
    assert!(fits(&p, r, "tempo swing shift"));
    let (drawn, clipped, _) = label(3.0, 1.0, r, "tempo swing shift", Align::Left);
    assert_eq!((clipped, drawn.smallest_text), (0, 2.0));
}

/// `fits` is true exactly when the text fits the rectangle at some whole
/// dot with no word broken (worked out the long way here): more room never
/// stops it fitting, and one word fits just when it has a line at dot 1.
#[test]
fn fits_says_whether_a_text_fits_with_every_word_whole() {
    let mut rng = Rng::new(77);
    let (mut yes, mut no) = (0, 0);
    for _ in 0..400 {
        let words = rng.int(1, 6);
        let text = rng.text(words, 12);
        let p = paint([1.0, 2.0, 3.0][rng.int(0, 2) as usize]);
        let r = Rect::new(10.0, 10.0, rng.quarter(4.0, 200.0), rng.quarter(4.0, 60.0));
        let want = dot_for(p.dot, 1.0, r, &text, false).is_some();
        assert_eq!(fits(&p, r, &text), want, "{text:?} in {r:?}");
        if want {
            yes += 1;
            let more = Rect::new(
                r.x,
                r.y,
                r.w + rng.quarter(0.0, 50.0),
                r.h + rng.quarter(0.0, 50.0),
            );
            assert!(fits(&p, more, &text));
        } else {
            no += 1;
            let less = Rect::new(r.x, r.y, r.w * 0.8, r.h * 0.8);
            assert!(!fits(&p, less, &text));
        }
    }
    assert!(yes > 30 && no > 30, "{yes} fit, {no} did not");

    let p = paint(4.0);
    for n in 2..30 {
        let word = "w".repeat(n);
        assert!(fits(&p, room(n, 1, 1.0), &word));
        assert!(
            !fits(&p, room(n - 1, 5, 1.0), &word),
            "{n} letters in {} columns",
            n - 1
        );
    }
    assert!(
        !fits(&p, Rect::new(0.0, 0.0, 500.0, 4.0), "x"),
        "no line is 4 pixels high"
    );
}

/// `one_size` is the largest whole dot (the paint's at most) at which every
/// text of a group fits its rectangle, each worked out the long way here;
/// a label on a paint at that dot then draws at it.
#[test]
fn one_size_is_the_largest_dot_every_text_fits_at() {
    let mut rng = Rng::new(9);
    let mut under = 0;
    for _ in 0..150 {
        let dot = rng.int(1, 5) as f32;
        let p = paint(dot);
        let items: Vec<(Rect, String)> = (0..rng.int(1, 5))
            .map(|_| {
                let words = rng.int(1, 3);
                let text = rng.text(words, 8);
                // Room for the text on one line at some dot, or two.
                let d = rng.int(1, 6) as f32;
                (
                    room(text.len().max(2) / rng.int(1, 2) as usize + 6, 2, d),
                    text,
                )
            })
            .collect();
        let size = one_size(&p, items.iter().map(|(r, t)| (*r, t.as_str())));
        assert!(size.fract() == 0.0 && (1.0..=dot).contains(&size));
        let want = items
            .iter()
            .map(|(r, text)| dot_for(dot, 1.0, *r, text, true).unwrap_or(1.0))
            .fold(dot, f32::min);
        assert_eq!(size, want, "{items:?} at {dot}");
        for (r, text) in &items {
            let (drawn, clipped, _) = label(size, 1.0, *r, text, Align::Left);
            assert_eq!((clipped, drawn.smallest_text), (0, size), "{text:?}");
        }
        under += usize::from(size < dot);
    }
    assert!(under > 20, "only {under} groups were made smaller");
}

/// A group with a text that fits at no dot is sized 1 (the text is counted
/// where it is drawn), and an empty group keeps the paint's dot.
#[test]
fn one_size_of_what_cannot_fit_is_one() {
    let p = paint(4.0);
    let tiny = Rect::new(0.0, 0.0, 10.0, 5.0);
    let big = room(20, 1, 4.0);
    assert_eq!(
        one_size(&p, [(big, "fits"), (tiny, "does not fit at all")]),
        1.0
    );
    assert_eq!(one_size(&p, [(big, "fits")]), 4.0);
    assert_eq!(one_size(&p, Vec::<(Rect, &str)>::new()), 4.0);
}

/// The buttons of one row are all drawn at the size the longest label
/// fits: a short label beside a long one is as small as the long one, not
/// as large as it could be alone.
#[test]
fn buttons_of_a_row_share_the_size_of_the_longest_label() {
    let (a, b) = (
        Rect::new(20.0, 20.0, 120.0, 40.0),
        Rect::new(150.0, 20.0, 120.0, 40.0),
    );
    let (short, long) = ("ok", "a label that is long");
    let alone = |r: Rect, text: &str, dot: f32| {
        let mut ui: Ui<u8> = Ui::new(THEME);
        let mut p = paint(dot);
        ui.begin();
        ui.button(&mut p, r, text, false, 0);
        assert_eq!(ui.clipped(), 0);
        p
    };
    assert_eq!(alone(a, short, 4.0).smallest_text, 4.0);
    // The long label has 20 letters, its longest word 5, in a button 120
    // wide less its edges: under 5 letters a line at dot 4 (5 need 116
    // pixels), one line of 5 at dot 3 and of 8 at dot 2, and at dot 1 three
    // lines of 17 and more. Whole words: only at 1.
    let size = 1.0;
    assert_eq!(alone(b, long, 4.0).smallest_text, size);

    let mut ui: Ui<u8> = Ui::new(THEME);
    let mut p = paint(4.0);
    ui.begin();
    ui.buttons(&mut p, [(a, short, false, 1)]);
    let one = p.marks.len();
    assert_eq!(
        p.smallest_text, 4.0,
        "a row of one is as large as it can be"
    );
    ui.begin();
    let mut p = paint(4.0);
    ui.buttons(&mut p, [(a, short, false, 1), (b, long, true, 2)]);
    assert_eq!(p.smallest_text, size);
    assert_eq!(p.dot, 4.0, "the paint keeps its dot");
    assert_eq!(ui.clipped(), 0);
    let acts: Vec<u8> = ui.targets().map(|(_, a)| *a).collect();
    assert_eq!(acts, [1, 2]);
    // The short label in the row is as high as "ok" is at that dot: the k's
    // 7 dots, 7 pixels (28 alone at dot 4).
    let high = |p: &Paint| {
        let ys = p.marks.iter().take(one);
        let ys: Vec<f32> = ys
            .filter(|m| m.color == THEME.text.encoded())
            .flat_map(|m| m.corners().map(|[_, y]| y))
            .collect();
        ys.iter().copied().fold(f32::MIN, f32::max) - ys.iter().copied().fold(f32::MAX, f32::min)
    };
    assert_eq!(high(&p), 7.0);
    assert_eq!(high(&alone(a, short, 4.0)), 28.0);
    // And the short button in the row is the short button drawn at that size.
    let short_in_row: Vec<gpu::Shape> = places(&p, 0).into_iter().take(one).collect();
    assert_eq!(short_in_row, places(&alone(a, short, size), 0));
    assert_ne!(short_in_row, places(&alone(a, short, 4.0), 0));
}

/// The rows of a list are all drawn at the size its longest row fits.
#[test]
fn rows_of_a_list_share_the_size_of_the_longest_row() {
    let r = Rect::new(20.0, 20.0, 200.0, 90.0);
    let list = |items: &[&str]| {
        let mut ui: Ui<usize> = Ui::new(THEME);
        let mut p = paint(3.0);
        ui.begin();
        let n = ui.list(&mut p, r, 30.0, items, None, |i| i);
        assert_eq!((n, ui.clipped()), (items.len(), 0));
        assert_eq!(p.dot, 3.0);
        p
    };
    let short = list(&["one"]);
    assert_eq!(short.smallest_text, 3.0);
    // 22 letters in a row 200 wide less its edges, one line high: 10 a
    // line at dot 3, 15 at dot 2, 30 and more at dot 1.
    let long = list(&["a row with a long name"]);
    assert_eq!(long.smallest_text, 1.0);
    let both = list(&["one", "a row with a long name"]);
    assert_eq!(both.smallest_text, 1.0);
    let first: Vec<gpu::Shape> = places(&both, 0)
        .into_iter()
        .take(short.marks.len())
        .collect();
    assert_ne!(
        first,
        places(&short, 0),
        "the short row is drawn smaller in the list"
    );
}

/// `wrap` loses nothing and adds nothing: no line is longer than asked,
/// the words come out in order, a word is broken only when it is longer
/// than a line, and no line could have taken the next line's first word.
#[test]
fn wrap_breaks_at_spaces_and_keeps_every_word() {
    let mut rng = Rng::new(4);
    for _ in 0..500 {
        let words = rng.int(1, 12);
        let text = rng.text(words, 9);
        let cols = rng.int(1, 14) as usize;
        let lines = wrap(&text, cols);
        assert_eq!(lines, naive_lines(&text, cols), "{text:?} at {cols}");
        assert!(lines.iter().all(|l| l.chars().count() <= cols), "{lines:?}");
        assert!(
            lines.iter().all(|l| !l.is_empty() && l.trim() == l),
            "{lines:?}"
        );
        let letters = |s: &str| s.replace(' ', "");
        assert_eq!(letters(&lines.concat()), letters(&text));

        let words: Vec<&str> = text.split(' ').collect();
        if words.iter().all(|w| w.len() <= cols) {
            let back: Vec<&str> = lines.iter().flat_map(|l| l.split(' ')).collect();
            assert_eq!(back, words, "{cols} columns");
            for pair in lines.windows(2) {
                let next = pair[1].split(' ').next().unwrap();
                assert!(pair[0].len() + 1 + next.len() > cols, "{pair:?} at {cols}");
            }
        } else {
            // Every piece of a broken word but its last fills its line.
            for w in words.iter().filter(|w| w.len() > cols) {
                let whole = lines
                    .iter()
                    .filter(|l| w.contains(l.as_str()) && l.len() == cols);
                assert!(whole.count() >= w.len() / cols - usize::from(w.len() % cols == 0));
            }
        }
    }
}

/// `wrap` at its edges: a line break in the text is a line break, an empty
/// paragraph an empty line, spaces in a row count as one, a width of 0 is
/// a width of 1, and letters are counted as characters, not bytes.
#[test]
fn wrap_keeps_line_breaks_and_counts_characters() {
    assert_eq!(wrap("", 10), [""]);
    assert_eq!(wrap("one two", 10), ["one two"]);
    assert_eq!(wrap("one\ntwo", 10), ["one", "two"]);
    assert_eq!(wrap("one\n\ntwo\n", 10), ["one", "", "two", ""]);
    assert_eq!(wrap("  one   two  ", 10), ["one two"]);
    assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
    assert_eq!(wrap("ab cdefgh i", 3), ["ab", "cde", "fgh", "i"]);
    assert_eq!(wrap("abc", 0), ["a", "b", "c"]);
    assert_eq!(wrap("über größe", 5), ["über", "größe"]);
    assert_eq!(wrap("größer", 3), ["grö", "ßer"]);
}

/// `cut` gives a text whole when it fits the width and otherwise its first
/// letters and two dots, as many letters as leave the result fitting.
#[test]
fn cut_shortens_a_text_to_a_width_with_two_dots() {
    let mut rng = Rng::new(31);
    let (mut whole, mut shortened) = (0, 0);
    for _ in 0..500 {
        let p = paint(rng.int(1, 4) as f32);
        let words = rng.int(1, 4);
        let text = rng.text(words, 8);
        let w = rng.quarter(0.0, 320.0);
        let out = cut(&p, &text, w);
        // The last letter's spacing does not count.
        let width = |s: &str| p.text_width(s) - p.dot;
        if width(&text) <= w {
            whole += 1;
            assert_eq!(out, text);
            continue;
        }
        shortened += 1;
        let kept = out.strip_suffix("..").unwrap();
        assert!(
            text.starts_with(kept) && kept.len() < text.len(),
            "{out:?} of {text:?}"
        );
        assert!(!kept.ends_with(' '), "{out:?}");
        if width("..") <= w {
            assert!(width(&out) <= w, "{out:?} is wider than {w}");
        } else {
            assert_eq!(out, "..");
        }
        // One letter more would not fit.
        let more: String = text.chars().take(kept.chars().count() + 1).collect();
        if more.trim_end() == more && more != text {
            assert!(
                width(&format!("{more}..")) > w,
                "{out:?} of {text:?} in {w}"
            );
        }
    }
    assert!(
        whole > 50 && shortened > 50,
        "{whole} whole, {shortened} cut"
    );

    let p = paint(2.0);
    assert_eq!(cut(&p, "", 0.0), "");
    assert_eq!(cut(&p, "größer als das", 5.0 * 12.0), "grö..");
    assert_eq!(cut(&p, "one two", 6.0 * 12.0), "one..");
}

/// The floor holds for a row of buttons and for a list too: where the
/// longest label would bring the whole row to a smaller size, it stays at
/// the floor and what does not fit is cut and counted.
#[test]
fn a_floor_holds_for_a_row_of_buttons_and_for_a_list() {
    // "Breakcore" has 9 letters; a button 80 wide leaves 72 for them: 6 a
    // line at dot 2, on the one line 28 pixels have room for. At dot 1 it
    // would fit (12 a line).
    let (a, b) = (
        Rect::new(0.0, 80.0, 80.0, 30.0),
        Rect::new(90.0, 80.0, 80.0, 30.0),
    );
    for (floor, want) in [(2.0, (1, 2.0)), (1.0, (0, 1.0))] {
        let mut ui: Ui<u8> = Ui::new(THEME);
        ui.floor = floor;
        let mut p = paint(2.0);
        ui.begin();
        ui.buttons(&mut p, [(a, "Doom", true, 0), (b, "Breakcore", false, 1)]);
        assert_eq!((ui.clipped(), p.smallest_text), want, "floor {floor}");
    }
    // 22 letters in a row with room for 10 at dot 3 (30 at dot 1).
    let r = Rect::new(20.0, 20.0, 200.0, 90.0);
    for (floor, want) in [(3.0, (1, 3.0)), (1.0, (0, 1.0))] {
        let mut ui: Ui<usize> = Ui::new(THEME);
        ui.floor = floor;
        let mut p = paint(3.0);
        ui.begin();
        ui.list(
            &mut p,
            r,
            30.0,
            &["one", "a row with a long name"],
            None,
            |i| i,
        );
        assert_eq!((ui.clipped(), p.smallest_text), want, "floor {floor}");
    }
}
