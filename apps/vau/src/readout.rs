//! A stand-in for the general-flash photosensitivity guideline, not a
//! certificate. Sample every fifth pixel (coprime to the 6x11 cell), at
//! 60 Hz. Use a quarter of the whole screen, not a calibrated visual angle.
//! Count opposing changes in each sample, not changes in mean brightness:
//! two panels flashing in antiphase would cancel. Allow changes in different
//! pixels to be out of step within a second, a conservative approximation.
//! This doesn't check saturated red, other display sizes or GPU colour paths.

use crate::band::{Selection, Tune};
use crate::page::Page;
use crate::view::{View, ink};
use gpu::{Paint, Shape};
use std::sync::Arc;
use tui::ratatui::{
    Terminal,
    backend::TestBackend,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier},
};

const FPS: usize = 60;
const SECONDS: usize = 20;
const COLS: usize = 100;
const ROWS: usize = 34;
const X: usize = window::font::ADVANCE;
const Y: usize = window::font::LINE;
const STRIDE: usize = 5;
const WIDTH: usize = (COLS * X).div_ceil(STRIDE);
const HEIGHT: usize = (ROWS * Y).div_ceil(STRIDE);
const AREA: usize = WIDTH * HEIGHT;

#[derive(Clone, Copy, Default)]
struct Sample {
    low: f32,
    high: f32,
    changes: u64,
}

impl Sample {
    /// Both extrema begin at the first value. After a rise, track the
    /// maximum until a fall qualifies, and conversely. This catches gradual
    /// changes and doesn't count one long rise as several flashes.
    fn see(&mut self, y: f32, first: bool) -> bool {
        if first {
            self.low = y;
            self.high = y;
        }
        if self.low.is_finite() {
            self.low = self.low.min(y);
        }
        if self.high.is_finite() {
            self.high = self.high.max(y);
        }
        let up = self.low < 0.8 && y - self.low >= 0.10;
        let down = y < 0.8 && self.high - y >= 0.10;
        if up {
            self.low = f32::INFINITY;
            self.high = y;
        }
        if down {
            self.high = f32::NEG_INFINITY;
            self.low = y;
        }
        // One bit per frame. Four opposing pairs in the trailing second.
        self.changes = ((self.changes << 1) | u64::from(up || down)) & ((1 << FPS) - 1);
        self.changes.count_ones() >= 8
    }
}

struct Screen {
    pixels: Vec<f32>,
    samples: Vec<Sample>,
}

impl Screen {
    fn new() -> Self {
        Self {
            pixels: vec![0.; AREA],
            samples: vec![Sample::default(); AREA],
        }
    }

    fn flashing(&mut self, frame: usize) -> usize {
        self.samples
            .iter_mut()
            .zip(&self.pixels)
            .map(|(s, &y)| usize::from(s.see(y, frame == 0)))
            .sum()
    }

    /// Vau paints flat shapes and gradients in opacity. Blend Y directly
    /// since relative luminance is linear in decoded RGB.
    fn layer(&mut self, paint: &Paint) {
        let first = |p: f32| (p / STRIDE as f32 - 0.5).ceil() as usize;
        let center = |i: usize| (i as f32 + 0.5) * STRIDE as f32;
        for batch in &paint.batches {
            assert_eq!(batch.blend, gpu::Blend::Over);
            for mark in &paint.marks[batch.start..batch.end] {
                let [r, g, b, _] = mark.color;
                let light = lum([r, g, b]);
                let mut left = f32::INFINITY;
                let mut top = left;
                let mut right = f32::NEG_INFINITY;
                let mut bottom = right;
                for [x, y] in mark.corners() {
                    left = left.min(x);
                    top = top.min(y);
                    right = right.max(x);
                    bottom = bottom.max(y);
                }
                let rect =
                    gpu::Rect::new(left, top, right - left, bottom - top).intersect(&batch.clip);
                for row in first(rect.y)..first(rect.bottom()).min(HEIGHT) {
                    for col in first(rect.x)..first(rect.right()).min(WIDTH) {
                        let (x, y) = (center(col), center(row));
                        let alpha = match mark.shape {
                            Shape::Rect(_) => mark.color[3],
                            Shape::Tri(v) => triangle(v, [mark.color[3]; 3], x, y),
                            Shape::Shaded(v, c) => triangle(v, c.map(|rgba| rgba[3]), x, y),
                        };
                        let p = &mut self.pixels[row * WIDTH + col];
                        *p += (light - *p) * alpha;
                    }
                }
            }
        }
    }

    /// The TUI draws all pushed cell backgrounds, then all glyphs. Use its
    /// bitmap font for code (approximate box-drawing characters as `?`).
    fn text(&mut self, view: &View, buf: &Buffer) {
        let start = |p: i32| ((STRIDE / 2) as i32 - p).rem_euclid(STRIDE as i32);
        for foreground in [false, true] {
            for (index, cell) in buf.content.iter().enumerate() {
                let ch = cell.symbol().chars().next().unwrap_or(' ');
                if foreground && ch == ' ' {
                    continue;
                }
                let Color::Rgb(r, g, b) = (if foreground { cell.fg } else { cell.bg }) else {
                    continue;
                };
                let light = lum([r, g, b].map(|c| f32::from(c) / 255.));
                let col = index % COLS;
                let row = index / COLS;
                let [dx, dy] = view
                    .nudge(col as u16, row as u16)
                    .map(|n| (n as f32 / 8.).round_ties_even() as i32);
                let x = (col * X) as i32 + dx;
                let y = (row * Y) as i32 + dy;
                let bold = cell.modifier.contains(Modifier::BOLD);
                let glyph = window::font::glyph(ch);
                for j in (start(y)..Y as i32).step_by(STRIDE) {
                    for i in (start(x)..X as i32).step_by(STRIDE) {
                        let ink = |i: i32| {
                            glyph
                                .get((j - 1) as usize)
                                .and_then(|s| s.as_bytes().get(i as usize))
                                == Some(&b'#')
                        };
                        if foreground && !(ink(i) || bold && ink(i - 1)) {
                            continue;
                        }
                        let (a, b) = ((x + i) as usize / STRIDE, (y + j) as usize / STRIDE);
                        if a < WIDTH && b < HEIGHT {
                            self.pixels[b * WIDTH + a] = light;
                        }
                    }
                }
            }
        }
    }
}

fn lum([r, g, b]: [f32; 3]) -> f32 {
    let decode = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * decode(r) + 0.7152 * decode(g) + 0.0722 * decode(b)
}

fn triangle([[x, y], [u, v], [s, t]]: [[f32; 2]; 3], [a, b, c]: [f32; 3], px: f32, py: f32) -> f32 {
    let (dx, dy) = (px - x, py - y);
    let (ux, uy, sx, sy) = (u - x, v - y, s - x, t - y);
    let det = ux * sy - uy * sx;
    if det.abs() < f32::EPSILON {
        return 0.0;
    }
    let p = (dx * sy - dy * sx) / det;
    let q = (dy * ux - dx * uy) / det;
    if p >= 0. && q >= 0. && p + q <= 1. {
        a * (1. - p - q) + b * p + c * q
    } else {
        0.
    }
}

fn pixels(r: Rect) -> gpu::Rect {
    gpu::Rect::new(
        f32::from(r.x) * X as f32,
        f32::from(r.y) * Y as f32,
        f32::from(r.width) * X as f32,
        f32::from(r.height) * Y as f32,
    )
}

// ---- Scratch: what the app does, measured (readout.sh) ------------------

use crate::live;
use compose::vau::Piece;
use radio::route::Station;
use radio::sound::Device;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use web_time::Instant;

fn spread(what: &str, unit: &str, v: &[f64]) {
    let mut v = v.to_vec();
    v.sort_by(f64::total_cmp);
    if v.is_empty() {
        println!("{what}: none");
        return;
    }
    let at = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    println!(
        "{what}: median {:.1} p90 {:.1} worst {:.1} {unit} (n {})",
        at(0.5), at(0.9), at(1.0), v.len()
    );
}

/// The largest part of the screen (%) that flashes at once, all through a
/// song, and the bar where.
fn flashes(page: Arc<Page>, genre: &'static str, unfolded: bool) -> (f64, f64) {
    let mut terminal = Terminal::new(TestBackend::new(COLS as u16, ROWS as u16)).unwrap();
    let area = pixels(Rect::new(0, 0, COLS as u16, ROWS as u16));
    let [r, g, b, _] = gpu::rgb(ink::PAPER).encoded();
    let paper = lum([r, g, b]);
    let mut view = View::new(Selection::Genre(genre), page);
    view.unfolded = unfolded;
    let step = view.page.bars / (view.page.seconds() * FPS as f64);
    let frames = (view.page.seconds() * FPS as f64) as usize;
    let mut screen = Screen::new();
    view.player_levels = vec![1.; view.page.players.len()];
    view.level = 1.;
    let mut worst = (0, 0.0);
    for f in 0..frames {
        view.bar = f as f64 * step;
        view.listen(1. / FPS as f32);
        let frame = terminal.draw(|fr| view.draw(fr)).unwrap();
        let mut below = Paint::new(area, 1.);
        let mut above = Paint::new(area, 1.);
        view.under(&pixels, &mut below);
        view.over(&pixels, &mut above);
        screen.pixels.fill(paper);
        screen.layer(&below);
        screen.text(&view, frame.buffer);
        screen.layer(&above);
        let count = screen.flashing(f);
        if count > worst.0 {
            worst = (count, view.bar);
        }
    }
    (100.0 * worst.0 as f64 / AREA as f64, worst.1 + 1.0)
}

/// The same of the first `count` songs of one style.
fn flash_style(genre: &'static str, style: &str, first: u64, count: u64) {
    let of: Vec<u64> = (first..first + 4000)
        .filter(|n| compose::vau::style(genre, *n).as_deref() == Some(style))
        .take(count as usize)
        .collect();
    flash_all(genre, &of);
}

fn flash(genre: &'static str, first: u64, count: u64) {
    flash_all(genre, &(first..first + count).collect::<Vec<_>>());
}

/// What opening a song costs, by part (needs compose's `cost` counters).
fn opening_cost(first: u64, count: u64) {
    use compose::vau::cost;
    let mut tapes = compose::pattern::lower::Tapes::default();
    for genre in compose::vau::GENRES {
        let mut rows: Vec<Vec<f64>> = Vec::new();
        for number in first..first + count {
            cost::take();
            let t = Instant::now();
            let w = Tune { genre, number }.write(true, &mut tapes).unwrap();
            let all = t.elapsed().as_secs_f64() * 1e3;
            let c = cost::take();
            let mut r = vec![all, w.took[0] as f64, w.took[1] as f64, w.took[2] as f64];
            r.extend(c.iter().map(|x| x.0));
            rows.push(r);
        }
        let names = ["all", "write", "takes+lower", "page"].into_iter().chain(cost::NAMES);
        let mid = |k: usize| { let mut v: Vec<f64> = rows.iter().map(|r| r[k]).collect(); v.sort_by(f64::total_cmp); (v[v.len() / 2], v[v.len() - 1]) };
        let said: Vec<String> = names.enumerate().map(|(k, n)| format!("{n} {:.1}/{:.1}", mid(k).0, mid(k).1)).collect();
        println!("OPEN {genre} (ms, median/worst of {count}): {}", said.join(", "));
    }
}

/// The longest cuts with a word: where to look.
fn words(genre: &'static str, style: &str, first: u64) {
    let of = (first..first + 4000).filter(|n| compose::vau::style(genre, *n).as_deref() == Some(style)).take(8);
    for number in of {
        let piece = compose::vau::piece(genre, number).unwrap();
        let page = Page::of(Tune { genre, number }, &piece);
        let bar = page.seconds() / page.bars;
        let mut all: Vec<_> = page.captions.iter().filter_map(|c| {
            let said: String = c.rows[0].iter().collect();
            let word = crate::moving::word(&said).to_owned();
            (!word.is_empty()).then(|| ((c.to - c.from) * bar, c.from, c.to, word))
        }).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!("WORDS {genre} {number}: {} of {} captions; {:?}", all.len(), page.captions.len(), &all[..all.len().min(4)]);
    }
}

fn flash_all(genre: &'static str, of: &[u64]) {
    let next = AtomicU64::new(0);
    let all = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            s.spawn(|| loop {
                let Some(&number) = of.get(next.fetch_add(1, Ordering::Relaxed) as usize) else {
                    return;
                };
                let piece = match compose::vau::piece(genre, number) {
                    Ok(p) => p,
                    Err(e) => {
                        println!("REFUSED {e}");
                        continue;
                    }
                };
                let kind = compose::vau::style(genre, number).unwrap_or_default();
                let page = Arc::new(Page::of(Tune { genre, number }, &piece));
                let folded = flashes(page.clone(), genre, false);
                let open = flashes(page, genre, true);
                println!(
                    "FLASH {genre} {number} {kind} folded {:.1} % at bar {:.1}, unfolded {:.1} % at bar {:.1}",
                    folded.0, folded.1, open.0, open.1
                );
                all.lock().unwrap().push((number, kind, folded, open));
            });
        }
    });
    let all = all.into_inner().unwrap();
    println!("==== {genre} {:?}.. {} whole songs, limit 25 %", of.first(), of.len());
    for (what, of) in [("folded", 0), ("unfolded", 1)] {
        let mut v: Vec<_> = (all.iter())
            .map(|(n, kind, a, b)| (if of == 0 { *a } else { *b }, *n, kind.as_str()))
            .collect();
        v.sort_by(|a, b| b.0.0.total_cmp(&a.0.0));
        spread(what, "%", &v.iter().map(|x| x.0.0).collect::<Vec<_>>());
        println!("{what}: {} of {} at or over 25 %", v.iter().filter(|x| x.0.0 >= 25.0).count(), v.len());
        for ((p, bar), n, kind) in v.iter().take(10) {
            println!("  {n} {kind} {p:.1} % at bar {bar:.1}");
        }
    }
}

/// How long a song takes to write, by part, and a look at what is next.
fn write(genre: &'static str, first: u64, count: u64) {
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let mut parts: [Vec<f64>; 6] = Default::default();
    let mut takes = Vec::new();
    for number in first..first + count {
        let t = Instant::now();
        let style = compose::vau::style(genre, number);
        parts[0].push(ms(t));
        let t = Instant::now();
        let piece: Piece = compose::vau::piece(genre, number).unwrap();
        parts[1].push(ms(t));
        let tune = Tune { genre, number };
        let t = Instant::now();
        let page = Page::of(tune, &piece);
        parts[2].push(ms(t));
        parts[3].push(parts[1].last().unwrap() + parts[2].last().unwrap());
        drop((page, style));
        let t = Instant::now();
        let took = tune.write(true, &mut compose::pattern::lower::Tapes::default()).unwrap().took;
        parts[4].push(ms(t));
        takes.push((took[1], number, compose::vau::style(genre, number).unwrap_or_default()));
    }
    let mut station = Station::at(Selection::Genre(genre), first + 5000);
    for _ in 0..count {
        let t = Instant::now();
        station = station.next(None, None);
        parts[5].push(ms(t));
    }
    let names = ["style lookup, cold", "piece", "page", "piece + page", "all of it, with its takes", "Station::next, going on"];
    for (what, v) in names.iter().zip(&parts) {
        spread(&format!("WRITE {genre} {what}"), "ms", v);
    }
    takes.sort_by(|a, b| b.cmp(a));
    for (ms, number, kind) in takes.iter().take(6) {
        println!("WRITE slowest takes: {genre} {number} {kind} {ms} ms");
    }
}

struct Radio {
    app: live::App,
}

impl Radio {
    fn frame(&mut self) {
        std::thread::sleep(Duration::from_millis(4));
        tui::App::frame(&mut self.app, 0.004);
    }
    fn wait(&mut self, seconds: f64) {
        let t = Instant::now();
        while t.elapsed().as_secs_f64() < seconds {
            self.frame();
        }
    }
    fn press(&mut self, key: char) {
        self.app.view.key(tui::crossterm::event::KeyCode::Char(key), false);
    }
    /// Until another song is heard than `was`: ms since `t`, and how much
    /// later its first stroke or note comes.
    fn lands(&mut self, was: Option<Tune>, t: Instant) -> (f64, f64) {
        while self.app.view.page.tune == was || self.app.view.bar <= 0.0 {
            assert!(t.elapsed().as_secs() < 60, "nothing landed");
            self.frame();
        }
        let page = &self.app.view.page;
        let first = page.beats.first().map_or(0.0, |b| b.at);
        (t.elapsed().as_secs_f64() * 1e3, 1e3 * page.seconds() * first / page.bars)
    }
}

fn next(name: &str, seed: u64) {
    let selection = Selection::named(name).unwrap();
    let opening = live::Opening { gain: 0.8, paused: false, selection };
    let t = Instant::now();
    let app = live::start(selection.tune(seed), &opening, &Device::Null(None)).unwrap();
    let mut r = Radio { app };
    let (opened, _) = r.lands(None, t);
    println!("NEXT {name} opening {opened:.0} ms");
    let mut silent = Vec::new();
    // Ready: its successor has had ten seconds to be written.
    let mut warm = Vec::new();
    for _ in 0..8 {
        r.wait(9.0);
        let was = r.app.view.page.tune;
        r.press('n');
        let (ms, more) = r.lands(was, Instant::now());
        println!("  warm {ms:.0} ms, first note {more:.0} ms on: {:?}", r.app.view.page.tune);
        warm.push(ms);
        silent.push(more);
    }
    // Pressed as soon as a song is heard, before anything is ready.
    let mut cold = Vec::new();
    for _ in 0..8 {
        let was = r.app.view.page.tune;
        r.press('n');
        let (ms, more) = r.lands(was, Instant::now());
        println!("  cold {ms:.0} ms, first note {more:.0} ms on: {:?}", r.app.view.page.tune);
        cold.push(ms);
        silent.push(more);
    }
    // Five presses half a second apart: from the last to the song that stays.
    let mut burst = Vec::new();
    for _ in 0..4 {
        r.wait(8.0);
        for k in 0..5 {
            r.press('n');
            if k < 4 {
                r.wait(0.5);
            }
        }
        let t = Instant::now();
        let mut last = r.app.view.page.tune;
        let mut at = None;
        while t.elapsed().as_secs() < 12 && at.is_none_or(|a: f64| t.elapsed().as_secs_f64() * 1e3 < a + 4000.0) {
            r.frame();
            if r.app.view.page.tune != last {
                last = r.app.view.page.tune;
                at = Some(t.elapsed().as_secs_f64() * 1e3);
            }
        }
        println!("  five presses: {at:?} ms to {last:?}");
        burst.extend(at);
    }
    spread(&format!("NEXT {name} warm"), "ms", &warm);
    spread(&format!("NEXT {name} cold"), "ms", &cold);
    spread(&format!("NEXT {name} five presses 0.5 s apart, after the last"), "ms", &burst);
    spread(&format!("NEXT {name} first note after the song begins"), "ms", &silent);
    println!("NEXT {name} underruns {}", r.app.underruns());
    println!("REPORT {}", r.app.report());
}

/// Only Next before anything is ready, and the song 80503 pressed for warm.
fn cold(name: &str, seed: u64) {
    let selection = Selection::named(name).unwrap();
    let opening = live::Opening { gain: 0.8, paused: false, selection };
    let app = live::start(selection.tune(seed), &opening, &Device::Null(None)).unwrap();
    let mut r = Radio { app };
    r.lands(None, Instant::now());
    let mut cold = Vec::new();
    for _ in 0..8 {
        let was = r.app.view.page.tune;
        r.press('n');
        cold.push(r.lands(was, Instant::now()).0);
    }
    let mut warm = Vec::new();
    r.app.view.key(tui::crossterm::event::KeyCode::Char(' '), false);
    drop(r);
    for n in [80502, 80502] {
        let app = live::start(selection.tune(n), &opening, &Device::Null(None)).unwrap();
        let mut r = Radio { app };
        r.lands(None, Instant::now());
        r.wait(11.0);
        let was = r.app.view.page.tune;
        r.press('n');
        warm.push(r.lands(was, Instant::now()).0);
    }
    let all: Vec<String> = cold.iter().map(|x| format!("{x:.0}")).collect();
    spread(&format!("COLD {name} {}", all.join(" ")), "ms", &cold);
    println!("WARM {name} to 80503 {warm:.0?} ms");
}

/// This build and another commit's, built here, on this one machine, in turn.
fn against(sha: &str) {
    let sh = |c: &str| {
        let ok = std::process::Command::new("sh").arg("-c").arg(c).status().unwrap();
        assert!(ok.success(), "{c}");
    };
    sh("grep -m1 'model name' /proc/cpuinfo; nproc");
    sh(&format!("cd .. && git fetch -q --depth 1 origin {sha} && git worktree add -q --detach /tmp/other {sha}"));
    sh("cd /tmp/other && CARGO_TARGET_DIR=/tmp/other-target cargo build -q --locked --release -p vau --bin vau 2>/dev/null");
    let me = std::env::current_exe().unwrap();
    let me = me.to_str().unwrap();
    let other = "/tmp/other-target/release/vau";
    for (k, (who, exe)) in [("other", other), ("this", me), ("this", me), ("other", other), ("other", other), ("this", me)].iter().enumerate() {
        println!("---- {k} {who}");
        sh(&format!("{exe} readout cold 80508 breakcore then write breakcore 74000 4"));
    }
}

/// `readout flash GENRE FIRST COUNT`, `readout write GENRE FIRST COUNT`,
/// `readout next SEED GENRE...` (a dash for a space); several with `then`.
pub fn asked() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let genre = |g: &str| {
        let g = g.replace('-', " ");
        *compose::vau::GENRES.iter().find(|x| **x == g).expect("a genre")
    };
    let n = |s: &str| s.parse::<u64>().expect("a number");
    let Some((&"readout", rest)) = args.split_first() else {
        return false;
    };
    for job in rest.split(|a| *a == "then") {
        match *job {
            ["style", g, style, first, count] => flash_style(genre(g), style, n(first), n(count)),
            ["opening", first, count] => opening_cost(n(first), n(count)),
            ["words", g, style, first] => words(genre(g), style, n(first)),
            ["flash", g, first, count] => flash(genre(g), n(first), n(count)),
            ["write", g, first, count] => write(genre(g), n(first), n(count)),
            ["next", seed, ref names @ ..] => names.iter().for_each(|g| next(g, n(seed))),
            ["cold", seed, ref names @ ..] => names.iter().for_each(|g| cold(g, n(seed))),
            ["against", sha] => against(sha),
            _ => panic!("what is {job:?}?"),
        }
    }
    true
}
