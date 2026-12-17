//! What the text screens say, typed fresh every frame from the music: the
//! VT100's spectrum in characters, the ADM-3A's drum pattern, the 3278's
//! band list and its log, the Teletype's line a beat, the headings over the
//! drawn screens (lab.wgsl draws the PET's blocks, the VT220's waterfall
//! and the Tek's trace itself).

use super::super::compose::{Cues, Kind};
use super::super::hear::Hear;
use super::super::player::BANDS;
use crate::sets::terminal::tty::{BOLD, DIM, REVERSE, Tty};

/// The text slots (lab.wgsl's screens show grid 200 + slot).
pub const VT100: usize = 0;
pub const ADM: usize = 1;
pub const PET: usize = 2;
pub const VT220: usize = 3;
pub const IBM: usize = 4;
pub const TEK: usize = 5;
pub const TELETYPE: usize = 7;

/// Lines the Teletype keeps on its paper.
const PAPER: usize = 39;
/// Lines the 3278's log keeps.
const LOG: usize = 7;

fn kind_name(k: Kind) -> &'static str {
    match k {
        Kind::Intro => "INTRO",
        Kind::Build => "BUILD",
        Kind::Drop => "DROP",
        Kind::Break => "BREAK",
        Kind::Outro => "OUTRO",
    }
}

/// A band's middle frequency, as the 3278 prints it.
fn hz(i: usize) -> String {
    let f = 40.0 * (12_000.0f32 / 40.0).powf(i as f32 / (BANDS - 1) as f32);
    if f >= 1000.0 { format!("{:4.1}K", f / 1000.0) } else { format!("{:4.0} ", f) }
}

/// `n` of `of` characters of `c`, the rest spaces.
fn bar(v: f32, of: usize, c: char) -> String {
    let n = ((v.clamp(0.0, 1.0) * of as f32).round() as usize).min(of);
    let mut s: String = std::iter::repeat_n(c, n).collect();
    s.extend(std::iter::repeat_n(' ', of - n));
    s
}

/// Text with attributes toggled round it (tty.rs's control characters).
fn attr(a: u32, s: &str) -> String {
    let c = match a {
        REVERSE => '\x01',
        BOLD => '\x02',
        _ => '\x03',
    };
    format!("{c}{s}{c}")
}

/// The screens' state between frames: the VT100's peaks, the log and the
/// paper, the last beat seen.
pub struct Screens {
    peaks: [f32; BANDS],
    log: Vec<String>,
    paper: Vec<String>,
    beat: i64,
    seed: u64,
}

impl Screens {
    pub fn new() -> Screens {
        Screens { peaks: [0.0; BANDS], log: Vec::new(), paper: Vec::new(), beat: -1, seed: u64::MAX }
    }

    /// The grids for this frame (slot, grid), `dt` seconds after the last.
    pub fn grids(&mut self, h: &Hear, bands: &[f32; BANDS], cues: &Cues, name: &str, dt: f32) -> Vec<(usize, Tty)> {
        if h.seed != self.seed {
            self.seed = h.seed;
            self.log.clear();
            self.paper.clear();
            self.beat = -1;
        }
        for (p, b) in self.peaks.iter_mut().zip(bands) {
            *p = (*p - dt * 0.6).max(*b);
        }
        let now = h.beat.floor() as i64;
        if now != self.beat {
            self.beat = now;
            self.on_beat(h, bands, cues);
        }
        vec![
            (VT100, self.vt100(h, bands, name)),
            (ADM, adm(h, cues)),
            (PET, blank(40, 18)),
            (VT220, vt220(h)),
            (IBM, self.ibm(h, bands, name)),
            (TEK, tek(h)),
            (TELETYPE, self.teletype(h)),
        ]
    }

    /// A new beat: a line for the 3278's log and the Teletype's paper.
    fn on_beat(&mut self, h: &Hear, bands: &[f32; BANDS], cues: &Cues) {
        let b = self.beat as f32;
        let hit = |hits: &[f32]| hits.iter().any(|&x| x >= b && x < b + 1.0);
        let k = if hit(&cues.kicks) { "KICK" } else { "    " };
        let s = if hit(&cues.snares) { "SNARE" } else { "     " };
        let low = bands.iter().take(8).sum::<f32>() / 8.0;
        let bar_no = self.beat.div_euclid(4) + 1;
        let beat_no = self.beat.rem_euclid(4) + 1;
        self.log.push(format!(" {bar_no:04}.{beat_no}  {k} {s}  BASS {:.2}  LEAD {:.2}  {}", h.bass, h.lead, kind_name(h.kind)));
        if self.log.len() > LOG {
            self.log.remove(0);
        }
        let level = bar(low, 30, '#');
        let mark = if hit(&cues.kicks) { 'K' } else { '.' };
        let snare = if hit(&cues.snares) { 'S' } else { '.' };
        self.paper.push(format!("{bar_no:04}.{beat_no} {mark}{snare} |{level}| {}", kind_name(h.kind)));
        if self.paper.len() > PAPER {
            self.paper.remove(0);
        }
    }

    /// The VT100: the 24 bands as columns of characters, a peak over each,
    /// the bars bright near the top; a reverse-video title and status.
    fn vt100(&self, h: &Hear, bands: &[f32; BANDS], name: &str) -> Tty {
        let mut t = Tty::new(80, 24);
        t.cursor = false;
        let title = format!(" VT100 SPECTRUM  {:<40} {:3.0} BPM ", name.chars().take(40).collect::<String>(), h.bpm);
        t.at(0, 0, &attr(REVERSE, &format!("{title:<79}")));
        const ROWS: usize = 19;
        for (i, (b, p)) in bands.iter().zip(&self.peaks).enumerate() {
            let x = 4 + i * 3;
            let level = b.clamp(0.0, 1.0) * ROWS as f32;
            let full = level.floor() as usize;
            let peak = ((p.clamp(0.0, 1.0) * ROWS as f32) as usize).min(ROWS - 1);
            for r in 0..ROWS {
                let y = 21 - r;
                let s = if r < full {
                    if r * 4 > ROWS * 3 { attr(BOLD, "##") } else { "##".into() }
                } else if r == full && level.fract() > 0.5 {
                    "..".into()
                } else if r == peak {
                    "--".into()
                } else {
                    continue;
                };
                t.at(x, y, &s);
            }
        }
        t.at(0, 22, &attr(DIM, "    40         100           300          1K           3K          8K  12K"));
        let status = format!(
            " {:<6} BAR {:04}  KICK {}  SNARE {}  BUILD {}",
            kind_name(h.kind),
            (h.beat / 4.0).floor() as i64 + 1,
            bar(h.kick, 6, '*'),
            bar(h.snare, 6, '*'),
            bar(h.build, 10, '>'),
        );
        t.at(0, 23, &attr(REVERSE, &format!("{status:<79}")));
        t
    }

    /// The 3278: the bands as a list of green bars in two columns, the log
    /// of the last beats under it, the operator's status line.
    fn ibm(&self, h: &Hear, bands: &[f32; BANDS], name: &str) -> Tty {
        let mut t = Tty::new(80, 24);
        t.cursor = false;
        t.at(1, 0, &attr(BOLD, &format!("DUBMON  {:<44}", name.chars().take(44).collect::<String>())));
        t.at(62, 0, &format!("SECTION {}", kind_name(h.kind)));
        t.at(1, 1, &"-".repeat(78));
        for (i, b) in bands.iter().enumerate() {
            let (x, y) = if i < 12 { (1, 2 + i) } else { (41, 2 + i - 12) };
            let s = format!("{}HZ {}", hz(i), bar(*b, 28, '='));
            if *b > 0.8 {
                t.at(x, y, &attr(BOLD, &s));
            } else {
                t.at(x, y, &s);
            }
        }
        t.at(1, 14, &"-".repeat(78));
        for (i, line) in self.log.iter().enumerate() {
            let s = if i + 1 == self.log.len() { attr(BOLD, line) } else { line.clone() };
            t.at(1, 15 + i, &s);
        }
        t.at(0, 23, &attr(REVERSE, &format!("{:<79}", " SYSTEM A   4B   ONLINE                                              PROG 753")));
        t
    }

    /// The Teletype: a line a beat, typed out over the beat's first half.
    fn teletype(&self, h: &Hear) -> Tty {
        let mut t = Tty::new(72, 40);
        t.cursor = false;
        let n = self.paper.len();
        for (i, line) in self.paper.iter().enumerate() {
            if i + 1 == n {
                let shown = ((h.beat.fract() * 2.0).min(1.0) * line.len() as f32) as usize;
                for c in line.chars().take(shown) {
                    t.put(c);
                }
            } else {
                for c in line.chars() {
                    t.put(c);
                }
                t.put('\n');
            }
        }
        t
    }
}

/// An empty grid of a size (its scan lines are the picture's).
fn blank(cols: usize, rows: usize) -> Tty {
    let mut t = Tty::new(cols, rows);
    t.cursor = false;
    t
}

/// The ADM-3A: the drum pattern of this bar and the next, a step a
/// sixteenth, the step playing in reverse video; under it the song's
/// sections as a strip with a cursor where the music is.
fn adm(h: &Hear, cues: &Cues) -> Tty {
    let mut t = blank(80, 24);
    let bar0 = (h.beat / 4.0).floor() * 4.0;
    t.at(1, 0, &format!("ADM-3A   PATTERN   BAR {:04}   {}", (bar0 / 4.0) as i64 + 1, kind_name(h.kind)));
    let now = ((h.beat - bar0) * 4.0).floor() as usize;
    for (block, from) in [(0usize, bar0), (1, bar0 + 4.0)] {
        let y = 3 + block * 7;
        t.at(1, y - 1, if block == 0 { "THIS BAR" } else { "NEXT BAR" });
        let rows: [(&str, &[f32]); 2] = [("KICK ", &cues.kicks), ("SNARE", &cues.snares)];
        for (r, (label, hits)) in rows.iter().enumerate() {
            t.at(1, y + r, label);
            for s in 0..16 {
                let at = from + s as f32 * 0.25;
                let on = hits.iter().any(|&x| x >= at - 0.01 && x < at + 0.24);
                let cell = if on { "[#]" } else { " . " };
                let x = 8 + s * 4;
                if block == 0 && s == now {
                    t.at(x, y + r, &attr(REVERSE, cell));
                } else {
                    t.at(x, y + r, cell);
                }
            }
        }
        t.at(1, y + 2, "WUB  ");
        for s in 0..16 {
            let at = from + s as f32 * 0.25;
            let c = match cues.wubs.iter().find(|w| at >= w.0 - 0.01 && at < w.1) {
                Some(w) if (w.0 - at).abs() < 0.13 => "<~~",
                Some(_) => "~~~",
                None => " . ",
            };
            let x = 8 + s * 4;
            if block == 0 && s == now {
                t.at(x, y + 2, &attr(REVERSE, c));
            } else {
                t.at(x, y + 2, c);
            }
        }
    }
    // the song as a strip: a letter a section, as wide as it is long
    let last = cues.sections.last().map_or(64.0, |s| s.0 + 32.0).max(1.0);
    let width = 76.0;
    let mut strip = String::new();
    for x in 0..76 {
        let b = x as f32 / width * last;
        let k = cues.sections.iter().rev().find(|s| s.0 <= b).map_or(Kind::Intro, |s| s.1);
        strip.push(match k {
            Kind::Intro => 'i',
            Kind::Build => '/',
            Kind::Drop => '#',
            Kind::Break => '-',
            Kind::Outro => 'o',
        });
    }
    t.at(1, 18, "SONG");
    t.at(2, 19, &strip);
    let at = ((h.beat / last * width) as usize).min(75);
    t.at(2 + at, 20, "^");
    t.at(1, 22, &attr(DIM, "  i intro   / build   # drop   - break   o outro"));
    t
}

/// The VT220's heading over its waterfall: the lead's level.
fn vt220(h: &Hear) -> Tty {
    let mut t = blank(80, 24);
    t.at(1, 0, &attr(REVERSE, &format!(" VT220  WATERFALL  LEAD {} ", bar(h.lead, 24, '|'))));
    t
}

/// The Tek's labels in its alpha mode, top left.
fn tek(h: &Hear) -> Tty {
    let mut t = blank(74, 35);
    t.at(1, 0, &format!("TEK 4014  SCOPE  BASS {:.2}", h.bass));
    t
}
