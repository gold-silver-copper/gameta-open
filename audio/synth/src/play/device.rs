//! Audio output through cpal: the system's default output device, fed from
//! cpal's own audio thread. Set `GAMETA_MUTE=1` to turn sound off, which
//! automated runs should always do.
//!
//! A source renders interleaved stereo at its own rate (fusion's is 44.1 kHz).
//! The device is opened at that rate in stereo with float samples, and the
//! source writes straight into the device's buffer. Only a device that
//! refuses that gets its configs listed, and the source resampled (linear) to
//! the one it takes. No device, or one that refuses every stream, means
//! silence: [`stream`] gives `None`. A device that goes away while playing
//! (unplugged, the sound server restarted) is opened again, up to [`TRIES`]
//! times a second apart, with the same source; [`Output::state`] says how
//! that is going.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, FromSample, SampleFormat, SizedSample, StreamConfig};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

/// Tries at opening a lost device again before going silent for good.
pub const TRIES: u32 = 5;
/// The wait before each of those tries.
const RETRY_WAIT: Duration = Duration::from_secs(1);
/// How often the thread that keeps the stream looks at it.
const LOOK: Duration = Duration::from_millis(50);
/// How long the thread keeping the stream waits for a closed stream's
/// callback to hand its feed back.
const BACK: Duration = Duration::from_secs(1);
/// Source samples the resampler holds at most (stereo, so half as many
/// frames): set aside when the stream opens, never grown in the callback.
const HAVE: usize = 1 << 16;

/// What an output is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The source is heard.
    Playing,
    /// The device went away; it is being opened again.
    Reopening,
    /// The initial retries failed. A [`stream_to`] output keeps retrying.
    Failed,
    /// The source returned false: finished.
    Done,
}

impl State {
    fn from_u8(v: u8) -> State {
        match v {
            0 => State::Playing,
            1 => State::Reopening,
            2 => State::Failed,
            _ => State::Done,
        }
    }
}

/// A playing output, to ask how it is doing. Dropping it changes nothing:
/// the output plays until its source returns false.
#[derive(Clone, Debug)]
pub struct Output {
    shared: Arc<Shared>,
}

impl Output {
    pub fn state(&self) -> State {
        State::from_u8(self.shared.state.load(Ordering::Acquire))
    }

    /// Underruns and overruns the device reported while it went on playing.
    pub fn xruns(&self) -> u64 {
        self.shared.xruns.load(Ordering::Relaxed)
    }

    /// How long after a callback its sound reaches the device, as the
    /// device last reported; None before it has said.
    pub fn latency(&self) -> Option<Duration> {
        match self.shared.latency.load(Ordering::Relaxed) {
            0 => None,
            n => Some(Duration::from_nanos(n)),
        }
    }
}

/// What the audio callback, the thread keeping the stream and [`Output`]
/// share.
#[derive(Debug)]
pub(super) struct Shared {
    state: AtomicU8,
    /// The stream failed while playing (raised by cpal's error callback).
    pub(super) broken: AtomicBool,
    /// The source returned false.
    done: AtomicBool,
    /// The device's reported latency in nanoseconds; 0 not known.
    pub(super) latency: AtomicU64,
    /// Underruns and overruns the device reported (it went on playing).
    xruns: AtomicU64,
}

impl Shared {
    fn set(&self, state: State) {
        self.state.store(state as u8, Ordering::Release);
    }
}

/// What a program and an output that keeps sound ahead tell each other (a
/// browser's: any other plays what it is handed at once, and [`Ahead::keeps`]
/// stays false).
#[derive(Default)]
pub struct Ahead {
    /// Told by the output: it does the pausing, the loudness and the taking
    /// back below; the source leaves them to it.
    pub keeps: AtomicBool,
    /// Asked of it: what was handed over and is not heard yet falls silent, and
    /// what the source gives next sounds at once. (The source lets go of what
    /// belongs before it.) It clears this.
    pub cut: AtomicBool,
    /// To stand still, and to go on from there.
    pub held: AtomicBool,
    /// How loud (f32 bits).
    pub gain: AtomicU32,
    /// Told by the source each time it is called: the frames it has ready.
    pub stock: AtomicU64,
    /// Told by the output: when all it handed over has sounded (none: it stands
    /// still, or nothing has yet).
    ends: Mutex<Option<web_time::Instant>>,
}

impl Ahead {
    /// The output has handed over sound for so long from now on.
    pub fn sounds_for(&self, left: Option<Duration>) {
        let ends = left.map(|left| web_time::Instant::now() + left);
        *self.ends.lock().unwrap_or_else(PoisonError::into_inner) = ends;
    }

    /// Whether something sounds, and less than `than` of it is handed over.
    pub fn is_short(&self, than: Duration) -> bool {
        let ends = *self.ends.lock().unwrap_or_else(PoisonError::into_inner);
        ends.is_some_and(|ends| ends.saturating_duration_since(web_time::Instant::now()) < than)
    }
}

pub(crate) type Source = Box<dyn FnMut(&mut [f32]) -> bool + Send>;

/// What the audio callback runs: the source, and what turns its frames into
/// the device's when the device would not take them as they are.
pub(super) struct Feed {
    source: Source,
    shared: Arc<Shared>,
    /// Told each time a stream of the source begins: the device's first,
    /// and each one after the device came back ([`stream`]).
    begun: Arc<AtomicBool>,
    /// The source's frames per second, and the device's.
    from: f64,
    to: f64,
    /// Rendered source frames not yet used (stereo, interleaved), and how far
    /// into them the device's next frame falls (in source frames).
    have: Vec<f32>,
    at: f64,
}

impl Feed {
    /// Starts over for a device running at `to` frames a second.
    pub(super) fn restart(&mut self, to: u32) {
        self.to = f64::from(to.max(1));
        self.at = 0.0;
        self.have.clear();
    }

    /// Runs the source once, on a zeroed `out`, unless it is finished.
    fn run(&mut self, out: &mut [f32]) {
        out.fill(0.0);
        if !self.shared.done.load(Ordering::Relaxed) && !(self.source)(out) {
            self.shared.done.store(true, Ordering::Relaxed);
        }
    }

    /// Fills `out` (`channels` a frame) with the source resampled to the
    /// device's rate. Allocates nothing: what the source renders goes into
    /// `have`, which never grows past what [`stream`] set aside.
    fn fill<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T], channels: usize) {
        let channels = channels.max(1);
        let frames = out.len() / channels;
        let step = self.from / self.to;
        // Source frames this callback reads: up to the last one it touches,
        // plus one for the interpolation.
        let need = ((self.at + frames as f64 * step).ceil() as usize + 2).min(HAVE / 2);
        let old = self.have.len();
        if need * 2 > old {
            self.have.resize(need * 2, 0.0);
            let mut fresh = std::mem::take(&mut self.have);
            if let Some(tail) = fresh.get_mut(old..) {
                self.run(tail);
            }
            self.have = fresh;
        }
        let frame = |i: usize| -> [f32; 2] {
            let l = self.have.get(i * 2).copied().unwrap_or(0.0);
            let r = self.have.get(i * 2 + 1).copied().unwrap_or(0.0);
            [l, r]
        };
        let mut at = self.at;
        for chunk in out.chunks_mut(channels) {
            let i = at as usize;
            let k = (at - i as f64) as f32;
            let ([l0, r0], [l1, r1]) = (frame(i), frame(i + 1));
            let (l, r) = (l0 + (l1 - l0) * k, r0 + (r1 - r0) * k);
            put(chunk, l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0));
            at += step;
        }
        // Keep the frame under `at` (the next interpolation's left side).
        let used = (at as usize).min(self.have.len() / 2);
        self.have.drain(..used * 2);
        self.at = at - used as f64;
    }
}

/// One device frame: left and right, mono as their mean, extra channels silent.
fn put<T: SizedSample + FromSample<f32>>(frame: &mut [T], l: f32, r: f32) {
    match frame {
        [m] => *m = T::from_sample((l + r) * 0.5),
        [a, b, rest @ ..] => {
            *a = T::from_sample(l);
            *b = T::from_sample(r);
            silence(rest);
        }
        [] => {}
    }
}

fn silence<T: SizedSample + FromSample<f32>>(out: &mut [T]) {
    for s in out {
        *s = T::from_sample(0.0f32);
    }
}

/// The feed while a stream plays it. The stream's callback owns it outright
/// (no lock); when the stream is dropped, so is its callback, and this hands
/// the feed back to the thread keeping the stream, for the next stream.
pub(super) struct Held {
    feed: Option<Feed>,
    home: mpsc::SyncSender<Feed>,
}

impl Held {
    pub(super) fn run(&mut self, out: &mut [f32]) {
        match &mut self.feed {
            Some(f) => f.run(out),
            None => out.fill(0.0),
        }
    }

    fn fill<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T], channels: usize) {
        match &mut self.feed {
            Some(f) => f.fill(out, channels),
            None => silence(out),
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(f) = self.feed.take() {
            // A channel of one, empty while a stream holds the feed.
            let _ = self.home.try_send(f);
        }
    }
}

/// Where a feed comes back to when its stream closes.
pub(super) struct Home {
    send: mpsc::SyncSender<Feed>,
    back: mpsc::Receiver<Feed>,
}

impl Home {
    fn new() -> Home {
        let (send, back) = mpsc::sync_channel(1);
        Home { send, back }
    }

    pub(super) fn hold(&self, feed: Feed) -> Held {
        // (Held for a stream that is to begin: its source is told.)
        feed.begun.store(true, Ordering::Release);
        Held {
            feed: Some(feed),
            home: self.send.clone(),
        }
    }

    /// The feed, once the stream (or a stream that failed to open) let go.
    fn back(&self) -> Option<Feed> {
        // (A browser has one thread: the feed is back already or never, and
        // std has no clock there to wait by.)
        if cfg!(target_family = "wasm") {
            return self.back.try_recv().ok();
        }
        self.back.recv_timeout(BACK).ok()
    }
}

/// Where the sound goes, including the null device and test stand-in.
pub(super) trait Device {
    type Stream;
    /// Opens a playing stream whose callback runs `feed` (rendering at
    /// `rate`, the source's). The callback owns the feed through
    /// [`Home::hold`]; on failure it comes back to `home`. The stream raises
    /// `shared.broken` if it fails while playing.
    fn open(
        &mut self,
        rate: u32,
        feed: Feed,
        home: &Home,
        shared: &Arc<Shared>,
    ) -> Result<Self::Stream, String>;
}

/// An output device of cpal's default host (ALSA on Linux, which PipeWire
/// and PulseAudio serve through their plugins): the one whose name holds
/// `named`, or the default one.
struct Cpal {
    named: Option<String>,
}

/// The output devices cpal's default host offers, by name.
pub fn devices() -> Vec<String> {
    let Ok(all) = cpal::default_host().output_devices() else {
        return Vec::new();
    };
    all.filter_map(|d| d.description().ok().map(|n| n.name().to_owned()))
        .collect()
}

impl Device for Cpal {
    type Stream = cpal::Stream;

    fn open(
        &mut self,
        rate: u32,
        mut feed: Feed,
        home: &Home,
        shared: &Arc<Shared>,
    ) -> Result<cpal::Stream, String> {
        let host = cpal::default_host();
        let found = match &self.named {
            None => host.default_output_device(),
            Some(name) => host.output_devices().ok().and_then(|mut all| {
                all.find(|d| {
                    d.description()
                        .is_ok_and(|n| n.name().contains(name.as_str()))
                })
            }),
        };
        let Some(device) = found else {
            drop(home.hold(feed));
            return Err(match &self.named {
                None => "no output device".into(),
                Some(name) => format!("no output device named {name:?}"),
            });
        };
        feed.restart(rate);
        let direct = StreamConfig {
            channels: 2,
            sample_rate: rate,
            buffer_size: BufferSize::Default,
        };
        let stream = match direct_stream(&device, direct, home.hold(feed), shared) {
            Ok(s) => s,
            Err(refused) => {
                let mut feed = home.back().ok_or("the feed did not come back")?;
                let supported = match config(&device, rate) {
                    Ok(c) => c,
                    Err(e) => {
                        drop(home.hold(feed));
                        return Err(format!("{refused}; then {e}"));
                    }
                };
                let config = supported.config();
                feed.restart(config.sample_rate);
                let held = home.hold(feed);
                match supported.sample_format() {
                    SampleFormat::F32 => resampled::<f32>(&device, config, held, shared),
                    SampleFormat::I16 => resampled::<i16>(&device, config, held, shared),
                    SampleFormat::I32 => resampled::<i32>(&device, config, held, shared),
                    SampleFormat::U16 => resampled::<u16>(&device, config, held, shared),
                    other => Err(format!("the device takes {other} samples")),
                }?
            }
        };
        stream.play().map_err(|e| e.to_string())?;
        Ok(stream)
    }
}

/// A config the device takes, listed only when the direct one was refused:
/// the source's rate in stereo if it has one (float samples first), else
/// the device's own default.
fn config(device: &cpal::Device, rate: u32) -> Result<cpal::SupportedStreamConfig, String> {
    let wanted = device.supported_output_configs().ok().and_then(|configs| {
        let mut fits: Vec<_> = configs
            .filter(|c| c.min_sample_rate() <= rate && rate <= c.max_sample_rate())
            .collect();
        fits.sort_by_key(|c| (c.channels() != 2, c.sample_format() != SampleFormat::F32));
        fits.into_iter().next().map(|c| c.with_sample_rate(rate))
    });
    match wanted {
        Some(c) => Ok(c),
        None => device.default_output_config().map_err(|e| e.to_string()),
    }
}

/// cpal's error callback: anything but a late buffer or a followed route
/// change means the stream is gone.
fn on_error(shared: &Arc<Shared>) -> impl FnMut(cpal::Error) + Send + 'static {
    let shared = Arc::clone(shared);
    move |e: cpal::Error| {
        use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
        if matches!(e.kind(), Xrun) {
            shared.xruns.fetch_add(1, Ordering::Relaxed);
        } else if !matches!(e.kind(), DeviceChanged | RealtimeDenied) {
            shared.broken.store(true, Ordering::Relaxed);
        }
    }
}

/// Keeps the device's reported latency where [`Output::latency`] reads it.
fn note_latency(shared: &Shared, info: &cpal::OutputCallbackInfo) {
    let t = info.timestamp();
    let nanos = t.playback.duration_since(t.callback).as_nanos();
    shared
        .latency
        .store(u64::try_from(nanos).unwrap_or(0), Ordering::Relaxed);
}

/// The stream at the source's own rate, stereo float: the source writes the
/// device's buffer itself.
fn direct_stream(
    device: &cpal::Device,
    config: StreamConfig,
    mut held: Held,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream, String> {
    let noted = Arc::clone(shared);
    device
        .build_output_stream(
            config,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                note_latency(&noted, info);
                held.run(out);
            },
            on_error(shared),
            None,
        )
        .map_err(|e| e.to_string())
}

/// A stream in a config the device chose: the source resampled to it.
fn resampled<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    mut held: Held,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream, String> {
    let channels = usize::from(config.channels.max(1));
    let noted = Arc::clone(shared);
    device
        .build_output_stream(
            config,
            move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
                note_latency(&noted, info);
                held.fill(out, channels);
            },
            on_error(shared),
            None,
        )
        .map_err(|e| e.to_string())
}

/// Keeps the stream playing until the source is done, and opens it again
/// when it breaks. A cpal stream may not leave the thread that made it, so
/// this thread owns it for its whole life; the feed goes from one stream's
/// callback to the next through `home`, never shared.
fn keep<D: Device>(
    mut device: D,
    rate: u32,
    feed: Feed,
    shared: Arc<Shared>,
    (wait, forever): (Duration, bool),
    opened: mpsc::SyncSender<bool>,
) {
    let home = Home::new();
    let mut stream = match device.open(rate, feed, &home, &shared) {
        Ok(s) => {
            let _ = opened.send(true);
            s
        }
        Err(why) => {
            eprintln!("sound: silent ({why})");
            let _ = opened.send(false);
            return;
        }
    };
    loop {
        std::thread::sleep(LOOK);
        if shared.done.load(Ordering::Relaxed) {
            shared.set(State::Done);
            return;
        }
        if !shared.broken.load(Ordering::Relaxed) {
            continue;
        }
        drop(stream);
        shared.broken.store(false, Ordering::Relaxed);
        shared.set(State::Reopening);
        match reopen(&mut device, rate, &home, &shared, wait) {
            Some(s) => {
                stream = s;
                shared.set(State::Playing);
            }
            None if forever => {
                shared.set(State::Failed);
                match again(&mut device, rate, &home, &shared) {
                    Some(s) => {
                        stream = s;
                        shared.set(State::Playing);
                    }
                    None => return,
                }
            }
            None => {
                shared.set(State::Failed);
                return;
            }
        }
    }
}

/// After the tries, on and on: every [`AGAIN`], until the device opens or
/// the source is done (none then).
fn again<D: Device>(
    device: &mut D,
    rate: u32,
    home: &Home,
    shared: &Arc<Shared>,
) -> Option<D::Stream> {
    let mut feed = home.back()?;
    loop {
        std::thread::sleep(AGAIN);
        if shared.done.load(Ordering::Relaxed) {
            shared.set(State::Done);
            return None;
        }
        match device.open(rate, feed, home, shared) {
            Ok(s) => return Some(s),
            Err(_) => feed = home.back()?,
        }
    }
}

/// How long an output that keeps trying waits between tries, once its
/// first [`TRIES`] have failed.
const AGAIN: Duration = Duration::from_secs(5);

/// Up to [`TRIES`] tries at opening the device again, `wait` before each,
/// each with the feed the last stream handed back.
fn reopen<D: Device>(
    device: &mut D,
    rate: u32,
    home: &Home,
    shared: &Arc<Shared>,
    wait: Duration,
) -> Option<D::Stream> {
    let mut why = String::from("the feed did not come back");
    for _ in 0..TRIES {
        std::thread::sleep(wait);
        let Some(feed) = home.back() else { break };
        match device.open(rate, feed, home, shared) {
            Ok(s) => return Some(s),
            Err(e) => why = e,
        }
    }
    eprintln!("sound: silent, the device is gone ({why})");
    None
}

fn start<D: Device + Send + 'static>(
    device: D,
    rate: u32,
    (source, begun): (Source, Arc<AtomicBool>),
    wait: (Duration, bool),
) -> Option<Output> {
    let shared = Arc::new(Shared {
        state: AtomicU8::new(State::Playing as u8),
        broken: AtomicBool::new(false),
        done: AtomicBool::new(false),
        latency: AtomicU64::new(0),
        xruns: AtomicU64::new(0),
    });
    let rate = rate.max(1);
    let feed = Feed {
        source,
        begun,
        shared: Arc::clone(&shared),
        from: f64::from(rate),
        to: f64::from(rate),
        have: Vec::with_capacity(HAVE),
        at: 0.0,
    };
    // (A browser has no thread to keep the stream on, and its output does
    // not go away: the stream is opened here and plays as long as the page.
    // A source that is a program's own engine, and its clock, plays to
    // nobody where the visitor has no output.)
    #[cfg(target_family = "wasm")]
    {
        let (mut device, home) = (device, Home::new());
        match device.open(rate, feed, &home, &shared) {
            Ok(stream) => std::mem::forget(stream),
            Err(_) => {
                let feed = home.back().filter(|_| wait.1)?;
                let mut nobody = Null {
                    frames: 512,
                    rate: None,
                };
                std::mem::forget(nobody.open(rate, feed, &home, &shared).ok()?);
            }
        }
        Some(Output { shared })
    }
    #[cfg(not(target_family = "wasm"))]
    kept_open(device, rate, feed, shared, wait)
}

/// Opens `device` on a thread that keeps it open; none when it will not.
#[cfg_attr(target_family = "wasm", allow(dead_code))]
fn kept_open<D: Device + Send + 'static>(
    device: D,
    rate: u32,
    feed: Feed,
    shared: Arc<Shared>,
    wait: (Duration, bool),
) -> Option<Output> {
    let (opened, said) = mpsc::sync_channel(1);
    let kept = Arc::clone(&shared);
    std::thread::Builder::new()
        .name("audio-out".into())
        .spawn(move || keep(device, rate, feed, kept, wait, opened))
        .ok()?;
    said.recv().unwrap_or(false).then_some(Output { shared })
}

/// Streams sound from your own synth: `source` fills interleaved stereo
/// samples (-1..1, on a zeroed buffer) at `rate` frames a second, as many as
/// each audio callback needs, and returns false to stop. It runs on the
/// audio thread, so it must not wait on locks others hold for long.
/// `None`, and `source` never runs, if `GAMETA_MUTE` is set or no device
/// will play. `begun` is set each time a stream of `source` begins, before
/// its first callback: when the device opens, and each time it comes back
/// (it may then be another device, with other buffers). The source reads
/// and clears it.
pub(crate) fn stream(rate: u32, source: Source, begun: Arc<AtomicBool>) -> Option<Output> {
    if std::env::var_os("GAMETA_MUTE").is_some() {
        return None;
    }
    start(
        Cpal { named: None },
        rate,
        (source, begun),
        (RETRY_WAIT, false),
    )
}

/// Streams `source` straight to an output device: the one whose name holds
/// `named`, or the default one. `source` fills interleaved
/// stereo samples (on a zeroed buffer) at `rate` frames a second, as many
/// as each callback asks, on the audio thread, and returns false to stop;
/// the device is opened again if it goes away, as long as the program
/// runs ([`State::Failed`] while the first tries have failed, a try every
/// five seconds after). `begun` is set as each stream begins (what it plays
/// then follows silence). For a program whose one sound is its own engine
/// (no [`crate::play::Out`] beside it). `None`, and `source` never runs, if
/// `GAMETA_MUTE` is set or no device will play. An output that keeps sound
/// ahead is told by `ahead` what to do with it.
pub fn stream_to(
    named: Option<&str>,
    rate: u32,
    begun: Arc<AtomicBool>,
    ahead: Arc<Ahead>,
    source: impl FnMut(&mut [f32]) -> bool + Send + 'static,
) -> Option<Output> {
    if std::env::var_os("GAMETA_MUTE").is_some() {
        return None;
    }
    // (A page has the one output its visitor chose.)
    #[cfg(target_family = "wasm")]
    let (_, device) = (named, super::web::Web { ahead });
    #[cfg(not(target_family = "wasm"))]
    let (_, device) = (
        ahead,
        Cpal {
            named: named.map(str::to_owned),
        },
    );
    start(device, rate, (Box::new(source), begun), (RETRY_WAIT, true))
}

/// A device that plays nothing, at a device's pace: the stream runs on its
/// own thread (in a browser on the page's timer), calling the same callback
/// body a sound card's stream runs
/// (the source at its own rate, or resampled to `device_rate` when one is
/// given, `frames` device frames a callback), one buffer's time apart. For
/// soaks and runs where nothing may be heard. A call that ends late is not
/// made up for: the next one is a period after it, as a card's would be
/// after an underrun.
pub fn null(
    rate: u32,
    frames: usize,
    device_rate: Option<u32>,
    begun: Arc<AtomicBool>,
    source: impl FnMut(&mut [f32]) -> bool + Send + 'static,
) -> Option<Output> {
    let device = Null {
        frames: frames.clamp(1, HAVE / 4),
        rate: device_rate,
    };
    start(device, rate, (Box::new(source), begun), (RETRY_WAIT, true))
}

/// The null device: what [`null`] opens.
struct Null {
    frames: usize,
    rate: Option<u32>,
}

/// A null stream's thread; dropping it stops the thread (and drops its
/// callback there, as cpal's own thread does).
struct NullStream {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for NullStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Device for Null {
    type Stream = NullStream;

    fn open(
        &mut self,
        rate: u32,
        mut feed: Feed,
        home: &Home,
        shared: &Arc<Shared>,
    ) -> Result<NullStream, String> {
        let to = self.rate.unwrap_or(rate).max(1);
        feed.restart(to);
        let mut held = home.hold(feed);
        let (frames, direct) = (self.frames, to == rate);
        let period = Duration::from_secs_f64(frames as f64 / f64::from(to));
        shared.latency.store(
            u64::try_from(period.as_nanos()).unwrap_or(0),
            Ordering::Relaxed,
        );
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = Arc::clone(&stop);
        // Allocate the device buffer before starting the audio thread.
        let mut out = vec![0.0f32; 2 * frames];
        let mut next = web_time::Instant::now();
        // One callback, and how long until the next; none once stopped.
        #[cfg_attr(target_family = "wasm", allow(unused_mut))]
        let mut turn = move || {
            if stopped.load(Ordering::Relaxed) {
                return None;
            }
            if direct {
                held.run(&mut out);
            } else {
                held.fill::<f32>(&mut out, 2);
            }
            next += period;
            let now = web_time::Instant::now();
            let wait = next.checked_duration_since(now);
            if wait.is_none() {
                next = now;
            }
            Some(wait.unwrap_or_default())
        };
        #[cfg(target_family = "wasm")]
        let thread = {
            if !work::again("audio-null", turn) {
                return Err("the page has no timer".into());
            }
            None
        };
        #[cfg(not(target_family = "wasm"))]
        let thread = std::thread::Builder::new()
            .name("audio-null".into())
            .spawn(move || {
                while let Some(wait) = turn() {
                    std::thread::sleep(wait);
                }
            })
            .map(Some)
            .map_err(|e| e.to_string())?;
        Ok(NullStream { stop, thread })
    }
}

/// A stand-in output device for tests of crates built on [`stream`]: the
/// test plays the device's callback itself ([`Remote::pull`]), takes the
/// device away ([`Remote::lose`]) and decides whether opening it again works
/// ([`Remote::refuse`]). Reopen tries are 20 ms apart instead of a second.
#[cfg(test)]
pub mod test_device {
    use super::{Device, Feed, Held, Home, Output, Shared, start};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// The open stream's callback (owning its feed, as cpal's would) and
    /// what the stream reports to. The test's own lock stands in for cpal's
    /// thread owning the callback.
    type Open = Option<(Held, Arc<Shared>)>;

    #[derive(Clone, Default)]
    pub struct Remote {
        refuse: Arc<AtomicBool>,
        opens: Arc<AtomicUsize>,
        open: Arc<Mutex<Open>>,
    }

    impl Remote {
        /// Runs the device's callback once over `out` (interleaved stereo),
        /// as a playing device would; silence while the device is closed.
        pub fn pull_into(&self, out: &mut [f32]) {
            match self.open.lock().as_deref_mut() {
                Ok(Some((held, _))) => held.run(out),
                _ => out.fill(0.0),
            }
        }

        /// [`Remote::pull_into`] a new buffer of `frames` stereo frames.
        pub fn pull(&self, frames: usize) -> Vec<f32> {
            let mut out = vec![0.0f32; frames * 2];
            self.pull_into(&mut out);
            out
        }

        /// The device goes away while playing.
        pub fn lose(&self) {
            if let Ok(open) = self.open.lock()
                && let Some((_, shared)) = open.as_ref()
            {
                shared.broken.store(true, Ordering::Relaxed);
            }
        }

        /// While true, opening the device fails.
        pub fn refuse(&self, refuse: bool) {
            self.refuse.store(refuse, Ordering::Relaxed);
        }

        /// Tries at opening the device so far.
        pub fn opens(&self) -> usize {
            self.opens.load(Ordering::SeqCst)
        }
    }

    struct Stand(Remote);

    /// The open stream: dropping it drops its callback, which hands the
    /// feed back, as closing a cpal stream does.
    pub struct Stream(Remote);

    impl Drop for Stream {
        fn drop(&mut self) {
            let gone = self.0.open.lock().ok().and_then(|mut o| o.take());
            drop(gone);
        }
    }

    impl Device for Stand {
        type Stream = Stream;
        fn open(
            &mut self,
            _: u32,
            feed: Feed,
            home: &Home,
            shared: &Arc<Shared>,
        ) -> Result<Stream, String> {
            let n = self.0.opens.fetch_add(1, Ordering::SeqCst);
            let held = home.hold(feed);
            if self.0.refuse.load(Ordering::Relaxed) {
                return Err(format!("the test device refuses open {n}"));
            }
            if let Ok(mut open) = self.0.open.lock() {
                *open = Some((held, Arc::clone(shared)));
            }
            Ok(Stream(self.0.clone()))
        }
    }

    /// Waits for another thread to get somewhere: asks `there` a
    /// millisecond apart until it says yes. False after 20,000 tries. For
    /// a test's waits on the keeper thread, a music thread or a drop
    /// elsewhere: bounded by tries, with no assert on time.
    pub fn until(mut there: impl FnMut() -> bool) -> bool {
        for _ in 0..20_000 {
            if there() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        false
    }

    /// [`super::stream`] on the stand-in device that `remote` drives
    /// (`GAMETA_MUTE` is not looked at).
    pub fn stream(
        remote: &Remote,
        rate: u32,
        source: impl FnMut(&mut [f32]) -> bool + Send + 'static,
    ) -> Option<Output> {
        stream_told(remote, rate, Box::new(source), Arc::default())
    }

    /// [`stream`], and `begun` told when a stream begins, as
    /// [`super::stream`] tells it.
    pub fn stream_told(
        remote: &Remote,
        rate: u32,
        source: super::Source,
        begun: Arc<AtomicBool>,
    ) -> Option<Output> {
        let wait = Duration::from_millis(20);
        start(Stand(remote.clone()), rate, (source, begun), (wait, false))
    }
}

#[cfg(test)]
mod tests;
