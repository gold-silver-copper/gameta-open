//! Playback, song identity and visual layout laws.

use crate::genre::{Genre, Selection, Tune};
use crate::view::tracker::Shows;
use crate::view::{Act, Ask, Layout, View};
use compose::pattern::lower::Tapes;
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

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|v| f64::from(*v) * f64::from(*v)).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

/// A command line as the shell splits it (single quotes keep a space).
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let (mut word, mut quoted, mut any) = (String::new(), false, false);
    for c in line.chars() {
        match c {
            '\'' => (quoted, any) = (!quoted, true),
            ' ' if !quoted => {
                if any {
                    out.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => {
                word.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(word);
    }
    out
}

/// The song a command line asks for, as the program reads it.
fn asked_for(line: &str) -> Tune {
    let mut args = words(line);
    let seed = match args.iter().position(|a| a == "--seed") {
        Some(k) => {
            let seed = args.remove(k + 1).parse().unwrap();
            args.remove(k);
            seed
        }
        None => 1,
    };
    let asked = crate::parse(&args).unwrap();
    asked.selection.tune(seed)
}

#[test]
fn the_audio_paths_allocate_nothing_and_stay_in_range() {
    let rate = compose::pattern::lower::RATE;
    let (mut host, engine) = synth::mixer::Host::new(&radio::sound::engine_config(rate)).unwrap();
    let stats = Stats::new(0.8);
    let deck = Deck::new(engine, stats.clone(), rate, |f| {
        crate::scope::MASTER.hear(f.iter().copied())
    });
    let (mut feeder, mut tap) = split(deck, stats.clone(), rate, Arc::new(AtomicBool::new(true)));
    let tune = Selection::Genre(Genre::Thall).tune(3);
    let first = tune.write(true, &mut Tapes::default()).unwrap();
    let changed = Selection::Genre(Genre::Thall)
        .tune(4)
        .write(true, &mut Tapes::default())
        .unwrap();
    host.seek_at(&first.song, EngineFrame(0), SongFrame(0))
        .unwrap();
    let bar = first.sheet.frames_per_bar() as u64;
    host.seek_at(&changed.song, EngineFrame(2 * bar), SongFrame(0))
        .unwrap();
    stats.duck(2 * bar);
    let mut out = vec![0.0f32; 2 * 512];
    let before = assert_no_alloc::violation_count();
    let mut heard = 0.0f64;
    let mut sought = false;
    while stats.frame() < 4 * bar {
        if !sought && stats.frame() > 3 * bar {
            host.drain();
            host.seek_at(&first.song, EngineFrame(stats.frame() + 4096), SongFrame(0))
                .unwrap();
            stats.duck(stats.frame() + 4096);
            sought = true;
        }
        // (The sizes devices ask for, an odd one among them.)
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
    assert!(stats.heard() <= stats.frame());
    // Paused and faded out, the engine's clock and the playhead stand
    // still, however long the padding plays.
    stats.paused.store(true, Ordering::Relaxed);
    let mut pad = || {
        for _ in 0..64 {
            while feeder.feed() {}
            tap.fill(&mut out);
        }
        (stats.frame(), stats.heard())
    };
    let still = pad();
    assert_eq!(pad(), still);
}

/// The printed genre and number replay the same score and sound in one run.
#[test]
fn a_song_s_value_plays_it_again() {
    for choice in Selection::all() {
        let tune = choice.tune(3);
        let args = tune.to_string();
        assert_eq!(asked_for(&args), tune, "{args}");
    }
    let tune = asked_for("--genre thall --seed 5");
    let play = |tune: Tune| {
        let w = tune.write(false, &mut Tapes::default()).unwrap();
        let text = crate::text::score(tune, &w.sheet);
        let sound =
            synth::mixer::render(&w.song, 2 * compose::pattern::lower::RATE as usize, 2).unwrap();
        (text, sound)
    };
    let (a, b) = (play(tune), play(asked_for(&tune.to_string())));
    assert!(rms(&a.1) > 1e-4, "the song is heard");
    assert!(a.1.iter().all(|x| x.is_finite()));
    assert!(a.1 == b.1, "the value plays the song again");
    assert_eq!(a.0, b.0, "and writes the same score");
    assert!(a.0.contains(&format!("again: {} {tune}", crate::NAME)));
}

#[test]
fn the_command_line_takes_one_job_and_says_what_is_wrong() {
    let parse = |line: &str| crate::parse(&words(line));
    let asked = parse("--genre thall --export out.wav --seconds 4").unwrap();
    assert_eq!(asked.selection, Selection::Genre(Genre::Thall));
    assert_eq!(asked.job, crate::Job::Export("out.wav".into()));
    assert_eq!(asked.seconds, Some(4.0));
    let shot = parse("--screenshot a.png --view decks --at 12.5 --size 800x600 --scale 2").unwrap();
    assert_eq!(shot.job, crate::Job::Screenshot("a.png".into()));
    assert_eq!(shot.view, Some(Layout::Decks));
    assert_eq!((shot.at, shot.size, shot.scale), (12.5, [800, 600], 2.0));
    let shots = parse("--screenshots shots --at 5").unwrap();
    assert_eq!(shots.job, crate::Job::Screenshots("shots".into()));
    assert!(parse("--view nope").is_err());
    for bad in [
        "--genre polka",
        "--score a.txt --export b.wav",
        "--score a.txt --seconds 3",
        "--size 0x10 --screenshot a.png",
        "--set novalue",
        "--frobnicate",
    ] {
        assert!(parse(bad).is_err(), "{bad}");
    }
    for layout in Layout::ALL {
        assert_eq!(Layout::parse(layout.word()), Some(layout));
    }
}

/// A view of `genre`'s song at `seed`, part of the way in.
fn view_of(genre: Genre, seed: u64) -> View {
    let tune = Selection::Genre(genre).tune(seed);
    let w = tune.write(false, &mut Tapes::default()).unwrap();
    let mut view = View::new(Selection::Genre(genre), Arc::new(w.sheet));
    view.bar = view.sheet.bars * 0.4;
    view
}

fn drawn(view: &mut View, [w, h]: [u16; 2]) -> tui::ratatui::buffer::Buffer {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    terminal.draw(|f| view.draw(f)).unwrap();
    terminal.backend().buffer().clone()
}

fn non_blank_cells(buf: &tui::ratatui::buffer::Buffer, r: Rect) -> usize {
    let mut n = 0;
    for y in r.y..r.bottom() {
        for x in r.x..r.right() {
            if let Some(cell) = buf.cell((x, y))
                && !cell.symbol().trim().is_empty()
            {
                n += 1;
            }
        }
    }
    n
}

fn has_shapes_in(paint: &gpu::Paint, pr: gpu::Rect) -> bool {
    paint.marks.iter().any(|m| {
        m.corners().any(|[x, y]| {
            x >= pr.x - 1.0 && x <= pr.x + pr.w + 1.0 && y >= pr.y - 1.0 && y <= pr.y + pr.h + 1.0
        })
    })
}

/// Taking the row and asking for it on the command line agree.
#[test]
fn the_list_offers_every_genre_and_any() {
    let mut view = view_of(Genre::Thall, 3);
    view.layout = Layout::Decks;
    view.tab = crate::view::Tab::Voices;
    view.key(KeyCode::Char('c'), false);
    drawn(&mut view, [140, 44]);
    let options: Vec<_> = view
        .hits()
        .iter()
        .filter_map(|(_, act)| match act {
            Act::Pick(selection) => Some(*selection),
            _ => None,
        })
        .collect();
    assert_eq!(options, Selection::all().collect::<Vec<_>>());
    view.key(KeyCode::Down, false);
    assert!(view.asked.is_empty());
    view.key(KeyCode::Enter, false);
    assert!(matches!(
        view.asked.pop(),
        Some(Ask::Genre(Selection::Genre(Genre::Dubstep)))
    ));
    assert_eq!(view.layout, Layout::Decks);
    assert_eq!(view.tab, crate::view::Tab::Voices);
    assert_eq!(view.sheet.seed, 3, "the screen still shows the song heard");
}

#[test]
fn the_old_music_controls_make_no_requests() {
    let mut view = View::new(Selection::Any, Arc::default());
    for c in [
        'p', 'r', 's', '0', '1', '9', 'm', 'b', ',', '.', 'k', 'x', 'd', 'e', '[', ']', ';', '\'',
    ] {
        view.key(KeyCode::Char(c), false);
    }
    assert!(view.asked.is_empty());
    view.key(KeyCode::Char('n'), false);
    assert!(matches!(view.asked.as_slice(), [Ask::Next]));
}

/// Every layout lays out every genre's song, wide and at the least size:
/// the tracker's middle row is the step playing; the big layout draws every tape; every shape drawn
/// in pixels is finite.
#[test]
fn every_layout_lays_out_every_genre() {
    for genre in Genre::ALL {
        let mut view = view_of(*genre, 7);
        for size in [crate::view::LEAST, [200, 60]] {
            for layout in Layout::ALL {
                view.layout = layout;
                view.listen(0.016);
                drawn(&mut view, size);
                let screen = Rect::new(0, 0, size[0], size[1]);
                for (at, _) in view.hits() {
                    assert!(
                        screen.intersection(*at) == *at,
                        "{layout:?}: a place off the screen"
                    );
                }
                let whole = gpu::Rect::new(
                    0.0,
                    0.0,
                    f32::from(size[0]) * 8.0,
                    f32::from(size[1]) * 16.0,
                );
                let px = |r: Rect| {
                    let (x, y) = (f32::from(r.x) * 8.0, f32::from(r.y) * 16.0);
                    gpu::Rect::new(x, y, f32::from(r.width) * 8.0, f32::from(r.height) * 16.0)
                };
                let mut paint = gpu::Paint::new(whole, 1.0);
                view.under(&px, &mut paint);
                view.over(&px, &mut paint);
                assert!(!paint.marks.is_empty(), "{layout:?} draws shapes");
                let finite = paint.marks.iter().flat_map(|m| m.corners());
                assert!(finite.flatten().all(f32::is_finite), "{layout:?}");
                match layout {
                    Layout::Tracker => {
                        let grid = view.tracker_grid().unwrap();
                        assert_eq!(grid.row_of(view.step_now()), Some(grid.middle()));
                        // Rows are the sixteenths in order, a row each.
                        let steps: Vec<u32> = grid.steps.iter().flatten().copied().collect();
                        assert!(steps.windows(2).all(|w| w[1] == w[0] + 1));
                        let decks = grid
                            .cols
                            .iter()
                            .filter(|c| matches!(c.shows, Shows::Deck(_)));
                        if size[0] >= 200 {
                            assert_eq!(decks.count(), view.sheet.tapes.len());
                        }
                    }
                    Layout::Decks => {
                        let tapes = view.tapes_laid();
                        assert_eq!(tapes.len(), view.sheet.tapes.len(), "{size:?}");
                        for (d, wave) in tapes {
                            assert!(wave.width > 0 && wave.height > 0, "tape {d}");
                        }
                        let decks = view.decks_laid();
                        assert!(
                            !decks.is_empty(),
                            "{} {size:?}: decks must draw lanes",
                            genre.name()
                        );
                        for wave in decks {
                            assert!(
                                wave.width > 0 && wave.height > 0,
                                "{} {size:?}",
                                genre.name()
                            );
                        }
                    }
                    Layout::Cockpit => {}
                }
            }
        }
        // Tab goes round every layout and comes back.
        let start = (view.layout, view.tab);
        let mut seen = Vec::new();
        for _ in 0..12 {
            view.key(KeyCode::Tab, false);
            drawn(&mut view, [200, 60]);
            if !seen.contains(&view.layout) {
                seen.push(view.layout);
            }
            if (view.layout, view.tab) == start {
                break;
            }
        }
        assert_eq!(seen.len(), Layout::ALL.len());
    }
}

/// Law: over every genre × every layout × multiple window sizes (narrow,
/// wide-short, standard, large), the exact same set of panels is laid out at
/// the exact same rectangles regardless of genre, and every active panel
/// draws non-blank content (and shapes where it paints) for every genre.
#[test]
fn every_genre_lays_out_the_same_panels_with_content() {
    let views: Vec<(Genre, View)> = Genre::ALL.iter().map(|&g| (g, view_of(g, 3))).collect();
    let sizes = [crate::view::LEAST, [130, 34], [160, 48], [200, 60]];
    for size in sizes {
        let whole = gpu::Rect::new(
            0.0,
            0.0,
            f32::from(size[0]) * 8.0,
            f32::from(size[1]) * 16.0,
        );
        let px = |r: Rect| {
            let (x, y) = (f32::from(r.x) * 8.0, f32::from(r.y) * 16.0);
            gpu::Rect::new(x, y, f32::from(r.width) * 8.0, f32::from(r.height) * 16.0)
        };
        for layout in Layout::ALL {
            let tabs: &[crate::view::Tab] = match (layout, size[0] < 120) {
                (Layout::Cockpit, true) => &crate::view::Tab::ALL,
                (Layout::Cockpit, false) => &[crate::view::Tab::Script, crate::view::Tab::Voices],
                _ => &[crate::view::Tab::Script],
            };
            for &tab in tabs {
                let mut baseline: Option<(Genre, crate::view::Panels)> = None;
                for (genre, orig) in &views {
                    let mut view = View::new(orig.selection, Arc::clone(&orig.sheet));
                    view.bar = orig.bar;
                    view.layout = layout;
                    view.tab = tab;
                    view.listen(0.016);
                    let buf = drawn(&mut view, size);
                    let panels = view.panels().clone();
                    match &baseline {
                        None => baseline = Some((*genre, panels.clone())),
                        Some((first, want)) => assert_eq!(
                            &panels,
                            want,
                            "{layout:?} {tab:?} {size:?}: {} panels differ from {}",
                            genre.name(),
                            first.name(),
                        ),
                    }
                    let mut paint = gpu::Paint::new(whole, 1.0);
                    view.under(&px, &mut paint);
                    view.over(&px, &mut paint);

                    // Top/bottom chrome must be non-blank for every genre.
                    for (label, rect) in [
                        ("head", panels.head),
                        ("form", panels.form),
                        ("tabs", panels.tabs),
                        ("foot", panels.foot),
                        ("controls", panels.controls),
                    ] {
                        assert!(
                            non_blank_cells(&buf, rect) > 0,
                            "{} {layout:?} {tab:?} {size:?}: {label} is blank",
                            genre.name()
                        );
                    }
                    if panels.why.height > 0 {
                        assert!(
                            non_blank_cells(&buf, panels.why) > 0,
                            "{} {layout:?} {tab:?} {size:?}: why strip is blank",
                            genre.name()
                        );
                    }
                    assert!(
                        has_shapes_in(&paint, px(panels.form)),
                        "{} {layout:?} {size:?}: form drew no shapes",
                        genre.name()
                    );

                    // Every active main panel must draw non-blank content and shapes.
                    if let Some(decks_r) = panels.decks {
                        assert!(
                            non_blank_cells(&buf, decks_r) > 0,
                            "{} {layout:?} {tab:?} {size:?}: decks panel is blank",
                            genre.name()
                        );
                        let laid = view.decks_laid();
                        assert!(
                            !laid.is_empty(),
                            "{} {layout:?} {tab:?} {size:?}: no deck lanes laid",
                            genre.name()
                        );
                        for w in laid {
                            assert!(
                                decks_r.intersection(w) == w && w.width > 0 && w.height > 0,
                                "{} {layout:?} {size:?}: deck lane {w:?} outside {decks_r:?}",
                                genre.name()
                            );
                        }
                        assert!(
                            has_shapes_in(&paint, px(decks_r)),
                            "{} {layout:?} {size:?}: decks drew no shapes",
                            genre.name()
                        );
                    }
                    if let Some(script_r) = panels.script {
                        assert!(
                            non_blank_cells(&buf, script_r) > 0,
                            "{} {layout:?} {tab:?} {size:?}: script panel is blank",
                            genre.name()
                        );
                        assert!(
                            has_shapes_in(&paint, px(script_r)),
                            "{} {layout:?} {size:?}: script drew no shapes",
                            genre.name()
                        );
                    }
                    if let Some(voices_r) = panels.voices {
                        assert!(
                            non_blank_cells(&buf, voices_r) > 0,
                            "{} {layout:?} {tab:?} {size:?}: voices panel is blank",
                            genre.name()
                        );
                        assert!(
                            has_shapes_in(&paint, px(voices_r)),
                            "{} {layout:?} {size:?}: voices drew no shapes",
                            genre.name()
                        );
                    }
                    if let Some(tracker_r) = panels.tracker {
                        assert!(
                            non_blank_cells(&buf, tracker_r) > 0,
                            "{} {layout:?} {size:?}: tracker panel is blank",
                            genre.name()
                        );
                        assert!(
                            has_shapes_in(&paint, px(tracker_r)),
                            "{} {layout:?} {size:?}: tracker drew no shapes",
                            genre.name()
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn derived_chords_are_valid_symbols() {
    const ROOTS: [&str; 12] = [
        "C#", "D#", "F#", "G#", "A#", "C", "D", "E", "F", "G", "A", "B",
    ];
    const SUFFIXES: [&str; 8] = ["", "m", "5", "7", "m7", "maj7", "dim", "sus4"];
    let valid = |s: &str| {
        if s.is_empty() {
            return true;
        }
        if s.contains(' ') || s.contains('?') {
            return false;
        }
        let Some(rest) = ROOTS.iter().find_map(|r| s.strip_prefix(r)) else {
            return false;
        };
        SUFFIXES.contains(&rest)
    };
    let mut saw_derived_chord = false;
    for &genre in Genre::ALL {
        for seed in 1..=5u64 {
            let tune = Selection::Genre(genre).tune(seed);
            let w = tune.write(false, &mut Tapes::default()).unwrap();
            let derived = crate::genre::derived_chords(&w.sheet.parts, w.sheet.bars, w.sheet.key);
            for (bar, chord) in derived.iter().enumerate() {
                assert!(
                    valid(chord),
                    "{} seed {seed} bar {}: invalid derived chord {chord:?}",
                    genre.name(),
                    bar + 1
                );
                if !chord.is_empty() {
                    saw_derived_chord = true;
                }
            }
            if w.sheet.tapes.is_empty() {
                assert_eq!(w.sheet.chords, derived, "{} seed {seed}", genre.name());
            }
        }
    }
    assert!(
        saw_derived_chord,
        "at least one tapeless genre with polyphonic harmony must derive a chord symbol"
    );
}

#[test]
fn all_seven_genres_have_reproducible_names_and_any_spans_them() {
    assert_eq!(Genre::ALL.len(), 7);
    for choice in Selection::all() {
        assert_eq!(Selection::named(choice.name()), Some(choice));
        assert_eq!(
            Selection::named(&choice.name().replace(' ', "-")),
            Some(choice)
        );
    }
    for &genre in Genre::ALL {
        assert!((0..100).any(|seed| Selection::Any.tune(seed).genre == genre));
    }
}

#[test]
fn the_radio_walk_distinguishes_fixed_styles_and_any_genres() {
    for selection in Selection::all() {
        for seed in 0..20 {
            let here = radio::route::Station::at(selection, seed);
            let next = here.next(None, None).tune;
            let prior = here.tune;
            if selection == Selection::Any {
                assert_ne!(prior.genre, next.genre);
            } else {
                assert_eq!(prior.genre, next.genre);
                assert_ne!(
                    prior.genre.variation(prior.seed),
                    next.genre.variation(next.seed)
                );
            }
        }
    }
}
