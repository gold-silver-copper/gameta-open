//! The app's laws: the audio paths (the producer that renders and the
//! callback that copies) allocate nothing and stay in range through a
//! song landing, a change at a bar and a seek; a song's printed value
//! plays the same song again; every genre and every choice it has is in
//! the list; every layout lays out every genre's song at any size, with
//! the tracker's playing row in its middle and every shape finite.

use crate::genre::{GenreId, Tune};
use crate::sound::{Deck, Stats, split};
use crate::view::pick::Pick;
use crate::view::tracker::Shows;
use crate::view::{Act, Ask, Layout, View};
use pattern::lower::Tapes;
use pattern::settings::{Kind, Value};
use song::{EngineFrame, SongFrame};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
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
fn asked_for(line: &str) -> Box<dyn Tune> {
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
    crate::tune_of(&asked, seed).unwrap()
}

#[test]
fn the_audio_paths_allocate_nothing_and_stay_in_range() {
    let rate = pattern::lower::RATE;
    let (mut host, engine) = mixer::Host::new(&crate::sound::engine_config(rate)).unwrap();
    let stats = Stats::new(0.8);
    let deck = Deck::new(engine, host.words(), stats.clone(), rate);
    let (mut feeder, mut tap) = split(deck, stats.clone(), rate, Arc::new(AtomicBool::new(true)));
    let tune = GenreId::Thall.tune(3);
    let first = tune.write(&[], true, &mut Tapes::default()).unwrap();
    let changed = (tune.redrawn(0))
        .write(&[], true, &mut Tapes::default())
        .unwrap();
    host.seek_at(&first.song, EngineFrame(0), SongFrame(0))
        .unwrap();
    let bar = first.sheet.frames_per_bar() as u64;
    host.continue_at(&changed.song, EngineFrame(2 * bar))
        .unwrap();
    let mut out = vec![0.0f32; 2 * 512];
    let before = assert_no_alloc::violation_count();
    let mut heard = 0.0f64;
    let mut sought = false;
    while stats.frame() < 4 * bar {
        if !sought && stats.frame() > 3 * bar {
            host.drain();
            host.seek_at(&first.song, EngineFrame(stats.frame() + 4096), SongFrame(0))
                .unwrap();
            stats.duck(stats.frame() + 4096, false);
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

/// A song's value, printed (on screen, in the ears log, beside an
/// export) and given back as flags, is the same song: the same identity
/// whatever its takes and settings, and the same sound in this run.
#[test]
fn a_song_s_value_plays_it_again() {
    let mut tunes: Vec<Box<dyn Tune>> = Vec::new();
    for (n, g) in GenreId::ALL.iter().enumerate() {
        let mut t = g.tune(3 + n as u64);
        for k in 0..t.groups().len() {
            for _ in 0..k + 1 {
                t = t.redrawn(k);
            }
        }
        for (k, (spec, _)) in t.fields().into_iter().enumerate() {
            let v = match spec.kind {
                Kind::Number { lo, hi, .. } => Value::Number(lo + (hi - lo) * 0.3712),
                Kind::Choice { names } => Value::Choice(names.len().saturating_sub(1)),
            };
            if let Ok(s) = t.set(k, v) {
                t = s;
            }
        }
        tunes.push(t);
    }
    for t in &tunes {
        let value = t.identity().to_string();
        assert_eq!(asked_for(&value).identity(), t.identity(), "{value}");
    }
    assert_eq!(
        asked_for("").reseeded(4242).identity(),
        asked_for("--seed 4242").identity()
    );
    let t = GenreId::Thall.tune(5).redrawn(0);
    let again = asked_for(&t.identity().to_string());
    let play = |t: &dyn Tune| {
        let w = t.write(&[], false, &mut Tapes::default()).unwrap();
        let text = crate::text::score(t, &w.sheet);
        let sound = mixer::render(&w.song, 2 * pattern::lower::RATE as usize, 2).unwrap();
        (text, sound)
    };
    let (a, b) = (play(t.as_ref()), play(again.as_ref()));
    assert!(rms(&a.1) > 1e-4, "the song is heard");
    assert!(a.1.iter().all(|x| x.is_finite()));
    assert!(a.1 == b.1, "the value plays the song again");
    assert_eq!(a.0, b.0, "and writes the same score");
    assert!(a.0.contains(&format!("again: {} {}", crate::NAME, t.identity())));
}

#[test]
fn the_command_line_takes_one_job_and_says_what_is_wrong() {
    let parse = |line: &str| crate::parse(&words(line));
    let asked = parse("--genre thall --set a=1 --set b=two --export out.wav --seconds 4").unwrap();
    assert_eq!(asked.genre, GenreId::Thall);
    assert_eq!(asked.set.len(), 2);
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
    // A setting no genre has is refused where the song is made, by name.
    let asked = parse("--set nosuchsetting=1").unwrap();
    let Err(why) = crate::tune_of(&asked, 1) else {
        panic!("a setting that is not there was taken");
    };
    assert!(why.contains("nosuchsetting"), "{why}");
    for layout in Layout::ALL {
        assert_eq!(Layout::parse(layout.word()), Some(layout));
    }
}

/// A view of `genre`'s song at `seed`, part of the way in.
fn view_of(genre: GenreId, seed: u64) -> View {
    let tune = genre.tune(seed);
    let w = tune.write(&[], false, &mut Tapes::default()).unwrap();
    let mut view = View::new(tune, Arc::new(w.sheet));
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

/// Each setting offered by the writer can be picked under its own name.
/// Taking the row and asking for it on the command line agree.
#[test]
fn the_picker_and_command_line_agree_on_every_choice() {
    for genre in GenreId::ALL {
        let mut view = view_of(*genre, 3);
        let choices = view.choices();
        let mut seen = GenreId::ALL.len();
        for (k, (spec, _)) in view.tune.fields().iter().enumerate() {
            let Kind::Choice { names } = spec.kind else {
                continue;
            };
            let field = crate::genre::last(spec.path);
            for (i, name) in names.iter().enumerate() {
                let row = choices
                    .iter()
                    .position(|c| c.pick == Pick::Set(k, i))
                    .unwrap();
                assert_eq!((choices[row].group, choices[row].name), (field, *name));
                seen += 1;
                let already = view.chosen(choices[row].pick);
                view.key(KeyCode::Char('c'), false);
                view.act_for_test(Act::Pick(row));
                assert!(view.picker().is_none());
                let line = format!("--genre '{}' --seed 3 --set '{field}={name}'", genre.name());
                let expected = asked_for(&line).identity();
                assert_eq!(view.tune.identity(), expected, "{line}");
                if already {
                    assert!(view.asked.is_empty());
                } else {
                    let Some(Ask::Change(tune)) = view.asked.pop() else {
                        panic!("taking {name} should change the song");
                    };
                    assert_eq!(tune.identity(), expected);
                }
            }
            view.tune = genre.tune(3);
        }
        assert_eq!(choices.len(), seen);
    }
}

#[test]
fn the_list_offers_every_genre() {
    let mut view = view_of(GenreId::Thall, 3);
    let choices = view.choices();
    for g in GenreId::ALL {
        assert!(choices.iter().any(|c| c.pick == Pick::Genre(*g)), "{g:?}");
    }
    // C opens it on the genre playing; typing filters; Enter takes the
    // row cued: another genre, at the same seed, from its start.
    view.key(KeyCode::Char('c'), false);
    assert!(view.chosen(choices[view.picker().unwrap().cue].pick));
    let other = GenreId::Trap;
    for c in other.name().chars() {
        view.key(KeyCode::Char(c), false);
    }
    drawn(&mut view, [140, 44]);
    assert!(view.asked.is_empty(), "nothing changes until it is taken");
    view.key(KeyCode::Enter, false);
    assert!(view.picker().is_none());
    let Some(Ask::Start(tune)) = view.asked.pop() else {
        panic!("a genre taken starts its song");
    };
    assert_eq!((tune.genre(), tune.seed()), (other, 3));
}

/// Every layout lays out every genre's song, wide and at the least size:
/// the tracker's middle row is the step playing and a click on a row
/// goes to its bar; the big layout draws every tape; every shape drawn
/// in pixels is finite; a click on any place does not panic.
#[test]
fn every_layout_lays_out_every_genre() {
    for genre in GenreId::ALL {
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
                        let jumps = view.hits().iter().filter(|h| matches!(h.1, Act::Jump(_)));
                        assert!(jumps.count() >= steps.len());
                    }
                    Layout::Decks => {
                        let tapes = view.tapes_laid();
                        assert_eq!(tapes.len(), view.sheet.tapes.len(), "{size:?}");
                        for (d, wave) in tapes {
                            assert!(wave.width > 0 && wave.height > 0, "tape {d}");
                        }
                        let decks = view.decks_laid();
                        assert!(!decks.is_empty(), "{} {size:?}: decks must draw lanes", genre.name());
                        for wave in decks {
                            assert!(wave.width > 0 && wave.height > 0, "{} {size:?}", genre.name());
                        }
                    }
                    Layout::Cockpit => {
                        let locks = view.hits().iter().filter(|h| matches!(h.1, Act::Lock(_)));
                        let shown = size[0] >= 120 || view.tab == crate::view::Tab::Steer;
                        if shown {
                            assert_eq!(locks.count(), view.tune.groups().len());
                        }
                    }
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
    let views: Vec<(GenreId, View)> = GenreId::ALL
        .iter()
        .map(|&g| (g, view_of(g, 3)))
        .collect();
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
                let mut baseline: Option<(GenreId, crate::view::Panels)> = None;
                for (genre, orig) in &views {
                    let mut view = View::new(orig.tune.copy(), Arc::clone(&orig.sheet));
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
                        let mute_hits = view
                            .hits()
                            .iter()
                            .filter(|(r, a)| matches!(a, Act::Mute(_)) && decks_r.intersection(*r) == *r)
                            .count();
                        assert!(
                            mute_hits > 0,
                            "{} {layout:?} {size:?}: decks panel has no mute hits",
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
                    if let Some(steer_r) = panels.steer {
                        assert!(
                            non_blank_cells(&buf, steer_r) > 0,
                            "{} {layout:?} {tab:?} {size:?}: steer panel is blank",
                            genre.name()
                        );
                        assert!(
                            has_shapes_in(&paint, px(steer_r)),
                            "{} {layout:?} {size:?}: steer drew no faders",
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

/// Law: settings follow the canonical shared order in every genre (`length`
/// first if present, then style/world choice, then other choices, then numeric
/// faders); switching genres preserves layout, keeps the selected control
/// where the target genre has the same one (or equivalent style/world), keeps
/// locks for shared group names, and clears mutes only for parts absent in the
/// new genre.
#[test]
fn steer_order_and_genre_switch_continuity() {
    for &g in GenreId::ALL {
        let fields = g.tune(3).fields();
        let tiers: Vec<u8> = fields
            .iter()
            .map(|(spec, _)| {
                let name = crate::genre::last(spec.path);
                match spec.kind {
                    _ if name == "length" => 0,
                    Kind::Choice { .. } if matches!(name, "style" | "world") => 1,
                    Kind::Choice { .. } if name == "band" => 2,
                    Kind::Choice { .. } => 3,
                    Kind::Number { .. } => 4,
                }
            })
            .collect();
        assert!(
            tiers.windows(2).all(|w| w[0] <= w[1]),
            "{}: settings out of canonical order: {tiers:?}",
            g.name()
        );
        if fields.iter().any(|(s, _)| crate::genre::last(s.path) == "length") {
            assert_eq!(
                crate::genre::last(fields[0].0.path),
                "length",
                "{}: length must be first setting",
                g.name()
            );
        }
        // The first non-length setting in every current genre is style/world.
        let first_non_len = fields
            .iter()
            .find(|(s, _)| crate::genre::last(s.path) != "length")
            .map(|(s, _)| crate::genre::last(s.path));
        assert!(
            matches!(first_non_len, Some("style" | "world" | "band")),
            "{}: expected style/world/band first after length, got {first_non_len:?}",
            g.name()
        );
    }

    // Switch breakcore -> thall keeping layout, world->style, and shared mutes.
    let mut view = view_of(GenreId::Breakcore, 3);
    view.layout = Layout::Decks;
    let world_idx = view
        .tune
        .fields()
        .iter()
        .position(|(s, _)| crate::genre::last(s.path) == "world")
        .unwrap();
    view.field = world_idx;
    // Mute a part shared with thall ("pad") and one unique to breakcore ("riser").
    let shared_part = view
        .sheet
        .parts
        .iter()
        .find(|p| p.name == "pad")
        .map(|p| p.name);
    let unique_part = view
        .sheet
        .parts
        .iter()
        .find(|p| p.name == "riser")
        .map(|p| p.name);
    if let Some(n) = shared_part {
        view.muted.push(n);
    }
    if let Some(n) = unique_part {
        view.muted.push(n);
    }
    // Lock shared group "form".
    if let Some(form_k) = view.tune.groups().iter().position(|(n, _)| *n == "form") {
        view.locks[form_k] = true;
    }

    // Trigger switch via 'g' (Breakcore -> Thall) and deliver the new sheet.
    view.key(KeyCode::Char('g'), false);
    assert_eq!(view.layout, Layout::Decks);
    assert_eq!(view.tune.genre(), GenreId::Thall);
    let selected_after = crate::genre::last(view.tune.fields()[view.field].0.path);
    assert_eq!(selected_after, "style");
    let thall_form = view.tune.groups().iter().position(|(n, _)| *n == "form").unwrap();
    assert!(view.locks[thall_form], "shared lock group 'form' stays held");

    let thall = view_of(GenreId::Thall, 3);
    view.show(thall.tune.copy(), Arc::clone(&thall.sheet));
    assert_eq!(view.layout, Layout::Decks);
    if let Some(n) = shared_part {
        assert!(
            view.muted.contains(&n),
            "shared part '{n}' should stay muted across genre switch"
        );
    }
    if let Some(n) = unique_part {
        assert!(
            !view.muted.contains(&n),
            "non-existent part '{n}' should be cleared on genre switch"
        );
    }

    // Exact setting name preserved across genres (density: breakcore -> thall).
    let mut v2 = view_of(GenreId::Breakcore, 3);
    let d_bc = v2
        .tune
        .fields()
        .iter()
        .position(|(s, _)| crate::genre::last(s.path) == "density")
        .unwrap();
    v2.field = d_bc;
    v2.key(KeyCode::Char('g'), false);
    assert_eq!(
        crate::genre::last(v2.tune.fields()[v2.field].0.path),
        "density"
    );

    // Unique setting falls back cleanly to 0 (chaos in thall -> dubstep).
    let chaos_idx = v2
        .tune
        .fields()
        .iter()
        .position(|(s, _)| crate::genre::last(s.path) == "chaos")
        .unwrap();
    v2.field = chaos_idx;
    v2.key(KeyCode::Char('g'), false);
    assert_eq!(v2.tune.genre(), GenreId::Dubstep);
    assert_eq!(v2.field, 0);
}


/// Law: every derived chord symbol across every genre and multiple seeds is
/// either empty or parses cleanly as ROOT + one of the known chord suffixes
/// (never a space-separated pitch-class list and never `?`).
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
    for &genre in GenreId::ALL {
        for seed in 1..=5u64 {
            let tune = genre.tune(seed);
            let w = tune.write(&[], false, &mut Tapes::default()).unwrap();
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
fn all_seven_genres_and_live_band_switching() {
    use crate::genre::BandChoice;

    assert_eq!(GenreId::ALL.len(), 7);
    assert_eq!(GenreId::named("dungeon synth"), Some(GenreId::DungeonSynth));
    assert_eq!(GenreId::named("dungeon-synth"), Some(GenreId::DungeonSynth));
    assert_eq!(GenreId::named("black metal"), Some(GenreId::BlackMetal));
    assert_eq!(GenreId::named("black-metal"), Some(GenreId::BlackMetal));
    assert_eq!(GenreId::named("baroque"), Some(GenreId::Baroque));

    // --band parses every valid choice and refuses unknown names.
    assert!(crate::parse(&["--band".into(), "kazoo".into()]).is_err());
    for &band in BandChoice::ALL {
        let asked = crate::parse(&[
            "--genre".into(),
            "baroque".into(),
            "--band".into(),
            band.name().into(),
        ])
        .unwrap();
        assert_eq!(asked.band, band);
    }

    // Trap on Chamber and Baroque on Chopped re-band cleanly and keep identical
    // panel rectangles across band and genre switches.
    let trap_chamber = asked_for("--genre trap --seed 1 --band chamber");
    assert_eq!(trap_chamber.band(), BandChoice::Chamber);
    let tw = trap_chamber
        .write(&[], false, &mut Tapes::default())
        .unwrap();
    assert!(tw.sheet.tapes.is_empty());
    let t_audio = mixer::render(&tw.song, 44_100, 2).unwrap();
    assert!(t_audio.iter().all(|x| x.is_finite()) && rms(&t_audio) > 1e-4);

    let baroque_default = asked_for("--genre baroque --seed 1");
    let bw0 = baroque_default
        .write(&[], false, &mut Tapes::default())
        .unwrap();
    assert!(bw0.sheet.tapes.is_empty());

    let baroque_chopped = asked_for("--genre baroque --seed 1 --band chopped");
    assert_eq!(baroque_chopped.band(), BandChoice::Chopped);
    let bw1 = baroque_chopped
        .write(&[], false, &mut Tapes::default())
        .unwrap();
    assert!(
        !bw1.sheet.tapes.is_empty(),
        "Baroque on Chopped must produce a dynamic tape deck"
    );
    let b_audio = mixer::render(&bw1.song, 44_100, 2).unwrap();
    assert!(b_audio.iter().all(|x| x.is_finite()) && rms(&b_audio) > 1e-4);

    // Panel geometry stays identical across default vs chopped and across all 7 genres.
    let mut v0 = View::new(baroque_default, Arc::new(bw0.sheet));
    let mut v1 = View::new(baroque_chopped, Arc::new(bw1.sheet));
    drawn(&mut v0, [160, 48]);
    drawn(&mut v1, [160, 48]);
    assert_eq!(v0.panels(), v1.panels());
    assert!(v0.tapes_laid().is_empty() && !v1.tapes_laid().is_empty());
}

#[test]
fn tower_catalog_styles_hybrids_and_production_lenses_work() {
    let bm = asked_for(
        "--genre 'black metal' --seed 3 --set style=symphonic --set production=cathedral --set length=90",
    );
    let (_, bm_drawn) = bm.drawn().unwrap();
    assert!(bm_drawn.iter().any(|(k, v)| *k == "world" && v == "symphonic"));
    assert!(
        bm_drawn
            .iter()
            .any(|(k, v)| *k == "production" && v == "cathedral")
    );
    let bm_w = bm.write(&[], false, &mut Tapes::default()).unwrap();
    let bm_audio = mixer::render(&bm_w.song, 44_100, 2).unwrap();
    assert!(bm_audio.iter().all(|x| x.is_finite()) && rms(&bm_audio) > 1e-4);

    let bar = asked_for("--genre baroque --seed 2 --set style=fugue --set length=90");
    let (_, bar_drawn) = bar.drawn().unwrap();
    assert!(bar_drawn.iter().any(|(k, v)| *k == "world" && v == "fugue"));

    let ds_hyb = asked_for(
        "--genre 'dungeon synth' --seed 4 --set hybrid=trap --set blend=rhythm+form --set length=90",
    );
    let (_, ds_drawn) = ds_hyb.drawn().unwrap();
    assert!(
        ds_drawn
            .iter()
            .any(|(k, v)| *k == "hybrid" && v.contains("trap"))
    );
    let ds_w = ds_hyb.write(&[], false, &mut Tapes::default()).unwrap();
    let ds_audio = mixer::render(&ds_w.song, 44_100, 2).unwrap();
    assert!(ds_audio.iter().all(|x| x.is_finite()) && rms(&ds_audio) > 1e-4);
}
