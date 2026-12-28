//! The window's app: the page ([`View`]) and, where there is music, the
//! radio playing it. Each frame the screen's asks are carried out and what
//! the conductor said is taken in; a picture has a page and no music.

use crate::band::{Selection, Tune};
use crate::page::Page;
use crate::view::{self, View};
use radio::Step;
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

/// (Trial.) 0 all of it, 1 the sound alone (in a worker), 2 the picture alone.
pub static PART: AtomicU32 = AtomicU32::new(0);

/// (Trial.) The radio with nobody looking: what is asked comes from the page, and where
/// the music is goes there.
#[cfg(target_family = "wasm")]
pub fn worker(tune: Tune, opening: &Opening) -> Result<(), String> {
    let mut app = start(tune, opening, &Device::Default)?;
    let went = work::on_page(move || {
        let asked = work::call("VAU_ASKED", "").unwrap_or_default();
        app.view.asked.extend(asked.chars().filter(|c| *c == 'n').map(|_| view::Ask::Next));
        if let Some(live) = &mut app.live {
            tick(live, &mut app.view, 0.008);
        }
        let v = &app.view;
        if let Some(t) = v.page.tune {
            let levels: Vec<String> = v.player_levels.iter().map(|x| format!("{x:.3}")).collect();
            let fpb = radio::Sheet::frames_per_bar(v.page.as_ref());
            let _ = work::call("VAU_SAID", &format!("{}|{}|{}|{fpb}|{:.3}|{}", t.genre, t.number, v.bar, v.level, levels.join(",")));
        }
        Some(std::time::Duration::from_millis(30))
    });
    went.then_some(()).ok_or_else(|| "no timer".into())
}

/// (Trial.) The page told by the worker where the music is.
fn watch(v: &mut View) {
    for _ in std::mem::take(&mut v.asked).into_iter().filter(|a| matches!(a, view::Ask::Next)) {
        let _ = work::call("VAU_ASK", "n");
    }
    let said = work::call("VAU_NOW", "").unwrap_or_default();
    let mut said = said.split('|');
    let (Some(genre), Some(number), Some(bar), Some(level), Some(levels)) = (said.next(), said.next(), said.next(), said.next(), said.next()) else {
        return;
    };
    let genre = compose::vau::GENRES.into_iter().find(|g| *g == genre);
    let (Some(genre), Ok(number), Ok(bar)) = (genre, number.parse(), bar.parse::<f64>()) else {
        return;
    };
    let tune = Tune { genre, number };
    if v.page.tune != Some(tune)
        && let Ok(piece) = compose::vau::piece(genre, number)
    {
        v.show(Arc::new(Page::of(tune, &piece)));
        v.busy.clear();
    }
    v.bar = bar.max(0.0);
    v.level = level.parse().unwrap_or(0.0);
    v.player_levels = levels.split(',').filter_map(|x| x.parse().ok()).collect();
    v.playing = true;
}

/// The radio started on `tune`, and its page waiting for the first song.
pub fn start(tune: Tune, opening: &Opening, device: &Device) -> Result<App, String> {
    if PART.load(Ordering::Relaxed) == 2 {
        let mut view = View::new(opening.selection, Arc::new(Page::default()));
        view.busy = "writing the first song".into();
        return Ok(App { view, live: None });
    }
    crate::meter::reset();
    let mut tapes = compose::pattern::lower::Tapes::default();
    let mut alone = true;
    let live = radio::live::start(
        tune,
        opening,
        device,
        ear,
        Tune::prepare,
        move |plan, active| {
            let step = plan.advance(&mut tapes, active, alone);
            alone &= !matches!(step, Ok(Step::Written(_) | Step::Ahead(_)));
            step
        },
    )?;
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
            None if PART.load(Ordering::Relaxed) == 2 => {
                watch(&mut self.view);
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
