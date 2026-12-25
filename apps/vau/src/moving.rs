//! How the page moves with the music: how far each letter is off its place
//! now, worked out from what is struck, sung, slid and cut at this moment and
//! from nothing else, so each movement means one thing. A kick drops the
//! page, most of all the line of whoever struck it; a snare is a ripple
//! out from its line; a note lifts or marches the letters of its player's
//! line (a riff marching step by step, fugue voices chasing across their
//! lines, a tremolo shivering, a held chord breathing); an 808 or guitar
//! slide bends its line as it glides; a cut moves the line it is on, and
//! its own row, by its kind; a drop opens the page. Everything comes to
//! rest: what is not sounding is a page of text.

use crate::page::{Beat, Page, Slide};
use compose::vau::Sound;

/// Off its place, in eighths of a font's dot, across and down.
pub type Push = [f32; 2];

/// A dot of the font.
const DOT: f32 = 8.0;
/// How long a drum stroke is felt (seconds).
const FELT: f64 = 0.7;
/// How long melodic contours linger so voices visibly chase each other (s).
const MELODY_FELT: f64 = 1.8;
/// Maximum real-bar lookback for long sustained chords/drones.
const HOLD_BARS: f64 = 4.0;
/// How long a pitch slide eases back to rest after `s.to` (seconds).
pub const SLIDE_RELEASE: f64 = 0.15;
/// Rows a second a ripple runs.
pub const RUNS: f32 = 70.0;

/// The page at one moment.
pub struct Now<'a> {
    page: &'a Page,
    bar: f64,
    /// Seconds a bar lasts.
    bar_secs: f64,
    /// Song-wide index of `felt[0]`, so snare ripple parity never flips as older beats leave.
    felt_first: usize,
    /// The strokes and notes still felt for crisp percussion.
    felt: &'a [Beat],
    /// Recent and still-held notes for melodic contours, riffs and drones.
    melody: &'a [Beat],
    /// Candidate pitch slides sorted by `from` (filter by `to` via [`Now::active_slides`]).
    slides: &'a [Slide],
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

/// Pre-filtered active musical state for one player's row, computed once per
/// row so evaluating every column stays cheap.
#[derive(Clone, Debug, Default)]
pub struct RowNotes {
    /// Active real pitch slide: `(progress 0..1, semitones, fade 0..1)`.
    pub slide: Option<(f32, f32, f32)>,
    /// Whether this player is currently playing fast tremolo picking.
    pub tremolo: bool,
    /// Time-varying phase (radians) for tremolo shimmer.
    pub tremolo_phase: f32,
    /// Whether this song is non-percussive polyphony (e.g. baroque fugue).
    pub polyphony: bool,
    /// Whether this player is marching a rhythmic riff (non-cut genre with drums).
    pub marching: bool,
    /// Active/recent notes of this player: `(x_frac 0..1, pitch_norm 0..1, amp 0..1, held, age_s)`.
    pub notes: Vec<(f32, f32, f32, bool, f32)>,
}

impl RowNotes {
    pub fn is_empty(&self) -> bool {
        self.slide.is_none() && self.notes.is_empty()
    }

    /// Push `[dx, dy]` and local letter highlight (`0..1`) for column `c`.
    pub fn letter(&self, row: Row, c: usize) -> (Push, f32) {
        if self.is_empty() {
            return ([0.0, 0.0], 0.0);
        }
        let long = row.to.saturating_sub(row.from).max(1) as f32;
        let x = (c.saturating_sub(row.from) as f32 / long).clamp(0.0, 1.0);
        let mut dx = 0.0f32;
        let mut dy = 0.0f32;
        let mut glow = 0.0f32;

        // 1. Real 808 / guitar slide: bends the whole line along the glide curve.
        if let Some((p, semis, fade)) = self.slide {
            let norm = (semis / 12.0).clamp(-1.0, 1.0);
            // Smooth S-curve across the line that follows progress `p`: letters
            // behind the slide head rise/dip toward the target pitch, with a
            // pronounced wave right at the active bend point `x ≈ p`.
            let edge = ((x - p + 0.25) / 0.5).clamp(0.0, 1.0);
            let s_curve = edge * edge * (3.0 - 2.0 * edge);
            let bend = (0.35 + 0.65 * s_curve) * (0.25 + 0.75 * p);
            let away = (x - p) * long;
            let crest = (-away * away / 18.0).exp();
            dy += -norm * 3.6 * DOT * bend * fade;
            dx += norm.signum() * 1.8 * DOT * crest * fade;
            glow = glow.max(0.85 * crest * fade);
        }

        // 2. Real notes: marching riff, chasing fugue contour, tremolo shimmer, or held breath.
        let mut best_up = 0.0f32;
        let mut best_push_x = 0.0f32;
        for &(nx, height, amp, held, age) in &self.notes {
            let over = row.from as f32 + nx * long;
            let away = c as f32 - over;
            if held {
                // Sustained chord / organ / drone: slow breathing arch across the line.
                let phase = (x - nx) * std::f32::consts::TAU;
                let breath = 0.5 + 0.5 * (phase - age * 1.4).cos();
                let lift = 1.6 * DOT * (0.4 + 0.6 * height) * amp * breath;
                best_up = best_up.max(lift);
                glow = glow.max(0.45 * amp * breath);
            } else if self.polyphony {
                // Fugue / polyphony: wide traveling pitch wave so voices chase each other.
                let near = (-away * away / 12.0).exp();
                let pitch_off = (height - 0.35) * 3.8 * DOT * near * amp;
                if pitch_off.abs() > best_up.abs() {
                    best_up = pitch_off;
                }
                glow = glow.max(0.85 * near * amp);
            } else if self.marching {
                // Marching riff: crisp forward stomp + pitch heave stepping along the line.
                let near = (-away * away / 8.0).exp();
                let lift = 3.2 * DOT * (0.35 + 0.65 * height) * near * amp;
                best_up = best_up.max(lift);
                let stomp = 2.4 * DOT * near * (-7.0 * age).exp();
                if stomp > best_push_x {
                    best_push_x = stomp;
                }
                glow = glow.max(0.90 * near * amp);
            } else {
                // Standard melodic lift (breakcore/dubstep/trap lead).
                let near = (-away * away / 7.0).exp();
                let lift = 3.4 * DOT * (0.35 + 0.65 * height) * near * amp;
                best_up = best_up.max(lift);
                glow = glow.max(0.70 * near * amp);
            }
        }
        dx += best_push_x;
        dy -= best_up;

        // 3. Fast tremolo picking (black metal): crisp alternating micro-shimmer moving in time.
        if self.tremolo {
            let phase = (c as f32 * 0.7 + self.tremolo_phase).sin();
            let alt = if c % 2 == 0 { 1.0 } else { -1.0 };
            dy += alt * 1.1 * DOT * phase;
        }

        ([dx, dy], glow.clamp(0.0, 1.0))
    }
}

impl<'a> Now<'a> {
    pub fn new(page: &'a Page, bar: f64) -> Now<'a> {
        let bar_secs = (240.0 * page.meter / page.bpm.max(1.0)).max(0.01);
        let first = page.beats.partition_point(|b| b.at < bar - FELT / bar_secs);
        let last = page.beats.partition_point(|b| b.at <= bar);
        let melody_span = (MELODY_FELT / bar_secs).max(HOLD_BARS);
        let mel_first = page.beats.partition_point(|b| b.at < bar - melody_span);
        // `page.slides` is sorted by `from`, never by `to`: search by `from`
        // back to `max_slide_bars + tail` and filter by `to` in `active_slides`.
        let slide_lookback = page.max_slide_bars.max(4.0) + SLIDE_RELEASE / bar_secs;
        let slide_first = page
            .slides
            .partition_point(|s| s.from < bar - slide_lookback);
        let slide_last = page.slides.partition_point(|s| s.from <= bar);
        let landed = (page.sections.iter())
            .filter(|s| s.role == compose::pattern::score::Role::Hard && s.from > 0.0)
            .map(|s| ((bar - s.from) * bar_secs) as f32)
            .find(|a| (0.0..1.1).contains(a));
        Now {
            page,
            bar,
            bar_secs,
            felt_first: first,
            felt: page.beats.get(first..last).unwrap_or_default(),
            melody: page.beats.get(mel_first..last).unwrap_or_default(),
            slides: page.slides.get(slide_first..slide_last).unwrap_or_default(),
            landed,
        }
    }

    /// Whether nothing at all is felt.
    pub fn still(&self) -> bool {
        self.felt.is_empty()
            && self.active_slides().next().is_none()
            && self.landed.is_none()
            && !self.melody.iter().any(|b| {
                matches!(b.what, Sound::Note(_))
                    && (b.at + f64::from(b.len) > self.bar || self.age(b.at) < MELODY_FELT as f32)
            })
    }

    /// Seconds a bar lasts.
    pub fn bar_secs(&self) -> f64 {
        self.bar_secs
    }

    /// The strokes and notes still felt, and how long ago each was (s).
    pub fn felt(&self) -> impl Iterator<Item = (&Beat, f32)> {
        self.felt.iter().map(|b| (b, self.age(b.at)))
    }

    /// Recent/sustained melodic notes within the melody/hold window.
    pub fn melody(&self) -> impl Iterator<Item = (&Beat, f32)> {
        self.melody.iter().map(|b| (b, self.age(b.at)))
    }

    /// Pitch slides still active (or inside their [`SLIDE_RELEASE`] tail) at `bar`.
    pub fn active_slides(&self) -> impl Iterator<Item = &Slide> {
        let cutoff = self.bar - SLIDE_RELEASE / self.bar_secs;
        self.slides
            .iter()
            .filter(move |s| s.from <= self.bar && s.to > cutoff)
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

    pub fn age(&self, at: f64) -> f32 {
        ((self.bar - at) * self.bar_secs).max(0.0) as f32
    }

    /// Pre-filtered active notes and slides for player `ink`.
    pub fn row_notes(&self, ink: u8) -> RowNotes {
        let mut out = RowNotes {
            polyphony: !self.page.has_drums,
            marching: !self.page.has_cuts && self.page.has_drums,
            tremolo_phase: ((self.bar * self.bar_secs) * 26.0) as f32,
            ..RowNotes::default()
        };
        // Active real slide for this player (latest if overlapping).
        let cutoff = self.bar - SLIDE_RELEASE / self.bar_secs;
        let release_s = SLIDE_RELEASE as f32;
        for s in self.slides.iter().rev() {
            if s.ink != ink || s.from > self.bar || s.to <= cutoff {
                continue;
            }
            let span = (s.to - s.from).max(1e-6);
            if self.bar <= s.to {
                let p = ((self.bar - s.from) / span).clamp(0.0, 1.0) as f32;
                let fade = (p / 0.15).min(1.0);
                out.slide = Some((p, s.semis, fade));
                break;
            } else {
                let past = ((self.bar - s.to) * self.bar_secs) as f32;
                if past < release_s {
                    let fade = (1.0 - past / release_s).clamp(0.0, 1.0);
                    out.slide = Some((1.0, s.semis, fade));
                    break;
                }
            }
        }

        let (low, high) = (self.page.reach.get(usize::from(ink)).copied())
            .filter(|r| r.0 <= r.1)
            .unwrap_or((0.0, 0.0));
        // Count distinct onset moments (> 25 ms apart) so a 6-note chord counts as 1 strum, not tremolo.
        let mut fast_moments = 0usize;
        let mut last_moment: Option<f64> = None;
        for b in self.melody.iter().filter(|b| b.ink == ink) {
            let Sound::Note(pitch) = b.what else { continue };
            let age = self.age(b.at);
            let dur_s = (f64::from(b.len) * self.bar_secs) as f32;
            let still_held = b.len >= 0.45 && age <= dur_s + 0.35;
            let max_age = if out.polyphony {
                MELODY_FELT as f32
            } else {
                0.85
            };
            if !still_held && age > max_age {
                continue;
            }
            if age < 0.55 && last_moment.is_none_or(|prev| (b.at - prev) * self.bar_secs > 0.025) {
                fast_moments += 1;
                last_moment = Some(b.at);
            }
            let height = if high > low {
                ((pitch - low) / (high - low)).clamp(0.0, 1.0)
            } else {
                0.55
            };
            let amp = if still_held {
                let attack = (age / 0.18).min(1.0);
                let release = if age <= dur_s {
                    1.0
                } else {
                    (1.0 - (age - dur_s) / 0.35).clamp(0.0, 1.0)
                };
                attack * release
            } else if out.polyphony {
                let attack = (age / 0.08).min(1.0);
                attack * (-1.6 * age).exp()
            } else {
                (-4.0 * age).exp()
            };
            if amp < 0.04 {
                continue;
            }
            // In polyphony (fugue), sweep across 2 bars so subjects travel visibly across the line.
            let cycle = if out.polyphony { 2.0 } else { 1.0 };
            let nx = (b.at.rem_euclid(cycle) / cycle) as f32;
            out.notes.push((nx, height, amp, still_held, age));
        }
        // Keep only the most recent notes if extremely dense so inner column loops stay fast.
        if out.notes.len() > 14 {
            let drop = out.notes.len() - 14;
            out.notes.drain(..drop);
        }
        out.tremolo = fast_moments >= 6;
        out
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
                    let far = if own { 4.2 } else { 2.2 };
                    drop = drop.max(far * DOT * (-11.0 * age).exp());
                }
                Sound::Snare => {
                    let away = (row.y - snare.unwrap_or(middle)).abs();
                    let since = age - away / RUNS;
                    if since >= 0.0 {
                        let far = 4.2 * DOT * (-10.0 * since - away / 16.0).exp();
                        if far > ripple.abs() {
                            // Use the beat's song-wide index so direction never flips
                            // when an older unrelated beat leaves `felt`.
                            let beat_idx = self.felt_first + k;
                            let odd = (row.y as i64 + beat_idx as i64) % 2 == 0;
                            ripple = if odd { far } else { -far };
                        }
                    }
                }
                Sound::Drum if own => drop = drop.max(0.9 * DOT * (-22.0 * age).exp()),
                _ => {}
            }
        }
        by[0] += ripple;
        by[1] += drop;
        if let Some(age) = self.landed {
            by[1] +=
                (0.8 * (row.y - middle) * DOT * (-6.0 * age).exp()).clamp(-3.5 * DOT, 3.5 * DOT);
        }
        by
    }

    /// What lifts the letter in column `c` of a row: the notes of the
    /// player whose line it is.
    #[allow(dead_code)]
    pub fn letter(&self, row: Row, c: usize) -> f32 {
        let Some(ink) = row.ink else { return 0.0 };
        self.row_notes(ink).letter(row, c).0[1]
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
            [0.0, if gone { 0.0 } else { -0.8 * DOT * up }]
        }
        "stairs-falling" => {
            let stair = (x * steps).floor();
            let reached = (p * steps).floor() + 1.0;
            let down = if stair < reached { stair + 1.0 } else { 0.0 };
            [0.0, 0.8 * DOT * down]
        }
        "dive" => [0.0, 4.8 * DOT * p * p * (0.3 + 0.7 * x)],
        "swoop" => {
            let left = (1.0 - p) * (1.0 - p);
            [
                0.0,
                4.8 * DOT * left * if amount > 0.0 { -1.0 } else { 1.0 },
            ]
        }
        "dip" => [0.0, 4.5 * DOT * (std::f32::consts::PI * p).sin()],
        // A tape stopping: the end of the line hangs back and falls over.
        "brake" => [-4.2 * DOT * p * p * x, 4.2 * DOT * p * p * x],
        "backwards" => {
            let away = (x - (1.0 - p)) * long;
            [0.0, -4.4 * DOT * (-away * away / 14.0).exp()]
        }
        "scratch" => {
            let n = if amount > 0.0 { amount } else { 2.0 };
            [4.5 * DOT * (std::f32::consts::TAU * n * p).sin(), 0.0]
        }
        "tear" => {
            let apart = 4.2 * DOT * (std::f32::consts::PI * p).sin();
            [if x < 0.5 { -apart } else { apart }, 0.0]
        }
        // Grains: every letter adrift by itself.
        "dust" | "freeze" | "smear" => {
            let far = if kind == "freeze" { 1.2 } else { 3.2 } * DOT * p.sqrt();
            let a = c as f32 * 2.399 + 7.0 * p;
            [far * a.sin(), far * (a * 1.7).cos()]
        }
        "pitched" => [0.0, (-amount / 12.0).clamp(-1.0, 1.0) * 4.2 * DOT],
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
