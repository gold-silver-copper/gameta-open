//! A song number and genre identify a written song and its visual score.

use ::compose::pattern::breakcore;
use ::compose::pattern::draw::{Group, Takes};
use ::compose::pattern::dubstep;
use ::compose::pattern::lane::{Cue, Gesture};
use ::compose::pattern::lower::{self, RATE, Seen, Tapes};
use ::compose::pattern::score::{Edit, Fit, Mark, Part, Role, Score};
use ::compose::pattern::thall;
use ::compose::pattern::tower::{catalog, compose, genre::GenreSpec};
use ::compose::pattern::trap;
use synth::instruments::node::kit::Drum;

macro_rules! genres {
    ($($id:ident: $name:literal => $write:expr,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum GenreId { $($id,)* }

        impl GenreId {
            pub const ALL: &'static [GenreId] = &[$(GenreId::$id,)*];

            pub fn name(self) -> &'static str {
                match self { $(GenreId::$id => $name,)* }
            }

            fn write(self, seed: u64, scopes: bool, tapes: &mut Tapes) -> Result<Written, String> {
                let mut began = std::time::Instant::now();
                match self {
                    $(GenreId::$id => finish_written(
                        $name, seed, &($write)(seed).map_err(|e| e.to_string())?, scopes, tapes, &mut began,
                    ),)*
                }
            }
        }
    };
}

genres! {
    Breakcore: "breakcore" => |n| breakcore::breakcore(&Takes::of(n), &Default::default()),
    Thall: "thall" => |n| thall::thall(&Takes::of(n), &Default::default()),
    Dubstep: "dubstep" => |n| dubstep::dubstep(&Takes::of(n), &Default::default()),
    Trap: "trap" => |n| trap::trap(&Takes::of(n), &Default::default()),
    DungeonSynth: "dungeon synth" => |n| catalog_score(&catalog::DUNGEON_SYNTH, n),
    BlackMetal: "black metal" => |n| catalog_score(&catalog::BLACK_METAL, n),
    Baroque: "baroque" => |n| catalog_score(&catalog::BAROQUE, n),
}

fn catalog_score(
    spec: &GenreSpec,
    seed: u64,
) -> Result<Score<::compose::pattern::tower::TowerLock>, ::compose::pattern::time::Refused> {
    let band = spec.band.build_seeded(seed);
    let (mut score, _) = compose::perform(spec, &band, seed, Some(170.0))?;
    score.drew("band", band.name.to_owned());
    Ok(score)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    Any,
    Genre(GenreId),
}

impl Selection {
    pub fn all() -> impl Iterator<Item = Self> {
        std::iter::once(Self::Any).chain(GenreId::ALL.iter().copied().map(Self::Genre))
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Genre(genre) => genre.name(),
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        let name = name.replace('-', " ");
        Self::all().find(|choice| choice.name() == name)
    }

    pub fn next(self) -> Self {
        Self::all()
            .skip_while(|choice| *choice != self)
            .nth(1)
            .unwrap_or(Self::Any)
    }

    pub fn tune(self, seed: u64) -> Tune {
        let genre = match self {
            Self::Genre(genre) => genre,
            Self::Any => {
                // A stable, mixed choice for each song number, independent of play history.
                let mut k = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
                k = (k ^ (k >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                k = (k ^ (k >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                let index = ((k ^ (k >> 31)) % GenreId::ALL.len() as u64) as usize;
                GenreId::ALL
                    .get(index)
                    .copied()
                    .unwrap_or(GenreId::Breakcore)
            }
        };
        Tune { genre, seed }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tune {
    pub genre: GenreId,
    pub seed: u64,
}

impl Tune {
    pub fn write(self, scopes: bool, tapes: &mut Tapes) -> Result<Written, String> {
        self.genre.write(self.seed, scopes, tapes)
    }
}

impl std::fmt::Display for Tune {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let genre = self.genre.name();
        if genre.contains(' ') {
            write!(f, "--genre '{genre}' --seed {}", self.seed)
        } else {
            write!(f, "--genre {genre} --seed {}", self.seed)
        }
    }
}

fn finish_written<G: Group>(
    genre: &'static str,
    seed: u64,
    score: &Score<G>,
    live: bool,
    tapes: &mut Tapes,
    c: &mut std::time::Instant,
) -> Result<Written, String> {
    let ms = |c: &mut std::time::Instant| {
        let t = c.elapsed().as_millis() as u64;
        *c = std::time::Instant::now();
        t
    };
    let scored = ms(c);
    let (song, seen) =
        lower::lower_seen(score, &[], false, live.then_some(&crate::scope::tap), tapes)
            .map_err(|e| e.to_string())?;
    let lowered = ms(c);
    let sheet = Sheet::of(genre, seed, score, &seen);
    Ok(Written {
        sheet,
        song,
        took: [scored, lowered, ms(c)],
    })
}

/// A song written: what the engine plays and what the window draws.
pub struct Written {
    pub song: synth::song::Song,
    pub sheet: Sheet,
    /// How long writing it took (ms): the score, the lowering (recording
    /// and capturing its takes), the view.
    pub took: [u64; 3],
}

/// What the window draws of a song: its sections, its parts' notes, its
/// tapes and its moves, in bars.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub genre: &'static str,
    pub seed: u64,
    pub bpm: f64,
    /// Its length (bars).
    pub bars: f64,
    pub key: i32,
    pub sections: Vec<SectionView>,
    pub parts: Vec<PartView>,
    /// Its tapes, and what happens bar by bar, in words.
    pub tapes: Vec<TapeView>,
    pub script: Vec<(f64, String)>,
    /// The lane's moves, in order of their starts.
    pub moves: Vec<MoveView>,
    /// What the writer says it drew (the world, the mode, each break's
    /// family, the kick, the lead voice).
    pub drawn: Vec<(&'static str, String)>,
    /// Each bar's chord by name (none where the writer says no harmony).
    pub chords: Vec<String>,
}

/// A move of the lane as the window shows it: from and to (bars), in
/// words, as a tracker's short code, and which kind of move it is (its
/// colour's place).
#[derive(Clone, Debug)]
pub struct MoveView {
    pub from: f64,
    pub to: f64,
    pub said: String,
    pub code: String,
    pub kind: usize,
}

/// A tape as the window shows it: its take's waveform in stereo (the
/// lowest and the highest sample of the left channel, then of the right,
/// in each of [`COLUMNS`] equal stretches), its slices (fractions of the
/// take, and what was struck there), and its steps in the song.
#[derive(Clone, Debug)]
pub struct TapeView {
    pub part: usize,
    /// The take's own tempo (bpm): what it was played at before it was
    /// fitted to the song, and how it is fitted, in words.
    pub bpm: f64,
    pub fit: String,
    pub peaks: Vec<[f32; 4]>,
    pub slices: Vec<(f32, f32, Option<Mark>)>,
    pub steps: Vec<StepView>,
}

/// One step of a tape's phrases: where (bars), how long, the slice it
/// plays, what is done to it, and whether it only goes on with a play
/// begun on a step before (nothing is struck here).
#[derive(Clone, Debug)]
pub struct StepView {
    pub at: f64,
    pub len: f64,
    pub slice: usize,
    pub edits: Vec<Edit>,
    pub held: bool,
}

/// Columns of a tape's waveform.
pub const COLUMNS: usize = 2048;

impl TapeView {
    fn of(seen: &Seen, tape: &::compose::pattern::score::Tape, song_bpm: f64) -> TapeView {
        let [l, r] = seen.reel.channels();
        let n = l.len().max(1);
        let peaks = (0..COLUMNS)
            .map(|c| {
                let a = c * n / COLUMNS;
                let b = ((c + 1) * n / COLUMNS).max(a + 1).min(n);
                let side = |s: &[f32]| {
                    let stretch = s.get(a..b.min(s.len())).unwrap_or(&[]);
                    stretch
                        .iter()
                        .fold([0.0f32, 0.0], |[lo, hi], x| [lo.min(*x), hi.max(*x)])
                };
                let ([l0, l1], [r0, r1]) = (side(l), side(r));
                [l0, l1, r0, r1]
            })
            .collect();
        let frames = n as f32;
        let slices = (seen.slices.iter())
            .map(|(a, b, m)| (*a as f32 / frames, *b as f32 / frames, *m))
            .collect();
        let mut steps = Vec::new();
        for c in &tape.phrases {
            let (at, step) = (c.at.to_f64(), c.step.to_f64());
            for (k, slice) in c.ground.iter().enumerate() {
                let play = (c.plays.iter())
                    .find(|p| (p.step as usize..(p.step + p.steps.max(1)) as usize).contains(&k));
                let (slice, edits, held) = match play {
                    Some(p) if p.step as usize == k => (*slice, p.edits.clone(), false),
                    Some(p) => (
                        c.ground.get(p.step as usize).copied().unwrap_or(*slice),
                        Vec::new(),
                        true,
                    ),
                    None => (*slice, Vec::new(), false),
                };
                steps.push(StepView {
                    at: at + k as f64 * step,
                    len: step,
                    slice,
                    edits,
                    held,
                });
            }
        }
        steps.sort_by(|a, b| a.at.total_cmp(&b.at));
        let take = tape.take.bpm.get();
        let record = 12.0 * (song_bpm / take.max(1.0)).log2();
        let fit = match tape.fit {
            Fit::Record => format!("as a record, {record:+.1} st"),
            Fit::Hybrid { semis } => format!("{semis:+.1} st by speed, the rest in grains"),
        };
        TapeView {
            part: seen.part,
            bpm: take,
            fit,
            peaks,
            slices,
            steps,
        }
    }

    /// The step sounding at bar `bar`, if one is.
    pub fn at(&self, bar: f64) -> Option<&StepView> {
        let k = self.steps.partition_point(|s| s.at <= bar);
        self.steps
            .get(k.checked_sub(1)?)
            .filter(|s| bar < s.at + s.len)
    }

    /// The steps that begin in the bars `from..to`.
    pub fn within(&self, from: f64, to: f64) -> &[StepView] {
        let a = self.steps.partition_point(|s| s.at < from - 1e-9);
        let b = self.steps.partition_point(|s| s.at < to - 1e-9);
        self.steps.get(a..b).unwrap_or(&[])
    }

    /// The column of its waveform at fraction `x` of the take.
    pub fn column(&self, j: usize, n: usize) -> [f32; 4] {
        let n = n.max(1);
        let a = j * COLUMNS / n;
        let b = ((j + 1) * COLUMNS / n).max(a + 1);
        let span = self.peaks.get(a..b.min(self.peaks.len())).unwrap_or(&[]);
        span.iter()
            .fold([0.0; 4], |[l0, l1, r0, r1], [a, b, c, d]| {
                [l0.min(*a), l1.max(*b), r0.min(*c), r1.max(*d)]
            })
    }
}

/// The kinds of move there are, in the order of their colours' places.
pub const MOVE_KINDS: usize = 14;

/// A move's kind (its colour's place) and its short code.
pub fn move_code(g: Gesture) -> (usize, String) {
    match g {
        Gesture::Stutter { strokes } => (0, format!("STUT{}", strokes.min(99))),
        Gesture::Roll { strokes } => (1, format!("RLL{}", strokes.min(99))),
        Gesture::Reverse => (2, "REV".into()),
        Gesture::Stop => (3, "STOP".into()),
        Gesture::Gate { .. } => (4, "GATE".into()),
        Gesture::Cut => (5, "CUT".into()),
        Gesture::Threes => (6, "3S".into()),
        Gesture::Loop => (7, "LOOP".into()),
        Gesture::Staircase => (8, "STEP".into()),
        Gesture::Repitch { by } => (9, format!("RP{by:+.0}")),
        Gesture::Smear => (10, "SMR".into()),
        Gesture::Crush => (11, "CRSH".into()),
        Gesture::Swap => (12, "SWP".into()),
        Gesture::Barrage => (13, "BRG".into()),
    }
}

/// What is done to a play as a tracker's effect column says it, with the
/// kind of move it is like (for its colour).
pub fn edit_code(e: &Edit) -> Option<(usize, String)> {
    Some(match *e {
        Edit::Reverse => (2, "REV".into()),
        Edit::Strike {
            n, ratio: Some(_), ..
        } => (1, format!("DRL{}", n.min(99))),
        Edit::Strike { n, .. } => (0, format!("x{}", n.min(999))),
        Edit::Brake(_) => (3, "STOP".into()),
        Edit::Gate { .. } => (4, "GATE".into()),
        Edit::Rest => (5, "REST".into()),
        Edit::Smear => (10, "SMR".into()),
        Edit::Pitch(_) | Edit::Velocity(_) => return None,
    })
}

/// A pitch class's name.
pub fn pc_name(pc: i32) -> &'static str {
    const NAMES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    NAMES
        .get(pc.rem_euclid(12) as usize)
        .copied()
        .unwrap_or("?")
}

/// A MIDI pitch as a note's name and its octave (`F#1`).
pub fn note_name(midi: i32) -> String {
    format!("{}{}", pc_name(midi), midi.div_euclid(12) - 1)
}

/// Standard chord interval shapes and their suffixes (shared by published
/// harmony naming and duration-weighted derivation).
const CHORD_SHAPES: [(&[i32], &str); 8] = [
    (&[0, 4, 7, 11], "maj7"),
    (&[0, 3, 7, 10], "m7"),
    (&[0, 4, 7, 10], "7"),
    (&[0, 4, 7], ""),
    (&[0, 3, 7], "m"),
    (&[0, 3, 6], "dim"),
    (&[0, 5, 7], "sus4"),
    (&[0, 7], "5"),
];

/// A chord (a set of pitch classes, bit `k` class `k`) by name where it is
/// a plain one over one of its notes (the key's own first), else its notes.
pub fn chord_name(set: u16, key: i32) -> String {
    let has = |pc: i32| set >> pc.rem_euclid(12) & 1 == 1;
    let count = set.count_ones() as usize;
    if count == 0 {
        return String::new();
    }
    for (shape, word) in CHORD_SHAPES {
        if shape.len() != count {
            continue;
        }
        let root = (0..12)
            .map(|k| key + k)
            .find(|root| has(*root) && shape.iter().all(|s| has(root + s)));
        if let Some(root) = root {
            return format!("{}{word}", pc_name(root));
        }
    }
    let notes: Vec<&str> = (0..12).filter(|pc| has(*pc)).map(pc_name).collect();
    notes.join(" ")
}

/// A section's treatments in words: the theme's turns (`theme: ...`)
/// gathered under one `theme:`, e.g. "crushed, theme: bars reversed,
/// answer first".
pub fn treated_said(words: &[&str]) -> String {
    let (theme, rest): (Vec<&str>, Vec<&str>) =
        words.iter().partition(|w| w.starts_with("theme: "));
    let mut all: Vec<String> = rest.iter().map(|w| (*w).to_owned()).collect();
    if !theme.is_empty() {
        let turns: Vec<&str> = theme
            .iter()
            .map(|w| w.trim_start_matches("theme: "))
            .collect();
        all.push(format!("theme: {}", turns.join(", ")));
    }
    all.join(", ")
}

/// What is done to a play, in words.
pub fn said(e: &Edit) -> Option<String> {
    Some(match *e {
        Edit::Reverse => "reversed".into(),
        Edit::Pitch(p) => format!("pitched {p:+.0}"),
        Edit::Strike {
            n, ratio: Some(_), ..
        } => format!("drilled x{n}"),
        Edit::Strike { n, .. } => format!("struck x{n}"),
        Edit::Brake(_) => "tape stop".into(),
        Edit::Gate { .. } => "gated".into(),
        Edit::Rest => "silence".into(),
        Edit::Smear => "smeared".into(),
        Edit::Velocity(_) => return None,
    })
}

/// A move of the lane in words, with how long it lasts.
pub fn move_said(c: &Cue) -> String {
    let what = match c.what {
        Gesture::Stutter { strokes } => format!("stutter x{strokes}"),
        Gesture::Roll { strokes } => format!("roll x{strokes}"),
        Gesture::Reverse => "reverse".to_owned(),
        Gesture::Stop => "tape stop".to_owned(),
        Gesture::Gate { .. } => "gate".to_owned(),
        Gesture::Cut => "cut".to_owned(),
        Gesture::Threes => "threes".to_owned(),
        Gesture::Loop => "loop".to_owned(),
        Gesture::Staircase => "staircase".to_owned(),
        Gesture::Repitch { by } => format!("repitch {by:+.0}"),
        Gesture::Smear => "smear".to_owned(),
        Gesture::Crush => "crush".to_owned(),
        Gesture::Swap => "swap".to_owned(),
        Gesture::Barrage => "kick barrage".to_owned(),
    };
    let sixteenths = c.span.len().map_or(0.0, |l| l.to_f64() * 16.0);
    let long = match sixteenths {
        x if (x - 16.0).abs() < 1e-6 => "a bar".to_owned(),
        x if (x - 8.0).abs() < 1e-6 => "half a bar".to_owned(),
        x if (x - 4.0).abs() < 1e-6 => "a beat".to_owned(),
        x if x.fract().abs() < 1e-6 => format!("{x:.0}/16"),
        x => format!("{x:.1}/16"),
    };
    format!("{what} ({long})")
}

/// The bar's name in a four-bar chop sentence.
const SENTENCE: [&str; 4] = ["call", "answer", "third", "ending"];

/// What happens bar by bar, in words: a section as it begins, the sentence's
/// bars in a drop, the set-up before a drop (named by what its tape does),
/// what is done to the tape's plays.
/// Which parts enter, leave, and sound in a bar compared with the bar before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BarChanges {
    pub entered: Vec<&'static str>,
    pub left: Vec<&'static str>,
    pub active: Vec<&'static str>,
}

fn bar_changes_of(parts: &[PartView], bar: u32) -> BarChanges {
    let (from, to) = (f64::from(bar), f64::from(bar) + 1.0);
    let mut out = BarChanges::default();
    for p in parts {
        let now = p.sounds(from, to);
        let prev = bar > 0 && p.sounds(from - 1.0, from);
        if now {
            out.active.push(p.name);
        }
        if now && !prev {
            out.entered.push(p.name);
        } else if !now && prev {
            out.left.push(p.name);
        }
    }
    out
}

/// Whether a pitched part is polyphonic (sustaining overlapping distinct
/// pitches, such as pads or chorded guitars) rather than a monophonic bass or
/// lead line.
fn is_polyphonic(part: &PartView) -> bool {
    if part.kind != PartKind::Pitched {
        return false;
    }
    let mut active: Vec<(f64, i32)> = Vec::new();
    for (at, len, tone) in &part.cells {
        let Tone::Pitch(midi) = *tone else { continue };
        active.retain(|(end, _)| *end > at + 1e-6);
        if active.iter().any(|(_, p)| *p != midi) {
            return true;
        }
        active.push((at + len, midi));
    }
    false
}

/// Per-bar chords derived from sustaining polyphonic harmony parts where the
/// score carries no explicit harmony. Weights each pitch class by its sounding
/// duration within the bar and picks the best-matching known chord shape
/// (preferring the lowest sounding pitch class as root); falls back to the
/// bass root or empty string — never a list of note names and never `?`.
pub(crate) fn derived_chords(parts: &[PartView], bars: f64, key: i32) -> Vec<String> {
    let total = bars.ceil().max(0.0) as usize;
    let harmony: Vec<&PartView> = parts.iter().filter(|p| is_polyphonic(p)).collect();
    if harmony.is_empty() {
        return vec![String::new(); total];
    }
    let key_pc = key.rem_euclid(12);
    let mut out = Vec::with_capacity(total);
    for b in 0..total {
        let (from, to) = (b as f64, (b + 1) as f64);
        let mut weights = [0.0f64; 12];
        let mut lowest: Option<i32> = None;
        for p in &harmony {
            let a = p.cells.partition_point(|n| n.0 < from - 1e-9);
            let end = p.cells.partition_point(|n| n.0 < to - 1e-9);
            let pre = a.saturating_sub(16);
            for (at, len, tone) in p.cells.get(pre..end).unwrap_or(&[]) {
                let Tone::Pitch(midi) = *tone else { continue };
                let overlap = (at + len).min(to) - at.max(from);
                if overlap > 1e-9 {
                    let pc = midi.rem_euclid(12) as usize;
                    if let Some(w) = weights.get_mut(pc) {
                        *w += overlap;
                    }
                    lowest = Some(lowest.map_or(midi, |lo| lo.min(midi)));
                }
            }
        }
        let total_w: f64 = weights.iter().sum();
        if total_w <= 1e-9 {
            out.push(String::new());
            continue;
        }
        let max_w = weights.iter().copied().fold(0.0f64, f64::max);
        let low_pc = lowest.map(|m| m.rem_euclid(12));
        let mut best: Option<(f64, i32, &'static str)> = None;
        for root in 0..12i32 {
            for (shape, word) in CHORD_SHAPES {
                let all_present = shape.iter().all(|iv| {
                    let pc = (root + iv).rem_euclid(12) as usize;
                    weights.get(pc).copied().unwrap_or(0.0) >= max_w * 0.15
                });
                if !all_present {
                    continue;
                }
                let in_w: f64 = shape
                    .iter()
                    .map(|iv| {
                        let pc = (root + iv).rem_euclid(12) as usize;
                        weights.get(pc).copied().unwrap_or(0.0)
                    })
                    .sum();
                let purity = in_w / total_w;
                if purity < 0.72 {
                    continue;
                }
                let score = purity
                    + 0.06 * shape.len() as f64
                    + if low_pc == Some(root) { 0.08 } else { 0.0 }
                    + if root == key_pc { 0.02 } else { 0.0 };
                if best.is_none_or(|(s, _, _)| score > s) {
                    best = Some((score, root, word));
                }
            }
        }
        match best {
            Some((_, root, word)) => out.push(format!("{}{word}", pc_name(root))),
            None => match low_pc {
                Some(pc) => out.push(pc_name(pc).to_owned()),
                None => out.push(String::new()),
            },
        }
    }
    out
}

fn script(
    sections: &[SectionView],
    parts: &[PartView],
    tapes: &[TapeView],
    moves: &[Cue],
    handovers: &[(f64, &'static str)],
    chords: &[String],
    bars: f64,
) -> Vec<(f64, String)> {
    let mut lines = Vec::new();
    let total = bars.ceil().max(0.0) as u32;
    let tape = !tapes.is_empty();
    for b in 0..total {
        let bar = f64::from(b);
        let Some(sec) = sections.iter().find(|s| (s.from..s.to).contains(&bar)) else {
            continue;
        };
        let mut words: Vec<String> = Vec::new();
        if (bar - sec.from).abs() < 1e-9 {
            words.push(sec.name.to_owned());
            if !sec.treated.is_empty() {
                words.push(treated_said(&sec.treated));
            }
        }
        let edits: Vec<&Edit> = (tapes.iter().flat_map(|t| &t.steps))
            .filter(|s| (bar..bar + 1.0).contains(&s.at))
            .flat_map(|s| &s.edits)
            .collect();
        let last = sec.to - bar <= 1.0 + 1e-9;
        let next = sections.iter().find(|n| (n.from - sec.to).abs() < 1e-9);
        let arrives = next.is_some_and(|n| n.role == Role::Hard);
        // (A handover the writer named on this bar: said as it is, with the
        // moves it makes.)
        let handover = handovers
            .iter()
            .find(|(at, _)| (bar..bar + 1.0).contains(at));
        if let Some((_, h)) = handover {
            words.push((*h).to_owned());
        }
        if handover.is_none()
            && handovers.is_empty()
            && tape
            && last
            && arrives
            && sec.role != Role::Hard
        {
            let up = if edits.iter().any(|e| matches!(e, Edit::Brake(_))) {
                "tape stop"
            } else if edits.iter().any(|e| matches!(e, Edit::Rest)) {
                "half a bar of silence"
            } else if edits.iter().any(|e| matches!(e, Edit::Strike { .. })) {
                "snare rush"
            } else {
                "the drummer's fill"
            };
            words.push(format!("set-up: {up}"));
        } else if !tape && moves.is_empty() {
            let changes = bar_changes_of(parts, b);
            if b == 0 {
                if !changes.active.is_empty() {
                    words.push(format!("in: {}", changes.active.join(", ")));
                }
            } else {
                if !changes.entered.is_empty() {
                    words.push(format!("+{}", changes.entered.join(" +")));
                }
                if !changes.left.is_empty() {
                    words.push(format!("-{}", changes.left.join(" -")));
                }
                if changes.active.is_empty() && !changes.left.is_empty() {
                    words.push("silence".to_owned());
                }
            }
            if words.is_empty() {
                let cur = chords.get(b as usize).map_or("", String::as_str);
                let prev = b
                    .checked_sub(1)
                    .and_then(|k| chords.get(k as usize))
                    .map_or("", String::as_str);
                if !cur.is_empty() && cur != prev {
                    words.push(format!("chord {cur}"));
                }
            }
        } else {
            if tape && sec.role == Role::Hard {
                let k = ((bar - sec.from).floor() as i64).rem_euclid(4) as usize;
                words.push(SENTENCE.get(k).copied().unwrap_or("").to_owned());
            }
            // (The lane's moves where it has them; else what is done to the
            // tape's plays.)
            let mut said_here: Vec<String> = if moves.is_empty() {
                edits.iter().filter_map(|e| said(e)).collect()
            } else {
                (moves.iter())
                    .filter(|c| (bar..bar + 1.0).contains(&c.span.from().to_f64()))
                    .map(move_said)
                    .collect()
            };
            said_here.dedup();
            words.extend(said_here);
        }
        if !words.is_empty() {
            lines.push((bar, words.join(", ")));
        }
    }
    lines
}

#[derive(Clone, Debug)]
pub struct SectionView {
    pub name: &'static str,
    pub role: Role,
    pub from: f64,
    pub to: f64,
    /// How busy it is against the busiest section (0..1): its notes a bar.
    pub energy: f32,
    /// How it is treated where it comes back (crushed, doubled, turned
    /// round...), as the writer says.
    pub treated: Vec<&'static str>,
}

/// What a part is, for where the window puts it and how it draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    /// A tape on a deck.
    Tape,
    Kit,
    /// Pitched notes (guitars, a wobble, pads).
    Pitched,
    /// An instrument's own hits.
    Voiced,
}

/// What a note is, as a tracker names it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tone {
    Pitch(i32),
    Drum(Drum),
    Hit,
}

#[derive(Clone, Debug)]
pub struct PartView {
    pub name: &'static str,
    pub kind: PartKind,
    /// What plays it, in a word or two.
    pub patch: String,
    /// It is the band's (a pitched or played part), not the drums' or a
    /// tape's: what killing the band mutes.
    pub band: bool,
    /// Each note, in order of its start: where (bars), how long (bars), its
    /// height in the row (0 low .. 1 high), its loudness (0..1).
    pub notes: Vec<[f32; 4]>,
    /// Each note again as a tracker names it, in the same order: where
    /// (bars), how long, what it is.
    pub cells: Vec<(f64, f64, Tone)>,
}

impl PartView {
    /// The notes that begin in the bars `from..to`, and whether one begun
    /// before sounds on into them.
    pub fn begun(&self, from: f64, to: f64) -> (&[(f64, f64, Tone)], bool) {
        let a = self.cells.partition_point(|n| n.0 < from - 1e-9);
        let b = self.cells.partition_point(|n| n.0 < to - 1e-9);
        let before = self.cells.get(..a).unwrap_or(&[]).iter().rev().take(16);
        let held = before.into_iter().any(|n| n.0 + n.1 > from + 1e-9);
        (self.cells.get(a..b).unwrap_or(&[]), held)
    }

    /// Whether it plays in the bars `from..to`.
    pub fn sounds(&self, from: f64, to: f64) -> bool {
        let (notes, held) = self.begun(from, to);
        held || !notes.is_empty()
    }

    /// Tones sounding at bar `bar` (begun in its sixteenth, or sustained
    /// across it).
    pub fn sounding_at(&self, bar: f64) -> Vec<Tone> {
        let step = (bar * 16.0).floor() / 16.0;
        let (begun, _) = self.begun(step, step + 1.0 / 16.0);
        let mut out = Vec::new();
        for (_, _, tone) in begun {
            if !out.contains(tone) {
                out.push(*tone);
            }
        }
        if out.is_empty() && self.kind == PartKind::Pitched {
            let upto = self.cells.partition_point(|n| n.0 <= bar + 1e-9);
            for (at, len, tone) in self.cells.get(..upto).unwrap_or(&[]).iter().rev().take(16) {
                if at + len > bar + 1e-9 && !out.contains(tone) {
                    out.push(*tone);
                }
            }
        }
        out
    }
}

impl Sheet {
    fn of<G: Group>(genre: &'static str, seed: u64, score: &Score<G>, seen: &[Seen]) -> Sheet {
        let chart = &score.chart;
        let mut sections: Vec<SectionView> = chart
            .sections
            .iter()
            .map(|s| SectionView {
                name: s.name,
                role: s.role,
                from: s.span.from().to_f64(),
                to: s.span.to().to_f64(),
                energy: 0.0,
                treated: (score.treated().iter())
                    .filter(|(at, _)| *at == s.span.from())
                    .map(|(_, w)| *w)
                    .collect(),
            })
            .collect();
        let parts: Vec<PartView> = score
            .parts()
            .iter()
            .map(|(name, _, part)| {
                let mut cells = cells(part);
                cells.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut notes = notes(part);
                notes.sort_by(|a, b| a[0].total_cmp(&b[0]));
                let (kind, patch) = match part {
                    Part::Tape { tape, .. } => (
                        PartKind::Tape,
                        format!("tape at {} bpm", tape.take.bpm.get()),
                    ),
                    Part::Kit(_) => (PartKind::Kit, "kit".to_owned()),
                    Part::Guitars(g) => (PartKind::Pitched, format!("guitar x{}", g.takes)),
                    Part::Wobble(_) => (PartKind::Pitched, "wobble".to_owned()),
                    Part::Pads(_) => (PartKind::Pitched, "pads".to_owned()),
                    Part::Voiced { .. } => (PartKind::Voiced, "voice".to_owned()),
                };
                PartView {
                    name,
                    kind,
                    patch,
                    band: !matches!(part, Part::Tape { .. } | Part::Kit(_)),
                    notes,
                    cells,
                }
            })
            .collect();
        for sec in &mut sections {
            let notes = (parts.iter().flat_map(|p| &p.notes))
                .filter(|n| (sec.from..sec.to).contains(&f64::from(n[0])))
                .count();
            sec.energy = notes as f32 / (sec.to - sec.from).max(1e-9) as f32;
        }
        let most = sections.iter().map(|s| s.energy).fold(1e-9, f32::max);
        for sec in &mut sections {
            sec.energy /= most;
        }
        let bpm = chart.bpm.get();
        let tapes: Vec<TapeView> = (seen.iter())
            .filter_map(|s| match score.parts().get(s.part) {
                Some((_, _, Part::Tape { tape, .. })) => Some(TapeView::of(s, tape, bpm)),
                _ => None,
            })
            .collect();
        let bars = chart.end.to_f64();
        let chords = match score.harmony() {
            Some(h) => h
                .bars
                .iter()
                .map(|set| chord_name(*set, chart.key))
                .collect(),
            None => derived_chords(&parts, bars, chart.key),
        };
        let handovers: Vec<(f64, &'static str)> =
            score.said().iter().map(|(q, w)| (q.to_f64(), *w)).collect();
        let script = script(
            &sections,
            &parts,
            &tapes,
            score.moves(),
            &handovers,
            &chords,
            bars,
        );
        let mut moves: Vec<MoveView> = (score.moves().iter())
            .map(|c| {
                let (kind, code) = move_code(c.what);
                MoveView {
                    from: c.span.from().to_f64(),
                    to: c.span.to().to_f64(),
                    said: move_said(c),
                    code,
                    kind,
                }
            })
            .collect();
        moves.sort_by(|a, b| a.from.total_cmp(&b.from));
        Sheet {
            genre,
            seed,
            bpm,
            bars,
            key: chart.key,
            sections,
            parts,
            tapes,
            script,
            moves,
            drawn: score.drawn().to_vec(),
            chords,
        }
    }

    /// Frames a bar lasts at the engine's rate.
    pub fn frames_per_bar(&self) -> f64 {
        4.0 * 60.0 / self.bpm.max(1.0) * f64::from(RATE)
    }

    /// The section bar `bar` is in, and its place among them.
    pub fn section(&self, bar: f64) -> Option<(usize, &SectionView)> {
        (self.sections.iter().enumerate()).find(|(_, s)| (s.from..s.to).contains(&bar))
    }

    /// The moves that sound somewhere in the bars `from..to`.
    pub fn moves_in(&self, from: f64, to: f64) -> impl Iterator<Item = &MoveView> {
        let upto = self.moves.partition_point(|m| m.from < to - 1e-9);
        let all = self.moves.get(..upto).unwrap_or(&[]).iter();
        all.filter(move |m| m.to > from + 1e-9)
    }

    /// Its length in seconds.
    pub fn seconds(&self) -> f64 {
        self.bars * 240.0 / self.bpm.max(1.0)
    }

    /// Which parts enter, leave, and sound in bar `bar`.
    pub fn bar_changes(&self, bar: u32) -> BarChanges {
        bar_changes_of(&self.parts, bar)
    }
}

/// A part's notes as a tracker names them: where (bars), how long, what.
fn cells(part: &Part) -> Vec<(f64, f64, Tone)> {
    let at = |at: ::compose::pattern::time::Q, len: ::compose::pattern::time::Q| {
        (at.to_f64(), len.to_f64())
    };
    match part {
        Part::Guitars(g) => (g.notes.iter())
            .map(|n| {
                let (a, l) = at(n.at, n.len);
                (a, l, Tone::Pitch(n.v.pitch.get()))
            })
            .collect(),
        Part::Wobble(w) => (w.notes.iter())
            .map(|n| {
                let (a, l) = at(n.at, n.len);
                (a, l, Tone::Pitch(n.v.pitch.get()))
            })
            .collect(),
        Part::Pads(p) => (p.notes.iter())
            .map(|n| {
                let (a, l) = at(n.at, n.len);
                (a, l, Tone::Pitch(n.v.pitch.get()))
            })
            .collect(),
        Part::Kit(k) => (k.notes.iter())
            .map(|n| {
                let (a, l) = at(n.at, n.len);
                (a, l, Tone::Drum(n.v.drum))
            })
            .collect(),
        Part::Voiced { voice, .. } => (voice.placed().iter())
            .map(|(a, l, _)| (a.to_f64(), l.to_f64(), Tone::Hit))
            .collect(),
        // (A tape's steps are its own: `TapeView::steps`.)
        Part::Tape { .. } => Vec::new(),
    }
}

/// A part's notes as rows draw them: pitched parts by pitch across the
/// part's own range, a kit by drum.
fn notes(part: &Part) -> Vec<[f32; 4]> {
    let pitched = |all: &mut dyn Iterator<Item = (f64, f64, i32, f32)>| {
        let all: Vec<_> = all.collect();
        let lo = all.iter().map(|n| n.2).min().unwrap_or(0);
        let hi = all.iter().map(|n| n.2).max().unwrap_or(0);
        let span = (hi - lo).max(1) as f32;
        all.iter()
            .map(|(at, len, p, v)| [*at as f32, *len as f32, (p - lo) as f32 / span, *v])
            .collect()
    };
    match part {
        Part::Guitars(g) => pitched(&mut g.notes.iter().map(|n| {
            (
                n.at.to_f64(),
                n.len.to_f64(),
                n.v.pitch.get(),
                n.v.vel.get(),
            )
        })),
        Part::Wobble(w) => pitched(&mut w.notes.iter().map(|n| {
            (
                n.at.to_f64(),
                n.len.to_f64(),
                n.v.pitch.get(),
                n.v.vel.get(),
            )
        })),
        Part::Pads(p) => pitched(&mut p.notes.iter().map(|n| {
            (
                n.at.to_f64(),
                n.len.to_f64(),
                n.v.pitch.get(),
                n.v.vel.get(),
            )
        })),
        // (An instrument's notes are its own hits: drawn by when and how
        // hard, at one height.)
        Part::Voiced { voice, .. } => (voice.placed().iter())
            .map(|(at, len, v)| [at.to_f64() as f32, len.to_f64() as f32, 0.5, *v])
            .collect(),
        // A tape's cuts: each step where it plays, its height the slice of
        // the take it plays.
        Part::Tape { tape, .. } => {
            let most = tape
                .phrases
                .iter()
                .flat_map(|c| c.ground.iter())
                .max()
                .copied()
                .unwrap_or(0)
                .max(1) as f32;
            tape.phrases
                .iter()
                .flat_map(|c| {
                    let (at, step) = (c.at.to_f64(), c.step.to_f64());
                    c.ground.iter().enumerate().map(move |(k, slice)| {
                        [
                            (at + k as f64 * step) as f32,
                            step as f32,
                            *slice as f32 / most,
                            0.8,
                        ]
                    })
                })
                .collect()
        }
        Part::Kit(k) => {
            let used: Vec<Drum> = Drum::ALL
                .iter()
                .copied()
                .filter(|d| k.notes.iter().any(|n| n.v.drum == *d))
                .collect();
            let span = used.len().saturating_sub(1);
            k.notes
                .iter()
                .map(|n| {
                    let height = if span == 0 {
                        0.5
                    } else {
                        let row = used.iter().position(|d| *d == n.v.drum).unwrap_or(0);
                        row as f32 / span as f32
                    };
                    [
                        n.at.to_f64() as f32,
                        n.len.to_f64() as f32,
                        height,
                        n.v.vel.get(),
                    ]
                })
                .collect()
        }
    }
}
