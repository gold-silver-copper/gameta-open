//! The page follows those who sound: somebody sounding is always in sight,
//! and the scroll that sees to it is calm.

use crate::band::{Selection, Tune};
use crate::page::Page;
use crate::view::{Row, View};
use compose::vau::GENRES;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tui::ratatui::Terminal;
use tui::ratatui::backend::TestBackend;

const FPS: usize = 20;
/// The longest that nobody sounding may be in sight (seconds).
const UNSEEN: f64 = 0.25;
/// A move of the scroll taken back within this is a nervous one (seconds).
const CALM: f64 = 1.0;
/// The longest that a scene may play before it is in sight (seconds): the rest after
/// a move, and a longer one before a journey.
const LATE: f64 = 3.5;
/// (Fewer lines than this are not a move: rows open and fold away.)
const MOVE: i64 = 4;

/// So many songs of every style, the first from 58000.
fn songs(each: usize) -> Vec<(&'static str, String, u64)> {
    let mut out = Vec::new();
    for genre in GENRES {
        let mut styles = BTreeMap::new();
        for n in 58_000..58_200 {
            if let Some(style) = compose::vau::style(genre, n) {
                let of: &mut Vec<u64> = styles.entry(style).or_default();
                if of.len() < each {
                    of.push(n);
                }
            }
        }
        assert!(!styles.is_empty(), "{genre} has no styles");
        for (style, of) in styles {
            out.extend(of.into_iter().map(|n| (genre, style.clone(), n)));
        }
    }
    out
}

fn page_of(genre: &'static str, number: u64) -> Page {
    let piece = compose::vau::piece(genre, number).unwrap();
    Page::of(Tune { genre, number }, &piece)
}

/// What a listener saw of a song.
#[derive(Default)]
struct Seen {
    /// Seconds with somebody sounding and nobody in sight, the longest run of
    /// them and the bar it ended at.
    unseen: f64,
    longest: (f64, f64),
    /// Seconds with any player sounding out of sight.
    missed: f64,
    /// When the scroll turned back on a move just made (bars), and all moves.
    nervous: Vec<f64>,
    moves: usize,
}

/// The line of the page a row belongs to.
fn line(view: &View, row: Row) -> i64 {
    let line = match row {
        Row::Line(l) => Some(l),
        Row::Shift(k, _) => view.shifts().get(k as usize).map(|s| s.start.line),
        Row::Phrase(p, _) => (view.page.phrases.get(p as usize))
            .and_then(|p| p.page_span)
            .map(|span| span.0),
        Row::Rule => None,
    };
    line.map_or(0, i64::from)
}

/// The rows that scroll, as far as they are on the screen.
fn on_screen(view: &View) -> Vec<Row> {
    let height = usize::from(view.body.height - view.pinned_height());
    let rows = view.rows().iter().skip(view.top());
    rows.take(height).copied().collect()
}

/// How far the text went up, where the row held on to is gone (up among the
/// pinned ones, or folded): what most of the rows seen both times did, or, if
/// none was, as far as from the line on top then to the one now.
fn moved(view: &View, (was, above): (&[Row], u16), now: &[Row]) -> i64 {
    let above = i64::from(above) - i64::from(view.pinned_height());
    let mut by: Vec<i64> = (was.iter().enumerate())
        .filter_map(|(a, row)| Some(a as i64 - now.iter().position(|r| r == row)? as i64))
        .collect();
    by.sort_unstable();
    let tops = || Some(line(view, *now.first()?) - line(view, *was.first()?));
    let middle = by.get(by.len() / 2).copied();
    middle.or_else(tops).unwrap_or(0) + above
}

/// Listens to the song `heard` while the screen shows `shown` at the bar
/// `at` says (the same song, unless a fault is planted), at real speed.
fn listen(heard: &Page, shown: Arc<Page>, unfolded: bool, at: impl Fn(f64) -> f64) -> Seen {
    let dt = 1.0 / FPS as f64;
    let bar_secs = heard.seconds() / heard.bars;
    let mut view = View::new(Selection::Any, shown);
    view.unfolded = unfolded;
    let mut terminal = Terminal::new(TestBackend::new(106, 36)).unwrap();
    terminal.draw(|f| view.draw(f)).unwrap();
    let (mut out, mut run) = (Seen::default(), 0.0);
    // The row the scroll held on to and where it stood, how far it has gone
    // since the last move, and that move: when, and which way. (Rows that open
    // or fold beside it are no move; how often they may is a law of its own.)
    let (mut was, mut seen) = (view.holds(), (on_screen(&view), view.pinned_height()));
    let mut gone = 0;
    let mut last: Option<(f64, i64)> = None;
    for k in 0..(heard.seconds() * FPS as f64) as usize {
        let secs = k as f64 * dt;
        let bar = secs / bar_secs;
        view.bar = at(bar);
        view.listen(dt as f32);
        terminal.draw(|f| view.draw(f)).unwrap();
        if let Some((row, stood)) = was {
            gone += view.stands(row).map_or_else(
                || moved(&view, (&seen.0, seen.1), &on_screen(&view)),
                |stands| stood - stands,
            );
        }
        (was, seen) = (view.holds(), (on_screen(&view), view.pinned_height()));
        if gone.abs() >= MOVE {
            if last.is_some_and(|(when, way)| way != gone.signum() && secs - when < CALM) {
                out.nervous.push(bar);
            }
            last = Some((secs, gone.signum()));
            out.moves += 1;
            gone = 0;
        }
        let sounding =
            |b: &&crate::page::Beat| b.at <= bar && bar < b.at + f64::from(b.len).max(0.125);
        let mut players: Vec<u8> = heard.beats.iter().filter(sounding).map(|b| b.ink).collect();
        players.sort_unstable();
        players.dedup();
        let in_sight = |k: &&u8| matches!(view.places().get(usize::from(**k)), Some(Some(_)));
        let n = players.iter().filter(in_sight).count();
        out.missed += if n < players.len() { dt } else { 0.0 };
        if n == 0 && !players.is_empty() {
            run += dt;
            out.unseen += dt;
            if run > out.longest.0 {
                out.longest = (run, bar);
            }
        } else {
            run = 0.0;
        }
    }
    out
}

#[test]
fn somebody_sounding_is_always_in_sight_and_the_scroll_is_calm() {
    let mut songs = songs(3);
    // (Its snarl asks alone out of a seam, more than a window from where it is lit.)
    songs.push(("dubstep", "tearout".into(), 58_013));
    let next = AtomicUsize::new(0);
    let faults = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some((genre, style, n)) = songs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let page = Arc::new(page_of(genre, *n));
                    for unfolded in [false, true] {
                        let s = listen(&page, page.clone(), unfolded, |bar| bar);
                        let said = format!(
                            "{genre} {style} {n}{}: nobody in sight {:.2} s, longest {:.2} s to bar {:.1}; somebody out of sight {:.1} s of {:.0}; {} moves, turned back at once at bars {:.1?}",
                            if unfolded { " unfolded" } else { "" },
                            s.unseen, s.longest.0, s.longest.1, s.missed, page.seconds(), s.moves, s.nervous,
                        );
                        println!("FOLLOWED {said}");
                        if s.longest.0 > UNSEEN + 1e-6 || !s.nervous.is_empty() {
                            faults.lock().unwrap().push(said);
                        }
                    }
                }
            });
        }
    });
    let faults = faults.into_inner().unwrap();
    assert!(
        faults.is_empty(),
        "{}:\n{}",
        faults.len(),
        faults.join("\n")
    );
}

/// The two faults the law is there for, planted: a page that learns two bars
/// late who sounds, and a screen thrown to and fro between two scenes.
#[test]
fn a_page_that_lags_and_a_restless_one_are_caught() {
    let (mut late, mut restless) = (0, 0);
    for genre in GENRES {
        let page = Arc::new(page_of(genre, 58_000));
        let s = listen(&page, page.clone(), false, |bar| bar - 2.0);
        late += usize::from(s.longest.0 > UNSEEN);
        let half = page.bars / 2.0;
        let bar_secs = page.seconds() / page.bars;
        let s = listen(&page, page.clone(), false, |bar| {
            let odd = (bar * bar_secs / 0.7) as usize % 2 == 1;
            if odd { (bar + half) % page.bars } else { bar }
        });
        restless += usize::from(!s.nervous.is_empty());
    }
    println!("{late} late and {restless} restless of {}", GENRES.len());
    assert!(late > GENRES.len() / 2, "late pages found: {late}");
    assert!(
        restless > GENRES.len() / 2,
        "restless ones found: {restless}"
    );
}

/// What a rewriting leaves as it was goes on sounding from its first place on
/// the page: whoever sounds there is lit in the version that stands there now,
/// as long as that still says it.
#[test]
fn what_a_rewriting_leaves_alone_stays_lit() {
    let mut asked = 0;
    for (genre, style, n) in songs(1) {
        let page = page_of(genre, n);
        let says = |rows: &[Vec<char>]| {
            let all: Vec<String> = rows.iter().map(|r| r.iter().collect()).collect();
            all.join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        for l in page.lits.iter().filter(|l| l.ink.is_some()) {
            let Some(Some(p)) = page.line_phrase.get(l.start.line as usize) else {
                continue;
            };
            let phrase = &page.phrases[*p as usize];
            // (In the middle of its sounding: which version stands there?)
            let at = (l.from + l.to) / 2.0;
            let ver = phrase
                .versions
                .iter()
                .rposition(|v| v.from <= at)
                .unwrap_or(0);
            let version = &phrase.versions[ver];
            let own = &page.lines[l.start.line as usize].chars;
            if ver == 0 || l.start.line != l.end.line || version.anim_start > l.from {
                continue;
            }
            let said = says(&[own[l.start.col as usize..=l.end.col as usize].to_vec()]);
            if !says(&version.rows).contains(&said) {
                continue;
            }
            asked += 1;
            let lit = |o: &crate::page::Lit| o.ink == l.ink && o.from <= at && at < o.to;
            assert!(
                version.lits.iter().any(lit),
                "{genre} {style} {n}, bar {at:.1}: {said} sounds in the dark"
            );
        }
    }
    println!("{asked} asked");
    assert!(
        asked > 0,
        "no rewriting leaves anything alone that sounds on"
    );
}

/// While a phrase grows, all below it glides down to its new place, and the
/// light behind a player's line goes with its letters.
#[test]
fn light_glides_with_its_letters() {
    use tui::ratatui::layout::Rect;
    let cell = (window::font::ADVANCE as f32, window::font::LINE as f32);
    let pixels = |r: Rect| {
        let [x, y, w, h] = [r.x, r.y, r.width, r.height].map(f32::from);
        gpu::Rect::new(x * cell.0, y * cell.1, w * cell.0, h * cell.1)
    };
    let mut asked = 0;
    for (genre, style, n) in songs(1) {
        let page = Arc::new(page_of(genre, n));
        let mut view = View::new(Selection::Any, page.clone());
        view.player_levels = vec![1.0; page.players.len()];
        let versions = page.phrases.iter().flat_map(|p| &p.versions);
        for v in versions.filter(|v| v.anim_end > v.anim_start) {
            view.bar = v.anim_start + 0.15 * (v.anim_end - v.anim_start);
            view.listen(0.0);
            let mut terminal = Terminal::new(TestBackend::new(106, 36)).unwrap();
            terminal.draw(|f| view.draw(f)).unwrap();
            let area = pixels(Rect::new(0, 0, 106, 36));
            let mut below = gpu::Paint::new(area, 1.0);
            view.under(&pixels, &mut below);
            // (The first marks are the players' lines, two triangles each: from
            // which column and at which row they are painted.)
            let places: Vec<_> = view.places().iter().flatten().copied().collect();
            let painted: Vec<[f32; 2]> = (below.marks.iter().take(2 * places.len()))
                .map(|mark| {
                    let least = |k: usize| {
                        let at = mark.corners().map(|c| c[k]);
                        at.fold(f32::INFINITY, f32::min)
                    };
                    [least(0) / cell.0, least(1) / cell.1]
                })
                .collect();
            for (y, from, _) in places {
                let off = view.nudge(from, y)[1] as f32 / 88.0;
                if off.abs() < 0.7 {
                    continue;
                }
                let letters = [f32::from(from), f32::from(y) + off];
                let near = |p: &[f32; 2]| {
                    (p[0] - letters[0]).abs() < 0.5 && (p[1] - letters[1]).abs() < 0.35
                };
                assert!(
                    painted.iter().any(near),
                    "{genre} {style} {n}, bar {:.2}: letters at {letters:?}, light at {painted:?}",
                    view.bar
                );
                asked += 1;
            }
        }
    }
    println!("{asked} asked");
    assert!(asked > 0, "no line glides while it sounds");
}

/// A phrase that sounds is on the page, pinned or among the rows that scroll, however
/// often it was written over before it is first played as it stands in the song. (The
/// fault: its lines come when their own text sounds, as they did.)
#[test]
fn a_phrase_that_sounds_is_on_the_page() {
    let songs = songs(1);
    let gone = |page: Arc<Page>| -> Vec<(usize, f64)> {
        let bar_secs = page.seconds() / page.bars;
        let mut view = View::new(Selection::Any, page.clone());
        let mut terminal = Terminal::new(TestBackend::new(106, 36)).unwrap();
        let mut out = Vec::new();
        // (Four times a second: what comes is a bar early.)
        for k in 0..(page.seconds() * 4.0) as usize {
            view.bar = k as f64 / 4.0 / bar_secs;
            view.listen(0.25);
            terminal.draw(|f| view.draw(f)).unwrap();
            let there = |p: usize| {
                let is = |r: &Row| matches!(*r, Row::Phrase(q, _) if q as usize == p);
                view.pinned().iter().chain(view.rows()).any(is)
            };
            for (p, phrase) in page.phrases.iter().enumerate() {
                let sounds = |l: &crate::page::Lit| l.from <= view.bar && view.bar < l.to;
                let heard = phrase.versions.iter().rposition(|v| v.from <= view.bar);
                let heard = heard.and_then(|v| phrase.versions.get(v));
                if heard.is_some_and(|v| !v.rows.is_empty() && v.lits.iter().any(sounds))
                    && !there(p)
                {
                    out.push((p, view.bar));
                }
            }
        }
        out
    };
    let (mut wrong, mut caught) = (Vec::new(), 0);
    let war = ("breakcore", "war".to_owned(), 58_026);
    for (genre, style, n) in songs.into_iter().chain([war]) {
        let page = page_of(genre, n);
        if let Some((p, bar)) = gone(Arc::new(page.clone())).first() {
            wrong.push(format!("{genre} {style} {n}: phrase {p} at bar {bar:.1}"));
        }
        // (As they were laid by the song's own text alone.)
        let mut late = page;
        let mut own = vec![f64::MAX; late.lines.len()];
        for lit in &late.lits {
            for l in lit.start.line..=lit.end.line {
                let own = &mut own[l as usize];
                *own = own.min(lit.from);
            }
        }
        for (a, b) in late
            .phrases
            .iter()
            .filter_map(|p| p.page_span)
            .collect::<Vec<_>>()
        {
            for l in a..=b {
                late.lines[l as usize].laid = own[l as usize];
            }
        }
        caught += usize::from(n == 58_026 && !gone(Arc::new(late)).is_empty());
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(caught > 0, "the fault was not seen");
}

/// How long the scene that plays was out of sight from where it began, the longest
/// of the song's, and the bar that one began at: on a screen of so many `rows` that
/// shows the bar `at` says.
fn latest_scene(page: &Arc<Page>, rows: u16, at: impl Fn(f64) -> f64) -> (f64, f64) {
    let dt = 1.0 / FPS as f64;
    let bar_secs = page.seconds() / page.bars;
    let mut view = View::new(Selection::Any, page.clone());
    let mut terminal = Terminal::new(TestBackend::new(106, rows)).unwrap();
    terminal.draw(|f| view.draw(f)).unwrap();
    let (mut out, mut scene, mut seen) = ((0.0, 0.0), 0.0, true);
    for k in 0..(page.seconds() * FPS as f64) as usize {
        let bar = k as f64 * dt / bar_secs;
        view.bar = at(bar);
        view.listen(dt as f32);
        terminal.draw(|f| view.draw(f)).unwrap();
        let of = page.sections.iter().find(|s| (s.from..s.to).contains(&bar));
        if let Some(of) = of.filter(|s| s.from != scene) {
            (scene, seen) = (of.from, false);
        }
        let height = usize::from(view.body.height - view.pinned_height());
        let shown = view.top()..view.top() + height;
        // (With none among the rows that scroll it is pinned, and always there. Of one
        // longer than the window any part will do.)
        seen |= view.focus(bar).is_none_or(|(head, last)| {
            shown.contains(&head) || (last - head >= height && (head..=last).contains(&shown.start))
        });
        let late = (bar - scene) * bar_secs;
        if !seen && late > out.0 {
            out = (late, scene);
        }
    }
    out
}

/// A scene is in sight soon after it begins, in a high window and in a low one. (A
/// rise that rewrites its beat to the end was over before the page went there. The
/// fault: a page that learns four seconds late what plays.)
#[test]
fn a_scene_is_in_sight_soon_after_it_begins() {
    scenes_are_in_sight(36);
}

#[test]
fn a_scene_is_in_sight_soon_in_a_low_window_too() {
    scenes_are_in_sight(31);
}

fn scenes_are_in_sight(rows: u16) {
    let songs = songs(3);
    let next = AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some((genre, style, n)) = songs.get(next.fetch_add(1, Ordering::Relaxed))
                {
                    let page = Arc::new(page_of(genre, *n));
                    let (late, bar) = latest_scene(&page, rows, |bar| bar);
                    if late > LATE {
                        wrong.lock().unwrap().push(format!(
                            "{genre} {style} {n}, {rows} rows: {late:.1} s at bar {bar:.1}"
                        ));
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{}: {wrong:#?}", wrong.len());
    let mut caught = 0;
    for genre in GENRES {
        let page = Arc::new(page_of(genre, 58_000));
        let lag = 4.0 * page.bars / page.seconds();
        caught += usize::from(latest_scene(&page, rows, |bar| (bar - lag).max(0.0)).0 > LATE);
    }
    println!("{caught} late of {}", GENRES.len());
    assert!(caught > GENRES.len() / 2, "late pages found: {caught}");
}
