//! Universe: one world of small models, seen through lenses. A lens runs its model beside
//! its pinned law and what can be computed about it; zooming in shows the very models it is
//! made of, running inside it; its letters and its form are doors to the same quantity and
//! the same form across the sciences. There is no home: the way in is a search and the order
//! of everything, from mathematics up.

mod atlas_text;
mod solid;
mod backdrop;
mod cam;
mod cinema;
mod doors;
mod film;
#[cfg(test)]
mod gpu_form;
mod picker;
mod say;
mod sound;
mod sprites;
mod text;
mod view;
mod way;

use atlas_format::Pack;
use gpu::{Gpu, Options, Rect, Surface};
use std::fmt::Write as _;
use std::time::Duration;
use web_time::Instant;
use text::Words;
use universe::{Lens, Model};
use window::{Config, Ctx, Game, Input, Launch, MouseButton, Seeded};

/// What a press, a click or a key does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Open a lens, by its index in the list.
    Open(usize),
    /// A formula's card on a lens made of a form, by its node.
    Card(usize),
    /// Back up the zoom to this depth (0: the lens itself).
    Depth(usize),
    /// Zoom into the part with this index of what is shown.
    ZoomIn(usize),
    /// Open a lens built on this one, zoomed in to this one inside it.
    Higher(usize),
    Slider(usize),
    Switch(usize),
    Poke,
    Pause,
    Stage,
    /// Open the lens shown again with every ingredient missing, to be put back one by one.
    Build,
    /// Put an ingredient of the build back (or take it away again), by its place in the list.
    PutBack(usize),
    /// Open this shelf of the order on the way in, by its place in `universe::shelves()`.
    Topic(usize),
    /// The way in: the search and the order of everything.
    Find,
    /// A guess before a statement shows: its kind (0 the way a change goes, 1 how much, 2
    /// whether a row leaves its law), the input or ingredient, the choice.
    Guess(u8, usize, u8),
    /// Open a quantity's page, by its concept in the pack.
    Quantity(u32),
    /// Open the page of the form of the law shown.
    Form,
    /// Close the page open.
    Close,
    /// Back to the place before; on to the place after.
    Back,
    Forward,
    /// The projector's view, on or off.
    Present,
    /// The movie's controls and its picker, and the ways between it and Explore.
    Film(film::FilmAction),
}

impl Action {
    pub fn name(self, app: &App) -> String {
        let key = |i: usize| app.lenses.get(i).map_or("", |l| l.key);
        match self {
            Action::Open(i) => format!("open:{}", key(i)),
            Action::Card(i) => format!("card:{i}"),
            Action::Depth(d) => format!("depth:{d}"),
            Action::ZoomIn(i) => format!("in:{i}"),
            Action::Higher(i) => format!("out:{}", key(i)),
            Action::Slider(i) => format!("slider:{i}"),
            Action::Switch(i) => format!("switch:{i}"),
            Action::Poke => "poke".into(),
            Action::Pause => "pause".into(),
            Action::Stage => "stage".into(),
            Action::Build => "build".into(),
            Action::PutBack(i) => format!("put:{i}"),
            Action::Topic(t) => format!("topic:{}", shelf_key(t)),
            Action::Find => "find".into(),
            Action::Guess(k, i, c) => format!("guess:{k}:{i}:{c}"),
            Action::Quantity(c) => format!("quantity:{}", quantity_key(&app.pack, c)),
            Action::Form => "form".into(),
            Action::Close => "close".into(),
            Action::Back => "back".into(),
            Action::Forward => "forward".into(),
            Action::Present => "present".into(),
            Action::Film(f) => f.name(&app.lenses),
        }
    }
}

/// A shelf as scripts name it: its name, dashes for its spaces.
pub(crate) fn shelf_key(t: usize) -> String {
    film::shelf_slug(t)
}

/// A quantity's concept as scripts name it, by its key in the pack (`Q11466`, or the source's
/// own name), never its number there, which a new pin moves.
fn quantity_key(pack: &Pack, c: u32) -> String {
    match pack.concept(atlas_format::ConceptId(c)).map(|q| &q.key) {
        Some(atlas_format::ConceptKey::Wikidata(q)) => format!("Q{q}"),
        Some(atlas_format::ConceptKey::Local(k)) => {
            k.split_whitespace().collect::<Vec<_>>().join("_")
        }
        None => format!("#{c}"),
    }
}

/// What the app asks of what is outside it; the frame carries each out (`App::carry_out`).
#[derive(Debug, PartialEq)]
pub enum Effect {
    Cue(sound::Cue),
    /// A seek's sound, kept quiet when seeks come fast (`Sound::cue_seek`).
    SeekCue(sound::Cue),
    /// The place shown, kept for the next start: the text of `last.txt`.
    KeepPlace(String),
    /// The lenses put back together, kept: the text of the save file.
    KeepAssembled(String),
    /// A line for scripts and the developer, on standard error.
    Log(String),
}

/// An ingredient that can be taken away: where the part that has it sits inside the lens
/// (empty: the lens itself), its index among that part's switches, its name, the part's key.
#[derive(Clone, Debug, PartialEq)]
pub struct Ingredient {
    pub path: Vec<usize>,
    pub index: usize,
    pub name: &'static str,
    pub part: &'static str,
}

/// Every ingredient a lens can lose: its own, then those of the parts it reaches inside,
/// nearest first, nine at most (the keys 1 to 9).
pub fn ingredients(lens: &'static Lens, model: &dyn Model) -> Vec<Ingredient> {
    fn inside(
        top: &dyn Model,
        m: &dyn Model,
        here: &[usize],
        out: &mut Vec<Ingredient>,
        seen: &mut Vec<&'static str>,
    ) {
        if here.len() >= 3 {
            return;
        }
        for (i, (k, p)) in m.parts().iter().enumerate() {
            let mut path = here.to_vec();
            path.push(i);
            if !universe::reaches(top, &path, universe::Hand::Switch) {
                continue;
            }
            // A part held more than once (two wires, a dose after a dose) gives its
            // ingredients once.
            if !seen.contains(k) {
                seen.push(k);
                if let Some(l) = universe::lens(k) {
                    for (index, s) in l.switches.iter().enumerate() {
                        out.push(Ingredient {
                            path: path.clone(),
                            index,
                            name: s.name,
                            part: k,
                        });
                    }
                }
            }
            inside(top, *p, &path, out, seen);
        }
    }
    let mut out: Vec<Ingredient> = lens
        .switches
        .iter()
        .enumerate()
        .map(|(index, s)| Ingredient {
            path: Vec::new(),
            index,
            name: s.name,
            part: lens.key,
        })
        .collect();
    let mut seen = vec![lens.key];
    inside(model, model, &[], &mut out, &mut seen);
    out.truncate(9);
    out
}

/// A lens being put back together: its ingredients, and whether the law has come to hold
/// with all of them back.
pub struct Build {
    pub items: Vec<Ingredient>,
    pub done: bool,
    /// Seconds run since an ingredient last changed.
    pub since: f32,
    /// Seconds every row of the law has held without a break.
    pub held: f32,
}

/// How far off its law (a share) a row holds it, and is near it.
pub const ON: f64 = 0.05;
pub const NEAR: f64 = 0.2;

/// Settings of the parts inside a lens, each by its path from the lens (one entry a part).
pub type ByPath<T> = std::collections::BTreeMap<Vec<usize>, Vec<T>>;

/// A lens, running.
pub struct World {
    pub index: usize,
    pub lens: &'static Lens,
    pub model: Box<dyn Model>,
    pub values: Vec<f64>,
    /// Which part, at each depth, the student has zoomed into.
    pub path: Vec<usize>,
    pub running: bool,
    /// Ingredients taken away: each part's path (the lens's own at the empty path) and its
    /// switches' states, every one there when its path has none.
    pub inner: ByPath<bool>,
    /// The lens opened with its ingredients missing, to be put back together.
    pub build: Option<Build>,
    /// Parts' own parameters set from inside: each part's path and its values.
    pub inner_values: ByPath<f64>,
    /// This run, among all the session's: a new one for each lens opened and each poke.
    pub run: u64,
}

/// The model at the end of a zoom path, with its lens's key.
pub fn at<'a>(
    m: &'a dyn Model,
    key: &'static str,
    path: &[usize],
) -> Option<(&'static str, &'a dyn Model)> {
    match path.split_first() {
        None => Some((key, m)),
        Some((i, rest)) => {
            let parts = m.parts();
            let (k, p) = *parts.get(*i)?;
            at(p, k, rest)
        }
    }
}

/// Whether `values` are settings of `params`: one each, each inside its slider's range (a
/// whole slider rounds what it is set to).
pub fn within(params: &[universe::Param], values: &[f64]) -> bool {
    values.len() == params.len()
        && params
            .iter()
            .zip(values)
            .all(|(p, v)| (p.min()..=p.max()).contains(v))
}

impl World {
    /// Lens `index` opened as the session's run `run`.
    pub fn new(index: usize, lens: &'static Lens, run: u64) -> Self {
        Self {
            index,
            lens,
            model: lens.start((index as u64).saturating_add(1)),
            values: lens.defaults(),
            path: Vec::new(),
            running: true,
            inner: ByPath::new(),
            build: None,
            inner_values: ByPath::new(),
            run,
        }
    }
    /// The lens with every ingredient it can lose missing.
    pub fn taken_apart(index: usize, lens: &'static Lens, run: u64) -> Self {
        let mut w = Self::new(index, lens, run);
        let items = ingredients(lens, w.model.as_ref());
        for it in &items {
            w.toggle(&it.path, it.index);
        }
        w.build = Some(Build {
            items,
            done: false,
            since: 0.,
            held: 0.,
        });
        w
    }
    /// Whether the ingredient `index` of the part at `path` is there.
    pub fn has(&self, path: &[usize], index: usize) -> bool {
        self.inner
            .get(path)
            .and_then(|v| v.get(index).copied())
            .unwrap_or(true)
    }
    /// Take the ingredient `index` of the part at `path` away, or put it back.
    /// A part not there (its path walks off the model) is left as it is.
    pub fn toggle(&mut self, path: &[usize], index: usize) {
        // No such part, no such switch, or a part its holder lets no one switch: nothing
        // changes, and nothing is kept.
        let Some(n) = self
            .part_lens(path)
            .map(|l| l.switches.len())
            .filter(|n| index < *n)
            .filter(|_| universe::reaches(self.model.as_ref(), path, universe::Hand::Switch))
        else {
            return;
        };
        let states = self
            .inner
            .entry(path.to_vec())
            .or_insert_with(|| vec![true; n]);
        let Some(on) = states.get_mut(index) else {
            return;
        };
        *on = !*on;
        let on = *on;
        // Every ingredient there is written one way: no entry.
        if states.iter().all(|s| *s) {
            self.inner.remove(path);
        }
        // The lens's own ingredient by its own switch; a part's as its holder lets it be.
        match path {
            [] => self.model.switch(index, on),
            _ => {
                _ = universe::change_inside(
                    self.model.as_mut(),
                    path,
                    universe::Change::Switch { index, on },
                )
            }
        }
    }
    /// The ingredient `index` of the part at `path` there (`want_on`) or taken away: as it is
    /// already, nothing changes (the movie seats a beat as often as it likes).
    pub fn set_switch(&mut self, path: &[usize], index: usize, want_on: bool) {
        if self.has(path, index) != want_on {
            self.toggle(path, index);
        }
    }
    /// The law's rows of the lens itself: how many there are, how many hold now and how many
    /// are not far off.
    pub fn rows(&self) -> (usize, usize, usize) {
        let obs = self.model.observables();
        let with: Vec<f64> = obs.iter().filter_map(|o| o.off()).collect();
        (
            with.len(),
            with.iter().filter(|f| **f < ON).count(),
            with.iter().filter(|f| **f < NEAR).count(),
        )
    }
    /// Whether the part shown is reached from the lens, so its own ingredients can be taken
    /// away inside it.
    pub fn inside(&self) -> bool {
        !self.path.is_empty()
            && universe::reaches(self.model.as_ref(), &self.path, universe::Hand::Switch)
    }
    /// The switches shown now: the lens's own, or those of the part shown when it is reached.
    pub fn switches(&self) -> (&'static [universe::Switch], Vec<bool>) {
        let at = if self.inside() { &self.path[..] } else { &[] };
        let names = self.part_lens(at).map_or(&[][..], |l| l.switches);
        let on = (self.inner.get(at)).map_or(vec![true; names.len()], Clone::clone);
        (names, on)
    }
    /// The lens of the part at `path` inside (the lens itself, its switches derived, at the
    /// empty path; none for a part not there).
    pub fn part_lens(&self, path: &[usize]) -> Option<&'static Lens> {
        if path.is_empty() {
            return Some(self.lens);
        }
        at(self.model.as_ref(), self.lens.key, path).and_then(|(k, _)| universe::lens(k))
    }
    /// What the part at `path` shows itself, as bits: its rows, its plot's points, where its
    /// spots stand.
    #[cfg(test)]
    fn shown_part_bits(&self, path: &[usize]) -> Option<Vec<u64>> {
        let (_, m) = at(self.model.as_ref(), self.lens.key, path)?;
        let rows = m.observables().into_iter().map(|o| o.value());
        let plot = m
            .plot()
            .series
            .into_iter()
            .flat_map(|s| s.points.into_iter().flatten());
        let spots = m.spots().into_iter().flatten().flatten().map(f64::from);
        Some(rows.chain(plot).chain(spots).map(f64::to_bits).collect())
    }
    /// What is shown: the model at the end of the path and its lens's key.
    pub fn shown(&self) -> Option<(&'static str, &dyn Model)> {
        at(self.model.as_ref(), self.lens.key, &self.path)
    }
    /// The keys along the path, the lens itself first.
    pub fn trail(&self) -> Vec<&'static str> {
        let mut keys = vec![self.lens.key];
        for d in 1..=self.path.len() {
            if let Some((k, _)) = self
                .path
                .get(..d)
                .and_then(|p| at(self.model.as_ref(), self.lens.key, p))
            {
                keys.push(k);
            }
        }
        keys
    }
    /// The part shown, when its own parameters can be set on it inside the running lens.
    fn settable(&self) -> Option<&'static Lens> {
        if self.path.is_empty()
            || !universe::reaches(self.model.as_ref(), &self.path, universe::Hand::Set)
        {
            return None;
        }
        self.shown().and_then(|(k, _)| universe::lens(k))
    }
    /// The part's values: as set from inside, else its defaults, with what the lens binds
    /// at the lens's own values (for a part the lens holds directly).
    fn part_values(&self, part: &'static Lens) -> Vec<f64> {
        let current = self.inner_values.get(&self.path).map(Vec::as_slice);
        if self.path.len() == 1 {
            self.lens.part_values(part.key, &self.values, current)
        } else {
            current.map_or_else(|| part.defaults(), <[f64]>::to_vec)
        }
    }
    /// The sliders shown: the part's own when zoomed into one that can be set, else the
    /// lens's; with their values, and the lens they belong to.
    pub fn sliders(&self) -> (&'static Lens, Vec<f64>) {
        match self.settable() {
            Some(part) => (part, self.part_values(part)),
            None => (self.lens, self.values.clone()),
        }
    }
    /// Whether slider `i` of the part shown is the lens's own parameter too.
    pub fn bound(&self, i: usize) -> Option<&'static universe::Param> {
        let part = self.settable()?;
        if self.path.len() != 1 {
            return None;
        }
        self.lens
            .binds
            .iter()
            .find(|b| b.part == part.key && b.low == i)
            .and_then(|b| self.lens.params.get(b.high))
    }
    pub fn set(&mut self, i: usize, v: f64) {
        if let Some(part) = self.settable() {
            let Some(p) = part.params.get(i) else { return };
            let mut inner = self.part_values(part);
            let Some(slot) = inner.get_mut(i) else { return };
            let v = p.clamp(v);
            if *slot == v {
                return;
            }
            *slot = v;
            // What the lens binds comes up to the lens, which is set again (and carries it
            // down itself); then the part's own values are set on the instance inside.
            if self.path.len() == 1 {
                let up = self.lens.lifted(part.key, &self.values, &inner);
                if up != self.values {
                    self.values = up;
                    self.model.set(&self.values);
                }
            }
            universe::change_inside(
                self.model.as_mut(),
                &self.path,
                universe::Change::Set(&inner),
            );
            self.inner_values.insert(self.path.clone(), inner);
            return;
        }
        if let (Some(p), Some(slot)) = (self.lens.params.get(i), self.values.get_mut(i)) {
            let v = p.clamp(v);
            if *slot != v {
                *slot = v;
                self.model.set(&self.values);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    /// The way in: the search and the order of everything.
    Way,
    Lens,
}

pub struct Graphics {
    gpu: Gpu,
    surface: Surface,
    sprites: sprites::Renderer,
    text: crate::atlas_text::draw::Renderer,
    backdrop: backdrop::Backdrop,
    solid: crate::solid::Renderer,
    /// With `UNIVERSE_SOLID_MS`: the 3D picture's GPU time, summed, and the frames summed.
    timing: Option<(f64, u32)>,
}

pub struct App {
    pub lenses: Vec<&'static Lens>,
    pub pack: Pack,
    pub screen: Screen,
    pub world: Option<World>,
    pub hover: Option<Action>,
    /// The slider the keys move.
    pub focus: usize,
    drag: Option<Action>,
    cursor: Option<[f32; 2]>,
    /// Logical size and pixels a logical pixel.
    pub size: [f32; 2],
    pub scale: f32,
    script_scale: Option<f32>,
    graphics: Option<Graphics>,
    pub words: Words,
    pub hits: Vec<(Rect, Action)>,
    /// The places to press as last printed (with `UNIVERSE_HITS`).
    pub hits_shown: String,
    pub stage_rect: Rect,
    /// The picture's frame on the screen, and where the wheel zooms.
    pub frame_rect: Rect,
    /// The panel of what the lens is made of, and how far its list is turned by the wheel.
    pub links_rect: Rect,
    pub links_scroll: f32,
    /// 0 to 1 after a lens opens: its picture grows out of what it was opened from.
    pub zoom: f32,
    /// The camera on the picture shown, and where the wheel, the keys and a drag send it.
    pub cam: cam::Cam,
    pub cam_to: cam::Cam,
    /// Seconds since the wheel last turned; the way it last went (1 in, −1 out, 0 neither);
    /// the point it zoomed about.
    pub cam_idle: f32,
    pub cam_dir: f32,
    /// Seconds since the wheel last moved a card: within a moment the wheel goes on with that
    /// card wherever the pointer is (the card moved as it grew; the gesture did not).
    pub card_idle: f32,
    pub pivot: [f32; 2],
    /// Each part's place on the screen as last drawn: where the zoom passes into it.
    pub spots: Vec<Option<[f32; 2]>>,
    /// Where the pointer is moving the picture from.
    panning: Option<[f32; 2]>,
    /// The last press of the pointer: when and where (two close together: a double-click).
    last_press: Option<(Instant, [f32; 2])>,
    /// The part a key or a press sent the zoom into.
    flying: Option<usize>,
    /// Seconds the app has moved: the animations' clock.
    pub(crate) clock: f32,
    /// The frame's time: a double-click and keeping the place go by it, moving or not.
    now: Instant,
    dirty: bool,
    /// What is asked of what is outside the app, to be carried out at the frame's end.
    pub effects: Vec<Effect>,
    /// With `UNIVERSE_HITS` and `UNIVERSE_LABELS` (read at the start): every place to press
    /// and every label left out, said for scripts.
    log_hits: bool,
    log_labels: bool,
    pub(crate) sound: sound::Sound,
    /// The session's runs, counted.
    runs: u64,
    /// Watching the movie, or using the workbench.
    pub mode: film::Mode,
    /// Where the movie was left for Explore (and kept in `last.txt`).
    pub bookmark: Option<film::MovieBookmark>,
    /// The modifiers held, as the window last said (for what `event` does at once).
    mods: window::winit::keyboard::ModifiersState,
    /// Where the window last said the pointer is, physical pixels.
    event_cursor: Option<[f32; 2]>,
    /// A fullscreen toggle done already in `event` for the key F or a press on its button:
    /// the frame's input passes over that key or press once.
    fs_key_done: u8,
    fs_click_done: bool,
    /// A key that opens the picker (C, O, Tab, /) seen by `event` since the frame's input was
    /// last read: an F after it goes to the picker's search, not to fullscreen.
    picker_key_seen: bool,
    /// Whether the window had the focus at the last frame (losing it lets go of the pointer
    /// with no release: a scrub is cancelled).
    was_focused: bool,
    /// A fullscreen toggle asked with no window event to do it in (a script, a launch flag):
    /// done at the frame's end.
    fs_wanted: bool,
    /// Seconds since a seek last made a new world: taps closer than that wait to be one.
    since_seek: f32,
    /// Where a press on the movie's stage started: let go near it, a click (play or pause);
    /// moved, a drag (turning a picture in three dimensions).
    stage_press: Option<[f32; 2]>,
    /// The Explore place as last kept or read (its lines and its guesses): the movie keeps
    /// its own lines beside it without touching it.
    explore_text: Option<String>,
    /// Steps the last cold seek to a beat without its ingredient ran before the law broke.
    #[cfg(test)]
    pub warmed: usize,
    /// The lenses the student has put back together, by key; kept in `save`.
    pub assembled: std::collections::BTreeSet<String>,
    save: Option<std::path::PathBuf>,
    /// Pictures that have one shown in three dimensions (V turns it).
    pub view3d: bool,
    /// The student's turn of the camera from the scene's own view: yaw, pitch, distance's factor.
    pub orbit: [f32; 3],
    /// Where the pointer last turned the camera from.
    turning: Option<[f32; 2]>,
    /// The clock when the lens shown was opened: the film's camera and the title move from then.
    pub opened_at: f32,
    /// Where on the screen the lens was opened from (its card, its row, its place on the map):
    /// its picture's frame grows out of it.
    pub grow_from: Option<Rect>,
    /// Whether the last frame showed a picture in three dimensions.
    solid_shown: bool,
    /// Whether nothing moved last frame and nothing asks for another: the app is still.
    still: bool,
    /// A lens made of a form, zoomed into: how far its picked formula's card is asked to
    /// grow beside its object (0 to 1, the wheel moves it), and how far it has grown.
    pub unfold_to: f32,
    pub unfold: f32,
    /// On the grown card, how many steps of its derivation the zoom has taken it apart (0:
    /// the whole), asked and shown; the card those steps are of.
    pub step_to: f32,
    pub step: f32,
    step_node: Option<usize>,
    /// The picked card's derivation, with what it was made for (the lens's spec, the node,
    /// the weights).
    pub deriv: Option<(DerivKey, universe::sym::Derivation)>,
    /// The formula picked on the object or its card, by its node.
    pub node: Option<usize>,
    /// The board of the lens made of a form that is open: its plan (kept while it is open,
    /// by its spec's address), and as last drawn, with the rect its stage was drawn in.
    pub plan: Option<(usize, universe::algebra::board::Plan)>,
    pub board: Option<(universe::algebra::board::Board, Rect)>,
    /// The statements' computations for the lens shown, and the student's guesses.
    pub said: say::Said,
    pub guesses: say::Guesses,
    /// The page open over the picture; the places to go back and forward to.
    pub page: Option<doors::Page>,
    /// The first row of the page shown (the wheel and Page Up, Page Down move it), and where
    /// the page was last drawn.
    pub page_at: usize,
    pub page_rect: Rect,
    pub back: Vec<doors::Stop>,
    pub forward: Vec<doors::Stop>,
    /// The run the last action put aside for another (kept with the place it was left at).
    left: Option<World>,
    /// Where each quantity appears, and each law's form's family, as worked out.
    pub quantities: std::collections::BTreeMap<u32, Vec<universe::relate::Occurrence>>,
    pub forms: std::collections::BTreeMap<String, Option<Vec<universe::relate::Member>>>,
    /// The way in: what is typed, the result picked, the shelf open.
    pub way: way::Way,
    /// The place last kept (beside what is put back together); when it was last tried; what
    /// went wrong reading or writing it last, if anything.
    kept: Option<String>,
    tried: Option<Instant>,
    pub place_error: Option<String>,
    /// The projector's view: the model, the law and the statements large.
    pub present: bool,
    /// The labels cut to fit as last drawn (none, the layout's tests ask).
    pub cuts: Vec<String>,
}

/// What a derivation was made for: the lens's spec, the card, the weights (its symbols take
/// the settings' values as they change).
type DerivKey = (usize, usize, Vec<f64>);

/// The derivation of card `node` of `a` kept in `slot` (made again when the card or the parts
/// change); its steps, 0 where it has none.
pub fn ensure_derivation(
    slot: &mut Option<(DerivKey, universe::sym::Derivation)>,
    a: &universe::algebra::Algebra,
    node: usize,
) -> usize {
    if a.run.form.copies > 1 || a.run.form.every.is_some() {
        return 0;
    }
    let key = (a.spec as *const _ as usize, node, a.run.weight.clone());
    // A derivation with numbers worked out at its settings is made again when they change.
    let moved = |d: &universe::sym::Derivation| d.numeric && d.made_at != a.run.params;
    if !matches!(slot, Some((k, d)) if *k == key && !moved(d)) {
        *slot = Some((key, universe::derivation(&a.run, node)));
    }
    slot.as_ref()
        .map_or(0, |(_, d)| universe::algebra::derived::steps(d))
}

/// Where what has been put back together is kept: `UNIVERSE_SAVE`, or the user's data
/// directory; a script without `UNIVERSE_SAVE` keeps nothing.
fn save_path(script: bool) -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("UNIVERSE_SAVE") {
        return Some(p.into());
    }
    if script {
        return None;
    }
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
        })?;
    Some(base.join("universe").join("assembled.txt"))
}

/// `x` moved `by` toward `to`, not past it.
fn approach(x: f32, to: f32, by: f32) -> f32 {
    if x < to {
        (x + by).min(to)
    } else {
        (x - by).max(to)
    }
}

/// Write `text` to `file` whole, its folder made first: written beside it, then moved over
/// it, so a crash while writing leaves the last one whole; what went wrong, with the file.
fn write(file: &std::path::Path, text: &str) -> Result<(), String> {
    let mut beside = file.as_os_str().to_owned();
    beside.push(".new");
    file.parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&beside, text))
        .and_then(|()| std::fs::rename(&beside, file))
        .map_err(|e| {
            let _ = std::fs::remove_file(&beside);
            format!("{}: {e}", file.display())
        })
}

/// The first and last lines of a file the app keeps: one with its first line and not its
/// last was cut short.
const HEAD: &str = "universe kept\n";
const END: &str = "end\n";

/// The lines `text` as kept, between the first and last lines.
fn marked(text: &str) -> String {
    format!("{HEAD}{text}{END}")
}

/// The lines of a kept file written whole, none if it was cut short: one kept by this build
/// has its last line; one kept before files were marked (by c63f84e2) ends its last line and
/// holds a line starting `needs` (its last field's).
fn whole<'a>(text: &'a str, needs: &str) -> Option<&'a str> {
    match text.strip_prefix(HEAD) {
        Some(body) => body
            .strip_suffix(END)
            .filter(|b| b.is_empty() || b.ends_with('\n')),
        None => (text.is_empty() || text.ends_with('\n'))
            .then_some(text)
            .filter(|t| needs.is_empty() || t.lines().any(|l| l.starts_with(needs))),
    }
}

impl App {
    fn new() -> Result<Self, String> {
        let pack = Pack::from_bytes(include_bytes!("../../../content/atlas.pack"))
            .map_err(|e| e.to_string())?;
        let lenses = universe::lenses();
        Ok(Self {
            lenses,
            pack,
            screen: Screen::Way,
            world: None,
            hover: None,
            focus: 0,
            drag: None,
            cursor: None,
            size: [1280., 800.],
            scale: 1.,
            script_scale: None,
            graphics: None,
            words: Words::new(),
            hits: Vec::new(),
            hits_shown: String::new(),
            stage_rect: Rect::new(0., 0., 1., 1.),
            zoom: 1.,
            unfold_to: 0.,
            unfold: 0.,
            step_to: 0.,
            step: 0.,
            step_node: None,
            deriv: None,
            node: None,
            plan: None,
            board: None,
            frame_rect: Rect::new(0., 0., 1., 1.),
            links_rect: Rect::new(0., 0., 0., 0.),
            links_scroll: 0.,
            cam: cam::Cam::HOME,
            cam_to: cam::Cam::HOME,
            cam_idle: cam::IDLE,
            card_idle: cam::IDLE,
            cam_dir: 0.,
            pivot: [0., 0.],
            spots: Vec::new(),
            panning: None,
            last_press: None,
            flying: None,
            clock: 0.,
            now: Instant::now(),
            dirty: true,
            effects: Vec::new(),
            log_hits: false,
            log_labels: false,
            sound: sound::Sound::silent(),
            runs: 0,
            mode: film::Mode::Explore,
            bookmark: None,
            mods: Default::default(),
            event_cursor: None,
            fs_key_done: 0,
            fs_click_done: false,
            picker_key_seen: false,
            was_focused: false,
            fs_wanted: false,
            since_seek: f32::MAX,
            stage_press: None,
            explore_text: None,
            #[cfg(test)]
            warmed: 0,
            assembled: std::collections::BTreeSet::new(),
            save: None,
            view3d: true,
            orbit: [0., 0., 1.],
            turning: None,
            opened_at: 0.,
            grow_from: None,
            solid_shown: false,
            still: false,
            said: say::Said::default(),
            guesses: say::Guesses::new(),
            page: None,
            page_at: 0,
            page_rect: Rect::new(0., 0., 0., 0.),
            back: Vec::new(),
            forward: Vec::new(),
            left: None,
            quantities: Default::default(),
            forms: Default::default(),
            way: way::Way::default(),
            kept: None,
            tried: None,
            place_error: None,
            present: false,
            cuts: Vec::new(),
        })
    }

    /// Read what was put back together before; only keys of lenses that exist count.
    fn load(&mut self, path: Option<std::path::PathBuf>) {
        self.save = path;
        if let Some(text) = self
            .save
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
        {
            // Cut short: nothing is taken as put back together.
            self.assembled = whole(&text, "")
                .unwrap_or_default()
                .lines()
                .map(str::trim)
                .filter(|k| self.lenses.iter().any(|l| l.key == *k))
                .map(str::to_owned)
                .collect();
        }
    }

    /// Keep the place shown beside what is put back together, at most once a second, so the
    /// next start opens on it. Whether it waits for the second to pass.
    fn keep_place(&mut self) -> bool {
        if self.save.is_none() {
            return false;
        }
        // In Explore: the place with its guesses, then every other lens's (so a statement once
        // guessed stays shown). In the movie: Explore's as it was last kept or read, untouched.
        let mut text = if self.is_movie() {
            self.explore_text.clone().unwrap_or_default()
        } else {
            let Some(p) = self.place() else {
                return false;
            };
            let mut text = p.to_text(&self.lenses, &self.pack);
            let here = self.world.as_ref().map(|w| w.lens.key);
            for (q, choice) in self.guesses.iter().filter(|(q, _)| Some(q.0) != here) {
                text.push_str(&say::guess_line(q, *choice));
            }
            self.explore_text = Some(text.clone());
            text
        };
        // Beside it, the movie's own lines: where it is or was left, and the sound.
        text.push_str(&self.film_lines());
        let text = marked(&text);
        // Written already, or tried within the second: not again yet.
        if self.kept.as_ref() == Some(&text) {
            return false;
        }
        if self
            .tried
            .is_some_and(|at| self.now - at < Duration::from_secs(1))
        {
            return true;
        }
        self.tried = Some(self.now);
        self.effects.push(Effect::KeepPlace(text));
        false
    }

    /// Open on the place kept last time; the first time, on the way in with the search.
    fn come_back(&mut self) {
        // No file: the first time. A file that cannot be read is said, then the way in.
        let file = self.save.as_ref().map(|p| p.with_file_name("last.txt"));
        let text = match file.as_ref().map(std::fs::read_to_string) {
            None => String::new(),
            Some(Ok(t)) => t,
            Some(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Some(Err(e)) => {
                let e = format!(
                    "{}: {e}",
                    file.as_ref()
                        .map_or(String::new(), |f| f.display().to_string())
                );
                self.effects.push(Effect::Log(e.clone()));
                self.place_error = Some(e);
                String::new()
            }
        };
        // A file cut short (a crash or a full disk while another build wrote it) is refused
        // whole, and said.
        let text = match whole(&text, "page_at ") {
            Some(t) => t,
            None if text.is_empty() => "",
            None => {
                let e = format!(
                    "{}: cut short, not read",
                    file.as_ref()
                        .map_or(String::new(), |f| f.display().to_string())
                );
                self.effects.push(Effect::Log(e.clone()));
                self.place_error = Some(e);
                ""
            }
        };
        // The movie's lines (its bookmark, the sound) read out; the rest is Explore's.
        let text = self.read_film_lines(text);
        let text = text.as_str();
        self.explore_text = (!text.is_empty()).then(|| text.to_owned());
        self.guesses.extend(
            text.lines()
                .filter_map(|l| say::read_guess(l, &self.lenses)),
        );
        match doors::Place::from_text(text, &self.lenses, &self.pack) {
            Some(p) => {
                self.restore(p, None);
            }
            None => self.open_way(),
        }
    }

    fn keep(&mut self) {
        let text: String = self.assembled.iter().map(|k| format!("{k}\n")).collect();
        self.effects.push(Effect::KeepAssembled(marked(&text)));
    }

    /// Carry out what was asked since the last frame: the one place the app touches what is
    /// outside it.
    fn carry_out(&mut self) {
        for e in std::mem::take(&mut self.effects) {
            match e {
                Effect::Cue(c) => self.sound.cue(c),
                Effect::SeekCue(c) => self.sound.cue_seek(c),
                Effect::Log(line) => eprint!("{line}"),
                Effect::KeepPlace(text) => {
                    let file = self.save.as_ref().map(|p| p.with_file_name("last.txt"));
                    match file.map(|f| write(&f, &text)) {
                        Some(Ok(())) => {
                            self.kept = Some(text);
                            self.place_error = None;
                        }
                        Some(Err(e)) => self.not_kept(e),
                        None => {}
                    }
                }
                Effect::KeepAssembled(text) => {
                    if let Some(Err(e)) = self.save.as_ref().map(|f| write(f, &text)) {
                        self.not_kept(e);
                    }
                }
            }
        }
    }

    /// A file not written: said (a place is tried again a second later).
    fn not_kept(&mut self, e: String) {
        eprintln!("{e}");
        self.place_error = Some(e);
    }

    /// A lens being put back together is done when every ingredient is back and, after a
    /// moment's running, no row of its law is off.
    fn judge_build(&mut self, dt: f32) {
        let Some(w) = &mut self.world else { return };
        let (rows, held, near) = w.rows();
        let all = w
            .build
            .as_ref()
            .is_some_and(|b| b.items.iter().all(|it| w.has(&it.path, it.index)));
        let Some(b) = &mut w.build else { return };
        if w.running {
            b.since += dt;
            b.held = if all && held == rows { b.held + dt } else { 0. };
        }
        // Green in every row for a second; or, for a law judged from few chance events, none
        // red for a while.
        let holds = b.held > 1. || (b.since > 12. && near == rows);
        if !b.done && all && holds {
            b.done = true;
            self.effects.push(Effect::Cue(sound::Cue::On));
            if self.assembled.insert(w.lens.key.to_owned()) {
                self.keep();
            }
            self.dirty = true;
        }
    }

    /// The camera on a scene: its own view, turned by the student; the film turns it slowly.
    pub fn camera(&self, v: &universe::solid::View) -> crate::solid::Camera {
        let [yaw, near] = self.film_camera();
        // Just opened or zoomed to: the camera comes in from farther out.
        let arrive = 1. + 0.9 * (1. - view::ease(self.zoom));
        crate::solid::Camera::orbit(
            v.at,
            v.distance * self.orbit[2] * arrive * near / self.cam.k.clamp(0.05, cam::MOST),
            v.yaw + self.orbit[0] + yaw,
            v.pitch + self.orbit[1],
        )
    }

    /// While the film plays, its camera: a slow turn round the scene and a slow push in, from
    /// when the lens shown opened (turn in radians, a factor on the distance).
    fn film_camera(&self) -> [f32; 2] {
        let Some(m) = self.movie() else {
            return [0., 1.];
        };
        let t = m.cam_time.max(0.);
        [t * 0.12, 1. - 0.12 * (1. - (-t / 6.).exp())]
    }

    /// Turn the camera by `yaw` and `pitch` radians.
    fn turn(&mut self, yaw: f32, pitch: f32) {
        self.orbit[0] += yaw;
        self.orbit[1] = (self.orbit[1] + pitch).clamp(-1.3, 1.0);
        self.dirty = true;
    }

    /// The guess a key makes on the lens shown: (kind, choice) to an action, with the input
    /// or ingredient it is about.
    fn guess_action(&self, (kind, choice): (u8, u8)) -> Option<Action> {
        let w = self.world.as_ref()?;
        let index = match kind {
            2 => 0,
            _ => say::probe(w.lens, &w.values, self.focus)?.0,
        };
        Some(Action::Guess(kind, index, choice))
    }

    /// A new run's number: one for each lens opened and each poke.
    fn new_run(&mut self) -> u64 {
        self.runs += 1;
        self.runs
    }

    pub fn index_of(&self, key: &str) -> Option<usize> {
        self.lenses.iter().position(|l| l.key == key)
    }

    fn act(&mut self, a: Action) {
        self.dirty = true;
        self.left = None;
        // Going anywhere else folds the formulas back into their object, seen from the front.
        if matches!(
            a,
            Action::Open(_)
                | Action::Depth(_)
                | Action::ZoomIn(_)
                | Action::Higher(_)
                | Action::Build
        ) {
            self.unfold_to = 0.;
            self.unfold = 0.;
            self.node = None;
            self.orbit = [0., 0., 1.];
        }
        let cue = match a {
            Action::Open(_) | Action::ZoomIn(_) => Some(sound::Cue::In),
            Action::Depth(_) | Action::Higher(_) | Action::Back => Some(sound::Cue::Out),
            Action::Poke | Action::Pause | Action::Build => Some(sound::Cue::Press),
            Action::PutBack(j) => self.world.as_ref().and_then(|w| {
                let it = w.build.as_ref()?.items.get(j)?;
                Some(if w.has(&it.path, it.index) {
                    sound::Cue::Off
                } else {
                    sound::Cue::On
                })
            }),
            Action::Switch(i) => self
                .world
                .as_ref()
                .and_then(|w| w.switches().1.get(i).copied())
                .map(|on| if on { sound::Cue::Off } else { sound::Cue::On }),
            Action::Topic(_) | Action::Card(_) => Some(sound::Cue::Hover),
            Action::Guess(..) | Action::Close | Action::Present => Some(sound::Cue::Press),
            Action::Quantity(_) | Action::Form | Action::Forward => Some(sound::Cue::In),
            Action::Slider(_) | Action::Stage | Action::Find | Action::Film(_) => None,
        };
        if let Some(c) = cue {
            self.effects.push(Effect::Cue(c));
        }
        match a {
            Action::Open(i) => {
                self.opened_at = self.clock;
                self.grow_from = self
                    .hits
                    .iter()
                    .rev()
                    .find(|(_, a)| matches!(a, Action::Open(j) if *j == i))
                    .map(|(r, _)| *r);
                if let Some(l) = self.lenses.get(i).copied() {
                    let w = World::new(i, l, self.new_run());
                    self.left = self.world.replace(w);
                    self.screen = Screen::Lens;
                    self.focus = 0;
                    self.zoom = 0.;
                    self.page = None;
                    self.links_scroll = 0.;
                    self.home_cam();
                }
            }
            Action::Find => self.open_way(),
            Action::Topic(t) => {
                if t < universe::shelves().len() {
                    self.way.shelf = t;
                    self.way.sel = 0;
                    self.way.query.clear();
                }
            }
            Action::Depth(d) => {
                self.grow_from = None;
                while self.world.as_ref().is_some_and(|w| w.path.len() > d) {
                    self.leave();
                }
                self.cam_to = cam::Cam::HOME;
            }
            Action::ZoomIn(i) => {
                // The part's ring or rung: the frame grows out of it.
                self.grow_from = self
                    .hits
                    .iter()
                    .rev()
                    .find(|(_, a)| *a == Action::ZoomIn(i))
                    .map(|(r, _)| *r);
                self.fly_into(i);
            }
            Action::Higher(i) => {
                self.grow_from = None;
                let Some(here) = self
                    .world
                    .as_ref()
                    .map(|w| w.trail().last().copied().unwrap_or(""))
                else {
                    return;
                };
                let Some(l) = self.lenses.get(i).copied() else {
                    return;
                };
                let w = World::new(i, l, self.new_run());
                self.left = self.world.replace(w);
                self.focus = 0;
                self.page = None;
                self.come_out_of(here);
            }
            Action::Slider(i) => self.focus = i,
            Action::Switch(i) => {
                if let Some(w) = &mut self.world {
                    let path = if w.inside() {
                        w.path.clone()
                    } else {
                        Vec::new()
                    };
                    w.toggle(&path, i);
                    if let Some(b) = &mut w.build {
                        b.since = 0.;
                    }
                }
            }
            Action::Build => {
                self.grow_from = None;
                let Some(index) = self.world.as_ref().map(|w| w.index) else {
                    return;
                };
                if let Some(l) = self.lenses.get(index).copied() {
                    self.world = Some(World::taken_apart(index, l, self.new_run()));
                    self.screen = Screen::Lens;
                    self.focus = 0;
                    self.zoom = 0.;
                    self.home_cam();
                }
            }
            Action::PutBack(j) => {
                if let Some(w) = &mut self.world
                    && let Some(it) = w.build.as_ref().and_then(|b| b.items.get(j)).cloned()
                {
                    w.toggle(&it.path, it.index);
                    if let Some(b) = &mut w.build {
                        b.since = 0.;
                    }
                }
            }
            Action::Poke => {
                let run = self.new_run();
                if let Some(w) = &mut self.world {
                    w.model.poke();
                    w.run = run;
                }
            }
            Action::Pause => {
                if let Some(w) = &mut self.world {
                    w.running = !w.running;
                }
            }
            Action::Stage => {}
            Action::Card(i) => self.card(i),
            Action::Guess(k, i, c) => say::guess(self, k, i, c),
            Action::Quantity(c) => {
                self.page = Some(doors::Page::Quantity(c));
                self.page_at = 0;
            }
            Action::Form => {
                self.page_at = 0;
                self.page = self
                    .world
                    .as_ref()
                    .and_then(|w| w.lens.formula)
                    .map(|f| doors::Page::Form(f.to_owned()));
            }
            Action::Close if self.screen == Screen::Way => self.close_way(),
            Action::Close => self.page = None,
            Action::Back => self.step_history(true),
            Action::Forward => self.step_history(false),
            Action::Present => self.present = !self.present,
            Action::Film(f) => self.film_act(f),
        }
    }

    /// The model shown as its running form, when the lens itself (not a part) is shown flat.
    pub fn formed(&self) -> Option<&universe::algebra::Algebra> {
        self.world
            .as_ref()
            .filter(|w| w.path.is_empty() && !self.solid_shown)
            .and_then(|w| w.model.algebra())
    }

    /// The steps of the picked card's derivation (made when first wanted, and again when the
    /// parts or the settings change); 0 where it has none.
    pub fn derived_steps(&mut self) -> usize {
        let Some(node) = self.node else { return 0 };
        let a = self
            .world
            .as_ref()
            .filter(|w| w.path.is_empty() && !self.solid_shown)
            .and_then(|w| w.model.algebra());
        match a {
            Some(a) => ensure_derivation(&mut self.deriv, a, node),
            None => 0,
        }
    }

    /// The index among the shown model's parts of the lens `key`.
    fn part_of(&self, key: &str) -> Option<usize> {
        let (_, m) = self.world.as_ref()?.shown()?;
        m.parts().iter().position(|(k, _)| *k == key)
    }

    /// The lens formula `i` of the shown form stands for, other than the lens itself.
    fn lens_of_card(&self, i: usize) -> Option<&'static str> {
        let here = self.world.as_ref().map(|w| w.lens.key);
        self.formed()
            .and_then(|a| universe::algebra::glyph::lens_of(&a.run.form, i))
            .filter(|k| Some(*k) != here)
    }

    /// The zoom, inward: on a lens made of a form, the picked formula's card grows (if none
    /// is picked, the card that leads into its first part: the part's own, else one with
    /// no lens of its own; else the last card); grown, it goes to that formula's own lens,
    /// down into it when it is one of the parts (with none, into the first part).
    fn zoom_in(&mut self) {
        if self.formed().is_some() && !self.unfolded() {
            if self.node.is_none() {
                let here = self.world.as_ref().and_then(|w| w.shown());
                self.node = here.and_then(|(key, m)| {
                    let a = m.algebra()?;
                    let cards = match &self.plan {
                        Some((_, p)) => p.cards.clone(),
                        None => universe::algebra::board::plan(a).cards,
                    };
                    first_card(a, key, m, &cards)
                });
            }
            self.unfold_to = if self.node.is_some() { 1. } else { 0. };
            if self.unfolded() {
                return;
            }
        }
        if self.unfolded() {
            // Grown: each step in takes its derivation one step apart, toward its parts.
            let n = self.derived_steps() as f32;
            if self.step_to < n {
                self.step_to = (self.step_to.round() + 1.).min(n);
                return;
            }
            self.step_to = 0.;
            self.step = 0.;
            let to = self.node.and_then(|i| self.lens_of_card(i));
            let part = to.and_then(|k| self.part_of(k));
            let to = to.and_then(|k| self.index_of(k));
            self.unfold_to = 0.;
            self.unfold = 0.;
            self.node = None;
            match (part, to) {
                (Some(k), _) => self.act(Action::ZoomIn(k)),
                (None, Some(i)) => self.act(Action::Open(i)),
                (None, None) => self.act(Action::ZoomIn(0)),
            }
            return;
        }
        self.act(Action::ZoomIn(0));
    }

    /// Whether the picked formula's card is asked to be grown whole.
    pub fn unfolded(&self) -> bool {
        self.unfold_to >= 1.
    }

    /// The camera at rest on the whole picture, nothing grown.
    fn home_cam(&mut self) {
        self.cam = cam::Cam::HOME;
        self.cam_to = cam::Cam::HOME;
        self.cam_dir = 0.;
        self.cam_idle = cam::IDLE;
        self.spots.clear();
    }

    /// The zoom sent smoothly into part `i` of what is shown, about its place.
    fn fly_into(&mut self, i: usize) {
        let n = self
            .world
            .as_ref()
            .and_then(|w| w.shown())
            .map_or(0, |(_, m)| m.parts().len());
        if i >= n {
            return;
        }
        let s = self.stage_rect;
        let at = self
            .spots
            .get(i)
            .copied()
            .flatten()
            .unwrap_or([s.x + s.w / 2., s.y + s.h / 2.]);
        self.pivot = at;
        self.cam_dir = 1.;
        self.cam_idle = 0.;
        let f = (cam::ENTER * 1.25 / self.cam_to.k.max(0.05)).max(1.);
        self.cam_to = self.cam_to.about(s, at, f);
        // The part asked for is the one passed into, even where another's place is nearer.
        self.flying = Some(i);
    }

    /// A double-click at `at`: into the part whose place is there, else twice as near.
    fn fly_to(&mut self, at: [f32; 2]) {
        let s = self.stage_rect;
        let near = self
            .spots
            .iter()
            .enumerate()
            .filter_map(|(i, q)| q.map(|q| (i, (q[0] - at[0]).hypot(q[1] - at[1]))))
            .filter(|(_, d)| *d < 0.08 * s.w)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        match near {
            Some(i) => self.fly_into(i),
            None => {
                self.cam_to = self.cam_to.about(s, at, 2.);
                self.cam_dir = 1.;
                self.cam_idle = 0.;
                self.pivot = at;
                self.flying = None;
            }
        }
    }

    /// Into part `i`, whose place is at `spot` on the screen: its window there, a tenth of
    /// the picture, grows from it.
    fn enter(&mut self, i: usize, spot: [f32; 2]) {
        let Some(w) = &mut self.world else { return };
        if w.shown().is_none_or(|(_, m)| i >= m.parts().len()) {
            return;
        }
        w.path.push(i);
        let s = self.stage_rect;
        let to_spot = self.cam_to.follow(&self.cam, s, spot);
        self.cam = self.cam.into_part(s, spot);
        self.cam_to = self.cam_to.into_part(s, to_spot);
        // It settles again from here: the part grows whole unless the wheel goes on.
        self.cam_idle = 0.;
        self.spots.clear();
        self.flying = None;
        self.node = None;
        self.unfold_to = 0.;
        self.unfold = 0.;
        self.effects.push(Effect::Cue(sound::Cue::In));
        self.dirty = true;
    }

    /// Out of the part shown into what holds it: the holder's picture grows back round the
    /// part's window, which shrinks into its place.
    fn leave(&mut self) {
        let Some(w) = &mut self.world else { return };
        let Some(i) = w.path.pop() else { return };
        let share = w
            .shown()
            .and_then(|(_, m)| {
                if self.view3d && m.solid().is_some() {
                    return Some([0.5, 0.5]);
                }
                m.spots().get(i).copied().flatten()
            })
            .map_or([0.5, 0.5], |p| {
                [p[0] / universe::WIDTH, p[1] / universe::HEIGHT]
            });
        let s = self.stage_rect;
        self.cam = self.cam.out_of_part(s, share);
        self.cam_to = self.cam_to.out_of_part(s, share);
        self.cam_dir = 0.;
        // It settles again from here: the holder comes back whole unless the wheel goes on.
        self.cam_idle = 0.;
        self.spots.clear();
        self.flying = None;
        self.effects.push(Effect::Cue(sound::Cue::Out));
        self.dirty = true;
    }

    /// Shown first as the part `key` inside the lens now open, then out of it: the lens's
    /// picture grows round it.
    fn come_out_of(&mut self, key: &str) {
        let at = self
            .world
            .as_ref()
            .and_then(|w| w.model.parts().iter().position(|(k, _)| *k == key));
        match (at, &mut self.world) {
            (Some(p), Some(w)) => {
                w.path = vec![p];
                let from = if self.cam.k < 1. {
                    self.cam
                } else {
                    cam::Cam::HOME
                };
                self.cam = from;
                self.cam_to = cam::Cam {
                    k: cam::WINDOW * 0.6,
                    off: from.off,
                };
                self.cam_dir = 0.;
                self.cam_idle = 0.;
                self.spots.clear();
            }
            _ => self.home_cam(),
        }
    }

    /// The part whose place on the screen is nearest `p`, within reach and in sight.
    fn part_near(&self, p: [f32; 2]) -> Option<(usize, [f32; 2])> {
        let s = self.frame_rect;
        let reach = cam::REACH * self.stage_rect.w;
        let visible = |q: &[f32; 2]| s.contains((q[0], q[1]));
        if let Some(i) = self.flying {
            return Some((i, self.spots.get(i).copied().flatten().unwrap_or(p)));
        }
        self.spots
            .iter()
            .enumerate()
            .filter_map(|(i, q)| q.filter(visible).map(|q| (i, q)))
            .map(|(i, q)| (i, q, (q[0] - p[0]).hypot(q[1] - p[1])))
            .filter(|(_, _, d)| *d <= reach)
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(i, q, _)| (i, q))
    }

    /// The wheel still for a moment: a part smaller than its place grows whole, or goes on
    /// out when the zoom was going out; the lens smaller than its place comes back, or goes
    /// on out; a magnified picture keeps covering its place.
    fn settle(&mut self) {
        let depth = self.world.as_ref().map_or(0, |w| w.path.len());
        let to = self.cam_to;
        self.cam_to = if to.k >= 1. {
            to.bounded()
        } else if self.cam_dir < 0. && depth > 0 && to.k < 0.6 {
            cam::Cam {
                k: cam::WINDOW * 0.6,
                off: to.off,
            }
        } else if self.cam_dir < 0. && depth == 0 && to.k < 0.75 {
            cam::Cam {
                k: cam::OUT * 0.8,
                off: to.off,
            }
        } else {
            cam::Cam::HOME
        };
    }

    /// The camera a frame on: toward where it is sent; through a part's place into the part,
    /// out of a part into its holder, out of the lens to a coarser one. Whether it moved.
    fn update_cam(&mut self, dt: f32) -> bool {
        if self.screen != Screen::Lens || self.world.is_none() {
            return false;
        }
        let was = self.cam_idle >= cam::IDLE;
        self.cam_idle += dt;
        self.card_idle += dt;
        if !was && self.cam_idle >= cam::IDLE && self.panning.is_none() {
            self.settle();
        }
        let before = self.cam;
        let a = 1. - (-dt * 11.).exp();
        self.cam = self.cam.toward(self.cam_to, a);
        if self.cam.near(&self.cam_to) {
            self.cam = self.cam_to;
        }
        let depth = self.world.as_ref().map_or(0, |w| w.path.len());
        if self.cam_dir > 0. && self.cam.k >= cam::ENTER {
            if let Some((i, spot)) = self.part_near(self.pivot) {
                self.enter(i, spot);
            } else if self.cam_to.k > cam::MOST {
                self.cam_to = self.cam_to.bounded();
            }
        }
        if depth > 0 && self.cam.k <= cam::WINDOW {
            self.leave();
        } else if depth == 0 && self.cam_dir < 0. && self.cam.k <= cam::OUT {
            self.out();
        }
        before != self.cam || !self.cam.near(&self.cam_to)
    }

    /// Out of the lens itself: into the first lens built on it, if there is one.
    fn out(&mut self) {
        let Some(w) = &self.world else { return };
        let here = w.lens.key;
        if let Some(i) = universe::built_on(here)
            .first()
            .and_then(|l| self.index_of(l.key))
        {
            self.go(Action::Higher(i));
        } else {
            self.home_cam();
        }
    }

    /// A click on the object of a lens made of a form: it picks the formula at work there,
    /// lighting its card.
    fn pick_node(&mut self, at: [f32; 2]) {
        // On an ensemble, a member clicked is the one whose formulas the cards show.
        if let Some(m) = self.member_under(at)
            && let Some(a) = self
                .world
                .as_mut()
                .filter(|w| w.path.is_empty())
                .and_then(|w| w.model.algebra_mut())
        {
            a.run.watch(m);
            self.dirty = true;
        }
        if let Some(i) = self.node_under(at) {
            self.node = Some(i);
            self.dirty = true;
        }
    }

    /// The cards of an ensemble moved to the next member (or the last).
    fn next_member(&mut self, on: bool) {
        if let Some(a) = self
            .world
            .as_mut()
            .filter(|w| w.path.is_empty())
            .and_then(|w| w.model.algebra_mut())
        {
            let n = a.run.members();
            if n > 1 {
                let w = a.run.watched();
                a.run.watch(if on { (w + 1) % n } else { (w + n - 1) % n });
                self.dirty = true;
            }
        }
    }

    /// The member of an ensemble drawn at a point of the screen, if one is.
    pub fn member_under(&self, at: [f32; 2]) -> Option<usize> {
        let (board, r) = self.board.as_ref()?;
        let p = view::from_screen(*r, at);
        let a = self.formed()?;
        a.member_at(board.fit.unmap(p), 0.03 / board.fit.k().max(0.1))
    }

    /// The formula at work at a point of the screen on the object of a lens made of a form.
    pub fn node_under(&self, at: [f32; 2]) -> Option<usize> {
        let (board, r) = self.board.as_ref()?;
        let p = view::from_screen(*r, at);
        let a = self.formed()?;
        a.node_at(board.fit.unmap(p), 0.09 / board.fit.k().max(0.1))
    }

    /// A card clicked: picked, and clicked again, grown; grown, again: its own lens.
    fn card(&mut self, i: usize) {
        if self.node == Some(i) {
            self.zoom_in();
        } else {
            self.node = Some(i);
        }
        self.dirty = true;
    }

    /// The picked formula taken away or put back, when it is a part.
    fn take_picked(&mut self) {
        let k = self.formed().and_then(|a| {
            let i = self.node?;
            a.run.form.parts().iter().position(|&p| p == i)
        });
        if let Some(k) = k {
            self.act(Action::Switch(k));
        }
    }

    fn zoom_out(&mut self) {
        if self.step_to > 0. {
            self.step_to = (self.step_to.round() - 1.).max(0.);
            return;
        }
        if self.unfold_to > 0. {
            self.unfold_to = 0.;
            return;
        }
        let Some(w) = &self.world else { return };
        if !w.path.is_empty() {
            // The part shrinks into its place, and its holder comes back round it.
            self.cam_dir = -1.;
            self.cam_idle = 0.;
            self.cam_to = cam::Cam {
                k: cam::WINDOW * 0.6,
                off: self.cam_to.off,
            };
        } else if !universe::built_on(w.lens.key).is_empty() {
            self.cam_dir = -1.;
            self.out();
        }
    }

    fn nudge(&mut self, steps: f64) {
        let i = self.focus;
        if let Some(w) = &mut self.world
            && let (l, values) = w.sliders()
            && let Some(p) = l.params.get(i)
        {
            let v = values.get(i).copied().unwrap_or(p.start());
            let f = p.fraction(v) + steps / 20.;
            let mut next = p.at(f);
            if p.is_whole() && next == v {
                next = p.clamp(v + steps.signum());
            }
            w.set(i, next);
        }
    }

    fn hit(&self, at: [f32; 2]) -> Option<Action> {
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains((at[0], at[1])))
            .map(|(_, a)| *a)
    }

    /// A pointer held on a slider or on the stage moves what it holds.
    fn hold(&mut self, at: [f32; 2]) {
        match self.drag {
            Some(Action::Film(film::FilmAction::Scrub)) => self.scrub_to(at),
            Some(Action::Film(film::FilmAction::StageClick)) => {
                // A press moved past a click's reach turns a picture in three dimensions.
                let moved = self
                    .stage_press
                    .is_some_and(|p| (p[0] - at[0]).abs() + (p[1] - at[1]).abs() > CLICK_REACH);
                if moved && self.solid_shown {
                    if let Some(from) = self.turning {
                        let k = 3. / self.stage_rect.w.max(1.);
                        self.turn(-(at[0] - from[0]) * k, (at[1] - from[1]) * k);
                    }
                    self.turning = Some(at);
                }
            }
            Some(Action::Slider(i)) => {
                let Some(r) = self
                    .hits
                    .iter()
                    .find(|(_, a)| *a == Action::Slider(i))
                    .map(|(r, _)| *r)
                else {
                    return;
                };
                let f =
                    ((at[0] - r.x - view::KNOB) / (r.w - 2. * view::KNOB).max(1.)).clamp(0., 1.);
                if let Some(w) = &mut self.world
                    && let Some(p) = w.sliders().0.params.get(i)
                {
                    let v = p.at(f64::from(f));
                    w.set(i, v);
                }
                self.dirty = true;
            }
            Some(Action::Stage) if self.solid_shown => {
                // In three dimensions the pointer turns the camera.
                if let Some(from) = self.turning {
                    let k = 3. / self.stage_rect.w.max(1.);
                    self.turn(-(at[0] - from[0]) * k, (at[1] - from[1]) * k);
                }
                self.turning = Some(at);
            }
            Some(Action::Stage) if self.panning.is_some() => {
                // Nothing of the model under the press: the picture moves with the pointer.
                if let Some(from) = self.panning {
                    let d = [at[0] - from[0], at[1] - from[1]];
                    self.cam = self.cam.moved(self.stage_rect, d);
                    self.cam_to = self.cam_to.moved(self.stage_rect, d);
                    self.cam_idle = 0.;
                }
                self.panning = Some(at);
                self.dirty = true;
            }
            Some(Action::Stage) => {
                if let Some((i, v)) = self.grab_at(at)
                    && let Some(w) = &mut self.world
                {
                    w.set(i, v);
                }
                self.dirty = true;
            }
            _ => {}
        }
    }

    /// What of the model the point `at` of the screen grabs (a slider and its value), when the
    /// lens itself is shown.
    fn grab_at(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        // On a board, the object is moved into its box: the point back in its picture.
        let (r, fit) = match &self.board {
            Some((b, r)) => (*r, Some(b.fit)),
            None => (self.cam.rect(self.stage_rect), None),
        };
        let p = view::from_screen(r, at);
        let p = fit.map_or(p, |f| f.unmap(p));
        let w = self.world.as_ref().filter(|w| w.path.is_empty())?;
        w.model.grab(p)
    }

    /// The wheel turned `n` notches (more than 0: in) at `at` over a lens's picture: a
    /// formula's card under it grows (grown, the wheel goes on into its own lens); anywhere
    /// else the picture scales about the pointer, and passes into a part or out of it.
    fn wheel(&mut self, at: [f32; 2], n: f32) {
        let going_on = self.card_idle < cam::IDLE && self.unfold_to > 0.;
        let card = match (going_on, self.hit(at)) {
            (true, _) => self.node,
            (false, Some(Action::Card(c))) => Some(c),
            _ => None,
        };
        if let (Some(c), Some(_)) = (card, self.formed()) {
            self.card_idle = 0.;
            // Grown, each notch is a step of its derivation (several notches in one frame,
            // as many steps); past its parts, into the card's own lens.
            let steps = n.abs().round().max(1.);
            if n > 0. && self.node == Some(c) && self.unfold >= 0.99 {
                let most = self.derived_steps() as f32;
                if self.step_to >= most {
                    self.zoom_in();
                } else {
                    self.step_to = (self.step_to.round() + steps).min(most);
                }
            } else if n < 0. && self.node == Some(c) && self.step_to > 0. {
                self.step_to = (self.step_to.round() - steps).max(0.);
            } else {
                if self.node != Some(c) {
                    self.unfold_to = 0.;
                }
                self.node = Some(c);
                self.unfold_to = (self.unfold_to + 0.34 * n).clamp(0., 1.);
            }
            self.dirty = true;
            return;
        }
        if n < 0. && self.step_to > 0. {
            self.zoom_out();
            self.dirty = true;
            return;
        }
        if n < 0. && self.unfold_to > 0. {
            self.unfold_to = (self.unfold_to + 0.34 * n).max(0.);
            self.dirty = true;
            return;
        }
        let s = self.stage_rect;
        let mut to = self.cam_to.about(s, at, 1.25f32.powf(n));
        let starting = self.cam_idle >= cam::IDLE || self.cam_dir != n.signum();
        if starting {
            self.flying = None;
        }
        if self.solid_shown {
            // In three dimensions the camera comes nearer the middle, the picture keeping its
            // frame: the part under the pointer as the wheel starts is the one passed into.
            to.off = [0., 0.];
            if n > 0. && starting {
                self.flying = self.part_near(at).map(|(i, _)| i);
            }
        }
        self.cam_to = to;
        self.cam_dir = n.signum();
        self.cam_idle = 0.;
        self.pivot = at;
        self.dirty = true;
    }

    /// The page's rows moved on by `n` (back where less than 0); kept within them as drawn.
    fn scroll_page(&mut self, n: f32) {
        let steps = n.abs().round().max(1.) as usize;
        self.page_at = if n < 0. {
            self.page_at.saturating_sub(steps)
        } else {
            self.page_at.saturating_add(steps)
        };
        self.dirty = true;
    }

    /// Whether the camera and a growing card have come to rest.
    pub fn settled(&self) -> bool {
        self.zoom >= 1.
            && self.cam == self.cam_to
            && self.unfold == self.unfold_to
            && self.step == self.step_to
    }

    fn input(&mut self, input: &Input) {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        self.picker_key_seen = false;
        // The focus lost: the pointer was let go of with no release the app saw.
        if self.was_focused && !input.focused {
            self.cancel_pointer();
        }
        self.was_focused = input.focused;
        let k = self.scale.max(0.1);
        let cursor = input.cursor.map(|[x, y]| [x / k, y / k]);
        if cursor != self.cursor {
            self.cursor = cursor;
            let h = cursor.and_then(|c| self.hit(c));
            if h != self.hover {
                if h.is_some() {
                    self.effects.push(Effect::Cue(sound::Cue::Hover));
                }
                self.hover = h;
                self.dirty = true;
            }
            if let Some(m) = self.movie_mut() {
                m.wake_chrome();
            }
            if let Some(c) = cursor {
                self.hold(c);
            }
        }
        // The movie has its own keys and presses; nothing of Explore's reaches it.
        if self.is_movie() {
            self.movie_input(input);
            self.fs_key_done = 0;
            self.fs_click_done = false;
            return;
        }
        self.fs_key_done = 0;
        self.fs_click_done = false;
        for click in &input.clicks {
            if click.button != MouseButton::Left {
                continue;
            }
            let at = click.at.map(|[x, y]| [x / k, y / k]);
            if click.down {
                let Some(at) = at else { continue };
                // Two presses close together: a double-click flies to the thing under it.
                let double = self.last_press.is_some_and(|(t, p)| {
                    self.now - t < Duration::from_millis(400)
                        && (p[0] - at[0]).hypot(p[1] - at[1]) < 10.
                });
                self.last_press = Some((self.now, at));
                match self.hit(at) {
                    Some(Action::Stage) if double && !self.solid_shown => self.fly_to(at),
                    Some(a @ (Action::Slider(_) | Action::Stage)) => {
                        if let Action::Slider(i) = a {
                            self.focus = i;
                        }
                        if a == Action::Stage {
                            self.pick_node(at);
                            if !self.solid_shown && self.grab_at(at).is_none() {
                                self.panning = Some(at);
                            }
                        }
                        self.drag = Some(a);
                        self.hold(at);
                    }
                    Some(a) => self.go(a),
                    None => {}
                }
            } else {
                self.drag = None;
                self.turning = None;
                self.panning = None;
            }
        }
        // A press and a move in one frame: what is held follows the pointer to where it is.
        if self.drag.is_some()
            && let Some(c) = self.cursor
        {
            self.hold(c);
        }
        if input.wheel[1] != 0. && self.screen == Screen::Way && !self.way.query.trim().is_empty() {
            self.way_wheel(input.wheel[1]);
        }
        if input.wheel[1] != 0.
            && self.screen == Screen::Lens
            && let Some(c) = self.cursor
        {
            if self.page.is_some() && self.page_rect.contains((c[0], c[1])) {
                // Over a page, the wheel goes through its rows.
                self.scroll_page(-input.wheel[1]);
            } else if self.links_rect.contains((c[0], c[1])) {
                // Over what it is made of, the wheel goes through the list.
                self.links_scroll = (self.links_scroll - input.wheel[1] * 28.).max(0.);
            } else if self.frame_rect.contains((c[0], c[1])) {
                self.wheel(c, input.wheel[1]);
            }
        }
        for stroke in &input.strokes {
            if !matches!(stroke.stroke, window::Stroke::Down | window::Stroke::Repeat) {
                continue;
            }
            self.dirty = true;
            // A key that started the movie leaves the rest of the frame's keys to it.
            if self.is_movie() {
                break;
            }
            // Back and Forward (Alt with an arrow, or the keyboard's own keys), on a lens and
            // on the way in alike.
            let history = match &stroke.key {
                K2::Named(K::BrowserBack) => Some(Action::Back),
                K2::Named(K::BrowserForward) => Some(Action::Forward),
                K2::Named(K::ArrowLeft) if stroke.mods.alt => Some(Action::Back),
                K2::Named(K::ArrowRight) if stroke.mods.alt => Some(Action::Forward),
                _ => None,
            };
            if let Some(a) = history {
                self.act(a);
                continue;
            }
            if self.screen == Screen::Way {
                if stroke.mods.ctrl {
                    self.way_chord(&stroke.key);
                } else {
                    self.way_key(&stroke.key);
                }
                continue;
            }
            let fine = if stroke.mods.shift { 0.2 } else { 1. };
            match &stroke.key {
                K2::Named(K::Escape) if self.page.is_some() => {
                    self.go(Action::Close);
                }
                K2::Named(K::Backspace) => self.act(Action::Back),
                K2::Named(K::Escape) if self.unfolded() => self.unfold_to = 0.,
                K2::Named(K::Escape) => {
                    if let Some(d) = self
                        .world
                        .as_ref()
                        .and_then(|w| w.path.len().checked_sub(1))
                    {
                        self.act(Action::Depth(d));
                    }
                }
                // Home on a lens shows all of it: the lens itself, whole.
                K2::Named(K::Home) => {
                    self.act(Action::Depth(0));
                    self.unfold_to = 0.;
                    self.cam_to = cam::Cam::HOME;
                }
                K2::Named(K::F5) => self.act(Action::Present),
                K2::Character(c) if matches!(c.as_str(), "m" | "M") => {
                    self.sound.muted = !self.sound.muted;
                }
                // The movie from the lens shown.
                K2::Character(c) if matches!(c.as_str(), "t" | "T") => {
                    self.act(Action::Film(film::FilmAction::WatchFromHere));
                }
                // A guess by keys: U, D, S the way a change goes; J, K, L how much (the
                // sizes from the left); Y, N whether taking the first ingredient away breaks it.
                K2::Character(c) if say::guess_key(c.as_str()).is_some() => {
                    if let Some(a) = say::guess_key(c.as_str()).and_then(|k| self.guess_action(k)) {
                        self.act(a);
                    }
                }
                K2::Named(K::ArrowUp) => self.focus = self.focus.saturating_sub(1),
                K2::Named(K::ArrowDown) => {
                    let n = self
                        .world
                        .as_ref()
                        .map_or(0, |w| w.sliders().0.params.len());
                    self.focus = (self.focus + 1).min(n.saturating_sub(1));
                }
                K2::Named(K::ArrowLeft) => self.nudge(-fine),
                K2::Named(K::ArrowRight) => self.nudge(fine),
                K2::Named(K::Space) => self.act(Action::Pause),
                K2::Named(K::Enter) => self.act(Action::Poke),
                K2::Named(K::PageDown) if self.page.is_some() => {
                    self.scroll_page(4.);
                }
                K2::Named(K::PageUp) if self.page.is_some() => {
                    self.scroll_page(-4.);
                }
                K2::Named(K::PageDown) => self.zoom_in(),
                K2::Named(K::PageUp) => self.zoom_out(),
                K2::Named(K::Delete) => self.take_picked(),
                K2::Named(K::Tab) if self.formed().is_some() => {
                    // On a lens made of a form: Tab walks the formulas' cards.
                    let cards: Vec<usize> =
                        self.plan.as_ref().map_or(Vec::new(), |p| p.1.cards.clone());
                    let n = cards.len().max(1);
                    let at = self.node.and_then(|i| cards.iter().position(|c| *c == i));
                    let next = match (at, stroke.mods.shift) {
                        (Some(k), false) => (k + 1) % n,
                        (Some(k), true) => (k + n - 1) % n,
                        (None, _) => 0,
                    };
                    self.node = cards.get(next).copied();
                }
                K2::Character(c) if matches!(c.as_str(), "/" | "o" | "O") => {
                    self.go(Action::Find);
                }
                K2::Character(c) => match c.as_str() {
                    "z" | "Z" | "i" | "I" | "+" | "=" => self.zoom_in(),
                    "x" | "X" | "-" => self.zoom_out(),
                    "p" | "P" => self.act(Action::Poke),
                    "v" | "V" => {
                        self.view3d = !self.view3d;
                        self.orbit = [0., 0., 1.];
                    }
                    // The camera, by keys: Q and E round, R and F up and down, [ and ] nearer and farther.
                    "q" | "Q" => self.turn(0.15, 0.),
                    "e" | "E" => self.turn(-0.15, 0.),
                    "r" | "R" => self.turn(0., 0.1),
                    "f" | "F" => self.turn(0., -0.1),
                    "[" => self.orbit[2] = (self.orbit[2] * 0.9).max(0.4),
                    "]" => self.orbit[2] = (self.orbit[2] / 0.9).min(2.5),
                    // On an ensemble: the next or the last member's formulas on the cards.
                    "," | "<" => self.next_member(false),
                    "." | ">" => self.next_member(true),
                    "b" | "B" => self.act(Action::Build),
                    d if d.len() == 1 && d.chars().all(|c| c.is_ascii_digit()) => {
                        let n: usize = d.parse().unwrap_or(0);
                        let building = self.world.as_ref().is_some_and(|w| w.build.is_some());
                        if n >= 1 && building {
                            self.act(Action::PutBack(n - 1));
                        } else if n >= 1 {
                            self.act(Action::Switch(n - 1));
                        }
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }

    /// The room for the map or a lens: the whole screen (the movie's controls lie over it).
    pub fn room(&self) -> [f32; 2] {
        self.size
    }

    fn status_line(&self) -> String {
        let hover = self.hover.map_or("none".into(), |a| a.name(self));
        let screen = match self.screen {
            Screen::Way => "way",
            Screen::Lens => "lens",
        };
        // On the way in: what is typed, how many it finds, the one picked, the shelf open.
        let listed = self.listed();
        let way = format!(
            "query={} found={} sel={} shelf={}",
            self.way.query.replace(' ', "_"),
            listed.len(),
            listed
                .get(self.way.sel)
                .and_then(|i| self.lenses.get(*i))
                .map_or("none", |l| l.key),
            shelf_key(self.way.shelf)
        );
        let page = match &self.page {
            Some(doors::Page::Quantity(c)) => format!("quantity:{}", quantity_key(&self.pack, *c)),
            Some(doors::Page::Form(f)) => format!("form:{f}"),
            None => "none".into(),
        };
        let line = match &self.world {
            Some(w) => {
                let shown = w.trail().last().copied().unwrap_or("");
                let on: String = w
                    .switches()
                    .1
                    .iter()
                    .map(|o| if *o { '1' } else { '0' })
                    .collect();
                let build = match &w.build {
                    Some(b) => {
                        let back = b
                            .items
                            .iter()
                            .filter(|it| w.has(&it.path, it.index))
                            .count();
                        format!("build={back}/{} done={}", b.items.len(), u8::from(b.done))
                    }
                    None => "build=none".into(),
                };
                format!(
                    "screen={screen} lens={} view={shown} depth={} unfolded={} node={} derive={}/{} running={} switches={on} focus={} hover={hover} tour={} settled={} still={} {build} assembled={} film={} set_on={} values={} page={page} back={} forward={} change={} present={} guessed={} {way}",
                    w.lens.key,
                    w.path.len(),
                    u8::from(self.unfold >= 1.),
                    self.node.map_or("none".into(), |i| i.to_string()),
                    self.step_to,
                    self.deriv
                        .as_ref()
                        .filter(|(k, _)| Some(k.1) == self.node)
                        .map_or(0, |(_, d)| universe::algebra::derived::steps(d)),
                    u8::from(w.running),
                    self.focus,
                    u8::from(self.is_movie()),
                    u8::from(self.settled()),
                    u8::from(self.still),
                    self.assembled.len(),
                    self.movie().map_or(0, |m| m.displayed_cue().shot + 1),
                    w.settable().unwrap_or(w.lens).key,
                    w.values
                        .iter()
                        .map(|v| universe::short(*v))
                        .collect::<Vec<_>>()
                        .join(","),
                    self.back.len(),
                    self.forward.len(),
                    if self.said.working(w, self.focus) {
                        "working"
                    } else if self.said.change(w, self.focus).is_some() {
                        "ready"
                    } else {
                        "none"
                    },
                    u8::from(self.present),
                    self.guesses.keys().filter(|q| q.0 == w.lens.key).count()
                )
            }
            None => format!(
                "screen={screen} hover={hover} tour={} assembled={} still={} {way}",
                u8::from(self.is_movie()),
                self.assembled.len(),
                u8::from(self.still),
            ),
        };
        format!("{line} {}", self.movie_status())
    }

    /// The movie's part of the status line (the same words in Explore, at rest).
    fn movie_status(&self) -> String {
        let muted = u8::from(self.sound.muted);
        let Some(m) = self.movie() else {
            return format!(
                "mode=explore playing=0 paused=0 ended=0 reel=none cue=0.0 beat=none section=none chapter=none speed=1 hold=0 muted={muted} picker=0 chrome=0 seeking=0"
            );
        };
        let cue = m.displayed_cue();
        // A seek still waiting is on a shot whose beats are not made yet: its first, the run.
        let beat = if cue.shot == m.cue.shot {
            m.beats
                .get(cue.beat)
                .map_or("run", |b| b.kind.status_name())
        } else {
            "run"
        };
        let section = m
            .reel
            .section_of(cue.shot)
            .map_or("none".into(), |s| shelf_key(s.shelf));
        let chapter = m
            .reel
            .chapter_of(cue.shot)
            .and_then(|c| universe::Level::ALL.get(c.level))
            .map_or("none", |l| l.name());
        format!(
            "mode=movie playing={} paused={} ended={} reel={} cue={}.{} beat={beat} section={section} chapter={chapter} speed={} hold={} muted={muted} picker={} chrome={} seeking={}",
            u8::from(m.is_playing()),
            u8::from(m.is_paused()),
            u8::from(m.is_ended()),
            m.reel.kind.slug(),
            cue.shot + 1,
            cue.beat + 1,
            speed_text(m.speed),
            u8::from(m.hold),
            u8::from(m.picker.open),
            u8::from(m.chrome_visible()),
            u8::from(m.pending.is_some() || m.scrubbing),
        )
    }

    fn paint(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let k = self.scale;
        let composed = view::compose(self);
        let Some(g) = &mut self.graphics else {
            return Ok(());
        };
        let size = g.surface.size();
        g.sprites.begin(size);
        let screen = Rect::new(0., 0., size[0] as f32, size[1] as f32);
        let px = |r: &Rect| Rect::new(r.x * k, r.y * k, r.w * k, r.h * k);
        g.sprites.shapes(&composed.under, k, screen);
        for (stage, r, clip) in &composed.stages {
            g.sprites.stage_clipped(stage, px(r), px(clip));
        }
        let under = g.sprites.runs();
        for (plot, r) in &composed.plots {
            g.sprites.plot(plot, px(r), k, 1.);
        }
        g.sprites.shapes(&composed.over, k, screen);
        g.sprites.send(&g.gpu);
        let view = crate::atlas_text::page::View::new(
            &self.words.page,
            crate::atlas_text::equation::Rect {
                x: 0.,
                y: 0.,
                width: self.size[0],
                height: self.size[1] + 4000.,
            },
            0.,
        );
        g.text.alpha = 1.;
        g.text.rule = view::INK_LINEAR;
        g.text
            .prepare(&g.gpu.device, &g.gpu.queue, &self.words.page, view, size, k)?;
        let Some(frame) = g.surface.frame(&g.gpu).map_err(|e| e.to_string())? else {
            ctx.retry_later();
            return Ok(());
        };
        let mut enc = g.gpu.device.create_command_encoder(&Default::default());
        // The picture in three dimensions: marched and gathered before the frame's passes.
        let solid_at = composed.solid.as_ref().map(|(solid, r, camera, tint)| {
            let r = px(r);
            let at = [r.x.round(), r.y.round()];
            let wh = [r.w.round().max(1.) as u32, r.h.round().max(1.) as u32];
            let frame = crate::solid::Frame {
                scene: solid.scene,
                data: &solid.data,
                camera: *camera,
                tint: *tint,
            };
            if let Some((sum, n)) = &mut g.timing {
                let mut solid_enc = g.gpu.device.create_command_encoder(&Default::default());
                g.solid.render(&g.gpu, &mut solid_enc, wh, at, &frame);
                let start = Instant::now();
                g.gpu.queue.submit([solid_enc.finish()]);
                let _ = g.gpu.device.poll(wgpu::PollType::wait_indefinitely());
                *sum += start.elapsed().as_secs_f64() * 1000.;
                *n += 1;
                if *n == 60 {
                    eprintln!("solid {}x{}: {:.2} ms a frame (60 frames)", wh[0], wh[1], *sum / 60.);
                    *sum = 0.;
                    *n = 0;
                }
            } else {
                g.solid.render(&g.gpu, &mut enc, wh, at, &frame);
            }
            at
        });
        self.solid_shown = solid_at.is_some();
        if solid_at.is_none() {
            g.solid.reset();
        }
        g.backdrop.draw(
            &g.gpu,
            &mut enc,
            &frame.view,
            &backdrop::Scene {
                size,
                time: self.clock * 0.3,
                pulse: 0.3,
                tint: composed.tint,
                ground: view::GROUND,
                on: true,
            },
        );
        {
            let mut pass = gpu::post::pass(&mut enc, "universe", &frame.view, None);
            g.sprites.draw(&mut pass, 0, under);
            if let Some(at) = solid_at {
                g.solid.composite(&mut pass, at);
                pass.set_viewport(0., 0., size[0] as f32, size[1] as f32, 0., 1.);
            }
            g.sprites.draw(&mut pass, under, usize::MAX);
            pass.set_scissor_rect(0, 0, size[0].max(1), size[1].max(1));
            g.text.draw(&mut pass);
        }
        g.gpu.queue.submit([enc.finish()]);
        frame.present(&g.gpu);
        g.gpu.check()?;
        Ok(())
    }
}

/// How far (logical pixels, across and down) a press may move and still be a click.
const CLICK_REACH: f32 = 6.;

/// The picker's rows in sight at once (its wheel and its keys keep the picked one among them).
const PICKER_ROWS: usize = 10;

/// A speed as the status line and the controls say it: 0.5, 1, 1.5, 2.
fn speed_text(s: f32) -> String {
    if (s - s.round()).abs() < 1e-3 {
        format!("{}", s.round() as i64)
    } else {
        format!("{s}")
    }
}

/// The window fullscreen, or back from it (nothing without a window: a script's run).
fn toggle_fullscreen(ctx: &Ctx) {
    if let Some(w) = ctx.window() {
        let next = if w.fullscreen().is_some() {
            None
        } else {
            Some(window::winit::window::Fullscreen::Borderless(None))
        };
        w.set_fullscreen(next);
    }
}

/// A world just seated at a beat without its ingredient, run on until its law is seen to
/// break (at most `COLD_AWAY_MAX_STEPS` steps over `COLD_AWAY_MAX_SECS` of its time), so a
/// seek straight to it does not show the lens at its first instant: the steps it ran.
fn warm_up(w: &mut World) -> usize {
    let n = film::COLD_AWAY_MAX_STEPS.max(1);
    let dt = universe::Dt::new(f64::from(film::COLD_AWAY_MAX_SECS) / n as f64).unwrap_or_default();
    for k in 0..n {
        let (rows, held, _) = w.rows();
        if rows > 0 && held < rows {
            return k;
        }
        w.model.step(dt);
    }
    n
}

/// The movie: its reel played beat by beat, its seeks, its keys and presses, its picker, and
/// the ways between it and Explore.
impl App {
    pub fn is_movie(&self) -> bool {
        matches!(self.mode, film::Mode::Movie(_))
    }

    pub fn movie(&self) -> Option<&film::Movie> {
        match &self.mode {
            film::Mode::Movie(m) => Some(m.as_ref()),
            film::Mode::Explore => None,
        }
    }

    pub fn movie_mut(&mut self) -> Option<&mut film::Movie> {
        match &mut self.mode {
            film::Mode::Movie(m) => Some(m.as_mut()),
            film::Mode::Explore => None,
        }
    }

    /// Reel `kind` and where lens `lens` is in it; where it is not there, the full reel (which
    /// has every lens) and where it is in that.
    fn reel_with_lens(
        &self,
        kind: film::ReelKind,
        lens: Option<usize>,
    ) -> (film::Reel, Option<usize>) {
        let reel = film::Reel::build(kind, &self.lenses);
        let Some(l) = lens else {
            return (reel, None);
        };
        if let Some(at) = reel.index_of_lens(l) {
            return (reel, Some(at));
        }
        if kind == film::ReelKind::Full {
            return (reel, None);
        }
        let full = film::Reel::build(film::ReelKind::Full, &self.lenses);
        let at = full.index_of_lens(l);
        (full, at)
    }

    /// The movie of reel `kind` from `cue`, playing or paused, its world made new there.
    pub(crate) fn start_movie(&mut self, kind: film::ReelKind, cue: film::Cue, playing: bool) {
        let reel = film::Reel::build(kind, &self.lenses);
        self.start_movie_reel(reel, cue, playing);
    }

    fn start_movie_reel(&mut self, reel: film::Reel, cue: film::Cue, playing: bool) {
        if reel.is_empty() {
            return;
        }
        let mut m = film::Movie::new(reel);
        // A movie started over another keeps its speed and its hold.
        if let Some(old) = self.movie() {
            m.speed = old.speed;
            m.hold = old.hold;
        }
        m.transport = if playing {
            film::Transport::Playing
        } else {
            film::Transport::Paused
        };
        self.mode = film::Mode::Movie(Box::new(m));
        self.page = None;
        self.drag = None;
        self.turning = None;
        self.panning = None;
        self.stage_press = None;
        self.seat_with(cue, false, true);
        self.dirty = true;
    }

    /// Put the world at `cue` of the movie, as it is there however it was reached: the one
    /// place that does. A new shot is a new world (out of the shot before it when it plays on
    /// to one built from it; a clean cut when sought); a beat is its ingredient taken away or
    /// there and its formula lit, set as it should be whatever was set before. `sequential`:
    /// the movie played on to it (else a seek).
    pub(crate) fn seat(&mut self, cue: film::Cue, sequential: bool) {
        self.seat_with(cue, sequential, false);
    }

    /// As `seat`; `fresh`, the world is made new even on the shot it is at (a restart).
    fn seat_with(&mut self, cue: film::Cue, sequential: bool, fresh: bool) {
        let Some(m) = self.movie() else { return };
        let Some(last) = m.reel.len().checked_sub(1) else {
            return;
        };
        let at = cue.shot.min(last);
        let Some(shot) = m.reel.shot(at).copied() else {
            return;
        };
        let playing = m.is_playing();
        let on_it = self
            .world
            .as_ref()
            .is_some_and(|w| w.index == shot.lens && w.build.is_none());
        let new_shot = fresh || !on_it || m.cue.shot != at;
        let Some(lens) = self.lenses.get(shot.lens).copied() else {
            return;
        };
        if new_shot {
            let before = self.world.as_ref().map(|w| w.lens.key);
            let run = self.new_run();
            let mut w = World::new(shot.lens, lens, run);
            w.running = playing;
            self.world = Some(w);
            self.left = None;
            self.screen = Screen::Lens;
            self.page = None;
            self.page_at = 0;
            self.focus = 0;
            self.links_scroll = 0.;
            self.unfold_to = 0.;
            self.unfold = 0.;
            self.step_to = 0.;
            self.step = 0.;
            self.node = None;
            self.orbit = [0., 0., 1.];
            self.grow_from = None;
            self.opened_at = self.clock;
            // Played on to a lens built from the one before: straight out of it. Played on
            // to another: it grows in. Sought: a clean cut.
            let from = before.filter(|k| sequential && shot.linked && lens.built_from.contains(k));
            match from {
                Some(k) => {
                    self.zoom = 1.;
                    self.come_out_of(k);
                }
                None => {
                    self.zoom = if sequential { 0. } else { 1. };
                    self.home_cam();
                }
            }
            if let Some(m) = self.movie_mut() {
                m.shot_elapsed = 0.;
                m.cam_time = 0.;
            }
        }
        let view3d = self.view3d;
        let beats = match (&self.world, new_shot) {
            (Some(w), true) => film::build_beats(lens, w.model.as_ref(), view3d, shot.linked),
            _ => self.movie().map(|m| m.beats.clone()).unwrap_or_default(),
        };
        let beat = cue.beat.min(beats.len().saturating_sub(1));
        let kind = beats.get(beat).map_or(film::BeatKind::Run, |b| b.kind);
        let has_switches = !lens.switches.is_empty();
        // Whether the beat changed the ingredient (a sound for it, a warm-up for it).
        let mut changed = false;
        let mut warmed = None;
        let mut node = None;
        if let Some(w) = &mut self.world {
            match kind {
                film::BeatKind::Run => {
                    if has_switches {
                        w.set_switch(&[], 0, true);
                    }
                }
                film::BeatKind::Formula(n) => {
                    if has_switches {
                        w.set_switch(&[], 0, true);
                    }
                    node = Some(n);
                }
                film::BeatKind::Away(sw) => {
                    changed = w.has(&[], sw);
                    w.set_switch(&[], sw, false);
                    if !sequential && changed {
                        warmed = Some(warm_up(w));
                    }
                    // On a form shown flat, the part taken away lit (its card grey).
                    node = w
                        .model
                        .algebra()
                        .filter(|_| !(view3d && w.model.solid().is_some()))
                        .and_then(|a| a.run.form.parts().first().copied());
                }
                film::BeatKind::Back(sw) => {
                    changed = !w.has(&[], sw);
                    w.set_switch(&[], sw, true);
                }
            }
        }
        self.node = node;
        if let Some(n) = warmed {
            self.note_warm_up(n);
        }
        if sequential && playing && changed {
            match kind {
                film::BeatKind::Away(_) => self.effects.push(Effect::Cue(sound::Cue::Off)),
                film::BeatKind::Back(_) => self.effects.push(Effect::Cue(sound::Cue::On)),
                film::BeatKind::Run | film::BeatKind::Formula(_) => {}
            }
        }
        if let Some(m) = self.movie_mut() {
            m.beats = beats;
            m.cue = film::Cue { shot: at, beat };
            m.beat_elapsed = 0.;
            m.pending = None;
        }
        self.dirty = true;
    }

    /// The steps a cold seek's warm-up ran (kept for the tests).
    #[cfg(test)]
    fn note_warm_up(&mut self, steps: usize) {
        self.warmed = steps;
    }
    #[cfg(not(test))]
    fn note_warm_up(&mut self, _steps: usize) {}

    /// The movie a frame on: a seek waiting comes due, the beat's time runs out and the next
    /// is seated, the chrome and the banner fade. Whether it asks for another frame.
    fn play_movie(&mut self, dt: f32) -> bool {
        let over_chrome = matches!(
            self.hover,
            Some(Action::Film(f)) if f != film::FilmAction::StageClick
        );
        let Some(m) = self.movie_mut() else {
            return false;
        };
        m.chrome_hover = over_chrome;
        if m.is_playing() {
            m.chrome_idle += dt;
        }
        let mut asks = false;
        if let Some((_, left)) = &mut m.banner {
            *left -= dt;
            asks = true;
        }
        if m.banner.as_ref().is_some_and(|(_, left)| *left <= 0.) {
            m.banner = None;
        }
        // A seek waits for the keys or the pointer to be quiet a moment (or the pointer to let
        // go): one world made for a run of presses, not one each.
        let scrubbing = m.scrubbing;
        let due = match &mut m.pending {
            Some(p) if !scrubbing => {
                p.remaining -= dt;
                (p.remaining <= 0.).then_some(p.cue)
            }
            _ => None,
        };
        let pending = m.pending.is_some();
        if let Some(cue) = due {
            self.commit_seek(cue);
            return true;
        }
        let Some(m) = self.movie_mut() else {
            return false;
        };
        if !m.is_playing() || m.picker.open || pending {
            return asks || pending;
        }
        m.cam_time += dt;
        let step = dt * m.speed;
        m.beat_elapsed += step;
        m.shot_elapsed += step;
        let length = m.current_beat().map_or(film::RUNNING, |b| b.duration);
        if m.beat_elapsed < length {
            return true;
        }
        let (cue, beats, shots, hold) = (m.cue, m.beats.len(), m.reel.len(), m.hold);
        if cue.beat + 1 < beats {
            self.seat(
                film::Cue {
                    shot: cue.shot,
                    beat: cue.beat + 1,
                },
                true,
            );
        } else if hold {
            self.seat(
                film::Cue {
                    shot: cue.shot,
                    beat: 0,
                },
                true,
            );
        } else if cue.shot + 1 < shots {
            self.seat(
                film::Cue {
                    shot: cue.shot + 1,
                    beat: 0,
                },
                true,
            );
        } else if let Some(m) = self.movie_mut() {
            // The end: the last lens stays, running.
            m.transport = film::Transport::Ended;
            m.wake_chrome();
        }
        true
    }

    /// A seek carried out now: the world seated at `cue` (a movie at its end is paused there).
    fn commit_seek(&mut self, cue: film::Cue) {
        if let Some(m) = self.movie_mut() {
            m.pending = None;
            if m.is_ended() {
                m.transport = film::Transport::Paused;
            }
            m.wake_chrome();
        }
        self.seat(cue, false);
        let playing = self.movie().is_some_and(film::Movie::is_playing);
        if let Some(w) = &mut self.world {
            w.running = playing;
        }
        self.since_seek = 0.;
        self.effects.push(Effect::SeekCue(sound::Cue::Press));
    }

    /// A seek to `cue`: carried out `now` when no other is waiting and none was a moment ago
    /// (a single tap); else it waits for the presses to be quiet (a key held, taps in a row).
    fn seek(&mut self, cue: film::Cue, now: bool) {
        let quiet = self.since_seek >= film::SEEK_DEBOUNCE;
        let Some(m) = self.movie_mut() else { return };
        let last = m.reel.len().saturating_sub(1);
        let cue = film::Cue {
            shot: cue.shot.min(last),
            beat: cue.beat,
        };
        m.wake_chrome();
        let idle = m.pending.is_none();
        self.dirty = true;
        if now && quiet && idle {
            self.commit_seek(cue);
        } else if let Some(m) = self.movie_mut() {
            m.pending = Some(film::PendingSeek {
                cue,
                remaining: film::SEEK_DEBOUNCE,
            });
        }
    }

    /// The shot shown made new from its start.
    fn restart_shot(&mut self) {
        let Some(shot) = self.movie().map(|m| m.cue.shot) else {
            return;
        };
        // At the end: paused on it again, so Space plays it rather than the reel's start.
        if let Some(m) = self.movie_mut()
            && m.is_ended()
        {
            m.transport = film::Transport::Paused;
        }
        self.seat_with(film::Cue { shot, beat: 0 }, false, true);
        if let Some(m) = self.movie_mut() {
            m.wake_chrome();
        }
        self.since_seek = 0.;
        self.effects.push(Effect::SeekCue(sound::Cue::Press));
    }

    fn next_shot(&mut self, repeat: bool) {
        let Some(m) = self.movie() else { return };
        let c = m.displayed_cue();
        if c.shot + 1 < m.reel.len() {
            self.seek(
                film::Cue {
                    shot: c.shot + 1,
                    beat: 0,
                },
                !repeat,
            );
        }
    }

    /// Back a shot; a moment into the shot shown, back to its start first.
    fn prev_shot(&mut self, repeat: bool) {
        let Some(m) = self.movie() else { return };
        let c = m.displayed_cue();
        let idle = m.pending.is_none();
        if idle && !repeat && (m.shot_elapsed > film::RESTART_THRESHOLD || c.shot == 0) {
            self.restart_shot();
        } else if c.shot > 0 {
            self.seek(
                film::Cue {
                    shot: c.shot - 1,
                    beat: 0,
                },
                !repeat,
            );
        }
    }

    /// The next beat or the last, over into the next shot or the last one's end.
    fn step_beat(&mut self, forward: bool, repeat: bool) {
        // A seek waiting is seated first: its beats are the ones stepped through.
        if let Some(p) = self.movie().and_then(|m| m.pending) {
            self.commit_seek(p.cue);
        }
        let Some(m) = self.movie() else { return };
        let (c, beats, shots) = (m.cue, m.beats.len(), m.reel.len());
        let to = if forward {
            if c.beat + 1 < beats {
                Some(film::Cue {
                    shot: c.shot,
                    beat: c.beat + 1,
                })
            } else if c.shot + 1 < shots {
                return self.seek(
                    film::Cue {
                        shot: c.shot + 1,
                        beat: 0,
                    },
                    !repeat,
                );
            } else {
                None
            }
        } else if c.beat > 0 {
            Some(film::Cue {
                shot: c.shot,
                beat: c.beat - 1,
            })
        } else {
            // The shot before's last beat (its beats are known once it is seated).
            c.shot.checked_sub(1).map(|shot| film::Cue {
                shot,
                beat: usize::MAX,
            })
        };
        if let Some(to) = to {
            self.commit_seek(to);
        }
    }

    /// A key for the next beat or the last: pressed, at once; held, as a held key seeks.
    fn beat_key(&mut self, forward: bool, repeat: bool) {
        match (forward, repeat) {
            (_, true) => self.step_beat(forward, true),
            (false, false) => self.film_act(film::FilmAction::PrevBeat),
            (true, false) => self.film_act(film::FilmAction::NextBeat),
        }
    }

    /// The next section's start; back, the start of this one, or of the one before.
    fn step_section(&mut self, forward: bool, repeat: bool) {
        let Some(m) = self.movie() else { return };
        let c = m.displayed_cue();
        let Some(sec) = m.reel.shot(c.shot).map(|s| s.section) else {
            return;
        };
        let to = if forward {
            Some(sec + 1)
        } else {
            match m.reel.section_start(sec) {
                Some(start) if start < c.shot => Some(sec),
                _ => sec.checked_sub(1),
            }
        };
        let Some((to, shot)) = to.and_then(|t| Some((t, m.reel.section_start(t)?))) else {
            return;
        };
        if repeat {
            self.seek(film::Cue { shot, beat: 0 }, false);
        } else {
            self.film_act(film::FilmAction::SeekSection(to));
        }
    }

    /// To the start of the chapter of level `level` (by its place in `Level::ALL`).
    fn seek_chapter(&mut self, level: usize) {
        if let Some(shot) = self.movie().and_then(|m| m.reel.chapter_start(level)) {
            self.seek(film::Cue { shot, beat: 0 }, true);
        }
    }

    fn set_playing(&mut self, on: bool) {
        if let Some(m) = self.movie_mut() {
            m.transport = if on {
                film::Transport::Playing
            } else {
                film::Transport::Paused
            };
            m.wake_chrome();
        }
        if let Some(w) = &mut self.world {
            w.running = on;
        }
        self.dirty = true;
    }

    /// Play or pause (never out of the movie); at its end, from its start again.
    fn toggle_play(&mut self) {
        let Some(m) = self.movie() else { return };
        if m.is_ended() {
            self.commit_seek(film::Cue { shot: 0, beat: 0 });
            self.set_playing(true);
            return;
        }
        let on = !m.is_playing();
        self.set_playing(on);
        self.effects.push(Effect::Cue(sound::Cue::Press));
    }

    /// Two dimensions or three: the beats made again for what is shown now, the beat seated
    /// kept where the new ones have it.
    fn toggle_view3d(&mut self) {
        self.view3d = !self.view3d;
        self.orbit = [0., 0., 1.];
        self.dirty = true;
        if let Some(p) = self.movie().and_then(|m| m.pending) {
            self.commit_seek(p.cue);
        }
        let (Some(m), Some(w)) = (self.movie(), self.world.as_ref()) else {
            return;
        };
        let cue = m.cue;
        let linked = m.reel.shot(cue.shot).is_some_and(|s| s.linked);
        let beats = film::build_beats(w.lens, w.model.as_ref(), self.view3d, linked);
        let kind = m.beats.get(cue.beat).map(|b| b.kind);
        let beat = kind
            .and_then(|k| beats.iter().position(|b| b.kind == k))
            .unwrap_or(0);
        if let Some(m) = self.movie_mut() {
            m.beats = beats;
        }
        self.seat(
            film::Cue {
                shot: cue.shot,
                beat,
            },
            false,
        );
    }

    /// Another reel, at the lens shown where it has it (else from its start).
    fn set_reel(&mut self, kind: film::ReelKind) {
        if self.movie().is_some_and(|m| m.reel.kind == kind) {
            return;
        }
        let lens = self.world.as_ref().map(|w| w.index);
        let reel = film::Reel::build(kind, &self.lenses);
        let at = lens.and_then(|l| reel.index_of_lens(l));
        let playing = self.movie().is_none_or(film::Movie::is_playing);
        self.start_movie_reel(
            reel,
            film::Cue {
                shot: at.unwrap_or(0),
                beat: 0,
            },
            playing,
        );
    }

    /// The pointer on the scrubber at `at`: the shot under it waits to be seated until the
    /// pointer lets go.
    fn scrub_to(&mut self, at: [f32; 2]) {
        let Some(m) = self.movie_mut() else { return };
        let (Some(r), Some(last)) = (m.scrub_rect, m.reel.len().checked_sub(1)) else {
            return;
        };
        let f = ((at[0] - r.x) / r.w.max(1.)).clamp(0., 1.);
        let shot = ((f * m.reel.len() as f32) as usize).min(last);
        m.scrubbing = true;
        m.wake_chrome();
        if m.pending.is_none() && shot == m.cue.shot {
            return;
        }
        m.pending = Some(film::PendingSeek {
            cue: film::Cue { shot, beat: 0 },
            remaining: film::SEEK_DEBOUNCE,
        });
        self.dirty = true;
    }

    /// Out of the movie into Explore on the very world it shows, the camera where the movie's
    /// turn has it; where the movie was is kept to come back to.
    fn enter_explore(&mut self) {
        if !self.is_movie() {
            return;
        }
        let [yaw, near] = self.film_camera();
        let mark = self.movie().and_then(|m| {
            let shot = m.reel.shot(m.cue.shot)?;
            Some(film::MovieBookmark {
                reel: m.reel.kind,
                lens_key: self.lenses.get(shot.lens)?.key,
                beat: m.cue.beat,
            })
        });
        self.orbit[0] += yaw;
        self.orbit[2] *= near;
        self.bookmark = mark.or(self.bookmark);
        self.mode = film::Mode::Explore;
        self.screen = if self.world.is_some() {
            Screen::Lens
        } else {
            Screen::Way
        };
        self.drag = None;
        self.turning = None;
        self.stage_press = None;
        self.dirty = true;
    }

    /// The movie from the lens shown in Explore (the reel last watched, or the full one when
    /// that has not got it); from the way in, from the reel's start.
    fn watch_from_here(&mut self) {
        let lens = self
            .world
            .as_ref()
            .filter(|_| self.screen == Screen::Lens)
            .map(|w| w.index);
        let kind = self.bookmark.map_or(film::ReelKind::GrandTour, |b| b.reel);
        let (reel, at) = self.reel_with_lens(kind, lens);
        self.start_movie_reel(
            reel,
            film::Cue {
                shot: at.unwrap_or(0),
                beat: 0,
            },
            true,
        );
    }

    /// The movie again where it was left.
    fn resume_film(&mut self) {
        let Some(b) = self.bookmark else {
            self.watch_from_here();
            return;
        };
        let lens = self.index_of(b.lens_key);
        let (reel, at) = self.reel_with_lens(b.reel, lens);
        let beat = if at.is_some() { b.beat } else { 0 };
        self.start_movie_reel(
            reel,
            film::Cue {
                shot: at.unwrap_or(0),
                beat,
            },
            true,
        );
    }

    /// The picker's rows, as lenses (indices into `lenses`): what the search finds, else the
    /// shots of the section picked.
    pub(crate) fn picker_rows(&self) -> Vec<usize> {
        let Some(m) = self.movie() else {
            return Vec::new();
        };
        let q = m.picker.query.trim();
        if !q.is_empty() {
            return picker::search_results(self, q)
                .into_iter()
                .map(|(i, _)| i)
                .collect();
        }
        m.reel
            .sections
            .get(m.picker.section)
            .and_then(|s| m.reel.shots.get(s.shots.clone()))
            .map_or(Vec::new(), |shots| shots.iter().map(|s| s.lens).collect())
    }

    /// The picker open on the section shown (the movie paused while it is; `search`, typing
    /// goes to its search).
    fn open_picker(&mut self, search: bool) {
        if let Some(p) = self.movie().and_then(|m| m.pending) {
            self.commit_seek(p.cue);
        }
        let Some(m) = self.movie_mut() else { return };
        let was = m.is_playing();
        let shot = m.reel.shot(m.cue.shot).copied();
        let section = shot.map_or(0, |s| s.section);
        let level = shot.map_or(0, |s| s.chapter);
        let chapter = m
            .reel
            .chapters
            .iter()
            .position(|c| c.level == level)
            .unwrap_or(0);
        m.picker = film::Picker {
            open: true,
            was_playing: was,
            query: String::new(),
            all: m.picker.all,
            chapter,
            section,
            sel: 0,
            scroll: 0,
            focus_search: search,
        };
        m.wake_chrome();
        if was {
            self.set_playing(false);
        }
        let lens = self.world.as_ref().map(|w| w.index);
        let rows = self.picker_rows();
        let sel = lens
            .and_then(|l| rows.iter().position(|r| *r == l))
            .unwrap_or(0);
        if let Some(m) = self.movie_mut() {
            m.picker.sel = sel;
            m.picker.scroll = sel.saturating_sub(PICKER_ROWS / 2);
        }
        self.dirty = true;
    }

    /// The picker closed; `restore`, the movie plays again if it was playing.
    fn close_picker(&mut self, restore: bool) {
        let Some(m) = self.movie_mut() else { return };
        if !m.picker.open {
            return;
        }
        m.picker.open = false;
        m.picker.focus_search = false;
        m.picker_rect = None;
        m.wake_chrome();
        let resume = restore && m.picker.was_playing;
        if resume {
            self.set_playing(true);
        }
        self.dirty = true;
    }

    /// The picked row moved by `by`, kept in sight.
    fn picker_move(&mut self, by: isize) {
        let n = self.picker_rows().len();
        let Some(m) = self.movie_mut() else { return };
        let p = &mut m.picker;
        let last = n.saturating_sub(1);
        p.sel = if by < 0 {
            p.sel.saturating_sub(by.unsigned_abs())
        } else {
            p.sel.saturating_add(by.unsigned_abs()).min(last)
        };
        if p.sel < p.scroll {
            p.scroll = p.sel;
        } else if p.sel >= p.scroll + PICKER_ROWS {
            p.scroll = p.sel + 1 - PICKER_ROWS;
        }
        self.dirty = true;
    }

    /// The picker on section `section` of the reel (its chapter with it).
    fn picker_section(&mut self, section: usize) {
        let Some(m) = self.movie_mut() else { return };
        let Some(level) = m.reel.sections.get(section).map(|s| s.chapter) else {
            return;
        };
        m.picker.section = section;
        m.picker.chapter = m
            .reel
            .chapters
            .iter()
            .position(|c| c.level == level)
            .unwrap_or(0);
        m.picker.sel = 0;
        m.picker.scroll = 0;
        m.picker.query.clear();
        self.dirty = true;
    }

    /// The picker on chapter `chapter` of the reel (by its place in `Reel::chapters`): its
    /// first section.
    fn picker_chapter(&mut self, chapter: usize) {
        let Some(m) = self.movie() else { return };
        let Some(level) = m.reel.chapters.get(chapter).map(|c| c.level) else {
            return;
        };
        if let Some(s) = m.reel.sections.iter().position(|s| s.chapter == level) {
            self.picker_section(s);
        }
    }

    /// Lens `lens` played: in the reel playing where it has it, else in the full reel.
    fn play_lens(&mut self, lens: usize) {
        self.close_picker(false);
        match self.movie().and_then(|m| m.reel.index_of_lens(lens)) {
            Some(shot) => {
                self.commit_seek(film::Cue { shot, beat: 0 });
                self.set_playing(true);
            }
            None => {
                let kind = self
                    .movie()
                    .map_or(film::ReelKind::GrandTour, |m| m.reel.kind);
                let (reel, at) = self.reel_with_lens(kind, Some(lens));
                self.start_movie_reel(
                    reel,
                    film::Cue {
                        shot: at.unwrap_or(0),
                        beat: 0,
                    },
                    true,
                );
            }
        }
    }

    /// Lens `lens` opened in Explore, the movie kept where it was.
    fn explore_lens(&mut self, lens: usize) {
        self.close_picker(false);
        self.enter_explore();
        self.go(Action::Open(lens));
    }

    /// What a movie's action does (in Explore, only the ways into the movie do anything).
    fn film_act(&mut self, f: film::FilmAction) {
        use film::FilmAction as F;
        self.dirty = true;
        if !self.is_movie() {
            match f {
                F::WatchFromHere => self.watch_from_here(),
                F::ResumeFilm => self.resume_film(),
                _ => {}
            }
            return;
        }
        match f {
            F::TogglePlay | F::StageClick => self.toggle_play(),
            F::PrevShot => self.prev_shot(false),
            F::NextShot => self.next_shot(false),
            F::PrevBeat => self.step_beat(false, false),
            F::NextBeat => self.step_beat(true, false),
            F::PrevSection => self.step_section(false, false),
            F::NextSection => self.step_section(true, false),
            F::SeekShot(i) => self.seek(film::Cue { shot: i, beat: 0 }, true),
            F::SeekBeat(b) => {
                if let Some(p) = self.movie().and_then(|m| m.pending) {
                    self.commit_seek(p.cue);
                }
                if let Some(shot) = self.movie().map(|m| m.cue.shot) {
                    self.commit_seek(film::Cue { shot, beat: b });
                }
            }
            F::SeekSection(s) => {
                if let Some(shot) = self.movie().and_then(|m| m.reel.section_start(s)) {
                    self.seek(film::Cue { shot, beat: 0 }, true);
                }
            }
            F::SeekChapter(c) => self.seek_chapter(c),
            // The scrubber is the pointer's: pressed, dragged and let go (`movie_press`).
            F::Scrub => {}
            F::SetReel(kind) => self.set_reel(kind),
            F::CycleSpeed => {
                if let Some(m) = self.movie_mut() {
                    m.speed = film::Movie::next_speed(m.speed);
                }
            }
            F::ToggleHold => {
                if let Some(m) = self.movie_mut() {
                    m.hold = !m.hold;
                }
            }
            F::ToggleMute => self.sound.muted = !self.sound.muted,
            F::ToggleView3d => self.toggle_view3d(),
            F::ToggleFullscreen => self.fs_wanted = true,
            F::TogglePicker => {
                if self.movie().is_some_and(|m| m.picker.open) {
                    self.close_picker(true);
                } else {
                    self.open_picker(false);
                }
            }
            F::ClosePicker => self.close_picker(true),
            F::PickerChapter(c) => self.picker_chapter(c),
            F::PickerSection(s) => self.picker_section(s),
            F::PickerPlayLens(i) => self.play_lens(i),
            F::PickerExploreLens(i) => self.explore_lens(i),
            F::PickerSearchFocus => {
                if let Some(m) = self.movie_mut() {
                    m.picker.focus_search = true;
                }
            }
            F::Explore => self.enter_explore(),
            F::ResumeFilm | F::WatchFromHere => {}
            F::Replay => {
                if let Some(kind) = self.movie().map(|m| m.reel.kind) {
                    self.start_movie(kind, film::Cue { shot: 0, beat: 0 }, true);
                }
            }
            F::ToggleHelp => {
                if let Some(m) = self.movie_mut() {
                    m.help = !m.help;
                }
            }
        }
    }

    /// The frame's presses, wheel and keys while the movie is on.
    fn movie_input(&mut self, input: &Input) {
        let k = self.scale.max(0.1);
        for click in &input.clicks {
            if click.button != MouseButton::Left {
                continue;
            }
            self.dirty = true;
            if let Some(m) = self.movie_mut() {
                m.wake_chrome();
            }
            let at = click.at.map(|[x, y]| [x / k, y / k]);
            if click.down {
                if let Some(at) = at {
                    self.movie_press(at);
                }
            } else {
                self.movie_release(at);
            }
        }
        // A press and a move in one frame: what is held follows the pointer to where it is.
        if self.drag.is_some()
            && let Some(c) = self.cursor
        {
            self.hold(c);
        }
        if input.wheel[1] != 0. {
            self.movie_wheel(input.wheel[1]);
        }
        for stroke in &input.strokes {
            if !matches!(stroke.stroke, window::Stroke::Down | window::Stroke::Repeat) {
                continue;
            }
            // A key that left the movie leaves the frame's other keys to Explore's next frame.
            let Some(open) = self.movie().map(|m| m.picker.open) else {
                break;
            };
            self.dirty = true;
            if let Some(m) = self.movie_mut() {
                m.wake_chrome();
            }
            if open {
                self.picker_key(stroke);
            } else {
                self.movie_key(stroke);
            }
        }
    }

    fn movie_press(&mut self, at: [f32; 2]) {
        let hit = self.hit(at);
        if let Some(rect) = self
            .movie()
            .and_then(|m| m.picker.open.then_some(m.picker_rect))
        {
            // A press outside the picker closes it, and does nothing else.
            if let Some(r) = rect
                && !r.contains((at[0], at[1]))
            {
                self.close_picker(true);
                return;
            }
            if let Some(Action::Film(f)) = hit {
                self.film_act(f);
            }
            return;
        }
        match hit {
            Some(Action::Film(film::FilmAction::Scrub)) => {
                self.drag = hit;
                self.scrub_to(at);
            }
            // Done already where the window said it (`event`); in a script, at the frame's end.
            Some(Action::Film(film::FilmAction::ToggleFullscreen)) => {
                if !std::mem::take(&mut self.fs_click_done) {
                    self.fs_wanted = true;
                }
            }
            // The stage (or anywhere nothing else is): let go here, play or pause.
            Some(Action::Film(film::FilmAction::StageClick)) | None => {
                self.stage_press = Some(at);
                self.drag = Some(Action::Film(film::FilmAction::StageClick));
                self.turning = None;
            }
            Some(Action::Film(f)) => self.film_act(f),
            Some(_) => {}
        }
    }

    fn movie_release(&mut self, at: Option<[f32; 2]>) {
        match self.drag.take() {
            Some(Action::Film(film::FilmAction::Scrub)) => {
                // Pressed and let go in one frame: where it was let go is the shot.
                if let Some(a) = at {
                    self.scrub_to(a);
                }
                let cue = self.movie_mut().and_then(|m| {
                    m.scrubbing = false;
                    m.pending.map(|p| p.cue)
                });
                if let Some(c) = cue {
                    self.commit_seek(c);
                }
            }
            Some(Action::Film(film::FilmAction::StageClick)) => {
                let click = self
                    .stage_press
                    .zip(at)
                    .is_some_and(|(p, a)| (p[0] - a[0]).abs() + (p[1] - a[1]).abs() <= CLICK_REACH);
                if click {
                    self.toggle_play();
                }
            }
            _ => {}
        }
        self.turning = None;
        self.panning = None;
        self.stage_press = None;
    }

    /// The pointer let go of where the app saw no release (the focus lost): a scrub is
    /// dropped, its seek with it, and nothing stays held.
    fn cancel_pointer(&mut self) {
        if let Some(m) = self.movie_mut()
            && m.scrubbing
        {
            m.scrubbing = false;
            m.pending = None;
        }
        if matches!(self.drag, Some(Action::Film(_))) {
            self.drag = None;
            self.turning = None;
            self.stage_press = None;
        }
    }

    fn movie_wheel(&mut self, n: f32) {
        let open = self.movie().is_some_and(|m| m.picker.open);
        if open {
            let rows = self.picker_rows().len();
            if let Some(m) = self.movie_mut() {
                let steps = n.abs().round().max(1.) as usize;
                let p = &mut m.picker;
                p.scroll = if n > 0. {
                    p.scroll.saturating_sub(steps)
                } else {
                    (p.scroll + steps).min(rows.saturating_sub(PICKER_ROWS))
                };
                // The picked row stays among those in sight (else the picker scrolls back to it).
                let last = (p.scroll + PICKER_ROWS)
                    .saturating_sub(1)
                    .min(rows.saturating_sub(1));
                p.sel = p.sel.clamp(p.scroll.min(last), last);
            }
            self.dirty = true;
        } else if self.solid_shown {
            // Over a picture in three dimensions the wheel brings the camera nearer or farther.
            self.orbit[2] = (self.orbit[2] * 0.9f32.powf(n)).clamp(0.4, 2.5);
            self.dirty = true;
        }
    }

    /// A key in the movie, the picker closed.
    fn movie_key(&mut self, stroke: &window::KeyStroke) {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let down = stroke.stroke == window::Stroke::Down;
        let repeat = !down;
        let mods = stroke.mods;
        if mods.ctrl || mods.alt || mods.logo {
            return;
        }
        let last = self.movie().map_or(0, |m| m.reel.len().saturating_sub(1));
        match &stroke.key {
            K2::Named(K::Space) if down => self.toggle_play(),
            K2::Named(K::ArrowLeft) if mods.shift => self.beat_key(false, repeat),
            K2::Named(K::ArrowRight) if mods.shift => self.beat_key(true, repeat),
            K2::Named(K::ArrowLeft) => self.prev_shot(repeat),
            K2::Named(K::ArrowRight) => self.next_shot(repeat),
            K2::Named(K::PageUp | K::ArrowUp) => self.step_section(false, repeat),
            K2::Named(K::PageDown | K::ArrowDown) => self.step_section(true, repeat),
            K2::Named(K::Home) if down => self.film_act(film::FilmAction::SeekShot(0)),
            K2::Named(K::End) if down => self.film_act(film::FilmAction::SeekShot(last)),
            K2::Named(K::Tab) if down => self.open_picker(false),
            // Escape never leaves the movie: it closes the help, else hides the controls.
            K2::Named(K::Escape) if down => {
                if let Some(m) = self.movie_mut() {
                    if m.help {
                        m.help = false;
                    } else {
                        m.chrome_idle = film::CHROME_HIDE;
                    }
                }
            }
            K2::Character(c) => match c.as_str() {
                " " | "k" | "K" if down => self.toggle_play(),
                "," | "<" => self.beat_key(false, repeat),
                "." | ">" => self.beat_key(true, repeat),
                "[" => self.step_section(false, repeat),
                "]" => self.step_section(true, repeat),
                "0" if down => self.film_act(film::FilmAction::SeekShot(0)),
                d @ ("1" | "2" | "3" | "4" | "5" | "6") if down => {
                    let n: usize = d.parse().unwrap_or(1);
                    self.film_act(film::FilmAction::SeekChapter(n.saturating_sub(1)));
                }
                // Slower and faster, staying at the slowest and the fastest.
                "-" | "_" => {
                    if let Some(m) = self.movie_mut()
                        && film::SPEEDS.first().is_some_and(|s| m.speed > s + 0.01)
                    {
                        m.speed = film::Movie::prev_speed(m.speed);
                    }
                }
                "=" | "+" => {
                    if let Some(m) = self.movie_mut()
                        && film::SPEEDS.last().is_some_and(|s| m.speed < s - 0.01)
                    {
                        m.speed = film::Movie::next_speed(m.speed);
                    }
                }
                "l" | "L" if down => self.film_act(film::FilmAction::ToggleHold),
                "m" | "M" if down => self.sound.muted = !self.sound.muted,
                "v" | "V" if down => self.toggle_view3d(),
                "c" | "C" | "o" | "O" if down => self.open_picker(false),
                "/" if down => self.open_picker(true),
                "e" | "E" if down => self.enter_explore(),
                "h" | "H" | "?" if down => self.film_act(film::FilmAction::ToggleHelp),
                // Done already where the window said it (`event`); in a script, at the frame's end.
                "f" | "F" if down => {
                    if self.fs_key_done > 0 {
                        self.fs_key_done -= 1;
                    } else {
                        self.fs_wanted = true;
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    /// A key while the picker is open: its search, its rows, its sections; never the movie's.
    fn picker_key(&mut self, stroke: &window::KeyStroke) {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let mods = stroke.mods;
        let searching = self
            .movie()
            .is_some_and(|m| !m.picker.query.trim().is_empty());
        let edit = |app: &mut App, f: &dyn Fn(&mut String)| {
            if let Some(m) = app.movie_mut() {
                f(&mut m.picker.query);
                m.picker.focus_search = true;
                m.picker.sel = 0;
                m.picker.scroll = 0;
            }
            app.dirty = true;
        };
        match &stroke.key {
            K2::Named(K::Escape | K::Tab) => self.close_picker(true),
            K2::Named(K::Enter) => {
                let rows = self.picker_rows();
                let Some(lens) = self.movie().and_then(|m| rows.get(m.picker.sel).copied()) else {
                    return;
                };
                if mods.shift {
                    self.explore_lens(lens);
                } else {
                    self.play_lens(lens);
                }
            }
            K2::Named(K::ArrowUp) => self.picker_move(-1),
            K2::Named(K::ArrowDown) => self.picker_move(1),
            K2::Named(K::PageUp) if searching => self.picker_move(-(PICKER_ROWS as isize)),
            K2::Named(K::PageDown) if searching => self.picker_move(PICKER_ROWS as isize),
            K2::Named(K::PageUp | K::PageDown) => {
                let forward = matches!(&stroke.key, K2::Named(K::PageDown));
                let Some(m) = self.movie() else { return };
                let at = m.picker.section;
                let to = if forward {
                    (at + 1).min(m.reel.sections.len().saturating_sub(1))
                } else {
                    at.saturating_sub(1)
                };
                self.picker_section(to);
            }
            K2::Named(K::ArrowLeft | K::ArrowRight) if !searching => {
                let forward = matches!(&stroke.key, K2::Named(K::ArrowRight));
                let Some(m) = self.movie() else { return };
                let at = m.picker.chapter;
                let to = if forward {
                    (at + 1).min(m.reel.chapters.len().saturating_sub(1))
                } else {
                    at.saturating_sub(1)
                };
                self.picker_chapter(to);
            }
            K2::Named(K::Backspace) => edit(self, &|q| {
                q.pop();
            }),
            K2::Character(c) if (mods.ctrl || mods.logo) && c.eq_ignore_ascii_case("a") => {
                edit(self, &|q| q.clear());
            }
            key if !(mods.ctrl || mods.alt || mods.logo) => {
                // What the key typed (a key given with no text, as tests give them: its name).
                let typed: String = if stroke.text.is_empty() {
                    match key {
                        K2::Character(c) => c.to_string(),
                        K2::Named(K::Space) => " ".into(),
                        _ => String::new(),
                    }
                } else {
                    stroke.text.clone()
                };
                let typed: String = typed.chars().filter(|c| !c.is_control()).collect();
                if !typed.is_empty() {
                    edit(self, &|q| q.push_str(&typed));
                }
            }
            _ => {}
        }
    }

    /// The film's own lines of the place kept: where it is (or was left), and the sound.
    fn film_lines(&self) -> String {
        let mark = match self.movie() {
            Some(m) => m.reel.shot(m.cue.shot).and_then(|s| {
                Some(film::MovieBookmark {
                    reel: m.reel.kind,
                    lens_key: self.lenses.get(s.lens)?.key,
                    beat: m.cue.beat,
                })
            }),
            None => self.bookmark,
        };
        let mut text = String::new();
        if let Some(b) = mark {
            let _ = writeln!(text, "film {} {} {}", b.reel.slug(), b.lens_key, b.beat);
        }
        let _ = writeln!(text, "mute {}", u8::from(self.sound.muted));
        text
    }

    /// The film's lines of a kept place read: its bookmark and the sound (a line that is not
    /// one is passed over). The other lines, Explore's own.
    fn read_film_lines(&mut self, text: &str) -> String {
        let mut rest = String::new();
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["film", reel, key, beat] => {
                    let lens = self.lenses.iter().find(|l| l.key == *key).map(|l| l.key);
                    if let (Some(reel), Some(lens_key), Ok(beat)) =
                        (film::ReelKind::from_slug(reel), lens, beat.parse::<usize>())
                    {
                        self.bookmark = Some(film::MovieBookmark {
                            reel,
                            lens_key,
                            beat,
                        });
                    }
                }
                ["mute", on] => self.sound.muted = *on == "1",
                _ => {
                    rest.push_str(line);
                    rest.push('\n');
                }
            }
        }
        rest
    }

    /// The app as launched (`run`): the movie unless Explore or the way in is asked for, at
    /// the place asked, else where the movie was left (on the reel asked, or the one left).
    fn launch(&mut self, o: &LaunchOpts) -> Result<(), String> {
        if o.mute {
            self.sound.muted = true;
        }
        match o.mode {
            LaunchMode::Way => {
                self.open_way();
                return Ok(());
            }
            LaunchMode::Explore => {
                if let Some(i) = o.lens.as_deref().and_then(|k| self.index_of(k)) {
                    self.act(Action::Open(i));
                }
                return Ok(());
            }
            LaunchMode::Movie => {}
        }
        let placed = o.lens.is_some() || o.section.is_some() || o.chapter.is_some();
        let resume = self
            .bookmark
            .filter(|b| !placed && (!o.reel_given || b.reel == o.reel));
        let kind = resume.map_or(o.reel, |b| b.reel);
        let reel = film::Reel::build(kind, &self.lenses);
        let shot = if let Some(key) = &o.lens {
            let i = self
                .index_of(key)
                .ok_or_else(|| format!("--lens {key}: no such lens"))?;
            reel.index_of_lens(i)
                .ok_or_else(|| format!("--lens {key}: not in the {} reel", kind.slug()))?
        } else if let Some(slug) = &o.section {
            reel.section_by_slug(slug)
                .and_then(|s| reel.section_start(s))
                .ok_or_else(|| format!("--section {slug}: not in the {} reel", kind.slug()))?
        } else if let Some(c) = o.chapter {
            reel.chapter_start(c)
                .ok_or_else(|| format!("--chapter {}: not in the {} reel", c + 1, kind.slug()))?
        } else if let Some(b) = resume {
            self.index_of(b.lens_key)
                .and_then(|i| reel.index_of_lens(i))
                .unwrap_or(0)
        } else {
            0
        };
        let beat = o.beat.or_else(|| resume.map(|b| b.beat)).unwrap_or(0);
        self.start_movie_reel(reel, film::Cue { shot, beat }, !o.paused);
        let resumed = resume.is_some();
        if let Some(m) = self.movie_mut() {
            m.speed = o.speed.unwrap_or(1.);
            let label = m.reel.kind.label();
            m.banner = Some((
                if resumed {
                    format!(
                        "{label}: where you left it. Space pauses, C for chapters, E to explore"
                    )
                } else {
                    format!("{label}. Space pauses, C for chapters, E to explore")
                },
                4.,
            ));
        }
        self.fs_wanted = o.fullscreen;
        Ok(())
    }
}

/// What the app opens as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchMode {
    Movie,
    Explore,
    /// Explore, on the way in.
    Way,
}

/// What the command line (or the page's address) asks of the app.
#[derive(Clone, Debug, PartialEq)]
pub struct LaunchOpts {
    pub mode: LaunchMode,
    pub reel: film::ReelKind,
    /// Whether the reel was named (else one the place asked is not in is the full reel).
    pub reel_given: bool,
    /// By its place in `Level::ALL`.
    pub chapter: Option<usize>,
    pub section: Option<String>,
    pub lens: Option<String>,
    pub beat: Option<usize>,
    pub paused: bool,
    pub speed: Option<f32>,
    pub mute: bool,
    pub fullscreen: bool,
    pub scale: Option<f32>,
}

impl Default for LaunchOpts {
    fn default() -> Self {
        Self {
            mode: LaunchMode::Movie,
            reel: film::ReelKind::GrandTour,
            reel_given: false,
            chapter: None,
            section: None,
            lens: None,
            beat: None,
            paused: false,
            speed: None,
            mute: false,
            fullscreen: false,
            scale: None,
        }
    }
}

const LAUNCH_USAGE: &str = "Usage: universe-app [--lenses | --catalogue | --counts | --gate | --proofs | --sliders | --rows [SECONDS]] [--mode movie|explore|way | --explore] [--reel tour|full|3d] [--chapter NAME|1-6] [--section SHELF] [--lens KEY] [--beat N] [--paused] [--speed 0.5|1|1.5|2] [--mute] [--fullscreen] [--script WxH [--scale K]] (each also as key=value, as a page's address gives them)";

/// The app's own arguments: `--flag value`, `--flag=value` or `key=value` (a page's address),
/// and the switches bare (`--paused`, `paused`, `paused=1`). One that is not one, or a value
/// that is not one of its, is an error naming it. `script`: a scripted run (`--scale` is one
/// of its).
pub fn parse_launch_args(args: &[String], script: bool) -> Result<LaunchOpts, String> {
    let mut o = LaunchOpts::default();
    let flags = [
        "mode", "reel", "chapter", "section", "lens", "at", "beat", "speed", "scale",
    ];
    let switches = ["paused", "mute", "explore", "fullscreen"];
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let bare = arg.trim_start_matches('-');
        let (name, given) = match bare.split_once('=') {
            Some((n, v)) => (n, Some(v.to_owned())),
            None => (bare, None),
        };
        let name = name.to_ascii_lowercase();
        let dashed = arg.starts_with("--");
        if !dashed && given.is_none() && !switches.contains(&name.as_str()) {
            return Err(format!("unknown argument {arg:?}\n{LAUNCH_USAGE}"));
        }
        if switches.contains(&name.as_str()) {
            let on = match given.as_deref() {
                None => true,
                Some(v) => match v.to_ascii_lowercase().as_str() {
                    "1" | "true" | "yes" | "on" => true,
                    "0" | "false" | "no" | "off" => false,
                    _ => return Err(format!("{arg}: {name} is 1 or 0, not {v:?}")),
                },
            };
            match name.as_str() {
                "paused" => o.paused = on,
                "mute" => o.mute = on,
                "fullscreen" => o.fullscreen = on,
                _ => {
                    if on {
                        o.mode = LaunchMode::Explore;
                    }
                }
            }
            continue;
        }
        if !flags.contains(&name.as_str()) {
            return Err(format!("unknown argument {arg:?}\n{LAUNCH_USAGE}"));
        }
        let value = match given {
            Some(v) => v,
            None => args
                .next()
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value\n{LAUNCH_USAGE}"))?,
        };
        let bad = |why: &str| format!("{arg} {value:?}: {why}");
        match name.as_str() {
            "mode" => {
                o.mode = match value.to_ascii_lowercase().as_str() {
                    "movie" | "film" => LaunchMode::Movie,
                    "explore" => LaunchMode::Explore,
                    "way" => LaunchMode::Way,
                    _ => return Err(bad("the mode is movie, explore or way")),
                };
            }
            "reel" => {
                let slugs: Vec<&str> = film::ReelKind::ALL.iter().map(|r| r.slug()).collect();
                o.reel = film::ReelKind::from_slug(&value)
                    .ok_or_else(|| bad(&format!("the reel is one of {}", slugs.join(", "))))?;
                o.reel_given = true;
            }
            "chapter" => {
                let by_number = value
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=universe::Level::ALL.len()).contains(n))
                    .map(|n| n - 1);
                let by_name = universe::Level::ALL
                    .iter()
                    .position(|l| l.name().eq_ignore_ascii_case(&value));
                o.chapter = Some(
                    by_number
                        .or(by_name)
                        .ok_or_else(|| bad("a chapter is a science's name or 1 to 6"))?,
                );
            }
            "section" => {
                let known = (0..universe::shelves().len())
                    .any(|t| film::shelf_slug(t).eq_ignore_ascii_case(&value));
                if !known {
                    return Err(bad("no shelf is named so"));
                }
                o.section = Some(value);
            }
            "lens" | "at" => {
                if universe::lens(&value).is_none() {
                    return Err(bad("no lens has that key"));
                }
                o.lens = Some(value);
            }
            "beat" => {
                o.beat = Some(
                    value
                        .parse::<usize>()
                        .map_err(|_| bad("a beat is a whole number from 0"))?,
                );
            }
            "speed" => {
                let s = value
                    .parse::<f32>()
                    .ok()
                    .and_then(|s| film::SPEEDS.iter().copied().find(|k| (k - s).abs() < 0.01))
                    .ok_or_else(|| bad("the speed is 0.5, 1, 1.5 or 2"))?;
                o.speed = Some(s);
            }
            _ => {
                if !script {
                    return Err(format!("{arg} needs --script\n{LAUNCH_USAGE}"));
                }
                o.scale = Some(
                    value
                        .parse::<f32>()
                        .ok()
                        .filter(|k| *k > 0. && k.is_finite())
                        .ok_or_else(|| bad("--scale needs a positive finite number"))?,
                );
            }
        }
    }
    // A place the Grand Tour has not got, its reel not named: the full reel, which has all.
    if !o.reel_given && o.reel == film::ReelKind::GrandTour {
        let in_tour = |key: &str| film::GRAND_TOUR_KEYS.contains(&key);
        let lens_out = o.lens.as_deref().is_some_and(|k| !in_tour(k));
        let section_out = o.section.as_deref().is_some_and(|s| {
            !film::GRAND_TOUR_KEYS.iter().any(|k| {
                universe::lens(k)
                    .is_some_and(|l| film::shelf_slug(universe::shelf(l)).eq_ignore_ascii_case(s))
            })
        });
        let chapter_out = o.chapter.is_some_and(|c| {
            !film::GRAND_TOUR_KEYS.iter().any(|k| {
                universe::lens(k).is_some_and(|l| universe::Level::ALL.get(c) == Some(&l.level))
            })
        });
        if lens_out || section_out || chapter_out {
            o.reel = film::ReelKind::Full;
        }
    }
    Ok(o)
}

impl Game for App {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        let (gpu, surface) = Surface::open(ctx, &Options::flat("Universe"))?;
        let format = surface.format();
        let sprites = sprites::Renderer::new(&gpu, format);
        let backdrop = backdrop::Backdrop::new(&gpu, format);
        let text = crate::atlas_text::draw::Renderer::new(&gpu.device, &gpu.queue, format)?;
        let solid = crate::solid::Renderer::new(
            &gpu,
            format,
            &universe::solid::palette(),
            universe::solid::SCENES,
        );
        let timing = std::env::var_os("UNIVERSE_SOLID_MS").map(|_| (0., 0));
        self.scale = self.script_scale.unwrap_or(ctx.scale() as f32);
        let s = surface.size();
        self.size = [s[0] as f32 / self.scale, s[1] as f32 / self.scale];
        self.graphics = Some(Graphics {
            gpu,
            surface,
            sprites,
            text,
            backdrop,
            solid,
            timing,
        });
        if ctx.window().is_some() {
            self.sound.start();
        }
        Ok(())
    }
    fn resized(&mut self, ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(g) = &mut self.graphics
            && let Err(e) = g.surface.resize(&g.gpu, size)
        {
            eprintln!("{e}");
        }
        self.scale = self.script_scale.unwrap_or(ctx.scale() as f32);
        self.size = [size[0] as f32 / self.scale, size[1] as f32 / self.scale];
        self.dirty = true;
    }
    fn event(&mut self, ctx: &mut Ctx, event: &window::winit::event::WindowEvent) -> bool {
        use window::winit::event::{ElementState, WindowEvent as E};
        use window::winit::keyboard::{Key as K2, NamedKey};
        let live = self.movie().is_some_and(|m| !m.picker.open);
        match event {
            E::ModifiersChanged(m) => self.mods = m.state(),
            E::CursorMoved { position, .. } => {
                self.event_cursor = Some([position.x as f32, position.y as f32]);
            }
            // F, and a press on the fullscreen button, go fullscreen within the event: a
            // browser lets a page do it only while the visitor's gesture is being handled.
            E::Focused(false) => self.cancel_pointer(),
            // A synthetic key (one held as the window got the focus) is no press of the
            // visitor's, as the input itself takes it.
            E::KeyboardInput {
                event: e,
                is_synthetic: false,
                ..
            } if live => {
                let chord = self.mods.control_key() || self.mods.alt_key() || self.mods.super_key();
                let down = e.state == ElementState::Pressed && !e.repeat && !chord;
                let f = matches!(&e.logical_key, K2::Character(c) if c.eq_ignore_ascii_case("f"));
                // A key that will open the picker before this frame's F is read: the F is
                // typed into its search.
                let opens = matches!(&e.logical_key, K2::Named(NamedKey::Tab))
                    || matches!(&e.logical_key, K2::Character(c) if matches!(c.as_str(), "c" | "C" | "o" | "O" | "/"));
                if down && opens {
                    self.picker_key_seen = true;
                } else if down && f && !self.picker_key_seen {
                    toggle_fullscreen(ctx);
                    self.fs_key_done = self.fs_key_done.saturating_add(1);
                }
            }
            E::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } if live => {
                let k = self.scale.max(0.1);
                let on = self
                    .event_cursor
                    .and_then(|[x, y]| self.hit([x / k, y / k]))
                    == Some(Action::Film(film::FilmAction::ToggleFullscreen));
                if on {
                    toggle_fullscreen(ctx);
                    self.fs_click_done = true;
                }
            }
            _ => {}
        }
        true
    }
    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        let again = self.tick(input, dt, ctx.now());
        if std::mem::take(&mut self.fs_wanted) {
            toggle_fullscreen(ctx);
        }
        self.carry_out();
        if again {
            ctx.redraw();
        }
    }
    fn status(&self) -> String {
        self.status_line()
    }
    fn render(&mut self, ctx: &mut Ctx, _: f32) -> Result<(), String> {
        if let Err(e) = self.paint(ctx) {
            eprintln!("{e}");
        }
        // What drawing asked (the places to press, said for scripts) is carried out with it.
        self.carry_out();
        Ok(())
    }
}

impl App {
    /// A frame of `dt` seconds at `now` with its input; whether another is wanted.
    fn tick(&mut self, input: &Input, dt: f32, now: Instant) -> bool {
        self.now = now;
        // While a picture in three dimensions moves, its march follows the frame time; a frame
        // that compiled a scene's shader took that time compiling, not marching.
        if let Some(g) = &mut self.graphics {
            let compiled = g.solid.take_compiled();
            if self.solid_shown && !self.still && !compiled {
                g.solid.pace(dt);
            }
        }
        let scale = self.script_scale.unwrap_or(input.scale as f32);
        if scale != self.scale && input.size[0] > 0 {
            self.scale = scale;
            self.size = [input.size[0] as f32 / scale, input.size[1] as f32 / scale];
            self.dirty = true;
        }
        self.input(input);
        self.since_seek += dt;
        let mut moving = self.play_movie(dt);
        // A derivation's steps belong to their card, grown.
        if self.node != self.step_node || self.unfold_to < 1. {
            self.step_to = 0.;
            if self.node != self.step_node {
                self.step = 0.;
            }
            self.step_node = self.node;
        }
        // A derivation's steps, the formulas unfolding or folding back, a lens's picture growing.
        let eased = [
            approach(self.step, self.step_to, dt / 0.5),
            approach(self.unfold, self.unfold_to, dt / 0.8),
            approach(self.zoom, 1., dt / 0.7),
        ];
        moving |= eased != [self.step, self.unfold, self.zoom];
        [self.step, self.unfold, self.zoom] = eased;
        moving |= self.update_cam(dt);
        if let Some(w) = &mut self.world
            && w.running
            && self.screen == Screen::Lens
        {
            w.model
                .step(universe::Dt::new(f64::from(dt.min(0.1))).unwrap_or_default());
            moving = true;
            // The movie reads its rows as they are; only Explore keeps them for its statements.
            if matches!(self.mode, film::Mode::Explore) {
                self.said.sample(w, self.clock);
            }
        }
        // A place not yet kept asks for frames until it is.
        let waiting = self.keep_place();
        if self.screen == Screen::Lens {
            self.judge_build(dt);
            // The statements are worked out in Explore only: in a browser the work runs where it
            // is asked for, and the movie never waits on it.
            if matches!(self.mode, film::Mode::Explore)
                && let Some(w) = &self.world
                && self.said.run(w, self.focus, dt)
            {
                // Something is being worked out: keep coming back for it.
                self.dirty = true;
            }
        }
        // A picture in three dimensions gathers a few more frames after it last changed.
        let settling =
            self.solid_shown && self.graphics.as_ref().is_some_and(|g| g.solid.settling());
        if moving {
            self.clock += dt;
        }
        self.still = !moving && !settling;
        settling | moving | waiting | std::mem::take(&mut self.dirty)
    }
}

/// The card the zoom grows first on a formed lens `key` (`m` its model, `cards` its board's
/// cards): the one that leads into its first part (the part's own), else one with no lens of
/// its own; else the last card.
fn first_card(
    a: &universe::algebra::Algebra,
    key: &str,
    m: &dyn universe::Model,
    cards: &[usize],
) -> Option<usize> {
    let first = m.parts().first().map(|(k, _)| *k);
    let lens_of =
        |i: usize| universe::algebra::glyph::lens_of(&a.run.form, i).filter(|k| *k != key);
    // A formula of more nodes than a student can read (a sum unrolled over every ring) is not
    // the one the zoom grows first.
    let readable = |i: &usize| a.run.form.below(*i).len() <= READABLE;
    let find = |want: Option<&str>| {
        cards
            .iter()
            .copied()
            .filter(readable)
            .find(|&i| lens_of(i) == want)
    };
    first
        .and_then(|k| find(Some(k)).or_else(|| find(None)))
        .or(cards.iter().copied().rfind(readable))
        .or(cards.last().copied())
}

/// The most nodes a formula the zoom grows first may have.
const READABLE: usize = 300;

/// For the walkthrough of every lens: the lens picked at the start, then each lens's key
/// and how many parts it is made of, in the map's order; "formed" when the zoom unfolds it
/// into its formulas (made of a form and shown flat: a scene in three dimensions does not
/// unfold).
fn list_lenses() {
    let lenses = universe::lenses();
    println!("lenses {}", lenses.len());
    for (i, l) in lenses.iter().enumerate() {
        let m = l.start(i as u64 + 1);
        let parts = m.parts().len();
        // Formed: how many steps the derivation of the card the zoom grows first takes.
        let formed = match m.algebra() {
            Some(a) if m.solid().is_none() => {
                let cards = universe::algebra::board::plan(a).cards;
                let card = first_card(a, l.key, m.as_ref(), &cards);
                let steps = card
                    .filter(|_| a.run.form.copies <= 1 && a.run.form.every.is_none())
                    .map_or(0, |i| {
                        universe::algebra::derived::steps(&universe::derivation(&a.run, i))
                    });
                // Where the zoom goes past the card's derivation: into a part, or into the
                // lens of the card's own operation (another lens, not a part).
                let parts: Vec<&str> = m.parts().iter().map(|(k, _)| *k).collect();
                let into = card
                    .and_then(|i| universe::algebra::glyph::lens_of(&a.run.form, i))
                    .filter(|k| *k != l.key && !parts.contains(k))
                    .unwrap_or("part");
                format!(" formed {steps} {into}")
            }
            _ => String::new(),
        };
        println!(
            "{} {parts} {} {}{formed}",
            l.key,
            l.level.name(),
            l.built_from.join(","),
        );
    }
}

/// For WORLD.md: every lens by level, with what it is built from, counted from the code.
fn catalogue() {
    let lenses = universe::lenses();
    let links: usize = lenses.iter().map(|l| l.built_from.len()).sum();
    println!("{} lenses, {links} built-from links", lenses.len());
    for level in universe::Level::ALL {
        let of: Vec<_> = lenses.iter().filter(|l| l.level == level).collect();
        println!("\n### {} ({})", level.name(), of.len());
        for l in of {
            let shelf = universe::shelves()
                .get(universe::shelf(l))
                .map_or("", |s| s.1);
            let mut line = format!("- **{}** (`{}`, {shelf})", l.title, l.key);
            if l.built_from.is_empty() {
                line.push_str(" — a kernel");
            } else {
                let _ = write!(line, " — built from: {}", l.built_from.join(", "));
            }
            if !l.switches.is_empty() {
                line.push_str("; take away: ");
                for (i, s) in l.switches.iter().enumerate() {
                    if i > 0 {
                        line.push_str(", ");
                    }
                    line.push_str(s.name);
                }
            }
            if let Some(f) = l.formula {
                let _ = write!(line, "; equation: {f}");
            }
            if universe::gate::UNPROVEN.iter().any(|(k, _)| *k == l.key) {
                line.push_str("; link gate: exempt");
            }
            println!("{line}");
        }
    }
}

fn main() -> Result<(), String> {
    universe::install();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["--lenses", ..] => list_lenses(),
        // The counts every report quotes: from the code, and from running the link gate.
        ["--counts", ..] => print!("{}", universe::counts()),
        // Every link the link gate holds, with the switch that proves it.
        ["--proofs", ..] => print!("{}", universe::gate::proofs()),
        // Every row not green after 20 s (or the seconds given) from the start, judged by the
        // gate or not.
        ["--rows", rest @ ..] => {
            let seconds = rest
                .first()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|s| *s > 0. && s.is_finite())
                .unwrap_or(20.);
            print!("{}", universe::gate::rows_off(seconds));
        }
        // Every slider that does not change a row, the plot or the picture clearly.
        ["--sliders", ..] => {
            for (k, n, e) in universe::sliders::unclear() {
                println!(
                    "{k} | {n} | row {:.3} plot {:.3} picture {:.4}",
                    e.row, e.plot, e.picture
                );
            }
        }
        // Every lens the link gate does not hold, with why; or the verdicts of the lenses named.
        ["--gate"] => print!("{}", universe::gate::failures()),
        ["--gate", keys @ ..] => {
            universe::lenses();
            print!("{}", universe::gate::verdicts_of(keys));
        }
        ["--catalogue", ..] => catalogue(),
        _ => return run(),
    }
    Ok(())
}

/// The app in its window (or a script's).
fn run() -> Result<(), String> {
    let mut config = Config::new("Universe");
    config.size = [1280., 800.];
    config.min_size = Some([1024., 680.]);
    config.pace = window::Pace::OnDemand;
    let launch = Launch::from_env(Seeded::No)?;
    // The movie unless Explore is asked for, where the arguments (or the page's address) say.
    let opts = parse_launch_args(&launch.args, launch.script.is_some())?;
    let scale = opts.scale;
    let save = save_path(launch.script.is_some());
    let hits = std::env::var_os("UNIVERSE_HITS").is_some();
    let labels = std::env::var_os("UNIVERSE_LABELS").is_some();
    window::launch(config, &launch, || {
        let mut app = App::new()?;
        app.script_scale = scale;
        app.log_hits = hits;
        app.log_labels = labels;
        app.load(save.clone());
        app.come_back();
        app.launch(&opts)?;
        Ok(app)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every lens can be opened with all its ingredients missing and run, and with each put
    /// back in turn it runs on finite; what is listed can really be reached.
    #[test]
    fn every_lens_can_be_taken_apart_and_put_back_together() {
        // Every lens is run to its end, and every one that fails is named.
        let mut wrong = Vec::new();
        let mut with = 0;
        for (i, l) in universe::lenses().into_iter().enumerate() {
            let mut w = World::taken_apart(i, l, 0);
            let items = w
                .build
                .as_ref()
                .map(|b| b.items.clone())
                .unwrap_or_default();
            with += usize::from(!items.is_empty());
            for it in &items {
                assert!(
                    universe::reaches(w.model.as_ref(), &it.path, universe::Hand::Switch),
                    "{}: {it:?}",
                    l.key
                );
                assert!(!w.has(&it.path, it.index), "{}: {it:?}", l.key);
            }
            let finite = |w: &World| w.model.observables().iter().all(|o| o.value().is_finite());
            for _ in 0..60 {
                w.model.step(universe::dt!(1. / 60.));
            }
            if !finite(&w) {
                wrong.push(format!("{} taken apart", l.key));
            }
            for it in &items {
                w.toggle(&it.path, it.index);
                assert!(w.has(&it.path, it.index));
                for _ in 0..30 {
                    w.model.step(universe::dt!(1. / 60.));
                }
                if !finite(&w) {
                    wrong.push(format!("{} with {} back", l.key, it.name));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(with >= 40, "{with}");
    }

    /// Every scene in three dimensions makes a valid shader of its own, and every lens that has a picture
    /// in three dimensions names a scene there, keeps its data within what the shader reads,
    /// and puts each part's place where its parts are.
    #[test]
    fn every_picture_in_three_dimensions_is_drawable() -> Result<(), String> {
        for i in 0..universe::solid::SCENES.len() {
            let source =
                crate::solid::shader(&universe::solid::palette(), universe::solid::SCENES, i)
                    .ok_or("no scene")?;
            gpu::wgsl::check(&source)?;
        }
        let mut solid = 0;
        for (i, l) in universe::lenses().iter().enumerate() {
            let mut m = l.start(i as u64 + 1);
            for _ in 0..20 {
                m.step(universe::dt!(0.05));
            }
            let Some(s) = m.solid() else { continue };
            solid += 1;
            assert!(
                (s.scene as usize) < universe::solid::SCENES.len(),
                "{}",
                l.key
            );
            assert!(s.data.len() <= crate::solid::DATA, "{}", l.key);
            assert!(s.data.iter().all(|v| v.is_finite()), "{}", l.key);
            assert_eq!(s.spots.len(), m.parts().len(), "{}", l.key);
            let camera =
                crate::solid::Camera::orbit(s.view.at, s.view.distance, s.view.yaw, s.view.pitch);
            for spot in s.spots.iter().flatten() {
                let at = camera.project(*spot, universe::WIDTH / universe::HEIGHT);
                assert!(
                    at.is_some_and(|[x, y]| (0. ..=1.).contains(&x) && (0. ..=1.).contains(&y)),
                    "{}: {at:?}",
                    l.key
                );
            }
        }
        assert!(solid >= 3, "{solid}");
        Ok(())
    }

    /// Every formula a lens names is in the pack (printed here with its plain text and source).
    #[test]
    fn every_formula_a_lens_names_is_in_the_pack() -> Result<(), String> {
        let app = App::new()?;
        for f in &app.pack.formulas {
            let source = app
                .pack
                .passage(f.passage)
                .and_then(|p| app.pack.source(p.source))
                .map_or("", |s| s.title.as_str());
            println!("formula {} | {} | {source}", f.key, f.equation.plain);
        }
        for l in &app.lenses {
            if let Some(k) = l.formula {
                assert!(app.pack.formula_by_key(k).is_some(), "{}: {k}", l.key);
            }
        }
        // And every sourced law of the writer's kit.
        for law in universe::phys::law::LAWS {
            assert!(
                app.pack.formula_by_key(law.key).is_some(),
                "kit law {}",
                law.key
            );
        }
        // The spine of physics, with the laws each concept still needs pinned.
        let pinned = |k: &str| app.pack.formula_by_key(k).is_some();
        println!("{}", universe::phys::spine::table(pinned));
        Ok(())
    }

    /// Every letter of every lens's pinned equation is named on its law card: by a slider,
    /// by the equations' letters (`universe::letters`), by the source, or by a formula card.
    #[test]
    fn every_letter_of_every_pinned_equation_is_named() -> Result<(), String> {
        let app = App::new()?;
        let mut seen = 0;
        let mut unnamed = Vec::new();
        for (i, l) in app.lenses.iter().enumerate() {
            let Some(f) = l.formula.and_then(|k| app.pack.formula_by_key(k)) else {
                continue;
            };
            let w = World::new(i, l, 0);
            for (letter, name) in view::letters(&app.pack, &w, f) {
                if name.is_none() {
                    unnamed.push(format!("{}: {letter} in {}", l.key, f.key));
                }
                seen += 1;
            }
        }
        assert!(unnamed.is_empty(), "{}", unnamed.join("\n"));
        assert!(seen > 300, "{seen}");
        Ok(())
    }

    /// Item 7 of the review: a quantity's page finds a lens's slider as its law card does (one
    /// rule, the form's name for a slider included), so "no slider sets it there" is never
    /// said of a slider the card joins to the letter; and the sliders that set a pinned letter
    /// of their law are written with it.
    #[test]
    fn a_page_finds_each_slider_as_the_law_card_does() -> Result<(), String> {
        let app = App::new()?;
        let mut ids: Vec<u32> = app
            .pack
            .formulas
            .iter()
            .flat_map(|f| f.symbols.iter().map(|s| s.concept.0))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        let mut wrong = Vec::new();
        let mut rows = 0;
        for c in ids {
            let occ = universe::relate::quantity_occurrences(&app.pack, atlas_format::ConceptId(c));
            for o in occ {
                for (l, slider) in &o.lenses {
                    let i = app.index_of(l.key).ok_or("no lens")?;
                    let w = World::new(i, l, 0);
                    // The card's own rule: the slider written alike, unless the law's letter
                    // means another thing ([`universe::letters::slider`]).
                    let syms: Vec<&str> = (0..l.params.len())
                        .map(|k| view::param_symbol(&w, l, k))
                        .collect();
                    let card = universe::letters::slider(&syms, &o.formula, &o.letter);
                    rows += 1;
                    if card != *slider {
                        wrong.push(format!(
                            "{} in {}: page {slider:?}, card {card:?}",
                            o.letter, l.key
                        ));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        assert!(rows >= 30, "{rows}");
        // The sliders that set a letter of their law, each written with it.
        for (key, slider, letter) in [
            ("gas-speeds", 0, "T"),
            ("settling", 0, "T"),
            ("inhibition", 0, "a"),
            ("bond-vibration", 2, "k"),
            ("quantum-angular-momentum", 1, "m"),
        ] {
            let i = app.index_of(key).ok_or(key)?;
            let l = app.lenses.get(i).copied().ok_or(key)?;
            let w = World::new(i, l, 0);
            assert_eq!(view::param_symbol(&w, l, slider), letter, "{key}");
        }
        Ok(())
    }

    /// An ingredient toggled on a part that is not there changes nothing and keeps nothing (it
    /// was kept as an empty entry, saved, and a new run started for it); taken away and put
    /// back, the lens's own is kept as it was before: every ingredient there, no entry.
    #[test]
    fn a_toggle_keeps_nothing_where_nothing_changed() -> Result<(), String> {
        let app = App::new()?;
        let i = app.index_of("galvanic-cell").ok_or("no galvanic cell")?;
        let l = app.lenses.get(i).copied().ok_or("no lens")?;
        let mut w = World::new(i, l, 0);
        w.toggle(&[7], 0);
        assert!(w.inner.is_empty(), "{:?}", w.inner);
        w.toggle(&[], 0);
        assert!(!w.has(&[], 0));
        w.toggle(&[], 0);
        assert!(w.has(&[], 0) && w.inner.is_empty(), "{:?}", w.inner);
        // A switch past the lens's own, or on a lens with none, changes nothing: no entry.
        w.toggle(&[], l.switches.len());
        assert!(w.inner.is_empty(), "{:?}", w.inner);
        let i = app
            .lenses
            .iter()
            .position(|l| l.switches.is_empty())
            .ok_or("no lens without switches")?;
        let l = app.lenses.get(i).copied().ok_or("no lens")?;
        let mut w = World::new(i, l, 0);
        w.toggle(&[], 0);
        assert!(w.inner.is_empty(), "{}: {:?}", l.key, w.inner);
        Ok(())
    }

    /// A part's switch its holder gives no hand on changes nothing, so nothing is kept: no
    /// entry, and the switch is not shown taken away (round 2, opus's first nit).
    #[test]
    fn a_switch_a_holder_refuses_keeps_nothing() -> Result<(), String> {
        let app = App::new()?;
        let mut tried = 0;
        for (i, l) in app.lenses.iter().enumerate() {
            let w = World::new(i, l, 0);
            let refused: Vec<usize> = (0..w.model.parts().len())
                .filter(|&at| {
                    !universe::reaches(w.model.as_ref(), &[at], universe::Hand::Switch)
                        && w.part_lens(&[at]).is_some_and(|p| !p.switches.is_empty())
                })
                .collect();
            for at in refused {
                let mut w = World::new(i, l, 0);
                w.toggle(&[at], 0);
                assert!(w.inner.is_empty(), "{} part {at}: {:?}", l.key, w.inner);
                tried += 1;
            }
        }
        assert!(tried > 0, "no part's switch is refused by its holder");
        Ok(())
    }

    /// A kept guess is read only as a question the screen asks and an answer it offers: a way
    /// or a size of three, a breaks of two; anything else in the file is not a guess.
    #[test]
    fn a_kept_guess_is_one_the_screen_offers() -> Result<(), String> {
        let app = App::new()?;
        let read = |line: &str| say::read_guess(line, &app.lenses).is_some();
        assert!(read("guess pendulum 0 0 2") && read("guess pendulum 2 0 1"));
        assert!(!read("guess pendulum 2 0 2") && !read("guess pendulum 3 0 0"));
        // Nor is one kept when made: a guess the screen does not offer keeps nothing.
        let mut app = app;
        let pendulum = app.index_of("pendulum").ok_or("no pendulum")?;
        app.act(Action::Open(pendulum));
        app.act(Action::Guess(2, 0, 2));
        app.act(Action::Guess(3, 0, 0));
        assert!(app.guesses.is_empty(), "{:?}", app.guesses);
        Ok(())
    }

    /// A change asked ("changes when") starts where its slider stands, the others held as they
    /// are: never at another setting of it (Nernst's K⁺ outside at 5 mM was asked 4 → 40).
    #[test]
    fn a_change_starts_where_its_slider_stands() -> Result<(), String> {
        let app = App::new()?;
        let mut elsewhere = Vec::new();
        for l in &app.lenses {
            let values = l.defaults();
            for focus in 0..l.params.len() {
                let Some((i, f)) = say::probe(l, &values, focus) else {
                    continue;
                };
                let from = universe::relate::settings(l, &values, i, f).map(|s| s.0);
                if from != values.get(i).copied() {
                    elsewhere.push(format!(
                        "{} {i} ×{f}: {from:?} at {:?}",
                        l.key,
                        values.get(i)
                    ));
                }
            }
        }
        assert!(elsewhere.is_empty(), "{}", elsewhere.join("\n"));
        Ok(())
    }

    /// "Made of" says how many it does not show only of what does not fit as it is drawn:
    /// network walk's four (three chips and a line of two rows) fit whole at 1280x800.
    #[test]
    fn made_of_shows_what_fits_as_it_is_drawn() -> Result<(), String> {
        let mut app = App::new()?;
        app.size = [1280., 800.];
        let i = app.index_of("network-walk").ok_or("no network walk")?;
        app.act(Action::Open(i));
        worked_out(&mut app, |said, w, _| said.foundations(w.lens).is_some())?;
        let _ = view::compose(&mut app);
        let r = app.links_rect;
        let said: Vec<&str> = app
            .words
            .boxes
            .iter()
            .filter(|(b, _)| r.contains((b[0], b[1])))
            .map(|(_, t)| t.as_str())
            .collect();
        assert!(!said.iter().any(|t| t.contains("more")), "{said:?}");
        assert!(said.iter().any(|t| t.contains("runs on")), "{said:?}");
        Ok(())
    }

    /// On every board, each card's heading ends before its chart as it is drawn (network
    /// walk's "at 1 = mean of (…)" ran under it).
    #[test]
    fn every_card_heading_ends_before_its_chart() -> Result<(), String> {
        use universe::algebra::board::{Look, heading};
        let mut app = App::new()?;
        app.size = [1280., 800.];
        let (mut under, mut seen) = (Vec::new(), 0);
        for i in 0..app.lenses.len() {
            app.act(Action::Open(i));
            app.board = None;
            let _ = view::compose(&mut app);
            let (Some((b, r)), Some(w)) = (app.board.as_ref(), app.world.as_ref()) else {
                continue;
            };
            let Some(a) = w.model.algebra() else {
                continue;
            };
            for c in b.cards.iter().filter(|c| c.look == Look::Card) {
                let head = heading(&a.run.form, c);
                let x = |u: f32| r.x + u * r.h;
                let (left, chart) = (x(c.min[0]), x(c.max[0] - 53. / b.px));
                let boxes = app.words.boxes.iter();
                for (bx, _) in boxes.filter(|(bx, t)| *t == head && (bx[0] - left).abs() < 12.) {
                    seen += 1;
                    if bx[0] + bx[2] > chart + 1. {
                        under.push(format!(
                            "{}: {head:?} to {:.0}, chart at {chart:.0}",
                            w.lens.key,
                            bx[0] + bx[2]
                        ));
                    }
                }
            }
        }
        assert!(under.is_empty(), "{}", under.join("\n"));
        assert!(seen > 100, "{seen}");
        Ok(())
    }

    /// On every board the object's box holds each of its picture's labels, so none is left
    /// out for lying past it (negatives' "below zero" and where it stands were).
    #[test]
    fn every_board_label_lies_in_the_objects_box() -> Result<(), String> {
        let mut app = App::new()?;
        app.size = [1280., 800.];
        let (mut out, mut seen) = (Vec::new(), 0);
        for i in 0..app.lenses.len() {
            app.act(Action::Open(i));
            app.view3d = false;
            app.board = None;
            // Opened: the picture grown to its place.
            app.zoom = 1.;
            let _ = view::compose(&mut app);
            let (Some((b, _)), Some(w)) = (app.board.as_ref(), app.world.as_ref()) else {
                continue;
            };
            let mut st = universe::Stage::default();
            w.model.draw(&mut st);
            let (lo, hi) = b.fit.to;
            for t in &st.tags {
                seen += 1;
                let at = b.fit.map(t.at);
                if at[0] < lo[0] - 0.02
                    || at[0] > hi[0] + 0.02
                    || at[1] < lo[1]
                    || at[1] > hi[1] + 0.02
                {
                    out.push(format!("{}: {:?}", w.lens.key, t.text));
                }
            }
        }
        assert!(out.is_empty(), "{}", out.join("\n"));
        assert!(seen > 50, "{seen}");
        Ok(())
    }

    /// In three dimensions every flat caption is written somewhere in the picture, never left
    /// out for want of a free place (hardy-weinberg's fourth, selection's "did not breed").
    #[test]
    fn every_flat_caption_in_3d_is_written() -> Result<(), String> {
        let mut app = App::new()?;
        app.size = [1280., 800.];
        let (mut lost, mut seen) = (Vec::new(), 0);
        for i in 0..app.lenses.len() {
            app.act(Action::Open(i));
            app.view3d = true;
            // A second of the run, so its captions are those a student sees.
            for _ in 0..60 {
                if let Some(w) = app.world.as_mut() {
                    w.model.step(universe::dt!(1. / 60.));
                }
            }
            let c = view::compose(&mut app);
            let Some((solid, ..)) = c.solid else {
                continue;
            };
            for t in &solid.flat.tags {
                seen += 1;
                if !app.words.boxes.iter().any(|(_, s)| *s == t.text) {
                    lost.push(format!("{}: {:?}", app.lenses[i].key, t.text));
                }
            }
        }
        assert!(lost.is_empty(), "{}", lost.join("\n"));
        assert!(seen > 20, "{seen}");
        Ok(())
    }

    /// No slider says its letter twice: the words beside its letter never begin with that
    /// letter again (Taylor's "x₀ x₀").
    #[test]
    fn no_slider_says_its_letter_twice() -> Result<(), String> {
        let app = App::new()?;
        let mut twice = Vec::new();
        for (i, l) in app.lenses.iter().enumerate() {
            let w = World::new(i, l, 0);
            for (k, p) in l.params.iter().enumerate() {
                let sym = view::param_symbol(&w, l, k);
                let name = view::slider_name(sym, p);
                let first = name.split_whitespace().next().unwrap_or("");
                if !sym.is_empty() && universe::letters::same(first, sym) {
                    twice.push(format!("{}: {sym} {name}", l.key));
                }
            }
        }
        assert!(twice.is_empty(), "{}", twice.join("\n"));
        Ok(())
    }

    /// Item 3 of the review: the guesses are part of a place (Back to a place left before a
    /// guess hides the statement again), and a change's guess is of its whole question (another
    /// setting held asks again).
    #[test]
    fn a_guess_belongs_to_its_place_and_its_question() -> Result<(), String> {
        let mut app = App::new()?;
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        let cell = app.index_of("galvanic-cell").ok_or("no cell")?;
        // The statements hidden, once the change is worked out.
        let hidden = |app: &mut App| {
            let _ = worked_out(app, |said, w, focus| !said.working(w, focus));
            let _ = view::compose(app);
            app.words
                .boxes
                .iter()
                .filter(|(_, t)| t.contains("predict first"))
                .count()
        };
        app.act(Action::Open(nernst));
        app.focus = 1;
        let unguessed = hidden(&mut app);
        assert_eq!(unguessed, 2, "both statements wait for a guess");
        app.go(Action::Quantity(12));
        app.go(Action::Open(cell));
        app.go(Action::Open(nernst));
        app.focus = 1;
        // Guessed here: rises, then how much; and whether taking the first away breaks it.
        app.act(Action::Guess(0, 1, 0));
        app.act(Action::Guess(2, 0, 1));
        assert_eq!(hidden(&mut app), 1);
        app.act(Action::Back);
        app.act(Action::Back);
        app.act(Action::Close);
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(nernst));
        assert_eq!(
            hidden(&mut app),
            unguessed,
            "a place left before the guesses"
        );
        // Guessed again; another setting held is another question.
        app.act(Action::Guess(0, 1, 0));
        app.act(Action::Guess(1, 1, 0));
        assert_eq!(hidden(&mut app), 1);
        if let Some(w) = &mut app.world {
            w.set(0, 100.);
        }
        assert_eq!(hidden(&mut app), 1 + 1, "a guess of the settings before");
        Ok(())
    }

    /// Item 2 of the review: the way in is a place: Back from a lens opened from a search
    /// returns to that search, as typed and picked, and Forward to the lens again; by the
    /// keys and by a press.
    #[test]
    fn back_returns_to_the_search_that_opened_a_lens() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let mut app = App::new()?;
        assert!(app.screen == Screen::Way && app.world.is_none());
        for c in "4C".chars() {
            app.way_key(&K2::Character(c.to_string().into()));
        }
        app.way_key(&K2::Named(K::ArrowDown));
        let picked = app.listed().get(1).copied().ok_or("no second result")?;
        app.way_key(&K2::Named(K::Enter));
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(picked));
        app.act(Action::Back);
        assert!(app.screen == Screen::Way, "back on the search");
        assert_eq!((app.way.query.as_str(), app.way.sel), ("4C", 1));
        app.act(Action::Forward);
        assert!(app.screen == Screen::Lens);
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(picked));
        // From a lens: Find, a name, a press on its result; Back to the search, then the lens.
        app.go(Action::Find);
        for c in "michaelis".chars() {
            app.way_key(&K2::Character(c.to_string().into()));
        }
        let enzyme = app.index_of("enzyme").ok_or("no enzyme")?;
        app.go(Action::Open(enzyme));
        app.act(Action::Back);
        assert!(app.screen == Screen::Way);
        assert_eq!(app.way.query, "michaelis");
        app.act(Action::Back);
        assert!(app.screen == Screen::Lens);
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(picked));
        Ok(())
    }

    /// Item 1 of the review: Back and Forward return to the run left, as it was (its state,
    /// its plot, paused), not a new run at the same settings.
    #[test]
    fn back_returns_the_run_left_not_a_new_one() -> Result<(), String> {
        let mut app = App::new()?;
        let decay = app.index_of("radioactive-decay").ok_or("no decay")?;
        let other = app.index_of("nernst").ok_or("no nernst")?;
        app.act(Action::Open(decay));
        if let Some(w) = &mut app.world {
            for _ in 0..300 {
                w.model.step(universe::dt!(1. / 60.));
            }
        }
        app.act(Action::Pause);
        let seen = |app: &App| {
            app.world.as_ref().map(|w| {
                let rows: Vec<(String, u64)> = w
                    .model
                    .observables()
                    .iter()
                    .map(|o| (o.name().to_owned(), o.value().to_bits()))
                    .collect();
                (rows, w.model.plot(), w.running)
            })
        };
        let left = seen(&app);
        // Through a page and to another lens, and back.
        app.go(Action::Form);
        assert_eq!(seen(&app), left, "a page opened over it");
        app.go(Action::Open(other));
        app.act(Action::Back);
        assert_eq!(seen(&app), left, "back from another lens");
        app.act(Action::Back);
        assert_eq!(seen(&app), left, "back from its page");
        app.act(Action::Forward);
        app.act(Action::Forward);
        assert_eq!(app.world.as_ref().map(|w| w.lens.key), Some("nernst"));
        app.act(Action::Back);
        assert_eq!(seen(&app), left, "back again");
        Ok(())
    }

    /// Found by c4 in the real window: a row's mean under "measured against" is judged as the
    /// row is (its factor, its size), not as a bare share.
    #[test]
    fn a_mean_is_judged_as_its_row_is() -> Result<(), String> {
        // Alpha decay at radium-226: the model's 1.06 kyr against the measured 1.6 kyr, a
        // factor 1.5 within the factor of 100 it earns: green in the table, and its mean too.
        let mut app = App::new()?;
        let alpha = app.index_of("alpha-decay").ok_or("no alpha-decay")?;
        app.act(Action::Open(alpha));
        let w = app.world.as_mut().ok_or("no world")?;
        w.set(0, 88.);
        w.set(1, 226.);
        for i in 0..120 {
            if let Some(w) = &mut app.world {
                w.model.step(universe::dt!(1. / 60.));
            }
            if let Some(w) = &app.world {
                app.said.sample(w, i as f32 / 60.);
            }
        }
        let w = app.world.as_ref().ok_or("no world")?;
        let shown = say::shown_rows(w, &app.said);
        let measured = shown
            .iter()
            .find(|r| r.row.name() == "half-life, as measured");
        let measured = measured.ok_or("no measured row")?;
        assert!(measured.span.is_some(), "no mean");
        let own = measured.row.off().map(say::dot);
        assert_eq!(own, Some(view::GOOD), "{}", measured.row.name());
        assert_eq!(
            measured.light,
            own,
            "{}: its mean judged apart",
            measured.row.name()
        );
        Ok(())
    }

    /// Item 8 of the review: a row's mean is over this run only: an ingredient taken away or a
    /// poke starts it again (no sample from before mixed in).
    #[test]
    fn a_mean_is_never_across_an_intervention() -> Result<(), String> {
        let mut app = App::new()?;
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        app.act(Action::Open(nernst));
        let mut t = 0.;
        let mut run = |app: &mut App, frames: usize| {
            for _ in 0..frames {
                if let Some(w) = &mut app.world {
                    w.model.step(universe::dt!(1. / 60.));
                }
                t += 1. / 60.;
                if let Some(w) = &app.world {
                    app.said.sample(w, t);
                }
            }
        };
        // The first row with a law, by its name.
        let mean = |app: &App| {
            let w = app.world.as_ref()?;
            let rows = universe::relate::measured_against(w.model.as_ref());
            app.said.mean(w, &rows.first()?.row)
        };
        run(&mut app, 120);
        assert!(mean(&app).is_some());
        // Taken away: the next frame alone is this run.
        app.act(Action::Switch(0));
        run(&mut app, 1);
        assert_eq!(mean(&app), None, "samples from before it was taken away");
        run(&mut app, 120);
        assert!(mean(&app).is_some());
        app.act(Action::Poke);
        run(&mut app, 1);
        assert_eq!(mean(&app), None, "samples from before the poke");
        // A mean of rows without a count's spread is judged by a light.
        run(&mut app, 120);
        let w = app.world.as_ref().ok_or("no world")?;
        let shown = say::shown_rows(w, &app.said);
        assert!(shown.iter().all(|r| r.span.is_some() && r.light.is_some()));
        // A count's mean is not judged by one frame's spread: no light, and it says so.
        let decay = app.index_of("radioactive-decay").ok_or("no decay")?;
        app.act(Action::Open(decay));
        run(&mut app, 120);
        let w = app.world.as_ref().ok_or("no world")?;
        let counts: Vec<_> = say::shown_rows(w, &app.said)
            .into_iter()
            .filter(|r| r.row.sd().is_some())
            .collect();
        assert!(!counts.is_empty());
        for r in &counts {
            assert!(r.span.is_some(), "{}: no mean", r.row.name());
            assert_eq!(r.light, None, "{}: a count's mean judged", r.row.name());
        }
        let _ = view::compose(&mut app);
        let all: Vec<&str> = app.words.boxes.iter().map(|(_, t)| t.as_str()).collect();
        assert!(all.join(" ").contains("chance: not judged"), "{all:?}");
        Ok(())
    }

    /// Step 9.4, seen in a real window: beta-decay at ⁴⁰K wrote "t½ = 1728658045 years" in
    /// its note and "f 9203.2 measured · 9202.4 law" in its statements. Every number on the
    /// screen, the statements' too, is written in at most four figures.
    #[test]
    fn no_number_on_beta_decays_screen_shows_more_than_four_figures() -> Result<(), String> {
        let mut app = App::new()?;
        let beta = app.index_of("beta-decay").ok_or("no beta-decay")?;
        app.act(Action::Open(beta));
        let w = app.world.as_mut().ok_or("no world")?;
        w.set(0, 19.);
        w.set(1, 40.);
        let mut t = 0.;
        for _ in 0..240 {
            if let Some(w) = &mut app.world {
                w.model.step(universe::dt!(1. / 60.));
            }
            t += 1. / 60.;
            if let Some(w) = &app.world {
                app.said.sample(w, t);
            }
        }
        let _ = view::compose(&mut app);
        let all: Vec<&str> = app.words.boxes.iter().map(|(_, t)| t.as_str()).collect();
        // ⁴⁰K's Fermi integral, about 9200: the screen is at ⁴⁰K.
        assert!(
            all.iter()
                .any(|t| t.starts_with("the Fermi integral, f 92")),
            "{all:?}"
        );
        for t in all {
            for w in t.split(|c: char| !c.is_ascii_digit() && c != '.') {
                let w = w.trim_matches('.');
                let n = if w.contains('.') {
                    w.replace('.', "").trim_start_matches('0').len()
                } else {
                    w.trim_start_matches('0').trim_end_matches('0').len()
                };
                assert!(n <= 4, "{t}");
            }
        }
        Ok(())
    }

    /// Step 9 D: Ctrl+A in the Find box takes the whole query, as a text box does: it types
    /// no "a", what is typed next replaces the query, and Backspace clears it.
    #[test]
    fn ctrl_a_in_the_find_box_selects_the_query() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let stroke = |key: K2, ctrl: bool| {
            let mut input = Input::default();
            input.strokes = vec![window::KeyStroke {
                key,
                stroke: window::Stroke::Down,
                text: String::new(),
                mods: window::Mods {
                    ctrl,
                    ..window::Mods::default()
                },
            }];
            input
        };
        let letter = |c: &str| K2::Character(c.into());
        let mut app = App::new()?;
        app.go(Action::Find);
        assert!(app.screen == Screen::Way);
        for c in ["s", "p", "r", "i", "n", "g"] {
            app.input(&stroke(letter(c), false));
        }
        assert_eq!(app.way.query, "spring");
        app.input(&stroke(letter("a"), true));
        assert_eq!(app.way.query, "spring", "Ctrl+A typed into the query");
        app.input(&stroke(letter("n"), false));
        app.input(&stroke(letter("e"), false));
        assert_eq!(
            app.way.query, "ne",
            "what is typed after Ctrl+A replaces the query"
        );
        app.input(&stroke(letter("A"), true));
        app.input(&stroke(K2::Named(K::Backspace), false));
        assert_eq!(app.way.query, "", "Backspace after Ctrl+A clears the query");
        // An arrow lets the selection go: the next letter is added again.
        for c in ["b", "o"] {
            app.input(&stroke(letter(c), false));
        }
        app.input(&stroke(letter("a"), true));
        app.input(&stroke(K2::Named(K::ArrowDown), false));
        app.input(&stroke(letter("r"), false));
        assert_eq!(app.way.query, "bor");
        Ok(())
    }

    /// Keys pressed at once, as the window gives them (with Alt held where `alt`).
    fn press(keys: &[window::winit::keyboard::Key], alt: bool) -> Input {
        let mut input = Input::default();
        input.strokes = keys
            .iter()
            .map(|k| window::KeyStroke {
                key: k.clone(),
                stroke: window::Stroke::Down,
                text: String::new(),
                mods: window::Mods {
                    alt,
                    ..window::Mods::default()
                },
            })
            .collect();
        input
    }

    /// Frames as the app runs them: a running world steps and its rows are kept; a paused
    /// one is still.
    fn frames(app: &mut App, n: usize) {
        for _ in 0..n {
            app.clock += 1. / 60.;
            if let Some(w) = &mut app.world
                && w.running
            {
                w.model.step(universe::dt!(1. / 60.));
                app.said.sample(w, app.clock);
            }
        }
    }

    /// The line saying what the measured rows are of, as drawn.
    fn measured_source(app: &mut App) -> String {
        let _ = view::compose(app);
        app.words
            .boxes
            .iter()
            .map(|(_, t)| t.clone())
            .find(|t| t.starts_with("this run"))
            .unwrap_or_default()
    }

    /// A row's mean over the seconds kept is of its measurements only: frames it waited
    /// (read as nothing yet) are not kept, so a mean just after the lens opens is not pulled
    /// toward nothing.
    #[test]
    fn a_mean_shown_is_of_what_was_measured() -> Result<(), String> {
        let mut app = App::new()?;
        let renewal = app.index_of("renewal").ok_or("no renewal")?;
        app.go(Action::Open(renewal));
        let row = |app: &App| {
            app.world.as_ref().and_then(|w| {
                universe::relate::measured_against(w.model.as_ref())
                    .first()
                    .map(|m| m.row)
            })
        };
        let mut waited = false;
        for _ in 0..6000 {
            frames(&mut app, 1);
            match row(&app) {
                Some(r) if r.is_waiting() => waited = true,
                Some(_) if waited => break,
                _ => {}
            }
        }
        assert!(waited, "renewal's row never waited");
        frames(&mut app, 30);
        let r = row(&app).ok_or("no row")?;
        let w = app.world.as_ref().ok_or("no world")?;
        let (mean, _, _) = app.said.mean(w, &r).ok_or("no mean")?;
        assert!(
            (mean - r.value()).abs() < 1e-9,
            "{mean} against {}",
            r.value()
        );
        Ok(())
    }

    /// A row that reads none found for a second, then a bound past its law for a second, then
    /// its law (2); with `checked`, a theorem's check of the same name reads 9 in those first
    /// two seconds.
    struct Unread {
        t: f64,
        checked: bool,
    }

    #[allow(deprecated)] // a row of no unit, a fixture
    impl universe::Model for Unread {
        fn set(&mut self, _: &[f64]) {}
        fn step(&mut self, dt: universe::Dt) {
            self.t += dt.s();
        }
        fn observables(&self) -> Vec<universe::Observable> {
            let row = |v: f64| universe::Observable::new("level", v).against(2.);
            let mut rows = vec![match self.t {
                t if t < 1. => row(0.).found_none(),
                t if t < 2. => row(4.).not_by(),
                _ => row(2.),
            }];
            if self.checked && self.t < 2. {
                let nine = universe::units::Q::<universe::units::Pure>::new(9.);
                rows.push(
                    universe::Row::new("level", nine)
                        .against(nine)
                        .checks("a theorem")
                        .row(),
                );
            }
            rows
        }
        fn draw(&self, _: &mut universe::Stage) {}
        fn plot(&self) -> universe::Plot {
            use universe::{Axis, kit::LawPlot};
            LawPlot::new(Axis::new("", 0., 1.), Axis::new("", 0., 1.)).done()
        }
    }

    /// A mean shown is of readings only: frames whose row found none (read as 0) or gave a
    /// bound past its law (not waiting) are not kept.
    #[test]
    #[allow(deprecated)] // a row of no unit, a fixture
    fn a_mean_shown_leaves_out_bounds_and_none_found() -> Result<(), String> {
        let mut app = App::new()?;
        let renewal = app.index_of("renewal").ok_or("no renewal")?;
        app.go(Action::Open(renewal));
        let w = app.world.as_mut().ok_or("no world")?;
        w.model = Box::new(Unread {
            t: 0.,
            checked: false,
        });
        frames(&mut app, 150);
        let w = app.world.as_ref().ok_or("no world")?;
        let level = universe::Observable::new("level", 0.);
        let (mean, law, _) = app.said.mean(w, &level).ok_or("no mean")?;
        assert_eq!((mean, law), (2., 2.));
        Ok(())
    }

    /// A row's mean is of that row: a theorem's check of its name, read in the frames the row
    /// waited, is another row, never taken into its mean (U2).
    #[test]
    #[allow(deprecated)] // a row of no unit, a fixture
    fn a_mean_shown_is_of_its_own_row_not_a_check_of_its_name() -> Result<(), String> {
        let mut app = App::new()?;
        let renewal = app.index_of("renewal").ok_or("no renewal")?;
        app.go(Action::Open(renewal));
        let w = app.world.as_mut().ok_or("no world")?;
        w.model = Box::new(Unread {
            t: 0.,
            checked: true,
        });
        frames(&mut app, 150);
        let w = app.world.as_ref().ok_or("no world")?;
        let level = universe::Observable::new("level", 0.);
        let (mean, law, _) = app.said.mean(w, &level).ok_or("no mean")?;
        assert_eq!((mean, law), (2., 2.));
        Ok(())
    }

    /// Step 7.2 A: what is measured against is of the run shown: Back to a paused lens does
    /// not show another lens's samples, and a change made while paused is a new run.
    #[test]
    fn a_mean_shown_is_of_the_run_shown() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let mut app = App::new()?;
        let decay = app.index_of("radioactive-decay").ok_or("no decay")?;
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        app.go(Action::Open(decay));
        frames(&mut app, 120);
        app.input(&press(&[K2::Named(K::Space)], false));
        app.go(Action::Open(nernst));
        frames(&mut app, 120);
        assert!(measured_source(&mut app).contains("the mean of its last"));
        app.input(&press(&[K2::Named(K::Backspace)], false));
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(decay));
        assert_eq!(
            measured_source(&mut app),
            "this run, now",
            "the Nernst lens's samples shown on the paused decay"
        );
        // Paused, an ingredient taken away, a poke, a slider moved: each a new run.
        app.go(Action::Open(nernst));
        for key in [
            K2::Character("1".into()),
            K2::Named(K::Enter),
            K2::Named(K::ArrowRight),
        ] {
            if !app.world.as_ref().is_some_and(|w| w.running) {
                app.input(&press(&[K2::Named(K::Space)], false));
            }
            frames(&mut app, 120);
            assert!(measured_source(&mut app).contains("the mean of its last"));
            app.input(&press(&[K2::Named(K::Space)], false));
            app.input(&press(std::slice::from_ref(&key), false));
            assert_eq!(
                measured_source(&mut app),
                "this run, now",
                "the mean from before {key:?}, paused"
            );
        }
        Ok(())
    }

    /// Step 7.2 B: a page shares the run it is opened over: paused under it or a slider
    /// moved by its key, Back returns that run as it now is, never a new one.
    #[test]
    fn back_from_a_page_returns_the_run_under_it() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let mut app = App::new()?;
        let decay = app.index_of("radioactive-decay").ok_or("no decay")?;
        let seen = |app: &App| {
            app.world.as_ref().map(|w| {
                let rows: Vec<(String, u64)> = w
                    .model
                    .observables()
                    .iter()
                    .map(|o| (o.name().to_owned(), o.value().to_bits()))
                    .collect();
                (rows, w.model.plot(), w.running, w.values.clone())
            })
        };
        for nudge in [false, true] {
            app.go(Action::Open(decay));
            frames(&mut app, 300);
            app.go(Action::Form);
            frames(&mut app, 60);
            app.input(&press(&[K2::Named(K::Space)], false));
            if nudge {
                app.input(&press(&[K2::Named(K::ArrowRight)], false));
            }
            let under = seen(&app);
            app.input(&press(&[K2::Named(K::Backspace)], false));
            assert_eq!(app.page, None);
            assert!(
                seen(&app) == under,
                "back from the page, nudged {nudge}: another run"
            );
            app.input(&press(&[K2::Named(K::ArrowRight)], true));
            assert!(app.page.is_some());
            assert!(seen(&app) == under, "forward to the page, nudged {nudge}");
        }
        Ok(())
    }

    /// Step 7.2 C: Back and Forward by their keys work on the way in too.
    #[test]
    fn back_and_forward_by_keys_on_the_search() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let mut app = App::new()?;
        let typed = |s: &str| -> Vec<K2> {
            s.chars()
                .map(|c| K2::Character(c.to_string().into()))
                .collect()
        };
        app.input(&press(&typed("4C"), false));
        app.input(&press(&[K2::Named(K::ArrowDown)], false));
        let picked = app.listed().get(1).copied().ok_or("no second result")?;
        app.input(&press(&[K2::Named(K::Enter)], false));
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(picked));
        app.input(&press(&[K2::Named(K::ArrowLeft)], true));
        assert!(app.screen == Screen::Way, "Alt+Left: back on the search");
        app.input(&press(&[K2::Named(K::ArrowRight)], true));
        assert!(app.screen == Screen::Lens, "Alt+Right from the search");
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(picked));
        // From a lens to a search and its result; back through both, and forward.
        app.input(&press(&typed("/"), false));
        app.input(&press(&typed("michaelis"), false));
        let first = app.listed().first().copied().ok_or("no result")?;
        app.input(&press(&[K2::Named(K::Enter)], false));
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(first));
        app.input(&press(&[K2::Named(K::ArrowLeft)], true));
        assert!(app.screen == Screen::Way);
        assert_eq!(app.way.query, "michaelis");
        app.input(&press(&[K2::Named(K::ArrowLeft)], true));
        assert!(app.screen == Screen::Lens, "Alt+Left from the search");
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(picked));
        app.input(&press(&[K2::Named(K::ArrowRight)], true));
        assert!(app.screen == Screen::Way);
        app.input(&press(&[K2::Named(K::ArrowRight)], true));
        assert_eq!(app.world.as_ref().map(|w| w.index), Some(first));
        Ok(())
    }

    /// Step 7.2 D: Back to a page scrolled down returns it at the rows left.
    #[test]
    fn back_to_a_scrolled_page_returns_its_rows() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let mut app = App::new()?;
        app.size = [1024., 680.];
        let t =
            universe::relate::letter_concept(&app.pack, "nernst-membrane", "T").ok_or("no T")?;
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        app.go(Action::Open(nernst));
        app.go(Action::Quantity(t.0));
        let foot = |app: &mut App| {
            let _ = view::compose(app);
            app.words
                .boxes
                .iter()
                .map(|(_, t)| t.clone())
                .find(|t| t.starts_with("rows "))
                .unwrap_or_default()
        };
        let _ = foot(&mut app);
        for _ in 0..2 {
            let mut input = Input::default();
            input.cursor = Some([1024. * 0.45, 680. * 0.5]);
            input.wheel = [0., -1.];
            app.input(&input);
            let _ = foot(&mut app);
        }
        let (at, left) = (app.page_at, foot(&mut app));
        assert!(at > 0, "{left}");
        let page = app.page_rect;
        let row = app
            .hits
            .iter()
            .rev()
            .find(|(r, a)| matches!(a, Action::Open(_)) && page.contains((r.x + 1., r.y + 1.)))
            .map(|(_, a)| *a)
            .ok_or("no row to open")?;
        app.go(row);
        app.input(&press(&[K2::Named(K::Backspace)], false));
        assert!(app.page.is_some());
        assert_eq!((app.page_at, foot(&mut app)), (at, left));
        Ok(())
    }

    /// Item 13 of the review: a place that could not be kept is not taken as kept: once the
    /// file can be written, the place is written.
    #[test]
    fn a_place_not_written_is_written_once_it_can_be() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("universe-keep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let last = dir.join("last.txt");
        // The place's file is a folder: it cannot be written.
        std::fs::create_dir_all(&last).map_err(|e| e.to_string())?;
        let mut app = App::new()?;
        app.save = Some(dir.join("assembled.txt"));
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        app.act(Action::Open(nernst));
        app.keep_place();
        app.carry_out();
        assert!(last.is_dir());
        // The folder gone, a second later the same place is written.
        std::fs::remove_dir(&last).map_err(|e| e.to_string())?;
        app.now += Duration::from_secs(2);
        app.keep_place();
        app.carry_out();
        let text = std::fs::read_to_string(&last).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(text.lines().any(|l| l == "lens nernst"), "{text:?}");
        assert_eq!(app.place_error, None);
        Ok(())
    }

    /// The app's time runs while nothing moves: on a paused lens a change is kept a moment
    /// later, and two presses seconds apart at one spot are not a double-click.
    #[test]
    fn time_runs_while_nothing_moves() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("universe-still-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = App::new()?;
        app.save = Some(dir.join("assembled.txt"));
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        app.act(Action::Open(nernst));
        app.act(Action::Pause);
        // Frames of a sixtieth of a second.
        let mut now = Instant::now();
        let mut run = |app: &mut App, input: &Input, frames: usize| {
            for _ in 0..frames {
                now += Duration::from_millis(16);
                app.tick(input, 1. / 60., now);
                app.carry_out();
            }
        };
        run(&mut app, &Input::default(), 120);
        if let Some(w) = &mut app.world {
            w.set(1, 8.8);
        }
        run(&mut app, &Input::default(), 120);
        let text = std::fs::read_to_string(dir.join("last.txt")).unwrap_or_default();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(text.contains("running 0"), "{text:?}");
        assert!(
            text.lines()
                .any(|l| l.starts_with("values") && l.contains("8.8")),
            "{text:?}"
        );
        let _ = view::compose(&mut app);
        let s = app.stage_rect;
        let at = [s.x + s.w * 0.5, s.y + s.h * 0.5];
        let press = |down| {
            let mut input = Input::default();
            input.clicks = vec![window::Click {
                button: MouseButton::Left,
                down,
                at: Some(at),
                mods: window::Mods::default(),
            }];
            input
        };
        run(&mut app, &press(true), 1);
        run(&mut app, &press(false), 1);
        run(&mut app, &Input::default(), 120);
        let cam = app.cam_to;
        run(&mut app, &press(true), 1);
        assert_eq!(app.cam_to, cam, "two presses two seconds apart zoomed");
        Ok(())
    }

    /// What is put back together and cannot be kept (its folder cannot be made) is said as a
    /// place not kept is.
    #[test]
    fn what_is_put_back_together_and_not_kept_is_said() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("universe-made-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // The folder it would be kept in is a file.
        std::fs::write(dir.join("folder"), "").map_err(|e| e.to_string())?;
        let mut app = App::new()?;
        app.save = Some(dir.join("folder").join("assembled.txt"));
        app.assembled.insert("nernst".into());
        app.keep();
        app.carry_out();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(app.place_error.is_some());
        Ok(())
    }

    /// Grounding G3: a place's file cut short anywhere (a crash, a full disk) is refused
    /// whole: the app opens on the way in, never on part of the place.
    #[test]
    fn a_place_cut_short_is_refused_whole() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("universe-cut-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = App::new()?;
        app.save = Some(dir.join("assembled.txt"));
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        app.act(Action::Open(nernst));
        if let Some(w) = &mut app.world {
            w.set(1, 8.8);
        }
        // Guesses on other lenses, kept after the place's last field.
        app.guesses.insert(("galvanic-cell", 0, 0, vec![1, 2]), 1);
        app.guesses.insert(("osmosis", 2, 0, Vec::new()), 0);
        app.keep_place();
        app.carry_out();
        let last = dir.join("last.txt");
        let text = std::fs::read_to_string(&last).map_err(|e| e.to_string())?;
        // Kept by this build, and by the build before files were marked (c63f84e2).
        let old = "lens nernst\nvalues 140 5 310\non 1\npath -\ncam 2 0.1 -0.05\nview3d 0\n\
                   orbit 0.3 -0.2 1.5\nfocus 2\nrunning 0\nunfold 0\npage_at 0\n";
        let mut opened = Vec::new();
        for (kept, guesses) in [(text.as_str(), 2), (old, 0)] {
            for cut in 0..=kept.len() {
                let Some(part) = kept.get(..cut) else {
                    continue;
                };
                std::fs::write(&last, part).map_err(|e| e.to_string())?;
                app.world = None;
                app.guesses.clear();
                app.come_back();
                let read = (app.world.is_some(), app.guesses.len());
                let want = if cut == kept.len() {
                    (true, guesses)
                } else {
                    (false, 0)
                };
                if read != want {
                    opened.push((kept.len(), cut));
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(opened.is_empty(), "(of, cut at) {opened:?}");
        // Cut after a line that ends as the last line does: not its last line.
        assert_eq!(whole("universe kept\nlens legend\n", "page_at "), None);
        Ok(())
    }

    /// Grounding G3: what is put back together, its file cut short anywhere, is refused
    /// whole: nothing is taken as put back together.
    #[test]
    fn what_is_put_back_together_cut_short_is_refused_whole() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("universe-cut-made-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("assembled.txt");
        let mut app = App::new()?;
        app.save = Some(file.clone());
        app.assembled.insert("nernst".into());
        app.assembled.insert("galvanic-cell".into());
        app.keep();
        app.carry_out();
        let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let mut wrong = Vec::new();
        for cut in 0..=text.len() {
            let Some(part) = text.get(..cut) else {
                continue;
            };
            std::fs::write(&file, part).map_err(|e| e.to_string())?;
            let mut again = App::new()?;
            again.load(Some(file.clone()));
            let want = if cut == text.len() { 2 } else { 0 };
            if again.assembled.len() != want {
                wrong.push((cut, again.assembled));
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(wrong.is_empty(), "{wrong:?}");
        Ok(())
    }

    /// Grounding G3: a kept file is replaced whole (written beside it, then moved over it),
    /// never rewritten where it is, so a crash while writing leaves the last one whole.
    #[cfg(unix)]
    #[test]
    fn a_kept_file_is_replaced_whole() -> Result<(), String> {
        use std::os::unix::fs::MetadataExt;
        let dir = std::env::temp_dir().join(format!("universe-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("last.txt");
        write(&file, "old\n")?;
        let before = std::fs::metadata(&file).map_err(|e| e.to_string())?.ino();
        write(&file, "new\n")?;
        let after = std::fs::metadata(&file).map_err(|e| e.to_string())?.ino();
        let text = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let files = std::fs::read_dir(&dir).map_err(|e| e.to_string())?.count();
        let _ = std::fs::remove_dir_all(&dir);
        assert_ne!(before, after, "rewritten where it is");
        assert_eq!((text.as_str(), files), ("new\n", 1));
        Ok(())
    }

    /// A place kept by another build (a part no longer there, a slider past the last) opens
    /// on what is there: a picture shown, the keys on one of its sliders.
    #[test]
    fn a_place_kept_by_another_build_opens_on_what_is_there() -> Result<(), String> {
        let mut app = App::new()?;
        let p = doors::Place::from_text("lens nernst\npath 7.3\nfocus 9\n", &app.lenses, &app.pack)
            .ok_or("no place")?;
        app.restore(p, None);
        let w = app.world.as_ref().ok_or("no world")?;
        assert!(w.shown().is_some(), "{:?}", w.path);
        assert!(app.focus < w.sliders().0.params.len(), "{}", app.focus);
        Ok(())
    }

    /// A quantity's page is kept by its concept's key, never its number in the pack (a pack
    /// built again numbers its concepts again), and read back by that key.
    #[test]
    fn a_quantity_page_is_kept_by_its_concept_key() -> Result<(), String> {
        let app = App::new()?;
        let t = atlas_format::ConceptKey::Wikidata(264_647);
        let c = app.pack.concepts.iter().position(|q| q.key == t);
        let c = u32::try_from(c.ok_or("no temperature")?).map_err(|e| e.to_string())?;
        let p = doors::Place::from_text(
            "lens nernst\npage quantity Q264647\n",
            &app.lenses,
            &app.pack,
        )
        .ok_or("no place")?;
        assert_eq!(p.page, Some(doors::Page::Quantity(c)));
        let text = p.to_text(&app.lenses, &app.pack);
        assert!(text.contains("page quantity Q264647\n"), "{text}");
        Ok(())
    }

    /// A part's settings kept by another build are taken only where the part is there and they
    /// have its shape; a line read twice is taken once.
    #[test]
    fn a_part_kept_by_another_build_is_set_only_as_it_is_now() -> Result<(), String> {
        let mut app = App::new()?;
        let text =
            "lens absolute-threshold\ninner 2 0\ninner 2 0\ninner 9 0\ninner 3 00\nset 2 1 1 1\n";
        let p = doors::Place::from_text(text, &app.lenses, &app.pack).ok_or("no place")?;
        app.restore(p, None);
        let w = app.world.as_ref().ok_or("no world")?;
        assert!(
            !w.has(&[2], 0),
            "the listener's noise at amplitude 2 is gone once"
        );
        assert_eq!(w.inner.len(), 1, "{:?}", w.inner);
        assert!(w.inner_values.is_empty(), "{:?}", w.inner_values);
        Ok(())
    }

    /// A save of the shape before the lens's own switches were kept by path (`on 0`) keeps its
    /// switch taken away, and keeps it written again; a path that is not one (`bogus`, `2.x`)
    /// is refused, never read as the lens's own.
    #[test]
    fn an_old_save_keeps_its_switch_and_a_path_that_is_not_one_is_refused() -> Result<(), String> {
        let mut app = App::new()?;
        let l = app
            .lenses
            .iter()
            .find(|l| l.switches.len() == 1)
            .copied()
            .ok_or("no lens of one switch")?;
        let text = format!("lens {}\non 0\n", l.key);
        let p = doors::Place::from_text(&text, &app.lenses, &app.pack).ok_or("no place")?;
        app.restore(p, None);
        let again = app
            .place()
            .ok_or("no place")?
            .to_text(&app.lenses, &app.pack);
        let p = doors::Place::from_text(&again, &app.lenses, &app.pack).ok_or("no place")?;
        app.restore(p, None);
        let w = app.world.as_ref().ok_or("no world")?;
        assert!(!w.has(&[], 0), "{}: {again}", l.key);
        for bad in ["bogus", "2.x", "-1"] {
            let text = format!("lens {}\ninner {bad} 0\n", l.key);
            let p = doors::Place::from_text(&text, &app.lenses, &app.pack).ok_or("no place")?;
            assert!(p.inner.is_empty(), "{bad}: {:?}", p.inner);
        }
        Ok(())
    }

    /// An old save's `on` lines: the last valid one is the lens's own switches, all on too (W3),
    /// unless an `inner -` line says them.
    #[test]
    fn an_old_saves_last_switch_line_wins() -> Result<(), String> {
        let app = App::new()?;
        let l = app
            .lenses
            .iter()
            .find(|l| l.switches.len() == 1)
            .copied()
            .ok_or("no lens of one switch")?;
        let read = |lines: &str| {
            doors::Place::from_text(&format!("lens {}\n{lines}", l.key), &app.lenses, &app.pack)
                .map(|p| p.inner.get(&[][..]).cloned())
        };
        assert_eq!(read("on 0\non 1\n"), Some(None));
        assert_eq!(read("on 1\non 0\n"), Some(Some(vec![false])));
        assert_eq!(read("on 0\non x\n"), Some(Some(vec![false])));
        assert_eq!(read("inner - 1\non 0\n"), Some(Some(vec![true])));
        Ok(())
    }

    /// A save's switches are bits, `0` or `1`: any other character, or none, refuses the line,
    /// so axon's sodium channels stay on and nothing is written back as valid.
    #[test]
    fn a_switch_bit_that_is_not_one_is_refused() -> Result<(), String> {
        let mut app = App::new()?;
        for line in ["inner - x", "inner - 2", "inner - ", "on x", "on 2"] {
            let text = format!("lens axon\n{line}\n");
            let p = doors::Place::from_text(&text, &app.lenses, &app.pack).ok_or("no axon")?;
            assert!(p.inner.is_empty(), "{line}: {:?}", p.inner);
            app.restore(p, None);
            let w = app.world.as_ref().ok_or("no world")?;
            assert!(w.has(&[], 0), "{line}: the sodium channels went off");
            let again = app
                .place()
                .ok_or("no place")?
                .to_text(&app.lenses, &app.pack);
            assert!(!again.contains("inner"), "{line}: written back: {again}");
        }
        Ok(())
    }

    /// Every other word a save decodes (a number, a flag, a count) outside its alphabet
    /// refuses its line: what was read before it stands, never a default.
    #[test]
    fn a_save_word_outside_its_alphabet_refuses_its_line() -> Result<(), String> {
        let app = App::new()?;
        let l = app
            .lenses
            .iter()
            // Of one slider, and of five cards at least (its `node 4` a card of its own).
            .find(|l| {
                l.params.len() == 1
                    && l.start(0)
                        .algebra()
                        .is_some_and(|a| a.run.form.nodes.len() > 4)
            })
            .copied()
            .ok_or("no lens of one slider and five cards")?;
        let read = |lines: &str| {
            doors::Place::from_text(&format!("lens {}\n{lines}", l.key), &app.lenses, &app.pack)
                .ok_or("no place")
        };
        let p = read("values 1 x\nvalues NaN\nvalues inf\n")?;
        assert_eq!(p.values, l.defaults(), "values");
        let p = read("set 2 1 x\nset 3 NaN\n")?;
        assert!(p.inner_values.is_empty(), "set: {:?}", p.inner_values);
        let p = read("cam 2 x 0 0\norbit 1 x 2 3\n")?;
        assert_eq!(p.cam, crate::cam::Cam::HOME, "cam");
        assert_eq!(p.orbit, [0., 0., 1.], "orbit");
        let p = read("view3d x\nrunning x\nview3d 2\nrunning 2\n")?;
        assert!(p.view3d && p.running, "flags");
        let p = read("focus 3\nfocus x\nnode 4\nnode x\npage_at 5\npage_at x\n")?;
        assert_eq!((p.focus, p.node, p.page_at), (3, Some(4), 5), "counts");
        let p = read("unfold 0.5\nunfold x\nunfold NaN\n")?;
        assert!((p.unfold - 0.5).abs() < 1e-6, "unfold {}", p.unfold);
        Ok(())
    }

    /// Every word a save decodes is read into its field's type and inside its range, or its
    /// line is refused and what was read before it stands: a camera, a turn and an unfolding
    /// as the app can reach them, in f32; a lens's settings inside its sliders; a card of the
    /// lens's own form; the page of its own form.
    #[test]
    fn a_save_word_outside_its_range_refuses_its_line() -> Result<(), String> {
        let app = App::new()?;
        let (l, nodes, formula) = app
            .lenses
            .iter()
            .find_map(|l| {
                let n = l.start(0).algebra().map(|a| a.run.form.nodes.len())?;
                (n > 2 && !l.params.is_empty()).then_some((*l, n, l.formula?))
            })
            .ok_or("no formed lens with a law")?;
        let read = |lines: &str| {
            doors::Place::from_text(&format!("lens {}\n{lines}", l.key), &app.lenses, &app.pack)
                .ok_or("no place")
        };
        let p =
            read("cam 2 0.1 0\ncam 1e39 0 0\ncam 0 0 0\ncam -1 0 0\ncam 7 0 0\ncam 2 1e39 0\n")?;
        assert_eq!(
            p.cam,
            crate::cam::Cam {
                k: 2.,
                off: [0.1, 0.]
            },
            "cam"
        );
        let p =
            read("orbit 0.5 0.2 1.5\norbit 1e39 0 1\norbit 0 0 1e39\norbit 0 2 1\norbit 0 0 0\n")?;
        assert_eq!(p.orbit, [0.5, 0.2, 1.5], "orbit");
        let p = read("unfold 0.5\nunfold 1e39\nunfold 2\nunfold -1\n")?;
        assert_eq!(p.unfold, 0.5, "unfold");
        let mut over = l.defaults();
        if let (Some(v), Some(s)) = (over.first_mut(), l.params.first()) {
            *v = s.max() + (s.max() - s.min()).abs().max(1.);
        }
        let words: Vec<String> = over.iter().map(f64::to_string).collect();
        let p = read(&format!("values {}\n", words.join(" ")))?;
        assert_eq!(p.values, l.defaults(), "values");
        let p = read(&format!("node 1\nnode {nodes}\nnode 99999\n"))?;
        assert_eq!(p.node, Some(1), "node");
        let p = read(&format!("page form {formula}\npage form not-its-law\n"))?;
        assert_eq!(p.page, Some(doors::Page::Form(formula.to_owned())), "page");
        Ok(())
    }

    /// X3: a camera of a scale too small to move toward another is refused at the save, and
    /// the good one before it stays.
    #[test]
    fn a_camera_too_small_to_scale_is_refused_after_a_good_one() -> Result<(), String> {
        let app = App::new()?;
        let l = app.lenses.first().ok_or("no lens")?;
        let p = doors::Place::from_text(
            &format!("lens {}\ncam 2 0.1 0\ncam 1e-45 0 0\n", l.key),
            &app.lenses,
            &app.pack,
        )
        .ok_or("no place")?;
        assert_eq!(p.cam.k, 2., "the tiny camera replaced the good one");
        // Any camera read moves toward any other without its scale coming to none.
        let tiny = crate::cam::Cam {
            k: crate::cam::LEAST,
            off: [0., 0.],
        };
        assert!(tiny.reachable());
        assert!(tiny.toward(tiny, 0.5).k > 0.);
        Ok(())
    }

    /// X8: a lens's own switch taken away and a part's setting made inside come back from a
    /// save as they were: the part restored is the part left, in every lens, part and switch.
    #[test]
    fn a_save_restores_a_part_set_under_a_switch_taken_away() -> Result<(), String> {
        let mut app = App::new()?;
        let lenses = app.lenses.clone();
        let mut bad = Vec::new();
        let mut tried = 0;
        for (i, l) in lenses.iter().enumerate() {
            let w0 = World::new(i, l, 0);
            let paths: Vec<Vec<usize>> = (0..w0.model.parts().len())
                .map(|k| vec![k])
                .filter(|p| universe::reaches(w0.model.as_ref(), p, universe::Hand::Set))
                .collect();
            for p in &paths {
                for s in 0..l.switches.len() {
                    let mut w = World::new(i, l, 0);
                    w.toggle(&[], s);
                    w.path.clone_from(p);
                    let (part, values) = w.sliders();
                    let (Some(slider), Some(was)) = (part.params.first(), values.first()) else {
                        continue;
                    };
                    let v = if *was == slider.min() {
                        slider.max()
                    } else {
                        slider.min()
                    };
                    w.set(0, v);
                    w.path = Vec::new();
                    let before = w.shown_part_bits(p);
                    app.world = Some(w);
                    let text = app
                        .place()
                        .ok_or("no place")?
                        .to_text(&app.lenses, &app.pack);
                    let place = doors::Place::from_text(&text, &app.lenses, &app.pack)
                        .ok_or("no place read")?;
                    app.restore(place, None);
                    let after = app.world.as_ref().ok_or("no world")?.shown_part_bits(p);
                    tried += 1;
                    if before != after {
                        bad.push(format!("{} part {p:?} switch {s}", l.key));
                    }
                }
            }
        }
        assert!(tried > 0, "no lens has a settable part and a switch");
        assert!(bad.is_empty(), "{} of {tried}: {bad:?}", bad.len());
        Ok(())
    }

    /// A part's settings in a save are taken only inside its sliders: one outside refuses the
    /// line whole, as a lens's own settings are.
    #[test]
    fn a_saved_part_setting_outside_its_slider_is_refused() -> Result<(), String> {
        let mut app = App::new()?;
        let (l, part) = app
            .lenses
            .iter()
            .enumerate()
            .find_map(|(i, l)| {
                let w = World::new(i, l, 0);
                let part = w.part_lens(&[0])?;
                let hand = universe::reaches(w.model.as_ref(), &[0], universe::Hand::Set);
                (hand && !part.params.is_empty()).then_some((*l, part))
            })
            .ok_or("no part with sliders")?;
        let mut v = part.defaults();
        if let (Some(v), Some(s)) = (v.first_mut(), part.params.first()) {
            *v = s.max() + (s.max() - s.min()).abs().max(1.);
        }
        let words: Vec<String> = v.iter().map(f64::to_string).collect();
        let text = format!("lens {}\nset 0 {}\n", l.key, words.join(" "));
        let p = doors::Place::from_text(&text, &app.lenses, &app.pack).ok_or("no place")?;
        app.restore(p, None);
        let w = app.world.as_ref().ok_or("no world")?;
        assert!(w.inner_values.is_empty(), "{:?}", w.inner_values);
        Ok(())
    }

    /// T1, T2: a save line is checked against its lens before it may replace anything, so a
    /// refused line after a good one leaves the good one: a camera that is finite but off any
    /// picture, a page of a quantity not in the pack, switches of another shape, a part's
    /// setting outside its slider. A camera read is one whose picture is finite on any screen.
    #[test]
    fn a_refused_line_leaves_what_was_read_before_it() -> Result<(), String> {
        let mut app = App::new()?;
        let (l, formula) = app
            .lenses
            .iter()
            .find_map(|l| Some((*l, l.formula?)))
            .ok_or("no lens with a law")?;
        let read = |key: &str, lines: &str| {
            doors::Place::from_text(&format!("lens {key}\n{lines}"), &app.lenses, &app.pack)
                .ok_or("no place")
        };
        let p = read(l.key, "cam 2 0.1 0\ncam 1 3e38 0\ncam 1 0 -3e38\n")?;
        let good = crate::cam::Cam {
            k: 2.,
            off: [0.1, 0.],
        };
        assert_eq!(p.cam, good, "cam");
        let r = p.cam.rect(Rect::new(0., 0., 2560., 1600.));
        assert!([r.x, r.y, r.w, r.h].iter().all(|v| v.is_finite()), "{r:?}");
        let p = read(
            l.key,
            &format!("page form {formula}\npage quantity Qnotinpack\n"),
        )?;
        assert_eq!(p.page, Some(doors::Page::Form(formula.to_owned())), "page");
        // The lens's own switches: a string of another length after a good one.
        let one = app
            .lenses
            .iter()
            .find(|l| l.switches.len() == 1)
            .copied()
            .ok_or("no lens of one switch")?;
        let p = read(one.key, "inner - 0\ninner - 00\n")?;
        assert_eq!(p.inner.get(&Vec::new()), Some(&vec![false]), "inner");
        // The lens: a line naming none is refused, so the next one names it (U5); each line
        // naming one replaces the one before, as any line does.
        for text in [
            format!("lens nonexistent\nlens {}\n", one.key),
            format!("lens {}\nlens {}\n", l.key, one.key),
        ] {
            let p = doors::Place::from_text(&text, &app.lenses, &app.pack).ok_or("no lens")?;
            assert_eq!(
                app.lenses.get(p.lens).map(|l| l.key),
                Some(one.key),
                "{text}"
            );
        }
        // A part's settings: one outside its slider after one inside.
        let (i, l, part) = app
            .lenses
            .iter()
            .enumerate()
            .find_map(|(i, l)| {
                let w = World::new(i, l, 0);
                let part = w.part_lens(&[0])?;
                let hand = universe::reaches(w.model.as_ref(), &[0], universe::Hand::Set);
                (hand && !part.params.is_empty()).then_some((i, *l, part))
            })
            .ok_or("no part with sliders")?;
        let s = part.params.first().ok_or("no slider")?;
        let mut inside = part.defaults();
        let mut over = part.defaults();
        if let (Some(a), Some(b)) = (inside.first_mut(), over.first_mut()) {
            *a = s.min();
            *b = s.max() + (s.max() - s.min()).abs().max(1.);
        }
        let words = |v: &[f64]| v.iter().map(f64::to_string).collect::<Vec<_>>().join(" ");
        // And a path to a part not there after one to a part that is (U4).
        let text = format!(
            "set 0 {}\nset 0 {}\nset 0 1e300\npath 0\npath 999999\npath 0.999999\n",
            words(&inside),
            words(&over)
        );
        let p = read(l.key, &text)?;
        assert_eq!(p.inner_values.get(&vec![0]), Some(&inside), "set");
        assert_eq!(p.path, [0], "path");
        app.restore(p, None);
        let w = app.world.as_ref().ok_or("no world")?;
        assert_eq!(w.index, i);
        assert_eq!(w.inner_values.get(&vec![0]), Some(&inside), "set restored");
        assert_eq!(w.path, [0], "path restored");
        Ok(())
    }

    /// A world at any place in the list of lenses is made (its seed from the place): none
    /// overflows.
    #[test]
    fn a_world_at_any_place_is_made() -> Result<(), String> {
        let app = App::new()?;
        let l = app.lenses.first().copied().ok_or("no lens")?;
        assert_eq!(World::new(usize::MAX, l, 0).index, usize::MAX);
        Ok(())
    }

    /// A save's settings of a part at the lens's own path (`set -`) are not the lens's: its
    /// settings are its `values`, set as the sliders set them, and the model rebuilt agrees
    /// with the sliders shown.
    #[test]
    fn root_set_record_cannot_override_values() -> Result<(), String> {
        let mut app = App::new()?;
        let set = |i: usize, l: &'static Lens, v: f64| {
            let mut w = World::new(i, l, 0);
            w.set(0, v);
            (w.values, w.model.observables())
        };
        let (i, l, a, b) = app
            .lenses
            .iter()
            .enumerate()
            .filter(|(_, l)| l.params.len() == 1)
            .find_map(|(i, l)| {
                let p = l.params.first()?;
                let (a, b) = (
                    p.min() + 0.25 * (p.max() - p.min()),
                    p.max() - 0.25 * (p.max() - p.min()),
                );
                (set(i, l, a) != set(i, l, b)).then_some((i, *l, a, b))
            })
            .ok_or("no lens of one slider that moves its rows")?;
        let text = format!("lens {}\nvalues {a}\nset - {b}\n", l.key);
        let p = doors::Place::from_text(&text, &app.lenses, &app.pack).ok_or("no place")?;
        app.restore(p, None);
        let w = app.world.as_ref().ok_or("no world")?;
        let (values, rows) = set(i, l, a);
        assert_eq!(w.values, values, "{}", l.key);
        assert!(w.inner_values.is_empty(), "{:?}", w.inner_values);
        assert!(w.model.observables() == rows, "{}", l.key);
        Ok(())
    }

    /// A path line that is not one keeps the path read before it; `-` is the lens's own.
    #[test]
    fn a_path_that_is_not_one_keeps_the_path_before_it() -> Result<(), String> {
        let app = App::new()?;
        // A lens with a part, so `path 0` is one (V.9 U4: a path to no part is refused).
        let key = (app.lenses.iter().enumerate())
            .find(|(i, l)| World::new(*i, l, 0).part_lens(&[0]).is_some())
            .ok_or("no lens with a part")?
            .1
            .key;
        let read = |lines: &str| {
            doors::Place::from_text(&format!("lens {key}\n{lines}"), &app.lenses, &app.pack)
                .map(|p| p.path)
        };
        assert_eq!(read("path 0\npath bogus\n"), Some(vec![0]));
        assert_eq!(read("path 0\npath -\n"), Some(Vec::new()));
        Ok(())
    }

    /// Item 13 of the review: a place's file that cannot be read is told from none: said, and
    /// the app opens on the way in.
    #[test]
    fn a_place_file_that_cannot_be_read_is_said() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("universe-read-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("last.txt")).map_err(|e| e.to_string())?;
        let mut app = App::new()?;
        app.save = Some(dir.join("assembled.txt"));
        app.come_back();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(app.place_error.is_some());
        assert!(app.screen == Screen::Way);
        // Said at the edge, as every line the app logs.
        let logged =
            |e: &Effect| matches!(e, Effect::Log(l) if Some(l) == app.place_error.as_ref());
        assert!(app.effects.iter().any(logged));
        // No file at all: the first time, nothing to say.
        let mut fresh = App::new()?;
        fresh.save = Some(dir.join("assembled.txt"));
        fresh.come_back();
        assert_eq!(fresh.place_error, None);
        Ok(())
    }

    /// Item 4 of the review: every result of a search is reached by the keys, each one
    /// selected is drawn and pressable, and Enter opens it (a code's list from mathematics up,
    /// chemistry's Nernst lens among them).
    #[test]
    fn every_search_result_is_reached_drawn_and_opened() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let mut app = App::new()?;
        app.size = [1024., 680.];
        let found: Vec<&'static str> = universe::relate::find(&app.pack, "4C")
            .iter()
            .map(|f| f.lens.key)
            .collect();
        assert!(found.contains(&"nernst"), "{found:?}");
        let at = |k: &str| app.index_of(k);
        let found: Vec<usize> = found.iter().filter_map(|k| at(k)).collect();
        for (k, want) in found.iter().enumerate() {
            app.screen = Screen::Way;
            app.way = way::Way::default();
            for c in "4C".chars() {
                app.way_key(&K2::Character(c.to_string().into()));
            }
            for _ in 0..k {
                app.way_key(&K2::Named(K::ArrowDown));
            }
            let _ = view::compose(&mut app);
            assert!(
                app.hits.iter().any(|(_, a)| *a == Action::Open(*want)),
                "result {k} selected but not drawn"
            );
            app.way_key(&K2::Named(K::Enter));
            assert_eq!(
                app.world.as_ref().map(|w| w.index),
                Some(*want),
                "result {k}"
            );
        }
        Ok(())
    }

    /// Item 5 of the review: every row of a quantity's and a form's page is reached by the
    /// wheel over the page, at a small and a usual size.
    #[test]
    fn every_row_of_a_page_is_reached() -> Result<(), String> {
        let mut app = App::new()?;
        let t =
            universe::relate::letter_concept(&app.pack, "nernst-membrane", "T").ok_or("no T")?;
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        let rows = |app: &mut App, page: &doors::Page| -> Vec<&'static str> {
            match page {
                doors::Page::Quantity(c) => app
                    .occurrences(*c)
                    .iter()
                    .flat_map(|o| o.lenses.iter().map(|(l, _)| view::short_title(l.title)))
                    .collect(),
                doors::Page::Form(f) => app
                    .family(f)
                    .unwrap_or_default()
                    .iter()
                    .flat_map(|m| m.lenses.iter().map(|l| view::short_title(l.title)))
                    .collect(),
            }
        };
        for size in [[1024., 680.], [1280., 800.]] {
            for page in [
                doors::Page::Quantity(t.0),
                doors::Page::Form("radioactive-decay".into()),
            ] {
                app.size = size;
                app.act(Action::Open(nernst));
                // Opened as the doors open a page: at its top.
                app.page = Some(page.clone());
                app.page_at = 0;
                let want = rows(&mut app, &page);
                let mut seen = std::collections::BTreeSet::new();
                for _ in 0..30 {
                    let _ = view::compose(&mut app);
                    seen.extend(on_page(&app));
                    let mut input = Input::default();
                    input.cursor = Some([size[0] * 0.45, size[1] * 0.5]);
                    input.wheel = [0., -1.];
                    app.input(&input);
                }
                let missing: Vec<_> = want.iter().filter(|t| !seen.contains(**t)).collect();
                assert!(missing.is_empty(), "{size:?} {page:?}: {missing:?}");
            }
        }
        Ok(())
    }

    /// The words drawn on the page open, inside it (a lens's title elsewhere on the screen is
    /// not a row of the page).
    fn on_page(app: &App) -> Vec<String> {
        let r = app.page_rect;
        app.words
            .boxes
            .iter()
            .filter(|(b, _)| {
                r.contains((b[0] + 1., b[1] + 1.))
                    && r.contains((b[0] + b[2] - 1., b[1] + b[3] - 1.))
            })
            .map(|(_, t)| t.clone())
            .collect()
    }

    /// Item 6 of the review: a form's page counts what it lists: its laws and the lenses that
    /// state them, one row a lens.
    #[test]
    fn a_form_page_counts_its_laws_and_its_rows() -> Result<(), String> {
        let mut app = App::new()?;
        let decay = app.index_of("radioactive-decay").ok_or("no decay")?;
        app.act(Action::Open(decay));
        app.act(Action::Form);
        let fam = app.family("radioactive-decay").ok_or("no family")?.to_vec();
        let laws = fam.len();
        let rows: usize = fam.iter().map(|m| m.lenses.len()).sum();
        assert!(rows > laws, "a law stated by two lenses: {laws} {rows}");
        let _ = view::compose(&mut app);
        let said = format!("{laws} pinned laws of this form that {rows} lenses state");
        let all: Vec<&str> = app.words.boxes.iter().map(|(_, t)| t.as_str()).collect();
        assert!(all.join(" ").contains(&said), "no {said:?}");
        Ok(())
    }

    /// Back returns to exactly the place left: the lens, its sliders and switches, the parts
    /// zoomed into, the camera, the page open; Forward returns to where Back was pressed.
    #[test]
    fn back_restores_the_place_left_and_forward_the_place_after() -> Result<(), String> {
        let mut app = App::new()?;
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        let other = app.index_of("galvanic-cell").ok_or("no galvanic cell")?;
        app.act(Action::Open(nernst));
        if let Some(w) = &mut app.world {
            w.set(1, 8.8);
            w.toggle(&[], 0);
        }
        app.focus = 1;
        app.cam_to = cam::Cam {
            k: 2.,
            off: [0.1, -0.05],
        };
        app.view3d = false;
        app.go(Action::Quantity(12));
        let left = app.place().ok_or("no place")?;
        app.go(Action::Open(other));
        assert_eq!(
            app.world.as_ref().map(|w| w.lens.key),
            Some("galvanic-cell")
        );
        assert_eq!(app.page, None);
        let after = app.place().ok_or("no place")?;
        app.act(Action::Back);
        assert_eq!(app.place(), Some(left.clone()));
        let w = app.world.as_ref().ok_or("no world")?;
        assert_eq!(
            (w.values.get(1).copied(), Some(w.has(&[], 0))),
            (Some(8.8), Some(false))
        );
        app.act(Action::Forward);
        assert_eq!(app.place(), Some(after));
        app.act(Action::Back);
        assert_eq!(app.place(), Some(left.clone()));
        // Kept between runs, it reads back the same.
        let text = left.to_text(&app.lenses, &app.pack);
        assert_eq!(
            doors::Place::from_text(&text, &app.lenses, &app.pack),
            Some(left)
        );
        Ok(())
    }

    /// The statements' computations of the lens shown run until `ready` holds, each round's
    /// waited for to its end: a few rounds of work (a change is asked for once its settings
    /// have stood a round), never a clock.
    fn worked_out(
        app: &mut App,
        ready: impl Fn(&mut crate::say::Said, &World, usize) -> bool,
    ) -> Result<(), String> {
        for _ in 0..6 {
            let _ = view::compose(app);
            let focus = app.focus;
            let w = app.world.as_ref().ok_or("no world")?;
            app.said.run(w, focus, 1.);
            if ready(&mut app.said, w, focus) {
                return Ok(());
            }
            app.said.settle();
        }
        Err("the statements not worked out in six rounds of their work".into())
    }

    /// Labels that lie over each other: each pair by its texts (a pixel's touch allowed).
    fn overlapping(boxes: &[([f32; 4], String)]) -> Vec<String> {
        let mut out = Vec::new();
        for (i, (a, ta)) in boxes.iter().enumerate() {
            for (b, tb) in boxes.iter().skip(i + 1) {
                let w = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
                let h = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
                if w > 1.5 && h > 1.5 {
                    out.push(format!("{ta:?} over {tb:?} at {:.0},{:.0}", a[0], a[1]));
                }
            }
        }
        out
    }

    /// A screen of the layout's test: its name, and how the app is set to show it.
    type State<'a> = (&'a str, &'a dyn Fn(&mut App));

    /// Every label whole, inside the window and none over another, on the screens a student
    /// meets, at four sizes: the way in (empty, a name, a code), a lens with every statement
    /// shown (worked out, or the test fails), a quantity's page and a form's page at each of
    /// their rows (every row shown), a lens made of its formulas, and the projector's view.
    #[test]
    fn no_label_is_cut_or_lies_over_another() -> Result<(), String> {
        let mut app = App::new()?;
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        // The Nernst lens's statements, worked out once: its change and its taken-away run.
        app.act(Action::Open(nernst));
        app.focus = 1;
        for g in [(0u8, 1usize, 0u8), (1, 1, 1), (2, 0, 1)] {
            app.act(Action::Guess(g.0, g.1, g.2));
        }
        // Not worked out: the statements this test is about were never shown.
        worked_out(&mut app, |said, w, focus| {
            said.change(w, focus).is_some()
                && said.broken(w.lens, 0).is_some()
                && said.foundations(w.lens).is_some()
        })?;
        // The lens made of the most parts, its "made of" worked out: every chip inside its panel.
        let many = universe::lenses()
            .into_iter()
            .max_by_key(|l| l.built_from.len())
            .map(|l| l.key)
            .ok_or("no lens")?;
        app.act(Action::Open(app.index_of(many).ok_or("no lens")?));
        worked_out(&mut app, |said, w, _| said.foundations(w.lens).is_some())?;
        app.act(Action::Open(nernst));
        let t =
            universe::relate::letter_concept(&app.pack, "nernst-membrane", "T").ok_or("no T")?;
        let mut wrong = Vec::new();
        for size in [[1280., 800.], [1024., 680.], [1440., 900.], [1920., 1080.]] {
            app.size = size;
            let states: [State; 10] = [
                ("way", &|a: &mut App| {
                    a.screen = Screen::Way;
                    a.way = way::Way::default();
                }),
                ("way nernst", &|a: &mut App| {
                    a.screen = Screen::Way;
                    a.way.query = "nernst".into();
                }),
                ("way 4C", &|a: &mut App| {
                    a.screen = Screen::Way;
                    a.way.query = "4C".into();
                }),
                ("nernst", &|a: &mut App| {
                    a.screen = Screen::Lens;
                    a.page = None;
                    a.present = false;
                    // On the slider whose change was worked out above.
                    a.focus = 1;
                }),
                ("quantity", &|a: &mut App| {
                    a.screen = Screen::Lens;
                    a.page = Some(doors::Page::Quantity(t.0));
                    a.page_at = 0;
                }),
                ("form", &|a: &mut App| {
                    a.screen = Screen::Lens;
                    a.page = Some(doors::Page::Form("radioactive-decay".into()));
                    a.page_at = 0;
                }),
                ("present", &|a: &mut App| {
                    a.screen = Screen::Lens;
                    a.page = None;
                    a.present = true;
                }),
                ("enzyme", &|a: &mut App| {
                    a.present = false;
                    if let Some(i) = a.index_of("enzyme") {
                        a.act(Action::Open(i));
                    }
                }),
                ("spring", &|a: &mut App| {
                    if let Some(i) = a.index_of("hanging-spring") {
                        a.act(Action::Open(i));
                    }
                }),
                ("many parts", &|a: &mut App| {
                    let many = universe::lenses()
                        .into_iter()
                        .max_by_key(|l| l.built_from.len());
                    if let Some(i) = many.and_then(|l| a.index_of(l.key)) {
                        a.act(Action::Open(i));
                    }
                }),
            ];
            for (name, set) in states {
                set(&mut app);
                // A page is checked at each of its rows, the wheel going down through them.
                let titles: Vec<&'static str> = match app.page.clone() {
                    Some(doors::Page::Quantity(c)) => app
                        .occurrences(c)
                        .iter()
                        .flat_map(|o| o.lenses.iter().map(|(l, _)| view::short_title(l.title)))
                        .collect(),
                    Some(doors::Page::Form(f)) => app
                        .family(&f)
                        .unwrap_or_default()
                        .iter()
                        .flat_map(|m| m.lenses.iter().map(|l| view::short_title(l.title)))
                        .collect(),
                    None => Vec::new(),
                };
                let mut seen = std::collections::BTreeSet::new();
                let turns = if titles.is_empty() {
                    1
                } else {
                    titles.len() + 1
                };
                for _ in 0..turns {
                    let _ = view::compose(&mut app);
                    let at = format!("{}x{} {name}", size[0], size[1]);
                    // The lens of many parts is here for its "made of" panel, checked below.
                    if name == "many parts" {
                        break;
                    }
                    for c in &app.cuts {
                        wrong.push(format!("{at}: cut {c:?}"));
                    }
                    for o in overlapping(&app.words.boxes) {
                        wrong.push(format!("{at}: {o}"));
                    }
                    // Every label inside the window.
                    for (b, t) in &app.words.boxes {
                        let inside = b[0] >= -1.
                            && b[1] >= -1.
                            && b[0] + b[2] <= size[0] + 1.
                            && b[1] + b[3] <= size[1] + 1.;
                        if !inside {
                            wrong.push(format!("{at}: {t:?} outside the window at {b:?}"));
                        }
                    }
                    if name == "nernst"
                        && app.words.boxes.iter().any(|(_, t)| t.contains("working"))
                    {
                        wrong.push(format!("{at}: a statement still working"));
                    }
                    seen.extend(on_page(&app));
                    let mut input = Input::default();
                    input.cursor = Some([size[0] * 0.45, size[1] * 0.5]);
                    input.wheel = [0., -1.];
                    app.input(&input);
                }
                for t in titles.iter().filter(|t| !seen.contains(**t)) {
                    wrong.push(format!(
                        "{}x{} {name}: row {t:?} never shown",
                        size[0], size[1]
                    ));
                }
                // What a lens is made of, every part reached by the wheel over its panel, the
                // panel clean at each turn.
                if name == "many parts" {
                    let at = format!("{}x{} {name}", size[0], size[1]);
                    let lens = app.world.as_ref().ok_or("no world")?.lens;
                    let parts = app.said.foundations(lens).cloned().ok_or("not judged")?;
                    let mut shown = std::collections::BTreeSet::new();
                    for _ in 0..(parts.proven.len() + 2) {
                        let _ = view::compose(&mut app);
                        let r = app.links_rect;
                        let in_panel: Vec<_> = app
                            .words
                            .boxes
                            .iter()
                            .filter(|(b, _)| {
                                b[0] < r.right()
                                    && b[0] + b[2] > r.x
                                    && b[1] < r.bottom()
                                    && b[1] + b[3] > r.y
                            })
                            .cloned()
                            .collect();
                        for o in overlapping(&in_panel) {
                            wrong.push(format!("{at} turned: {o}"));
                        }
                        for (b, t) in &app.words.boxes {
                            let within = b[0] >= r.x && b[0] < r.right() && b[1] >= r.y;
                            if within && b[1] + b[3] <= r.bottom() + 1. {
                                shown.insert(t.clone());
                            } else if within && b[1] < r.bottom() {
                                wrong.push(format!("{at}: {t:?} past its panel's foot"));
                            }
                        }
                        let mut input = Input::default();
                        input.cursor = Some([r.x + r.w * 0.5, r.y + r.h * 0.5]);
                        input.wheel = [0., -1.];
                        app.input(&input);
                    }
                    for (l, _) in &parts.proven {
                        let t = view::short_title(l.title);
                        if !shown.iter().any(|s| {
                            s == t || (s.ends_with('…') && t.starts_with(s.trim_end_matches('…')))
                        }) {
                            wrong.push(format!("{at}: part {t:?} never shown"));
                        }
                    }
                }
            }
            // Back on the Nernst lens for the next size.
            app.act(Action::Open(nernst));
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        Ok(())
    }

    /// The app in the movie of reel `kind` from its start, playing or paused.
    fn movie_app(kind: film::ReelKind, playing: bool) -> Result<App, String> {
        let mut app = App::new()?;
        app.start_movie(kind, film::Cue { shot: 0, beat: 0 }, playing);
        if !app.is_movie() {
            return Err("no movie".into());
        }
        Ok(app)
    }

    /// Frames of the app's own loop, a sixtieth of a second each, the first with `input`.
    fn ticks(app: &mut App, input: &Input, n: usize) {
        let mut now = app.now;
        for k in 0..n {
            now += Duration::from_millis(16);
            let none = Input::default();
            app.tick(if k == 0 { input } else { &none }, 1. / 60., now);
            app.carry_out();
        }
    }

    /// A key as the window gives it, going down or repeating, with Shift where `shift`.
    fn stroke(key: window::winit::keyboard::Key, repeat: bool, shift: bool) -> Input {
        let mut input = Input::default();
        input.strokes = vec![window::KeyStroke {
            key,
            stroke: if repeat {
                window::Stroke::Repeat
            } else {
                window::Stroke::Down
            },
            text: String::new(),
            mods: window::Mods {
                shift,
                ..window::Mods::default()
            },
        }];
        input
    }

    /// A reel's sections and chapters as its shots have them: contiguous, covering it in
    /// order, each a whole run of one shelf (or one level), `continued` just where its shelf
    /// came before; each shot linked just where it is built from the one before it.
    fn check_reel(reel: &film::Reel, lenses: &[&'static Lens]) {
        let kind = reel.kind;
        let mut at = 0;
        for (k, s) in reel.sections.iter().enumerate() {
            assert_eq!(s.shots.start, at, "{kind:?} section {k}");
            assert!(s.shots.end > s.shots.start, "{kind:?} section {k} empty");
            at = s.shots.end;
            let earlier = reel.sections[..k].iter().any(|e| e.shelf == s.shelf);
            assert_eq!(s.continued, earlier, "{kind:?} section {k} continued");
            if k > 0 {
                let before = &reel.sections[k - 1];
                assert!(
                    before.shelf != s.shelf || before.chapter != s.chapter,
                    "{kind:?} sections {k} and the one before are one run"
                );
            }
            for i in s.shots.clone() {
                let shot = reel.shots[i];
                let l = lenses[shot.lens];
                assert_eq!(shot.section, k, "{kind:?} {}", l.key);
                assert_eq!(universe::shelf(l), s.shelf, "{kind:?} {}", l.key);
                assert_eq!(shot.chapter, s.chapter, "{kind:?} {}", l.key);
            }
        }
        assert_eq!(at, reel.len(), "{kind:?} sections cover the reel");
        let mut at = 0;
        for (k, c) in reel.chapters.iter().enumerate() {
            assert_eq!(c.shots.start, at, "{kind:?} chapter {k}");
            at = c.shots.end;
            for i in c.shots.clone() {
                let l = lenses[reel.shots[i].lens];
                assert_eq!(universe::Level::ALL[c.level], l.level, "{kind:?} {}", l.key);
            }
        }
        assert_eq!(at, reel.len(), "{kind:?} chapters cover the reel");
        for (k, s) in reel.shots.iter().enumerate() {
            let l = lenses[s.lens];
            let linked = k > 0 && l.built_from.contains(&lenses[reel.shots[k - 1].lens].key);
            assert_eq!(s.linked, linked, "{kind:?} {}", l.key);
            assert_eq!(
                s.has_solid,
                universe::has_solid(l.key),
                "{kind:?} {}",
                l.key
            );
        }
    }

    /// The full reel has every lens once, none before what it is built from, level by level;
    /// the 3D reel is the full one's lenses with a picture in depth, in its order; the Grand
    /// Tour is its keys, every one a lens, in their order, over all six levels.
    #[test]
    fn reel_invariants_full_solid_and_grand_tour() -> Result<(), String> {
        let lenses = universe::lenses();
        let full = film::Reel::build(film::ReelKind::Full, &lenses);
        let mut times = vec![0usize; lenses.len()];
        for s in &full.shots {
            times[s.lens] += 1;
        }
        let wrong: Vec<&str> = (0..lenses.len())
            .filter(|&i| times[i] != 1)
            .map(|i| lenses[i].key)
            .collect();
        assert!(wrong.is_empty(), "not once in the full reel: {wrong:?}");
        let place: std::collections::HashMap<&str, usize> = full
            .shots
            .iter()
            .enumerate()
            .map(|(k, s)| (lenses[s.lens].key, k))
            .collect();
        let mut early = Vec::new();
        for (k, s) in full.shots.iter().enumerate() {
            let l = lenses[s.lens];
            for b in l.built_from {
                if place.get(b).is_some_and(|&j| j >= k) {
                    early.push(format!("{} before {b}", l.key));
                }
            }
        }
        assert!(early.is_empty(), "{}", early.join("\n"));
        let levels: Vec<usize> = full.chapters.iter().map(|c| c.level).collect();
        assert_eq!(levels, (0..universe::Level::ALL.len()).collect::<Vec<_>>());
        check_reel(&full, &lenses);
        let shelves = universe::shelves().len();
        let resumed = full.sections.iter().filter(|s| s.continued).count();
        println!(
            "full reel: {} shots, {} sections over {shelves} shelves ({resumed} continued)",
            full.len(),
            full.sections.len()
        );
        assert!(
            full.sections.len() - resumed <= shelves,
            "a shelf begun twice"
        );

        let solid = film::Reel::build(film::ReelKind::Solid3D, &lenses);
        let want: Vec<usize> = full
            .shots
            .iter()
            .map(|s| s.lens)
            .filter(|&i| universe::has_solid(lenses[i].key))
            .collect();
        let got: Vec<usize> = solid.shots.iter().map(|s| s.lens).collect();
        assert_eq!(got, want);
        assert!(solid.shots.iter().all(|s| s.has_solid));
        check_reel(&solid, &lenses);
        println!("3D reel: {} shots", solid.len());

        let tour = film::Reel::build(film::ReelKind::GrandTour, &lenses);
        let keys: Vec<&str> = tour.shots.iter().map(|s| lenses[s.lens].key).collect();
        assert_eq!(
            keys,
            film::GRAND_TOUR_KEYS,
            "every Grand Tour key a lens, in order"
        );
        let levels: Vec<usize> = tour.chapters.iter().map(|c| c.level).collect();
        assert_eq!(levels, (0..universe::Level::ALL.len()).collect::<Vec<_>>());
        check_reel(&tour, &lenses);
        assert!(
            tour.shots.iter().any(|s| s.has_solid),
            "the tour has a picture in depth"
        );
        Ok(())
    }

    /// `universe::has_solid` (a sorted list, no model started) says of every lens what its
    /// model at its start does.
    #[test]
    fn has_solid_matches_every_lens() {
        let mut wrong = Vec::new();
        let mut with = 0;
        for l in universe::lenses() {
            let shows = l.start(1).solid().is_some();
            with += usize::from(shows);
            if universe::has_solid(l.key) != shows {
                wrong.push(format!(
                    "{}: listed {}, shows {shows}",
                    l.key,
                    universe::has_solid(l.key)
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        println!("{with} lenses with a picture in three dimensions");
    }

    /// Seating a beat sets the world as that beat has it whatever was set before: Run,
    /// Formula, Away, Back and Run again end where Run began, and so does a shot left and
    /// come back to.
    #[test]
    fn seat_is_idempotent_across_beats_and_shots() -> Result<(), String> {
        use film::BeatKind as B;
        let mut app = App::new()?;
        app.view3d = false;
        app.start_movie(film::ReelKind::Full, film::Cue { shot: 0, beat: 0 }, false);
        let n = app.movie().map_or(0, |m| m.reel.len());
        // A shot with every kind of beat: its formulas, its ingredient away and back.
        let mut found = None;
        for shot in 0..n {
            app.seat(film::Cue { shot, beat: 0 }, false);
            let beats: Vec<B> = app
                .movie()
                .map(|m| m.beats.iter().map(|b| b.kind).collect())
                .unwrap_or_default();
            let at = |want: fn(&B) -> bool| beats.iter().position(want);
            if let (Some(f), Some(a), Some(b)) = (
                at(|k| matches!(k, B::Formula(_))),
                at(|k| matches!(k, B::Away(_))),
                at(|k| matches!(k, B::Back(_))),
            ) {
                found = Some((shot, f, a, b));
                break;
            }
        }
        let (shot, f, a, b) = found.ok_or("no shot with formulas and an ingredient")?;
        app.seat(film::Cue { shot, beat: 0 }, false);
        let state = |app: &App| {
            let w = app.world.as_ref().map(|w| (w.index, w.inner.clone()));
            (w, app.node, app.movie().map(|m| m.cue), app.status_line())
        };
        let start = state(&app);
        app.seat(film::Cue { shot, beat: f }, false);
        assert!(app.node.is_some(), "a formula's beat lights its card");
        app.seat(film::Cue { shot, beat: a }, false);
        assert!(app.world.as_ref().is_some_and(|w| !w.has(&[], 0)));
        let away = app.world.as_ref().map(|w| w.inner.clone());
        app.seat(film::Cue { shot, beat: a }, false);
        assert_eq!(
            app.world.as_ref().map(|w| w.inner.clone()),
            away,
            "Away twice"
        );
        app.seat(film::Cue { shot, beat: b }, false);
        assert!(app.world.as_ref().is_some_and(|w| w.has(&[], 0)));
        assert_eq!(app.node, None);
        app.seat(film::Cue { shot, beat: 0 }, false);
        assert_eq!(state(&app), start, "Run after every beat");
        // Away, then off to another shot and back: a new world there, as at the start.
        app.seat(film::Cue { shot, beat: a }, false);
        let other = if shot + 1 < n { shot + 1 } else { 0 };
        app.seat(
            film::Cue {
                shot: other,
                beat: 0,
            },
            false,
        );
        app.seat(film::Cue { shot, beat: 0 }, false);
        assert_eq!(state(&app), start, "a shot come back to");
        Ok(())
    }

    /// Wasm guard: the movie never works out statements (in a browser that work runs on the
    /// frame), however long it plays and however it is sought.
    #[test]
    fn movie_mode_never_runs_said_wasm_guard() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let mut app = movie_app(film::ReelKind::GrandTour, true)?;
        for k in 0..6 {
            ticks(&mut app, &Input::default(), 80);
            let key = if k % 2 == 0 {
                K::ArrowRight
            } else {
                K::ArrowLeft
            };
            ticks(&mut app, &stroke(K2::Named(key), false, false), 1);
            ticks(&mut app, &stroke(K2::Named(K::ArrowRight), true, false), 1);
            ticks(&mut app, &stroke(K2::Named(K::ArrowRight), false, true), 18);
        }
        assert!(app.is_movie());
        assert!(app.said.is_idle_empty(), "the movie worked out statements");
        assert!(
            app.status_line().contains("mode=movie playing=1"),
            "{}",
            app.status_line()
        );
        Ok(())
    }

    /// Seeks in a row (a key held, taps close together, a drag) make one world when they
    /// settle, not one each; a single tap makes its world at once.
    #[test]
    fn debounced_seek_constructs_single_world() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let right = |repeat| stroke(K2::Named(K::ArrowRight), repeat, false);
        let mut app = movie_app(film::ReelKind::GrandTour, false)?;
        ticks(&mut app, &Input::default(), 30);
        let runs = app.runs;
        // A tap: its world at once.
        ticks(&mut app, &right(false), 1);
        assert_eq!(app.runs, runs + 1);
        assert!(
            app.status_line().contains(" film=2 "),
            "{}",
            app.status_line()
        );
        // Held: the shot shown moves on each repeat, no world made until it settles.
        for _ in 0..5 {
            ticks(&mut app, &right(true), 1);
        }
        assert_eq!(app.runs, runs + 1, "a world each repeat");
        let line = app.status_line();
        assert!(
            line.contains(" film=7 ") && line.contains("seeking=1"),
            "{line}"
        );
        ticks(&mut app, &Input::default(), 20);
        assert_eq!(app.runs, runs + 2, "one world when settled");
        let line = app.status_line();
        let want = format!("lens={} ", film::GRAND_TOUR_KEYS[6]);
        assert!(line.contains(&want) && line.contains("seeking=0"), "{line}");
        // Taps in a row: the first at once, the rest one world when quiet.
        ticks(&mut app, &Input::default(), 30);
        for _ in 0..3 {
            ticks(&mut app, &right(false), 1);
        }
        assert_eq!(app.runs, runs + 3);
        ticks(&mut app, &Input::default(), 20);
        assert_eq!(app.runs, runs + 4);
        assert!(
            app.status_line().contains(" film=10 "),
            "{}",
            app.status_line()
        );
        Ok(())
    }

    /// The launch's arguments, as a command line and as a page's address give them; one that
    /// is not one, or a value not one of its, is refused naming it.
    #[test]
    fn launch_args_parser_valid_and_invalid() -> Result<(), String> {
        let parse = |v: &[&str], script| {
            let args: Vec<String> = v.iter().map(|s| (*s).to_owned()).collect();
            parse_launch_args(&args, script)
        };
        let o = parse(&[], false)?;
        assert_eq!(
            (o.mode, o.reel, o.paused),
            (LaunchMode::Movie, film::ReelKind::GrandTour, false)
        );
        assert_eq!(
            parse(&["--mode", "explore"], false)?.mode,
            LaunchMode::Explore
        );
        assert_eq!(parse(&["--explore"], false)?.mode, LaunchMode::Explore);
        assert_eq!(parse(&["mode=way"], false)?.mode, LaunchMode::Way);
        assert_eq!(
            parse(&["--reel", "full"], false)?.reel,
            film::ReelKind::Full
        );
        assert_eq!(parse(&["reel=3d"], false)?.reel, film::ReelKind::Solid3D);
        assert!(parse(&["--paused"], false)?.paused);
        assert!(parse(&["paused=1"], false)?.paused);
        assert!(!parse(&["paused=0"], false)?.paused);
        assert!(parse(&["paused"], false)?.paused);
        assert!(parse(&["--mute"], false)?.mute && parse(&["mute=1"], false)?.mute);
        assert!(parse(&["--fullscreen"], false)?.fullscreen);
        assert!(parse(&["fullscreen=1"], false)?.fullscreen);
        assert_eq!(parse(&["--speed", "1.5"], false)?.speed, Some(1.5));
        assert_eq!(parse(&["speed=0.5"], false)?.speed, Some(0.5));
        assert_eq!(parse(&["--beat", "3"], false)?.beat, Some(3));
        assert_eq!(parse(&["beat=0"], false)?.beat, Some(0));
        assert_eq!(parse(&["--chapter", "3"], false)?.chapter, Some(2));
        assert_eq!(parse(&["chapter=biology"], false)?.chapter, Some(3));
        assert_eq!(parse(&["--scale", "2"], true)?.scale, Some(2.));
        // A place in the Grand Tour keeps it; one not in it, its reel not named, is the full reel.
        let o = parse(&["--lens", "nernst"], false)?;
        assert_eq!(
            (o.reel, o.lens.as_deref()),
            (film::ReelKind::GrandTour, Some("nernst"))
        );
        assert_eq!(parse(&["lens=pendulum"], false)?.reel, film::ReelKind::Full);
        assert_eq!(
            parse(&["--at", "pendulum"], false)?.reel,
            film::ReelKind::Full
        );
        assert_eq!(
            parse(&["--reel", "3d", "lens=pendulum"], false)?.reel,
            film::ReelKind::Solid3D
        );
        assert_eq!(
            parse(&["section=chemistry"], false)?.reel,
            film::ReelKind::GrandTour
        );
        let tour_shelves: Vec<usize> = film::GRAND_TOUR_KEYS
            .iter()
            .filter_map(|k| universe::lens(k))
            .map(universe::shelf)
            .collect();
        if let Some(t) = (0..universe::shelves().len()).find(|t| !tour_shelves.contains(t)) {
            let slug = film::shelf_slug(t);
            let o = parse(&["--section", slug.as_str()], false)?;
            assert_eq!(
                (o.reel, o.reel_given),
                (film::ReelKind::Full, false),
                "{slug}"
            );
            let section = format!("section={slug}");
            let o = parse(&["reel=tour", section.as_str()], false)?;
            assert_eq!(o.reel, film::ReelKind::GrandTour);
        }
        // Refused, naming what is wrong.
        for (args, names) in [
            (&["--speed", "3"][..], "3"),
            (&["--reel", "bogus"][..], "bogus"),
            (&["--wat"][..], "--wat"),
            (&["--mode"][..], "--mode"),
            (&["mode=cinema"][..], "cinema"),
            (&["lens=nope-not-a-lens"][..], "nope-not-a-lens"),
            (&["section=nowhere"][..], "nowhere"),
            (&["paused=maybe"][..], "maybe"),
            (&["movie"][..], "movie"),
            (&["--beat", "-1"][..], "-1"),
            (&["--chapter", "7"][..], "7"),
            (&["--scale", "2"][..], "--scale"),
        ] {
            match parse(args, false) {
                Ok(o) => return Err(format!("{args:?} taken: {o:?}")),
                Err(e) => assert!(e.contains(names), "{args:?}: {e}"),
            }
        }
        Ok(())
    }

    /// A seek straight to a beat without its ingredient runs the world on (boundedly) until
    /// its law is seen to break, rather than showing it at its first instant; seated there
    /// again, nothing more is run.
    #[test]
    fn cold_seek_to_away_warms_up() -> Result<(), String> {
        let mut app = movie_app(film::ReelKind::GrandTour, false)?;
        let n = app.movie().map_or(0, |m| m.reel.len());
        let mut warmed = 0;
        let mut tried = 0;
        for shot in 0..n {
            app.seat(film::Cue { shot, beat: 0 }, false);
            let Some(away) = app.movie().and_then(|m| {
                m.beats
                    .iter()
                    .position(|b| matches!(b.kind, film::BeatKind::Away(_)))
            }) else {
                continue;
            };
            tried += 1;
            app.warmed = usize::MAX;
            app.seat(film::Cue { shot, beat: away }, false);
            let w = app.world.as_ref().ok_or("no world")?;
            let key = w.lens.key;
            assert!(!w.has(&[], 0), "{key}: its ingredient is there");
            assert!(
                app.warmed <= film::COLD_AWAY_MAX_STEPS,
                "{key}: {}",
                app.warmed
            );
            let (rows, held, _) = w.rows();
            assert!(
                app.warmed == film::COLD_AWAY_MAX_STEPS || (rows > 0 && held < rows),
                "{key}: stopped after {} steps with its law holding",
                app.warmed
            );
            warmed += usize::from(app.warmed > 0);
            // Seated there again: already away, nothing run.
            app.warmed = 0;
            app.seat(film::Cue { shot, beat: away }, false);
            assert_eq!(app.warmed, 0, "{key}");
        }
        assert!(tried > 0 && warmed > 0, "{tried} tried, {warmed} warmed");
        Ok(())
    }

    /// The status line says the movie's state in its words, and Explore's at rest.
    #[test]
    fn the_status_line_says_the_movie() -> Result<(), String> {
        let app = App::new()?;
        let line = app.status_line();
        assert!(
            line.ends_with("mode=explore playing=0 paused=0 ended=0 reel=none cue=0.0 beat=none section=none chapter=none speed=1 hold=0 muted=0 picker=0 chrome=0 seeking=0"),
            "{line}"
        );
        let mut app = movie_app(film::ReelKind::GrandTour, false)?;
        let line = app.status_line();
        let lens = format!("lens={} ", film::GRAND_TOUR_KEYS[0]);
        for want in [
            " tour=1 ",
            " film=1 ",
            "mode=movie playing=0 paused=1 ended=0 reel=tour cue=1.1 beat=run ",
            "chapter=mathematics speed=1 hold=0 muted=0 picker=0 chrome=1 seeking=0",
            lens.as_str(),
        ] {
            assert!(line.contains(want), "{want:?} in {line}");
        }
        if let Some(m) = app.movie_mut() {
            m.speed = 1.5;
        }
        assert!(app.status_line().contains(" speed=1.5 "));
        Ok(())
    }

    /// The movie keeps its lines (where it is, the sound) beside Explore's place without
    /// touching it, and the next start reads both.
    #[test]
    fn the_movie_keeps_its_place_beside_explores() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("universe-film-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = App::new()?;
        app.save = Some(dir.join("assembled.txt"));
        let nernst = app.index_of("nernst").ok_or("no nernst")?;
        app.act(Action::Open(nernst));
        app.keep_place();
        app.carry_out();
        app.start_movie(
            film::ReelKind::GrandTour,
            film::Cue { shot: 0, beat: 0 },
            false,
        );
        app.sound.muted = true;
        app.now += Duration::from_secs(2);
        app.keep_place();
        app.carry_out();
        let text = std::fs::read_to_string(dir.join("last.txt")).unwrap_or_default();
        let first = film::GRAND_TOUR_KEYS[0];
        assert!(text.lines().any(|l| l == "lens nernst"), "{text:?}");
        assert!(
            text.lines().any(|l| l == format!("film tour {first} 0")),
            "{text:?}"
        );
        assert!(text.lines().any(|l| l == "mute 1"), "{text:?}");
        let mut again = App::new()?;
        again.save = Some(dir.join("assembled.txt"));
        again.come_back();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(again.world.as_ref().map(|w| w.lens.key), Some("nernst"));
        assert_eq!(
            again.bookmark.map(|b| (b.reel, b.lens_key, b.beat)),
            Some((film::ReelKind::GrandTour, first, 0))
        );
        assert!(again.sound.muted);
        Ok(())
    }

    /// Explore and the movie hand the world to each other: E leaves on the very world shown
    /// (the movie kept), T comes back from the lens shown, the picker never lets a key through.
    #[test]
    fn explore_and_the_movie_hand_over() -> Result<(), String> {
        use window::winit::keyboard::{Key as K2, NamedKey as K};
        let ch = |c: &str| K2::Character(c.into());
        let mut app = movie_app(film::ReelKind::GrandTour, true)?;
        ticks(&mut app, &Input::default(), 10);
        let run = app.world.as_ref().map(|w| w.run);
        ticks(&mut app, &stroke(ch("e"), false, false), 1);
        assert!(!app.is_movie());
        assert_eq!(app.world.as_ref().map(|w| w.run), run, "the same world");
        assert_eq!(
            app.bookmark.map(|b| b.lens_key),
            Some(film::GRAND_TOUR_KEYS[0])
        );
        // Pendulum is not in the tour: T plays it in the full reel.
        let pendulum = app.index_of("pendulum").ok_or("no pendulum")?;
        app.act(Action::Open(pendulum));
        ticks(&mut app, &stroke(ch("t"), false, false), 1);
        let line = app.status_line();
        assert!(
            line.contains("lens=pendulum ") && line.contains("reel=full"),
            "{line}"
        );
        // The picker open: Space is typed, not played; Escape closes it and plays again.
        ticks(&mut app, &stroke(ch("c"), false, false), 1);
        assert!(app.status_line().contains("picker=1 "));
        ticks(&mut app, &stroke(ch("k"), false, false), 1);
        assert_eq!(
            app.movie().map(|m| m.picker.query.clone()),
            Some("k".into())
        );
        assert!(app.status_line().contains("paused=1 "));
        ticks(&mut app, &stroke(K2::Named(K::Escape), false, false), 1);
        let line = app.status_line();
        assert!(
            line.contains("picker=0 ") && line.contains("playing=1 "),
            "{line}"
        );
        // Escape never leaves the movie.
        ticks(&mut app, &stroke(K2::Named(K::Escape), false, false), 1);
        assert!(app.is_movie());
        Ok(())
    }
}
