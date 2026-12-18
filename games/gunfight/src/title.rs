//! The title: a dark band down the picture's left over the scene dimmed,
//! the game's name, and the ways in. Continue, quick play (one click or one
//! Enter) or the same with its place and seed picked, a new world (a name,
//! a seed to type or roll), the kept worlds (played, or deleted once
//! confirmed), the profile's settings, the controls, quit. A world with no
//! one living asks before someone new arrives. Every row is worked by the
//! mouse or by the keys; a row that cannot be chosen says why.
//!
//! Integration (`Play` owns one while no session runs):
//!
//! ```ignore
//! mod title;                                   // main.rs
//! let mut title = Title::new(entries, crate::fresh_seed()).offering(themes, prefs);
//! title.fits(most_scale(window));              // each frame, before `frame`
//! // each frame, instead of the fight's keys; `size`, `cursor` logical
//! // (`Play::on_interface`):
//! match title.frame(input, size, cursor) {
//!     Some(Choice::Quick) => ..,               // a thrown-away round
//!     Some(Choice::Custom { seed, place }) => ..,  // the same, as picked
//!     Some(Choice::New { name, seed, districts }) => ..,  // create, commit, enter
//!     Some(Choice::Load(id)) => ..,            // someone lives there
//!     Some(Choice::Arrive(id)) => ..,          // confirmed new arrival
//!     Some(Choice::Delete(id)) => ..,          // confirmed; delete it
//!     Some(Choice::Quit) => ..,
//!     None => {}
//! }
//! title.draw(&mut quads, size, cursor);        // after the scene's quads
//! title.prefs();                               // the settings as they now are
//! ```
//!
//! `frame` uses up every press, click, typed key and wheel turn of the
//! frame's input, so nothing under the title hears them; give the steps'
//! input nothing while it shows. `draw` lays its own veil, and its own
//! arrow at the cursor (the system's is hidden). When a choice fails, say
//! so with [`Title::error`]: the title stays where it was, the message
//! shown until the next key or click. A deleted world leaves the list at
//! once; if deleting failed, make the title again from what is kept.

mod sandbox;
pub use sandbox::{Ammo, Drill, Injury, Light, Setup, Sky};
use sandbox::Field;

use glam::{Vec2, vec2};
use gunfight_draw::{Quad, text_width};
use window::winit::keyboard::{Key, NamedKey};
use window::{Button, MouseButton};

use crate::bindings::{self, TABLE};
use crate::hud::{DIM, GRID, INK, LINE, RED, SHADE, inside, snap, words};
use crate::kept::Prefs;

const NAME: &str = "GUNFIGHT";
const VEIL: [f32; 4] = [0.0, 0.0, 0.0, 0.5];
const BAND: [f32; 4] = [0.04, 0.04, 0.035, 0.9];
const BRASS: [f32; 4] = [0.78, 0.6, 0.25, 0.95];
const LIT: [f32; 4] = [1.0, 1.0, 1.0, 0.08];
const OFF: [f32; 4] = [0.45, 0.45, 0.42, 0.7];
/// A letter's width (pixels) at scale 1.
const CHAR: f32 = window::font::ADVANCE as f32 * GRID;
/// The longest name and seed typed (letters); where a field's value starts.
const NAME_MOST: usize = 24;
const SEED_MOST: usize = 10;
const VALUE: usize = 8;
const SEED_RANGE: &str = "The seed is a number from 0 to 4294967295.";
/// The places quick play offers with nothing to clear, after the themes.
const DISTRICTS: [&str; 3] = ["street", "block", "town"];
/// The smallest picture every screen is laid out on.
const SMALLEST: (u32, u32) = (400, 240);

/// The most the interface can be enlarged on a window of `size` with
/// every screen still on it.
pub fn most_scale([w, h]: [u32; 2]) -> u32 {
    (w / SMALLEST.0).min(h / SMALLEST.1).clamp(1, 4)
}

const FIRST: [&str; 16] = [
    "Harlow", "Mill", "Ash", "Cold", "Marrow", "Quiet", "Low", "Saint", "Tin", "Black", "Dry",
    "Long", "Elder", "Salt", "Hollow", "Fen",
];
const SECOND: [&str; 12] = [
    "Crossing", "Square", "Junction", "Heights", "Row", "Station", "Park", "Flats", "Docks",
    "Plaza", "Market", "Yards",
];

/// A kept world as the title lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    /// What is known of it, in a line (last played, its date, who lives).
    pub info: String,
    /// No one is under the player's control there.
    pub vacant: bool,
    pub unavailable: bool,
}

/// What the player chose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Ten days out, a new journey.
    Days,
    Quick,
    Sandbox(Setup),
    /// Quick play as picked: its seed (none: a fresh one) and its place (a
    /// theme, a street, block or town; none: drawn by the seed).
    Custom {
        seed: Option<u32>,
        place: Option<String>,
    },
    New {
        name: String,
        seed: u32,
        districts: u32,
    },
    Load(String),
    Arrive(String),
    Delete(String),
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Main,
    Sandbox,
    Equipment,
    Custom,
    Settings,
    New,
    Load,
    /// The controls, at this page.
    Help(usize),
    /// Deleting (or arriving in) the world at `index`.
    Confirm {
        delete: bool,
        index: usize,
        from_load: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Days,
    Continue,
    Quick,
    Custom,
    Sandbox,
    Equipment,
    Field(Field),
    Launch,
    Place,
    Play,
    Settings,
    Volume,
    Motion,
    Scale,
    Contrast,
    NewWorld,
    LoadWorld,
    Help,
    Quit,
    Name,
    Seed,
    Roll,
    Extent,
    AutoName,
    Create,
    Back,
    More,
    Entry(usize),
    Remove(usize),
    Yes,
    No,
}

/// A row: what it does, where it is, what it says, whether it can be chosen.
struct Item {
    act: Act,
    at: Vec2,
    size: Vec2,
    label: String,
    note: String,
    on: bool,
}

type Line = (Vec2, [f32; 4], String);

struct Layout {
    band: f32,
    pad: f32,
    scale: f32,
    rule: f32,
    heading: (Vec2, String),
    items: Vec<Item>,
    /// Each listed world's delete mark.
    removes: Vec<(usize, Vec2, Vec2)>,
    lines: Vec<Line>,
    /// How many worlds the list shows at once.
    visible: usize,
}

/// The title screen.
pub struct Title {
    worlds: Vec<Entry>,
    screen: Screen,
    focus: Act,
    scroll: usize,
    name: String,
    seed: String,
    districts: u32,
    /// The name follows the seed until it is typed over.
    auto: bool,
    rolls: u32,
    /// What quick play can be set in: the themes, then the districts.
    places: Vec<String>,
    /// The place picked: 0 the seed's own draw, else `places` from 1.
    place: usize,
    /// Quick play's seed as typed; empty, a fresh one each time.
    quick_seed: String,
    setup: Setup,
    sandbox_seed: String,
    prefs: Prefs,
    most_scale: u32,
    error: Option<String>,
    seen: Option<Vec2>,
}

impl Title {
    /// The title over `worlds` (most recently played first); `seed` is the
    /// seed a new world is first offered.
    pub fn new(worlds: Vec<Entry>, seed: u32) -> Self {
        let focus = if worlds.first().is_none_or(|w| w.unavailable) {
            Act::Quick
        } else {
            Act::Continue
        };
        Self {
            worlds,
            screen: Screen::Main,
            focus,
            scroll: 0,
            name: suggest(seed),
            seed: seed.to_string(),
            districts: 2,
            auto: true,
            rolls: seed,
            places: DISTRICTS.map(str::to_owned).to_vec(),
            place: 0,
            quick_seed: String::new(),
            setup: Setup::preset(Drill::Practice, seed),
            sandbox_seed: seed.to_string(),
            prefs: Prefs::default(),
            most_scale: 1,
            error: None,
            seen: None,
        }
    }

    /// With quick play's `themes` to pick from, and the profile's settings.
    pub fn offering(mut self, themes: Vec<String>, prefs: Prefs) -> Self {
        let mut places = themes;
        places.retain(|t| !self.places.contains(t));
        places.append(&mut self.places);
        self.places = places;
        self.prefs = prefs;
        self
    }

    /// The settings as they now are.
    pub fn prefs(&self) -> Prefs {
        self.prefs
    }

    /// The window fits the interface enlarged at most `most` times
    /// ([`most_scale`]): no larger size is offered.
    pub fn fits(&mut self, most: u32) {
        self.most_scale = most.max(1);
    }

    /// The seed field of the screen shown.
    fn seed_mut(&mut self) -> &mut String {
        if self.screen == Screen::Sandbox {
            &mut self.sandbox_seed
        } else if self.screen == Screen::Custom {
            &mut self.quick_seed
        } else {
            &mut self.seed
        }
    }

    /// Quick play's place as picked (none: the seed's own draw).
    fn picked(&self) -> Option<&str> {
        let at = self.place.checked_sub(1)?;
        self.places.get(at).map(String::as_str)
    }

    /// Quick play's seed as typed (none: a fresh one), or what is wrong.
    fn quick(&self) -> Result<Option<u32>, &'static str> {
        if self.quick_seed.is_empty() {
            return Ok(None);
        }
        self.quick_seed.parse().map(Some).map_err(|_| SEED_RANGE)
    }

    /// The value of row `act` a choice on (`up`) or back: around the ends,
    /// or (the volume under the arrow keys) stopping at them.
    fn turn(&mut self, act: Act, up: bool, wrap: bool) {
        let step = |at: usize, n: usize| match (up, wrap) {
            (true, true) => (at + 1) % n,
            (false, true) => (at + n - 1) % n,
            (true, false) => (at + 1).min(n - 1),
            (false, false) => at.saturating_sub(1),
        };
        match act {
            Act::Field(field) => self.setup.turn(field, up),
            Act::Place => self.place = step(self.place, self.places.len() + 1),
            Act::Volume => {
                let at = ((self.prefs.volume * 10.0).round() as usize).min(10);
                self.prefs.volume = step(at, 11) as f32 / 10.0;
            }
            Act::Motion => self.prefs.steady = !self.prefs.steady,
            Act::Contrast => self.prefs.contrast = !self.prefs.contrast,
            Act::Scale => {
                let most = self.most_scale;
                self.prefs.scale =
                    step(self.prefs.scale.min(most) as usize, most as usize + 1) as u32;
            }
            _ => {}
        }
    }

    /// Says `message` (a choice that failed) until the next key or click.
    pub fn error(&mut self, message: String) {
        self.error = Some(message);
    }

    /// A frame's input on a picture of `size`, the cursor at `cursor`; what
    /// was chosen, if anything. All of the input's one-shots are used up.
    pub fn frame(
        &mut self,
        input: &mut window::Input,
        size: [u32; 2],
        cursor: Option<Vec2>,
    ) -> Option<Choice> {
        let keys = std::mem::take(&mut input.typed);
        let text = std::mem::take(&mut input.text);
        let click = input.take(Button::Mouse(MouseButton::Left));
        let wheel = input.wheel.get(1).copied().unwrap_or(0.0);
        for b in input.pressed_all().to_vec() {
            input.take(b);
        }
        input.strokes.clear();
        input.clicks.clear();
        input.wheel = [0.0; 2];
        let chord = input.mods.ctrl || input.mods.alt || input.mods.logo;

        if click || !keys.is_empty() {
            self.error = None;
        }
        if cursor != self.seen {
            self.seen = cursor;
            if let Some(c) = cursor {
                let layout = self.layout(size);
                if let Some(item) = layout
                    .items
                    .iter()
                    .find(|i| i.on && inside(c, i.at, i.size))
                {
                    self.focus = item.act;
                }
            }
        }
        if wheel != 0.0 && self.screen == Screen::Load {
            self.walk(wheel < 0.0, size, true);
        }
        if !chord {
            self.typed(&text);
        }
        let mut chosen = None;
        for key in keys {
            if chosen.is_none() {
                chosen = self.key(&key, input.mods.shift, size);
            }
        }
        if let (true, Some(c)) = (click && chosen.is_none(), cursor) {
            let layout = self.layout(size);
            let remove = layout.removes.iter().find(|(_, at, s)| inside(c, *at, *s));
            let item = layout
                .items
                .iter()
                .find(|i| i.on && inside(c, i.at, i.size));
            if let Some((index, ..)) = remove {
                chosen = self.activate(Act::Remove(*index));
            } else if let Some(item) = item {
                self.focus = item.act;
                if !matches!(item.act, Act::Name | Act::Seed) {
                    chosen = self.activate(item.act);
                }
            }
        }
        self.reveal(size);
        chosen
    }

    /// Letters typed into the field in hand.
    fn typed(&mut self, text: &str) {
        let focus = self.focus;
        for c in text.chars() {
            match focus {
                Act::Name if (' '..='~').contains(&c) => {
                    if self.name.chars().count() < NAME_MOST && !(c == ' ' && self.name.is_empty())
                    {
                        self.name.push(c);
                        self.auto = false;
                    }
                }
                Act::Seed if c.is_ascii_digit() && self.seed_mut().len() < SEED_MOST => {
                    self.seed_mut().push(c);
                    self.follow();
                }
                _ => {}
            }
        }
    }

    /// The name after the seed, while no one has typed one.
    fn follow(&mut self) {
        if let (true, Ok(seed)) = (self.auto, self.seed.parse::<u32>()) {
            self.name = suggest(seed);
        }
    }

    fn key(&mut self, key: &Key, shift: bool, size: [u32; 2]) -> Option<Choice> {
        let Key::Named(named) = key else {
            return None;
        };
        let field = matches!(self.focus, Act::Name | Act::Seed);
        match named {
            NamedKey::ArrowUp => self.walk(false, size, false),
            NamedKey::ArrowDown => self.walk(true, size, false),
            NamedKey::Tab => self.walk(!shift, size, false),
            NamedKey::Enter => {
                if field {
                    self.walk(true, size, false);
                } else {
                    return self.activate(self.focus);
                }
            }
            NamedKey::Space if !field => return self.activate(self.focus),
            NamedKey::Escape => self.back(),
            NamedKey::F1 if self.screen == Screen::Main => return self.activate(Act::Help),
            NamedKey::Backspace => match self.focus {
                Act::Name => {
                    self.name.pop();
                    self.auto = false;
                }
                Act::Seed => {
                    self.seed_mut().pop();
                    self.follow();
                }
                _ => {}
            },
            NamedKey::ArrowRight | NamedKey::ArrowLeft
                if matches!(self.screen, Screen::Custom | Screen::Settings | Screen::Sandbox | Screen::Equipment) =>
            {
                let wrap = self.focus != Act::Volume;
                self.turn(self.focus, *named == NamedKey::ArrowRight, wrap);
            }
            NamedKey::Delete => {
                if let Act::Entry(index) = self.focus {
                    return self.activate(Act::Remove(index));
                }
            }
            NamedKey::ArrowRight | NamedKey::ArrowLeft
                if matches!(self.screen, Screen::Help(_)) =>
            {
                return self.activate(Act::More);
            }
            _ => {}
        }
        self.reveal(size);
        None
    }

    /// The rows the keys step through, in order.
    fn order(&self, size: [u32; 2], listed: bool) -> Vec<Act> {
        if self.screen == Screen::Load {
            let worlds = (0..self.worlds.len()).map(Act::Entry);
            let back = (!listed).then_some(Act::Back);
            return worlds.chain(back).collect();
        }
        let items = self.layout(size).items;
        items.iter().filter(|i| i.on).map(|i| i.act).collect()
    }

    /// The focus a row on (`down`) or back, around the ends; among the
    /// listed worlds alone if `listed`, stopping at the ends.
    fn walk(&mut self, down: bool, size: [u32; 2], listed: bool) {
        let order = self.order(size, listed);
        let n = order.len();
        if n == 0 {
            return;
        }
        let next = match order.iter().position(|a| *a == self.focus) {
            Some(i) if listed && down => (i + 1).min(n - 1),
            Some(i) if listed => i.saturating_sub(1),
            Some(i) if down => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
            None if listed => return,
            None => 0,
        };
        if let Some(act) = order.get(next) {
            self.focus = *act;
        }
        self.reveal(size);
    }

    /// The list scrolled to show the world in hand.
    fn reveal(&mut self, size: [u32; 2]) {
        if self.screen != Screen::Load {
            return;
        }
        let visible = self.layout(size).visible.max(1);
        self.scroll = self.scroll.min(self.worlds.len().saturating_sub(visible));
        if let Act::Entry(i) = self.focus {
            if i < self.scroll {
                self.scroll = i;
            } else if i >= self.scroll + visible {
                self.scroll = i + 1 - visible;
            }
        }
    }

    fn show_main(&mut self, focus: Act) {
        self.screen = Screen::Main;
        self.focus = if self.worlds.is_empty() && matches!(focus, Act::Continue | Act::LoadWorld) {
            Act::Quick
        } else {
            focus
        };
    }

    /// A screen back (Esc, or a back row).
    fn back(&mut self) {
        match self.screen {
            Screen::Main => {}
            Screen::Sandbox => self.show_main(Act::Sandbox),
            Screen::Equipment => (self.screen, self.focus) = (Screen::Sandbox, Act::Equipment),
            Screen::Custom => self.show_main(Act::Custom),
            Screen::Settings => self.show_main(Act::Settings),
            Screen::New => self.show_main(Act::NewWorld),
            Screen::Load => self.show_main(Act::LoadWorld),
            Screen::Help(_) => self.show_main(Act::Help),
            Screen::Confirm {
                index,
                from_load: true,
                ..
            } if !self.worlds.is_empty() => {
                self.screen = Screen::Load;
                self.focus = Act::Entry(index.min(self.worlds.len() - 1));
            }
            Screen::Confirm { .. } => self.show_main(Act::Continue),
        }
    }

    /// Entering the world at `index`: at once if someone lives there, else
    /// after asking.
    fn enter(&mut self, index: usize, from_load: bool) -> Option<Choice> {
        let world = self.worlds.get(index)?;
        if world.unavailable {
            self.error = Some(world.info.clone());
            return None;
        }
        if !world.vacant {
            return Some(Choice::Load(world.id.clone()));
        }
        self.screen = Screen::Confirm {
            delete: false,
            index,
            from_load,
        };
        self.focus = Act::Yes;
        None
    }

    /// What is wrong with the new world as typed, if anything.
    fn problem(&self) -> Option<&'static str> {
        if self.name.trim().is_empty() {
            Some("Give the world a name.")
        } else if self.seed.parse::<u32>().is_err() {
            Some(SEED_RANGE)
        } else {
            None
        }
    }

    fn activate(&mut self, act: Act) -> Option<Choice> {
        match act {
            Act::Continue => return self.enter(0, false),
            Act::Days => return Some(Choice::Days),
            Act::Quick => return Some(Choice::Quick),
            Act::Quit => return Some(Choice::Quit),
            Act::Sandbox => (self.screen, self.focus) = (Screen::Sandbox, Act::Field(Field::Preset)),
            Act::Equipment => (self.screen, self.focus) = (Screen::Equipment, Act::Field(Field::Kit)),
            Act::Field(_) => self.turn(act, true, true),
            Act::Launch => match self.sandbox_seed.parse() {
                Ok(seed) => return Some(Choice::Sandbox(Setup { seed, ..self.setup })),
                Err(_) => self.error = Some(SEED_RANGE.into()),
            },
            Act::Custom => (self.screen, self.focus) = (Screen::Custom, Act::Place),
            Act::Settings => (self.screen, self.focus) = (Screen::Settings, Act::Volume),
            Act::Place | Act::Volume | Act::Motion | Act::Scale | Act::Contrast => {
                self.turn(act, true, true);
            }
            Act::Play => match self.quick() {
                Ok(seed) => {
                    let place = self.picked().map(str::to_owned);
                    return Some(Choice::Custom { seed, place });
                }
                Err(problem) => self.error = Some(problem.to_owned()),
            },
            Act::NewWorld => (self.screen, self.focus) = (Screen::New, Act::Name),
            Act::LoadWorld if !self.worlds.is_empty() => {
                (self.screen, self.focus, self.scroll) = (Screen::Load, Act::Entry(0), 0);
            }
            Act::Help => (self.screen, self.focus) = (Screen::Help(0), Act::Back),
            Act::More => {
                if let Screen::Help(page) = self.screen {
                    self.screen = Screen::Help(page.wrapping_add(1));
                }
            }
            Act::Extent => {
                self.districts = match self.districts {
                    1 => 2,
                    2 => 4,
                    _ => 1,
                }
            }
            Act::Roll => {
                self.rolls = roll(self.rolls);
                *self.seed_mut() = self.rolls.to_string();
                self.follow();
            }
            Act::AutoName => {
                self.auto = true;
                self.follow();
            }
            Act::Create => match (self.problem(), self.seed.parse::<u32>()) {
                (None, Ok(seed)) => {
                    let name = self.name.trim().to_owned();
                    return Some(Choice::New {
                        name,
                        seed,
                        districts: self.districts,
                    });
                }
                (problem, _) => self.error = problem.map(str::to_owned),
            },
            Act::Back | Act::No => self.back(),
            Act::Entry(index) => return self.enter(index, true),
            Act::Remove(index) if index < self.worlds.len() => {
                self.screen = Screen::Confirm {
                    delete: true,
                    index,
                    from_load: true,
                };
                self.focus = Act::No;
            }
            Act::Yes => {
                if let Screen::Confirm { delete, index, .. } = self.screen
                    && index < self.worlds.len()
                {
                    if delete {
                        let gone = self.worlds.remove(index);
                        self.back();
                        return Some(Choice::Delete(gone.id));
                    }
                    return self.worlds.get(index).map(|w| Choice::Arrive(w.id.clone()));
                }
            }
            Act::LoadWorld | Act::Remove(_) | Act::Name | Act::Seed => {}
        }
        None
    }

    /// What the row in hand would do, in a sentence.
    fn detail(&self) -> String {
        let first = self.worlds.first();
        match (self.focus, self.screen) {
            (Act::Continue, _) => match first {
                Some(w) if w.vacant => format!(
                    "{}: {} No one lives there now; you would arrive as someone new.",
                    w.name, w.info
                ),
                Some(w) => format!("{}: {}", w.name, w.info),
                None => "No world is kept yet. Make one with New world.".to_owned(),
            },
            (Act::Days, _) => {
                "Ten maps, one life, one sitting, and a different road every time.".to_owned()
            }
            (Act::Quick, _) => "A random fight in a small world, thrown away after.".to_owned(),
            (Act::Sandbox, _) => "Build and replay a fight. No saves or best times.".into(),
            (Act::Field(field), _) => self.setup.hint(field).into(),
            (Act::Equipment, _) => "Change your gear, wound and the opposition.".into(),
            (Act::Launch, _) => "Esc pauses. Restart or change this setup.".into(),
            (Act::Custom, _) => "Quick play in a place and from a seed you pick.".to_owned(),
            (Act::Settings, _) => "Sound, camera, size and contrast: yours, in no world.".into(),
            (Act::Place, _) => match self.picked() {
                None => "Any of the themes, as the seed draws them.".to_owned(),
                Some(p) if DISTRICTS.contains(&p) => {
                    format!("Outbreak in a {p}. No save.")
                }
                Some(p) => format!("Every site of the map is {p}."),
            },
            (Act::Seed, Screen::Custom) => {
                "Empty: a new place each time. The same seed, the same place.".to_owned()
            }
            (Act::Play, _) => match (self.quick(), self.picked().unwrap_or("a random place")) {
                (Err(problem), _) => problem.to_owned(),
                (Ok(Some(seed)), place) => format!("Starts {place} from seed {seed}."),
                (Ok(None), place) => format!("Starts {place} from a fresh seed."),
            },
            (Act::Volume, _) => "How loud everything is. Left and Right change it.".to_owned(),
            (Act::Motion, _) => {
                "Steady centres the camera and turns off tunnel vision.".to_owned()
            }
            (Act::Scale, _) => "How large menus and HUD are. Only sizes the window fits.".into(),
            (Act::Contrast, _) => "High: brighter text on solid backing.".to_owned(),
            (Act::NewWorld, _) => "Loot the city. Stay or take the long way out.".into(),
            (Act::LoadWorld, _) => "Go back to any kept world, or delete one.".to_owned(),
            (Act::Help, _) => "The keys of this menu and of play.".to_owned(),
            (Act::Quit, _) => "Leave the game. No world is changed.".to_owned(),
            (Act::Name, _) => {
                "Clear the road or pack for a detour. Name your city or keep this one.".to_owned()
            }
            (Act::Seed, _) => "A number up to 4294967295. The same seed, the same place.".into(),
            (Act::Roll, _) => "Another seed, picked for you.".to_owned(),
            (Act::Extent, _) => "Change size. Larger towns need more memory and save time.".into(),
            (Act::AutoName, _) => "Take the name the seed suggests.".to_owned(),
            (Act::Create, _) => match self.problem() {
                Some(problem) => problem.to_owned(),
                None => format!("Enter {}. Seed {}.", self.name.trim(), self.seed),
            },
            (Act::Entry(i), _) => self.worlds.get(i).map_or_else(String::new, |w| {
                let vacant = if w.vacant {
                    " No one lives there now."
                } else {
                    ""
                };
                format!("{}: {}{vacant}", w.name, w.info)
            }),
            _ => String::new(),
        }
    }

    /// Where everything is on a picture of this size.
    fn layout(&self, [w, h]: [u32; 2]) -> Layout {
        let (w, h) = (w as f32, h as f32);
        let tight = h < 320.0 || h < 380.0 && matches!(self.screen, Screen::Main | Screen::Sandbox | Screen::Equipment);
        let pad = if tight || w < 400.0 { 12.0 } else { 24.0 };
        let row = if tight && matches!(self.screen, Screen::Main | Screen::Sandbox) {
            LINE - GRID
        } else if tight { LINE } else { LINE + 2.0 * GRID };
        let band = match self.screen {
            Screen::Help(_) => w,
            Screen::Sandbox | Screen::Equipment => w.min(544.0),
            Screen::Load | Screen::Confirm { .. } => w.min(744.0),
            Screen::Main | Screen::New | Screen::Custom | Screen::Settings => w.min(432.0),
        };
        let inner = (band - 2.0 * pad).max(CHAR);
        let cols = ((inner / CHAR) as usize).max(4);
        let mut scale = if tight {
            2.0
        } else if h < 440.0 {
            3.0
        } else {
            4.0
        };
        if tight && matches!(self.screen, Screen::Main | Screen::Sandbox) {
            scale = 1.0;
        }
        while scale > 1.0 && text_width(NAME, GRID * scale) > inner {
            scale -= 1.0;
        }
        let rule = pad + 7.0 * GRID * scale + 3.0 * GRID;
        let top = rule + 4.0 * GRID;
        let foot = h - pad - 7.0 * GRID;
        let mut y = top + row + if tight { 0.0 } else { LINE / 2.0 };
        let mut out = Layout {
            band,
            pad,
            scale,
            rule,
            heading: (vec2(pad, top), String::new()),
            items: Vec::new(),
            removes: Vec::new(),
            lines: Vec::new(),
            visible: 1,
        };
        let put = |items: &mut Vec<Item>, y: &mut f32, act, label: &str, note: String, on| {
            items.push(Item {
                act,
                at: vec2(pad, *y),
                size: vec2(inner, row),
                label: label.to_owned(),
                note,
                on,
            });
            *y += row;
        };
        let kept = !self.worlds.is_empty();
        let mut hint = "Up/Down move   Enter choose   Esc back";
        match self.screen {
            Screen::Main => {
                out.heading.1 = "Ten days out, quick fights or survival".to_owned();
                hint = "Up/Down move   Enter choose";
                let last = self
                    .worlds
                    .first()
                    .map_or("no world yet", |w| w.name.as_str());
                let count = format!("{} kept", self.worlds.len());
                let none = String::new;
                let items = &mut out.items;
                put(items, &mut y, Act::Days, "Ten days out", none(), true);
                put(
                    items,
                    &mut y,
                    Act::Continue,
                    "Continue",
                    last.to_owned(),
                    self.worlds.first().is_some_and(|w| !w.unavailable),
                );
                put(items, &mut y, Act::Quick, "Quick play", none(), true);
                put(
                    items,
                    &mut y,
                    Act::Custom,
                    "Customize quick play",
                    none(),
                    true,
                );
                put(items, &mut y, Act::Sandbox, "Sandbox", none(), true);
                put(
                    items,
                    &mut y,
                    Act::NewWorld,
                    "New world",
                    "Outbreak".into(),
                    true,
                );
                put(items, &mut y, Act::LoadWorld, "Load world", count, kept);
                put(items, &mut y, Act::Settings, "Settings", none(), true);
                put(items, &mut y, Act::Help, "Controls", none(), true);
                put(items, &mut y, Act::Quit, "Quit", none(), true);
            }
            Screen::Sandbox | Screen::Equipment => {
                let main = self.screen == Screen::Sandbox;
                out.heading.1 = if main { "SANDBOX" } else { "SANDBOX / KIT AND OPPOSITION" }.into();
                hint = "Left/Right change   Esc back";
                let items = &mut out.items;
                for &field in Field::rows(main) {
                    let (label, value) = self.setup.row(field);
                    put(items, &mut y, Act::Field(field), label, value, true);
                }
                if main {
                    put(items, &mut y, Act::Seed, "seed", self.sandbox_seed.clone(), true);
                    put(items, &mut y, Act::Roll, "Roll a seed", String::new(), true);
                    put(items, &mut y, Act::Equipment, "Kit and opposition", format!("{} {}", self.setup.enemies, if self.setup.enemies == 1 { "foe" } else { "foes" }), true);
                }
                put(items, &mut y, Act::Launch, "Launch", String::new(), true);
                put(items, &mut y, Act::Back, "Back", String::new(), true);
            }
            Screen::Custom => {
                out.heading.1 = "QUICK PLAY".to_owned();
                hint = "Left/Right change   Enter next   Esc back";
                let place = match self.picked() {
                    None => "random".to_owned(),
                    Some(p) if DISTRICTS.contains(&p) => format!("{p}, outbreak"),
                    Some(p) => p.to_owned(),
                };
                let seed = self.quick_seed.clone();
                let items = &mut out.items;
                put(items, &mut y, Act::Place, "place", place, true);
                put(items, &mut y, Act::Seed, "seed", seed, true);
                put(items, &mut y, Act::Roll, "Roll a seed", String::new(), true);
                put(items, &mut y, Act::Play, "Start", String::new(), true);
                put(items, &mut y, Act::Back, "Back", String::new(), true);
            }
            Screen::Settings => {
                out.heading.1 = "SETTINGS".to_owned();
                hint = "Left/Right change   Esc back";
                let p = self.prefs;
                let volume = format!("{}%", (p.volume * 100.0).round());
                let motion = if p.steady { "steady" } else { "leads the aim" };
                let scale = match p.scale.min(self.most_scale) {
                    0 => "auto".to_owned(),
                    n => format!("{n}x"),
                };
                let contrast = if p.contrast { "high" } else { "normal" };
                let items = &mut out.items;
                put(items, &mut y, Act::Volume, "sound", volume, true);
                put(items, &mut y, Act::Motion, "camera", motion.into(), true);
                put(items, &mut y, Act::Scale, "size", scale, true);
                put(
                    items,
                    &mut y,
                    Act::Contrast,
                    "contrast",
                    contrast.into(),
                    true,
                );
                put(items, &mut y, Act::Back, "Back", String::new(), true);
            }
            Screen::New => {
                out.heading.1 = "NEW WORLD   OUTBREAK".to_owned();
                hint = "type to edit   Enter next   Esc back";
                let none = String::new;
                let items = &mut out.items;
                put(items, &mut y, Act::Name, "name", self.name.clone(), true);
                put(items, &mut y, Act::Seed, "seed", self.seed.clone(), true);
                put(items, &mut y, Act::Roll, "Roll a fresh seed", none(), true);
                put(
                    items,
                    &mut y,
                    Act::AutoName,
                    "Name it after the seed",
                    none(),
                    !self.auto,
                );
                put(
                    items,
                    &mut y,
                    Act::Extent,
                    "size",
                    match self.districts {
                        1 => "One district",
                        2 => "Two districts",
                        _ => "Four districts",
                    }
                    .into(),
                    true,
                );
                put(items, &mut y, Act::Create, "Start outbreak", none(), true);
                put(items, &mut y, Act::Back, "Back", none(), true);
            }
            Screen::Load => {
                hint = "Enter play   Del delete   Esc back";
                let n = self.worlds.len();
                let room = ((foot - LINE / 2.0 - y) / row).floor().max(0.0) as usize;
                let visible = room.saturating_sub(2).clamp(1, n.max(1));
                let first = self.scroll.min(n.saturating_sub(visible));
                let last = (first + visible).min(n);
                out.visible = visible;
                out.heading.1 = format!("LOAD WORLD   {}-{last} of {n}", first + 1);
                let mark = 7.0 * CHAR;
                let wide = NAME_MOST.min(cols.saturating_sub(12));
                for (i, world) in self.worlds.iter().enumerate().skip(first).take(visible) {
                    let vacant = if world.vacant { "vacant. " } else { "" };
                    let note = trunc(
                        &format!("{vacant}{}", world.info),
                        cols.saturating_sub(wide + 13),
                    );
                    out.removes
                        .push((i, vec2(pad + inner - mark, y), vec2(mark, row)));
                    let name = format!("{:<wide$}", trunc(&world.name, wide));
                    put(&mut out.items, &mut y, Act::Entry(i), &name, note, true);
                }
                y += row / 2.0;
                put(
                    &mut out.items,
                    &mut y,
                    Act::Back,
                    "Back",
                    String::new(),
                    true,
                );
            }
            Screen::Help(page) => {
                hint = "Left/Right page   Esc back";
                let mut rows: Vec<(String, String)> = [
                    ("menu: move", "Up Down Tab"),
                    ("menu: choose", "Enter Space click"),
                    ("menu: change a value", "Left Right"),
                    ("menu: back", "Esc"),
                    ("menu: delete a world", "Delete"),
                ]
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect();
                rows.extend(
                    TABLE
                        .iter()
                        .filter(|(_, _, name, _)| !name.is_empty())
                        .map(|(action, _, name, _)| ((*name).to_owned(), bindings::shown(*action))),
                );
                let longest = |f: fn(&(String, String)) -> &String| {
                    rows.iter().map(|r| f(r).chars().count()).max().unwrap_or(0)
                };
                let keys = longest(|r| &r.1).min(cols.saturating_sub(4));
                let names = longest(|r| &r.0).min(cols.saturating_sub(keys + 2));
                let column = names + keys + 5;
                let across = (cols / column).max(1);
                let below = foot - LINE / 2.0 - 2.5 * row;
                let down = (((below - y) / LINE).floor().max(1.0)) as usize;
                let pages = rows.len().div_ceil(across * down).max(1);
                let page = page % pages;
                out.heading.1 = format!("CONTROLS   page {} of {pages}", page + 1);
                let shown = rows.iter().skip(page * across * down).take(across * down);
                for (k, (name, key)) in shown.enumerate() {
                    let x = pad + ((k / down) * column) as f32 * CHAR;
                    let at = vec2(x, y + (k % down) as f32 * LINE);
                    out.lines.push((at, INK, trunc(name, names)));
                    let key = trunc(key, keys);
                    out.lines
                        .push((at + vec2((names + 2) as f32 * CHAR, 0.0), DIM, key));
                }
                y += down as f32 * LINE + row / 2.0;
                put(
                    &mut out.items,
                    &mut y,
                    Act::More,
                    "Next page",
                    String::new(),
                    pages > 1,
                );
                put(
                    &mut out.items,
                    &mut y,
                    Act::Back,
                    "Back",
                    String::new(),
                    true,
                );
            }
            Screen::Confirm { delete, index, .. } => {
                let name = self.worlds.get(index).map_or("", |w| w.name.as_str());
                let (heading, say, yes, no) = if delete {
                    (
                        "DELETE WORLD",
                        format!("Delete {name}? Everything in it is removed for good."),
                        "Delete it for good",
                        "Keep it",
                    )
                } else {
                    (
                        "NEW ARRIVAL",
                        format!(
                            "No one is living in {name}. Someone new arrives there; \
                             the last life stays as it ended."
                        ),
                        "Arrive as someone new",
                        "Not now",
                    )
                };
                out.heading.1 = heading.to_owned();
                for line in wrap(&say, cols) {
                    out.lines.push((vec2(pad, y), INK, line));
                    y += LINE;
                }
                y += row / 2.0;
                let order = if delete {
                    [Act::No, Act::Yes]
                } else {
                    [Act::Yes, Act::No]
                };
                for act in order {
                    let label = if act == Act::Yes { yes } else { no };
                    put(&mut out.items, &mut y, act, label, String::new(), true);
                }
            }
        }
        // Low down: what failed (over the keys' line), and between it and
        // the rows what the row in hand does, where there is room.
        let mut floor = h - pad;
        if y <= foot - LINE / 2.0 && self.error.is_none() {
            out.lines.push((vec2(pad, foot), OFF, trunc(hint, cols)));
            floor = foot - LINE / 2.0;
        }
        if let Some(error) = &self.error {
            let available = ((h - y + LINE - 7.0 * GRID) / LINE) as usize;
            let said: Vec<String> = wrap(error, cols).into_iter().take(available.clamp(1, 3)).collect();
            floor = (floor - said.len() as f32 * LINE).max(y);
            for (i, line) in said.into_iter().enumerate() {
                out.lines
                    .push((vec2(pad, floor + i as f32 * LINE), RED, line));
            }
        }
        let detail = wrap(&self.detail(), cols);
        let from = y + LINE / 2.0;
        if !detail.is_empty() && from + detail.len() as f32 * LINE <= floor {
            for (i, line) in detail.into_iter().enumerate() {
                out.lines
                    .push((vec2(pad, from + i as f32 * LINE), DIM, line));
            }
        }
        out
    }

    /// The title's quads for a picture of `size`, over whatever is under
    /// it; the cursor at `cursor` drawn as an arrow.
    pub fn draw(&self, quads: &mut Vec<Quad>, size: [u32; 2], cursor: Option<Vec2>) {
        let layout = self.layout(size);
        let [w, h] = size;
        let screen = vec2(w as f32, h as f32);
        let (pad, inner) = (layout.pad, layout.band - 2.0 * layout.pad);
        quads.push(Quad::rect(Vec2::ZERO, screen, VEIL));
        quads.push(Quad::rect(Vec2::ZERO, vec2(layout.band, screen.y), BAND));
        if layout.band < screen.x {
            let edge = vec2(layout.band, 0.0);
            quads.push(Quad::rect(edge, vec2(GRID, screen.y), BRASS));
        }
        words(quads, Vec2::splat(pad), layout.scale, INK, NAME);
        quads.push(Quad::rect(
            snap(vec2(pad, layout.rule)),
            vec2(inner, GRID),
            BRASS,
        ));
        let small = matches!(self.screen, Screen::Main);
        let tone = if small { DIM } else { BRASS };
        words(quads, layout.heading.0, 1.0, tone, &layout.heading.1);
        for item in &layout.items {
            let text = item.at + vec2(2.0 * CHAR, (item.size.y - 7.0 * GRID) / 2.0);
            let held = item.act == self.focus && item.on;
            if held {
                quads.push(Quad::rect(snap(item.at), item.size, LIT));
                words(quads, vec2(item.at.x + GRID, text.y), 1.0, BRASS, ">");
            }
            let colour = if item.on { INK } else { OFF };
            if matches!(item.act, Act::Name | Act::Seed) {
                let value = text + vec2(VALUE as f32 * CHAR, 0.0);
                let wide = (item.at.x + item.size.x - value.x + GRID).max(CHAR);
                let field = vec2(value.x - 2.0 * GRID, item.at.y + GRID);
                quads.push(Quad::rect(
                    snap(field),
                    vec2(wide, item.size.y - 2.0 * GRID),
                    LIT,
                ));
                words(quads, text, 1.0, DIM, &item.label);
                let caret = if held { "_" } else { "" };
                if item.note.is_empty() && !held && self.screen == Screen::Custom {
                    words(quads, value, 1.0, OFF, "random");
                }
                words(quads, value, 1.0, INK, &format!("{}{caret}", item.note));
                continue;
            }
            words(quads, text, 1.0, colour, &item.label);
            if !item.note.is_empty() {
                let x = (item.label.chars().count() + 2) as f32 * CHAR;
                words(
                    quads,
                    text + vec2(x, 0.0),
                    1.0,
                    if item.on { DIM } else { OFF },
                    &item.note,
                );
            }
        }
        for (_, at, size) in &layout.removes {
            let over = cursor.is_some_and(|c| inside(c, *at, *size));
            let colour = if over { RED } else { OFF };
            let text = *at + vec2(CHAR / 2.0, (size.y - 7.0 * GRID) / 2.0);
            words(quads, text, 1.0, colour, "delete");
        }
        for (at, colour, line) in &layout.lines {
            words(quads, *at, 1.0, *colour, line);
        }
        if let Some(at) = cursor {
            let at = snap(at);
            for (colour, shift) in [(SHADE, Vec2::splat(GRID)), (INK, Vec2::ZERO)] {
                for row in 0..6u8 {
                    let size = vec2(f32::from(6 - row), 1.0) * GRID;
                    let down = vec2(0.0, f32::from(row) * GRID);
                    quads.push(Quad::rect(at + shift + down, size, colour));
                }
            }
        }
    }
}

/// The seed after `state`, well mixed.
fn roll(state: u32) -> u32 {
    let mut z = state.wrapping_add(0x9E37_79B9);
    z = (z ^ (z >> 16)).wrapping_mul(0x85EB_CA6B);
    z = (z ^ (z >> 13)).wrapping_mul(0xC2B2_AE35);
    z ^ (z >> 16)
}

/// A place's name for `seed`.
fn suggest(seed: u32) -> String {
    let mixed = roll(seed) as usize;
    let first = FIRST.get(mixed % FIRST.len()).copied().unwrap_or("Mill");
    let second = SECOND.get((mixed / FIRST.len()) % SECOND.len()).copied();
    format!("{first} {}", second.unwrap_or("Creek"))
}

/// `text` in at most `most` letters, the cut marked.
fn trunc(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_owned();
    }
    let kept: String = text.chars().take(most.saturating_sub(2)).collect();
    format!("{kept}..").chars().take(most).collect()
}

/// `text` in lines of at most `cols` letters, broken between words.
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        let word = trunc(word, cols);
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= cols => {
                line.push(' ');
                line.push_str(&word);
            }
            _ => lines.push(word),
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [1280, 720];

    fn world(id: &str, vacant: bool) -> Entry {
        Entry {
            id: id.to_owned(),
            name: format!("Town {id}"),
            info: "day 12, late summer".to_owned(),
            vacant,
            unavailable: false,
        }
    }

    fn key(title: &mut Title, named: NamedKey) -> Option<Choice> {
        let mut input = window::Input::default();
        input.typed.push(Key::Named(named));
        title.frame(&mut input, SIZE, None)
    }

    fn typed(title: &mut Title, text: &str) {
        let mut input = window::Input::default();
        input.text.push_str(text);
        assert_eq!(title.frame(&mut input, SIZE, None), None);
    }

    fn click(title: &mut Title, act: Act) -> Option<Choice> {
        let layout = title.layout(SIZE);
        let at = layout
            .items
            .iter()
            .find(|i| i.act == act)
            .map(|i| i.at + i.size / 2.0);
        assert!(at.is_some(), "{act:?} is not on the screen");
        let mut input = window::Input::default();
        input.press(Button::Mouse(MouseButton::Left));
        let chosen = title.frame(&mut input, SIZE, at);
        assert!(input.pressed_all().is_empty(), "the click was left over");
        chosen
    }

    #[test]
    fn quick_play_is_one_click_or_one_enter() {
        let mut title = Title::new(Vec::new(), 7);
        assert_eq!(key(&mut title, NamedKey::Enter), Some(Choice::Quick));
        let mut title = Title::new(vec![world("a", false)], 7);
        assert_eq!(click(&mut title, Act::Quick), Some(Choice::Quick));
    }

    #[test]
    fn continue_goes_to_the_first_world_and_is_off_without_one() {
        let mut title = Title::new(vec![world("a", false), world("b", false)], 7);
        assert_eq!(
            key(&mut title, NamedKey::Enter),
            Some(Choice::Load("a".to_owned()))
        );
        let mut title = Title::new(Vec::new(), 7);
        let layout = title.layout(SIZE);
        let off = |act| layout.items.iter().any(|i| i.act == act && !i.on);
        assert!(off(Act::Continue) && off(Act::LoadWorld));
        // The keys never land on a row that is off.
        for _ in 0..12 {
            assert_eq!(key(&mut title, NamedKey::ArrowDown), None);
            assert!(!matches!(title.focus, Act::Continue | Act::LoadWorld));
        }
    }

    #[test]
    fn a_vacant_world_asks_before_anyone_arrives() {
        let mut title = Title::new(vec![world("a", true)], 7);
        assert_eq!(key(&mut title, NamedKey::Enter), None);
        assert_eq!(key(&mut title, NamedKey::Escape), None);
        assert_eq!(title.screen, Screen::Main);
        assert_eq!(click(&mut title, Act::Continue), None);
        assert_eq!(
            click(&mut title, Act::Yes),
            Some(Choice::Arrive("a".to_owned()))
        );
    }

    #[test]
    fn deleting_asks_and_keeping_is_the_default() {
        let mut title = Title::new(vec![world("a", false), world("b", false)], 7);
        assert_eq!(click(&mut title, Act::LoadWorld), None);
        assert_eq!(key(&mut title, NamedKey::ArrowDown), None);
        assert_eq!(key(&mut title, NamedKey::Delete), None);
        // Enter on the question keeps the world.
        assert_eq!(key(&mut title, NamedKey::Enter), None);
        assert_eq!(title.worlds.len(), 2);
        assert_eq!(title.screen, Screen::Load);
        assert_eq!(key(&mut title, NamedKey::Delete), None);
        assert_eq!(
            click(&mut title, Act::Yes),
            Some(Choice::Delete("b".to_owned()))
        );
        assert_eq!(title.worlds.len(), 1);
        assert_eq!(
            key(&mut title, NamedKey::Enter),
            Some(Choice::Load("a".to_owned()))
        );
    }

    #[test]
    fn the_delete_mark_is_clicked_and_the_last_world_gone_leaves_the_list() {
        let mut title = Title::new(vec![world("a", false)], 7);
        assert_eq!(click(&mut title, Act::LoadWorld), None);
        let mark = title
            .layout(SIZE)
            .removes
            .first()
            .map(|(_, at, s)| *at + *s / 2.0);
        assert!(mark.is_some());
        let mut input = window::Input::default();
        input.press(Button::Mouse(MouseButton::Left));
        assert_eq!(title.frame(&mut input, SIZE, mark), None);
        assert!(matches!(title.screen, Screen::Confirm { delete: true, .. }));
        assert_eq!(
            click(&mut title, Act::Yes),
            Some(Choice::Delete("a".to_owned()))
        );
        assert_eq!(title.screen, Screen::Main);
        assert_eq!(key(&mut title, NamedKey::Enter), Some(Choice::Quick));
    }

    #[test]
    fn outbreak_starts_connected_and_offers_each_extent() {
        let mut title = Title::new(Vec::new(), 7);
        assert_eq!(click(&mut title, Act::NewWorld), None);
        let first = title.districts;
        assert!(first > 1);
        let mut offered = Vec::new();
        for _ in DISTRICTS {
            let Some(Choice::New { districts, .. }) = click(&mut title, Act::Create) else {
                panic!("missing outbreak start");
            };
            offered.push(districts);
            assert_eq!(click(&mut title, Act::Extent), None);
        }
        offered.sort_unstable();
        assert_eq!(offered, [1, 2, 4]);
        assert_eq!(title.districts, first);
    }

    #[test]
    fn a_new_world_takes_its_name_and_seed_as_typed() {
        let mut title = Title::new(Vec::new(), 7);
        assert_eq!(click(&mut title, Act::NewWorld), None);
        assert_eq!(title.focus, Act::Name);
        for _ in 0..NAME_MOST {
            assert_eq!(key(&mut title, NamedKey::Backspace), None);
        }
        typed(&mut title, "Q Home");
        assert_eq!(key(&mut title, NamedKey::Enter), None);
        assert_eq!(title.focus, Act::Seed);
        for _ in 0..SEED_MOST {
            assert_eq!(key(&mut title, NamedKey::Backspace), None);
        }
        // An empty seed makes nothing, and says why.
        assert_eq!(click(&mut title, Act::Create), None);
        assert!(title.error.is_some());
        assert_eq!(click(&mut title, Act::Seed), None);
        typed(&mut title, "4x2");
        let made = click(&mut title, Act::Create);
        assert_eq!(
            made,
            Some(Choice::New {
                name: "Q Home".to_owned(),
                seed: 42,
                districts: 2,
            })
        );
    }

    #[test]
    fn a_rolled_seed_is_fresh_and_names_the_world_until_one_is_typed() {
        let mut title = Title::new(Vec::new(), 7);
        assert_eq!(click(&mut title, Act::NewWorld), None);
        let (seed, name) = (title.seed.clone(), title.name.clone());
        assert_eq!(name, suggest(7));
        assert_eq!(click(&mut title, Act::Roll), None);
        assert_ne!(title.seed, seed);
        assert_eq!(Ok(title.name.clone()), title.seed.parse().map(suggest));
        assert_eq!(click(&mut title, Act::Name), None);
        typed(&mut title, "!");
        let mine = title.name.clone();
        assert_eq!(click(&mut title, Act::Roll), None);
        assert_eq!(title.name, mine);
        assert_eq!(click(&mut title, Act::AutoName), None);
        assert_eq!(Ok(title.name.clone()), title.seed.parse().map(suggest));
        let seed: Result<u32, _> = title.seed.parse();
        let name = title.name.clone();
        let made = click(&mut title, Act::Create);
        assert_eq!(
            seed.ok().map(|seed| Choice::New {
                name,
                seed,
                districts: 2
            }),
            made
        );
    }

    #[test]
    fn typing_on_the_menu_chooses_nothing_and_all_input_is_used_up() {
        let mut title = Title::new(vec![world("a", false)], 7);
        let mut input = window::Input::default();
        for k in [
            window::KeyCode::KeyQ,
            window::KeyCode::KeyR,
            window::KeyCode::Tab,
        ] {
            input.press(Button::Key(k));
        }
        input.text.push_str("qrn");
        input.wheel = [0.0, 3.0];
        assert_eq!(title.frame(&mut input, SIZE, None), None);
        assert!(input.pressed_all().is_empty() && input.text.is_empty());
        assert_eq!(input.wheel, [0.0, 0.0]);
        assert_eq!(title.screen, Screen::Main);
    }

    #[test]
    fn an_error_shows_until_the_next_key() {
        let mut title = Title::new(Vec::new(), 7);
        title.error("the disk is full".to_owned());
        let said = |t: &Title| t.layout(SIZE).lines.iter().any(|(_, c, _)| *c == RED);
        assert!(said(&title));
        assert_eq!(key(&mut title, NamedKey::ArrowDown), None);
        assert!(!said(&title));
    }

    #[test]
    fn every_screen_fits_small_and_large_pictures() {
        let worlds: Vec<Entry> = (0..40).map(|i| world(&i.to_string(), i % 3 == 0)).collect();
        for size in [
            [400, 240],
            [640, 360],
            [960, 540],
            [1280, 720],
            [2560, 1440],
        ] {
            let mut title = Title::new(worlds.clone(), 7);
            let screens = [
                Screen::Main,
                Screen::Custom,
                Screen::Sandbox,
                Screen::Equipment,
                Screen::Settings,
                Screen::New,
                Screen::Load,
                Screen::Help(0),
                Screen::Confirm {
                    delete: true,
                    index: 3,
                    from_load: true,
                },
                Screen::Confirm {
                    delete: false,
                    index: 0,
                    from_load: false,
                },
            ];
            for screen in screens {
                title.screen = screen;
                let layout = title.layout(size);
                let (w, h) = (size[0] as f32, size[1] as f32);
                assert!(
                    layout.items.iter().any(|i| i.on),
                    "{screen:?} has no way on"
                );
                let mut bottom = layout.rule;
                for item in &layout.items {
                    assert!(item.at.y >= bottom, "{screen:?} at {size:?}: rows overlap");
                    bottom = item.at.y + item.size.y;
                    assert!(item.at.x >= 0.0 && item.at.x + item.size.x <= w);
                    assert!(
                        bottom <= h,
                        "{screen:?} at {size:?}: a row is off the picture"
                    );
                }
                for (at, _, line) in &layout.lines {
                    assert!(at.y >= layout.rule && at.y + 7.0 * GRID <= h);
                    assert!(at.x + text_width(line, GRID) <= w, "{line:?} at {size:?}");
                }
                let (mut once, mut twice) = (Vec::new(), Vec::new());
                title.draw(&mut once, size, Some(vec2(30.0, 30.0)));
                title.draw(&mut twice, size, Some(vec2(30.0, 30.0)));
                assert!(once == twice && !once.is_empty());
            }
        }
    }

    fn themed() -> Title {
        let themes = ["open", "market"].map(str::to_owned).to_vec();
        Title::new(Vec::new(), 7).offering(themes, Prefs::default())
    }

    #[test]
    fn customized_quick_play_takes_the_place_and_seed_picked() {
        let mut title = themed();
        assert_eq!(click(&mut title, Act::Custom), None);
        // Untouched, it is quick play as it always was.
        let random = Choice::Custom {
            seed: None,
            place: None,
        };
        assert_eq!(click(&mut title, Act::Play), Some(random));
        assert_eq!(click(&mut title, Act::Place), None);
        assert_eq!(key(&mut title, NamedKey::ArrowRight), None);
        assert_eq!(click(&mut title, Act::Seed), None);
        typed(&mut title, "4x2");
        let picked = Choice::Custom {
            seed: Some(42),
            place: Some("market".to_owned()),
        };
        assert_eq!(click(&mut title, Act::Play), Some(picked));
        // A seed past the largest starts nothing, and says why.
        assert_eq!(click(&mut title, Act::Seed), None);
        typed(&mut title, "99999999");
        assert_eq!(click(&mut title, Act::Play), None);
        assert!(title.error.is_some());
        // Rolled, it is a seed again; the new world's is not touched.
        assert_eq!(click(&mut title, Act::Roll), None);
        assert!(matches!(
            click(&mut title, Act::Play),
            Some(Choice::Custom { seed: Some(_), .. })
        ));
        assert_eq!(title.seed, "7");
    }

    #[test]
    fn every_place_offered_is_a_theme_given_or_a_district_once() {
        let themes = ["open", "town"].map(str::to_owned).to_vec();
        let mut title = Title::new(Vec::new(), 7).offering(themes, Prefs::default());
        assert_eq!(title.places, ["open", "street", "block", "town"]);
        assert_eq!(click(&mut title, Act::Custom), None);
        for _ in 0..=title.places.len() {
            assert_eq!(key(&mut title, NamedKey::ArrowRight), None);
        }
        assert_eq!(title.picked(), None, "the places come around to random");
    }

    #[test]
    fn a_small_window_is_worked_by_the_keys_alone() {
        let size = [400, 240];
        let mut title = themed();
        let press = |title: &mut Title, named| {
            let mut input = window::Input::default();
            input.typed.push(Key::Named(named));
            let chosen = title.frame(&mut input, size, None);
            let layout = title.layout(size);
            let held = layout.items.iter().find(|i| i.act == title.focus && i.on);
            assert!(
                held.is_some_and(|i| i.at.y + i.size.y <= 240.0),
                "{:?} is not on the picture",
                title.focus
            );
            chosen
        };
        while title.focus != Act::Custom {
            assert_eq!(press(&mut title, NamedKey::ArrowDown), None);
        }
        assert_eq!(press(&mut title, NamedKey::Enter), None);
        assert_eq!(press(&mut title, NamedKey::ArrowLeft), None);
        assert_eq!(press(&mut title, NamedKey::ArrowUp), None);
        assert_eq!(press(&mut title, NamedKey::ArrowUp), None);
        assert_eq!(title.focus, Act::Play);
        let town = Choice::Custom {
            seed: None,
            place: Some("town".to_owned()),
        };
        assert_eq!(press(&mut title, NamedKey::Enter), Some(town));
        assert_eq!(press(&mut title, NamedKey::Escape), None);
        assert_eq!((title.screen, title.focus), (Screen::Main, Act::Custom));
    }

    #[test]
    fn settings_change_only_to_what_can_be_had() {
        let mut title = themed();
        title.fits(most_scale([900, 700]));
        assert_eq!(click(&mut title, Act::Settings), None);
        assert_eq!(title.focus, Act::Volume);
        for _ in 0..14 {
            assert_eq!(key(&mut title, NamedKey::ArrowLeft), None);
        }
        assert_eq!(title.prefs().volume, 0.0, "the volume stops at none");
        for _ in 0..14 {
            assert_eq!(key(&mut title, NamedKey::ArrowRight), None);
        }
        assert_eq!(title.prefs().volume, 1.0, "and at full");
        assert_eq!(click(&mut title, Act::Motion), None);
        assert_eq!(click(&mut title, Act::Contrast), None);
        assert!(title.prefs().steady && title.prefs().contrast);
        // 900 by 700 fits the interface twice over, not three times.
        let mut seen = Vec::new();
        for _ in 0..6 {
            assert_eq!(click(&mut title, Act::Scale), None);
            seen.push(title.prefs().scale);
        }
        assert_eq!(seen, [1, 2, 0, 1, 2, 0]);
        assert_eq!(key(&mut title, NamedKey::Escape), None);
        assert_eq!((title.screen, title.focus), (Screen::Main, Act::Settings));
    }

    #[test]
    fn sandbox_edits_only_the_chosen_settings_and_rejects_invalid_seeds() {
        let mut title = themed();
        click(&mut title, Act::Sandbox);
        click(&mut title, Act::Field(Field::Preset));
        let setup = Setup::preset(Drill::Defender, 7);
        assert_eq!(click(&mut title, Act::Launch), Some(Choice::Sandbox(setup)));
        title.edit_sandbox(setup);
        click(&mut title, Act::Field(Field::Weather));
        click(&mut title, Act::Equipment);
        click(&mut title, Act::Field(Field::Count));
        assert_eq!(click(&mut title, Act::Launch), Some(Choice::Sandbox(Setup {
            sky: Sky::Fog, enemies: 2, ..setup
        })));
        key(&mut title, NamedKey::Escape);
        click(&mut title, Act::Seed);
        key(&mut title, NamedKey::Backspace);
        typed(&mut title, "4294967296");
        assert_eq!(click(&mut title, Act::Launch), None);
        assert_eq!(title.error.as_deref(), Some(SEED_RANGE));
        key(&mut title, NamedKey::Escape);
        assert_eq!((title.screen, title.focus), (Screen::Main, Act::Sandbox));
    }

    #[test]
    fn the_list_scrolls_to_the_world_in_hand() {
        let worlds: Vec<Entry> = (0..40).map(|i| world(&i.to_string(), false)).collect();
        let mut title = Title::new(worlds, 7);
        assert_eq!(click(&mut title, Act::LoadWorld), None);
        for _ in 0..39 {
            assert_eq!(key(&mut title, NamedKey::ArrowDown), None);
            let shown = title
                .layout(SIZE)
                .items
                .iter()
                .any(|i| i.act == title.focus);
            assert!(shown, "{:?} is not listed", title.focus);
        }
        assert_eq!(
            key(&mut title, NamedKey::Enter),
            Some(Choice::Load("39".to_owned()))
        );
        assert_eq!(key(&mut title, NamedKey::ArrowDown), None);
        assert_eq!(key(&mut title, NamedKey::Enter), None);
        assert_eq!(title.screen, Screen::Main);
    }
}
