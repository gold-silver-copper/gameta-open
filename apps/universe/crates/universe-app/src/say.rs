//! The statements beside a running lens, each computed and each saying from what: how a row
//! changes when an input is multiplied (the law at both settings and two settled runs), what
//! an ingredient's removal breaks (the gate's own run), each row against its law, what the
//! lens is made of (proven foundations; helpers named as machinery) and what uses it; and
//! the chain from mathematics up. A statement that can be guessed stays hidden until the
//! student has guessed: the way a change goes and roughly how much, or whether a row stays
//! on its law.

use crate::text::Align;
use crate::view::{ACCENT, BAD, GOOD, HOVER, PANEL, RAISED, Ui, short_title};
use crate::{Action, App, World};
use gpu::Rect;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, channel};
use universe::relate::{Broken, Change, Foundations, LawRead};
use universe::{Lens, Level, ink, short, signed};

/// A computation running on its own thread, or its result.
pub enum Work<T> {
    Running(Receiver<T>),
    Done(T),
}

impl<T: Send + 'static> Work<T> {
    pub fn start(f: impl FnOnce() -> T + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let job = move || {
            let _ = tx.send(f());
        };
        // (A browser has no threads: worked out here, holding up this frame.)
        if cfg!(target_family = "wasm") {
            job();
        } else {
            std::thread::spawn(job);
        }
        Work::Running(rx)
    }
    /// Take the result if it has come; true when it just did.
    pub fn poll(&mut self) -> bool {
        if let Work::Running(rx) = self
            && let Ok(v) = rx.try_recv()
        {
            *self = Work::Done(v);
            return true;
        }
        false
    }
    pub fn done(&self) -> Option<&T> {
        match self {
            Work::Done(v) => Some(v),
            Work::Running(_) => None,
        }
    }
    /// Its result, waited for: a test's bound is the work, never a clock.
    #[cfg(test)]
    pub fn wait(&mut self) {
        if let Work::Running(rx) = self
            && let Ok(v) = rx.recv()
        {
            *self = Work::Done(v);
        }
    }
}

/// What a change is asked for: the lens, the input, the factor, the settings (their bits).
type ChangeKey = (&'static str, usize, u64, Vec<u64>);

/// What a guess answers: the lens, its kind (0 the way a change goes, 1 how much, 2 whether a
/// row leaves its law), the input or ingredient, and for a change its whole question: the
/// factor and every setting held (their bits).
pub type Question = (&'static str, u8, usize, Vec<u64>);

/// The guesses made, each by its question: the choice.
pub type Guesses = BTreeMap<Question, u8>;

/// The question a guess of `kind` about input or ingredient `index` answers on `world` as it
/// stands (the slider in focus picking the change asked about).
pub fn question(world: &World, kind: u8, index: usize, focus: usize) -> Question {
    let held = if kind == 2 {
        Vec::new()
    } else {
        let f = probe(world.lens, &world.values, focus)
            .filter(|(i, _)| *i == index)
            .map_or(0., |(_, f)| f);
        std::iter::once(f.to_bits())
            .chain(world.values.iter().map(|v| v.to_bits()))
            .collect()
    };
    (world.lens.key, kind, index, held)
}

/// A guess as a line kept between sessions.
pub fn guess_line((lens, kind, index, held): &Question, choice: u8) -> String {
    let bits: Vec<String> = held.iter().map(u64::to_string).collect();
    format!("guess {lens} {kind} {index} {choice} {}\n", bits.join(" "))
}

/// A guess read back from [`guess_line`]; none if its lens is not one of `lenses`.
pub fn read_guess(line: &str, lenses: &[&'static Lens]) -> Option<(Question, u8)> {
    let w: Vec<&str> = line.split_whitespace().collect();
    let ["guess", lens, kind, index, choice, held @ ..] = w.as_slice() else {
        return None;
    };
    let l = lenses.iter().find(|l| l.key == *lens)?;
    let held: Option<Vec<u64>> = held.iter().map(|b| b.parse().ok()).collect();
    let (kind, choice) = (kind.parse().ok()?, choice.parse().ok()?);
    offered(kind, choice).then_some(((l.key, kind, index.parse().ok()?, held?), choice))
}

/// Whether a guess is one the screen offers: a way or a size (of three), or what taking an
/// ingredient away does (of two).
fn offered(kind: u8, choice: u8) -> bool {
    match kind {
        0 | 1 => choice < 3,
        2 => choice < 2,
        _ => false,
    }
}

/// The statements' computations for the lens shown, kept while it is.
#[derive(Default)]
pub struct Said {
    change: Option<(ChangeKey, Work<Option<Change>>)>,
    /// Changes computed, kept for the session.
    changes: Vec<(ChangeKey, Option<Change>)>,
    /// The settings last seen and how long they have stood (a change is asked for once they
    /// have stood a moment).
    seen: Option<(ChangeKey, f32)>,
    broken: BTreeMap<(&'static str, usize), Work<Option<Broken>>>,
    founds: BTreeMap<&'static str, Work<Foundations>>,
    /// The rows with a law of the lens shown, as they were each frame of the last seconds:
    /// the run they are of, then each frame's time and rows.
    rows: Option<(RunKey, Frames)>,
}

/// What makes a run one: the run (a new one each lens opened and each poke), its settings'
/// bits, the ingredients there inside and out, the parts' own settings, the part shown.
type RunKey = (
    u64,
    Vec<u64>,
    crate::ByPath<bool>,
    crate::ByPath<u64>,
    Vec<usize>,
);

/// Each frame's time and its rows with a law: the row, its law.
type Frames = std::collections::VecDeque<(f32, Vec<(universe::Observable, f64)>)>;

fn run_key(world: &World) -> RunKey {
    let bits = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<Vec<u64>>();
    (
        world.run,
        bits(&world.values),
        world.inner.clone(),
        world
            .inner_values
            .iter()
            .map(|(p, v)| (p.clone(), bits(v)))
            .collect(),
        world.path.clone(),
    )
}

/// Seconds of the run a row's measured value is the mean of.
pub const MEAN: f32 = 2.;

/// Seconds the settings stand before a change is asked for.
const STAND: f32 = 0.4;

impl Said {
    /// Whether nothing was ever asked, started or kept (the movie works none of it out).
    #[cfg(test)]
    pub fn is_idle_empty(&self) -> bool {
        self.change.is_none()
            && self.changes.is_empty()
            && self.seen.is_none()
            && self.broken.is_empty()
            && self.founds.is_empty()
            && self.rows.is_none()
    }
    /// Poll what runs, start what is wanted for `world` (its change once its settings have
    /// stood a moment); true while something runs.
    pub fn run(&mut self, world: &World, focus: usize, dt: f32) -> bool {
        let mut busy = false;
        if let Some((key, w)) = &mut self.change {
            if w.poll()
                && let Work::Done(c) = w
            {
                self.changes.push((key.clone(), c.clone()));
            }
            busy |= matches!(w, Work::Running(_));
        }
        if let Some(key) = probe_key(world, focus) {
            let stood = match &mut self.seen {
                Some((k, t)) if *k == key => {
                    *t += dt;
                    *t
                }
                _ => {
                    self.seen = Some((key.clone(), 0.));
                    0.
                }
            };
            let have = self.changes.iter().any(|(k, _)| *k == key);
            let running = matches!(&self.change, Some((_, Work::Running(_))));
            let asked = self.change.as_ref().is_some_and(|(k, _)| *k == key);
            if !have && !asked {
                busy = true;
                if stood >= STAND && !running {
                    let (lens, values) = (world.lens, world.values.clone());
                    let (i, f) = (key.1, f64::from_bits(key.2));
                    let work =
                        Work::start(move || universe::relate::changes_when(lens, &values, i, f));
                    self.change = Some((key, work));
                }
            }
        }
        for w in self.broken.values_mut() {
            w.poll();
            busy |= matches!(w, Work::Running(_));
        }
        for w in self.founds.values_mut() {
            w.poll();
            busy |= matches!(w, Work::Running(_));
        }
        let lens = world.lens;
        self.founds
            .entry(lens.key)
            .or_insert_with(|| Work::start(move || universe::relate::foundations(lens)));
        busy
    }
    /// Keep the rows with a law of `world` as they are at `t` (the run's own clock; one frame a
    /// time, the last read at it); anything that makes it another run (a lens opened, a poke, a
    /// setting, an ingredient) starts the rows kept again.
    pub fn sample(&mut self, world: &World, t: f32) {
        // A frame at a time that is not finite is no frame of the last seconds: it lets none
        // of them go, whatever run it is of.
        if !t.is_finite() {
            return;
        }
        let key = run_key(world);
        let fresh = !matches!(&self.rows, Some((k, _)) if *k == key);
        if fresh || !world.path.is_empty() {
            self.rows = Some((key, Default::default()));
        }
        if let Some((_, q)) = &mut self.rows {
            // Only readings are kept (a row waiting, a bound or none found reads nothing).
            let now: Vec<(universe::Observable, f64)> =
                universe::relate::read_against(world.model.as_ref())
                    .iter()
                    .map(|m| (m.row, m.law))
                    .collect();
            // A frame at the time of the last kept is that frame again, in its place; one before
            // it (the clock gone back) starts the samples again.
            match q.back() {
                Some((s, _)) if *s == t => _ = q.pop_back(),
                Some((s, _)) if *s > t => q.clear(),
                _ => {}
            }
            q.push_back((t, now));
            while q.front().is_some_and(|(s, _)| t - s > MEAN) {
                q.pop_front();
            }
        }
    }
    /// The row `row` of `world` (by what it is: its name and what it checks): its mean and its
    /// law's mean over the seconds kept that measured it, and those seconds; none unless the samples kept are of this run (a run
    /// paused and changed, or another lens's, has none yet).
    pub fn mean(&self, world: &World, row: &universe::Observable) -> Option<(f64, f64, f32)> {
        let (key, q) = self.rows.as_ref()?;
        if *key != run_key(world) {
            return None;
        }
        let xs: Vec<(f32, f64, f64)> = q
            .iter()
            .filter_map(|(t, v)| {
                v.iter()
                    .find(|(r, _)| r.same_row(row))
                    .map(|(r, law)| (*t, r.value(), *law))
            })
            .collect();
        let span = xs.last()?.0 - xs.first()?.0;
        let n = xs.len() as f64;
        let sum = xs.iter().fold((0., 0.), |a, x| (a.0 + x.1, a.1 + x.2));
        (xs.len() >= 2).then_some((sum.0 / n, sum.1 / n, span))
    }
    /// The change for `world` as it stands, if computed.
    pub fn change(&self, world: &World, focus: usize) -> Option<&Change> {
        let key = probe_key(world, focus)?;
        self.changes
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, c)| c.as_ref())
    }
    /// Whether the change for `world` is still being worked out.
    pub fn working(&self, world: &World, focus: usize) -> bool {
        probe_key(world, focus).is_some_and(|key| !self.changes.iter().any(|(k, _)| *k == key))
    }
    /// The ingredient `index` of `lens` taken away, as the gate runs it: asked for once.
    pub fn broken(&mut self, lens: &'static Lens, index: usize) -> Option<&Broken> {
        let w = self
            .broken
            .entry((lens.key, index))
            .or_insert_with(|| Work::start(move || universe::relate::breaks_without(lens, index)));
        w.done().and_then(Option::as_ref)
    }
    pub fn foundations(&self, lens: &Lens) -> Option<&Foundations> {
        self.founds.get(lens.key).and_then(Work::done)
    }
    /// Every computation started, waited for to its end (a test's way to let them finish).
    #[cfg(test)]
    pub fn settle(&mut self) {
        if let Some((key, w)) = &mut self.change
            && matches!(w, Work::Running(_))
        {
            w.wait();
            if let Work::Done(c) = w {
                self.changes.push((key.clone(), c.clone()));
            }
        }
        self.broken.values_mut().for_each(Work::wait);
        self.founds.values_mut().for_each(Work::wait);
    }
}

/// The input a change multiplies and by how much, always from where its slider stands: the
/// slider in focus by ten, a tenth, two or a half (the first its range holds); else the first
/// slider ten fits.
pub fn probe(lens: &Lens, values: &[f64], focus: usize) -> Option<(usize, f64)> {
    let here = |i: usize, f: f64| {
        let now = values
            .get(i)
            .copied()
            .or(lens.params.get(i).map(|p| p.start()));
        universe::relate::settings(lens, values, i, f)
            .filter(|s| Some(s.0) == now)
            .map(|_| (i, f))
    };
    [10., 0.1, 2., 0.5]
        .into_iter()
        .find_map(|f| here(focus, f))
        .or_else(|| (0..lens.params.len()).find_map(|i| here(i, 10.)))
}

fn probe_key(world: &World, focus: usize) -> Option<ChangeKey> {
    if world.build.is_some() {
        return None;
    }
    let (i, f) = probe(world.lens, &world.values, focus)?;
    Some((
        world.lens.key,
        i,
        f.to_bits(),
        world.values.iter().map(|v| v.to_bits()).collect(),
    ))
}

/// A row's value `v` (its own, or its run's mean) as written by `write`, said as what it is: a
/// reading, a bound below one ("> 4.2": its event not come by then), or none found.
pub fn seen_as(row: &universe::Observable, v: f64, write: fn(f64) -> String) -> String {
    match row.seen() {
        universe::Seen::Read => write(v),
        universe::Seen::NotBy => format!("> {}", write(v)),
        universe::Seen::None => "none found".to_owned(),
    }
}

pub(crate) fn with_unit(v: String, unit: &universe::units::Measure) -> String {
    if unit.symbol.is_empty() {
        v
    } else {
        format!("{v} {unit}")
    }
}

/// A name with its unit in brackets after it (the name alone for a pure number).
pub(crate) fn named(name: &str, unit: &str) -> String {
    if unit.is_empty() {
        name.to_owned()
    } else {
        format!("{name} ({unit})")
    }
}

/// The way a change goes: 0 rises, 1 falls, 2 stays (within a hundredth of its size).
pub fn way(a: f64, b: f64) -> u8 {
    if (b - a).abs() <= 0.01 * a.abs().max(b.abs()) {
        2
    } else if b > a {
        0
    } else {
        1
    }
}

const WAYS: [&str; 3] = ["rises", "falls", "stays"];
const BREAKS: [&str; 2] = ["stays on its law", "leaves its law"];
/// The keys of the guesses, in the order of their choices.
const WAY_KEYS: [&str; 3] = ["U", "D", "S"];
const SIZE_KEYS: [&str; 3] = ["J", "K", "L"];
const BREAK_KEYS: [&str; 2] = ["N", "Y"];

/// The guess a key makes: its kind and choice.
pub fn guess_key(k: &str) -> Option<(u8, u8)> {
    let up = k.to_ascii_uppercase();
    let at = |keys: &[&str]| keys.iter().position(|x| *x == up).map(|p| p as u8);
    at(&WAY_KEYS)
        .map(|c| (0, c))
        .or_else(|| at(&SIZE_KEYS).map(|c| (1, c)))
        .or_else(|| at(&BREAK_KEYS).map(|c| (2, c)))
}

/// The three sizes offered for a change of `d`: decades of the row's unit, the answer's one
/// among them at a place that depends on the lens and the input (so it is not always the
/// middle); and which is right.
pub fn sizes(d: f64, lens: &str, input: usize) -> ([f64; 4], u8) {
    let e = d.abs().max(1e-300).log10().floor() as i32;
    let k = (lens.bytes().map(u32::from).sum::<u32>() as usize + input) % 3;
    let lo = e - k as i32;
    let edge = |j: i32| 10f64.powi(lo + j);
    ([edge(0), edge(1), edge(2), edge(3)], k as u8)
}

/// The size `k` of the three offered, between its two edges.
fn size_label(edges: &[f64; 4], k: usize, unit: &universe::units::Measure) -> String {
    let e = |j: usize| edges.get(j).copied().unwrap_or(f64::NAN);
    with_unit(format!("{} to {}", short(e(k)), short(e(k + 1))), unit)
}

/// The key of choice `k` among `keys`.
fn key_of(keys: &[&'static str], k: usize) -> &'static str {
    keys.get(k).copied().unwrap_or("")
}

/// A guess beside the answer: "rises ✓", or "falls, it rises".
fn judged(said: &str, right: &str) -> String {
    if said == right {
        format!("{said} ✓")
    } else {
        let is = if right.starts_with(|c: char| c.is_ascii_digit()) {
            "is "
        } else {
            ""
        };
        format!("{said}; it {is}{right}")
    }
}

/// Statement text at `x`, `y`, wrapped to `w`, whole: its height.
fn line(ui: &mut Ui, t: &str, x: f32, y: f32, w: f32, size: f32, c: universe::Rgb) -> f32 {
    let lines = crate::view::wrap(ui, t, size, w, 8);
    for (k, l) in lines.iter().enumerate() {
        ui.text(l, x, y + k as f32 * (size + 5.), size, c, Align::Left);
    }
    lines.len() as f32 * (size + 5.)
}

/// A small button for a guess or a step: its width.
fn chip(ui: &mut Ui, t: &str, x: f32, y: f32, a: Action, lit: bool) -> f32 {
    let k = ui.big;
    let w = ui.width(t, 13. * k) + 22. * k;
    ui.button_sized(Rect::new(x, y, w, 26. * k), t, a, lit, 13. * k);
    w
}

/// Where a chip of `t` goes: at `cx` on this line, or at the start of the next where it would
/// pass `right`.
fn flow(ui: &mut Ui, t: &str, cx: f32, y: f32, left: f32, right: f32) -> (f32, f32) {
    let k = ui.big;
    let w = ui.width(t, 13. * k) + 22. * k;
    if cx + w > right && cx > left {
        (left, y + 30. * k)
    } else {
        (cx, y)
    }
}

/// A chip's width and height for its title and note in at most `most` across, and whether
/// the note fits beside the title (else under it, the chip two lines tall).
fn chip_size(ui: &mut Ui, l: &Lens, most: f32, note: &str) -> (f32, f32, bool) {
    let tw = ui.width(short_title(l.title), 13.);
    let nw = if note.is_empty() {
        0.
    } else {
        ui.width(note, 11.) + 8.
    };
    let beside = tw + nw + 30. <= most;
    let w = if beside {
        tw + nw + 30.
    } else {
        (tw.max(nw) + 30.).min(most)
    };
    (w, if beside || note.is_empty() { 24. } else { 40. }, beside)
}

/// A lens as a pressable chip: its level's dot and its short title.
fn lens_chip(ui: &mut Ui, l: &Lens, x: f32, y: f32, most: f32, note: &str) -> (f32, f32) {
    let t = short_title(l.title).to_owned();
    let Some(i) = ui.app.index_of(l.key) else {
        return (0., 0.);
    };
    let a = Action::Open(i);
    let tw = ui.width(&t, 13.);
    let nw = if note.is_empty() {
        0.
    } else {
        ui.width(note, 11.) + 8.
    };
    let (w, h, beside) = chip_size(ui, l, most, note);
    let r = Rect::new(x, y, w, h);
    let hot = ui.hovered(a);
    ui.panel(r, if hot { HOVER } else { RAISED }, 0.9);
    ui.under
        .disc([r.x + 11., r.y + 12.], 3.5, l.level.color(), 1., 0.6);
    let room = if beside { w - 28. - nw } else { w - 28. };
    let size = (13. * 0.98 * room / tw.max(1.)).clamp(13. * 0.6, 13.);
    let t = ui.fit(&t, size, room);
    let used = ui.text(
        &t,
        r.x + 20.,
        r.y + 3. + (13. - size) * 0.5,
        size,
        if hot { ink::INK } else { ink::MUTED },
        Align::Left,
    );
    if beside && !note.is_empty() {
        ui.text(note, r.x + 28. + used, r.y + 5., 11., ink::DIM, Align::Left);
    } else if !note.is_empty() {
        ui.text_in(
            note,
            [r.x + 20., r.y + 21.],
            11.,
            w - 28.,
            ink::DIM,
            Align::Left,
        );
    }
    ui.hit(r, a);
    (w, h)
}

/// The statement panel in `r`.
pub fn panel(ui: &mut Ui, world: &World, r: Rect) {
    let k = ui.big;
    ui.panel(r, PANEL, 0.9);
    let (x0, lw) = (r.x + 16., 136. * k);
    let x = x0 + lw;
    let w = r.right() - x - 14.;
    let mut y = r.y + 12. * k;
    let label = |ui: &mut Ui, t: &str, y: f32| {
        ui.bold(t, x0, y + 2. * k, 11. * k, ACCENT, Align::Left);
    };
    // Changes when.
    let focus = ui.app.focus;
    if let Some((i, f)) = probe(world.lens, &world.values, focus) {
        label(ui, "CHANGES WHEN", y);
        y += changes(ui, world, i, f, x, y, w) + 8. * k;
    }
    // Breaks without: the first ingredient the lens can lose.
    let n = world.lens.switches.len() + world.lens.inside.len();
    if n > 0 {
        label(ui, "BREAKS WITHOUT", y);
        y += breaks(ui, world, 0, x, y, w) + 8. * k;
    }
    // Measured against.
    let rows = universe::relate::measured_against(world.model.as_ref());
    if !rows.is_empty() {
        label(ui, "MEASURED AGAINST", y);
        let mut span = None;
        for m in shown_rows(world, &ui.app.said).into_iter().take(2) {
            let row = m.row;
            span = span.or(m.span);
            let t = format!(
                "{} {} measured · {} law{}",
                row.name(),
                match row.seen() {
                    universe::Seen::None => seen_as(&row, m.value, short),
                    _ => with_unit(seen_as(&row, m.value, short), &row.measure()),
                },
                with_unit(short(m.law), &row.measure()),
                match (m.light, row.is_waiting()) {
                    (Some(_), _) => "",
                    (None, true) => " · not yet measured",
                    (None, false) => " · chance: not judged",
                }
            );
            let h = line(ui, &t, x + 14., y, w - 14., 14. * k, ink::INK);
            let c = m.light.unwrap_or(ink::DIM);
            ui.over.disc([x + 4., y + 9. * k], 4., c, 1., 0.8);
            y += h;
        }
        let src = match span {
            Some(s) if s > 0.2 => {
                format!("this run, the mean of its last {} s", short(f64::from(s)))
            }
            _ => "this run, now".to_owned(),
        };
        line(ui, &src, x + 14., y, w - 14., 11. * k, ink::DIM);
    }
}

/// A row measured against its law as shown: the run's mean over its last seconds where it
/// has them (and those seconds), else as it stands; and the light it is judged by, none where
/// it is not judged.
pub struct Shown {
    pub row: universe::Observable,
    /// The value shown: the run's mean where it has one, else the row's.
    pub value: f64,
    pub law: f64,
    pub light: Option<universe::Rgb>,
    pub span: Option<f32>,
}

/// The rows of `world` measured against their laws, as shown. A count's spread is one
/// frame's: a mean of frames has another, not known here, so its mean is not judged.
pub fn shown_rows(world: &World, said: &Said) -> Vec<Shown> {
    universe::relate::measured_against(world.model.as_ref())
        .into_iter()
        .map(|m| {
            let row = m.row;
            let mean = said.mean(world, &row);
            // A row read before its run measured anything is not judged.
            let judged = !row.is_waiting() && (mean.is_none() || row.sd().is_none());
            // A mean is judged as the row judges a value with no spread: by its factor, or
            // its miss as a share of the larger, the row's size at least.
            let off = match mean {
                Some((v, l, _)) => row.miss(v, l),
                None => row.off().unwrap_or(1.),
            };
            Shown {
                row,
                value: mean.map_or(row.value(), |(v, _, _)| v),
                law: mean.map_or(row.predicted().unwrap_or(m.law), |(_, l, _)| l),
                light: judged.then(|| dot(off)),
                span: mean.map(|(_, _, s)| s),
            }
        })
        .collect()
}

/// What the lens is made of and what is built on it, in `r`.
pub fn links(ui: &mut Ui, world: &World, r: Rect) {
    ui.panel(r, PANEL, 0.9);
    ui.app.links_rect = r;
    let x = r.x + 14.;
    let w = r.w - 28.;
    let mut y = r.y + 10.;
    ui.bold("MADE OF", x, y, 11., ACCENT, Align::Left);
    y += 20.;
    y += made_of(ui, world, x, y, w, r.bottom() - 8.) + 4.;
    // Its label leading the list's first line, under "made of".
    let (label, list) = ("USED BY", universe::relate::used_by(world.lens));
    if list.is_empty() || y + 26. > r.bottom() {
        return;
    }
    ui.bold(label, x, y + 5., 11., ACCENT, Align::Left);
    let mut cx = x + ui.width(label, 11.) + 10.;
    let mut cy = y;
    for l in &list {
        let need = ui.width(short_title(l.title), 13.) + 30.;
        if cx + need > r.right() - 10. && cx > x {
            cx = x;
            cy += 28.;
        }
        if cy + 24. > r.bottom() - 4. {
            break;
        }
        cx += lens_chip(ui, l, cx, cy, r.right() - 10. - cx, "").0 + 6.;
    }
}

/// A row's light by how far it is off its law: on it, near it, off it.
pub fn dot(off: f64) -> universe::Rgb {
    if off < crate::ON {
        GOOD
    } else if off < crate::NEAR {
        ink::GOLD
    } else {
        BAD
    }
}

/// "Changes when": the input multiplied, the row asked about, the guess, then the law and
/// the runs. Its height.
fn changes(ui: &mut Ui, world: &World, i: usize, f: f64, x: f32, y0: f32, w: f32) -> f32 {
    let k = ui.big;
    let lens = world.lens;
    let Some(p) = lens.params.get(i) else {
        return 0.;
    };
    let Some((from, to)) = universe::relate::settings(lens, &world.values, i, f) else {
        return 0.;
    };
    let c = ui.app.said.change(world, ui.app.focus).cloned();
    let working = ui.app.said.working(world, ui.app.focus);
    let first = || {
        world
            .model
            .observables()
            .into_iter()
            .find(|o| o.predicted().is_some())
            .map_or("its rows", |o| o.name())
    };
    let row = c.as_ref().map_or_else(first, |c| c.row);
    let mut y = y0;
    let head = format!(
        "{} ×{} ({} → {}), others held: {row}?",
        p.name(),
        short(f),
        short(from),
        with_unit(short(to), &p.measure())
    );
    y += line(ui, &head, x, y, w, 15. * k, ink::INK) + 4. * k;
    let g = |ui: &Ui, kind: u8| {
        let q = question(world, kind, i, ui.app.focus);
        ui.app.guesses.get(&q).copied()
    };
    let (wg, sg) = (g(ui, 0), g(ui, 1));
    let Some(c) = c else {
        let t = if working {
            "the law and two runs at both settings, working…"
        } else {
            "unavailable: no row has its law all through both runs"
        };
        return y - y0 + line(ui, t, x, y, w, 12. * k, ink::DIM);
    };
    let d = c.law_change();
    let right_way = way(c.law.0, c.law.1);
    let (edges, right_size) = sizes(d, lens.key, i);
    let shown = match (wg, sg) {
        (Some(a), _) if a == 2 || right_way == 2 => true,
        (Some(_), Some(_)) => true,
        _ => false,
    };
    if !shown {
        let mut cx = x;
        cx += ui.text(
            "predict first:",
            cx,
            y + 4. * k,
            12. * k,
            ink::DIM,
            Align::Left,
        ) + 10. * k;
        if wg.is_none() {
            for (j, t) in WAYS.iter().enumerate() {
                let t = format!("{t} {}", key_of(&WAY_KEYS, j));
                (cx, y) = flow(ui, &t, cx, y, x, x + w);
                cx += chip(ui, &t, cx, y, Action::Guess(0, i, j as u8), false) + 6. * k;
            }
        } else {
            for j in 0..3 {
                let t = format!(
                    "{} {}",
                    size_label(&edges, j, &c.unit),
                    key_of(&SIZE_KEYS, j)
                );
                (cx, y) = flow(ui, &t, cx, y, x, x + w);
                cx += chip(ui, &t, cx, y, Action::Guess(1, i, j as u8), false) + 6. * k;
            }
        }
        return y + 30. * k - y0;
    }
    // The law at both settings, the two runs, then what each was computed from.
    let law = format!(
        "law   {} → {}   {}",
        short(c.law.0),
        with_unit(short(c.law.1), &c.unit),
        with_unit(signed(d), &c.unit)
    );
    ui.bold(&law, x, y, 14. * k, ink::INK, Align::Left);
    y += 20. * k;
    let rd = c.run_change();
    let run = format!(
        "runs  {} → {}   {}",
        short(c.runs.means.0),
        with_unit(short(c.runs.means.1), &c.unit),
        with_unit(signed(rd), &c.unit)
    );
    let rw = ui.bold(&run, x, y, 14. * k, ink::INK, Align::Left);
    let agrees = c.agrees();
    ui.over.disc(
        [x + rw + 10., y + 9. * k],
        4.,
        if agrees { GOOD } else { BAD },
        1.,
        0.8,
    );
    let verdict = if agrees { "agree" } else { "differ" };
    ui.text(
        verdict,
        x + rw + 20.,
        y + 2. * k,
        12. * k,
        ink::MUTED,
        Align::Left,
    );
    y += 21. * k;
    let held: Vec<String> = c
        .held
        .iter()
        .map(|s| format!("{} {}", s.name, with_unit(short(s.value), &s.unit)))
        .collect();
    let at = match c.law_read {
        LawRead::Start => "law: the row's law at each setting",
        LawRead::Stretch => "law: the row's law over the same stretch",
    };
    let rest = if c.runs.settled {
        "at rest"
    } else {
        "still moving"
    };
    let mut src = format!(
        "{at}, held {} · runs: seed {}, means over {}–{} s, {rest}",
        held.join(", "),
        c.runs.seed,
        short(c.runs.stretch.0),
        short(c.runs.stretch.1)
    );
    if let Some(a) = wg {
        let said = WAYS.get(usize::from(a)).copied().unwrap_or("");
        let right = WAYS.get(usize::from(right_way)).copied().unwrap_or("");
        src.push_str(&format!(" · you said {}", judged(said, right)));
        if let Some(s) = sg {
            let t = |k: u8| size_label(&edges, usize::from(k), &c.unit);
            src.push_str(&format!(", {}", judged(&t(s), &t(right_size))));
        }
    }
    y += line(ui, &src, x, y, w, 11. * k, ink::DIM);
    y - y0
}

/// "Breaks without": ingredient `k` taken away, the guess, then the gate's run. Its height.
fn breaks(ui: &mut Ui, world: &World, at: usize, x: f32, y0: f32, w: f32) -> f32 {
    let k = ui.big;
    let lens = world.lens;
    let mut y = y0;
    let ingredient = universe::relate::ingredient(lens, at);
    let name = ingredient.as_ref().map_or("", |i| i.name);
    let rows = ingredient.as_ref().map_or(&[][..], |i| i.breaks);
    let asked = if rows == universe::algebra::EVERY_ROW {
        "its rows".to_owned()
    } else {
        rows.join(", ")
    };
    let head = format!("take away “{name}”: {asked}?");
    y += line(ui, &head, x, y, w, 15. * k, ink::INK) + 4. * k;
    let guess = ui
        .app
        .guesses
        .get(&question(world, 2, at, ui.app.focus))
        .copied();
    let Some(gs) = guess else {
        let mut cx = x;
        cx += ui.text(
            "predict first:",
            cx,
            y + 4. * k,
            12. * k,
            ink::DIM,
            Align::Left,
        ) + 10. * k;
        for (j, t) in BREAKS.iter().enumerate() {
            let t = format!("{t} {}", key_of(&BREAK_KEYS, j));
            (cx, y) = flow(ui, &t, cx, y, x, x + w);
            cx += chip(ui, &t, cx, y, Action::Guess(2, at, j as u8), false) + 6. * k;
        }
        return y + 30. * k - y0;
    };
    let b = ui.app.said.broken(lens, at).cloned();
    let Some(b) = b else {
        return y - y0 + line(ui, "the gate's run, working…", x, y, w, 12. * k, ink::DIM);
    };
    for (on, off, _) in b.rows.iter().take(2) {
        let (Some(lon), Some(loff)) = (on.predicted(), off.predicted()) else {
            continue;
        };
        let t = format!(
            "{}: with it {} (law {}) · without {} (law {})",
            on.name(),
            with_unit(short(on.value()), &on.measure()),
            short(lon),
            with_unit(short(off.value()), &off.measure()),
            short(loff)
        );
        let c = dot(off.off().unwrap_or(1.));
        ui.over.disc([x + 4., y + 9. * k], 4., c, 1., 0.8);
        y += line(ui, &t, x + 14., y, w - 14., 13. * k, ink::INK);
    }
    let right = u8::from(b.breaks());
    let verdict = if b.breaks() {
        "leaves its law"
    } else {
        "stays on its law"
    };
    let said = BREAKS.get(usize::from(gs)).copied().unwrap_or("");
    let right = BREAKS.get(usize::from(right)).copied().unwrap_or("");
    let src = format!(
        "{verdict}: the gate's run, {} s each way, seed 9 · you said {}",
        short(b.seconds),
        judged(said, right)
    );
    let h = line(ui, &src, x + 14., y, w - 150., 11. * k, ink::DIM);
    // Take it away here, on the running lens.
    if at < lens.switches.len() {
        let on = world.has(&[], at);
        let t = if on {
            "take it away here"
        } else {
            "put it back"
        };
        let bw = ui.width(t, 13.) + 22. * k;
        ui.button_sized(
            Rect::new(x + w - bw, y - 4., bw, 26.),
            t,
            Action::Switch(at),
            !on,
            13.,
        );
    }
    y += h.max(24.);
    y - y0
}

/// How each proven part is proven, in full ("proven: take away 2") or short ("take away 2").
fn proof_note(by: universe::gate::By, short: bool) -> String {
    use universe::gate::By;
    let (full, brief) = match by {
        By::Switch(i) => (
            format!("proven: take away {}", i + 1),
            format!("take away {}", i + 1),
        ),
        By::Inside(_) => ("proven inside it".to_owned(), "inside it".to_owned()),
        By::Theorem => (
            "proven: checked on this run".to_owned(),
            "checked here".to_owned(),
        ),
        By::Called => (
            "proven: its law runs here".to_owned(),
            "its law runs".to_owned(),
        ),
    };
    if short { brief } else { full }
}

/// "Made of": proven foundations with the switch that proves each, helpers as machinery, all
/// above `bottom`: where the full notes would run past it, each chip is laid out short.
fn made_of(ui: &mut Ui, world: &World, x: f32, y0: f32, w: f32, bottom: f32) -> f32 {
    let lens = world.lens;
    // Until the gate's verdict comes (a heavy model's takes a minute or more), every part is
    // shown as built from, proving; the helpers as machinery.
    let verdict = ui.app.said.foundations(lens).cloned();
    let working = verdict.is_none() && !lens.built_from.is_empty();
    let f = verdict.unwrap_or_else(|| {
        let parts = || lens.built_from.iter().filter_map(|k| universe::lens(k));
        Foundations {
            proven: Vec::new(),
            machinery: parts()
                .filter(|l| universe::gate::HELPERS.contains(&l.key))
                .collect(),
            unproven: parts()
                .filter(|l| !universe::gate::HELPERS.contains(&l.key))
                .collect(),
        }
    });
    // Everything the panel says, in order: a chip per proven part, its proof beside it; then
    // the parts not proven, the machinery and the rest, a line each.
    enum Item<'a> {
        Chip(&'a Lens, String),
        Line(String, f32, universe::Rgb),
    }
    let items = |short: bool| {
        let mut v: Vec<Item> = Vec::new();
        if working {
            v.push(Item::Line(
                "the gate's verdict, working…".into(),
                12.,
                ink::DIM,
            ));
        }
        v.extend(
            f.proven
                .iter()
                .map(|(l, by)| Item::Chip(l, proof_note(*by, short))),
        );
        if !working
            && f.proven.is_empty()
            && lens.level != Level::Mathematics
            && !lens.built_from.is_empty()
        {
            v.push(Item::Line("no proven foundation".into(), 13., ink::MUTED));
        }
        let note = if working { "proving…" } else { "built from" };
        v.extend(f.unproven.iter().map(|l| Item::Chip(l, note.into())));
        v.extend(f.machinery.iter().map(|l| {
            let t = format!(
                "runs on {} (machinery, not a foundation)",
                short_title(l.title)
            );
            Item::Line(t, 12., ink::DIM)
        }));
        if lens.built_from.is_empty() {
            v.push(Item::Line("nothing beneath it".into(), 12., ink::DIM));
        }
        v
    };
    // Where each goes, chips flowing along a row, a line on a row of its own; the height of all.
    let place = |ui: &mut Ui, items: &[Item]| {
        let (mut cx, mut y, mut tall) = (x, 0f32, 0f32);
        let mut at = Vec::new();
        for it in items {
            match it {
                Item::Chip(l, note) => {
                    let (cw, ch, _) = chip_size(ui, l, w, note);
                    if cx + cw > x + w && cx > x {
                        cx = x;
                        y += tall + 4.;
                        tall = 0.;
                    }
                    at.push(Rect::new(cx, y, cw, ch));
                    cx += cw + 6.;
                    tall = tall.max(ch);
                }
                Item::Line(t, size, _) => {
                    if cx > x {
                        y += tall + 4.;
                    }
                    // As tall as `line` draws it.
                    let h = crate::view::wrap(ui, t, *size, w, 8).len().max(1) as f32 * (size + 5.);
                    at.push(Rect::new(x, y, w, h));
                    y += h;
                    (cx, tall) = (x, 0.);
                }
            }
        }
        (at, y + tall)
    };
    let room = (bottom - y0).max(24.);
    let mut list = items(false);
    let (mut at, mut total) = place(ui, &list);
    if total > room {
        list = items(true);
        (at, total) = place(ui, &list);
    }
    // What does not fit is reached by the wheel over the panel; the panel says how much is
    // above and below what it shows.
    let scroll = ui.app.links_scroll.clamp(0., (total - room).max(0.));
    ui.app.links_scroll = scroll;
    let (mut above, mut below) = (0, 0);
    for (it, r) in list.iter().zip(&at) {
        let top = y0 - 3. + r.y - scroll;
        if top < y0 - 4. {
            above += 1;
            continue;
        }
        if top + r.h > bottom + 1. {
            below += 1;
            continue;
        }
        match it {
            Item::Chip(l, note) => {
                lens_chip(ui, l, r.x, top, r.w, note);
            }
            Item::Line(t, size, c) => {
                line(ui, t, r.x, top, r.w, *size, *c);
            }
        }
    }
    let more = match (above, below) {
        (0, 0) => String::new(),
        (0, b) => format!("{b} more ▾"),
        (a, 0) => format!("▴ {a} more"),
        (a, b) => format!("▴ {a} · {b} ▾"),
    };
    if !more.is_empty() {
        ui.text(&more, x + w, y0 - 20., 11., ink::DIM, Align::Right);
    }
    (total - scroll).min(room) + 3.
}

/// The chain from mathematics up along the foot, at `y` from `x` to `right`: each lens
/// pressable, helpers marked as machinery, the lens itself bright, one use above it.
pub fn chain(ui: &mut Ui, lens: &'static Lens, x: f32, y: f32, right: f32) {
    let mut items: Vec<(&'static Lens, bool)> = universe::relate::chain(lens);
    if let Some(up) = universe::relate::used_by(lens).first() {
        items.push((up, false));
    }
    let label = "from mathematics up";
    let mut cx = x + ui.text(label, x, y, 12., ink::DIM, Align::Left) + 12.;
    // Each level named where the chain enters it.
    let named: Vec<bool> = items
        .iter()
        .enumerate()
        .map(|(k, (l, _))| k == 0 || items.get(k - 1).is_some_and(|(p, _)| p.level != l.level))
        .collect();
    // As many as fit, the lens itself kept: the lowest dropped first. Each takes its text,
    // its box and the arrow after it.
    let arrow = ui.width("▸", 12.) + 8.;
    let want = |ui: &mut Ui, l: &Lens, helper: bool, level: bool| {
        let t = chain_text(l, helper, level);
        ui.width(&t, 12.) + 22. + arrow
    };
    let dots = ui.width("… ▸", 12.) + 8.;
    let mut from = 0;
    while from < items.len() {
        let total: f32 = items
            .iter()
            .enumerate()
            .skip(from)
            .map(|(k, (l, h))| want(ui, l, *h, k == from || named.get(k) == Some(&true)))
            .sum();
        let lead = if from > 0 { dots } else { 0. };
        if cx + lead + total - arrow <= right
            || items.get(from).is_some_and(|(l, _)| l.key == lens.key)
        {
            break;
        }
        from += 1;
    }
    if from > 0 {
        cx += ui.text("… ▸", cx, y, 12., ink::DIM, Align::Left) + 8.;
    }
    for (k, (l, helper)) in items.iter().enumerate().skip(from) {
        let first = k == from;
        let t = chain_text(l, *helper, first || named.get(k).copied().unwrap_or(true));
        let here = l.key == lens.key;
        let tw = ui.width(&t, 12.);
        let r = Rect::new(cx - 4., y - 3., tw + 22., 22.);
        if let Some(i) = ui.app.index_of(l.key).filter(|_| !here) {
            let a = Action::Open(i);
            if ui.hovered(a) {
                ui.panel(r, HOVER, 0.9);
            }
            ui.hit(r, a);
        }
        ui.under
            .disc([cx + 4., y + 8.], 3.5, l.level.color(), 1., 0.6);
        let c = if here { ink::INK } else { ink::MUTED };
        ui.text(&t, cx + 12., y, 12., c, Align::Left);
        cx += tw + 22.;
        if k + 1 < items.len() {
            cx += ui.text("▸", cx, y, 12., ink::DIM, Align::Left) + 8.;
        }
    }
}

fn chain_text(l: &Lens, helper: bool, level: bool) -> String {
    let t = if level {
        format!("{} {}", l.level.name(), short_title(l.title))
    } else {
        short_title(l.title).to_owned()
    };
    if helper {
        format!("{t} (machinery)")
    } else {
        t
    }
}

/// A guess made: kind (0 way, 1 size, 2 breaks), the input or ingredient, the choice.
pub fn guess(app: &mut App, kind: u8, index: usize, choice: u8) {
    let Some(w) = app.world.as_ref().filter(|_| offered(kind, choice)) else {
        return;
    };
    app.guesses
        .insert(question(w, kind, index, app.focus), choice);
}

#[cfg(test)]
mod tests {
    /// A frame read at a time that is not a number is not kept: what is kept is the frames
    /// of the last seconds of time that is.
    #[test]
    fn a_frame_at_no_time_is_not_kept() -> Result<(), String> {
        universe::install();
        let l = universe::lens("pendulum").ok_or("no pendulum")?;
        let w = crate::World::new(0, l, 0);
        let mut said = super::Said::default();
        for _ in 0..10 {
            said.sample(&w, f32::NAN);
        }
        said.sample(&w, 1.);
        assert_eq!(said.rows.as_ref().map(|(_, q)| q.len()), Some(1));
        // Nor does one at no time let go the frames kept before it (U3).
        said.sample(&w, 1.1);
        said.sample(&w, f32::NAN);
        assert_eq!(said.rows.as_ref().map(|(_, q)| q.len()), Some(2));
        Ok(())
    }

    /// A frame at no time is refused before anything is touched: asked at a part's path (another
    /// run), it lets go none of the root's frames, which are there on coming back (W2).
    #[test]
    fn a_frame_at_no_time_inside_a_part_lets_none_go() -> Result<(), String> {
        universe::install();
        let l = universe::lens("pendulum").ok_or("no pendulum")?;
        let mut w = crate::World::new(0, l, 0);
        let mut said = super::Said::default();
        said.sample(&w, 1.);
        said.sample(&w, 1.1);
        w.path = vec![0];
        said.sample(&w, f32::NAN);
        w.path = Vec::new();
        assert_eq!(said.rows.as_ref().map(|(_, q)| q.len()), Some(2));
        said.sample(&w, 1.2);
        assert_eq!(said.rows.as_ref().map(|(_, q)| q.len()), Some(3));
        Ok(())
    }

    /// X7: frames at one time are one frame, the last: two of them make no mean over no
    /// seconds; a frame a second later does.
    #[test]
    fn frames_at_one_time_make_no_mean() -> Result<(), String> {
        universe::install();
        let l = universe::lens("nernst").ok_or("no nernst")?;
        let mut w = crate::World::new(0, l, 0);
        for _ in 0..120 {
            w.model.step(universe::dt!(1. / 60.));
        }
        let rows = universe::relate::measured_against(w.model.as_ref());
        let row = rows.first().ok_or("no row with a law")?.row;
        let mut said = super::Said::default();
        said.sample(&w, 0.);
        said.sample(&w, 0.);
        assert_eq!(said.mean(&w, &row), None, "a mean over no seconds");
        said.sample(&w, 1.);
        let (_, _, span) = said.mean(&w, &row).ok_or("no mean a second later")?;
        assert_eq!(span, 1.);
        Ok(())
    }

    /// Y10: a frame at a time before the last kept starts the samples again: frames at 1, 2,
    /// then 1 make no mean over no seconds.
    #[test]
    fn a_frame_back_in_time_makes_no_mean_of_no_seconds() -> Result<(), String> {
        universe::install();
        let l = universe::lens("nernst").ok_or("no nernst")?;
        let mut w = crate::World::new(0, l, 0);
        for _ in 0..120 {
            w.model.step(universe::dt!(1. / 60.));
        }
        let rows = universe::relate::measured_against(w.model.as_ref());
        let row = rows.first().ok_or("no row with a law")?.row;
        let mut said = super::Said::default();
        for t in [1., 2., 1.] {
            said.sample(&w, t);
        }
        assert_eq!(said.mean(&w, &row), None, "a mean over no seconds");
        Ok(())
    }
}
