//! The score as one deck that never restarts: a new mood's song is laid
//! in at the beat the old one has reached and the two are crossfaded over
//! a bar, so the music turns with the hour and the weather without a seam.

use crate::score::{self, BAR_SECONDS, Mood};
use std::sync::mpsc::{Receiver, Sender, channel};

/// Frames a second the output runs at.
const RATE: f32 = 44_100.0;

/// The deck: the song playing, the one fading out, and where new ones come in.
pub struct Mix {
    now: Option<synth::score::Deck>,
    old: Option<synth::score::Deck>,
    /// 0 all old .. 1 all new.
    k: f32,
    inbox: Receiver<synth::score::Deck>,
    a: Vec<f32>,
    b: Vec<f32>,
}

impl synth::play::Render for Mix {
    fn render(&mut self, out: &mut [f32]) {
        if let Ok(mut new) = self.inbox.try_recv() {
            // in step with the old: the same beat of the bar
            if let Some(now) = &self.now {
                let end = (new.bars() * f64::from(synth::score::BAR)).max(4.0);
                let _ = new.seek(now.beat() % end);
            }
            self.old = self.now.take();
            self.now = Some(new);
            self.k = if self.old.is_some() { 0.0 } else { 1.0 };
        }
        out.fill(0.0);
        self.a.resize(out.len(), 0.0);
        self.b.resize(out.len(), 0.0);
        if let Some(now) = &mut self.now {
            synth::play::Render::render(now, &mut self.a);
        }
        let old = self.old.as_mut();
        let fading = old.is_some();
        if let Some(old) = old {
            synth::play::Render::render(old, &mut self.b);
        }
        let step = 1.0 / (BAR_SECONDS * RATE);
        for (i, o) in out.chunks_mut(2).enumerate() {
            let k = (self.k + step * i as f32).min(1.0);
            // equal power
            let (gn, go) = ((k * std::f32::consts::FRAC_PI_2).sin(), (k * std::f32::consts::FRAC_PI_2).cos());
            for (c, s) in o.iter_mut().enumerate() {
                let j = i * 2 + c;
                let n = self.a.get(j).copied().unwrap_or(0.0);
                let f = if fading { self.b.get(j).copied().unwrap_or(0.0) } else { 0.0 };
                *s = n * gn + f * go;
            }
        }
        self.k = (self.k + step * (out.len() / 2) as f32).min(1.0);
        if self.k >= 1.0 {
            self.old = None;
        }
    }
}

/// The game's side: the deck playing (none in a script), and how to send it a mood.
pub struct Score {
    deck: Option<(synth::play::Music<Mix>, Sender<synth::score::Deck>)>,
    pub mood: Option<Mood>,
    /// Moods laid in so far: each a crossfade, none a restart.
    pub fades: u32,
}

impl Score {
    pub fn new(out: Option<&synth::play::Out>) -> Score {
        let deck = out.map(|out| {
            let (send, inbox) = channel();
            (out.music(Mix { now: None, old: None, k: 1.0, inbox, a: Vec::new(), b: Vec::new() }), send)
        });
        Score { deck, mood: None, fades: 0 }
    }

    /// Lays in `mood` (built on a thread of its own: the window never waits).
    pub fn to(&mut self, mood: Mood) {
        if self.mood == Some(mood) {
            return;
        }
        if self.mood.is_some() {
            self.fades += 1;
        }
        self.mood = Some(mood);
        let Some((_, send)) = &self.deck else { return };
        let send = send.clone();
        let _ = std::thread::Builder::new().name("fly score".into()).spawn(move || {
            if let Ok(song) = score::song(&[(48, mood)], false) {
                if let Ok(mut deck) = synth::score::Deck::of(&song) {
                    let beats = deck.bars() * f64::from(synth::score::BAR);
                    if deck.looping(Some((0.0, beats))).is_ok() {
                        let _ = send.send(deck);
                    }
                }
            }
        });
    }
}
