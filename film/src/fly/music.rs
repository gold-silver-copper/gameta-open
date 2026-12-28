//! The score as one deck that never restarts: a new mood's song is laid
//! in at the beat the old one has reached and the two are crossfaded, so the
//! music turns with the hour and the weather without a seam: on a half bar, and
//! where the two moods' chords can stand together ([`turn`]).

use crate::score::{self, BAR_SECONDS, Mood};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use synth::mixer::Render as Engine;
use synth::sheet;
use synth::song::{Beat, Song, Turn};

/// Frames a second the output runs at.
const RATE: f32 = 44_100.0;
/// Bars a mood's song goes round in.
const BARS: u32 = 48;

/// A mood's song on an engine that stands at frame `from` of it, until the one playing
/// has come there: then both are on the same beat of the same bar.
struct Laid {
    engine: Engine,
    from: u64,
    /// Frames the two cross over.
    fade: u64,
}

/// The deck: the song playing, the one fading out, and where new ones come in.
pub struct Mix {
    now: Option<Engine>,
    old: Option<Engine>,
    /// The next, until its frame has come.
    laid: Option<Laid>,
    /// 0 all old .. 1 all new, and how much a frame of the crossing adds.
    k: f32,
    step: f32,
    /// The song frame that plays (every mood's song is as long as the others).
    at: Arc<AtomicU64>,
    inbox: Receiver<Laid>,
    a: Vec<f32>,
    b: Vec<f32>,
}

/// Frames in the round.
fn round() -> u64 {
    (f64::from(BARS) * f64::from(BAR_SECONDS) * f64::from(RATE)).round() as u64
}

/// How long before its frame a mood's song is ready at the latest: its engine is made in a
/// few milliseconds, and the music is rendered some forty ahead.
const READY: u64 = RATE as u64 / 10;

/// Where mood `new` comes in over `old` while frame `at` plays, and how long they cross:
/// on the next half bar, for half a bar, which is under one chord. Where that is a chord
/// the two can't sound together on, on the half bar after it, if that is better; and if it
/// is no better, on the first after all, crossing in a beat. So it waits for a bar at most.
fn turn(at: u64, old: Mood, new: Mood) -> (u64, u64) {
    let half = round() / u64::from(2 * BARS);
    let next = (at + READY).div_ceil(half);
    let stands = |h: u64| old.stands_with(new, (h / 2 % u64::from(BARS)) as usize);
    match [next, next + 1].into_iter().find(|h| stands(*h)) {
        Some(h) => (h * half % round(), half),
        None => (next * half % round(), half / 2),
    }
}

impl Mix {
    fn piece(&mut self, out: &mut [f32]) {
        self.a.resize(out.len(), 0.0);
        self.b.resize(out.len(), 0.0);
        self.a.fill(0.0);
        self.b.fill(0.0);
        if let Some(now) = &mut self.now {
            now.pull(&mut self.a, 2);
        }
        if let Some(old) = &mut self.old {
            old.pull(&mut self.b, 2);
        }
        let step = self.step;
        for (i, ((o, n), f)) in out.chunks_mut(2).zip(self.a.chunks(2)).zip(self.b.chunks(2)).enumerate() {
            let k = (self.k + step * i as f32).min(1.0);
            // equal power
            let (gn, go) = ((k * std::f32::consts::FRAC_PI_2).sin(), (k * std::f32::consts::FRAC_PI_2).cos());
            for ((o, n), f) in o.iter_mut().zip(n).zip(f) {
                *o = n * gn + f * go;
            }
        }
        self.k = (self.k + step * (out.len() / 2) as f32).min(1.0);
        if self.k >= 1.0 {
            self.old = None;
        }
    }
}

impl synth::play::Render for Mix {
    fn render(&mut self, mut out: &mut [f32]) {
        while let Ok(mut laid) = self.inbox.try_recv() {
            // (One that comes too late runs on to where the music is.)
            let late = (self.at.load(Ordering::Relaxed) + round() - laid.from) % round();
            if self.now.is_some() && late < round() / 2 {
                let mut unheard = [0.0; 2];
                (0..late).for_each(|_| laid.engine.pull(&mut unheard, 2));
                laid.from = (laid.from + late) % round();
            }
            self.laid = Some(laid);
        }
        while !out.is_empty() {
            let at = self.at.load(Ordering::Relaxed);
            let frames = (out.len() / 2) as u64;
            // (With nothing playing it comes in at once.)
            let wait = self.laid.as_ref().map(|l| match &self.now {
                Some(_) => (l.from + round() - at) % round(),
                None => 0,
            });
            if wait == Some(0)
                && let Some(laid) = self.laid.take()
            {
                self.at.store(laid.from, Ordering::Relaxed);
                self.old = self.now.replace(laid.engine);
                self.k = if self.old.is_some() { 0.0 } else { 1.0 };
                self.step = 1.0 / laid.fade as f32;
                continue;
            }
            let n = wait.unwrap_or(frames).min(frames);
            let (piece, rest) = out.split_at_mut(n as usize * 2);
            self.piece(piece);
            self.at.store((at + n) % round(), Ordering::Relaxed);
            out = rest;
        }
    }
}

/// `mood`'s song, going round.
fn song(mood: Mood) -> Result<Song, String> {
    let song = score::sheet(&[(BARS, mood)], false).song(RATE as u32)?;
    let mut song = song.edit();
    song.looped(Beat::ZERO, Beat::whole(i64::from(BARS) * 4), Turn::Hold);
    song.build().map_err(|e| format!("{e:?}"))
}

/// `song` on an engine that stands at frame `from`, to cross in over `fade` frames.
fn lay(song: &Song, (from, fade): (u64, u64)) -> Result<Laid, String> {
    let (_, engine) = sheet::start(song, from)?;
    Ok(Laid { engine, from, fade })
}

/// The game's side: the deck playing (none in a script), and how to send it a mood.
pub struct Score {
    deck: Option<(synth::play::Music<Mix>, Sender<Laid>)>,
    at: Arc<AtomicU64>,
    pub mood: Option<Mood>,
    /// Moods laid in so far: each a crossfade, none a restart.
    pub fades: u32,
}

impl Score {
    pub fn new(out: Option<&synth::play::Out>) -> Score {
        let at = Arc::new(AtomicU64::new(0));
        let deck = out.map(|out| {
            let (send, inbox) = channel();
            let mix = Mix {
                now: None,
                old: None,
                laid: None,
                k: 1.0,
                step: 1.0,
                at: at.clone(),
                inbox,
                a: Vec::new(),
                b: Vec::new(),
            };
            (out.music(mix), send)
        });
        Score { deck, at, mood: None, fades: 0 }
    }

    /// Lays in `mood` (built on a thread of its own: the window never waits).
    pub fn to(&mut self, mood: Mood) {
        if self.mood == Some(mood) {
            return;
        }
        let old = self.mood.replace(mood);
        if old.is_some() {
            self.fades += 1;
        }
        let Some((_, send)) = &self.deck else { return };
        let (send, at) = (send.clone(), self.at.clone());
        let _ = std::thread::Builder::new().name("fly score".into()).spawn(move || {
            // (The song is written first: only then is it asked where the music is.)
            let laid = song(mood).and_then(|song| {
                let to = old.map_or((0, 1), |old| turn(at.load(Ordering::Relaxed), old, mood));
                lay(&song, to)
            });
            match laid {
                Ok(laid) => drop(send.send(laid)),
                Err(e) => eprintln!("fly: no score: {e}"),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use synth::play::Render;

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }

    /// Whatever the moment and the moods: a turn is a tenth of a second to a bar and a
    /// tenth on, under one chord, and longer than a beat only where the two can stand.
    #[test]
    fn a_mood_turns_soon_and_under_one_chord() {
        let bar = round() / u64::from(BARS);
        assert_eq!(bar * u64::from(BARS), round());
        let (mut waits, mut short) = (Vec::new(), 0);
        for (old, new) in [(Mood::Morning, Mood::Elegy), (Mood::Elegy, Mood::March), (Mood::Lament, Mood::Morning)] {
            for at in (0..round()).step_by(9_973) {
                let (to, fade) = turn(at, old, new);
                let wait = (to + round() - at) % round();
                assert!((READY..=READY + bar).contains(&wait), "{at}: {wait}");
                assert!(to % bar + fade <= bar, "{at}: over a bar line");
                if fade > bar / 4 {
                    assert!(old.stands_with(new, (to / bar) as usize), "{at}: a rub");
                } else {
                    short += 1;
                }
                waits.push(wait as f32 / RATE);
            }
        }
        waits.sort_by(f32::total_cmp);
        println!("waits {:.2} s in the middle, {:.2} at most; {short} of {} cross in a beat", waits[waits.len() / 2], waits[waits.len() - 1], waits.len());
        assert!(waits[waits.len() / 2] < 1.4);
    }

    /// A mood laid in comes in on its frame, without a hole, and the old one goes.
    #[test]
    fn a_mood_is_laid_in_on_its_frame() {
        let (send, inbox) = channel();
        let mut mix = Mix {
            now: None,
            old: None,
            laid: None,
            k: 1.0,
            step: 1.0,
            at: Arc::default(),
            inbox,
            a: Vec::new(),
            b: Vec::new(),
        };
        let bar = round() / u64::from(BARS);
        send.send(lay(&song(Mood::Elegy).unwrap(), (0, bar)).unwrap()).unwrap();
        let mut out = vec![0.0; 2 * RATE as usize];
        mix.render(&mut out);
        assert_eq!(mix.at.load(Ordering::Relaxed), RATE as u64);
        let from = RATE as u64 + 12_345;
        send.send(lay(&song(Mood::March).unwrap(), (from, bar)).unwrap()).unwrap();
        let mut quietest = f32::MAX;
        for _ in 0..10 {
            mix.render(&mut out[..2 * 4_410]);
            quietest = quietest.min(rms(&out[..2 * 4_410]));
        }
        assert!(mix.old.is_some() && mix.laid.is_none(), "both play");
        assert!(quietest > 0.003, "a hole: {quietest}");
        assert_eq!(mix.at.load(Ordering::Relaxed), 2 * RATE as u64);
        for _ in 0..4 {
            mix.render(&mut out);
        }
        assert!(mix.old.is_none(), "a bar on, the old one is gone");
        // One that comes too late is where the music is all the same.
        let at = mix.at.load(Ordering::Relaxed);
        send.send(lay(&song(Mood::Lament).unwrap(), (at - 2_000, bar)).unwrap()).unwrap();
        mix.render(&mut out[..2 * 512]);
        assert!(mix.old.is_some() && mix.laid.is_none());
        assert_eq!(mix.at.load(Ordering::Relaxed), at + 512);
    }
}
