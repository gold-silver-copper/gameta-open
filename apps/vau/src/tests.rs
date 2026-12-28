//! Laws of the page, the view and the radio.

mod flash;
mod followed;
mod living;

use crate::band::{Selection, Tune};
use crate::page::{LEAD, OPENING, Page, Steps};
use crate::read::{Class, Pos, Read};
use crate::view::{Act, Ask, FOLD, LEAST, Row, View, shown_rows};
use compose::vau::{GENRES, Piece, Step};
use radio::sound::{Deck, Stats, split};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use synth::song::{EngineFrame, SongFrame};
use tui::crossterm::event::KeyCode;
use tui::ratatui::Terminal;
use tui::ratatui::backend::TestBackend;
use tui::ratatui::layout::Rect;

/// Allocations are counted inside `assert_no_alloc` scopes (the audio
/// paths); everywhere else this is the system's allocator.
#[global_allocator]
static COUNTED: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn chars(text: &str) -> Vec<Vec<char>> {
    text.lines().map(|l| l.chars().collect()).collect()
}

fn at(line: u32, col: u32) -> Pos {
    Pos { line, col }
}

#[test]
fn an_expression_ends_where_its_brackets_close() {
    let text = "(a (b \"x)y\") ; (no\n   'c) (d 'e)\n(f\n  (g))";
    let read = Read::of(&chars(text));
    assert_eq!(read.end(at(0, 0)), Some(at(1, 5)));
    assert_eq!(read.end(at(0, 3)), Some(at(0, 11)));
    assert_eq!(
        read.end(at(0, 6)),
        Some(at(0, 10)),
        "a string, its bracket inside"
    );
    assert_eq!(read.end(at(1, 7)), Some(at(1, 12)));
    assert_eq!(read.end(at(1, 10)), Some(at(1, 11)), "a quoted word");
    assert_eq!(read.end(at(2, 0)), Some(at(3, 5)));
    assert_eq!(read.end(at(0, 1)), Some(at(0, 1)), "a word of one letter");
    assert_eq!(read.class(at(0, 15)), Some(Class::Remark));
    assert_eq!(read.end(at(0, 2)), None, "nothing opens at a space");
    assert_eq!(read.strings(), vec![(at(0, 6), at(0, 10))]);
}

fn piece(genre: &str) -> Piece {
    compose::vau::piece(genre, 1).unwrap()
}

fn page(genre: &'static str) -> Page {
    Page::of(Tune { genre, number: 1 }, &piece(genre))
}

/// A page of lines alone: no phrase of it rewrites itself, and its strings
/// and what steps write stand in the lines, whatever the books of today do.
const BY_HAND: &str = r#"(song by-hand
  (bpm 120) (key a minor) (seed 1)
  (players (drums kit (level 0)))
  (section 8 full 0.8
    (drums (loop (grid
      (kick "X---X---X---X---")
      (snare "----X-------X-x-")
      (hats "x-x-x-x-x-x-x-x-"))))))
"#;

/// Where `what` is written in [`BY_HAND`]: its line and column, from 1.
fn by_hand_at(what: &str) -> (u32, u32) {
    let mut lines = BY_HAND.lines().enumerate();
    let found = lines.find_map(|(l, line)| Some((l, line.find(what)?)));
    let (l, c) = found.unwrap_or_else(|| panic!("{what} is not on the page"));
    (l as u32 + 1, c as u32 + 1)
}

/// The song of [`BY_HAND`]: the section, its drums and their loop sound for
/// eight bars, the grid and its three strings a bar at a time. (Its length and
/// tempo are another song's: only the page is asked about.)
fn by_hand() -> Piece {
    let mut lit = Vec::new();
    let mut sounds = |what: &str, from: f64, to: f64, who: Option<&str>| {
        let (line, col) = by_hand_at(what);
        lit.push(compose::vau::Lit {
            line,
            col,
            from,
            to,
            who: who.map(str::to_owned),
            version: None,
        });
    };
    sounds("(section", 0.0, 8.0, None);
    for what in ["(drums (", "(loop"] {
        sounds(what, 0.0, 8.0, Some("drums"));
    }
    for bar in 0..8 {
        for what in ["(grid", "(kick", "(snare", "(hats"] {
            sounds(what, f64::from(bar), f64::from(bar + 1), Some("drums"));
        }
    }
    Piece {
        name: "by hand".into(),
        page: BY_HAND.into(),
        lit,
        steps: Vec::new(),
        versions: Vec::new(),
        beats: Vec::new(),
        chords: Vec::new(),
        ..piece(GENRES[0])
    }
}

/// Two steps faked into a page in place of the book's own, at known
/// places: one at an expression of several lines, one at an expression
/// inside it, the outer writing a grid of steps.
fn stepped(genre: &'static str) -> Page {
    with_steps(genre, piece(genre))
}

fn with_steps(genre: &'static str, mut p: Piece) -> Page {
    p.steps.clear();
    let plain = Page::of(Tune { genre, number: 1 }, &p);
    let lits = &plain.lits;
    let nests = |o: &&crate::page::Lit| lits.iter().any(|l| o.holds(l.start) && l.depth > o.depth);
    let outer = (lits.iter().filter(nests))
        .find(|l| l.end.line > l.start.line && l.depth >= 2)
        .or_else(|| lits.iter().filter(nests).find(|l| l.depth >= 1))
        .unwrap();
    let inner = (lits.iter())
        .find(|l| outer.holds(l.start) && l.depth > outer.depth)
        .unwrap();
    let (from, to) = (outer.from + 2.0, outer.from + 4.0);
    let wrote = [
        (outer, "(mangle 1\n  (grid (kick \"X--x\")))"),
        (inner, "(grid (snare \"--X-\"))"),
    ];
    for (l, wrote) in wrote {
        p.steps.push(Step {
            version: None,
            from,
            to,
            who: None,
            line: l.start.line + 1,
            col: l.start.col + 1,
            said: "(said)".into(),
            wrote: wrote.into(),
        });
    }
    Page::of(Tune { genre, number: 1 }, &p)
}

/// How many lights of a page are its own expressions'. (Whoever sounds out of a seam
/// is lit once more, in the scene it leads into: the same player for the very same
/// time, and nobody else is. A tape that a seam brings in early is lit in the phrases
/// it is made of too, and those are the page's own.)
fn of_its_own(page: &Page) -> usize {
    let word = |line: u32, col: u32, nth: usize| -> Option<String> {
        let line = page.lines.get(line as usize)?;
        let text: String = line.chars.iter().skip(col as usize).collect();
        let word = text.split_whitespace().nth(nth)?;
        Some(word.trim_matches(['(', ')']).to_owned())
    };
    let seam = |l: &crate::page::Lit| {
        let said = word(l.start.line, l.start.col, 0);
        (said.as_deref() == Some("seam")).then(|| word(l.start.line, l.start.col, 2))
    };
    let stands_in = |l: &crate::page::Lit| {
        let above = (0..=l.start.line).rev();
        let mut heads = above.filter(|k| word(*k, 0, 0).as_deref() == Some("phrase"));
        heads.next().and_then(|k| word(k, 0, 1))
    };
    let led = |l: &&crate::page::Lit| {
        let same = |o: &crate::page::Lit| (o.from, o.to, o.ink) == (l.from, l.to, l.ink);
        let into = |o: &crate::page::Lit| seam(o).is_some_and(|to| to == stands_in(l));
        l.ink.is_some() && seam(l).is_none() && page.lits.iter().any(|o| same(o) && into(o))
    };
    page.lits.len() - page.lits.iter().filter(led).count()
}

/// A light that is lost out of the phrases a tape is made of is missed, though it had
/// the same time as the seam that brought the tape in.
#[test]
fn a_light_lost_under_a_seam_is_missed() {
    let mut asked = 0;
    for number in 0..20 {
        let p = compose::vau::styled("trap", "phonk", number).unwrap();
        let mut page = Page::of(
            Tune {
                genre: "trap",
                number,
            },
            &p,
        );
        let on_page = p.lit.iter().filter(|l| l.version.is_none()).count();
        assert_eq!(of_its_own(&page), on_page, "phonk {number}");
        let starts = |l: &crate::page::Lit, with: &str| {
            let line: String = page.lines[l.start.line as usize].chars.iter().collect();
            line.starts_with(with)
        };
        let seams: Vec<_> = (page.lits.iter())
            .filter(|l| starts(l, "  (seam "))
            .map(|l| (l.from, l.to, l.ink))
            .collect();
        let lost = (page.lits.iter()).position(|l| {
            starts(l, "(phrase cuts ") && l.ink.is_some() && seams.contains(&(l.from, l.to, l.ink))
        });
        let Some(lost) = lost else { continue };
        page.lits.remove(lost);
        assert_eq!(
            of_its_own(&page),
            on_page - 1,
            "phonk {number}: it is not missed"
        );
        asked += 1;
    }
    assert!(asked >= 3, "only {asked} songs have such a light");
}

#[test]
fn every_genre_s_page_sounds_where_its_text_is() {
    for genre in GENRES {
        let p = piece(genre);
        let page = Page::of(Tune { genre, number: 1 }, &p);
        assert_eq!(page.lines.len(), p.page.lines().count());
        // (What a phrase became has its places in a text of its own.)
        let on_page = p.lit.iter().filter(|l| l.version.is_none()).count();
        assert_eq!(
            of_its_own(&page),
            on_page,
            "{genre}: every expression is found"
        );
        // (Each is heard while some expression around it sounds, or is
        // stepped into something else: nothing is told that is not heard.)
        // (But for a few in a hundred: a note a kick climbs by, or a stair a
        // bass is on, is taken from a phrase that is not sounding itself.)
        let mut alone = Vec::new();
        for l in &page.lits {
            let holds = |start: Pos, end: Pos| start <= l.start && l.end <= end && start != l.start;
            let lit = (page.lits.iter())
                .filter(|o| o.depth < l.depth && holds(o.start, o.end))
                .map(|o| (o.from, o.to));
            let stepped = (page.shifts.iter())
                .filter(|s| {
                    page.lits
                        .iter()
                        .any(|o| o.start == s.start && holds(o.start, o.end))
                })
                .map(|s| (s.from, s.to));
            let mut times = lit.chain(stepped).peekable();
            if times.peek().is_some() && !times.any(|(f, t)| f <= l.from && l.from < t) {
                alone.push(l);
            }
        }
        println!("{genre}: {} of {} alone", alone.len(), page.lits.len());
        assert!(
            alone.len() * 50 <= page.lits.len(),
            "{genre}: {} of {}: {:?}",
            alone.len(),
            page.lits.len(),
            alone.first()
        );
        for lit in &page.lits {
            assert!(lit.start <= lit.end, "{genre}: {lit:?}");
            assert!(page.char(lit.start).is_some_and(|c| !c.is_whitespace()));
            assert!(page.char(lit.end).is_some(), "{genre}: {lit:?}");
        }
        assert!(page.lits.windows(2).all(|w| w[0].from <= w[1].from));
        assert!(
            // (Nobody strikes anything in a fugue.)
            genre == "baroque" || !page.steps.is_empty(),
            "{genre}: strings of steps are found"
        );
        assert!(page.bars > 0.0 && page.bpm > 0.0);
        assert!(!page.players.is_empty());
    }
}

/// A line is written a sixteenth at a time and never unwritten, whole
/// before it first sounds (or by the opening's end), and not long before.
#[test]
fn lines_are_written_before_they_sound() {
    for genre in GENRES {
        let page = page(genre);
        for (k, line) in page.lines.iter().enumerate() {
            let mut was = 0;
            for i in 0..(page.bars * 16.0) as usize {
                let n = line.shown(i as f64 / 16.0);
                assert!(n >= was, "{genre} line {k}");
                was = n;
            }
            assert_eq!(was, line.chars.len(), "{genre} line {k} is written whole");
            if let Some(first) = line.first {
                let by = first.max(OPENING);
                assert_eq!(line.shown(by), line.chars.len(), "{genre} line {k} by {by}");
                assert!(line.written >= first - LEAD - 1e-9, "{genre} line {k}");
            }
        }
    }
}

#[test]
fn a_string_s_steps_go_round_skipping_bars_and_spaces() {
    let lines = chars("(\"ab|c d\n  ef\")");
    let read = Read::of(&lines);
    let [(open, close)] = read.strings()[..] else {
        panic!()
    };
    let s = Steps::of(&lines, &read, open, close);
    let cols = [0, 1, 2, 3, 4, 5, 6, -1].map(|k| s.at(k).map(|p| (p.line, p.col)).unwrap());
    let want = [
        (0, 2),
        (0, 3),
        (0, 5),
        (0, 7),
        (1, 2),
        (1, 3),
        (0, 2),
        (1, 3),
    ];
    assert_eq!(cols, want, "over two lines");
}

#[test]
fn a_long_row_is_cut_after_a_bar_and_goes_on_under_its_string() {
    let row: Vec<char> = "  (chop amen \"abcdefghijklmnop|abcdefghijklmnop|abcdefghijklmnop\")"
        .chars()
        .collect();
    let rows = crate::page::wrap(&row, 40);
    assert!(rows.len() > 1 && rows.iter().all(|r| r.len() <= 40));
    let text = |r: &Vec<char>| r.iter().collect::<String>();
    assert!(text(&rows[0]).ends_with('|'));
    let quote = row.iter().position(|c| *c == '"').unwrap();
    assert!(
        rows[1].iter().take(quote + 1).all(|c| *c == ' '),
        "{}",
        text(&rows[1])
    );
    let letters = |r: &[Vec<char>]| r.iter().flatten().filter(|c| !c.is_whitespace()).count();
    assert_eq!(
        letters(&rows),
        letters(std::slice::from_ref(&row)),
        "nothing lost"
    );
    assert_eq!(crate::page::wrap(&row, 200), vec![row]);
}

/// Whatever is written, its rows end, fit, and lose no letter: a long
/// string with nowhere to break it, one that opens at the edge.
#[test]
fn a_row_with_nowhere_to_break_is_still_broken() {
    for (before, letters) in [
        (8, 300),
        (0, 61),
        (57, 90),
        (58, 90),
        (59, 90),
        (60, 90),
        (75, 90),
    ] {
        let text = format!(
            "{}\"{}\" (loop deep))",
            "(".repeat(before),
            "=".repeat(letters)
        );
        let row: Vec<char> = text.chars().collect();
        let rows = crate::page::wrap(&row, 60);
        let said = |r: &[Vec<char>]| r.iter().flatten().filter(|c| !c.is_whitespace()).count();
        assert_eq!(
            said(&rows),
            said(std::slice::from_ref(&row)),
            "{before} {letters}"
        );
        assert!(
            rows.iter().all(|r| r.len() <= 60),
            "{before} {letters}: {rows:?}"
        );
    }
}

/// The letter of a string lit at a moment is the one the sixteenths since
/// the deepest expression sounding around it began reach.
#[test]
fn a_string_s_letters_light_one_sixteenth_at_a_time() {
    let tune = Tune {
        genre: GENRES[0],
        number: 1,
    };
    let page = Arc::new(Page::of(tune, &by_hand()));
    assert_eq!(page.steps.len(), 3, "the page's strings are its own");
    let mut view = View::new(Selection::Any, page.clone());
    let mut checked = 0;
    for steps in &page.steps {
        let holds = |l: &&crate::page::Lit| l.holds(steps.pos());
        let Some(deepest) = page.lits.iter().filter(holds).map(|l| l.depth).max() else {
            continue;
        };
        let Some(first) = (page.lits.iter().filter(holds)).find(|l| l.depth == deepest) else {
            continue;
        };
        let n = ((first.to - first.from) * 16.0).floor() as i64;
        for k in [0, 1, n / 2, n - 1]
            .into_iter()
            .filter(|k| (0..n).contains(k))
        {
            view.bar = first.from + (k as f64 + 0.5) / 16.0;
            view.listen(0.0);
            let around = (page.lits.iter().filter(holds))
                .filter(|l| l.depth == deepest && l.from <= view.bar && view.bar < l.to)
                .max_by_key(|l| l.depth);
            let Some(lit) = around else { continue };
            let want = steps
                .at(page.step_at(steps.cells.len(), view.bar - lit.from))
                .unwrap();
            // (It alone in its string: the letter before or after would be wrong.)
            let own = |p: &Pos| steps.cells.contains(p);
            let lit = view.lit_letters().iter().map(|(p, ..)| *p);
            let lit: Vec<Pos> = lit.filter(own).collect();
            assert_eq!(lit, [want], "at {}", view.bar);
            checked += 1;
        }
    }
    assert_eq!(checked, 12, "four moments of each string");
}

/// A step's rows are written in its lead, whole as it sounds, then fold
/// away; a step inside another is written under the same line, further in.
#[test]
fn steps_are_written_under_their_expression_and_fold_away() {
    let page = with_steps(GENRES[0], by_hand());
    assert_eq!(page.shifts.len(), 2);
    let [outer, inner] = [&page.shifts[0], &page.shifts[1]];
    assert!(inner.indent > outer.indent, "the inner step nests");
    for s in [outer, inner] {
        assert_eq!(shown_rows(s, s.written() - 0.01), 0);
        let (mut was, mut b) = (0, s.written());
        while b < s.from {
            let n = shown_rows(s, b);
            assert!(n >= was && n <= s.rows.len());
            (was, b) = (n, b + 1.0 / 16.0);
        }
        assert_eq!(shown_rows(s, s.from), s.rows.len(), "whole as it sounds");
        if s.rows.len() > 1 {
            assert!(shown_rows(s, s.to + FOLD * 0.5) < s.rows.len(), "folding");
        }
        assert_eq!(shown_rows(s, s.to + FOLD), 0, "folded away");
    }
    let mut view = View::new(Selection::Any, Arc::new(page));
    view.unfolded = true;
    view.bar = view.page.shifts[0].from + 0.5;
    view.listen(0.0);
    let rows = view.rows();
    for (k, s) in view.page.shifts.iter().enumerate() {
        let line = rows.iter().position(|r| *r == Row::Line(s.under)).unwrap();
        let after = rows
            .iter()
            .skip(line + 1)
            .take_while(|r| matches!(r, Row::Shift(..)));
        let own: Vec<_> = after
            .filter(|r| matches!(r, Row::Shift(j, _) if *j == k as u32))
            .collect();
        assert_eq!(
            own.len(),
            s.rows.len(),
            "step {k}: its rows right under its line"
        );
        let all = |r: &&Row| matches!(r, Row::Shift(j, _) if *j == k as u32);
        assert_eq!(rows.iter().filter(all).count(), own.len(), "and only there");
    }
    let shifted = view.page.lines.len() as u32;
    assert!(
        view.lit_letters().iter().any(|(p, ..)| p.line >= shifted),
        "its steps light"
    );
}

/// The books' own steps: each written under the line its expression ends
/// on, one at a place inside another further in, gone once folded.
#[test]
fn every_genre_s_steps_are_shown_under_their_place() {
    let mut any = 0;
    for genre in GENRES {
        for number in [1, 6] {
            let p = compose::vau::piece(genre, number).unwrap();
            let page = Page::of(Tune { genre, number }, &p);
            // (Those in what a phrase became have their places in that text.)
            let on_page = p.steps.iter().filter(|s| s.version.is_none()).count();
            assert_eq!(page.shifts.len(), on_page, "{genre} {number}");
            for (k, s) in page.shifts.iter().enumerate() {
                any += 1;
                assert!(
                    !s.rows.is_empty() && s.from < s.to,
                    "{genre} {number}: {s:?}"
                );
                assert!(page.lines.get(s.under as usize).is_some());
                assert!(s.under >= s.start.line);
                let inside = page.shifts[..k]
                    .iter()
                    .filter(|o| o.start == s.start && o.from <= s.from && s.from < o.to);
                assert!(
                    inside.clone().all(|o| o.indent < s.indent),
                    "{genre} {number}: nested further in"
                );
                assert_eq!(shown_rows(s, s.to + FOLD), 0);
            }
        }
    }
    assert!(any > 0, "the books write steps");
}

/// Unasked, a step is one short row; asked, its code is there, and gone
/// again when asked again.
#[test]
fn an_edit_is_a_short_row_and_its_code_is_a_key_away() {
    let mut seen = 0;
    for number in 1..=4 {
        let p = compose::vau::piece("breakcore", number).unwrap();
        let tune = Tune {
            genre: "breakcore",
            number,
        };
        let page = Arc::new(Page::of(tune, &p));
        for s in &page.captions {
            assert_eq!(s.rows.len(), 1);
            assert!(s.rows[0].len() <= crate::page::CAPTION, "{:?}", s.rows);
            assert!(s.from < s.to, "{s:?}");
            // (The font has these, and the mark of what is left out.)
            let has = |c: &char| c.is_ascii_graphic() || matches!(c, ' ' | '…');
            assert!(s.rows[0].iter().all(has), "{:?}", s.rows);
        }
        seen += page.captions.len();
        let mut view = View::new(Selection::Any, page.clone());
        let code = |view: &View| view.shifts().len() == page.shifts.len();
        assert!(!code(&view));
        view.key(KeyCode::Char('c'), false);
        assert!(code(&view));
        view.key(KeyCode::Char('c'), false);
        assert!(!code(&view));
    }
    assert!(seen > 40, "{seen}");
}

fn drawn(view: &mut View, [w, h]: [u16; 2]) {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    for _ in 0..2 {
        terminal.draw(|f| view.draw(f)).unwrap();
        view.listen(0.0);
    }
}

/// At every size from the least to 4K's, through the song: what is
/// clickable is on the screen and offers every station and Next, and the
/// page never scrolls past its end.
#[test]
fn the_page_is_laid_out_at_every_size_through_the_song() {
    for genre in GENRES {
        let page = Arc::new(stepped(genre));
        for size in [LEAST, [128, 39], [200, 60]] {
            for k in 0..8 {
                let mut view = View::new(Selection::Any, page.clone());
                view.bar = page.bars * f64::from(k) / 8.0;
                drawn(&mut view, size);
                let screen = Rect::new(0, 0, size[0], size[1]);
                for (r, _) in view.hits() {
                    assert_eq!(screen.intersection(*r), *r);
                }
                let picks: Vec<_> = (view.hits().iter())
                    .filter_map(|(_, a)| match a {
                        Act::Pick(s) => Some(*s),
                        _ => None,
                    })
                    .collect();
                assert_eq!(picks, Selection::all().collect::<Vec<_>>());
                assert!(view.hits().iter().any(|(_, a)| *a == Act::Next));
                let below = view.body.height - view.pinned_height();
                let room = (view.rows().len()).saturating_sub(usize::from(below) * 3 / 4);
                assert!(view.top() <= room, "{genre} {size:?}: past the end");
            }
        }
    }
}

#[test]
fn only_its_few_keys_ask_anything() {
    let mut view = View::new(Selection::Any, Arc::default());
    for c in "abcdefhijklmopqrstuvwxyz,./;'[]".chars() {
        view.key(KeyCode::Char(c), false);
    }
    assert!(view.asked.is_empty() && !view.closed);
    for c in ['n', 'n', ' ', 'g'] {
        view.key(KeyCode::Char(c), false);
    }
    let genre = Ask::Genre(Selection::Genre(GENRES[0]));
    assert_eq!(view.asked, [Ask::Next, Ask::Next, Ask::Toggle, genre]);
    view.key(KeyCode::Esc, false);
    assert!(view.closed);
}

#[test]
fn busy_and_error_text_stay_visible_while_playing() {
    let page = Arc::new(page(GENRES[0]));
    let mut view = View::new(Selection::Genre(GENRES[0]), page);
    view.bar = 4.0;
    view.busy = "writing trap 7".into();
    for [w, h] in [[120u16, 36], [80, 24]] {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| view.draw(f)).unwrap();
        let buf = terminal.backend().buffer();
        let text = tui::text(buf);
        assert!(
            text.contains("writing trap 7"),
            "{w}x{h}: busy hidden while playing:\n{}",
            text.lines().next().unwrap_or("")
        );
    }
    view.busy.clear();
    view.note = "trap 7: failed".into();
    let mut terminal = Terminal::new(TestBackend::new(120, 36)).unwrap();
    terminal.draw(|f| view.draw(f)).unwrap();
    let buf = terminal.backend().buffer();
    let first_line: String = (0..120u16)
        .map(|x| buf[(x, 0)].symbol().chars().next().unwrap_or(' '))
        .collect();
    let pos = first_line
        .find("trap 7: failed")
        .expect("error note visible while playing");
    assert_eq!(
        buf[(pos as u16, 0)].fg,
        crate::view::ink::cell(crate::view::ink::ALERT),
        "error note uses alert ink, not dim passed ink"
    );
}

#[test]
fn held_keys_do_not_repeat_next_pause_or_genre() {
    use tui::crossterm::event::{Event, KeyEvent, KeyEventKind, KeyModifiers};
    let mut view = View::new(Selection::Any, Arc::default());
    for code in [
        KeyCode::Char('n'),
        KeyCode::Char('N'),
        KeyCode::Char(' '),
        KeyCode::Char('g'),
        KeyCode::Char('G'),
        KeyCode::Char('1'),
        KeyCode::Esc,
    ] {
        let ev = Event::Key(KeyEvent::new_with_kind(
            code,
            KeyModifiers::NONE,
            KeyEventKind::Repeat,
        ));
        view.event(&ev);
    }
    assert!(view.asked.is_empty(), "repeats asked: {:?}", view.asked);
    assert!(!view.closed, "repeat Esc must not close");
    for code in [
        KeyCode::Char('-'),
        KeyCode::Char('='),
        KeyCode::Up,
        KeyCode::Down,
    ] {
        let ev = Event::Key(KeyEvent::new_with_kind(
            code,
            KeyModifiers::NONE,
            KeyEventKind::Repeat,
        ));
        view.event(&ev);
    }
    assert_eq!(view.asked.len(), 4, "volume repeats still work");
}

#[test]
fn stations_name_every_genre_and_a_song_is_its_number() {
    for s in Selection::all() {
        assert_eq!(Selection::named(s.name()), Some(s));
        assert_eq!(Selection::named(&s.name().replace(' ', "-")), Some(s));
    }
    for genre in GENRES {
        assert!((0..50).any(|n| Selection::Any.tune(n).genre == genre));
        let t = Selection::Genre(genre).tune(3);
        let mut tapes = compose::pattern::lower::Tapes::default();
        let (a, b) = (
            t.write(false, &mut tapes).unwrap(),
            t.write(false, &mut tapes).unwrap(),
        );
        let piece = |t: Tune| compose::vau::piece(t.genre, t.number).unwrap();
        assert!(
            piece(t).score == piece(t).score,
            "{genre}: the same song again"
        );
        assert_eq!(a.sheet.lits, b.sheet.lits);
        let text = |p: &Page| p.lines.iter().map(|l| l.chars.clone()).collect::<Vec<_>>();
        assert_eq!(text(&a.sheet), text(&b.sheet));
    }
}

#[test]
fn the_audio_paths_allocate_nothing_across_a_song_change() {
    let rate = compose::pattern::lower::RATE;
    let config = radio::sound::engine_config(rate);
    let (mut host, engine) = synth::mixer::Host::new(&config).unwrap();
    let stats = Stats::new(0.8);
    let deck = Deck::new(engine, stats.clone(), rate, |_| {});
    let begun = Arc::new(AtomicBool::new(true));
    let (mut feeder, mut tap) = split(deck, stats.clone(), rate, begun);
    let mut tapes = compose::pattern::lower::Tapes::default();
    let [a, b] = [GENRES[0], GENRES[1]]
        .map(|g| Selection::Genre(g).tune(1).write(true, &mut tapes).unwrap());
    host.seek_at(&a.song, EngineFrame(0), SongFrame(0)).unwrap();
    let bar = radio::Sheet::frames_per_bar(&a.sheet) as u64;
    host.seek_at(&b.song, EngineFrame(bar), SongFrame(0))
        .unwrap();
    stats.duck(bar);
    let mut out = vec![0.0f32; 2 * 512];
    let before = assert_no_alloc::violation_count();
    let mut heard = 0.0f64;
    while stats.frame() < 2 * bar {
        for n in [441usize, 512, 64, 7] {
            assert_no_alloc::assert_no_alloc(|| while feeder.feed() {});
            let buf = out.get_mut(..2 * n).unwrap();
            assert_no_alloc::assert_no_alloc(|| tap.fill(buf));
            heard += buf.iter().map(|x| f64::from(x.abs())).sum::<f64>();
            assert!(buf.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        }
        host.drain();
    }
    assert_eq!(
        assert_no_alloc::violation_count(),
        before,
        "an audio path allocated"
    );
    assert!(heard > 1.0, "it played");
    assert_eq!(stats.underruns.load(Ordering::Relaxed), 0);
}

/// Not a check: a picture of a page with steps faked into it, to look
/// at. `VAU_SHOT=steps.png cargo test -p vau --
/// --ignored a_picture_of_steps`; `VAU_BAR` bars after the first step
/// begins to sound (0.3 by default).
#[test]
#[ignore = "draws a picture to look at"]
fn a_picture_of_steps() {
    let Ok(path) = std::env::var("VAU_SHOT") else {
        return;
    };
    let after: f64 = std::env::var("VAU_BAR").map_or(0.3, |b| b.parse().unwrap());
    let page = Arc::new(stepped(GENRES[0]));
    let bar = page.shifts[0].from + after;
    let make = move || {
        let mut view = View::new(Selection::Genre(GENRES[0]), page.clone());
        view.bar = bar;
        view.unfolded = true;
        view.listen(0.0);
        Ok(crate::live::Window::new(crate::live::App::of(view)))
    };
    let pixels = window::Pixels::new([1280, 800], 1.0).unwrap();
    let config = window::Config {
        size: [1280.0, 800.0],
        ..window::Config::new(crate::NAME)
    };
    let mut run = window::Script::new(&config, make, pixels, true).unwrap();
    for line in ["frames 3".to_owned(), format!("shot {path}")] {
        run.command(&line, &|| false).unwrap();
    }
}

/// Not a check: the screen as text, to read. `VAU_TEXT="genre number bar
/// WxH" cargo test -p vau -- --ignored --nocapture the_screen_as_text`.
#[test]
#[ignore = "prints a screen to read"]
fn the_screen_as_text() {
    let Ok(asked) = std::env::var("VAU_TEXT") else {
        return;
    };
    let words: Vec<&str> = asked.split_whitespace().collect();
    let genre = Selection::named(words[0])
        .unwrap()
        .tune(words[1].parse().unwrap());
    let bar: f64 = words[2].parse().unwrap();
    let (w, h) = words[3].split_once('x').unwrap();
    let mut tapes = compose::pattern::lower::Tapes::default();
    let page = Arc::new(genre.write(false, &mut tapes).unwrap().sheet);
    let mut view = View::new(Selection::Any, page);
    view.bar = bar;
    let mut terminal =
        Terminal::new(TestBackend::new(w.parse().unwrap(), h.parse().unwrap())).unwrap();
    for _ in 0..2 {
        terminal.draw(|f| view.draw(f)).unwrap();
        view.listen(0.0);
    }
    println!("{}", tui::text(terminal.backend().buffer()));
}

#[test]
fn odd_meter_songs_land_and_count_real_bars() {
    use radio::Sheet;

    let find = |genres: &[&'static str], needle: &str| {
        for &genre in genres {
            for number in 1..=64u64 {
                let piece = compose::vau::piece(genre, number).unwrap();
                if piece.page.contains(needle) {
                    return (genre, number, piece);
                }
            }
        }
        panic!("no song found with {needle} in {genres:?}");
    };

    for (genres, needle, expected_meter) in [
        (&["black metal", "dungeon synth"][..], "(meter 3/4)", 0.75),
        (&["breakcore", "thall"][..], "(meter 7/8)", 0.875),
    ] {
        let (genre, number, piece) = find(genres, needle);
        let page = Arc::new(Page::of(Tune { genre, number }, &piece));
        let rate = f64::from(compose::pattern::lower::RATE);
        let whole_bar = 4.0 * 60.0 / page.bpm * rate;
        let real_bar = expected_meter * whole_bar;
        assert!(
            (page.meter - expected_meter).abs() < 1e-9,
            "{genre} {number}: meter {}",
            page.meter
        );
        assert!(
            (page.frames_per_bar() - real_bar).abs() < 1e-6,
            "{genre} {number}: frames_per_bar {} != {real_bar}",
            page.frames_per_bar()
        );
        let expected_total = piece.score.chart.end.to_f64() * whole_bar;
        let actual_total = page.bars() * page.frames_per_bar();
        assert!(
            (actual_total - expected_total).abs() < 1.0,
            "{genre} {number}: total frames {actual_total} != {expected_total}"
        );
        // Next lands on real barlines (not 4/4 whole-note boundaries).
        let soon = (0.5 * real_bar).round() as u64;
        let landed = radio::conductor::next_bar_after(0, soon, page.frames_per_bar());
        assert_eq!(
            landed,
            real_bar.round() as u64,
            "{genre} {number}: first bar"
        );
        assert!(
            (landed as f64 - whole_bar).abs() > 0.05 * rate,
            "{genre} {number}: landed on 4/4 bar instead of {needle}"
        );
        let second = radio::conductor::next_bar_after(
            0,
            (1.5 * real_bar).round() as u64,
            page.frames_per_bar(),
        );
        assert_eq!(
            second,
            (2.0 * real_bar).round() as u64,
            "{genre} {number}: second bar"
        );
        // Header counts real musical bars, not 4/4 whole-note bars.
        let real_total = (piece.score.chart.end.to_f64() / expected_meter).ceil() as u64;
        let whole_total = piece.score.chart.end.to_f64().ceil() as u64;
        assert!(real_total > whole_total, "{genre} {number}");
        let mut view = View::new(Selection::Genre(genre), page.clone());
        view.bar = 2.0;
        let mut terminal = Terminal::new(TestBackend::new(120, 36)).unwrap();
        terminal.draw(|f| view.draw(f)).unwrap();
        let screen = tui::text(terminal.backend().buffer());
        let want = format!("bar 3 of {real_total}");
        assert!(
            screen.contains(&want),
            "{genre} {number}: header missing {want:?}:\n{}",
            screen.lines().next().unwrap_or("")
        );
    }
}

#[test]
fn any_station_never_repeats_a_genre_and_fixed_stations_advance() {
    use radio::route::{Ask, Route, Station};
    let mut cur = Station::at(Selection::Any, 1);
    for _ in 0..80 {
        let next = cur.next(None, None);
        assert_ne!(
            cur.tune.genre, next.tune.genre,
            "Any repeated genre {} -> {}",
            cur.tune.number, next.tune.number
        );
        cur = next;
    }
    // Also through Route with committed/uncommitted double-Next.
    for accepted in [false, true] {
        let initial = Station::at(Selection::Any, 1);
        let mut route = Route::new(initial);
        route.commit(route.wanted().unwrap());
        route.hear();
        route.ask(Ask::Next);
        let first = route.wanted().unwrap();
        assert_ne!(first.station.tune.genre, initial.tune.genre);
        if accepted {
            route.commit(first);
        }
        route.ask(Ask::Next);
        let second = route.wanted().unwrap();
        assert_ne!(second.station.tune.genre, first.station.tune.genre);
        assert_ne!(second.station.tune.genre, initial.tune.genre);
    }
    for &genre in GENRES.iter() {
        let here = Station::at(Selection::Genre(genre), 1);
        let next = here.next(None, None);
        assert_eq!(next.tune.genre, genre);
        assert!(next.tune.number > here.tune.number);
    }
}

#[test]
fn strip_shows_clock_chord_form_and_real_audio_player_levels() {
    crate::meter::reset();
    let tune = Selection::Genre(GENRES[0]).tune(1);
    let w = tune
        .write(true, &mut compose::pattern::lower::Tapes::default())
        .unwrap();
    let page = Arc::new(w.sheet);
    assert!(page.seconds() > 10.0, "song has real duration");
    assert!(!page.sections.is_empty(), "song has sections");
    assert!(
        !page.chords.is_empty(),
        "song publishes symbolic chords from ground"
    );
    // Render real audio into the per-player peak meters.
    let rate = compose::pattern::lower::RATE;
    let (mut host, engine) = synth::mixer::Host::new(&radio::sound::engine_config(rate)).unwrap();
    let stats = Stats::new(1.0);
    let mut deck = Deck::new(engine, stats, rate, |_| {});
    let fpb = radio::Sheet::frames_per_bar(page.as_ref());
    // (Just as somebody strikes, some bars in.)
    let struck = page.beats.iter().find(|b| b.at >= 4.0);
    let at_bar = struck.map_or(4.0, |b| b.at).min(page.bars * 0.5);
    let land = 4 * synth::song::Q as u64;
    host.seek_at(&w.song, EngineFrame(land), SongFrame(0))
        .unwrap();
    let target = (at_bar * fpb).round() as usize;
    let window = ((0.08 * f64::from(rate)).round() as usize).max(synth::song::Q);
    let mut block = [0.0f32; 2 * synth::song::Q];
    for _ in 0..(land as usize + target).div_ceil(synth::song::Q) {
        deck.fill(&mut block);
        host.drain();
    }
    crate::meter::reset();
    for _ in 0..window.div_ceil(synth::song::Q) {
        deck.fill(&mut block);
        host.drain();
    }
    let levels: Vec<f32> = (0..page.players.len().min(crate::meter::SLOTS))
        .map(crate::meter::take_peak)
        .collect();
    assert!(
        levels.iter().any(|&l| l > 0.01),
        "real audio drives at least one player level tick: {levels:?}"
    );
    let mut view = View::new(Selection::Genre(GENRES[0]), page.clone());
    view.bar = at_bar;
    view.player_levels = levels;
    let mut terminal = Terminal::new(TestBackend::new(120, 36)).unwrap();
    terminal.draw(|f| view.draw(f)).unwrap();
    let strip_line: String = (0..120u16)
        .map(|x| {
            terminal.backend().buffer()[(x, 1)]
                .symbol()
                .chars()
                .next()
                .unwrap_or(' ')
        })
        .collect();
    assert!(
        strip_line.contains('/') && strip_line.contains(':'),
        "strip missing clock: {strip_line:?}"
    );
    if let Some(chord) = page.chord(at_bar) {
        assert!(
            !chord.contains('?') && strip_line.contains(chord),
            "strip missing sounding chord {chord:?}: {strip_line:?}"
        );
    }
    assert!(view.form_rect.width >= 10, "form strip laid out");
    assert!(view.meters_rect.width >= 2, "player ticks laid out");
    let px = |r: Rect| {
        gpu::Rect::new(
            f32::from(r.x) * 10.0,
            f32::from(r.y) * 20.0,
            f32::from(r.width) * 10.0,
            f32::from(r.height) * 20.0,
        )
    };
    let mut paint = gpu::Paint::new(px(Rect::new(0, 0, 120, 36)), 1.0);
    view.over(&px, &mut paint);
    let has_in = |pr: gpu::Rect| {
        paint.marks.iter().any(|m| {
            m.corners().any(|[x, y]| {
                x >= pr.x - 1.0
                    && x <= pr.x + pr.w + 1.0
                    && y >= pr.y - 1.0
                    && y <= pr.y + pr.h + 1.0
            })
        })
    };
    assert!(has_in(px(view.form_rect)), "form timeline painted");
    assert!(has_in(px(view.meters_rect)), "player level ticks painted");
}

#[test]
fn narrow_window_with_seven_plus_genres_keeps_all_controls_clickable() {
    let page = Arc::new(page(GENRES[0]));
    let mut stations: Vec<Selection> = Selection::all().collect();
    stations.push(Selection::Genre("baroque"));
    stations.push(Selection::Genre("ambient"));
    assert!(stations.len() >= 9, "any + 8 genres");
    let mut view = View::new(Selection::Any, page);
    view.playing = true;
    view.bar = 2.0;
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
    terminal
        .draw(|f| view.draw_with_stations(f, &stations))
        .unwrap();
    let screen = Rect::new(0, 0, 80, 24);
    for (r, act) in view.hits() {
        assert!(r.width > 0 && r.height > 0, "empty hit rect for {act:?}");
        assert_eq!(
            screen.intersection(*r),
            *r,
            "hit rect {r:?} for {act:?} clipped outside 80x24"
        );
    }
    let picks: Vec<_> = view
        .hits()
        .iter()
        .filter_map(|(_, a)| match a {
            Act::Pick(s) => Some(*s),
            _ => None,
        })
        .collect();
    assert_eq!(picks, stations, "every genre stays clickable at 80x24");
    assert!(
        view.hits().iter().any(|(_, a)| *a == Act::Next),
        "Next stays clickable at 80x24"
    );
    assert!(
        view.hits().iter().any(|(_, a)| *a == Act::Toggle),
        "pause stays clickable while playing at 80x24"
    );
    for (i, (a, _)) in view.hits().iter().enumerate() {
        for (b, _) in view.hits().iter().skip(i + 1) {
            assert!(
                a.intersection(*b).is_empty(),
                "overlapping hit rects {a:?} and {b:?}"
            );
        }
    }
}

/// The foot as the app draws it, from a phone's width to a wide window (a
/// window 640 dots wide holds 100 columns or fewer): every station, pause and
/// Next are there to press, none on another, and what a station's place reads
/// is its whole name.
#[test]
fn every_station_can_be_pressed_in_any_window() {
    let page = Arc::new(page("living"));
    for size in [[48, 16], [60, 20], [80, 24], [91, 29], LEAST, [106, 36]] {
        let mut view = View::new(Selection::Any, page.clone());
        view.playing = true;
        let mut terminal = Terminal::new(TestBackend::new(size[0], size[1])).unwrap();
        terminal.draw(|f| view.draw(f)).unwrap();
        let buf = terminal.backend().buffer();
        let read =
            |r: &Rect| -> String { (r.x..r.right()).map(|x| buf[(x, r.y)].symbol()).collect() };
        let screen = Rect::new(0, 0, size[0], size[1]);
        let mut picks = Vec::new();
        for (i, (r, act)) in view.hits().iter().enumerate() {
            assert_eq!(screen.intersection(*r), *r, "{size:?} {act:?}");
            let on = |(o, _): &(Rect, Act)| !r.intersection(*o).is_empty();
            assert!(!view.hits()[i + 1..].iter().any(on), "{size:?} {act:?}");
            if let Act::Pick(s) = act {
                assert_eq!(read(r), s.name(), "{size:?}");
                picks.push(*s);
            }
        }
        assert_eq!(picks, Selection::all().collect::<Vec<_>>(), "{size:?}");
        for act in [Act::Next, Act::Toggle] {
            assert!(view.hits().iter().any(|(_, a)| *a == act), "{size:?}");
        }
    }
}

/// G goes round every station and comes back to any; the contact suite
/// draws a song of each.
#[test]
fn g_goes_round_every_station_and_each_has_its_picture() {
    let mut view = View::new(Selection::Any, Arc::default());
    let mut round = Vec::new();
    for _ in Selection::all() {
        view.key(KeyCode::Char('g'), false);
        let Some(Ask::Genre(to)) = view.asked.pop() else {
            panic!("G asks for a station")
        };
        round.push(to);
    }
    let mut all: Vec<_> = Selection::all().skip(1).collect();
    all.push(Selection::Any);
    assert_eq!(round, all);
    assert!(crate::contact().map(|(genre, _)| genre).eq(GENRES));
}

#[test]
fn cli_parses_export_seconds_and_null_rate() {
    let args = |line: &str| -> Vec<String> { line.split_whitespace().map(str::to_owned).collect() };
    let exp = crate::parse(&args("--genre trap --export out.wav --seconds 6")).unwrap();
    assert_eq!(exp.job, crate::Job::Export("out.wav".into()));
    assert_eq!(exp.seconds, Some(6.0));

    let null = crate::parse(&args("--device null --null-rate 48000 --headless 1 --soak")).unwrap();
    assert_eq!(null.device, radio::sound::Device::Null(Some(48_000)));
    assert_eq!(null.job, crate::Job::Headless(1.0));
    assert!(null.soak);

    assert!(crate::parse(&args("--seconds 5 --headless 1")).is_err());
    assert!(crate::parse(&args("--null-rate 48000 --headless 1")).is_err());
    assert!(crate::parse(&args("--device null --null-rate 0 --headless 1")).is_err());
    assert!(crate::parse(&args("--export a.wav --headless 1")).is_err());
}

#[test]
fn pictured_renders_real_audio_into_levels() {
    let tune = Selection::Genre(GENRES[0]).tune(1);
    let app = crate::live::pictured(tune, 8.0).unwrap();
    assert!(
        app.view.level > 0.01,
        "screenshot master level must reflect real audio, got {}",
        app.view.level
    );
    assert!(
        app.view.player_levels.iter().any(|&l| l > 0.01),
        "screenshot player ticks must reflect real audio, got {:?}",
        app.view.player_levels
    );
}

#[test]
fn export_writes_non_silent_wav_and_refuses_overwrite() {
    let unique = format!(
        "vau-export-test-{}-{}.wav",
        std::process::id(),
        std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_nanos()
    );
    let path = std::env::temp_dir().join(unique);
    let tune = Selection::Genre(GENRES[0]).tune(1);
    crate::export(tune, &path, Some(1.0)).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.len() > 44, "wav must contain audio frames");
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert!(
        bytes[44..].iter().any(|&b| b != 0),
        "exported wav must not be all silence"
    );
    assert!(
        crate::export(tune, &path, Some(1.0)).is_err(),
        "export must refuse to overwrite an existing file"
    );
    let _ = std::fs::remove_file(&path);
}

/// The first of `heard` that is not where the chord `written` is played: at its
/// own bar, or, in the last two of a song of `bars` that slows down (it sounds
/// a bar longer than it is written), as much later as `Music::slowed` makes
/// everything there.
fn misplaced(
    heard: &[(f64, String)],
    written: &[(f64, String)],
    (bars, sounds): (f64, f64),
) -> Option<String> {
    if heard.len() != written.len() {
        return Some(format!("{} chords for {}", heard.len(), written.len()));
    }
    let slows = sounds > bars + 0.5;
    let mut both = heard.iter().zip(written);
    let wrong = both.find(|(h, w)| {
        let into = if slows {
            (w.0 - (bars - 2.0)).max(0.0)
        } else {
            0.0
        };
        // (`slowed` counts in 960ths of a bar.)
        h.1 != w.1 || (h.0 - w.0 - into * into / 4.0).abs() > 1e-3
    });
    wrong.map(|(h, w)| format!("{h:?} for {w:?} of {bars} bars that sound {sounds}"))
}

/// The chords handed over with a song are those its page is read to stand on
/// (`facts`, which plays it again as it is written), each where it is heard,
/// as all else on the page is. One moved by a sixteenth is noticed, in the
/// middle of the song and where it slows down.
#[test]
fn a_song_s_chords_are_those_its_page_stands_on() {
    let mut slowing = 0;
    for genre in GENRES {
        for number in 58_000..58_012 {
            let piece = compose::vau::piece(genre, number).unwrap();
            let facts =
                compose::vau::facts::facts("page", &piece.page, compose::vau::shelf).unwrap();
            let read: Vec<_> = facts
                .sections
                .iter()
                .flat_map(|s| s.chords.clone())
                .collect();
            let [heard, written] = [&piece.chords, &read].map(|c| crate::page::song_chords(c, 1.0));
            assert!(!heard.is_empty(), "{genre} {number} stands on nothing");
            // (A page counts its bars whole; in 3/4 three quarters of each sound.)
            let bars = facts.sections.last().map_or(0.0, |s| s.to as f64);
            let bars = bars * crate::page::song_meter(&piece.page);
            let sections = &piece.score.chart.sections;
            let sounds = sections.last().map_or(0.0, |s| s.span.to().to_f64());
            let wrong = misplaced(&heard, &written, (bars, sounds));
            assert_eq!(wrong, None, "{genre} {number}");
            // (Two planted faults: a chord in the middle, and the last one.)
            for k in [heard.len() / 2, heard.len() - 1] {
                let mut moved = heard.clone();
                moved[k].0 += 0.0625;
                let wrong = misplaced(&moved, &written, (bars, sounds));
                assert!(
                    wrong.is_some(),
                    "{genre} {number}: chord {k} moved unnoticed"
                );
            }
            slowing += usize::from(written.iter().any(|w| sounds > bars && w.0 > bars - 2.0));
        }
    }
    assert!(slowing > 0, "no song slows down under a chord");
}

#[test]
fn style_lookup_matches_compose_and_caches_next_lookahead() {
    use radio::route::Station;
    for &genre in GENRES.iter() {
        for n in 1..=4u64 {
            assert_eq!(
                crate::band::style(genre, n),
                compose::vau::style(genre, n),
                "{genre} {n}"
            );
        }
    }
    // Measure one cold Next and one warm Next across every genre and Any.
    let mut report = Vec::new();
    for &genre in GENRES.iter() {
        let t0 = std::time::Instant::now();
        let s1 = Station::at(Selection::Genre(genre), 200);
        let s2 = s1.next(None, None);
        let cold_us = t0.elapsed().as_micros();
        let t1 = std::time::Instant::now();
        let s2_again = s1.next(None, None);
        let warm_us = t1.elapsed().as_micros();
        assert_eq!(s2, s2_again);
        assert_eq!(s2.tune.genre, genre);
        assert!(s2.tune.number > s1.tune.number);
        report.push(format!("{genre}:cold={cold_us}us/warm={warm_us}us"));
    }
    let t0 = std::time::Instant::now();
    let any1 = Station::at(Selection::Any, 200);
    let any2 = any1.next(None, None);
    let any_us = t0.elapsed().as_micros();
    assert_ne!(any1.tune.genre, any2.tune.genre);
    eprintln!("DIAG Next cost: any={any_us}us [{}]", report.join(", "));
}

#[test]
fn silent_players_read_zero_while_active_players_move_across_every_genre() {
    use compose::pattern::score::{Part, Voiced};
    use synth::instruments::node::Bars;

    struct Measured {
        piece: compose::vau::Piece,
        page: Arc<Page>,
        parts: Vec<String>,
        slots: Vec<Option<u16>>,
        peaks: Vec<f32>,
    }

    /// Last sounding note/stroke end (in real bars) strictly before `before_bar`
    /// across every score part mapped to `slot`.
    fn last_end_bar(
        page: &Page,
        piece: &compose::vau::Piece,
        slots: &[Option<u16>],
        slot: usize,
        before_bar: f64,
        meter: f64,
    ) -> Option<f64> {
        let mut latest: Option<f64> = None;
        let mut bump = |end_bar: f64| {
            latest = Some(latest.map_or(end_bar, |prev| prev.max(end_bar)));
        };
        // (What is struck, whoever strikes it: a tape that runs on uncut has
        // no play that says so.)
        for b in page.beats.iter().filter(|b| usize::from(b.ink) == slot) {
            if b.at < before_bar {
                bump(b.at + f64::from(b.len));
            }
        }
        for (pi, (_, part)) in piece.score.parts().iter().enumerate() {
            if slots.get(pi).copied().flatten() != Some(slot as u16) {
                continue;
            }
            match part {
                Part::Voiced { voice, .. } => {
                    for (at_q, len_q, _) in voice.placed() {
                        let at = at_q.to_f64() / meter;
                        if at < before_bar {
                            bump((at_q.to_f64() + len_q.to_f64()) / meter);
                        }
                    }
                }
                Part::Tape { tape, .. } => {
                    for c in &tape.phrases {
                        for play in &c.plays {
                            let at =
                                (c.at.to_f64() + c.step.to_f64() * f64::from(play.step)) / meter;
                            let end = (c.at.to_f64()
                                + c.step.to_f64() * f64::from(play.step + play.steps))
                                / meter;
                            if at < before_bar {
                                bump(end);
                            }
                        }
                    }
                }
            }
        }
        latest
    }

    let rate = compose::pattern::lower::RATE;
    let measure_bars = |tune: Tune, bars: &[f64]| -> (Measured, Vec<Vec<f32>>) {
        let piece = compose::vau::piece(tune.genre, tune.number).unwrap();
        let page = Arc::new(Page::of(tune, &piece));
        let parts: Vec<String> = piece
            .score
            .parts()
            .iter()
            .map(|(n, _)| (*n).to_owned())
            .collect();
        let slots = crate::meter::slots_for(&piece.score, &page.players);
        let tap = |s: &mut synth::song::SongBuilder, sound: synth::song::Pair, k: usize| {
            crate::meter::tap(&slots, s, sound, k)
        };
        let song = compose::pattern::lower::lower_with(
            &piece.score,
            Some(&tap as compose::pattern::lower::PartTap<'_>),
            &mut compose::pattern::lower::Tapes::default(),
        )
        .unwrap();
        let fpb = radio::Sheet::frames_per_bar(page.as_ref()).max(1.0);
        let window_frames = ((0.08 * f64::from(rate)).round() as usize).max(synth::song::Q);
        let (mut host, engine) =
            synth::mixer::Host::new(&radio::sound::engine_config(rate)).unwrap();
        let stats = Stats::new(1.0);
        let mut deck = Deck::new(engine, stats, rate, |_| {});
        let land = 4 * synth::song::Q as u64;
        // Always seek to SongFrame(0) just like live playback and pictured(),
        // so stateful instruments (e.g. CellistNode) stay in sync.
        host.seek_at(&song, EngineFrame(land), SongFrame(0))
            .unwrap();
        let mut block = [0.0f32; 2 * synth::song::Q];
        let mut cur_frames = 0usize;
        let mut advance_to = |dest: usize| -> usize {
            let need = dest.saturating_sub(cur_frames);
            let steps = need.div_ceil(synth::song::Q);
            for _ in 0..steps {
                deck.fill(&mut block);
                host.drain();
            }
            cur_frames += steps * synth::song::Q;
            cur_frames
        };
        let n = page.players.len().min(crate::meter::SLOTS);
        let mut samples = Vec::with_capacity(bars.len());
        for &at_bar in bars {
            let target = land as usize + (at_bar * fpb).round() as usize;
            let now = advance_to(target);
            crate::meter::reset();
            advance_to(now + window_frames);
            samples.push((0..n).map(crate::meter::take_peak).collect::<Vec<f32>>());
        }
        let peaks = samples.first().cloned().unwrap_or_default();
        (
            Measured {
                piece,
                page,
                parts,
                slots,
                peaks,
            },
            samples,
        )
    };

    /// True if any `Part::Voiced` mapped to `slot` plays near the opening
    /// (bars `0..1`), where a broken non-zero seek on a pre-planned player
    /// (e.g. `CellistNode`) would replay it over a later silent bar.
    fn has_voiced_opening(
        piece: &compose::vau::Piece,
        slots: &[Option<u16>],
        slot: usize,
        meter: f64,
    ) -> bool {
        piece
            .score
            .parts()
            .iter()
            .enumerate()
            .any(|(pi, (_, part))| {
                if slots.get(pi).copied().flatten() != Some(slot as u16) {
                    return false;
                }
                let Part::Voiced { voice, .. } = part else {
                    return false;
                };
                voice
                    .placed()
                    .iter()
                    .any(|(at_q, _, _)| at_q.to_f64() / meter < 1.0)
            })
    }

    /// Whether anything of player `ink` is lit between two bars: on the page
    /// itself, in a phrase rewritten, or in what steps wrote.
    fn lit_between(page: &Page, ink: Option<u8>, from: f64, to: f64) -> bool {
        let rewritten = page.phrases.iter().flat_map(|p| &p.versions);
        let lits = page.lits.iter().chain(rewritten.flat_map(|v| &v.lits));
        let shifts = page.shifts.iter().map(|s| (s.ink, s.from, s.to));
        lits.map(|l| (l.ink, l.from, l.to))
            .chain(shifts)
            .any(|(who, a, b)| who == ink && b > from && a < to)
    }

    // Real numbered songs of EVERY genre:
    // - Active players move (> 0.005).
    // - Silent players whose last score stroke/note ended >= 4.5s ago (past Kit::TAIL = 4s
    //   and synth release tails) read 0 (< 0.005), preferring players that played earlier so
    //   stale voices / seek faults are caught.
    // - Any player with no line at `bar` still inside a real stroke's tail (< 4.5s) must
    //   decay cleanly over the next bar rather than playing new notes.
    #[derive(Clone)]
    struct BarCase {
        tune: Tune,
        bar: f64,
        past_tail: Vec<usize>,
        active: Vec<usize>,
    }

    const TAIL_SECS: f64 = 4.5;
    // A bell or a gong that no damper stops rings on after its stroke: it is
    // past its tail this long after (and must die away all the while).
    const RINGS_SECS: f64 = 30.0;
    let tail_of = |piece: &compose::vau::Piece, slots: &[Option<u16>], slot: usize| {
        let mut parts = piece.score.parts().iter().enumerate();
        let rings = parts.any(|(pi, (_, part))| {
            let Part::Voiced { voice, .. } = part else {
                return false;
            };
            slots.get(pi).copied().flatten() == Some(slot as u16)
                && (voice.any().downcast_ref::<Voiced<Bars>>())
                    .is_some_and(|v| !v.recipe.preset.body.stops())
        });
        if rings { RINGS_SECS } else { TAIL_SECS }
    };
    let mut checked_genres = 0usize;
    let mut played_earlier_checks = 0usize;
    let mut pictured_voiced: Option<BarCase> = None;
    let mut pictured_fallback: Option<BarCase> = None;

    for &genre in GENRES.iter() {
        let mut best_played: Option<BarCase> = None;
        let mut best_any: Option<BarCase> = None;
        'search: for number in 1..=16u64 {
            let tune = Selection::Genre(genre).tune(number);
            let piece = compose::vau::piece(genre, number).unwrap();
            let page = Page::of(tune, &piece);
            let slots = crate::meter::slots_for(&piece.score, &page.players);
            let bar_secs = radio::Sheet::frames_per_bar(&page) / f64::from(rate);
            for bar_i in 3..(page.bars.floor() as usize).saturating_sub(2) {
                let b = bar_i as f64;
                let mut past_tail = Vec::new();
                let mut active = Vec::new();
                let mut had_played_earlier = false;
                let mut had_voiced_opening = false;
                for (k, _) in page.players.iter().enumerate().take(crate::meter::SLOTS) {
                    let ink = Some(k as u8);
                    let lit_now = page
                        .lits
                        .iter()
                        .any(|l| l.ink == ink && l.from <= b + 0.05 && b + 0.15 <= l.to);
                    let lit_around = lit_between(&page, ink, b - 0.1, b + 1.2);
                    if lit_now {
                        active.push(k);
                    } else if !lit_around {
                        let last = last_end_bar(&page, &piece, &slots, k, b + 1.2, page.meter);
                        if last.is_none_or(|end| (b - end) * bar_secs >= tail_of(&piece, &slots, k))
                        {
                            if last.is_some() {
                                had_played_earlier = true;
                                if has_voiced_opening(&piece, &slots, k, page.meter) {
                                    had_voiced_opening = true;
                                }
                            }
                            past_tail.push(k);
                        }
                    }
                }
                if !past_tail.is_empty() && !active.is_empty() {
                    let case = BarCase {
                        tune,
                        bar: b,
                        past_tail,
                        active,
                    };
                    if had_voiced_opening && pictured_voiced.is_none() {
                        pictured_voiced = Some(case.clone());
                    }
                    if had_played_earlier {
                        if pictured_fallback.is_none() {
                            pictured_fallback = Some(case.clone());
                        }
                        best_played = Some(case);
                        break 'search;
                    }
                    if best_any.is_none() {
                        best_any = Some(case);
                    }
                }
            }
        }
        let had_earlier = best_played.is_some();
        let Some(BarCase {
            tune,
            bar,
            past_tail,
            active,
        }) = best_played.or(best_any)
        else {
            panic!(
                "{genre}: could not find a bar with a past-tail silent player and an active player"
            );
        };
        if had_earlier {
            played_earlier_checks += 1;
        }
        let (m, samples) = measure_bars(tune, &[bar, bar + 1.0]);
        let bar_secs = radio::Sheet::frames_per_bar(m.page.as_ref()) / f64::from(rate);
        let active_max = active
            .iter()
            .filter_map(|&k| m.peaks.get(k).copied())
            .fold(0.0f32, f32::max);
        assert!(
            active_max > 0.005,
            "{genre} {} @ bar {bar}: active players {:?} were silent: peaks={:?} players={:?} parts={:?} slots={:?}",
            tune.number,
            active,
            m.peaks,
            m.page.players,
            m.parts,
            m.slots
        );
        for &k in &past_tail {
            let p = m.peaks.get(k).copied().unwrap_or(0.0);
            assert!(
                p < 0.005,
                "{genre} {} @ bar {bar}: player {} ({:?}) had no line or stroke for >= {TAIL_SECS}s yet meter read {p:.5}! peaks={:?} players={:?} parts={:?} slots={:?}",
                tune.number,
                k,
                m.page.players.get(k),
                m.peaks,
                m.page.players,
                m.parts,
                m.slots
            );
        }
        // Any other player silent across [bar, bar + 1.1] that is still inside a
        // real stroke's tail must decay over that bar.
        let later = samples.get(1).map_or(&[][..], Vec::as_slice);
        for (k, _) in m.page.players.iter().enumerate().take(crate::meter::SLOTS) {
            let ink = Some(k as u8);
            if lit_between(&m.page, ink, bar, bar + 1.15) || past_tail.contains(&k) {
                continue;
            }
            let p0 = m.peaks.get(k).copied().unwrap_or(0.0);
            let p1 = later.get(k).copied().unwrap_or(0.0);
            let last = last_end_bar(&m.page, &m.piece, &m.slots, k, bar + 1.15, m.page.meter);
            if p0 >= 0.005
                && let Some(end) = last
                && end <= bar
            {
                let dt_later = (bar + 1.0 - end) * bar_secs;
                assert!(
                    p1 <= p0 + 1e-4 && (dt_later < tail_of(&m.piece, &m.slots, k) || p1 < 0.005),
                    "{genre} {} @ bar {bar}: player {} ({:?}) tail failed to decay: p({bar})={p0:.5} -> p({})={p1:.5}, last={last:?}",
                    tune.number,
                    k,
                    m.page.players.get(k),
                    bar + 1.0
                );
            }
        }
        checked_genres += 1;
    }
    assert_eq!(checked_genres, GENRES.len());

    // A tape that runs on uncut plays: neither its strokes nor its light are
    // missed, though no play of the tape says anything, and its meter moves
    // (taken for a silent player it would be a fault found).
    let uncut = (1..=60u64).find_map(|number| {
        let tune = Selection::Genre("breakcore").tune(number);
        let piece = compose::vau::piece("breakcore", number).ok()?;
        let page = Page::of(tune, &piece);
        let slots = crate::meter::slots_for(&piece.score, &page.players);
        piece
            .score
            .parts()
            .iter()
            .zip(&slots)
            .find_map(|((_, part), slot)| {
                let Part::Tape { tape, .. } = part else {
                    return None;
                };
                let k = usize::from((*slot)?);
                // (Eight bars of it on end: the last is past any other's tail.)
                let bars: Vec<f64> = (tape.phrases.iter().filter(|c| c.plays.is_empty()))
                    .map(|c| c.at.to_f64() / page.meter)
                    .collect();
                let run = bars.array_windows::<8>().find(|w| w[7] - w[0] < 7.5)?;
                Some((tune, k, run[7]))
            })
    });
    let (tune, k, bar) = uncut.expect("a tape that runs on uncut");
    let (m, _) = measure_bars(tune, &[bar]);
    let end = last_end_bar(&m.page, &m.piece, &m.slots, k, bar + 1.2, m.page.meter);
    println!(
        "breakcore {}: an uncut tape at bar {bar}, struck to {end:?}",
        tune.number
    );
    assert!(end.is_some_and(|end| end > bar), "its strokes are missed");
    assert!(
        lit_between(&m.page, Some(k as u8), bar, bar + 1.0),
        "it plays in the dark"
    );
    assert!(m.peaks[k] > 0.005, "its meter does not move");

    assert!(
        played_earlier_checks > 0,
        "at least one genre must check a silent player that played earlier"
    );

    // Also drive the screenshot path (`live::pictured`) on a real song where a
    // player played earlier (preferring a voiced player that opened at bar 0)
    // and is now silent past its tail: this catches seek faults like a
    // pre-planned bowed part replaying bar 0 at a later bar.
    let BarCase {
        tune,
        bar,
        past_tail,
        active,
    } = pictured_voiced
        .or(pictured_fallback)
        .expect("a real song with a player that played earlier and later falls silent");
    let app = crate::live::pictured(tune, bar).unwrap();
    let active_max = active
        .iter()
        .filter_map(|&k| app.view.player_levels.get(k).copied())
        .fold(0.0f32, f32::max);
    assert!(
        active_max > 0.005,
        "pictured {} {} @ bar {bar}: active players {:?} were silent: {:?}",
        tune.genre,
        tune.number,
        active,
        app.view.player_levels
    );
    for &k in &past_tail {
        let p = app.view.player_levels.get(k).copied().unwrap_or(0.0);
        assert!(
            p < 0.005,
            "pictured {} {} @ bar {bar}: player {} ({:?}) played earlier and has been silent >= {TAIL_SECS}s yet meter read {p:.5}! levels={:?}",
            tune.genre,
            tune.number,
            k,
            app.view.page.players.get(k),
            app.view.player_levels
        );
    }
}

// ---- The page moving ----------------------------------------------------

/// A page moves with what is heard and with nothing else: through a song of
/// every genre no letter is pushed further than its own size, something
/// moves in most bars where somebody strikes, what is round the page never
/// does, and before the first sound all is at rest.
#[test]
fn the_page_moves_with_what_is_heard_and_only_it() {
    for genre in GENRES {
        let page = Arc::new(page(genre));
        assert!(!page.beats.is_empty(), "{genre}");
        assert!(page.beats.windows(2).all(|w| w[0].at <= w[1].at));
        let mut view = View::new(Selection::Any, page.clone());
        let [w, h] = [128u16, 39];
        let most = |view: &View| {
            let all = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
            all.map(|(x, y)| view.nudge(x, y))
                .fold(0, |m, [x, y]| m.max(x.abs()).max(y.abs()))
        };
        let (mut struck, mut moved) = (0, 0);
        for b in page.beats.iter().step_by(page.beats.len() / 60 + 1) {
            view.bar = b.at + 0.002;
            view.listen(0.0);
            drawn(&mut view, [w, h]);
            struck += 1;
            moved += usize::from(most(&view) > 0);
            let foot = view.body.bottom()..h;
            for y in (0..view.body.y).chain(foot) {
                assert!((0..w).all(|x| view.nudge(x, y) == [0, 0]), "{genre}");
            }
        }
        assert!(moved * 10 >= struck * 8, "{genre}: {moved} of {struck}");
        view.bar = page.bars + 8.0;
        view.listen(0.0);
        drawn(&mut view, [w, h]);
        assert_eq!(most(&view), 0, "{genre}: at rest when it is over");
    }
}

/// Every cut the book of cuts can name is a finite push, at any moment of
/// it, and those that take the tape away darken its line.
#[test]
fn a_cut_moves_its_line_by_its_kind() {
    use crate::moving::{Row, cut, dark};
    let row = Row {
        ink: None,
        from: 4,
        to: 60,
        y: 10.0,
    };
    let moves = |said: &str| {
        (0..=20)
            .flat_map(|k| (4..60).map(move |c| (k as f32 / 20.0, c)))
            .map(|(p, c)| cut(said, p, row, c))
            .inspect(|by| assert!(by.iter().all(|v| v.is_finite() && v.abs() < 200.0)))
            .any(|by| by.iter().any(|v| v.abs() >= 1.0))
    };
    for said in [
        "> stutter x4",
        "> roll x7, climbing",
        "> loop of 1/8 bar",
        "> staircase",
        "> stairs-falling",
        "> stairs-climbing 2",
        "> dive -24",
        "> swoop 12",
        "> brake",
        "> backwards",
        "> scratch x3",
        "> tear",
        "> dust",
        "> freeze",
        "> pitched -5",
        "> crush 5 8",
        "> gate 8 1/2",
        "> mask Xx--",
        "> threes",
    ] {
        assert!(moves(said), "{said}");
        assert!(!dark(said), "{said}");
    }
    assert!(!moves("> another bar of the tape"));
    assert!(dark("> cut to silence") && dark("> cleared for the kick"));
}

/// Breaker #1: a long slide with a shorter slide nested inside it must stay
/// active after the short slide ends.
#[test]
fn long_slide_wrapping_short_slide_stays_active() {
    use crate::page::Slide;
    let p = Page {
        bpm: 120.0,
        meter: 1.0,
        bars: 8.0,
        players: vec!["bass".into(), "lead".into()],
        slides: vec![
            Slide {
                from: 1.0,
                to: 5.0,
                ink: 0,
                semis: 12.0,
            },
            Slide {
                from: 1.5,
                to: 2.0,
                ink: 1,
                semis: -7.0,
            },
        ],
        max_slide_bars: 4.0,
        ..Page::default()
    };
    let now = crate::moving::Now::new(&p, 3.5);
    assert!(
        now.active_slides().any(|s| s.ink == 0),
        "long outer slide must remain active at bar 3.5 after inner short slide ended at 2.0"
    );
    let rn = now.row_notes(0);
    assert!(rn.slide.is_some(), "row_notes must see outer slide");
}

/// Breaker #2: a snare ripple's left/right sign must not flip mid-flight when
/// an older unrelated beat ages out of `felt`.
#[test]
fn snare_ripple_direction_does_not_flip_when_earlier_beat_expires() {
    use crate::page::Beat;
    let p = Page {
        bpm: 120.0, // 1 bar = 2.0 s, FELT = 0.7 s = 0.35 bars
        meter: 1.0,
        bars: 4.0,
        players: vec!["drums".into()],
        beats: vec![
            Beat {
                at: 1.00,
                len: 0.125,
                ink: 0,
                what: compose::vau::Sound::Kick,
            },
            Beat {
                at: 1.30,
                len: 0.125,
                ink: 0,
                what: compose::vau::Sound::Snare,
            },
        ],
        ..Page::default()
    };
    let row = crate::moving::Row {
        ink: Some(0),
        from: 0,
        to: 30,
        y: 12.0,
    };
    let before = crate::moving::Now::new(&p, 1.33).row(row, 15.0, Some(12.0))[0];
    let after = crate::moving::Now::new(&p, 1.37).row(row, 15.0, Some(12.0))[0];
    assert!(before.abs() > 1.0 && after.abs() > 1.0);
    assert_eq!(
        before.signum(),
        after.signum(),
        "snare ripple flipped sign ({before} -> {after}) when earlier kick expired"
    );
}

/// Breaker #3: six simultaneous notes of a chord do not trigger tremolo, while
/// rapid distinct picking moments do trigger tremolo that moves over time.
#[test]
fn tremolo_counts_distinct_moments_and_moves_in_time() {
    use crate::page::Beat;
    let mut p = Page {
        bpm: 120.0,
        meter: 1.0,
        bars: 4.0,
        players: vec!["guitars".into()],
        reach: vec![(40.0, 64.0)],
        has_drums: true,
        ..Page::default()
    };
    for pitch in [40.0, 47.0, 52.0, 55.0, 59.0, 64.0] {
        p.beats.push(Beat {
            at: 1.0,
            len: 0.5,
            ink: 0,
            what: compose::vau::Sound::Note(pitch),
        });
    }
    let chord_rn = crate::moving::Now::new(&p, 1.05).row_notes(0);
    assert!(!chord_rn.tremolo, "a single 6-note chord is not tremolo");

    p.beats.clear();
    for k in 0..8 {
        p.beats.push(Beat {
            at: 2.0 + f64::from(k) * 0.025,
            len: 0.025,
            ink: 0,
            what: compose::vau::Sound::Note(52.0),
        });
    }
    let row = crate::moving::Row {
        ink: Some(0),
        from: 0,
        to: 30,
        y: 10.0,
    };
    let rn1 = crate::moving::Now::new(&p, 2.20).row_notes(0);
    let rn2 = crate::moving::Now::new(&p, 2.23).row_notes(0);
    assert!(
        rn1.tremolo && rn2.tremolo,
        "rapid distinct picks trigger tremolo"
    );
    let dy1 = rn1.letter(row, 8).0[1];
    let dy2 = rn2.letter(row, 8).0[1];
    assert!(
        (dy1 - dy2).abs() > 0.5,
        "tremolo shimmer must move over time ({dy1} vs {dy2})"
    );
}

/// Breaker #4: in unfolded view (`C`), shift rows written by a cut move with it
/// when they match its start, ink and overlapping time, while unrelated shift
/// rows of another player do not.
#[test]
fn unfolded_cut_rows_move_during_cut() {
    // (A tape turned back for its second bar of four.)
    let mut p = by_hand();
    let (line, col) = by_hand_at("(grid");
    p.steps.push(Step {
        version: None,
        from: 2.0,
        to: 6.0,
        who: Some("drums".into()),
        line,
        col,
        said: "(on 1 2 backwards)".into(),
        wrote: "(grid (snare \"--X-\"))".into(),
    });
    let tune = Tune {
        genre: "breakcore",
        number: 1,
    };
    let page = Arc::new(Page::of(tune, &p));
    let ([cut], [shift]) = (&page.captions[..], &page.shifts[..]) else {
        panic!("{:?} {:?}", page.captions, page.shifts);
    };
    let said: String = cut.rows[0].iter().collect();
    assert_eq!(crate::moving::word(&said), "backwards");
    assert_eq!((cut.from, cut.to), (3.0, 4.0));
    assert_eq!((cut.start, cut.ink), (shift.start, shift.ink));
    let mut view = View::new(Selection::Genre("breakcore"), page.clone());
    view.unfolded = true;
    // (Before the cut the same rows stand there, and stand still.)
    for (bar, moves) in [(2.5, false), (3.4, true)] {
        view.bar = bar;
        view.listen(0.0);
        drawn(&mut view, [106, 36]);
        let rows = (view.body.y..view.body.bottom()).zip(view.rows().iter().skip(view.top()));
        let written: Vec<u16> = rows
            .filter(|(_, row)| matches!(row, Row::Shift(..)))
            .map(|(y, _)| y)
            .collect();
        assert!(!written.is_empty(), "what the step wrote is shown");
        let nudged = |y: &u16| (0..106u16).any(|x| view.nudge(x, *y) != [0, 0]);
        assert_eq!(written.iter().any(nudged), moves, "at bar {bar}");
    }

    // Unrelated expanded shift (same `start` but different `ink`) must NOT move from this cut.
    use crate::page::{Line, Shift};
    let start = Pos { line: 0, col: 0 };
    let synth = Page {
        bpm: 120.0,
        meter: 1.0,
        bars: 8.0,
        players: vec!["drums".into(), "bass".into()],
        lines: vec![Line {
            chars: "(drums x)".chars().collect(),
            class: vec![Class::Word; 9],
            heard: vec![Some((0.0, 8.0)); 9],
            ..Line::default()
        }],
        widest: 9,
        has_cuts: true,
        shifts: vec![
            Shift {
                from: 1.0,
                to: 4.0,
                ink: Some(0),
                under: 0,
                indent: 0,
                start,
                rows: vec!["(backwards drums)".chars().collect()],
                steps: Vec::new(),
            },
            Shift {
                from: 1.0,
                to: 4.0,
                ink: Some(1),
                under: 0,
                indent: 0,
                start,
                rows: vec!["(steady bass line)".chars().collect()],
                steps: Vec::new(),
            },
        ],
        shifts_at: vec![vec![0, 1]],
        captions: vec![Shift {
            from: 2.0,
            to: 3.0,
            ink: Some(0),
            under: 0,
            indent: 0,
            start,
            rows: vec!["> backwards".chars().collect()],
            steps: Vec::new(),
        }],
        captions_at: vec![vec![0]],
        ..Page::default()
    };
    let mut v = View::new(Selection::Any, Arc::new(synth));
    v.unfolded = true;
    v.bar = 2.5;
    v.listen(0.0);
    drawn(&mut v, [80, 24]);
    let mut moved_own = false;
    let mut moved_other = false;
    for (y, row) in (v.body.y..v.body.bottom()).zip(v.rows().iter().skip(v.top())) {
        if let Row::Shift(k, _) = *row {
            let any = (0..80u16).any(|x| v.nudge(x, y) != [0, 0]);
            if k == 0 {
                moved_own = any;
            } else if k == 1 {
                moved_other = any;
            }
        }
    }
    assert!(
        moved_own,
        "matching shift (same start, ink, overlapping time) must move"
    );
    assert!(
        !moved_other,
        "unrelated shift with a different ink must not be moved by another player's cut"
    );
}

/// A moment of an unfolded song where a player sounds, the lines that light for
/// it are off the screen, and a row of what a step of its wrote is on it: the
/// player's ink, that row's place on the screen, and the bar.
fn only_expanded(view: &View) -> Vec<(u8, u16, f64)> {
    let (page, bar) = (&view.page, view.bar);
    let now = |from: f64, to: f64| from <= bar && bar < to;
    let pinned = view.body.y + view.pinned_height();
    let shown: Vec<(u16, Row)> = (pinned..view.body.bottom())
        .zip(view.rows().iter().skip(view.top()).copied())
        .collect();
    let line_shown = |l: &crate::page::Lit| {
        let on = |r: &Row| matches!(r, Row::Line(k) if (l.start.line..=l.end.line).contains(k));
        shown.iter().any(|(_, r)| on(r))
    };
    let mut out: Vec<(u8, u16, f64)> = Vec::new();
    for (y, row) in &shown {
        let Row::Shift(k, _) = row else { continue };
        let Some(s) = view.shifts().get(*k as usize) else {
            continue;
        };
        let Some(ink) = s.ink.filter(|_| now(s.from, s.to)) else {
            continue;
        };
        let own = |l: &&crate::page::Lit| l.ink == Some(ink) && now(l.from, l.to);
        let in_lines = page.lits.iter().filter(own).any(line_shown);
        let versions = page.phrases.iter().flat_map(|p| &p.versions);
        let in_phrases = versions.flat_map(|v| &v.lits).any(|l| own(&l));
        if !in_lines && !in_phrases && out.iter().all(|o| o.0 != ink) {
            out.push((ink, *y, bar));
        }
    }
    out
}

/// Unfolded (`C`), what steps wrote can push the lines a player is lit on off
/// the screen: its own expanded rows then stand in for them, so that it keeps a
/// place there and moves with its notes. (Notes: a clap lifts no letters on any
/// row. Songs are found where that is so, and not named: a number is another
/// song when its world is written anew.)
#[test]
fn unfolded_expanded_rows_stand_in_and_lift_when_lines_scroll_off() {
    const WANTED: usize = 2;
    let (mut found, mut lost) = (Vec::new(), 0usize);
    let songs = GENRES
        .into_iter()
        .flat_map(|g| (58_000..58_030u64).map(move |n| (g, n)));
    for (genre, number) in songs {
        let piece = compose::vau::piece(genre, number).unwrap();
        let page = Page::of(Tune { genre, number }, &piece);
        if page.shifts.is_empty() {
            continue;
        }
        // (And the same with nobody's name on those rows, to see that it is they
        // who stand in.)
        let mut nameless = page.clone();
        nameless.shifts.iter_mut().for_each(|s| s.ink = None);
        let step = 0.125;
        let secs = (step * page.seconds() / page.bars) as f32;
        let [mut view, mut bare] = [page, nameless].map(|p| {
            let mut view = View::new(Selection::Genre(genre), Arc::new(p));
            view.unfolded = true;
            view
        });
        let (mut moments, mut lifted) = (0usize, 0usize);
        for k in 0..(view.page.bars / step) as usize {
            for v in [&mut view, &mut bare] {
                v.bar = k as f64 * step;
                v.listen(secs);
                drawn(v, [106, 36]);
            }
            for (ink, y, bar) in only_expanded(&view) {
                let place = |v: &View| v.places().get(usize::from(ink)).copied().flatten();
                assert!(
                    place(&view).is_some(),
                    "{genre} {number} unfolded, bar {bar}: player {ink} sounds and has no place on screen"
                );
                lost += usize::from(place(&bare).is_none());
                let sung = view.page.beats.iter().any(|b| {
                    let now = b.at <= bar && bar < b.at + f64::from(b.len);
                    b.ink == ink && now && matches!(b.what, compose::vau::Sound::Note(_))
                });
                if !sung {
                    continue;
                }
                moments += 1;
                lifted += usize::from((0..106u16).any(|x| view.nudge(x, y)[1] != 0));
            }
        }
        if moments < 8 {
            continue;
        }
        println!("{genre} {number}: {moments} moments, {lifted} lifted");
        assert!(lifted > 0, "{genre} {number}: no such row moves with notes");
        found.push((genre, number));
        if found.len() == WANTED {
            break;
        }
    }
    assert_eq!(
        found.len(),
        WANTED,
        "too few songs whose expanded rows push the lines off the screen: {found:?}"
    );
    assert!(lost > 0, "something else stood in for them everywhere");
}

/// Breaker metered-captions witness: in 3/4 (and 7/8), `(on a b ..)` offsets
/// are written in bars of four while `s.from`/`s.to` are metered; mapping
/// through `K(t) = floor(t)*meter + min(fract(t), meter)` places `(on 4 5 ..)`
/// on bars 8..16 at bar 12..13 instead of 13.33.
#[test]
fn metered_captions_map_on_offsets_in_three_four() {
    // 1. Exact synthetic witness: 3/4 meter, step on real bars 8..16 (metered 6.0..12.0),
    //    `(on 4 5 backwards tape)` -> real bars 12.0..13.0 (not 13.333...).
    let mut p = piece("breakcore");
    p.page = "(song (meter 3/4) (break x))".into();
    p.lit.clear();
    p.steps = vec![Step {
        version: None,
        from: 6.0,
        to: 12.0,
        who: Some("break".into()),
        line: 1,
        col: 19,
        said: "(on 4 5 backwards tape)".into(),
        wrote: "(backwards tape)".into(),
    }];
    let synth = Page::of(
        Tune {
            genre: "breakcore",
            number: 58000,
        },
        &p,
    );
    assert!((synth.meter - 0.75).abs() < 1e-9, "meter should be 3/4");
    assert_eq!(synth.captions.len(), 1);
    assert!(
        (synth.captions[0].from - 12.0).abs() < 1e-9 && (synth.captions[0].to - 13.0).abs() < 1e-9,
        "expected 12.0..13.0 in 3/4, got {}..{}",
        synth.captions[0].from,
        synth.captions[0].to
    );

    // 2. Real witness: a breakcore song in 3/4 (`(on 4 5 ..)` of a step that
    // begins at bar 8 is at bar 12, not 13.33).
    let number = (58_000..58_400)
        .find(|n| {
            let page = compose::vau::page("breakcore", *n).unwrap();
            page.contains("(meter 3/4)")
        })
        .unwrap();
    let real_piece = compose::vau::piece("breakcore", number).unwrap();
    let real_page = Page::of(
        Tune {
            genre: "breakcore",
            number,
        },
        &real_piece,
    );
    assert!(
        (real_page.meter - 0.75).abs() < 1e-9,
        "breakcore {number} should be 3/4, got {}",
        real_page.meter
    );
    let meter = real_page.meter;
    let keep = |t: f64| t.floor() * meter + (t - t.floor()).min(meter);
    let (mut checked, mut rewritten) = (0usize, 0usize);
    for s in &real_piece.steps {
        let Ok(said) = compose::vau::read::read("step", &s.said) else {
            continue;
        };
        let Some(call) = said.first() else { continue };
        if call.head() != Some("on") {
            continue;
        }
        let Some([_, a, b, ..]) = call.list() else {
            continue;
        };
        let (compose::vau::read::Form::Num(qa, _), compose::vau::read::Form::Num(qb, _)) =
            (&a.form, &b.form)
        else {
            continue;
        };
        let r = s.from.rem_euclid(meter);
        let from_m = (s.from - r + keep(r + qa.to_f64())).min(s.to);
        let to_m = (s.from - r + keep(r + qb.to_f64())).min(s.to);
        if from_m >= to_m {
            continue;
        }
        let want_from = from_m / meter;
        let want_to = to_m / meter;
        // (One in what a phrase became is told where the phrase stands.)
        let (line, col) = match s.version {
            Some(v) => {
                rewritten += 1;
                let v = &real_piece.versions[v as usize];
                (v.line, v.col)
            }
            None => (s.line, s.col),
        };
        let start = Pos {
            line: line.saturating_sub(1),
            col: col.saturating_sub(1),
        };
        assert!(
            real_page.captions.iter().any(|c| {
                c.start == start
                    && (c.from - want_from).abs() < 1e-6
                    && (c.to - want_to).abs() < 1e-6
            }),
            "breakcore {number}: missing metered caption for {} at {want_from:.3}..{want_to:.3}",
            s.said
        );
        checked += 1;
    }
    assert!(
        checked > 0,
        "breakcore {number} must exercise metered (on ..) captions"
    );
    assert!(
        real_piece.versions.is_empty() || rewritten > 0,
        "breakcore {number}: no cut in what a phrase became"
    );
}

/// Breaker tail-scroll witness: when nothing is lit any more at the end of a
/// song (e.g. trap/rage 58028 tail), `View::target` keeps the scroll where it
/// is (clamped to the existing rows) instead of rushing back to row 0.
#[test]
fn scroll_stays_put_at_song_tail_when_nothing_is_lit() {
    let p = compose::vau::piece("trap", 58028).unwrap();
    let page = Arc::new(Page::of(
        Tune {
            genre: "trap",
            number: 58028,
        },
        &p,
    ));
    let mut view = View::new(Selection::Genre("trap"), page.clone());
    // Settle near the end while lines are still lit.
    view.bar = (page.bars - 2.0).max(0.0);
    view.listen(0.0);
    drawn(&mut view, [106, 36]);
    let before = view.top();
    assert!(
        before > 10,
        "expected scrolled down near song end, got {before}"
    );
    // Step past the last bar where nothing is lit any more, for half a second.
    view.bar = page.bars + 2.0;
    for _ in 0..30 {
        view.listen(1.0 / 60.0);
    }
    let after = view.top();
    let below = view.body.height - view.pinned_height();
    let most = (view.rows().len() as f64 - f64::from(below) * 0.75).max(0.0);
    let expected = (before as f64).min(most);
    assert!(
        (after as f64 - expected).abs() <= 1.5,
        "scroll must stay put (within existing rows) at song tail: before={before} after={after} expected={expected:.1}"
    );
}

/// Wave 2: when no cut sounds, `View::large` writes the sounding chord huge
/// behind the code, swelling smoothly over >= 0.5 s (never > 0.07 alpha),
/// larger in drops and smaller/higher in calm sections, knocked by riff
/// strokes, bent letter-by-letter by 808 slides, leaned by held notes, and
/// chased by multiple voice copies in fugues.
#[test]
fn large_chord_backdrop_swells_moves_and_scales_with_music() {
    use crate::page::{Beat, Line, Section, Slide};
    use compose::pattern::score::Role;
    use compose::vau::Sound;

    let [cols, rows] = [106u16, 36];
    let px = |r: Rect| {
        gpu::Rect::new(
            f32::from(r.x) * 12.0,
            f32::from(r.y) * 22.0,
            f32::from(r.width) * 12.0,
            f32::from(r.height) * 22.0,
        )
    };
    let screen = gpu::Rect::new(0.0, 0.0, 1280.0, 800.0);
    let paint_at = |page: &Arc<Page>, bar: f64| -> gpu::Paint {
        let mut v = View::new(Selection::Any, page.clone());
        v.bar = bar;
        v.listen(0.0);
        drawn(&mut v, [cols, rows]);
        let mut paint = gpu::Paint::new(screen, 2.0);
        v.under(&px, &mut paint);
        paint
    };
    let bounds_and_alpha = |paint: &gpu::Paint| -> (f32, f32, f32, f32, f32) {
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut max_a = 0.0f32;
        for m in &paint.marks {
            if let gpu::Shape::Rect([x0, y0, x1, y1]) = m.shape {
                let a = m.color[3];
                // Display lettering dots are uniform-alpha `Shape::Rect` marks >= 8 px tall
                // (excluding 2px sparks and `Shape::Shaded` gradient percussion swells).
                if a > 0.0 && (y1 - y0) >= 8.0 {
                    min_x = min_x.min(x0);
                    max_x = max_x.max(x1);
                    min_y = min_y.min(y0);
                    max_y = max_y.max(y1);
                    max_a = max_a.max(a);
                }
            }
        }
        (min_x, max_x, min_y, max_y, max_a)
    };

    // 1. Slow swell >= 0.5 s, faint <= 0.07 alpha, larger in drop than calm, calm higher.
    let base_page = Arc::new(Page {
        bpm: 120.0, // 1 bar = 2.0 s
        meter: 1.0,
        bars: 16.0,
        players: vec!["guitars".into(), "bass".into()],
        carrier: Some(0),
        has_drums: true,
        lines: vec![Line {
            chars: "(guitars riff)".chars().collect(),
            class: vec![Class::Word; 14],
            heard: vec![Some((0.0, 16.0)); 14],
            ..Line::default()
        }],
        widest: 14,
        sections: vec![
            Section {
                from: 0.0,
                to: 8.0,
                name: "quiet",
                role: Role::Quiet,
                loud: -20.0,
            },
            Section {
                from: 8.0,
                to: 16.0,
                name: "drop",
                role: Role::Hard,
                loud: -10.0,
            },
        ],
        chords: vec![(0.0, "F#m".into()), (8.0, "Cm".into())],
        ..Page::default()
    });
    // Right at chord onset (0.05 s in): very faint (slow swell).
    let early = bounds_and_alpha(&paint_at(&base_page, 0.025));
    // Well after 0.65 s swell in calm section: fuller, still faint (<= 0.07).
    let calm = bounds_and_alpha(&paint_at(&base_page, 2.0));
    // Well into Hard drop: larger height and lower center than calm, still <= 0.07.
    let drop = bounds_and_alpha(&paint_at(&base_page, 10.0));
    assert!(
        early.4 < calm.4 * 0.5,
        "chord must swell slowly: early={} calm={}",
        early.4,
        calm.4
    );
    assert!(
        calm.4 >= 0.035 && calm.4 <= 0.07,
        "calm alpha out of faint range: {}",
        calm.4
    );
    assert!(
        drop.4 >= 0.05 && drop.4 <= 0.07,
        "drop alpha out of faint range: {}",
        drop.4
    );
    let calm_h = calm.3 - calm.2;
    let drop_h = drop.3 - drop.2;
    let calm_mid = (calm.2 + calm.3) * 0.5;
    let drop_mid = (drop.2 + drop.3) * 0.5;
    assert!(
        drop_h > calm_h * 1.4,
        "drop chord ({drop_h}) must be larger than calm ({calm_h})"
    );
    assert!(
        calm_mid < drop_mid,
        "calm chord ({calm_mid}) must sit higher than drop ({drop_mid})"
    );

    // 2. Riff knock shifts chord right and springs back; 808 slide bends letters down one by one.
    let mut knock_raw = (*base_page).clone();
    knock_raw.beats.push(Beat {
        at: 10.0,
        len: 0.25,
        ink: 0,
        what: Sound::Note(45.0),
    });
    knock_raw.beats.push(Beat {
        at: 10.0,
        len: 0.25,
        ink: 1,
        what: Sound::Kick,
    });
    knock_raw.knocks = crate::page::compute_knocks(
        &knock_raw.beats,
        knock_raw.bpm,
        knock_raw.meter,
        knock_raw.has_drums,
    );
    let knock_page = Arc::new(knock_raw);
    let at_hit = bounds_and_alpha(&paint_at(&knock_page, 10.04)); // 0.08 s after hit
    let sprung = bounds_and_alpha(&paint_at(&knock_page, 10.40)); // 0.80 s after hit
    assert!(
        at_hit.0 > drop.0 + 4.0 && (sprung.0 - drop.0).abs() < 2.0,
        "riff stroke must knock chord right and spring back: rest={} hit={} sprung={}",
        drop.0,
        at_hit.0,
        sprung.0
    );

    // Tail fade-out: after `page.bars`, the chord fades smoothly away instead of staying up forever.
    let past_tail = bounds_and_alpha(&paint_at(&base_page, 17.0)); // 2.0 s after page.bars (16.0)
    assert_eq!(
        past_tail.4, 0.0,
        "chord must fade out completely after song tail, got alpha {}",
        past_tail.4
    );

    let mut slide_raw = (*base_page).clone();
    slide_raw.slides.push(Slide {
        from: 10.0,
        to: 11.0,
        ink: 1,
        semis: -12.0,
    });
    slide_raw.max_slide_bars = 1.0;
    let slide_page = Arc::new(slide_raw);
    let mid_slide = bounds_and_alpha(&paint_at(&slide_page, 10.6));
    assert!(
        mid_slide.3 > drop.3 + 20.0,
        "downward 808 slide must bend chord letters down: rest_bot={} slide_bot={}",
        drop.3,
        mid_slide.3
    );

    // Wave 2 Breaker #1: slide releases smoothly to 0 by `SLIDE_RELEASE` (0.15 s) with no snap-back.
    let just_before_drop = bounds_and_alpha(&paint_at(
        &slide_page,
        11.0 + (crate::moving::SLIDE_RELEASE - 0.005) / 2.0,
    ));
    let just_after_drop = bounds_and_alpha(&paint_at(
        &slide_page,
        11.0 + (crate::moving::SLIDE_RELEASE + 0.005) / 2.0,
    ));
    assert!(
        (just_before_drop.3 - just_after_drop.3).abs() < 3.0,
        "chord slide release must reach 0 before active_slides drops it (no snap-back): before={} after={}",
        just_before_drop.3,
        just_after_drop.3
    );

    // Wave 2 Breaker #3: knock does NOT re-anchor or jump when an earlier hit expires past 0.44 s.
    let mut reanchor_raw = (*base_page).clone();
    // Hit A at t=0.0 s (bar 10.0), Hit B at t=0.10 s (bar 10.05) — closer than MIN_KNOCK_GAP_S.
    reanchor_raw.beats.push(Beat {
        at: 10.0,
        len: 0.1,
        ink: 0,
        what: Sound::Kick,
    });
    reanchor_raw.beats.push(Beat {
        at: 10.05,
        len: 0.1,
        ink: 0,
        what: Sound::Kick,
    });
    reanchor_raw.knocks = crate::page::compute_knocks(
        &reanchor_raw.beats,
        reanchor_raw.bpm,
        reanchor_raw.meter,
        reanchor_raw.has_drums,
    );
    assert_eq!(
        reanchor_raw.knocks.len(),
        1,
        "second hit inside MIN_KNOCK_GAP_S must be ignored song-wide"
    );
    let reanchor_page = Arc::new(reanchor_raw);
    // At bar 10.215 (0.43 s after hit A) vs bar 10.235 (0.47 s after hit A, 0.37 s after hit B):
    // Hit A expires without re-anchoring to Hit B, so x smoothly returns to rest (`drop.0`)!
    let at_430ms = bounds_and_alpha(&paint_at(&reanchor_page, 10.215));
    let at_470ms = bounds_and_alpha(&paint_at(&reanchor_page, 10.235));
    assert!(
        (at_470ms.0 - drop.0).abs() < 1.5 && (at_470ms.0 - at_430ms.0).abs() < 4.0,
        "expiring first hit must not re-anchor to suppressed second hit: rest={} 430ms={} 470ms={}",
        drop.0,
        at_430ms.0,
        at_470ms.0
    );

    // Wave 2 Breaker #4: strict minimum spacing guarantees <= 3 knocks in ANY 1-second window,
    // including closely spaced hits straddling arbitrary 0.35 s bucket edges.
    let bar_secs = 2.0; // 120 bpm, 4/4
    let adversarial_secs = [
        0.00, 0.34, 0.36, 0.69, 0.71, 0.72, 1.04, 1.06, 1.39, 1.41, 1.74, 1.76,
    ];
    let adv_beats: Vec<Beat> = adversarial_secs
        .iter()
        .map(|&s| Beat {
            at: s / bar_secs,
            len: 0.05,
            ink: 0,
            what: Sound::Kick,
        })
        .collect();
    let adv_knocks = crate::page::compute_knocks(&adv_beats, 120.0, 1.0, true);
    for w in adv_knocks.windows(2) {
        let gap_s = (w[1].0 - w[0].0) * bar_secs;
        assert!(
            gap_s >= crate::page::MIN_KNOCK_GAP_S - 1e-6,
            "knocks closer than MIN_KNOCK_GAP_S: gap={gap_s:.4}s"
        );
    }
    for &(start_bar, _) in &adv_knocks {
        let start_s = start_bar * bar_secs;
        let in_sec = adv_knocks
            .iter()
            .filter(|&&(b, _)| {
                let t = b * bar_secs;
                t >= start_s - 1e-9 && t < start_s + 1.0 - 1e-9
            })
            .count();
        assert!(
            in_sec <= 3,
            "1-second window starting at {start_s:.3}s had {in_sec} knocks (> 3)"
        );
    }

    // 3. Real non-cut genres (thall, trap, black metal, baroque) all draw huge chord marks.
    for (genre, seed) in [
        ("thall", 57031u64),
        ("trap", 57011),
        ("black metal", 57041),
        ("baroque", 57061),
    ] {
        let piece = compose::vau::piece(genre, seed).unwrap();
        let page = Arc::new(Page::of(
            Tune {
                genre,
                number: seed,
            },
            &piece,
        ));
        assert!(
            !page.chords.is_empty(),
            "{genre} {seed} must publish chords for large()"
        );
        // (Not while a drop just begun has its name there instead.)
        let bar_secs = page.seconds() / page.bars;
        let mut bar = (page.bars * 0.45).max(2.0);
        while crate::moving::Now::new(&page, bar).landed().is_some() {
            bar += 0.1 / bar_secs;
        }
        let tall = |page: &Arc<Page>| {
            let (_, _, min_y, max_y, _) = bounds_and_alpha(&paint_at(page, bar));
            (max_y - min_y).max(0.0)
        };
        // (On a page that rewrites itself it stands behind the scene alone,
        // under the phrases kept at the top: large for the room there is.)
        let mut v = View::new(Selection::Any, page.clone());
        v.bar = bar;
        v.listen(0.0);
        drawn(&mut v, [cols, rows]);
        let room = f32::from(v.body.height - v.pinned_height()) * 22.0;
        let least = 0.2 * room;
        let span = tall(&page);
        println!("{genre} {seed}: a chord {span:.0} px tall in a scene of {room:.0}");
        assert!(
            span > least,
            "{genre} {seed}: expected huge chord backdrop in under(), got span {span:.1}px of {room:.0}"
        );
        // And it is the chord that is so tall: without one nothing is.
        let silent = Arc::new(Page {
            chords: Vec::new(),
            ..Page::clone(&page)
        });
        assert!(
            tall(&silent) < 0.5 * span,
            "{genre} {seed}: {}",
            tall(&silent)
        );
    }
}

/// Non-cut genres (trap 808 slides, baroque chasing voices, thall marching
/// riff, black metal tremolo, dungeon synth held chords) produce genuine
/// letter motion, local wave highlights, and non-flashing `under` marks from
/// their real notes.
#[test]
fn non_cut_genres_move_and_highlight_their_code_from_real_notes() {
    let [cols, rows] = [106u16, 36];
    let px = |r: Rect| {
        gpu::Rect::new(
            f32::from(r.x) * 12.0,
            f32::from(r.y) * 22.0,
            f32::from(r.width) * 12.0,
            f32::from(r.height) * 22.0,
        )
    };
    let screen = gpu::Rect::new(0.0, 0.0, 1280.0, 800.0);

    // 1. Trap: real 808 slides bend their line across letters.
    let (trap_seed, trap_page) = (57010..57060u64)
        .find_map(|seed| {
            let p = compose::vau::piece("trap", seed).ok()?;
            let pg = Page::of(
                Tune {
                    genre: "trap",
                    number: seed,
                },
                &p,
            );
            (!pg.slides.is_empty()).then_some((seed, Arc::new(pg)))
        })
        .expect("a trap song with real 808 slides in 57010..57060");
    let slide = trap_page.slides[0];
    let mut view = View::new(Selection::Genre("trap"), trap_page.clone());
    view.bar = slide.from + (slide.to - slide.from) * 0.55;
    view.listen(0.0);
    drawn(&mut view, [cols, rows]);
    let mut wave_hits = 0usize;
    let mut bend_dy = Vec::new();
    for y in view.body.y..view.body.bottom() {
        for x in 0..cols {
            if view.wave(x, y) > 0.1 {
                wave_hits += 1;
            }
            let n = view.nudge(x, y);
            if n[1] != 0 {
                bend_dy.push(n[1]);
            }
        }
    }
    assert!(
        !bend_dy.is_empty() && wave_hits > 0,
        "trap {trap_seed}: active 808 slide must bend and highlight letters"
    );

    // 2. Baroque: polyphonic voices lift & highlight across lines with no drums.
    let baroque_piece = compose::vau::piece("baroque", 57061).unwrap();
    let baroque_page = Arc::new(Page::of(
        Tune {
            genre: "baroque",
            number: 57061,
        },
        &baroque_piece,
    ));
    assert!(!baroque_page.has_drums && !baroque_page.has_cuts);
    let mut view = View::new(Selection::Genre("baroque"), baroque_page.clone());
    let mut saw_wave = false;
    let mut saw_marks = false;
    for step in 0..24 {
        view.bar = 4.0 + f64::from(step) * 0.4;
        view.listen(0.0);
        drawn(&mut view, [cols, rows]);
        let mut paint = gpu::Paint::new(screen, 2.0);
        view.under(&px, &mut paint);
        if !paint.marks.is_empty() {
            saw_marks = true;
        }
        if (view.body.y..view.body.bottom()).any(|y| (0..cols).any(|x| view.wave(x, y) > 0.15)) {
            saw_wave = true;
        }
    }
    assert!(
        saw_wave && saw_marks,
        "baroque 57061: chasing voices must highlight code letters and draw under contours"
    );

    // 3. Thall: marching riff produces horizontal stomp & local letter emphasis.
    let thall_piece = compose::vau::piece("thall", 57031).unwrap();
    let thall_page = Arc::new(Page::of(
        Tune {
            genre: "thall",
            number: 57031,
        },
        &thall_piece,
    ));
    let mut view = View::new(Selection::Genre("thall"), thall_page.clone());
    let mut saw_march = false;
    for b in thall_page
        .beats
        .iter()
        .filter(|b| matches!(b.what, compose::vau::Sound::Note(_)))
        .step_by(8)
        .take(40)
    {
        view.bar = b.at + 0.01;
        view.listen(0.0);
        drawn(&mut view, [cols, rows]);
        if (view.body.y..view.body.bottom())
            .any(|y| (0..cols).any(|x| view.nudge(x, y)[0] > 0 && view.wave(x, y) > 0.2))
        {
            saw_march = true;
            break;
        }
    }
    assert!(
        saw_march,
        "thall 57031: marching riff must push forward and highlight its line"
    );
}

/// Every window size (narrow, mobile/browser, laptop, wide) and very long
/// unfolded pages stay readable, keep all nudges and `under` marks strictly
/// inside `body`, and never draw over top or bottom rows.
#[test]
fn every_size_and_long_page_stay_readable_inside_body() {
    let page = Arc::new(Page::of(
        Tune {
            genre: "breakcore",
            number: 57001,
        },
        &compose::vau::piece("breakcore", 57001).unwrap(),
    ));
    let sizes: [[u16; 2]; 7] = [
        [48, 16],
        [60, 20],
        [65, 40],
        [80, 24],
        LEAST,
        [128, 36],
        [200, 60],
    ];
    for [w, h] in sizes {
        let mut view = View::new(Selection::Any, page.clone());
        let px = |r: Rect| {
            gpu::Rect::new(
                f32::from(r.x) * 12.0,
                f32::from(r.y) * 22.0,
                f32::from(r.width) * 12.0,
                f32::from(r.height) * 22.0,
            )
        };
        let screen = gpu::Rect::new(0.0, 0.0, f32::from(w) * 12.0, f32::from(h) * 22.0);
        for &unfolded in &[false, true] {
            view.unfolded = unfolded;
            for bar in [4.0f64, 16.05, 24.12, 40.02] {
                view.bar = bar.min(page.bars - 0.5).max(0.0);
                view.level = 0.8;
                view.listen(0.016);
                drawn(&mut view, [w, h]);
                // Nothing outside body is nudged.
                for y in (0..view.body.y).chain(view.body.bottom()..h) {
                    assert!(
                        (0..w).all(|x| view.nudge(x, y) == [0, 0]),
                        "size {w}x{h} bar {bar}: non-zero nudge on chrome row {y}"
                    );
                }
                // Top row of body never nudges up into header/strip; bottom row never nudges down.
                if view.body.height > 0 {
                    let top_y = view.body.y;
                    let bot_y = view.body.bottom() - 1;
                    assert!(
                        (0..w).all(|x| view.nudge(x, top_y)[1] >= 0),
                        "size {w}x{h}: top body row nudged into top chrome"
                    );
                    assert!(
                        (0..w).all(|x| view.nudge(x, bot_y)[1] <= 0),
                        "size {w}x{h}: bottom body row nudged into bottom chrome"
                    );
                }
                // All `under` batches are clipped strictly inside `body`.
                let mut under = gpu::Paint::new(screen, 2.0);
                view.under(&px, &mut under);
                let body_px = px(view.body);
                for b in &under.batches {
                    assert!(
                        b.clip.x >= body_px.x - 0.1
                            && b.clip.y >= body_px.y - 0.1
                            && b.clip.right() <= body_px.right() + 0.1
                            && b.clip.bottom() <= body_px.bottom() + 0.1,
                        "size {w}x{h}: under batch clip {:?} escapes body {:?}",
                        b.clip,
                        body_px
                    );
                }
                // Scroll never overshoots when folding back from a long unfolded page.
                assert!(view.top() <= view.rows().len());
            }
        }
    }
    // Browser / laptop dot sizing check: LEAST = [100, 30] keeps dot=2 at 1280x680 & 1280x720,
    // and dot=3 at 1920x1080.
    let dot_for = |pw: f32, ph: f32| {
        let [cw, ch] = tui::CELL.map(|c| c as f32);
        (1..=tui::MAX_DOT)
            .rev()
            .find(|&d| {
                pw / (cw * d as f32) >= f32::from(LEAST[0])
                    && ph / (ch * d as f32) >= f32::from(LEAST[1])
            })
            .unwrap_or(1)
    };
    assert_eq!(dot_for(1280.0, 680.0), 2, "1280x680 browser keeps dot=2");
    assert_eq!(dot_for(1280.0, 720.0), 2, "1280x720 keeps dot=2");
    assert_eq!(dot_for(1920.0, 1080.0), 3, "1920x1080 keeps dot=3");
}

/// What each of three seconds' frames costs from a song's first big scene
/// (`View::listen`, `draw`, `under` and `over`), in microseconds, least first.
fn frame_costs(page: &Arc<Page>) -> Vec<u64> {
    let mut view = View::new(Selection::Genre(page.tune.unwrap().genre), page.clone());
    let [cols, rows] = [106u16, 36];
    let mut terminal = Terminal::new(TestBackend::new(cols, rows)).unwrap();
    let px = |r: Rect| {
        gpu::Rect::new(
            f32::from(r.x) * 12.0,
            f32::from(r.y) * 22.0,
            f32::from(r.width) * 12.0,
            f32::from(r.height) * 22.0,
        )
    };
    let screen = gpu::Rect::new(0.0, 0.0, 1280.0, 800.0);
    let start_bar = page
        .sections
        .iter()
        .find(|s| s.role == compose::pattern::score::Role::Hard && s.from > 0.0)
        .map_or(page.bars * 0.35, |s| s.from);
    let bar_secs = (240.0 * page.meter / page.bpm.max(1.0)).max(0.01);
    let mut times_us = Vec::with_capacity(180);
    for f in 0..180usize {
        view.bar = start_bar + (f as f64 / 60.0) / bar_secs;
        let t0 = std::time::Instant::now();
        view.listen(1.0 / 60.0);
        terminal.draw(|fr| view.draw(fr)).unwrap();
        let mut paint = gpu::Paint::new(screen, 2.0);
        view.under(&px, &mut paint);
        view.over(&px, &mut paint);
        times_us.push(t0.elapsed().as_micros() as u64);
    }
    times_us.sort_unstable();
    times_us
}

/// The styles of a genre, each with the first song of it from 58000.
pub(crate) fn styles(genre: &'static str) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    for number in 58000..58100 {
        let style = compose::vau::style(genre, number).unwrap_or_default();
        if out.iter().all(|(s, _)| *s != style) {
            out.push((style, number));
        }
    }
    out
}

/// Every style's page is drawn well within a frame, however long it is.
#[test]
fn every_style_is_drawn_in_time() {
    let mut worst = (0, String::new());
    for genre in GENRES {
        for (style, number) in styles(genre) {
            let piece = compose::vau::piece(genre, number).unwrap();
            let page = Arc::new(Page::of(Tune { genre, number }, &piece));
            let costs = frame_costs(&page);
            let middle = costs[costs.len() / 2];
            let said = format!("{genre} {style} {number}, {} lines", page.lines.len());
            println!("DRAW {said}: {middle} us, worst {}", costs[costs.len() - 1]);
            assert!(middle < 5_000, "{said}: {middle} us a frame");
            worst = worst.max((middle, said));
        }
    }
    println!("DRAW slowest: {worst:?}");
}

/// Frame cost (`View::listen` + `View::draw` + `View::under`) stays cheap
/// even in a dense 200+ bpm breakcore song.
#[test]
fn frame_draw_and_under_stay_cheap_in_dense_song() {
    let seed = (57000..57100u64)
        .find(|&s| {
            compose::vau::piece("breakcore", s)
                .ok()
                .is_some_and(|p| p.score.chart.bpm.get() >= 200.0)
        })
        .expect("a 200+ bpm breakcore song");
    let piece = compose::vau::piece("breakcore", seed).unwrap();
    let page = Arc::new(Page::of(
        Tune {
            genre: "breakcore",
            number: seed,
        },
        &piece,
    ));
    let times_us = frame_costs(&page);
    let mean_us = times_us.iter().sum::<u64>() as f64 / times_us.len() as f64;
    let p95_us = times_us[times_us.len() * 95 / 100];
    let max_us = *times_us.last().unwrap();
    eprintln!(
        "PERF dense breakcore {seed} ({:.0} bpm, {} lines, {} lits, {} beats): mean={mean_us:.0}us p95={p95_us}us max={max_us}us",
        page.bpm,
        page.lines.len(),
        page.lits.len(),
        page.beats.len(),
    );
    assert!(
        mean_us < 5_000.0,
        "frame too slow in dense song: mean={mean_us:.0}us (p95={p95_us}us)"
    );
}

#[test]
fn cli_parses_screenshot_contact_sheet_flags() {
    let args = |line: &str| -> Vec<String> { line.split_whitespace().map(str::to_owned).collect() };
    let shot = crate::parse(&args(
        "--genre breakcore --bar 16 --frames 6 --every 0.5 --screenshot sheet.png",
    ))
    .unwrap();
    assert_eq!(shot.job, crate::Job::Screenshot("sheet.png".into()));
    assert_eq!(shot.frames, Some(6));
    assert_eq!(shot.every, Some(0.5));
    assert!(crate::parse(&args("--frames 0 --screenshot a.png")).is_err());
    assert!(crate::parse(&args("--every 0 --screenshot a.png")).is_err());
    assert!(crate::parse(&args("--frames 4 --headless 1")).is_err());
}

#[test]
fn contact_sheet_composes_tiles_under_size_budget() {
    let tile = |r: u8, g: u8, b: u8| -> (u32, u32, Vec<u8>) {
        let mut rgba = Vec::with_capacity(640 * 400 * 4);
        for _ in 0..640 * 400 {
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
        let png = window::png::encode(640, 400, &rgba).unwrap();
        crate::decode_png(&png).unwrap()
    };
    let tiles = vec![
        tile(200, 40, 40),
        tile(40, 200, 40),
        tile(40, 40, 200),
        tile(200, 200, 40),
        tile(200, 40, 200),
        tile(40, 200, 200),
    ];
    let sheet_png = crate::compose_contact_sheet(&tiles).unwrap();
    assert!(
        sheet_png.len() < 3_800_000,
        "contact sheet must stay under 3800 KB, got {} bytes",
        sheet_png.len()
    );
    let (w, h, rgba) = crate::decode_png(&sheet_png).unwrap();
    assert!(w > 0 && h > 0 && rgba.len() == w as usize * h as usize * 4);
}

/// The opening of a song asked for out of a loud scene is lifted by what it falls over
/// seven, four at the most, for eight seconds and not into its first loud scene; out of
/// a quiet one it is not,
/// nor is one that begins loud. And a song's own page knows how loud its scenes are.
#[test]
fn a_song_asked_for_out_of_a_loud_one_begins_lifted() {
    use crate::page::Section;
    use compose::pattern::score::Role;
    use radio::Sheet as _;
    let with = |all: &[(f64, f32)]| Page {
        sections: (all.iter().zip(1..))
            .map(|(&(from, loud), k)| Section {
                from,
                to: all.get(k).map_or(from + 8.0, |n| n.0),
                name: "scene",
                role: Role::Hard,
                loud,
            })
            .collect(),
        bpm: 120.0,
        meter: 1.0,
        ..Page::default()
    };
    let last = with(&[(0.0, -20.0), (8.0, -10.0)]);
    let from = |all: &[(f64, f32)], bar: f64| with(all).lifted(&last, bar);
    assert_eq!(
        from(&[(0.0, -19.0), (8.0, -14.0), (12.0, -9.0)], 9.0),
        Some((2.0, 4.0))
    );
    assert_eq!(
        from(&[(0.0, -25.0), (8.0, -11.0), (16.0, -9.0)], 9.0),
        Some((4.0, 4.0))
    );
    assert_eq!(from(&[(0.0, -25.0), (2.0, -9.0)], 9.0), Some((4.0, 2.0)));
    assert_eq!(from(&[(0.0, -16.5), (8.0, -9.0)], 9.0), None);
    assert_eq!(from(&[(0.0, -25.0), (8.0, -9.0)], 1.0), None);
    assert_eq!(from(&[(0.0, -25.0), (8.0, -24.0)], 9.0), None);
    assert_eq!(from(&[(0.0, -25.0), (8.0, -9.0)], 99.0), None);
    let own = piece("breakcore");
    let own_page = page("breakcore");
    assert_eq!(own_page.sections.len(), own.score.chart.sections.len());
    let loud = |role: Role| {
        let all = own_page.sections.iter().filter(|s| s.role == role);
        all.map(|s| s.loud).fold(f32::MIN, f32::max)
    };
    assert!(loud(Role::Hard) > loud(Role::Open) + 3.0);
}

fn scratch_lifts(part: usize) {
    use compose::pattern::score::Role;
    use radio::Sheet as _;
    let rate = compose::pattern::lower::RATE;
    let edges = include_str!("edges.txt");
    for (k, line) in edges.lines().enumerate().filter(|(k, _)| k % 6 == part) {
        let mut ids = line.split_whitespace().map(|id| { let (g, n) = id.split_once(':').unwrap(); let genre = GENRES.iter().find(|x| x.replace(' ', "-") == g).unwrap(); Tune { genre, number: n.parse().unwrap() } });
        let (a, b) = (ids.next().unwrap(), ids.next().unwrap());
        let wa = a.write(false, &mut Default::default()).unwrap(); let pa = &wa.sheet;
        let w = b.write(false, &mut Default::default()).unwrap(); let pb = &w.sheet;
        let hard = pa.sections.iter().find(|s| s.role == Role::Hard).unwrap_or(&pa.sections[0]); let bar = 0.5 * (hard.from + hard.to);
        let (db, bars) = pb.lifted(pa, bar).unwrap_or_default();
        let (mut host, engine) = synth::mixer::Host::new(&radio::sound::engine_config(rate)).unwrap();
        let stats = Stats::new(1.0); let start = (wa.song.latency() + (bar * pa.frames_per_bar()) as u64).saturating_sub(4 * u64::from(rate)); let land = 4 * u64::from(rate) / 64 * 64; let fpb = pb.frames_per_bar();
        host.seek_at(&wa.song, EngineFrame(0), SongFrame(start)).unwrap(); let mut landed = false; let zero = land + w.song.latency();
        stats.lifts(radio::lift::Lift { from: land, until: zero + (bars * fpb) as u64, db });
        let (mut feeder, mut tap) = split(Deck::new(engine, stats.clone(), rate, |_| {}), stats.clone(), rate, Arc::new(AtomicBool::new(true)));
        let end = zero as usize + (pb.sections[0].to * fpb) as usize; let until = zero as usize + (bars * fpb) as usize; let mut x: Vec<f32> = Vec::new(); let mut block = [0f32; 2048];
        while x.len() < 2 * end.max(until + rate as usize) { if !landed && stats.frame() + 12_000 > land { host.seek_at(&w.song, EngineFrame(land), SongFrame(0)).unwrap(); stats.duck(land); landed = true; } while feeder.feed() {} tap.fill(&mut block); x.extend(block); host.drain(); }
        let peak = |a: usize, b: usize| 20.0 * x[2 * a..2 * b].iter().fold(1e-9f32, |m, v| m.max(v.abs())).log10();
        let trace = std::mem::take(&mut *radio::lift::TRACE.lock().unwrap()); let sec = |n: u64| (n as f64 - zero as f64) / f64::from(rate);
        // What it loses in a quarter of a second over its own even way down.
        let mut steps: Vec<(f64, f32)> = Vec::new(); let w = rate as u64 / 4;
        for (i, t) in trace.iter().enumerate() { let j = trace[i..].partition_point(|u| u.0 < t.0 + w) + i; let u = trace[j.min(trace.len() - 1)]; let lost = (t.1 - u.2) - (t.3 - u.3).max(0.0); if lost > 0.25 && steps.last().is_none_or(|s| sec(t.0) - s.0 > 0.5) { steps.push((sec(t.0), lost)); } else if let Some(s) = steps.last_mut() && sec(t.0) - s.0 <= 0.5 { s.1 = s.1.max(lost); } }
        println!("TRACE {k} {line} said {db:.2} begins {:.2} steps {}", trace.first().map_or(0.0, |t| t.1), steps.iter().map(|s| format!("{:.1}:{:.2}", s.0, s.1)).collect::<Vec<_>>().join(" "));
        println!("LIFTED {k} {line} {db:.2} {:.1} {:.2} {:.2}", bars * fpb / f64::from(rate), compose::pattern::measure::loudness(&x, rate as f32, 240.0, (zero as f64 / f64::from(rate), end as f64 / f64::from(rate))), peak(zero as usize, until.max(end)));
    }
    panic!("shown");
}
#[test] fn trace_lift_0() { scratch_lifts(0); }
#[test] fn trace_lift_1() { scratch_lifts(1); }
#[test] fn trace_lift_2() { scratch_lifts(2); }
#[test] fn trace_lift_3() { scratch_lifts(3); }
#[test] fn trace_lift_4() { scratch_lifts(4); }
#[test] fn trace_lift_5() { scratch_lifts(5); }
