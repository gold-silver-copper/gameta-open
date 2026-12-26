//! A browser's output for a program's one engine ([`super::stream_to`]). The
//! page has one thread for everything, and while a song is written nobody
//! feeds the sound: so a good piece of it is handed over [`AHEAD`]. What was
//! handed over can still be taken back ([`Ahead::cut`]), stands still in a
//! pause, and is as loud as it is asked to be at once.

use super::device::{Ahead, Device, Feed, Held, Home, Shared};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use wasm_bindgen::JsValue;
use web_sys::{AudioContext, AudioContextOptions, AudioContextState, AudioParam, GainNode};

/// Seconds of sound handed over ahead: longer than any single stop of the
/// page's thread.
const AHEAD: f64 = 0.35;
/// The frames of a block.
const BLOCK: usize = 1024;
/// Seconds what is taken back takes to fall silent, and a pause or another
/// loudness to come about.
const FADE: f64 = 0.015;
/// Blocks a first one waits for (85 ms: less than the ring is kept at).
const FIRST_BLOCKS: u64 = 4;
/// Seconds before a first block sounds: it has to be there in time.
const FIRST: f64 = 0.02;
/// How often it looks after the sound.
const TURN: Duration = Duration::from_millis(8);

pub(super) struct Web {
    pub ahead: Arc<Ahead>,
}

impl Device for Web {
    type Stream = ();

    fn open(
        &mut self,
        rate: u32,
        mut feed: Feed,
        home: &Home,
        shared: &Arc<Shared>,
    ) -> Result<(), String> {
        feed.restart(rate);
        let held = home.hold(feed);
        let mut playing = Playing::new(rate, held, Arc::clone(&self.ahead), Arc::clone(shared))
            .map_err(|(held, why)| {
                drop(held);
                format!("{why:?}")
            })?;
        self.ahead.keeps.store(true, Ordering::Release);
        let started = work::on_page(move || {
            // (A page that refuses a block has no more use for the next.)
            if playing.turn().is_err() {
                playing.shared.broken.store(true, Ordering::Relaxed);
                return None;
            }
            Some(TURN)
        });
        started
            .then_some(())
            .ok_or_else(|| "the page has no timer".into())
    }
}

struct Playing {
    context: AudioContext,
    rate: u32,
    /// How loud it all is, and what is handed over goes through, which falls
    /// silent when it is taken back.
    master: GainNode,
    bus: GainNode,
    /// Buses falling silent, and when they have.
    old: Vec<(GainNode, f64)>,
    held: Held,
    ahead: Arc<Ahead>,
    shared: Arc<Shared>,
    /// When the last block handed over ends (none: nothing is).
    until: Option<f64>,
    /// How loud it was last asked to be.
    loud: f32,
    /// When it stands still in a pause (none: it does not).
    pause: Option<f64>,
    /// How much later the card plays, and when to ask it again.
    delay: (f64, f64),
    /// Turns since a page that may not sound yet was last asked again.
    asleep: u32,
    both: Vec<f32>,
    side: Vec<f32>,
}

fn ramp(gain: &AudioParam, from: f32, to: f32, at: f64) -> Result<(), JsValue> {
    gain.cancel_scheduled_values(at)?;
    gain.set_value_at_time(from, at)?;
    gain.linear_ramp_to_value_at_time(to, at + FADE)?;
    Ok(())
}

impl Playing {
    fn new(
        rate: u32,
        held: Held,
        ahead: Arc<Ahead>,
        shared: Arc<Shared>,
    ) -> Result<Playing, (Held, JsValue)> {
        let made = || -> Result<_, JsValue> {
            let options = AudioContextOptions::new();
            options.set_sample_rate(rate as f32);
            let context = AudioContext::new_with_context_options(&options)?;
            if context.destination().max_channel_count() < 2 {
                return Err("no output device".into());
            }
            let (master, bus) = (context.create_gain()?, context.create_gain()?);
            master.gain().set_value(0.0);
            master.connect_with_audio_node(&context.destination())?;
            bus.connect_with_audio_node(&master)?;
            let _ = context.resume()?;
            Ok((context, master, bus))
        };
        match made() {
            Ok((context, master, bus)) => Ok(Playing {
                context,
                rate,
                master,
                bus,
                old: Vec::new(),
                held,
                ahead,
                shared,
                until: None,
                loud: 0.0,
                pause: None,
                delay: (0.0, 0.0),
                asleep: 0,
                both: vec![0.0; 2 * BLOCK],
                side: vec![0.0; BLOCK],
            }),
            Err(why) => Err((held, why)),
        }
    }

    fn turn(&mut self) -> Result<(), JsValue> {
        let now = self.context.current_time();
        if self.pauses(now)? {
            return Ok(());
        }
        // (A browser lets a page sound only once its visitor has touched it, and
        // does not say when: asked twice a second.)
        if self.context.state() == AudioContextState::Suspended {
            self.asleep += 1;
            if self.asleep % 60 == 1 {
                let _ = self.context.resume()?;
            }
        } else {
            self.asleep = 0;
        }
        let loud = f32::from_bits(self.ahead.gain.load(Ordering::Relaxed)).clamp(0.0, 1.0);
        if loud != self.loud {
            ramp(&self.master.gain(), self.loud, loud, now)?;
            self.loud = loud;
        }
        if self.ahead.cut.swap(false, Ordering::AcqRel) {
            let next = self.context.create_gain()?;
            next.connect_with_audio_node(&self.master)?;
            let bus = std::mem::replace(&mut self.bus, next);
            ramp(&bus.gain(), 1.0, 0.0, now)?;
            self.old.push((bus, now + 2.0 * FADE));
            self.until = None;
        }
        for (bus, _) in self.old.extract_if(.., |(_, silent)| *silent < now) {
            bus.disconnect()?;
        }
        // (Asked for nothing, the source lets go of what it must not play
        // any more, and says how much is ready.)
        self.held.run(&mut []);
        let block = BLOCK as f64 / f64::from(self.rate);
        for _ in 0..(AHEAD / block).ceil() as usize {
            let left = self.until.map(|until| until - now);
            // (The first only with some more behind it: the page may be at
            // something else when the second is due.)
            let blocks = if left.is_some() { 1 } else { FIRST_BLOCKS };
            let ready = self.ahead.stock.load(Ordering::Relaxed) >= blocks * BLOCK as u64;
            // (Short, and the sound about to end: what there is, faded out.)
            let must = left.is_some_and(|left| (0.0..block).contains(&left));
            if left.is_some_and(|left| left >= AHEAD) || !(ready || must) {
                break;
            }
            let start = self.until.filter(|until| *until > now);
            self.hand_over(start.unwrap_or(now + FIRST))?;
        }
        // (While it waits for a first block, what is heard stands still.)
        if let Some(until) = self.until {
            let left = (until - now).max(0.0) + self.card_delay(now);
            let nanos = (left.max(0.0) * 1e9) as u64;
            self.shared.latency.store(nanos.max(1), Ordering::Relaxed);
        }
        Ok(())
    }

    /// How much later the sound card plays than the page's clock of the sound
    /// says (seconds).
    ///
    /// Asked seldom: Firefox stops the page's one thread until its process for
    /// the sound answers, and on a busy machine that may take long, or for ever.
    fn card_delay(&mut self, now: f64) -> f64 {
        const FIRST_ASKED: f64 = 1.0;
        const ASKED_EVERY: f64 = 5.0;
        let (delay, next) = self.delay;
        if now < next.max(FIRST_ASKED) {
            return delay;
        }
        let asked = |name: &str| {
            let said = js_sys::Reflect::get(&self.context, &name.into()).ok();
            said.and_then(|d| d.as_f64()).filter(|d| d.is_finite())
        };
        let delay = asked("baseLatency").unwrap_or(0.0) + asked("outputLatency").unwrap_or(0.0);
        self.delay = (delay, now + ASKED_EVERY);
        delay
    }

    /// Whether it stands still: faded first, then the page's own clock of
    /// the sound is stopped, and goes on from the very same place.
    fn pauses(&mut self, now: f64) -> Result<bool, JsValue> {
        let asked = self.ahead.held.load(Ordering::Relaxed);
        match (asked, self.pause) {
            (true, None) => {
                ramp(&self.master.gain(), self.loud, 0.0, now)?;
                self.pause = Some(now + FADE);
            }
            (true, Some(still)) if now >= still => {
                let _ = self.context.suspend()?;
                self.pause = Some(f64::INFINITY);
            }
            (true, Some(_)) => {}
            (false, Some(_)) => {
                let _ = self.context.resume()?;
                ramp(&self.master.gain(), 0.0, self.loud, now)?;
                self.pause = None;
            }
            (false, None) => {}
        }
        Ok(asked)
    }

    /// One block, to sound from `start` on.
    fn hand_over(&mut self, start: f64) -> Result<(), JsValue> {
        self.held.run(&mut self.both);
        let rate = self.rate as f32;
        let buffer = self.context.create_buffer(2, BLOCK as u32, rate)?;
        for channel in 0..2 {
            let frames = self.both.as_chunks::<2>().0;
            for (to, frame) in self.side.iter_mut().zip(frames) {
                *to = frame.get(channel).copied().unwrap_or(0.0);
            }
            buffer.copy_to_channel(&self.side, channel as i32)?;
        }
        let source = self.context.create_buffer_source()?;
        source.set_buffer(Some(&buffer));
        source.connect_with_audio_node(&self.bus)?;
        source.start_with_when(start)?;
        self.until = Some(start + BLOCK as f64 / f64::from(self.rate));
        Ok(())
    }
}
