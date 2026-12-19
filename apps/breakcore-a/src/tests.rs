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

fn drawn(view: &mut View, [w, h]: [u16; 2]) {
    let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
    terminal.draw(|f| view.draw(f)).unwrap();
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
                let line = format!("--genre {} --seed 3 --set '{field}={name}'", genre.name());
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
