//! A radio that never stops: songs written off the playback threads, each
//! landed on request or where the last one ends, played through a
//! lock-free ring to the sound card. What the songs are is the app's: a
//! [`Band`] names them, a writer (`FnMut(tune) -> Written`) writes them,
//! and a [`Sheet`] is what the app's screen shows of one.
//!
//! - [`sound`]: the producer and the device's callback, and their numbers.
//! - [`lift`]: how the opening of a song asked for is lifted.
//! - [`route`]: what is asked for, apart from what is written and heard.
//! - [`conductor`]: the writer's thread and the landing of songs.
//! - [`live`]: all of it started, for a window to ask and be told.

pub mod conductor;
pub mod lift;
pub mod live;
pub mod route;
pub mod sound;

#[cfg(test)]
mod route_laws;

use std::time::Duration;

/// What a radio's songs are called: a choice of station (a genre, or any)
/// and the songs (tunes) it names by number.
pub trait Band: Copy + Eq + std::fmt::Debug + Send + 'static {
    type Tune: Copy + Eq + std::fmt::Debug + Send + 'static;
    /// What two songs in a row on this station should not share.
    type Kind: Clone + Eq;
    /// Song `seed` of this station.
    fn tune(self, seed: u64) -> Self::Tune;
    fn seed(tune: Self::Tune) -> u64;
    fn kind(self, tune: Self::Tune) -> Self::Kind;
    /// Whether [`Band::kind`] answers for `tune` at once, and need not write it first.
    fn known(self, _: Self::Tune) -> bool {
        true
    }
    /// The station a single genre key would select, if there is one.
    fn neighbor(self) -> Option<Self> {
        None
    }
    /// A song, as a listener is told of it (`breakcore 12`).
    fn said(tune: Self::Tune) -> String;
}

/// What a song's screen needs of it to be landed and followed.
pub trait Sheet: Send + Sync + 'static {
    /// Engine frames in a bar.
    fn frames_per_bar(&self) -> f64;
    /// Its length in bars.
    fn bars(&self) -> f64;
    /// Asked for while `last` was at `bar`: how much louder than it is it begins (dB),
    /// and the bar by which it is as it is again.
    fn lifted(&self, last: &Self, bar: f64) -> Option<(f32, f64)>;
}

/// A song written: what the engine plays and what the window draws.
pub struct Written<S> {
    pub song: synth::song::Song,
    pub sheet: S,
    /// How long writing it took (ms), in the writer's three phases.
    pub took: [u64; 3],
}

/// What a writer has done in a turn of its.
pub enum Step<S> {
    /// It is asked again.
    More,
    /// It is asked again after so long: until then there is time for all else.
    Rest(Duration),
    /// The song, and all of it.
    Written(Written<S>),
    /// The song, which can begin before all it needs is there: it is asked again until
    /// it is through, for as long as somebody may hear that song.
    Ahead(Written<S>),
    Through,
}

/// The window's wrapper: an app's cells in a window, F11 for borderless
/// fullscreen.
pub struct Window<A>(pub tui::Shell<A>);

impl<A: tui::App> Window<A> {
    pub fn new(app: A) -> Self {
        Self(tui::Shell::new(app))
    }
}

impl<A: tui::App> window::Game for Window<A> {
    fn open(&mut self, ctx: &mut window::Ctx) -> Result<(), String> {
        self.0.open(ctx)
    }

    fn resized(&mut self, ctx: &mut window::Ctx, size: [u32; 2]) {
        self.0.resized(ctx, size);
    }

    fn frame(&mut self, ctx: &mut window::Ctx, input: &mut window::Input, dt: f32) {
        if input.take(window::Button::Key(window::KeyCode::F11))
            && let Some(w) = ctx.window()
        {
            use window::winit::window::Fullscreen;
            let fullscreen = w
                .fullscreen()
                .is_none()
                .then_some(Fullscreen::Borderless(None));
            w.set_fullscreen(fullscreen);
        }
        self.0.frame(ctx, input, dt);
    }

    fn render(&mut self, ctx: &mut window::Ctx, blend: f32) -> Result<(), String> {
        self.0.render(ctx, blend)
    }

    fn status(&self) -> String {
        self.0.status()
    }
}
