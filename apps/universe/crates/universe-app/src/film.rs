//! Movie-first playback contract for Atlas Universe.
//!
//! Stage 0 frozen interface shared across `main.rs`, `cinema.rs`, `picker.rs`, and walkthroughs:
//! - Immutable `Reel` programmes (`GrandTour`, `Full`, `Solid3D`) over `&[&'static Lens]`
//! - Shelf-sticky topological ordering preserving `built_from`
//! - Renderer-decoupled `Beat` sequence computed from `universe::algebra::board::plan`
//! - Idempotent `Cue` seating, debounced seeking, and modal `Picker` state.

use gpu::Rect;
use std::ops::Range;
use universe::Lens;

/// Seconds of each beat at 1x speed.
pub const RUNNING: f32 = 5.5;
pub const LINKED_BONUS: f32 = 1.0;
pub const FORMULA: f32 = 1.8;
pub const AWAY: f32 = 4.5;
pub const BACK: f32 = 3.0;

/// Seconds of pointer/key idle before cinema chrome auto-hides while playing.
pub const CHROME_HIDE: f32 = 2.5;

/// Seconds of quiet input before a debounced arrow/scrub seek commits a new `World`.
pub const SEEK_DEBOUNCE: f32 = 0.14;

/// Seconds into a shot past which `←` restarts the current shot before stepping back.
pub const RESTART_THRESHOLD: f32 = 1.5;

/// Maximum bounded warm-up steps when cold-seeking directly to an `Away` beat.
pub const COLD_AWAY_MAX_STEPS: usize = 90;
/// Maximum simulated seconds for a cold-seek `Away` warm-up.
pub const COLD_AWAY_MAX_SECS: f32 = 1.5;

/// Supported playback speed multipliers (affect beat durations, not physics stability).
pub const SPEEDS: [f32; 4] = [0.5, 1.0, 1.5, 2.0];

/// Curated MAP-Elites Grand Tour across all 6 Acts, covering 2D sims, algebra boards,
/// 3D raymarched scenes, clear law-break switches, and cross-level lineage bridges.
pub const GRAND_TOUR_KEYS: &[&str] = &[
    // Act I — Mathematics
    "counting",
    "addition",
    "coin",
    "binomial",
    "fourier",
    // Act II — Physics
    "collisions",
    "gas-speeds",
    "orbit",
    "resonance",
    "thin-film",
    "magnetic-circle",
    "rutherford",
    "photoelectric",
    // Act III — Chemistry
    "arrhenius",
    "electron-geometry",
    "nernst",
    "copying",
    // Act IV — Biology
    "enzyme",
    "membrane-potential",
    "action-potential",
    "selection",
    // Act V — Psychology
    "signal-detection",
    "colour",
    "stress-axis",
    // Act VI — Sociology
    "epidemic",
    "herd-immunity",
    "sorting",
];

/// Top-level application mode: watching the movie or using the full interactive workbench.
#[derive(Clone, Debug)]
pub enum Mode {
    Movie(Box<Movie>),
    Explore,
}

/// Selectable film programmes over the lens registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReelKind {
    GrandTour,
    Full,
    Solid3D,
}

impl ReelKind {
    pub const ALL: [Self; 3] = [Self::GrandTour, Self::Full, Self::Solid3D];

    pub fn slug(self) -> &'static str {
        match self {
            Self::GrandTour => "tour",
            Self::Full => "full",
            Self::Solid3D => "3d",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::GrandTour => "Grand Tour",
            Self::Full => "Full Universe",
            Self::Solid3D => "3D Showcase",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "tour" | "grand-tour" | "grand_tour" => Some(Self::GrandTour),
            "full" | "all" | "universe" => Some(Self::Full),
            "3d" | "solid" | "solid3d" | "showcase" => Some(Self::Solid3D),
            _ => None,
        }
    }
}

/// One lens in a reel, with its chapter, section, linkage, and 3D capability metadata.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    /// Index into `App::lenses`.
    pub lens: usize,
    /// True when this shot is directly built from the immediately preceding shot.
    pub linked: bool,
    /// Index into `Reel::sections`.
    pub section: usize,
    /// Index into `Level::ALL` (0..6).
    pub chapter: usize,
    /// Static zero-cost 3D availability (`universe::has_solid`).
    pub has_solid: bool,
}

/// A contiguous run of shots belonging to one shelf (`universe::shelves()`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// Index into `Level::ALL` (0..6).
    pub chapter: usize,
    /// Index into `universe::shelves()`.
    pub shelf: usize,
    /// Shot range inside `Reel::shots`.
    pub shots: Range<usize>,
    /// True when this shelf appeared earlier in the reel and resumes here (`(continued)`).
    pub continued: bool,
}

/// A chapter corresponding to a science level (`Level::ALL`) present in the reel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chapter {
    /// Index into `Level::ALL` (0..6).
    pub level: usize,
    /// Shot range inside `Reel::shots`.
    pub shots: Range<usize>,
}

/// Immutable programme of shots, sections, and chapters.
#[derive(Clone, Debug)]
pub struct Reel {
    pub kind: ReelKind,
    pub shots: Vec<Shot>,
    pub sections: Vec<Section>,
    pub chapters: Vec<Chapter>,
}

impl Reel {
    pub fn build(kind: ReelKind, lenses: &[&'static Lens]) -> Self {
        let order = match kind {
            ReelKind::Full => full_order(lenses),
            ReelKind::Solid3D => full_order(lenses)
                .into_iter()
                .filter(|&i| lenses.get(i).is_some_and(|l| universe::has_solid(l.key)))
                .collect(),
            ReelKind::GrandTour => GRAND_TOUR_KEYS
                .iter()
                .filter_map(|k| lenses.iter().position(|l| l.key == *k))
                .collect(),
        };
        Self::from_order(kind, lenses, &order)
    }

    /// The reel of the lenses `order` (indices into `lenses`), in that order: each shot linked
    /// when built from the shot before it, the shelves' contiguous runs its sections, the
    /// levels' its chapters.
    fn from_order(kind: ReelKind, lenses: &[&'static Lens], order: &[usize]) -> Self {
        let mut shots: Vec<Shot> = Vec::with_capacity(order.len());
        let mut sections: Vec<Section> = Vec::new();
        let mut chapters: Vec<Chapter> = Vec::new();
        let mut prev: Option<&'static Lens> = None;
        for (at, &i) in order.iter().enumerate() {
            let Some(l) = lenses.get(i).copied() else {
                continue;
            };
            let chapter = level_index(l);
            let shelf = universe::shelf(l);
            let same_section = sections
                .last()
                .is_some_and(|s| s.shelf == shelf && s.chapter == chapter && s.shots.end == at);
            if same_section {
                if let Some(s) = sections.last_mut() {
                    s.shots.end = at + 1;
                }
            } else {
                let continued = sections.iter().any(|s| s.shelf == shelf);
                sections.push(Section {
                    chapter,
                    shelf,
                    shots: at..at + 1,
                    continued,
                });
            }
            match chapters.last_mut() {
                Some(c) if c.level == chapter && c.shots.end == at => c.shots.end = at + 1,
                _ => chapters.push(Chapter {
                    level: chapter,
                    shots: at..at + 1,
                }),
            }
            shots.push(Shot {
                lens: i,
                linked: prev.is_some_and(|p| l.built_from.contains(&p.key)),
                section: sections.len().saturating_sub(1),
                chapter,
                has_solid: universe::has_solid(l.key),
            });
            prev = Some(l);
        }
        Self {
            kind,
            shots,
            sections,
            chapters,
        }
    }

    /// The first section on the shelf named `slug` (its name, dashes for its spaces).
    pub fn section_by_slug(&self, slug: &str) -> Option<usize> {
        self.sections
            .iter()
            .position(|s| shelf_slug(s.shelf).eq_ignore_ascii_case(slug))
    }

    /// The first shot of the chapter of level `level_idx` (into `Level::ALL`).
    pub fn chapter_start(&self, level_idx: usize) -> Option<usize> {
        self.chapters
            .iter()
            .find(|c| c.level == level_idx)
            .map(|c| c.shots.start)
    }

    /// The first shot of section `section`.
    pub fn section_start(&self, section: usize) -> Option<usize> {
        self.sections.get(section).map(|s| s.shots.start)
    }

    pub fn len(&self) -> usize {
        self.shots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.shots.is_empty()
    }

    pub fn shot(&self, i: usize) -> Option<&Shot> {
        self.shots.get(i)
    }

    pub fn section_of(&self, shot: usize) -> Option<&Section> {
        let s = self.shots.get(shot)?.section;
        self.sections.get(s)
    }

    pub fn chapter_of(&self, shot: usize) -> Option<&Chapter> {
        let ch = self.shots.get(shot)?.chapter;
        self.chapters.iter().find(|c| c.level == ch)
    }

    pub fn index_of_lens(&self, lens: usize) -> Option<usize> {
        self.shots.iter().position(|s| s.lens == lens)
    }
}

/// A shelf as scripts and URLs name it: its name, dashes for its spaces.
pub fn shelf_slug(shelf: usize) -> String {
    universe::shelves()
        .get(shelf)
        .map_or(String::new(), |s| s.1.replace(' ', "-"))
}

/// A lens's level, by its place in `Level::ALL`.
fn level_index(l: &Lens) -> usize {
    universe::Level::ALL
        .iter()
        .position(|v| *v == l.level)
        .unwrap_or(0)
}

/// Every lens once, level by level, none before what it is built from: within a level the
/// film stays on the shelf it is on while one there is ready (a lens built from the one
/// just shown first), then moves to the first shelf not yet shown that has one ready, and
/// only then back to a shelf it left (a section `continued`).
fn full_order(lenses: &[&'static Lens]) -> Vec<usize> {
    let n = lenses.len();
    let index: std::collections::HashMap<&str, usize> =
        lenses.iter().enumerate().map(|(i, l)| (l.key, i)).collect();
    let shelf: Vec<usize> = lenses.iter().map(|l| universe::shelf(l)).collect();
    let mut seen = vec![false; n];
    let mut shelf_seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
    let mut out: Vec<usize> = Vec::with_capacity(n);
    let is_seen = |seen: &[bool], i: usize| seen.get(i).copied().unwrap_or(true);
    // Ready: everything it is built from that is a lens has been shown (a key that names no
    // lens holds nothing back).
    let ready = |seen: &[bool], l: &Lens| {
        l.built_from
            .iter()
            .all(|k| index.get(k).is_none_or(|&j| is_seen(seen, j)))
    };
    for level in universe::Level::ALL {
        let mut cur: Option<usize> = None;
        loop {
            let open: Vec<usize> = (0..n)
                .filter(|&i| {
                    !is_seen(&seen, i)
                        && lenses
                            .get(i)
                            .is_some_and(|l| l.level == level && ready(&seen, l))
                })
                .collect();
            let shelf_of = |i: usize| shelf.get(i).copied().unwrap_or(usize::MAX);
            let from_cur = |i: usize| {
                cur.and_then(|c| lenses.get(c))
                    .zip(lenses.get(i))
                    .is_some_and(|(c, l)| l.built_from.contains(&c.key))
            };
            let here = cur.map(shelf_of);
            let on_shelf = |i: &usize| Some(shelf_of(*i)) == here;
            let next = open
                .iter()
                .copied()
                .filter(on_shelf)
                .find(|&i| from_cur(i))
                .or_else(|| open.iter().copied().find(on_shelf))
                .or_else(|| {
                    open.iter()
                        .copied()
                        .filter(|&i| !shelf_seen.contains(&shelf_of(i)))
                        .min_by_key(|&i| (shelf_of(i), usize::from(!from_cur(i)), i))
                })
                .or_else(|| {
                    open.iter()
                        .copied()
                        .min_by_key(|&i| (usize::from(!from_cur(i)), shelf_of(i), i))
                })
                // Nothing ready yet some of the level left (what holds it back is never
                // shown): the first of them, so every lens is in the film.
                .or_else(|| {
                    (0..n).find(|&i| {
                        !is_seen(&seen, i) && lenses.get(i).is_some_and(|l| l.level == level)
                    })
                });
            let Some(next) = next else { break };
            if let Some(s) = seen.get_mut(next) {
                *s = true;
            }
            shelf_seen.insert(shelf_of(next));
            out.push(next);
            cur = Some(next);
        }
    }
    // A lens of no level in `Level::ALL` (none today) still plays, at the end.
    for i in 0..n {
        if !is_seen(&seen, i) {
            out.push(i);
        }
    }
    out
}

/// One beat within a shot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeatKind {
    Run,
    /// Formula card node index from `universe::algebra::board::plan(a).cards`.
    Formula(usize),
    /// Root switch index turned OFF (`set_switch(&[], idx, false)`).
    Away(usize),
    /// Root switch index turned back ON (`set_switch(&[], idx, true)`).
    Back(usize),
}

impl BeatKind {
    pub fn status_name(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Formula(_) => "formula",
            Self::Away(_) => "away",
            Self::Back(_) => "back",
        }
    }

    pub fn pill_label(self) -> &'static str {
        match self {
            Self::Run => "Run",
            Self::Formula(_) => "Formula",
            Self::Away(_) => "Without",
            Self::Back(_) => "Restored",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub kind: BeatKind,
    pub duration: f32,
}

/// Canonical timeline address inside a `Reel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub shot: usize,
    pub beat: usize,
}

/// Playback transport state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transport {
    Playing,
    Paused,
    Ended,
}

/// Debounced seek target waiting to commit a fresh `World`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PendingSeek {
    pub cue: Cue,
    pub remaining: f32,
}

/// Saved movie bookmark preserved across Explore mode and `last.txt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovieBookmark {
    pub reel: ReelKind,
    pub lens_key: &'static str,
    pub beat: usize,
}

/// Modal Section Picker overlay state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Picker {
    pub open: bool,
    pub was_playing: bool,
    pub query: String,
    pub all: bool,
    /// Selected chapter index into `Reel::chapters` (or `Level::ALL`).
    pub chapter: usize,
    /// Selected section index into `Reel::sections`.
    pub section: usize,
    /// Highlighted lens/result row index.
    pub sel: usize,
    /// Top visible row index for scrolling.
    pub scroll: usize,
    /// Whether search input is focused.
    pub focus_search: bool,
}

/// Mutable movie player state.
#[derive(Clone, Debug)]
pub struct Movie {
    pub reel: Reel,
    pub cue: Cue,
    pub beats: Vec<Beat>,
    pub beat_elapsed: f32,
    pub shot_elapsed: f32,
    /// Camera orbit clock that advances only while `Playing` (frozen on pause).
    pub cam_time: f32,
    pub transport: Transport,
    pub speed: f32,
    /// Hold/loop current lens indefinitely without auto-advancing.
    pub hold: bool,
    pub chrome_idle: f32,
    pub chrome_hover: bool,
    pub scrubbing: bool,
    /// Recorded by `cinema.rs` each frame when chrome is visible for drag-scrubbing.
    pub scrub_rect: Option<Rect>,
    /// Recorded by `picker.rs` when open for outside-click cancel and wheel routing.
    pub picker_rect: Option<Rect>,
    pub picker: Picker,
    pub pending: Option<PendingSeek>,
    pub help: bool,
    /// Transient opening/resume banner `(text, remaining_secs)`.
    pub banner: Option<(String, f32)>,
}

impl Movie {
    pub fn new(reel: Reel) -> Self {
        Self {
            reel,
            cue: Cue { shot: 0, beat: 0 },
            beats: vec![Beat {
                kind: BeatKind::Run,
                duration: RUNNING,
            }],
            beat_elapsed: 0.,
            shot_elapsed: 0.,
            cam_time: 0.,
            transport: Transport::Playing,
            speed: 1.0,
            hold: false,
            chrome_idle: 0.,
            chrome_hover: false,
            scrubbing: false,
            scrub_rect: None,
            picker_rect: None,
            picker: Picker::default(),
            pending: None,
            help: false,
            banner: None,
        }
    }

    pub fn displayed_cue(&self) -> Cue {
        self.pending.map_or(self.cue, |p| p.cue)
    }

    pub fn current_shot(&self) -> Option<&Shot> {
        self.reel.shot(self.displayed_cue().shot)
    }

    pub fn current_beat(&self) -> Option<&Beat> {
        self.beats.get(self.cue.beat)
    }

    pub fn is_playing(&self) -> bool {
        self.transport == Transport::Playing
    }

    pub fn is_paused(&self) -> bool {
        self.transport == Transport::Paused
    }

    pub fn is_ended(&self) -> bool {
        self.transport == Transport::Ended
    }

    pub fn chrome_visible(&self) -> bool {
        !self.is_playing()
            || self.chrome_idle < CHROME_HIDE
            || self.chrome_hover
            || self.scrubbing
            || self.picker.open
            || self.help
            || self.pending.is_some()
    }

    pub fn wake_chrome(&mut self) {
        self.chrome_idle = 0.;
    }

    pub fn next_speed(current: f32) -> f32 {
        SPEEDS
            .iter()
            .copied()
            .find(|&s| s > current + 0.01)
            .or_else(|| SPEEDS.first().copied())
            .unwrap_or(1.0)
    }

    pub fn prev_speed(current: f32) -> f32 {
        SPEEDS
            .iter()
            .rev()
            .copied()
            .find(|&s| s < current - 0.01)
            .or_else(|| SPEEDS.last().copied())
            .unwrap_or(1.0)
    }
}

/// Interactive movie & picker actions dispatched through `Action::Film(FilmAction)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilmAction {
    TogglePlay,
    PrevShot,
    NextShot,
    PrevBeat,
    NextBeat,
    PrevSection,
    NextSection,
    SeekShot(usize),
    SeekBeat(usize),
    SeekSection(usize),
    SeekChapter(usize),
    Scrub,
    SetReel(ReelKind),
    CycleSpeed,
    ToggleHold,
    ToggleMute,
    ToggleView3d,
    ToggleFullscreen,
    TogglePicker,
    ClosePicker,
    PickerChapter(usize),
    PickerSection(usize),
    PickerPlayLens(usize),
    PickerExploreLens(usize),
    PickerSearchFocus,
    Explore,
    ResumeFilm,
    WatchFromHere,
    Replay,
    ToggleHelp,
    StageClick,
}

impl FilmAction {
    pub fn name(self, lenses: &[&'static Lens]) -> String {
        let key = |i: usize| lenses.get(i).map_or("", |l| l.key);
        match self {
            Self::TogglePlay => "film:play".into(),
            Self::PrevShot => "film:prev-shot".into(),
            Self::NextShot => "film:next-shot".into(),
            Self::PrevBeat => "film:prev-beat".into(),
            Self::NextBeat => "film:next-beat".into(),
            Self::PrevSection => "film:prev-section".into(),
            Self::NextSection => "film:next-section".into(),
            Self::SeekShot(i) => format!("film:shot:{i}"),
            Self::SeekBeat(i) => format!("film:beat:{i}"),
            Self::SeekSection(i) => format!("film:section:{i}"),
            Self::SeekChapter(i) => format!("film:chapter:{i}"),
            Self::Scrub => "film:scrub".into(),
            Self::SetReel(r) => format!("film:reel:{}", r.slug()),
            Self::CycleSpeed => "film:speed".into(),
            Self::ToggleHold => "film:hold".into(),
            Self::ToggleMute => "film:mute".into(),
            Self::ToggleView3d => "film:view3d".into(),
            Self::ToggleFullscreen => "film:fullscreen".into(),
            Self::TogglePicker => "film:picker".into(),
            Self::ClosePicker => "film:picker-close".into(),
            Self::PickerChapter(i) => format!("film:pick-ch:{i}"),
            Self::PickerSection(i) => format!("film:pick-sec:{i}"),
            Self::PickerPlayLens(i) => format!("film:pick-play:{}", key(i)),
            Self::PickerExploreLens(i) => format!("film:pick-explore:{}", key(i)),
            Self::PickerSearchFocus => "film:pick-search".into(),
            Self::Explore => "film:explore".into(),
            Self::ResumeFilm => "film:resume".into(),
            Self::WatchFromHere => "film:watch-here".into(),
            Self::Replay => "film:replay".into(),
            Self::ToggleHelp => "film:help".into(),
            Self::StageClick => "film:stage".into(),
        }
    }
}

/// Build the beat sequence for a shot directly from the lens & model (decoupled from rendering).
pub fn build_beats(
    lens: &'static Lens,
    model: &dyn universe::Model,
    view3d: bool,
    linked: bool,
) -> Vec<Beat> {
    let mut beats = vec![Beat {
        kind: BeatKind::Run,
        duration: RUNNING + if linked { LINKED_BONUS } else { 0. },
    }];
    // A form shown flat: its formulas one by one (a scene in three dimensions has no cards).
    if let Some(a) = model.algebra()
        && !(view3d && model.solid().is_some())
    {
        beats.extend(
            universe::algebra::board::plan(a)
                .cards
                .into_iter()
                .map(|node| Beat {
                    kind: BeatKind::Formula(node),
                    duration: FORMULA,
                }),
        );
    }
    if !lens.switches.is_empty() {
        beats.push(Beat {
            kind: BeatKind::Away(0),
            duration: AWAY,
        });
        beats.push(Beat {
            kind: BeatKind::Back(0),
            duration: BACK,
        });
    }
    beats
}
