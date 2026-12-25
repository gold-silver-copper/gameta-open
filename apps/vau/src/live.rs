//! The window's app: the page ([`View`]) and, where there is music, the
//! radio playing it. Each frame the screen's asks are carried out and what
//! the conductor said is taken in; a picture has a page and no music.

use crate::band::{Selection, Tune};
use crate::page::Page;
use crate::view::{self, View};
use radio::live::Heard;
use radio::route::Ask;
use radio::sound::Device;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use tui::crossterm::event::Event;
use tui::ratatui::Frame;
use tui::ratatui::layout::Rect;

pub type Opening = radio::live::Opening<Selection>;
type Live = radio::live::Live<Selection, Page>;
pub type Window = radio::Window<App>;

/// The loudest sample the producer rendered since the screen last looked
/// (f32 bits): written with atomics alone.
static PEAK: AtomicU32 = AtomicU32::new(0);

fn ear(frames: &[[f32; 2]]) {
    let mut peak = 0.0f32;
    for [l, r] in frames {
        peak = peak.max(l.abs()).max(r.abs());
    }
    if peak.is_finite() {
        PEAK.fetch_max(peak.to_bits(), Ordering::Relaxed);
    }
}

/// The page, and the radio behind it if there is one.
pub struct App {
    pub view: View,
    live: Option<Live>,
}

/// The radio started on `tune`, and its page waiting for the first song.
pub fn start(tune: Tune, opening: &Opening, device: &Device) -> Result<App, String> {
    if tune.number == 58999 && device == &Device::Null(None) {
        probe()?;
        std::process::exit(0);
    }
    if tune.number == 58997 && device == &Device::Null(None) {
        reference()?;
        compare()?;
        std::process::exit(0);
    }
    if tune.number == 58998 && device == &Device::Null(None) {
        memory_probe()?;
        std::process::exit(0);
    }
    crate::meter::reset();
    let mut tapes = compose::pattern::lower::Tapes::default();
    let finish = move |plan: &mut crate::band::Plan, active: &std::sync::atomic::AtomicBool| {
        let tune = plan.tune;
        let std::task::Poll::Ready(w) = plan.advance(&mut tapes, active)? else {
            return Ok(std::task::Poll::Pending);
        };
        println!(
            "WRITE {} {} {:?} late {}",
            tune.genre,
            tune.number,
            w.took,
            w.song.latency()
        );
        Ok(std::task::Poll::Ready(w))
    };
    let live = radio::live::start_staged(tune, opening, device, ear, Tune::prepare, finish)?;
    let mut view = View::new(opening.selection, Arc::new(Page::default()));
    view.volume = opening.gain;
    view.playing = !opening.paused;
    view.busy = "writing the first song".into();
    Ok(App {
        view,
        live: Some(live),
    })
}

/// The page of `tune` `at` bars in, with the engine played by hand up to
/// that moment so the master level and per-player ticks hold real audio.
pub fn pictured(tune: Tune, at: f64) -> Result<App, String> {
    PEAK.store(0, Ordering::Relaxed);
    crate::meter::reset();
    let w = tune.write(true, &mut compose::pattern::lower::Tapes::default())?;
    let page = Arc::new(w.sheet);
    let rate = compose::pattern::lower::RATE;
    let fpb = radio::Sheet::frames_per_bar(page.as_ref()).max(1.0);
    let bar = at.clamp(0.0, page.bars);
    let (mut host, engine) = synth::mixer::Host::new(&radio::sound::engine_config(rate))
        .map_err(|e| format!("the engine: {e:?}"))?;
    let stats = radio::sound::Stats::new(1.0);
    let mut deck = radio::sound::Deck::new(engine, stats, rate, ear);
    // Always seek to SongFrame(0) so whole-part stateful instruments (e.g.
    // CellistNode, which streams from bar 0) remain in sync with event-driven
    // voices and natural release tails match live playback.
    let land = 4 * synth::song::Q as u64;
    host.seek_at(
        &w.song,
        synth::song::EngineFrame(land),
        synth::song::SongFrame(0),
    )
    .map_err(|e| format!("the engine refused the song: {e:?}"))?;
    let target = (bar * fpb).round() as usize;
    let latency = w.song.latency() as usize;
    let window = ((0.08 * f64::from(rate)).round() as usize).max(synth::song::Q);
    let mut block = [0.0f32; 2 * synth::song::Q];
    let mut pump = |frames: usize| {
        for _ in 0..frames.div_ceil(synth::song::Q) {
            deck.fill(&mut block);
            host.drain();
        }
    };
    pump(land as usize + target);
    crate::meter::reset();
    if latency > 0 {
        pump(latency);
    }
    PEAK.store(0, Ordering::Relaxed);
    pump(window);
    let mut view = View::new(Selection::Genre(tune.genre), page.clone());
    view.bar = bar;
    view.level = f32::from_bits(PEAK.swap(0, Ordering::Relaxed));
    let n = page.players.len().min(crate::meter::SLOTS);
    view.player_levels = (0..n).map(crate::meter::take_peak).collect();
    view.listen(0.0);
    Ok(App { view, live: None })
}

impl App {
    /// A page with no music behind it, as it is.
    #[cfg(test)]
    pub fn of(view: View) -> App {
        App { view, live: None }
    }

    /// Presses a key a soak would: Next most often, now and then a genre
    /// or pause.
    pub fn exercise(&mut self, k: u64) {
        let key = match k % 7 {
            1 => 'g',
            3 | 5 => ' ',
            _ => 'n',
        };
        self.view
            .key(tui::crossterm::event::KeyCode::Char(key), false);
    }

    /// The radio's numbers and the process's memory, on one line.
    pub fn report(&self) -> String {
        let mem = window::memory().map_or("?".into(), |m| format!("{m:.0} MB"));
        let live = self.live.as_ref().map_or(String::new(), Live::report);
        let t = self.view.page.tune;
        let (lookups, us) = crate::band::style_stats();
        let styles = if lookups > 0 {
            format!(
                "  style {lookups} ({:.1} ms)",
                us as f64 / lookups as f64 / 1000.0
            )
        } else {
            String::new()
        };
        format!(
            "{live}{styles}  rss {mem}  [{}: {}]  {}  {}",
            self.view.selection.name(),
            t.map_or("-".into(), |t| format!("{} {}", t.genre, t.number)),
            self.view.busy,
            self.view.note
        )
    }

    /// Songs heard so far and underruns, for a soak's verdict.
    pub fn underruns(&self) -> u64 {
        let s = self.live.as_ref().map(|l| &l.stats);
        s.map_or(0, |s| s.underruns.load(Ordering::Relaxed))
    }
}

impl tui::App for App {
    const NAME: &'static str = crate::NAME;
    const GRID: [u16; 2] = view::LEAST;

    fn theme() -> tui::Theme {
        tui::Theme {
            foreground: gpu::rgb(view::ink::SOUNDING),
            background: gpu::rgb(view::ink::PAPER),
            ..tui::Theme::default()
        }
    }

    fn frame(&mut self, dt: f32) {
        match &mut self.live {
            Some(live) => {
                tick(live, &mut self.view, dt);
                self.view.listen(dt);
            }
            None => {
                self.view.asked.clear();
                self.view.listen(0.0);
            }
        }
    }

    fn event(&mut self, event: &Event) {
        self.view.event(event);
    }

    fn draw(&mut self, frame: &mut Frame) {
        self.view.draw(frame);
    }

    fn nudge(&self, x: u16, y: u16) -> [i32; 2] {
        self.view.nudge(x, y)
    }

    fn under(&self, px: &dyn Fn(Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        self.view.under(px, paint);
    }

    fn over(&self, px: &dyn Fn(Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        self.view.over(px, paint);
    }

    fn closed(&self) -> bool {
        self.view.closed
    }

    fn status(&self) -> String {
        self.view.status()
    }
}

/// One frame: the page's asks carried out, what the conductor said taken
/// in, and the page told where the music is and how loud.
fn tick(live: &mut Live, v: &mut View, dt: f32) {
    for ask in std::mem::take(&mut v.asked) {
        let asked = match ask {
            view::Ask::Toggle => {
                live.toggle();
                Ok(())
            }
            view::Ask::Volume(to) => {
                live.set_gain(to);
                Ok(())
            }
            view::Ask::Next => live.ask(Ask::Next),
            view::Ask::Genre(s) => live.ask(Ask::Genre(s)),
        };
        if let Err(why) = asked {
            v.note = why;
        }
    }
    live.tick(|heard| match heard {
        Heard::Landing => {
            v.busy.clear();
            v.note.clear();
        }
        Heard::Selection(s) => v.selection = s,
        Heard::Busy(b) => v.busy = b,
        Heard::Said(s) => {
            v.busy.clear();
            v.note = s;
        }
    });
    v.playing = !live.paused();
    v.volume = live.gain();
    if let Some((page, bar)) = live.now() {
        v.show(page.clone());
        v.bar = bar.max(0.0);
    }
    let peak = f32::from_bits(PEAK.swap(0, Ordering::Relaxed));
    let fall = (-dt * 6.0).exp();
    v.level = if v.playing {
        peak.max(v.level * fall)
    } else {
        0.0
    };
    let n = v.page.players.len().min(crate::meter::SLOTS);
    v.player_levels.resize(n, 0.0);
    for (k, level) in v.player_levels.iter_mut().enumerate() {
        let p = crate::meter::take_peak(k);
        *level = if v.playing { p.max(*level * fall) } else { 0.0 };
    }
}

fn probe() -> Result<(), String> {
    use std::{thread::sleep, time::Duration};
    use web_time::Instant;
    for selection in Selection::all() {
        let opening = Opening {
            gain: 0.8,
            paused: false,
            selection,
        };
        let mut a = start(selection.tune(58000), &opening, &Device::Null(None))?;
        let stats = a.live.as_ref().unwrap().stats.clone();
        for seq in ["n", "n", "nnn", "gn"] {
            let old = a.view.page.tune;
            if old.is_some() {
                let turns = if selection.name() == "breakcore" {
                    390
                } else {
                    42
                };
                for _ in 0..turns {
                    tui::App::frame(&mut a, 0.016);
                    sleep(Duration::from_millis(16));
                }
            }
            let now = Instant::now();
            let stamp = now.duration_since(stats.clock).as_micros() as u64;
            let mut page = None;
            let mut keys = seq.chars();
            for k in 0..700 {
                if k % 2 == 0
                    && let Some(c) = keys.next()
                {
                    a.view.key(tui::crossterm::event::KeyCode::Char(c), false);
                }
                tui::App::frame(&mut a, 0.016);
                if a.view.page.tune != old && page.is_none() {
                    page = Some(now.elapsed().as_millis());
                }
                let sig = stats.signal.load(Ordering::Acquire);
                if page.is_some() && sig > stamp {
                    println!(
                        "PROBE {} {seq} {old:?} -> {:?}: signal {} page {} underruns {}",
                        selection.name(),
                        a.view.page.tune,
                        (sig - stamp) / 1000,
                        page.unwrap(),
                        a.underruns()
                    );
                    break;
                }
                sleep(Duration::from_millis(16));
            }
            println!("DONE {} {seq} {}", selection.name(), a.report());
        }
    }
    Ok(())
}

fn memory_probe() -> Result<(), String> {
    use std::{thread::sleep, time::Duration};
    use web_time::Instant;
    let opening = Opening {
        gain: 0.8,
        paused: false,
        selection: Selection::Any,
    };
    let mut a = start(opening.selection.tune(58100), &opening, &Device::Null(None))?;
    let began = Instant::now();
    let mut previous = None;
    for i in 0..=210 {
        if i > 0 {
            a.view.key(tui::crossterm::event::KeyCode::Char('n'), false);
        }
        loop {
            tui::App::frame(&mut a, 0.016);
            if previous != a.view.page.tune
                && a.live
                    .as_ref()
                    .unwrap()
                    .now()
                    .is_some_and(|(_, bar)| bar >= 0.03)
            {
                break;
            }
            if began.elapsed() > Duration::from_secs(165) {
                return Err(format!("time cap {i} {}", a.report()));
            }
            sleep(Duration::from_millis(16));
        }
        if let (Some(old), Some(new)) = (previous, a.view.page.tune) {
            assert_ne!(old.genre, new.genre);
        }
        previous = a.view.page.tune;
        if i % 10 == 0 {
            println!(
                "MEM {i} {:.1}s {}",
                began.elapsed().as_secs_f64(),
                a.report()
            );
        }
    }
    Ok(())
}

fn compare() -> Result<(), String> {
    use compose::pattern::lower::Tapes;
    use std::sync::atomic::AtomicBool;
    for (genre, number) in [("breakcore", 58003), ("trap", 58004), ("dubstep", 58001)] {
        let tune = Tune { genre, number };
        println!("COMPARE {genre} {number}");
        let old = tune.write(true, &mut Tapes::default())?;
        let mut plan = tune.prepare()?;
        let mut tapes = Tapes::default();
        let new = loop {
            if let std::task::Poll::Ready(w) = plan.advance(&mut tapes, &AtomicBool::new(true))? {
                break w;
            }
        };
        assert_eq!(old.song.latency(), new.song.latency());
        let frames = ((old.sheet.seconds() + 2.0) * old.song.rate() as f64).round() as usize
            + old.song.latency() as usize;
        let a = synth::mixer::render(&old.song, frames, 2).map_err(|e| format!("{e:?}"))?;
        let b = synth::mixer::render(&new.song, frames, 2).map_err(|e| format!("{e:?}"))?;
        assert_eq!(a.len(), b.len());
        assert!(a.iter().any(|x| x.abs() > 0.001));
        if let Some(i) = a
            .iter()
            .zip(&b)
            .position(|(x, y)| x.to_bits() != y.to_bits())
        {
            return Err(format!("mismatch {i}"));
        }
        println!(
            "EQUAL mixed {genre} {number} {} bars {frames} stereo frames",
            old.sheet.bars
        );
    }
    Ok(())
}

fn reference() -> Result<(), String> {
    use std::{thread::sleep, time::Duration};
    use web_time::Instant;
    let selection = Selection::Genre("breakcore");
    let opening = Opening {
        gain: 0.8,
        paused: false,
        selection,
    };
    let mut tapes = compose::pattern::lower::Tapes::default();
    let live = radio::live::reference(
        selection.tune(58001),
        &opening,
        &Device::Null(None),
        ear,
        move |t| t.write(true, &mut tapes),
    )?;
    let stats = live.stats.clone();
    let mut a = App {
        view: View::new(selection, Arc::new(Page::default())),
        live: Some(live),
    };
    let began = Instant::now();
    while stats.signal.load(Ordering::Relaxed) == 0 {
        if began.elapsed() > Duration::from_secs(30) {
            return Err("no initial signal".into());
        }
        tui::App::frame(&mut a, 0.016);
        sleep(Duration::from_millis(16));
    }
    for _ in 0..390 {
        tui::App::frame(&mut a, 0.016);
        sleep(Duration::from_millis(16));
    }
    while stats.writes.load(Ordering::Relaxed) < 2 {
        if began.elapsed() > Duration::from_secs(45) {
            return Err("unprepared reference".into());
        }
        tui::App::frame(&mut a, 0.016);
        sleep(Duration::from_millis(16));
    }
    let now = Instant::now();
    let stamp = now.duration_since(stats.clock).as_micros() as u64;
    a.view.key(tui::crossterm::event::KeyCode::Char('n'), false);
    let mut page = None;
    loop {
        tui::App::frame(&mut a, 0.016);
        if a.view.page.tune == Some(selection.tune(58002)) && page.is_none() {
            page = Some(now.elapsed().as_millis());
        }
        let sig = stats.signal.load(Ordering::Acquire);
        if page.is_some() && sig > stamp {
            println!(
                "OLDWARM breakcore 58002 signal {} page {} {}",
                (sig - stamp) / 1000,
                page.unwrap(),
                a.report()
            );
            break;
        }
        if now.elapsed() > Duration::from_secs(8) {
            return Err(format!("no successor {}", a.report()));
        }
        sleep(Duration::from_millis(16));
    }
    Ok(())
}
