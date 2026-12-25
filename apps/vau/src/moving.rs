//! How the page moves with the music: how far each letter is off its place
//! now, worked out from what is struck, sung and cut at this moment and
//! from nothing else, so each movement means one thing. A kick drops the
//! page, most of all the line of whoever struck it; a snare is a ripple
//! out from its line; a note lifts the letters of its player's line, where
//! in the bar it is along the line and as high as it is sung; a cut moves
//! the line it is on, and its own row, by its kind; a drop bursts the page
//! open. Everything comes to rest: what is not sounding is a page of text.

use crate::page::Page;
use compose::vau::Sound;

/// Off its place, in eighths of a font's dot, across and down.
pub type Push = [f32; 2];

/// A dot of the font.
const DOT: f32 = 8.0;
/// How long a stroke or a note is felt (seconds).
const FELT: f64 = 0.7;
/// Rows a second a ripple runs.
pub const RUNS: f32 = 70.0;

/// The page at one moment.
pub struct Now<'a> {
    page: &'a Page,
    bar: f64,
    /// Seconds a bar lasts.
    bar_secs: f64,
    /// The strokes and notes still felt.
    felt: &'a [crate::page::Beat],
    /// Seconds since a drop began, if one just did.
    landed: Option<f32>,
}

/// A row of the screen: whose line it is, how many letters it has and
/// where they begin, and how far down the screen it is.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub ink: Option<u8>,
    pub from: usize,
    pub to: usize,
    pub y: f32,
}

impl<'a> Now<'a> {
    pub fn new(page: &'a Page, bar: f64) -> Now<'a> {
        let bar_secs = (240.0 * page.meter / page.bpm.max(1.0)).max(0.01);
        let first = page.beats.partition_point(|b| b.at < bar - FELT / bar_secs);
        let last = page.beats.partition_point(|b| b.at <= bar);
        let landed = (page.sections.iter())
            .filter(|s| s.role == compose::pattern::score::Role::Hard && s.from > 0.0)
            .map(|s| ((bar - s.from) * bar_secs) as f32)
            .find(|a| (0.0..1.0).contains(a));
        Now {
            page,
            bar,
            bar_secs,
            felt: page.beats.get(first..last).unwrap_or_default(),
            landed,
        }
    }

    /// Whether nothing at all is felt.
    pub fn still(&self) -> bool {
        self.felt.is_empty() && self.landed.is_none()
    }

    /// The strokes and notes still felt, and how long ago each was (s).
    pub fn felt(&self) -> impl Iterator<Item = (&crate::page::Beat, f32)> {
        self.felt.iter().map(|b| (b, self.age(b.at)))
    }

    /// Seconds since a drop began, if one just did.
    pub fn landed(&self) -> Option<f32> {
        self.landed
    }

    /// Who struck the last snare still felt.
    pub fn snare(&self) -> Option<u8> {
        let last = self.felt.iter().rev().find(|b| b.what == Sound::Snare);
        last.map(|b| b.ink)
    }

    fn age(&self, at: f64) -> f32 {
        ((self.bar - at) * self.bar_secs).max(0.0) as f32
    }

    /// What moves the whole of a row, `middle` the middle of the page's
    /// rows and `snare` the row of whoever strikes one.
    pub fn row(&self, row: Row, middle: f32, snare: Option<f32>) -> Push {
        let mut by = [0.0f32; 2];
        // (Of several strokes at once the hardest felt, not their sum.)
        let (mut drop, mut ripple) = (0.0f32, 0.0f32);
        for (k, b) in self.felt.iter().enumerate() {
            let age = self.age(b.at);
            let own = row.ink == Some(b.ink);
            match b.what {
                Sound::Kick => {
                    let far = if own { 6.0 } else { 3.0 };
                    drop = drop.max(far * DOT * (-11.0 * age).exp());
                }
                Sound::Snare => {
                    let away = (row.y - snare.unwrap_or(middle)).abs();
                    let since = age - away / RUNS;
                    if since >= 0.0 {
                        let far = 5.0 * DOT * (-10.0 * since - away / 16.0).exp();
                        if far > ripple.abs() {
                            // (Every other row the other way, and the other
                            // way again at the next stroke.)
                            let odd = (row.y as i64 + k as i64) % 2 == 0;
                            ripple = if odd { far } else { -far };
                        }
                    }
                }
                Sound::Drum if own => drop = drop.max(DOT * (-22.0 * age).exp()),
                _ => {}
            }
        }
        by[0] += ripple;
        by[1] += drop;
        if let Some(age) = self.landed {
            by[1] += 1.2 * (row.y - middle) * DOT * (-6.0 * age).exp();
        }
        by
    }

    /// What lifts the letter in column `c` of a row: the notes of the
    /// player whose line it is.
    pub fn letter(&self, row: Row, c: usize) -> f32 {
        let Some(ink) = row.ink else { return 0.0 };
        let (low, high) = (self.page.reach.get(usize::from(ink)).copied())
            .filter(|r| r.0 <= r.1)
            .unwrap_or((0.0, 0.0));
        let long = row.to.saturating_sub(row.from).max(1) as f32;
        let mut up = 0.0f32;
        for b in self.felt.iter().filter(|b| b.ink == ink) {
            let Sound::Note(pitch) = b.what else { continue };
            let height = if high > low {
                0.35 + 0.65 * (pitch - low) / (high - low)
            } else {
                0.6
            };
            let over = row.from as f32 + (b.at.rem_euclid(1.0) as f32) * long;
            let away = c as f32 - over;
            let near = (-away * away / 6.0).exp();
            up = up.max(5.0 * DOT * height * near * (-4.5 * self.age(b.at)).exp());
        }
        -up
    }
}

/// How the letter in column `c` of a row is moved by a cut said as `said`,
/// `p` of the way through it (0..1).
pub fn cut(said: &str, p: f32, row: Row, c: usize) -> Push {
    let mut words = said.trim_start_matches(['>', ' ']).split(' ');
    let kind = words.next().unwrap_or("");
    let given = words.next().unwrap_or("");
    let amount = given
        .trim_matches(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.'))
        .parse::<f32>()
        .unwrap_or(0.0);
    let long = row.to.saturating_sub(row.from).max(1) as f32;
    // Where along the row the letter is (0..1).
    let x = (c.saturating_sub(row.from) as f32 / long).clamp(0.0, 1.0);
    // A stroke said `n` times: how far through this one, and which it is.
    let nth = |n: f32| {
        let at = p * n.max(1.0);
        (at.fract(), at as i32)
    };
    let way = |k: i32| if k % 2 == 0 { 1.0 } else { -1.0 };
    let steps = 6.0;
    match kind {
        "stutter" | "roll" | "threes" | "stutters-slowing" => {
            let n = if amount > 0.0 { amount } else { 6.0 };
            let (in_it, k) = nth(n);
            let climb = if said.ends_with("climbing") {
                -4.0 * p
            } else if said.ends_with("falling") {
                4.0 * p
            } else {
                0.0
            };
            [4.0 * DOT * (1.0 - in_it).powi(2) * way(k), climb * DOT]
        }
        "loop" => {
            let (in_it, k) = nth(4.0);
            [3.0 * DOT * (1.0 - in_it).powi(2) * way(k), 0.0]
        }
        // A flight is climbed stair by stair along the line.
        "staircase" | "stairs-climbing" | "stairs-in-stairs" | "stairs-doubled"
        | "stairs-broken" => {
            let stair = (x * steps).floor();
            let reached = (p * steps).floor() + 1.0;
            let up = if stair < reached { stair + 1.0 } else { 0.0 };
            let gone = kind == "stairs-broken" && stair as i32 % 3 == 2;
            [0.0, if gone { 0.0 } else { -1.5 * DOT * up }]
        }
        "stairs-falling" => {
            let stair = (x * steps).floor();
            let reached = (p * steps).floor() + 1.0;
            let down = if stair < reached { stair + 1.0 } else { 0.0 };
            [0.0, 1.5 * DOT * down]
        }
        "dive" => [0.0, 9.0 * DOT * p * p * (0.3 + 0.7 * x)],
        "swoop" => {
            let left = (1.0 - p) * (1.0 - p);
            [
                0.0,
                9.0 * DOT * left * if amount > 0.0 { -1.0 } else { 1.0 },
            ]
        }
        "dip" => [0.0, 8.0 * DOT * (std::f32::consts::PI * p).sin()],
        // A tape stopping: the end of the line hangs back and falls over.
        "brake" => [-5.0 * DOT * p * p * x, 6.0 * DOT * p * p * x],
        "backwards" => {
            let away = (x - (1.0 - p)) * long;
            [0.0, -6.0 * DOT * (-away * away / 14.0).exp()]
        }
        "scratch" => {
            let n = if amount > 0.0 { amount } else { 2.0 };
            [5.5 * DOT * (std::f32::consts::TAU * n * p).sin(), 0.0]
        }
        "tear" => {
            let apart = 5.0 * DOT * (std::f32::consts::PI * p).sin();
            [if x < 0.5 { -apart } else { apart }, 0.0]
        }
        // Grains: every letter adrift by itself.
        "dust" | "freeze" | "smear" => {
            let far = if kind == "freeze" { 1.2 } else { 4.0 } * DOT * p.sqrt();
            let a = c as f32 * 2.399 + 7.0 * p;
            [far * a.sin(), far * (a * 1.7).cos()]
        }
        "pitched" => [0.0, (-amount / 12.0).clamp(-1.0, 1.0) * 6.0 * DOT],
        "crush" => [way(c as i32) * DOT, way((c as i32) / 2) * DOT],
        "gate" | "mask" => {
            let (in_it, _) = nth(if amount > 0.0 { amount } else { 8.0 });
            [0.0, if in_it < 0.5 { -1.5 * DOT } else { 1.5 * DOT }]
        }
        _ => [0.0, 0.0],
    }
}

/// The one word a cut is called by, to be written large.
pub fn word(said: &str) -> &str {
    let said = said.trim_start_matches(['>', ' ']);
    match said.split([' ', ',']).next().unwrap_or("") {
        _ if dark(said) => "silence",
        "another" => "swap",
        "staircase" => "stairs",
        "stairs-climbing" | "stairs-in-stairs" | "stairs-doubled" | "stairs-broken"
        | "stairs-falling" => "stairs",
        "stutters-slowing" => "stutter",
        w if w.chars().all(|c| c.is_ascii_lowercase()) => w,
        _ => "",
    }
}

/// Whether a cut takes the tape away: its line goes dark for as long.
pub fn dark(said: &str) -> bool {
    let said = said.trim_start_matches(['>', ' ']);
    said.starts_with("cut to silence") || said.starts_with("cleared")
}
