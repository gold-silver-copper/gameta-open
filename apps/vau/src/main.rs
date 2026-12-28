//! vau: a radio of songs written as s-expressions, the screen the song's
//! own text, lit as it sounds and rewriting itself as it plays. N for the
//! next song, space to pause, G (or a click) for a genre or any.
//!
//! `--genre NAME --seed N` opens an exact song. `--device null [--null-rate R]
//! --headless S [--soak]` runs the radio for S seconds with no window (pressing
//! its keys, with `--soak`). `--export PATH [--seconds S]` renders offline to a
//! stereo WAV file. `--screenshot PATH --bar B [--frames N --every BARS]
//! [--size WxH] [--scale K]` draws the page B bars into its song (or N frames
//! spaced by BARS into one contact sheet), with the engine played up to that
//! moment.

mod band;
mod draw;
mod live;
mod meter;
mod moving;
mod page;
mod read;
mod view;

#[cfg(test)]
mod tests;

use band::{Selection, Tune};
use radio::sound::{Device, QUIET, makes_way, ringing};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::Duration;
use web_time::Instant;
use window::{Config, Launch, Pixels, Script, Seeded};

pub const NAME: &str = "vau";

#[derive(Clone, Debug, PartialEq)]
enum Job {
    Window,
    Export(PathBuf),
    Screenshot(PathBuf),
    ContactSuite(PathBuf),
    Headless(f64),
}

#[derive(Clone, Debug)]
struct Asked {
    job: Job,
    selection: Selection,
    seconds: Option<f64>,
    bar: f64,
    frames: Option<u32>,
    every: Option<f64>,
    size: [u32; 2],
    scale: f64,
    device: Device,
    gain: f32,
    paused: bool,
    soak: bool,
}

fn amount(flag: &str, text: &str) -> Result<f64, String> {
    match text.parse::<f64>() {
        Ok(n) if n.is_finite() && n >= 0.0 => Ok(n),
        _ => Err(format!("{flag} {text}: a number, not below zero")),
    }
}

fn parse(args: &[String]) -> Result<Asked, String> {
    let mut asked = Asked {
        job: Job::Window,
        selection: Selection::Any,
        seconds: None,
        bar: 0.0,
        frames: None,
        every: None,
        size: [1280, 800],
        scale: 1.0,
        device: Device::Default,
        gain: 0.8,
        paused: false,
        soak: false,
    };
    let mut null_rate: Option<u32> = None;
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{flag} needs a value"));
        let job = match flag.as_str() {
            "--genre" => {
                let v = value()?;
                let all: Vec<_> = Selection::all().map(Selection::name).collect();
                asked.selection = Selection::named(v)
                    .ok_or_else(|| format!("--genre {}, not {v:?}", all.join(" or ")))?;
                None
            }
            "--export" => Some(Job::Export(value()?.into())),
            "--screenshot" => Some(Job::Screenshot(value()?.into())),
            "--contact-suite" => Some(Job::ContactSuite(value()?.into())),
            "--headless" => Some(Job::Headless(amount(flag, value()?)?)),
            "--seconds" => {
                asked.seconds = Some(amount(flag, value()?)?);
                None
            }
            "--bar" => {
                asked.bar = amount(flag, value()?)?;
                None
            }
            "--frames" => {
                let v = value()?;
                let n: u32 = v.parse().map_err(|_| format!("--frames N, not {v:?}"))?;
                if n == 0 {
                    return Err(format!("--frames {v}: a number above zero"));
                }
                asked.frames = Some(n);
                None
            }
            "--every" => {
                let e = amount(flag, value()?)?;
                if e <= 0.0 {
                    return Err("--every: a number above zero".into());
                }
                asked.every = Some(e);
                None
            }
            "--size" => {
                let v = value()?;
                let size = v
                    .split_once('x')
                    .and_then(|(w, h)| Some([w.parse::<u32>().ok()?, h.parse::<u32>().ok()?]));
                asked.size = size
                    .filter(|[w, h]| *w > 0 && *h > 0)
                    .ok_or_else(|| format!("--size {v}: as 1280x800"))?;
                None
            }
            "--scale" => {
                asked.scale = amount(flag, value()?)?.max(0.25);
                None
            }
            "--device" => {
                asked.device = match value()?.as_str() {
                    "null" => Device::Null(None),
                    name => Device::Named(name.to_owned()),
                };
                None
            }
            "--null-rate" => {
                let v = value()?;
                let r: u32 = v.parse().map_err(|_| format!("--null-rate R, not {v:?}"))?;
                if r == 0 {
                    return Err(format!("--null-rate {v}: a number above zero"));
                }
                null_rate = Some(r);
                None
            }
            "--gain" => {
                asked.gain = (amount(flag, value()?)? as f32).min(1.0);
                None
            }
            "--paused" => {
                asked.paused = true;
                None
            }
            "--soak" => {
                asked.soak = true;
                None
            }
            other => {
                return Err(format!(
                    "unknown argument {other:?} (see the top of main.rs)"
                ));
            }
        };
        if let Some(job) = job {
            if asked.job != Job::Window {
                return Err(format!("{flag}: one job at a time"));
            }
            asked.job = job;
        }
    }
    if let Some(r) = null_rate {
        match &mut asked.device {
            Device::Null(to) => *to = Some(r),
            _ => return Err("--null-rate goes with --device null".into()),
        }
    }
    if asked.seconds.is_some() && !matches!(asked.job, Job::Export(_)) {
        return Err("--seconds goes with --export".into());
    }
    if (asked.frames.is_some() || asked.every.is_some())
        && !matches!(asked.job, Job::Screenshot(_) | Job::ContactSuite(_))
    {
        return Err("--frames and --every go with --screenshot".into());
    }
    Ok(asked)
}

fn fresh(path: &Path, what: &str) -> Result<(), String> {
    match path.exists() {
        true => Err(format!(
            "{} is there already: {what} never writes over a file",
            path.display()
        )),
        false => Ok(()),
    }
}

/// The song rendered offline to a stereo WAV file at `path`: all of it until it
/// has rung out, as the radio plays it, or its first `seconds`.
fn export(tune: Tune, path: &Path, seconds: Option<f64>) -> Result<(), String> {
    fresh(path, "an export")?;
    let w = tune.write(false, &mut compose::pattern::lower::Tapes::default())?;
    let rate = f64::from(w.song.rate());
    let late = w.song.latency() as usize;
    let end = (w.sheet.seconds() * rate).round() as u64;
    let most = makes_way(end, u64::MAX, rate);
    let most = seconds.map_or(most, |s| most.min((s * rate).round() as u64)) as usize;
    let mut all = synth::mixer::render(&w.song, most + late, 2).map_err(|e| format!("{e:?}"))?;
    let audio = all.get_mut(2 * late..).unwrap_or(&mut []);
    let mut loud = 0;
    for (n, f) in (0u64..).zip(audio.as_chunks_mut::<2>().0) {
        if f.iter().any(|x| x.abs() > QUIET) {
            loud = n;
        }
        *f = f.map(|x| x * ringing(n, end, rate));
    }
    let frames = most.min(makes_way(end, loud, rate) as usize);
    let audio = audio.get(..2 * frames).unwrap_or(&[]);
    let said = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut out = synth::play::wav::Writer::create_new(path).map_err(said)?;
    let wrote = out.push(audio).and_then(|()| out.finish());
    if wrote.is_err() {
        let _ = std::fs::remove_file(path);
    }
    wrote.map_err(said)?;
    println!(
        "exported {} ({:.1} s of {} {}, {:.0} bpm)",
        path.display(),
        frames as f64 / rate,
        tune.genre,
        tune.number,
        w.sheet.bpm
    );
    Ok(())
}

/// One frame's bar and measured real audio peaks for a contact sheet.
struct FrameSnap {
    bar: f64,
    level: f32,
    player_levels: Vec<f32>,
}

static FILM_PEAK: AtomicU32 = AtomicU32::new(0);

fn film_ear(frames: &[[f32; 2]]) {
    let mut peak = 0.0f32;
    for [l, r] in frames {
        peak = peak.max(l.abs()).max(r.abs());
    }
    if peak.is_finite() {
        FILM_PEAK.fetch_max(peak.to_bits(), Ordering::Relaxed);
    }
}

/// Pumps `tune` once from bar 0 through `bars` (sorted ascending) and captures
/// real audio levels at each bar.
fn sample_film(tune: Tune, bars: &[f64]) -> Result<(Arc<page::Page>, Vec<FrameSnap>), String> {
    FILM_PEAK.store(0, Ordering::Relaxed);
    meter::reset();
    let w = tune.write(true, &mut compose::pattern::lower::Tapes::default())?;
    let page = Arc::new(w.sheet);
    let rate = compose::pattern::lower::RATE;
    let fpb = radio::Sheet::frames_per_bar(page.as_ref()).max(1.0);
    let (mut host, engine) = synth::mixer::Host::new(&radio::sound::engine_config(rate))
        .map_err(|e| format!("the engine: {e:?}"))?;
    let stats = radio::sound::Stats::new(1.0);
    let mut deck = radio::sound::Deck::new(engine, stats, rate, film_ear);
    let land = 4 * synth::song::Q as u64;
    host.seek_at(
        &w.song,
        synth::song::EngineFrame(land),
        synth::song::SongFrame(0),
    )
    .map_err(|e| format!("the engine refused the song: {e:?}"))?;
    let latency = w.song.latency() as usize;
    let max_window = ((0.08 * f64::from(rate)).round() as usize).max(synth::song::Q);
    let min_gap_frames = bars
        .windows(2)
        .filter_map(|w| match *w {
            [a, b] => Some(((b - a).max(0.0) * fpb).round() as usize),
            _ => None,
        })
        .min()
        .unwrap_or(max_window);
    let window = min_gap_frames.clamp(synth::song::Q, max_window);
    let mut block = [0.0f32; 2 * synth::song::Q];
    let mut pump = |frames: usize| {
        for _ in 0..frames.div_ceil(synth::song::Q) {
            deck.fill(&mut block);
            host.drain();
        }
    };
    pump(land as usize + latency);
    let mut pumped = 0usize;
    let n_players = page.players.len().min(meter::SLOTS);
    let mut snaps = Vec::with_capacity(bars.len());
    for &raw_bar in bars {
        let bar = raw_bar.clamp(0.0, page.bars);
        let target = (bar * fpb).round() as usize;
        if target > pumped {
            pump(target - pumped);
            pumped = target;
        }
        meter::reset();
        FILM_PEAK.store(0, Ordering::Relaxed);
        pump(window);
        pumped += window;
        snaps.push(FrameSnap {
            bar,
            level: f32::from_bits(FILM_PEAK.swap(0, Ordering::Relaxed)),
            player_levels: (0..n_players).map(meter::take_peak).collect(),
        });
    }
    Ok((page, snaps))
}

struct FilmApp {
    view: view::View,
    snaps: Vec<FrameSnap>,
    step: Arc<AtomicUsize>,
    shown: usize,
}

impl FilmApp {
    fn sync(&mut self) {
        let idx = self.step.load(Ordering::Relaxed);
        if idx != self.shown
            && let Some(snap) = self.snaps.get(idx)
        {
            self.view.bar = snap.bar;
            self.view.level = snap.level;
            self.view.player_levels.clone_from(&snap.player_levels);
            self.view.listen(0.0);
            self.shown = idx;
        }
    }
}

impl tui::App for FilmApp {
    const NAME: &'static str = crate::NAME;
    const GRID: [u16; 2] = view::LEAST;

    fn theme() -> tui::Theme {
        tui::Theme {
            foreground: gpu::rgb(view::ink::SOUNDING),
            background: gpu::rgb(view::ink::PAPER),
            ..tui::Theme::default()
        }
    }

    fn frame(&mut self, _dt: f32) {
        self.sync();
        self.view.asked.clear();
        self.view.listen(0.0);
    }

    fn event(&mut self, _event: &tui::crossterm::event::Event) {}

    fn draw(&mut self, frame: &mut tui::ratatui::Frame) {
        self.view.draw(frame);
    }

    fn nudge(&self, x: u16, y: u16) -> [i32; 2] {
        self.view.nudge(x, y)
    }

    fn under(&self, px: &dyn Fn(tui::ratatui::layout::Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        self.view.under(px, paint);
    }

    fn over(&self, px: &dyn Fn(tui::ratatui::layout::Rect) -> gpu::Rect, paint: &mut gpu::Paint) {
        self.view.over(px, paint);
    }

    fn closed(&self) -> bool {
        false
    }
}

/// Decodes an uncompressed 8-bit RGBA PNG written by `window::png::encode`.
pub(crate) fn decode_png(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let be_u32 = |s: &[u8], at: usize| -> Option<u32> {
        let b: [u8; 4] = s.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_be_bytes(b))
    };
    if bytes.get(..8) != Some(b"\x89PNG\r\n\x1a\n") {
        return Err("not a PNG".into());
    }
    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut idat = Vec::new();
    while pos + 12 <= bytes.len() {
        let len = be_u32(bytes, pos).ok_or("truncated PNG chunk length")? as usize;
        let kind = bytes.get(pos + 4..pos + 8).ok_or("truncated PNG kind")?;
        let data = bytes
            .get(pos + 8..pos + 8 + len)
            .ok_or("truncated PNG chunk")?;
        if kind == b"IHDR" && data.len() >= 13 {
            width = be_u32(data, 0).ok_or("bad IHDR width")?;
            height = be_u32(data, 4).ok_or("bad IHDR height")?;
            if data.get(8..13) != Some(&[8, 6, 0, 0, 0][..]) {
                return Err("unsupported PNG format".into());
            }
        } else if kind == b"IDAT" {
            idat.extend_from_slice(data);
        } else if kind == b"IEND" {
            break;
        }
        pos += 12 + len;
    }
    if width == 0 || height == 0 || idat.len() < 6 {
        return Err("incomplete PNG".into());
    }
    // Stored zlib stream: 2-byte header, stored deflate blocks, 4-byte adler32.
    let mut z = 2usize;
    let mut raw = Vec::new();
    while z + 5 <= idat.len().saturating_sub(4) {
        let Some(&[header, l0, l1, n0, n1]) = idat.get(z..z + 5) else {
            break;
        };
        let btype = (header >> 1) & 0b11;
        if btype != 0 {
            return Err("compressed PNG not supported by contact sheet reader".into());
        }
        let len = u16::from_le_bytes([l0, l1]) as usize;
        let nlen = u16::from_le_bytes([n0, n1]) as usize;
        if (len ^ nlen) & 0xFFFF != 0xFFFF {
            return Err("corrupt deflate block".into());
        }
        let start = z + 5;
        let block = idat
            .get(start..start + len)
            .ok_or("truncated deflate block")?;
        raw.extend_from_slice(block);
        z = start + len;
        if header & 1 == 1 {
            break;
        }
    }
    let row = width as usize * 4;
    let stride = row + 1;
    if raw.len() != stride * height as usize {
        return Err(format!(
            "PNG byte count mismatch: got {}, expected {}",
            raw.len(),
            stride * height as usize
        ));
    }
    let mut rgba = Vec::with_capacity(row * height as usize);
    for line in raw.chunks_exact(stride) {
        let Some((&filter, pixels)) = line.split_first() else {
            return Err("empty PNG scanline".into());
        };
        if filter != 0 {
            return Err("filtered PNG scanline".into());
        }
        rgba.extend_from_slice(pixels);
    }
    Ok((width, height, rgba))
}

/// Box-downsamples an RGBA picture to `(dst_w, dst_h)` and copies it into
/// `sheet` at `(ox, oy)`.
#[allow(clippy::too_many_arguments)]
fn blit_scaled(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    sheet: &mut [u8],
    sheet_w: u32,
    ox: u32,
    oy: u32,
    dst_w: u32,
    dst_h: u32,
) {
    for dy in 0..dst_h {
        let sy0 = (dy as u64 * src_h as u64 / dst_h as u64) as u32;
        let sy1 = (((dy + 1) as u64 * src_h as u64).div_ceil(dst_h as u64) as u32)
            .max(sy0 + 1)
            .min(src_h);
        for dx in 0..dst_w {
            let sx0 = (dx as u64 * src_w as u64 / dst_w as u64) as u32;
            let sx1 = (((dx + 1) as u64 * src_w as u64).div_ceil(dst_w as u64) as u32)
                .max(sx0 + 1)
                .min(src_w);
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for sy in sy0..sy1 {
                let row = sy as usize * src_w as usize * 4;
                for sx in sx0..sx1 {
                    let i = row + sx as usize * 4;
                    if let Some(&[r, g, b, a]) = src.get(i..i + 4) {
                        sum[0] += u64::from(r);
                        sum[1] += u64::from(g);
                        sum[2] += u64::from(b);
                        sum[3] += u64::from(a);
                        count += 1;
                    }
                }
            }
            let out = ((oy + dy) as usize * sheet_w as usize + (ox + dx) as usize) * 4;
            let c = count.max(1);
            if let Some(dst) = sheet.get_mut(out..out + 4) {
                dst.copy_from_slice(&[
                    (sum[0] / c) as u8,
                    (sum[1] / c) as u8,
                    (sum[2] / c) as u8,
                    (sum[3] / c) as u8,
                ]);
            }
        }
    }
}

/// Composes `tiles` (`(w, h, rgba)` all the same size) into one contact sheet
/// PNG kept under 3800 KB (at most 900,000 pixels uncompressed RGBA).
pub(crate) fn compose_contact_sheet(tiles: &[(u32, u32, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let Some(&(src_w, src_h, _)) = tiles.first() else {
        return Err("no frames for contact sheet".into());
    };
    let n = tiles.len() as u32;
    let cols = match n {
        1 => 1,
        2 => 2,
        3 | 4 => 2,
        5..=9 => 3,
        _ => (n as f64).sqrt().ceil() as u32,
    };
    let rows = n.div_ceil(cols);
    let gap = 4u32;
    // Budget <= 880_000 pixels so uncompressed RGBA PNG stays <= ~3.55 MB (< 3800 KB).
    let max_pixels = 880_000.0f64;
    let raw_w = f64::from(cols * src_w + (cols + 1) * gap);
    let raw_h = f64::from(rows * src_h + (rows + 1) * gap);
    let scale = (max_pixels / (raw_w * raw_h)).sqrt().min(1.0);
    let tile_w = ((f64::from(src_w) * scale).floor() as u32).max(64);
    let tile_h = ((f64::from(src_h) * scale).floor() as u32).max(40);
    let sheet_w = cols * tile_w + (cols + 1) * gap;
    let sheet_h = rows * tile_h + (rows + 1) * gap;
    let mut sheet = vec![0u8; sheet_w as usize * sheet_h as usize * 4];
    // Subtle dark frame separating tiles (`0x1D1B18`).
    for px in sheet.as_chunks_mut::<4>().0 {
        *px = [0x1D, 0x1B, 0x18, 0xFF];
    }
    for (i, (w, h, rgba)) in tiles.iter().enumerate() {
        let col = i as u32 % cols;
        let row = i as u32 / cols;
        let ox = gap + col * (tile_w + gap);
        let oy = gap + row * (tile_h + gap);
        blit_scaled(rgba, *w, *h, &mut sheet, sheet_w, ox, oy, tile_w, tile_h);
    }
    window::png::encode(sheet_w, sheet_h, &sheet)
}

/// Renders `bars` of `tune` into one contact sheet PNG at `path`.
fn film_sheet(asked: &Asked, tune: Tune, bars: &[f64], path: &Path) -> Result<(), String> {
    fresh(path, "a screenshot")?;
    let began = Instant::now();
    let (page, snaps) = sample_film(tune, bars)?;
    let pixels = Pixels::new(asked.size, asked.scale)?;
    let [w, h] = asked.size.map(f64::from);
    let config = Config {
        size: [w, h],
        ..Config::new(NAME)
    };
    let step = Arc::new(AtomicUsize::new(0));
    let step_app = step.clone();
    let genre = tune.genre;
    let make = move || {
        let mut view = view::View::new(Selection::Genre(genre), page.clone());
        if let Some(first) = snaps.first() {
            view.bar = first.bar;
            view.level = first.level;
            view.player_levels.clone_from(&first.player_levels);
            view.listen(0.0);
        }
        Ok(tui::Shell::new(FilmApp {
            view,
            snaps,
            step: step_app,
            shown: 0,
        }))
    };
    let mut run = Script::new(&config, make, pixels, true)?;
    let stamp = web_time::UNIX_EPOCH
        .elapsed()
        .unwrap_or_default()
        .as_nanos();
    let mut tiles = Vec::with_capacity(bars.len());
    for i in 0..bars.len() {
        step.store(i, Ordering::Relaxed);
        let tmp = std::env::temp_dir().join(format!("vau-tile-{stamp}-{i}.png"));
        let res = (|| -> Result<(u32, u32, Vec<u8>), String> {
            for line in ["frames 2".to_owned(), format!("shot {}", tmp.display())] {
                if let Some(answer) = run.command(&line, &|| false)?
                    && answer.starts_with("err")
                {
                    return Err(answer);
                }
            }
            let raw = std::fs::read(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
            decode_png(&raw)
        })();
        let _ = std::fs::remove_file(&tmp);
        tiles.push(res?);
    }
    let png = compose_contact_sheet(&tiles)?;
    std::fs::write(path, &png).map_err(|e| format!("{}: {e}", path.display()))?;
    println!(
        "saved {} ({} {} {} frames from bar {:.2}, {} KB in {:.2} s)",
        path.display(),
        tune.genre,
        tune.number,
        bars.len(),
        bars.first().copied().unwrap_or(0.0),
        png.len() / 1024,
        began.elapsed().as_secs_f64()
    );
    Ok(())
}

/// The page `asked.bar` bars into `tune`, as a PNG at `path` (or N frames
/// spaced by `--every` into one contact sheet).
fn screenshot(asked: &Asked, tune: Tune, path: &Path) -> Result<(), String> {
    if let Some(frames) = asked.frames
        && frames > 1
    {
        let every = asked.every.unwrap_or(0.5);
        let bars: Vec<f64> = (0..frames)
            .map(|k| asked.bar + f64::from(k) * every)
            .collect();
        return film_sheet(asked, tune, &bars, path);
    }
    fresh(path, "a screenshot")?;
    let began = Instant::now();
    let pixels = Pixels::new(asked.size, asked.scale)?;
    let [w, h] = asked.size.map(f64::from);
    let config = Config {
        size: [w, h],
        ..Config::new(NAME)
    };
    let bar = asked.bar;
    let make = move || live::pictured(tune, bar).map(live::Window::new);
    let mut run = Script::new(&config, make, pixels, true)?;
    for line in ["frames 3".to_owned(), format!("shot {}", path.display())] {
        if let Some(answer) = run.command(&line, &|| false)?
            && answer.starts_with("err")
        {
            return Err(answer);
        }
    }
    println!(
        "saved {} ({} {} bar {:.1} in {:.2} s)",
        path.display(),
        tune.genre,
        tune.number,
        asked.bar,
        began.elapsed().as_secs_f64()
    );
    Ok(())
}

/// The song of each genre the contact suite draws.
fn contact() -> impl Iterator<Item = (&'static str, u64)> {
    compose::vau::GENRES.into_iter().zip((57001..).step_by(10))
}

/// Generates contact sheets for every genre (drop, calm, cut, dense) plus
/// a small-window sheet into `dir`, using the songs of [`contact`].
fn contact_suite(asked: &Asked, dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (genre, seed) in contact() {
        let tune = Tune {
            genre,
            number: seed,
        };
        let piece = compose::vau::piece(genre, seed)?;
        let p = page::Page::of(tune, &piece);
        let slug = genre.replace(' ', "-");
        // Pick 6 moments across the song: calm/open, drop landing, active drop/cut, dense middle, another moment, late active.
        let calm = p
            .sections
            .iter()
            .find(|s| {
                matches!(
                    s.role,
                    compose::pattern::score::Role::Quiet | compose::pattern::score::Role::Open
                ) && s.to - s.from >= 2.0
            })
            .map_or(2.0, |s| s.from + 1.0);
        let drop_bar = p
            .sections
            .iter()
            .find(|s| s.role == compose::pattern::score::Role::Hard && s.from > 0.0)
            .map_or(p.bars * 0.35, |s| s.from);
        let cut_bar = p
            .captions
            .iter()
            .find(|c| {
                c.from >= 4.0
                    && !moving::word(
                        &c.rows
                            .first()
                            .map(|r| r.iter().collect::<String>())
                            .unwrap_or_default(),
                    )
                    .is_empty()
            })
            .map(|c| c.from + (c.to - c.from) * 0.35);
        let slide_bar = p
            .slides
            .iter()
            .find(|s| s.from >= 4.0)
            .map(|s| (s.from - 0.1).max(0.0));
        // Sheet 1: 6-frame sequence across a drop/active section (every 0.35 bars;
        // for trap/slide songs, start right before an active 808 slide).
        let seq_start = if genre == "trap" {
            slide_bar.unwrap_or(drop_bar)
        } else {
            drop_bar
        };
        let step = if genre == "trap" && slide_bar.is_some() {
            0.2
        } else {
            0.35
        };
        let mut drop_bars: Vec<f64> = (0..6).map(|k| seq_start + f64::from(k) * step).collect();
        drop_bars.sort_by(f64::total_cmp);
        let out1 = dir.join(format!("{slug}-{seed}-drop.png"));
        film_sheet(asked, tune, &drop_bars, &out1)?;
        // Sheet 2: 6-frame mix of calm, cut (if any), and dense later bars.
        let mut mix = vec![
            calm,
            calm + 0.5,
            cut_bar.unwrap_or(drop_bar + 4.2),
            cut_bar.map_or(drop_bar + 4.6, |b| b + 0.35),
            (p.bars * 0.62).min(p.bars - 2.0).max(2.0),
            (p.bars * 0.62 + 0.4).min(p.bars - 1.0).max(2.5),
        ];
        mix.sort_by(f64::total_cmp);
        let out2 = dir.join(format!("{slug}-{seed}-scenes.png"));
        film_sheet(asked, tune, &mix, &out2)?;
    }
    // Small window check (640x400) on breakcore.
    let mut small = asked.clone();
    small.size = [640, 400];
    let bars = [8.0, 16.0, 24.0, 32.0];
    film_sheet(
        &small,
        Tune {
            genre: "breakcore",
            number: 57001,
        },
        &bars,
        &dir.join("small-640x400-breakcore.png"),
    )?;
    // Print release-mode timing & 60fps flash metrics for dense 242 bpm breakcore + every genre.
    let px = |r: tui::ratatui::layout::Rect| {
        gpu::Rect::new(
            f32::from(r.x) * 12.0,
            f32::from(r.y) * 22.0,
            f32::from(r.width) * 12.0,
            f32::from(r.height) * 22.0,
        )
    };
    let screen = gpu::Rect::new(0.0, 0.0, 1280.0, 800.0);
    let Ok(mut term) =
        tui::ratatui::Terminal::new(tui::ratatui::backend::TestBackend::new(106, 36));
    let mut report_cases = vec![("breakcore", 57000u64)];
    report_cases.extend(contact());
    for (genre, seed) in report_cases {
        let piece = compose::vau::piece(genre, seed)?;
        let p = Arc::new(page::Page::of(
            Tune {
                genre,
                number: seed,
            },
            &piece,
        ));
        let mut v = view::View::new(Selection::Genre(genre), p.clone());
        let bar_secs = (240.0 * p.meter / p.bpm.max(1.0)).max(0.01);
        let start_bar = p
            .sections
            .iter()
            .find(|s| s.role == compose::pattern::score::Role::Hard && s.from > 0.0)
            .map_or(p.bars * 0.3, |s| (s.from - 0.5).max(0.0));
        let mut us = Vec::with_capacity(300);
        for f in 0..300usize {
            v.bar = start_bar + (f as f64 / 60.0) / bar_secs;
            if v.bar >= p.bars {
                break;
            }
            let t0 = Instant::now();
            v.listen(1.0 / 60.0);
            let _ = term.draw(|fr| v.draw(fr));
            let mut paint = gpu::Paint::new(screen, 2.0);
            v.under(&px, &mut paint);
            us.push(t0.elapsed().as_micros() as u64);
        }
        us.sort_unstable();
        let mean_us = us.iter().sum::<u64>() as f64 / us.len().max(1) as f64;
        let p95_us = us.get(us.len() * 95 / 100).copied().unwrap_or(0);
        println!(
            "MEASURE {genre:<14} seed={seed} bpm={:.0} lines={} beats={} | frame mean={mean_us:.0}us p95={p95_us}us",
            p.bpm,
            p.lines.len(),
            p.beats.len(),
        );
    }
    Ok(())
}

/// The radio with no window for `seconds`, pressing its keys if `soak`;
/// how it did each minute and at the end. An error if it ran short.
fn headless(asked: &Asked, tune: Tune, seconds: f64) -> Result<(), String> {
    let mut app = live::start(tune, &opening(asked), &asked.device)?;
    let began = Instant::now();
    let (mut turn, mut next, mut said) = (0u64, 3.0, 0u64);
    while began.elapsed().as_secs_f64() < seconds {
        std::thread::sleep(Duration::from_millis(16));
        tui::App::frame(&mut app, 0.016);
        let t = began.elapsed().as_secs_f64();
        if asked.soak && t >= next {
            app.exercise(turn);
            turn += 1;
            next += 0.3 + 2.5 * ((turn * 7919) % 11) as f64 / 10.0;
        }
        if t as u64 / 60 > said {
            said = t as u64 / 60;
            println!("{t:.0}s {}", app.report());
        }
    }
    println!(
        "end {:.0}s keys {turn} {}",
        began.elapsed().as_secs_f64(),
        app.report()
    );
    match app.underruns() {
        0 => Ok(()),
        n => Err(format!("{n} underruns")),
    }
}

fn opening(asked: &Asked) -> live::Opening {
    live::Opening {
        gain: asked.gain,
        paused: asked.paused,
        selection: asked.selection,
    }
}

/// The song number a launch opens on: the one asked for; else, in the
/// window, one from the clock; else 1.
fn launch_seed(asked: Option<u64>, windowed: bool) -> u64 {
    let clock = || {
        let since = web_time::UNIX_EPOCH.elapsed().unwrap_or_default();
        u64::from(since.subsec_nanos() % 100_000).max(1)
    };
    asked.unwrap_or_else(|| if windowed { clock() } else { 1 })
}

fn main() -> Result<(), String> {
    if std::env::args().nth(1).as_deref() == Some("scratchnext") {
        scratch_next();
        return Ok(());
    }
    let launch = Launch::from_env(Seeded::Yes)?;
    let asked = parse(&launch.args)?;
    let seed = launch_seed(launch.seed()?, asked.job == Job::Window);
    let tune = asked.selection.tune(seed);
    match &asked.job {
        Job::Export(path) => export(tune, path, asked.seconds),
        Job::Screenshot(path) => screenshot(&asked, tune, path),
        Job::ContactSuite(dir) => contact_suite(&asked, dir),
        Job::Headless(s) => headless(&asked, tune, *s),
        Job::Window => {
            let config = Config {
                size: [1280.0, 800.0],
                min_size: Some([640.0, 400.0]),
                ..Config::new(NAME)
            };
            window::launch(config, &launch, || {
                live::start(tune, &opening(&asked), &asked.device).map(live::Window::new)
            })
        }
    }
}

/// Scratch: a Next as it is heard, lifted and not.
fn scratch_next() {
    use radio::Sheet as _;
    use std::io::Write as _;
    use std::sync::atomic::AtomicBool;
    use synth::song::{EngineFrame, SongFrame};
    let rate = compose::pattern::lower::RATE; let r = rate as usize; let q = synth::song::Q as u64;
    for (k, (g, a, b)) in [("dungeon synth", 44u64, 45u64), ("thall", 20, 21), ("living", 53, 54)].into_iter().enumerate() {
        let pa = Tune { genre: g, number: a }.write(false, &mut Default::default()).unwrap(); let pb = Tune { genre: g, number: b }.write(false, &mut Default::default()).unwrap();
        let hard = *pa.sheet.sections.iter().find(|s| s.role == compose::pattern::score::Role::Hard).unwrap_or(&pa.sheet.sections[0]);
        let bar = (hard.from + 9.0 * f64::from(rate) / pa.sheet.frames_per_bar()).min(hard.to - 0.25);
        let at = (pa.song.latency() + (bar * pa.sheet.frames_per_bar()) as u64) / q * q;
        let lift = pb.sheet.lifted(&pa.sheet, bar).unwrap_or_default();
        for lifted in [false, true] {
            let (mut host, engine) = synth::mixer::Host::new(&radio::sound::engine_config(rate)).unwrap(); let stats = radio::sound::Stats::new(1.0);
            host.seek_at(&pa.song, EngineFrame(0), SongFrame(0)).unwrap();
            let (mut feeder, mut tap) = radio::sound::split(radio::sound::Deck::new(engine, stats.clone(), rate, |_| {}), stats.clone(), rate, Arc::new(AtomicBool::new(true)));
            let mut x: Vec<f32> = Vec::new(); let mut block = [0f32; 1024]; let mut landed = false; let fpb = pb.sheet.frames_per_bar(); let zero = at + pb.song.latency();
            let end = zero as usize + ((lift.1 * fpb) as usize + 8 * r).min(45 * r);
            while x.len() < 2 * end {
                if !landed && stats.frame() + 12_000 > at { host.seek_at(&pb.song, EngineFrame(at), SongFrame(0)).unwrap(); stats.duck(at); if lifted { stats.lifts(radio::lift::Lift { from: at, until: zero + (lift.1 * fpb) as u64, db: lift.0 }); } landed = true; }
                while feeder.feed() {} tap.fill(&mut block); x.extend(block); host.drain();
            }
            let from = at as usize - 8 * r; let loud = |a: usize, b: usize| compose::pattern::measure::loudness(&x, rate as f32, 240.0, (a as f64 / f64::from(rate), b as f64 / f64::from(rate)));
            println!("HEARD pair{} {g} {a} into {b} lifted {lifted} by {:.2} dB until {:.1} s: old {:.1}, first 5 s {:.1}, first 15 s {:.1}, last 5 s {:.1}", k + 1, lift.0, lift.1 * fpb / f64::from(rate), loud(from, at as usize), loud(zero as usize, zero as usize + 5 * r), loud(zero as usize, zero as usize + 15 * r), loud(end - 5 * r, end));
            let g = 10f32.powf(-6.0 / 20.0); let n = end - from; let y: Vec<f32> = x[2 * from..2 * end].iter().enumerate().map(|(i, v)| { let i = i / 2; v * g * (i as f32 / (0.3 * r as f32)).min(1.0) * ((n - i) as f32 / r as f32).min(1.0) }).collect();
            let mut f = std::io::BufWriter::new(std::fs::File::create(format!("pair{}-{}.wav", k + 1, if lifted { "lifted" } else { "plain" })).unwrap()); let n = (y.len() * 2) as u32;
            f.write_all(b"RIFF").unwrap(); f.write_all(&(36 + n).to_le_bytes()).unwrap(); f.write_all(b"WAVEfmt ").unwrap(); f.write_all(&16u32.to_le_bytes()).unwrap(); f.write_all(&1u16.to_le_bytes()).unwrap(); f.write_all(&2u16.to_le_bytes()).unwrap();
            f.write_all(&rate.to_le_bytes()).unwrap(); f.write_all(&(rate * 4).to_le_bytes()).unwrap(); f.write_all(&4u16.to_le_bytes()).unwrap(); f.write_all(&16u16.to_le_bytes()).unwrap(); f.write_all(b"data").unwrap(); f.write_all(&n.to_le_bytes()).unwrap();
            for v in &y { f.write_all(&((v.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()).unwrap(); }
        }
    }
}
