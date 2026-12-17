//! The game as a whole: screens, controls, the flight HUD, sound and memory.

use crate::aces::Aces;
use crate::ai::Tactic;
use crate::assist::{self, Aim, AimMode, Difficulty, intercept_time};
use crate::camera::Chase;
use crate::campaign::{self, Change, FACTIONS, Faction, GRAPPLE_LESSON, LESSONS, SORTIES, Spec};
use crate::chip::{Audio, Wave};
use crate::colour::mix;
use crate::encounters::{Encounters, News};
use crate::flight::{Bird, Controls};
use crate::hud::{self, COOL, DIM, GOLD, HOT, INK, Rect};
use crate::intro::Intro;
use crate::layer::{Layer, text_width};
use crate::mind::Mind;
use crate::music;
use crate::scene::{Drawn, Scene};
use crate::sortie::{
    ENEMY_TEAM, Event, Goal, NEUTRAL_TEAM, Outcome, PLAYER_TEAM, PREY_TEAM, Role, Sortie,
};
use crate::species::{self, Species};
use crate::trials::{self, TRIALS};
use crate::view::View;
use crate::world::{SEASONS, World};
use glam::{Vec3, vec3};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use window::{Button, Capture, Ctx, Input, KeyCode, MouseButton};

pub const DEFAULT_PROMPT: &str = "a windy coast where the falcons nest";

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item {
    Campaign,
    Free,
    Dogfight,
    Trials,
    HowTo,
    Guide,
    Mind,
    AimHelp,
    Difficulty,
    Forget,
    Quit,
}
pub const MENU: [Item; 11] = [
    Item::Campaign,
    Item::Trials,
    Item::Free,
    Item::Dogfight,
    Item::HowTo,
    Item::Guide,
    Item::Mind,
    Item::AimHelp,
    Item::Difficulty,
    Item::Forget,
    Item::Quit,
];

impl Item {
    fn label(self) -> &'static str {
        match self {
            Item::Campaign => "CAMPAIGN",
            Item::Free => "FREE FLIGHT",
            Item::Dogfight => "QUICK DOGFIGHT",
            Item::Trials => "COMBAT TRIALS",
            Item::HowTo => "HOW TO FLY (TUTORIAL)",
            Item::Guide => "FIELD GUIDE",
            Item::Mind => "WHAT THE RIVALS KNOW",
            Item::AimHelp => "AIM ASSIST",
            Item::Difficulty => "DIFFICULTY",
            Item::Forget => "FORGET EVERYTHING",
            Item::Quit => "QUIT",
        }
    }
}

/// What a click does: every screen's drawing lists where its clickable
/// things are (`Game::hits`), and its keys name the same clicks, so mouse
/// and keyboard reach the same actions.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Click {
    /// A menu entry, by place (the main menu's or the pause menu's).
    Entry(usize),
    /// The screen's way on: fly, the next lesson, the map.
    Go,
    /// Fly the same again.
    Again,
    Back,
    /// Steps a choice by -1 or +1: the faction, the trial, the guide's bird.
    Faction(i32),
    Trial(i32),
    Page(i32),
    /// A bird on the pick screen, a page of the tutorial.
    Row(usize),
}

/// What a flight is for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Lesson(usize),
    Free,
    Dogfight,
    Campaign(usize, usize),
    Trial(usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Purpose {
    Campaign,
    Free,
    Dogfight,
    /// The combat trial chosen: any up to the first unwon.
    Trials(usize),
    Lesson(usize),
}

pub enum Screen {
    Intro(Box<Intro>),
    Menu,
    Pick {
        purpose: Purpose,
        faction: usize,
        bird: usize,
    },
    Map,
    HowTo(usize),
    Guide(usize),
    MindPanel,
    Play(Box<Play>),
    Results(Box<Summary>),
}

pub struct Play {
    pub sortie: Sortie,
    pub mode: Mode,
    chase: Chase,
    /// The free-fly camera (F10, as in every game): the flight and the war
    /// wait while it flies.
    fly: view::Flyer,
    /// The pause menu's entry picked, while the flight is paused.
    pub pause: Option<usize>,
    stick: (f32, f32),
    flap_held: f32,
    sweep: f32,
    popups: Vec<(String, f32, u32)>,
    banner: (f32, String),
    pub show_air: bool,
    reading_before: f32,
    pub t: f32,
    last_phase: f32,
    flash: f32,
    /// A landed blow: a brief white flash and a held breath.
    hit_flash: f32,
    slowmo: f32,
    pub coach: Coach,
    pass_watch: Option<PassWatch>,
    pub done_for: f32,
    /// The fight as the HUD should show it (see assist.rs).
    pub aim: Aim,
    /// Free flight's chance meetings (see encounters.rs).
    pub encounters: Option<Encounters>,
    /// The flight music's energy, 0 calm .. 2 fighting, and how long the
    /// fight has wanted another.
    energy: usize,
    energy_t: f32,
}

/// Soaring practice: remembers where the air rose most.
#[derive(Default)]
pub struct Coach {
    samples: VecDeque<(Vec3, f32, f32)>,
    next: f32,
    /// The best lift in the last half minute: where, and how strong.
    pub best: Option<(Vec3, f32)>,
}

/// The closest approach of the current pass, for the explanation afterwards.
#[derive(Clone, Copy)]
struct PassWatch {
    target: usize,
    best: f32,
    /// Where the feet were against the target's flight at the closest point.
    ahead: f32,
    above: f32,
}

pub struct Summary {
    pub won: bool,
    pub mode: Mode,
    pub title: String,
    pub reason: String,
    pub lines: Vec<String>,
    pub reading: (f32, f32),
    t: f32,
}

/// What the game remembers between runs (beside the mind).
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    /// Sorties won per faction.
    pub won: [usize; 4],
    /// How many turns the war has run.
    pub turn: u32,
    /// Advanced manual flight.
    pub manual: bool,
    /// Who holds each of the twelve sites: faction index, or 9 for nobody.
    pub owners: [u8; 12],
    pub lessons: u32,
    pub best_stoop: f32,
    pub aim: AimMode,
    pub difficulty: Difficulty,
    /// Combat trials won, in order.
    pub trials: usize,
    /// Earned in every fight; grows the bird (see trials.rs).
    pub renown: u32,
}

impl Default for Progress {
    fn default() -> Progress {
        let mut owners = [9u8; 12];
        for (i, o) in owners.iter_mut().take(4).enumerate() {
            *o = i as u8;
        }
        Progress {
            won: [0; 4],
            turn: 0,
            manual: false,
            owners,
            lessons: 0,
            best_stoop: 0.0,
            aim: AimMode::Assist,
            difficulty: Difficulty::Normal,
            trials: 0,
            renown: 0,
        }
    }
}

impl Progress {
    pub fn to_text(&self) -> String {
        let won: Vec<String> = self.won.iter().map(|w| w.to_string()).collect();
        let owners: Vec<String> = self.owners.iter().map(|o| o.to_string()).collect();
        format!(
            "eyrie-progress 3\nwon {}\nowners {}\nlessons {}\nbest_stoop {}\nturn {}\nmanual {}\naim {}\ndifficulty {}\ntrials {}\nrenown {}\n",
            won.join(" "),
            owners.join(" "),
            self.lessons,
            self.best_stoop,
            self.turn,
            u8::from(self.manual),
            self.aim.index(),
            self.difficulty.index(),
            self.trials,
            self.renown,
        )
    }

    /// Loads what `to_text` wrote; None if anything is damaged.
    pub fn from_text(text: &str) -> Option<Progress> {
        let mut lines = text.lines();
        if lines.next()? != "eyrie-progress 3" {
            return None;
        }
        // Each line: its field's name, a space, and what `to_text` wrote.
        let mut field = |name: &str| lines.next()?.strip_prefix(name)?.strip_prefix(' ');
        // (In the order the lines are written in.)
        Some(Progress {
            won: list::<usize, 4>(field("won")?)?.map(|w| w.min(SORTIES)),
            owners: list::<u8, 12>(field("owners")?)?.map(|o| if o < 4 { o } else { 9 }),
            lessons: field("lessons")?.parse::<u32>().ok()? & 0x1FF,
            best_stoop: field("best_stoop")?
                .parse::<f32>()
                .ok()
                .filter(|best| best.is_finite())?
                .clamp(0.0, 150.0),
            turn: field("turn")?.parse().ok()?,
            manual: field("manual")?.parse::<u8>().ok()? != 0,
            aim: AimMode::from_index(field("aim")?.parse().ok()?),
            difficulty: Difficulty::from_index(field("difficulty")?.parse().ok()?),
            trials: field("trials")?.parse::<usize>().ok()?.min(TRIALS.len()),
            renown: field("renown")?.parse().ok()?,
        })
    }
}

/// `N` numbers, a space between each: None for more, fewer or anything else.
fn list<T: std::str::FromStr, const N: usize>(text: &str) -> Option<[T; N]> {
    let all: Option<Vec<T>> = text.split(' ').map(|x| x.parse().ok()).collect();
    all?.try_into().ok()
}

/// What the menu does only when asked twice.
#[derive(Clone, Copy, PartialEq)]
enum Confirm {
    Forget,
    Quit,
}

pub struct Game {
    pub prompt: String,
    pub seed: u64,
    pub screen: Screen,
    pub mind: Mind,
    pub progress: Progress,
    pub faction: usize,
    pub bird: usize,
    pick: usize,
    art: View,
    /// The window-sized 2D layer: menus and the HUD, drawn over the world.
    out: Layer,
    /// The GPU that draws the world and `out` over it; `None` in the
    /// headless runner.
    gfx: Option<crate::gfx::Gfx>,
    /// Wheel travel not yet a whole step.
    wheel: f32,
    audio: Audio,
    mind_file: SaveFile,
    progress_file: SaveFile,
    aces_file: SaveFile,
    shadow_file: SaveFile,
    backdrop: World,
    menu_t: f32,
    /// What the menu has been asked once and waits to be asked again.
    confirm: Option<Confirm>,
    pub show_mind: bool,
    pub aces: Aces,
    /// What the last turn of the war did, for the map.
    changes: Vec<Change>,
    /// Where the last frame drew its clickable things, and what each does.
    hits: Vec<(Rect, Click)>,
    /// The pointer over the window, when it is free to point.
    cursor: Option<[f32; 2]>,
    /// How the pointer is held: free on every screen but flight.
    pointer: Capture,
}

/// Keep a write destination only for a missing file or a successful load.
/// Scripted runs have no directory and never read or write.
struct SaveFile(Option<PathBuf>);

impl SaveFile {
    fn load<T>(
        dir: Option<&Path>,
        name: &str,
        parse: impl FnOnce(&str) -> Option<T>,
    ) -> (Self, Option<T>) {
        let Some(dir) = dir else {
            return (Self(None), None);
        };
        let path = dir.join(name);
        match window::data::read_known(&path) {
            Ok(None) => return (Self(Some(path)), None),
            Ok(Some(text)) => {
                if let Some(value) = parse(&text) {
                    return (Self(Some(path)), Some(value));
                }
                eprintln!("eyrie: invalid save {}; not overwriting", path.display());
            }
            Err(e) => eprintln!("eyrie: cannot read {e}; not overwriting"),
        }
        (Self(None), None)
    }

    fn save(&self, text: impl FnOnce() -> String) {
        if let Some(path) = &self.0
            && let Err(e) = window::data::write_whole(path, text().as_bytes())
        {
            eprintln!("eyrie: {}: {e}", path.display());
        }
    }
}

/// Every bird that can be flown outside the campaign.
pub const PLAYABLE: [Species; 7] = [
    species::PEREGRINE,
    species::GOLDEN_EAGLE,
    species::CROW,
    species::RAVEN,
    species::SKUA,
    species::TAWNY_OWL,
    species::BARN_OWL,
];

fn faction_of(sp: &Species) -> Faction {
    FACTIONS
        .iter()
        .copied()
        .find(|f| f.birds().iter().any(|b| b.name == sp.name))
        .unwrap_or(Faction::Eyries)
}

impl Game {
    pub fn new(prompt: String, dir: Option<PathBuf>, audio: Audio) -> Game {
        let seed = seed::from_text(&prompt);
        let dir = dir.as_deref();
        let (mind_file, mind) = SaveFile::load(dir, "mind.txt", |t| Mind::from_text(t, seed));
        let (progress_file, progress) = SaveFile::load(
            dir,
            &format!("progress_{seed:016x}.txt"),
            Progress::from_text,
        );
        audio.set_song(Some(&music::intro_song(seed)));
        let backdrop = World::new(seed, 1);
        let (aces_file, aces) = SaveFile::load(dir, "aces.txt", Aces::from_text);
        let (shadow_file, shadow) =
            SaveFile::load(dir, "shadow.txt", crate::aces::Shadow::from_text);
        let mut aces = aces.unwrap_or_default();
        aces.shadow = shadow.unwrap_or_default();
        Game {
            prompt,
            seed,
            screen: Screen::Intro(Box::new(Intro::new(seed, &backdrop))),
            mind: mind.unwrap_or_else(|| Mind::new(seed)),
            progress: progress.unwrap_or_default(),
            faction: 0,
            bird: 0,
            pick: 0,
            art: View::new(seed),
            out: Layer::default(),
            gfx: None,
            wheel: 0.0,
            audio,
            mind_file,
            progress_file,
            aces_file,
            shadow_file,
            backdrop,
            menu_t: 0.0,
            confirm: None,
            show_mind: false,
            aces,
            changes: Vec::new(),
            hits: Vec::new(),
            cursor: None,
            pointer: Capture::Off,
        }
    }

    pub fn save(&self) {
        self.mind_file.save(|| self.mind.to_text());
        self.aces_file.save(|| self.aces.to_text());
        self.shadow_file.save(|| self.aces.shadow.to_text());
        self.progress_file.save(|| self.progress.to_text());
    }

    #[cfg(test)]
    pub fn play_mut(&mut self) -> Option<&mut Play> {
        match &mut self.screen {
            Screen::Play(p) => Some(p),
            _ => None,
        }
    }

    #[cfg(test)]
    pub fn summary(&self) -> Option<&Summary> {
        match &self.screen {
            Screen::Results(s) => Some(s),
            _ => None,
        }
    }

    fn open_menu(&mut self) {
        self.screen = Screen::Menu;
        self.pick = 0;
        self.confirm = None;
        self.audio.set_song(Some(&music::menu_song(self.seed)));
        self.audio.sustain(0, Wave::Noise, 0.0, 0.0);
    }

    /// The pick screen for `purpose`, on the faction and the bird last flown.
    fn picking(&self, purpose: Purpose) -> Screen {
        Screen::Pick {
            purpose,
            faction: self.faction,
            bird: self.bird,
        }
    }

    fn species(&self) -> Species {
        let f = Faction::from_index(self.faction);
        f.birds()
            .get(self.bird)
            .copied()
            .unwrap_or(species::PEREGRINE)
    }

    /// The campaign sortie this faction is up to.
    pub fn next_spec(&self) -> Option<Spec> {
        let f = Faction::from_index(self.faction);
        let k = self.progress.won.get(self.faction).copied().unwrap_or(0);
        campaign::sorties(f).get(k).cloned()
    }

    pub fn start(&mut self, mode: Mode, sp: Species) {
        let sp = if mode == Mode::Lesson(GRAPPLE_LESSON) {
            species::GOLDEN_EAGLE
        } else {
            sp
        };
        let (mut sortie, banner) = match mode {
            Mode::Lesson(k) => {
                let world = World::new(self.seed, 1);
                let (title, text) = LESSONS.get(k).copied().unwrap_or(("", ""));
                (campaign::lesson(k, world, sp), format!("{title}: {text}"))
            }
            Mode::Free => (
                campaign::free_flight(World::new(self.seed, 1), sp, self.seed),
                "FREE FLIGHT: the valley is yours. R shows the air.".to_string(),
            ),
            Mode::Dogfight => {
                let me = faction_of(&sp);
                let foe = match me {
                    Faction::Eyries => species::RAVEN,
                    Faction::Parliament => species::PEREGRINE,
                    Faction::Salt => species::PEREGRINE,
                    Faction::Dusk => species::CROW,
                };
                let s = campaign::dogfight(World::new(self.seed, 1), sp, foe, self.seed);
                let name = s.actors.get(1).map(|a| a.name.clone()).unwrap_or_default();
                (
                    s,
                    format!(
                        "DOGFIGHT: {name} the {} wants your ridge. Break its nerve before it breaks yours.",
                        foe.name.to_lowercase()
                    ),
                )
            }
            Mode::Trial(k) => {
                let world = World::new(self.seed ^ 0x7121, 1 + k % 3);
                let Some(s) = trials::build(k, world, sp, self.seed) else {
                    return;
                };
                let t = TRIALS
                    .get(k)
                    .map(|t| (t.title, t.brief))
                    .unwrap_or(("", ""));
                (s, format!("TRIAL {}: {}: {}", k + 1, t.0, t.1))
            }
            Mode::Campaign(f, k) => {
                let specs = campaign::sorties(Faction::from_index(f));
                let Some(spec) = specs.get(k) else { return };
                let world = World::new(self.seed ^ k as u64, spec.season);
                let help = campaign::support(&self.progress.owners, f, spec);
                (
                    campaign::build(spec, world, sp, self.seed ^ k as u64, help),
                    format!("{}: {}", spec.title, spec.brief),
                )
            }
        };
        // Named rivals fly with an evolved aim, if one has earned it.
        if let Some(best) = self.aces.champion() {
            for a in &mut sortie.actors {
                if a.role == Role::Rival && a.team == ENEMY_TEAM {
                    a.ace = Some(best.clone());
                }
            }
        }
        sortie.tuning = self.progress.difficulty.tuning();
        trials::upgrades(self.progress.renown).apply(&mut sortie);
        for a in &mut sortie.actors {
            if a.team == ENEMY_TEAM {
                a.nerve *= sortie.tuning.foe_resolve;
                a.resolve = a.nerve;
            }
        }
        sortie.cycle_lock();
        self.mind.begin();
        self.mind.hunts += 1;
        let season = sortie.world.season;
        let chase = sortie.player().map(|p| Chase::new(&p.bird));
        let Some(chase) = chase else { return };
        let energy = usize::from(!matches!(mode, Mode::Free | Mode::Lesson(_)));
        self.audio
            .set_song(Some(&music::flight_song(self.seed, season, energy)));
        self.audio.play(music::SELECT);
        self.screen = Screen::Play(Box::new(Play {
            sortie,
            mode,
            chase,
            fly: view::Flyer::default(),
            pause: None,
            stick: (0.0, 0.0),
            flap_held: 0.0,
            sweep: 0.0,
            popups: Vec::new(),
            banner: (9.0, banner),
            show_air: false,
            reading_before: self.mind.reading(),
            t: 0.0,
            last_phase: 0.0,
            flash: 0.0,
            hit_flash: 0.0,
            slowmo: 0.0,
            coach: Coach::default(),
            pass_watch: None,
            done_for: 0.0,
            aim: Aim::default(),
            encounters: (mode == Mode::Free).then(|| Encounters::new(self.seed)),
            energy,
            energy_t: 0.0,
        }));
    }

    /// A menu line: settings show their current value.
    pub fn menu_label(&self, item: Item) -> String {
        match item {
            Item::AimHelp => self.progress.aim.label().to_string(),
            Item::Trials => format!(
                "COMBAT TRIALS ({}/{} WON, RENOWN {})",
                self.progress.trials,
                TRIALS.len(),
                self.progress.renown
            ),
            Item::Difficulty => self.progress.difficulty.label().to_string(),
            _ => item.label().to_string(),
        }
    }

    fn update_menu(
        &mut self,
        input: &Input,
        dt: f32,
        click: Option<Click>,
        hover: Option<Click>,
    ) -> Flow {
        self.menu_t += dt;
        self.backdrop.step(dt);
        let n = MENU.len();
        let up = any(input, &UP) || input.wheel[1] > 0.0;
        let down = any(input, &DOWN) || input.wheel[1] < 0.0;
        let pointed = match click.or(hover) {
            Some(Click::Entry(i)) if i < n => Some(i),
            _ => None,
        };
        let was = self.pick;
        if up || down {
            self.pick = if up {
                (self.pick + n - 1) % n
            } else {
                (self.pick + 1) % n
            };
        }
        if let Some(i) = pointed {
            self.pick = i;
        }
        if self.pick != was || up || down {
            self.confirm = None;
            self.audio.play(music::CLICK);
        }
        if input.key_pressed(KeyCode::Escape) {
            match self.confirm.take() {
                Some(Confirm::Forget) => {}
                Some(Confirm::Quit) => {
                    self.save();
                    return Flow::Exit;
                }
                None => {
                    self.confirm = Some(Confirm::Quit);
                    self.audio.play(music::CLICK);
                }
            }
        }
        if any(input, &CHOOSE) || matches!(click, Some(Click::Entry(_))) {
            self.audio.play(music::SELECT);
            match MENU.get(self.pick).copied().unwrap_or(Item::Campaign) {
                Item::Campaign => self.screen = self.picking(Purpose::Campaign),
                Item::Free => self.screen = self.picking(Purpose::Free),
                Item::Dogfight => self.screen = self.picking(Purpose::Dogfight),
                Item::Trials => {
                    let next = self.progress.trials.min(TRIALS.len() - 1);
                    self.screen = self.picking(Purpose::Trials(next));
                }
                Item::HowTo => self.screen = Screen::HowTo(0),
                Item::Guide => self.screen = Screen::Guide(0),
                Item::Mind => self.screen = Screen::MindPanel,
                Item::AimHelp => {
                    self.progress.aim = self.progress.aim.next();
                    self.save();
                }
                Item::Difficulty => {
                    self.progress.difficulty = self.progress.difficulty.next();
                    self.save();
                }
                Item::Forget => {
                    if self.confirm.take() == Some(Confirm::Forget) {
                        self.mind = Mind::new(self.seed);
                        self.progress = Progress::default();
                        self.aces = Aces::default();
                        self.save();
                        self.audio.play(music::CONFUSED);
                    } else {
                        self.confirm = Some(Confirm::Forget);
                    }
                }
                Item::Quit => {
                    if self.confirm.replace(Confirm::Quit) == Some(Confirm::Quit) {
                        self.save();
                        return Flow::Exit;
                    }
                }
            }
        }
        Flow::Running
    }

    fn update_pick(
        &mut self,
        input: &Input,
        click: Option<Click>,
        mut purpose: Purpose,
        mut faction: usize,
        mut bird: usize,
    ) {
        let birds = |f: usize| Faction::from_index(f).birds().len().max(1);
        let lr = step(input, &AFTER, &BEFORE)
            + match click {
                Some(Click::Faction(d)) => d,
                _ => 0,
            };
        let ud = step(input, &DOWN, &UP);
        if lr != 0 {
            faction = (faction as i32 + lr).rem_euclid(4) as usize;
            bird = bird.min(birds(faction) - 1);
            self.audio.play(music::CLICK);
        }
        if ud != 0 {
            bird = (bird as i32 + ud).rem_euclid(birds(faction) as i32) as usize;
            self.audio.play(music::CLICK);
        }
        if let Some(Click::Row(i)) = click
            && i < birds(faction)
        {
            bird = i;
            self.audio.play(music::CLICK);
        }
        if let Purpose::Trials(trial) = &mut purpose {
            let most = self.progress.trials.min(TRIALS.len() - 1);
            let step = step(input, &[KeyCode::KeyE], &[KeyCode::KeyQ])
                + match click {
                    Some(Click::Trial(d)) => d,
                    _ => 0,
                };
            if step != 0 {
                *trial = (*trial as i32 + step).clamp(0, most as i32) as usize;
                self.audio.play(music::CLICK);
            }
        }
        self.screen = Screen::Pick {
            purpose,
            faction,
            bird,
        };
        if input.key_pressed(KeyCode::Escape) || click == Some(Click::Back) {
            if matches!(purpose, Purpose::Lesson(_)) {
                self.screen = Screen::HowTo(0);
            } else {
                self.open_menu();
            }
            return;
        }
        if any(input, &CHOOSE) || click == Some(Click::Go) {
            self.faction = faction;
            self.bird = bird;
            let sp = self.species();
            self.audio.play(music::SELECT);
            match purpose {
                Purpose::Campaign => self.screen = Screen::Map,
                Purpose::Free => self.start(Mode::Free, sp),
                Purpose::Dogfight => self.start(Mode::Dogfight, sp),
                Purpose::Trials(k) => self.start(Mode::Trial(k), sp),
                Purpose::Lesson(k) => self.start(Mode::Lesson(k), sp),
            }
        }
    }

    fn update_map(&mut self, input: &Input, click: Option<Click>) {
        if input.key_pressed(KeyCode::Escape) || click == Some(Click::Back) {
            self.screen = self.picking(Purpose::Campaign);
            return;
        }
        if any(input, &CHOOSE) || click == Some(Click::Go) {
            let k = self.progress.won.get(self.faction).copied().unwrap_or(0);
            if k < SORTIES {
                let sp = self.species();
                self.start(Mode::Campaign(self.faction, k), sp);
            }
        }
    }

    fn controls(play: &mut Play, input: &Input, dt: f32, manual: bool) -> Controls {
        // The mouse is a stick that drifts back to centre.
        let back = (-dt * 1.4).exp();
        // (Raw motion, or a drag where the platform will not hold the pointer.)
        let [mx, my] = view::Look::motion(input);
        play.stick.0 = (play.stick.0 * back + mx * 0.006).clamp(-1.0, 1.0);
        play.stick.1 = (play.stick.1 * back + my * 0.006).clamp(-1.0, 1.0);
        if input.wheel[1] != 0.0 {
            play.sweep = (play.sweep + input.wheel[1] * -0.15).clamp(0.0, 0.6);
        }
        let roll = (input.axis(KeyCode::KeyD, KeyCode::KeyA)
            + input.axis(KeyCode::ArrowRight, KeyCode::ArrowLeft)
            + play.stick.0)
            .clamp(-1.0, 1.0);
        let pull = (input.axis(KeyCode::KeyS, KeyCode::KeyW)
            + input.axis(KeyCode::ArrowDown, KeyCode::ArrowUp)
            + play.stick.1)
            .clamp(-1.0, 1.0);
        let flap = input.key(KeyCode::Space) || input.held(LEFT);
        play.flap_held = if flap { play.flap_held + dt } else { 0.0 };
        let tuck = if input.key(KeyCode::ShiftLeft) || input.key(KeyCode::ShiftRight) {
            1.0
        } else {
            play.sweep
        };
        Controls {
            bank: roll * 1.4,
            roll,
            pull,
            load: None,
            tuck,
            flap: if flap { 1.0 } else { 0.0 },
            burst: play.flap_held > 0.6,
            brake: if input.key(KeyCode::ControlLeft) {
                1.0
            } else {
                0.0
            },
            yaw: input.axis(KeyCode::KeyE, KeyCode::KeyQ),
            talons: input.key(KeyCode::KeyF) || input.held(RIGHT),
            manual,
        }
    }

    fn update_play(
        &mut self,
        input: &Input,
        dt: f32,
        click: Option<Click>,
        hover: Option<Click>,
    ) -> Flow {
        let Screen::Play(play) = &mut self.screen else {
            return Flow::Running;
        };
        if input.key_pressed(KeyCode::Escape) || input.pressed(MIDDLE) {
            play.pause = if play.pause.is_some() { None } else { Some(0) };
            self.audio.play(music::CLICK);
            return Flow::Running;
        }
        if play.pause.is_none() {
            let from = play.chase.eye();
            let world = &play.sortie.world;
            let flying = play
                .fly
                .frame(input, &view::Look::default(), from, dt, |x, z| {
                    world.surface(x, z)
                })
                .is_some();
            if flying {
                return Flow::Running;
            }
        }
        if let Some(pick) = &mut play.pause {
            let n = PAUSE_ITEMS;
            let (up, down) = (any(input, &UP), any(input, &DOWN));
            if up || down {
                *pick = (*pick + if up { n - 1 } else { 1 }) % n;
            }
            if let Some(Click::Entry(i)) = click.or(hover)
                && i < n
            {
                *pick = i;
            }
            if any(input, &CHOOSE) || matches!(click, Some(Click::Entry(_))) {
                match *pick {
                    0 => play.pause = None,
                    1 => {
                        let (mode, sp) = (
                            play.mode,
                            play.sortie
                                .player()
                                .map(|p| p.bird.sp)
                                .unwrap_or(species::PEREGRINE),
                        );
                        self.start(mode, sp);
                    }
                    2 => play.show_air = !play.show_air,
                    3 => self.progress.manual = !self.progress.manual,
                    4 => {
                        self.progress.aim = self.progress.aim.next();
                        self.save();
                    }
                    _ => {
                        self.save();
                        self.open_menu();
                    }
                }
            }
            return Flow::Running;
        }
        play.t += dt;
        if input.key_pressed(KeyCode::KeyX) {
            self.progress.manual = !self.progress.manual;
            self.audio.play(music::CLICK);
        }
        if input.key_pressed(KeyCode::KeyR) {
            play.show_air = !play.show_air;
        }
        if input.key_pressed(KeyCode::KeyM) {
            self.show_mind = !self.show_mind;
        }
        if input.key_pressed(KeyCode::KeyT) {
            play.sortie.cycle_lock();
        }
        if input.key_pressed(KeyCode::KeyC) {
            play.sortie.call();
        }
        if input.key_pressed(KeyCode::KeyG) {
            self.progress.aim = self.progress.aim.next();
            self.audio.play(music::CLICK);
            play.popups
                .push((self.progress.aim.label().to_string(), 2.0, COOL));
        }
        let ctrl = Game::controls(play, input, dt, self.progress.manual);
        let ctrl = assist::steer(
            &play.sortie,
            ctrl,
            self.progress.aim,
            &play.sortie.tuning,
            &mut play.aim,
        );
        play.aim.age(dt);
        // A rival newly committed to a pass at you: say who and from where,
        // once per pass however its attack flickers, and one warning a frame.
        let mut warned = false;
        for t in &play.aim.threats {
            if play.aim.announced.iter().any(|a| a.0 == t.who) {
                continue;
            }
            play.aim.announced.push((t.who, 4.0));
            let name = play
                .sortie
                .actors
                .get(t.who)
                .map(|a| a.name.clone())
                .unwrap_or_default();
            warned = true;
            play.popups
                .push((format!("{name} ATTACKING FROM {}", t.side), 2.0, HOT));
        }
        if warned {
            self.audio.play(music::WARN);
        }
        // About a second out, once per pass: which way to break.
        let due = play
            .aim
            .threats
            .iter()
            .find(|t| {
                t.seconds.is_some_and(|x| (0.3..1.3).contains(&x))
                    && !play.aim.cued.contains(&t.who)
            })
            .map(|t| t.who);
        if let Some(who) = due
            && let Some(words) = assist::break_from(&play.sortie, who)
        {
            play.aim.cued.push(who);
            self.audio.play(music::KEK);
            play.popups.push((format!("{words} NOW"), 1.2, HOT));
        }
        // The music follows the fight: calm when nothing is near, driving
        // when something is on you. It rises quickly and settles slowly,
        // and changes on a bar line.
        let base = usize::from(!matches!(play.mode, Mode::Free | Mode::Lesson(_)));
        let want = {
            let s = &play.sortie;
            let me = s.player().map(|p| p.bird.pos);
            let near = me.is_some_and(|at| {
                s.actors.iter().skip(1).any(|a| {
                    a.active() && a.team == ENEMY_TEAM && (a.bird.pos - at).length() < 400.0
                })
            });
            let held = s.grips.iter().any(|g| g.a == 0 || g.b == 0);
            if !play.aim.threats.is_empty() || held || !play.aim.hurt_from.is_empty() {
                2
            } else if near {
                base.max(1)
            } else {
                base
            }
        };
        play.energy_t = if want == play.energy {
            0.0
        } else {
            play.energy_t + dt
        };
        let rising = want > play.energy;
        let ready = play.energy_t > if rising { 0.6 } else { 8.0 };
        let on_bar = self.audio.song_beats() % 4.0 < 0.12;
        if ready && (on_bar || play.energy_t > 3.0) {
            play.energy = want;
            play.energy_t = 0.0;
            self.audio.set_song(Some(&music::flight_song(
                self.seed,
                play.sortie.world.season,
                want,
            )));
        }
        // A landed blow holds the moment; the physics takes the same steps.
        let sim_dt = if play.slowmo > 0.0 { dt * 0.3 } else { dt };
        play.slowmo = (play.slowmo - dt).max(0.0);
        play.sortie.update(sim_dt, ctrl, &mut self.mind);
        if let Some(news) = play
            .encounters
            .as_mut()
            .and_then(|e| e.step(&mut play.sortie, dt))
        {
            match news {
                News::Begins(words) => {
                    self.audio.play(music::WARN);
                    play.banner = (8.0, words);
                }
                News::Won(words, renown) => {
                    self.audio.play(music::WIN);
                    let before = trials::upgrades(self.progress.renown);
                    self.progress.renown = self.progress.renown.saturating_add(renown);
                    play.popups
                        .push((format!("{words}: RENOWN +{renown}"), 4.0, GOLD));
                    for g in trials::upgrades(self.progress.renown).gained(before) {
                        play.popups.push((g, 5.0, GOLD));
                    }
                    // Grown mid-flight: the new strength applies next flight.
                }
                News::Left(words) => play.popups.push((words, 3.0, DIM)),
            }
        }
        if play.sortie.respawn {
            play.sortie.respawn_player();
            self.mind.begin();
            if let Some(p) = play.sortie.player() {
                play.chase = Chase::new(&p.bird);
            }
        }
        Game::coach_step(play);
        Game::watch_pass(play);
        // Camera.
        let look = if input.key(KeyCode::Tab) {
            play.sortie
                .lock
                .and_then(|l| play.sortie.actors.get(l))
                .map(|a| a.bird.pos)
        } else {
            None
        };
        if let Some(p) = play.sortie.actors.first() {
            let look = if input.key(KeyCode::KeyV) {
                Some(p.bird.pos - p.bird.path() * 30.0)
            } else {
                look
            };
            // A locked pair is framed by its middle, not by a bird whirling round it.
            let focus = play
                .sortie
                .grips
                .iter()
                .find(|g| g.a == 0 || g.b == 0)
                .and_then(|g| {
                    let a = play.sortie.actors.get(g.a)?;
                    let b = play.sortie.actors.get(g.b)?;
                    Some((a.bird.pos + b.bird.pos) * 0.5)
                })
                .unwrap_or_else(|| p.prev + (p.bird.pos - p.prev) * play.sortie.blend());
            play.chase
                .follow_look(&play.sortie.world, &p.bird, focus, look, dt);
            // Wingbeats and wind.
            let b = &p.bird;
            let phase = b.flap_phase / std::f32::consts::TAU;
            if phase.floor() > play.last_phase.floor() {
                self.audio.play(music::WINGBEAT);
            }
            play.last_phase = phase;
            let v = b.tele.airspeed;
            self.audio.sustain(
                0,
                Wave::Noise,
                400.0 + v * 30.0,
                ((v - 6.0) / 80.0).clamp(0.0, 1.0).powf(1.5) * 0.25,
            );
        }
        // Events become sound and words.
        let events: Vec<Event> = std::mem::take(&mut play.sortie.events);
        for e in events {
            let name = |i: usize| {
                play.sortie
                    .actors
                    .get(i)
                    .map(|a| a.name.clone())
                    .unwrap_or_default()
            };
            match e {
                Event::Strike {
                    by,
                    on,
                    clean,
                    speed,
                } => {
                    self.audio
                        .play(if clean { music::STRIKE } else { music::PUFF });
                    if by == 0 || on == 0 {
                        play.slowmo = if clean { 0.22 } else { 0.1 };
                        play.chase.kick(if clean { 0.7 } else { 0.35 });
                        if by == 0 {
                            play.hit_flash = if clean { 0.18 } else { 0.1 };
                            play.aim.hit = 0.6;
                            play.aim.hit_clean = clean;
                            self.audio.play(music::HIT_CONFIRM);
                        }
                    }
                    if on == 0
                        && let (Some(me), Some(them)) =
                            (play.sortie.actors.first(), play.sortie.actors.get(by))
                    {
                        let dir = (them.bird.pos - me.bird.pos).normalize_or_zero();
                        play.aim.hurt_from.push((dir, 2.5));
                    }
                    let text = if by == 0 {
                        format!(
                            "{} {} AT {:.0} M/S",
                            if clean {
                                "CLEAN STRIKE ON"
                            } else {
                                "GLANCING BLOW ON"
                            },
                            name(on),
                            speed
                        )
                    } else if on == 0 {
                        play.flash = 0.6;
                        format!(
                            "{} {} YOU",
                            name(by),
                            if clean { "STRUCK" } else { "CLIPPED" }
                        )
                    } else {
                        format!("{} HIT {}", name(by), name(on))
                    };
                    play.popups
                        .push((text, 2.5, if on == 0 { HOT } else { GOLD }));
                }
                Event::Collision => {
                    self.audio.play(music::PUFF);
                }
                Event::Pass { by, on, miss, loss } => {
                    if by == 0 || on == 0 {
                        self.audio.play(music::KEK);
                        play.chase.kick(0.2);
                        let who = if by == 0 {
                            format!("CLOSE PASS ON {}", name(on))
                        } else {
                            format!("{} PASSED YOU", name(by))
                        };
                        play.popups.push((
                            format!("{who}: {miss:.1} M, NERVE -{loss:.0}"),
                            2.0,
                            if on == 0 { HOT } else { INK },
                        ));
                    }
                }
                Event::Caught { by } => {
                    self.audio.play(music::CHIME);
                    if by == 0 {
                        play.popups.push(("PREY TAKEN".to_string(), 2.5, GOLD));
                    }
                }
                Event::Dropped { by } => {
                    play.popups
                        .push((format!("{} DROPPED ITS CATCH", name(by)), 2.5, COOL))
                }
                Event::Locked { a, b } => {
                    self.audio.play(music::STRIKE);
                    self.audio.play(music::LOCKED);
                    if a == 0 || b == 0 {
                        play.slowmo = 0.25;
                        play.chase.kick(0.5);
                    }
                    play.popups.push((
                        format!("{} AND {} HAVE LOCKED TALONS", name(a), name(b)),
                        3.0,
                        GOLD,
                    ));
                }
                Event::Unlocked {
                    a,
                    b,
                    by,
                    turns,
                    fell,
                } => {
                    self.audio.play(music::PUFF);
                    let who = match by {
                        Some(0) => "YOU LET GO".to_string(),
                        Some(i) => format!("{} LET GO", name(i)),
                        None => "THE GRIP TORE".to_string(),
                    };
                    if a == 0 || b == 0 {
                        play.popups.push((
                            format!("{who}: {turns:.1} TURNS, {fell:.0} M FALLEN"),
                            5.0,
                            COOL,
                        ));
                    }
                }
                Event::Banked => {
                    self.audio.play(music::CHIME);
                    play.popups.push((
                        "LEFT AT THE LEDGE: GO BACK FOR MORE".to_string(),
                        3.0,
                        GOLD,
                    ));
                }
                Event::Stolen { by, own } => {
                    self.audio.play(music::STOLEN);
                    play.popups.push((
                        if by == 0 && own {
                            "RECOVERED IT".to_string()
                        } else if by == 0 {
                            "CAUGHT IT IN THE AIR".to_string()
                        } else {
                            format!("{} TOOK THE CATCH", name(by))
                        },
                        2.5,
                        GOLD,
                    ));
                }
                Event::DrivenOff(i) => {
                    if play.aim.target == Some(i) || play.sortie.lock == Some(i) {
                        play.aim.kill = 1.5;
                    }
                    self.audio.play(music::DROVE_OFF);
                    play.popups
                        .push((format!("{} IS BREAKING OFF", name(i)), 3.0, GOLD));
                }
                // The player's own fall is told by the crash that follows.
                Event::Downed(0) => {}
                Event::Downed(i) => {
                    if play.aim.target == Some(i) || play.sortie.lock == Some(i) {
                        play.aim.kill = 1.5;
                    }
                    play.popups.push((format!("{} IS DOWN", name(i)), 3.0, HOT));
                }
                Event::Crashed(why) => {
                    self.audio.play(music::CRASH);
                    self.audio.play(music::CRASH_THUMP);
                    play.popups
                        .push((format!("YOU {}", why.to_uppercase()), 3.0, HOT));
                }
                Event::Call => {
                    self.audio.play(music::CAW);
                    play.popups
                        .push(("YOU CALL YOUR KIN".to_string(), 1.5, COOL));
                }
                Event::Ring(k) => {
                    self.audio.play(music::LOCKED);
                    play.popups.push((format!("RING {}", k + 1), 1.2, INK));
                }
                Event::Technique(t) => play.popups.push((t, 4.0, COOL)),
                Event::Covering { by, from } => {
                    self.audio.play(music::CAW);
                    play.popups.push((
                        format!("{} IS COVERING YOU FROM {}", name(by), name(from)),
                        2.5,
                        COOL,
                    ));
                }
                Event::Shaken(i) => play.popups.push((
                    format!("WITH {} BROKEN, ITS BIRDS LOSE HEART", name(i)),
                    3.0,
                    GOLD,
                )),
                Event::Goal => self.audio.play(music::WIN),
            }
        }
        for p in &mut play.popups {
            p.1 -= dt;
        }
        play.popups.retain(|p| p.1 > 0.0);
        while play.popups.len() > 4 {
            play.popups.remove(0);
        }
        play.banner.0 -= dt;
        play.flash = (play.flash - dt).max(0.0);
        play.hit_flash = (play.hit_flash - dt).max(0.0);
        if play.sortie.outcome != Outcome::Running {
            play.done_for += dt;
            if play.done_for > 2.5 {
                self.finish();
            }
        }
        Flow::Running
    }

    /// Soaring lessons: remembers the air flown through, so the coach can
    /// say where it was strongest.
    fn coach_step(play: &mut Play) {
        if !matches!(play.sortie.goal, Goal::Soar { .. }) {
            return;
        }
        let Some(p) = play.sortie.player() else {
            return;
        };
        if play.t < play.coach.next {
            return;
        }
        play.coach.next = play.t + 0.25;
        play.coach
            .samples
            .push_back((p.bird.pos, p.bird.tele.air_up, play.t));
        while play
            .coach
            .samples
            .front()
            .is_some_and(|s| play.t - s.2 > 30.0)
        {
            play.coach.samples.pop_front();
        }
        play.coach.best = play
            .coach
            .samples
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|s| (s.0, s.1))
            .filter(|s| s.1 > 0.5);
    }

    /// After a pass at the aimed bird, says how it missed: the numbers a
    /// pilot needs to correct the next one, feet open or not.
    fn watch_pass(play: &mut Play) {
        let s = &play.sortie;
        let aimed = play.aim.target;
        let Some(p) = s.player() else { return };
        let Some((i, a)) = aimed.and_then(|i| s.actors.get(i).map(|a| (i, a))) else {
            play.pass_watch = None;
            return;
        };
        let rel = p.bird.feet() - a.bird.pos;
        let d = rel.length();
        let mut w = play
            .pass_watch
            .filter(|w| w.target == i)
            .unwrap_or(PassWatch {
                target: i,
                best: f32::MAX,
                ahead: 0.0,
                above: 0.0,
            });
        if d < w.best {
            let along = a.bird.path();
            w.best = d;
            w.ahead = rel.dot(along);
            w.above = rel.y;
        } else if d > w.best + 4.0 && w.best < 16.0 {
            let say = |v: f32, plus: &str, minus: &str| {
                format!("{:.1} {}", v.abs(), if v > 0.0 { plus } else { minus })
            };
            let text = format!(
                "MISSED BY {:.1} M: {}, {}",
                w.best,
                say(w.above, "HIGH", "LOW"),
                say(w.ahead, "EARLY", "LATE")
            );
            play.popups.push((text, 4.0, COOL));
            play.pass_watch = None;
            return;
        }
        play.pass_watch = Some(w);
    }

    fn finish(&mut self) {
        let Screen::Play(play) = &mut self.screen else {
            return;
        };
        let runs = std::mem::take(&mut play.sortie.shadow);
        self.aces.add_flight(self.seed, runs);
        let Screen::Play(play) = &self.screen else {
            return;
        };
        let s = &play.sortie;
        let won = s.outcome == Outcome::Won;
        let reason = match &s.outcome {
            Outcome::Lost(r) => r.clone(),
            _ => String::new(),
        };
        let st = s.stats;
        let m = &s.moves;
        let mut lines = vec![
            format!(
                "TOP SPEED {:.0} M/S ({:.0} KM/H)   PEAK LOAD {:.1} G",
                st.top_speed,
                st.top_speed * 3.6,
                st.top_g
            ),
            format!(
                "TIME {:.0} S, FLAPPING {:.0}%",
                st.seconds,
                100.0 * st.flapping / st.seconds.max(1.0)
            ),
            format!(
                "STRIKES {} ({} CLEAN)   TAKEN {}   CAUGHT {}   STOLEN {}   DROVE OFF {}",
                st.strikes, st.clean, st.taken, st.caught, st.stolen, st.driven
            ),
            format!(
                "STOOPS {}   ZOOMS {}   WINGOVERS {}   BREAKS {}   THERMALS {}   RIDGE {}",
                m.stoops, m.zooms, m.wingovers, m.breaks, m.thermals, m.ridges
            ),
        ];
        let title = match play.mode {
            Mode::Lesson(k) => LESSONS.get(k).map(|l| l.0).unwrap_or("LESSON").to_string(),
            Mode::Free => "FREE FLIGHT".to_string(),
            Mode::Dogfight => "QUICK DOGFIGHT".to_string(),
            Mode::Trial(k) => format!(
                "TRIAL {}: {}",
                k + 1,
                TRIALS.get(k).map(|t| t.title).unwrap_or("")
            ),
            Mode::Campaign(f, k) => campaign::sorties(Faction::from_index(f))
                .get(k)
                .map(|x| x.title)
                .unwrap_or("SORTIE")
                .to_string(),
        };
        let mode = play.mode;
        let reading = (play.reading_before, self.mind.reading());
        // Renown from every fight; what it grows the bird into.
        let mut earned = trials::renown(s, won);
        if won && !matches!(mode, Mode::Free | Mode::Lesson(_)) {
            for (name, bonus) in trials::medals(s) {
                lines.push(format!("MEDAL: {name} +{bonus}"));
                earned += bonus;
            }
        }
        if earned > 0 && !matches!(mode, Mode::Free | Mode::Lesson(_)) {
            let before = trials::upgrades(self.progress.renown);
            self.progress.renown = self.progress.renown.saturating_add(earned);
            lines.push(format!(
                "RENOWN +{earned} ({} IN ALL)",
                self.progress.renown
            ));
            lines.extend(trials::upgrades(self.progress.renown).gained(before));
        }
        match mode {
            Mode::Trial(k) if won => {
                self.progress.trials = self.progress.trials.max(k + 1).min(TRIALS.len());
                if self.progress.trials >= TRIALS.len() {
                    lines.push("EVERY TRIAL WON: THE VALLEY KNOWS YOUR NAME.".to_string());
                }
            }
            Mode::Lesson(k) if won => self.progress.lessons |= 1 << k.min(8),
            Mode::Campaign(f, k) => {
                let specs = campaign::sorties(Faction::from_index(f));
                if let Some(spec) = specs.get(k) {
                    if won && let Some(w) = self.progress.won.get_mut(f) {
                        *w = (*w).max(k + 1).min(SORTIES);
                    }
                    // The war moves on, won or lost.
                    self.progress.turn = self.progress.turn.saturating_add(1);
                    self.changes = campaign::war_turn(
                        self.seed,
                        self.progress.turn,
                        &mut self.progress.owners,
                        f,
                        won,
                        spec.site,
                    );
                    let names = campaign::sites(&s.world);
                    for c in &self.changes {
                        lines.push(format!(
                            "{} TOOK {}",
                            Faction::from_index(c.to as usize).name(),
                            names.get(c.site).map(|x| x.name).unwrap_or("")
                        ));
                    }
                }
                if self.progress.won.get(f).copied().unwrap_or(0) >= SORTIES && won {
                    lines.push(format!(
                        "THE SEASONS ARE YOURS: {} RULE THE VALLEY.",
                        Faction::from_index(f).name()
                    ));
                }
            }
            _ => {}
        }
        self.progress.best_stoop = self.progress.best_stoop.max(m.best_stoop);
        self.save();
        self.audio
            .set_song(Some(&music::results_song(self.seed, won)));
        self.audio.sustain(0, Wave::Noise, 0.0, 0.0);
        self.screen = Screen::Results(Box::new(Summary {
            won,
            mode,
            title,
            reason,
            lines,
            reading,
            t: 0.0,
        }));
    }

    fn update_results(&mut self, input: &Input, dt: f32, click: Option<Click>) {
        let Screen::Results(s) = &mut self.screen else {
            return;
        };
        s.t += dt;
        if s.t < 0.6 {
            return;
        }
        let mode = s.mode;
        let won = s.won;
        let act = if input.key_pressed(KeyCode::KeyR) {
            Some(Click::Again)
        } else if input.key_pressed(KeyCode::Escape) {
            Some(Click::Back)
        } else if any(input, &CHOOSE) {
            Some(Click::Go)
        } else {
            click
        };
        let sp = self.species();
        match (act, mode) {
            (Some(Click::Again), _) => self.start(mode, sp),
            (Some(Click::Go | Click::Back), Mode::Campaign(..)) => {
                self.screen = Screen::Map;
                self.audio.set_song(Some(&music::menu_song(self.seed)));
            }
            (Some(Click::Go), Mode::Lesson(k)) if won && k + 1 < LESSONS.len() => {
                self.start(Mode::Lesson(k + 1), sp);
            }
            (Some(Click::Go), Mode::Trial(k)) if won && k + 1 < TRIALS.len() => {
                self.start(Mode::Trial(k + 1), sp);
            }
            (Some(Click::Go | Click::Back), _) => self.open_menu(),
            _ => {}
        }
    }
}

impl window::Game for Game {
    fn open(&mut self, ctx: &mut Ctx) -> Result<(), String> {
        // A window, or a script's offscreen frames; tests' headless runs
        // draw nothing.
        if ctx.window().is_some() || ctx.offscreen().is_some() {
            self.gfx = Some(crate::gfx::Gfx::open(ctx)?);
            self.art.bake = true;
        }
        Ok(())
    }

    fn resized(&mut self, _ctx: &mut Ctx, size: [u32; 2]) {
        if let Some(gfx) = &mut self.gfx
            && let Err(e) = gfx.resized(size)
        {
            eprintln!("{e}");
        }
    }

    /// The game moves on by the frame's real time: the menus, the flight and
    /// the war all take a `dt` (at most 0.1 s).
    fn frame(&mut self, ctx: &mut Ctx, input: &mut Input, dt: f32) {
        // The wheel counts in whole steps, a touchpad's travel saved up.
        self.wheel += input.wheel[1];
        input.wheel[1] = self.wheel.trunc();
        self.wheel -= input.wheel[1];
        if let Flow::Exit = self.update(input, dt) {
            ctx.exit();
        }
        // In flight the mouse is the stick; everywhere else it points.
        let want = match &self.screen {
            Screen::Play(p) if p.pause.is_none() => Capture::Locked,
            _ => Capture::Off,
        };
        if want != self.pointer {
            ctx.capture(want);
            self.pointer = want;
        }
    }

    fn render(&mut self, ctx: &mut Ctx, _blend: f32) -> Result<(), String> {
        let [w, h] = ctx.size().map(|v| v.max(1));
        let mut out = Layer::new(w as usize, h as usize);
        self.draw(&mut out);
        let shown = match &mut self.gfx {
            Some(gfx) => gfx.render(ctx, &self.art.shot, &out.paint),
            None => Ok(()),
        };
        self.out = out;
        shown
    }

    fn close(&mut self, ctx: &mut Ctx) {
        self.save();
        ctx.exit();
    }
}

/// The menus' slow circle over the valley at `t` seconds: where the eye is
/// and what it looks at.
pub fn menu_eye(w: &World, t: f32) -> (Vec3, Vec3) {
    let c = w.mouth();
    let a = t * 0.03;
    let x = c.x + a.cos() * 900.0;
    let z = c.z - 600.0 + a.sin() * 900.0;
    let ground = [
        (0.0, 0.0),
        (150.0, 0.0),
        (-150.0, 0.0),
        (0.0, 150.0),
        (0.0, -150.0),
    ]
    .iter()
    .map(|(dx, dz)| w.surface(x + dx, z + dz))
    .fold(w.surface(c.x, c.z), f32::max);
    (vec3(x, ground + 260.0, z), vec3(c.x, 120.0, c.z - 900.0))
}

/// Whether the game goes on after an update.
enum Flow {
    Running,
    Exit,
}

/// The keys every screen moves and chooses by.
const UP: [KeyCode; 2] = [KeyCode::ArrowUp, KeyCode::KeyW];
const DOWN: [KeyCode; 2] = [KeyCode::ArrowDown, KeyCode::KeyS];
const BEFORE: [KeyCode; 2] = [KeyCode::ArrowLeft, KeyCode::KeyA];
const AFTER: [KeyCode; 2] = [KeyCode::ArrowRight, KeyCode::KeyD];
const CHOOSE: [KeyCode; 2] = [KeyCode::Enter, KeyCode::Space];

/// Whether any of `keys` was pressed this frame.
fn any(input: &Input, keys: &[KeyCode]) -> bool {
    keys.iter().any(|k| input.key_pressed(*k))
}

/// 1, -1 or 0 from this frame's presses of two sets of keys.
fn step(input: &Input, plus: &[KeyCode], minus: &[KeyCode]) -> i32 {
    i32::from(any(input, plus)) - i32::from(any(input, minus))
}

const LEFT: Button = Button::Mouse(MouseButton::Left);
const RIGHT: Button = Button::Mouse(MouseButton::Right);
const MIDDLE: Button = Button::Mouse(MouseButton::Middle);

/// Entries on the pause menu (`pause_items`).
const PAUSE_ITEMS: usize = 6;

/// The pause menu's entries, in order; `update_play` acts on them by place.
fn pause_items(play: &Play, manual: bool, aim: AimMode) -> [&'static str; PAUSE_ITEMS] {
    [
        "RESUME",
        "RESTART",
        if play.show_air {
            "SHOW THE AIR: ON"
        } else {
            "SHOW THE AIR: OFF"
        },
        if manual {
            "FLIGHT: ADVANCED (NO BANK HOLD, NO STALL MARGIN, NO LOAD LIMIT)"
        } else {
            "FLIGHT: ASSISTED"
        },
        aim.label(),
        "QUIT TO MENU",
    ]
}

impl Game {
    /// The picture last drawn, window-sized.
    /// Lands are baked as with a GPU (timing the GPU frame headless).
    #[cfg(test)]
    pub fn bake_lands(&mut self) {
        self.art.bake = true;
    }

    /// Draws a frame as `render` does: the 2D layer into `out` (emptied
    /// first, keeping its size), and the world's description for the GPU,
    /// returned.
    #[cfg(test)]
    pub fn draw_frame(&mut self, out: &mut Layer) -> &mut crate::gfx::Shot {
        *out = Layer::new(out.w, out.h);
        self.draw(out);
        &mut self.art.shot
    }

    #[cfg(test)]
    pub fn picture(&self) -> &Layer {
        &self.out
    }

    /// Where the last frame drew its clickable things.
    #[cfg(test)]
    pub fn hits(&self) -> &[(Rect, Click)] {
        &self.hits
    }

    /// The screen a frame's clickable things belong to: when it changes, the
    /// last frame's are stale until the next draw.
    fn screen_key(&self) -> (std::mem::Discriminant<Screen>, bool) {
        let paused = matches!(&self.screen, Screen::Play(p) if p.pause.is_some());
        (std::mem::discriminant(&self.screen), paused)
    }

    fn update(&mut self, input: &Input, dt: f32) -> Flow {
        self.aces.poll();
        let before = self.screen_key();
        self.cursor = match self.pointer {
            Capture::Off => input.cursor,
            _ => None,
        };
        let under = self.cursor.and_then(|c| {
            self.hits
                .iter()
                .find(|(r, _)| hud::inside(*r, c))
                .map(|(_, k)| *k)
        });
        let click = under.filter(|_| input.pressed(LEFT));
        // Only a moving pointer takes the highlight from the keys.
        let hover = under.filter(|_| input.cursor_delta != [0.0; 2]);
        let flow = self.update_screen(input, dt, click, hover);
        if self.screen_key() != before {
            self.hits.clear();
        }
        flow
    }

    fn update_screen(
        &mut self,
        input: &Input,
        dt: f32,
        click: Option<Click>,
        hover: Option<Click>,
    ) -> Flow {
        let back = input.key_pressed(KeyCode::Escape) || click == Some(Click::Back);
        match &mut self.screen {
            Screen::Intro(intro) => {
                self.backdrop.step(dt);
                intro.update(dt, &self.backdrop);
                if intro.done() || !input.pressed_all().is_empty() {
                    self.open_menu();
                }
            }
            Screen::Menu => return self.update_menu(input, dt, click, hover),
            Screen::Pick {
                purpose,
                faction,
                bird,
            } => {
                let (p, f, b) = (*purpose, *faction, *bird);
                self.menu_t += dt;
                self.update_pick(input, click, p, f, b);
            }
            Screen::Map => {
                self.menu_t += dt;
                self.update_map(input, click);
            }
            Screen::HowTo(page) => {
                self.menu_t += dt;
                let n = LESSONS.len() + 1;
                *page = (*page as i32 + step(input, &DOWN, &UP)).rem_euclid(n as i32) as usize;
                if let Some(Click::Row(i)) = click {
                    *page = i.min(n - 1);
                }
                let page = *page;
                let go = any(input, &CHOOSE) || click == Some(Click::Go);
                if back {
                    self.open_menu();
                } else if go && page > 0 {
                    self.screen = self.picking(Purpose::Lesson(page - 1));
                }
            }
            Screen::Guide(page) => {
                self.menu_t += dt;
                let n = PLAYABLE.len() as i32;
                let (next, last) = (
                    [KeyCode::ArrowRight, KeyCode::KeyD, KeyCode::ArrowDown],
                    [KeyCode::ArrowLeft, KeyCode::KeyA, KeyCode::ArrowUp],
                );
                let step = step(input, &next, &last)
                    + match click {
                        Some(Click::Page(d)) => d,
                        _ => 0,
                    };
                *page = (*page as i32 + step).rem_euclid(n) as usize;
                if back || input.key_pressed(KeyCode::Enter) {
                    self.open_menu();
                }
            }
            Screen::MindPanel => {
                self.menu_t += dt;
                if !input.pressed_all().is_empty() {
                    self.open_menu();
                }
            }
            Screen::Play(_) => return self.update_play(input, dt, click, hover),
            Screen::Results(_) => self.update_results(input, dt, click),
        }
        Flow::Running
    }

    fn draw(&mut self, out: &mut Layer) {
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();
        // The world goes to the GPU (`self.art.shot`); the 2D layer drawn
        // over it goes into `out`.
        match &mut self.screen {
            Screen::Intro(intro) => {
                intro.render(out, &mut self.art, &self.backdrop);
                if let Screen::Intro(intro) = &self.screen {
                    intro.captions(out, &self.prompt);
                }
            }
            Screen::Play(play) => {
                draw_flight(out, &mut self.art, play);
                match play.pause {
                    Some(pick) => {
                        let items = pause_items(play, self.progress.manual, self.progress.aim);
                        draw_pause(out, pick, &items, &mut hits);
                    }
                    None => draw_hud(
                        out,
                        play,
                        &self.mind,
                        self.show_mind,
                        self.progress.manual,
                        self.aces.champion().is_some(),
                    ),
                }
            }
            _ => {
                let t = self.menu_t;
                let w = &self.backdrop;
                let (mut pos, mut at) = menu_eye(w, t);
                let mut fov = 70.0;
                // On the picker, the bird itself: flapping, gliding and
                // tucking in the air, drawn by the flight game's own mesh.
                let shown = if let Screen::Pick { faction, bird, .. } = &self.screen {
                    let sp = Faction::from_index(*faction)
                        .birds()
                        .get(*bird)
                        .copied()
                        .unwrap_or(species::PEREGRINE);
                    let (show, eye, look) = showcase(sp, pos + vec3(0.0, 40.0, 0.0), t);
                    pos = eye;
                    at = look;
                    fov = 42.0;
                    Some(show)
                } else {
                    None
                };
                let drawn: Vec<Drawn> = shown
                    .iter()
                    .map(|b| Drawn {
                        bird: b,
                        pos: b.pos,
                        mark: 0,
                        carrying: false,
                    })
                    .collect();
                let cam = crate::camera::Cam::from_axes(pos, at - pos, Vec3::Y, fov);
                let scene = Scene {
                    world: w,
                    cam,
                    birds: &drawn,
                    flock: &[],
                    loose: &[],
                    rings: &[],
                    feathers: &[],
                    speed: 0.0,
                    stoop: 0.0,
                    show_air: false,
                    focus: at,
                    t,
                    dusk: 0.0,
                };
                self.art.render(out.w, out.h, &scene);
                self.draw_screen(out, &mut hits);
            }
        }
        self.hits = hits;
    }
}

/// A bird for the picker, in the air in front of a slowly circling camera, on
/// a cycle of flapping, gliding and tucking: (the bird, camera, look point).
fn showcase(sp: Species, at: Vec3, t: f32) -> (Bird, Vec3, Vec3) {
    let mut b = Bird::new(sp, at, 0.0, sp.v_best);
    let cycle = (t * 0.25) % 3.0;
    b.tele.airspeed = sp.v_best;
    b.tele.cl = 0.9;
    b.flap_phase = t * sp.flap_hz * std::f32::consts::TAU;
    (b.flap, b.tuck) = if cycle < 1.0 {
        (1.0, 0.0)
    } else if cycle < 2.0 {
        (0.0, (cycle - 1.0).min(0.15))
    } else {
        (0.0, ((cycle - 2.0) * 3.0).min(1.0))
    };
    let dist = sp.span * 3.6;
    let yaw = t * 0.45 + 0.6;
    let eye = at + vec3(yaw.sin() * dist, sp.span * 0.55, yaw.cos() * dist);
    // The bird sits right of centre, clear of the text on the left.
    let to = (at - eye).normalize_or_zero();
    let right = to.cross(Vec3::Y).normalize_or_zero();
    (b, eye, at - right * (sp.span * 0.62))
}

fn draw_flight(frame: &mut Layer, art: &mut View, play: &Play) {
    let s = &play.sortie;
    let drawn: Vec<Drawn> = s
        .actors
        .iter()
        .filter(|a| !a.gone || a.bird.crashed.is_some())
        .map(|a| Drawn {
            bird: &a.bird,
            pos: a.prev + (a.bird.pos - a.prev) * s.blend(),
            mark: match a.team {
                PLAYER_TEAM => 0,
                ENEMY_TEAM => 0xFF5040,
                PREY_TEAM => 0xFFD040,
                _ => 0,
            },
            carrying: a.carrying.is_some(),
        })
        .collect();
    let (speed, stoop, focus) = s
        .player()
        .map(|p| {
            (
                p.bird.tele.airspeed,
                (p.bird.tuck * ((p.bird.tele.airspeed - 25.0) / 50.0)).clamp(0.0, 1.0),
                p.bird.pos,
            )
        })
        .unwrap_or((0.0, 0.0, vec3(0.0, 0.0, 0.0)));
    let rings: Vec<crate::scene::Ring> = match &s.goal {
        Goal::Rings(r) => r.iter().skip(s.ring).copied().collect(),
        _ => Vec::new(),
    };
    let flock = s.flock.as_ref().map(|f| f.boids.as_slice()).unwrap_or(&[]);
    let scene = Scene {
        world: &s.world,
        cam: flight_cam(play),
        birds: &drawn,
        flock,
        loose: &s.loose,
        rings: &rings,
        feathers: &s.feathers,
        speed,
        stoop,
        show_air: play.show_air,
        focus,
        t: play.t,
        dusk: s.dusk,
    };
    art.render(frame.w, frame.h, &scene);
    // Taking a blow reddens the world; landing one whitens it, briefly.
    let hurt = (play.flash * 0.5).min(0.3);
    let hit = (play.hit_flash * 2.0).min(0.4);
    art.shot.tint = if hit > hurt {
        let c = crate::gfx::linear(crate::gfx::rgb(0xFFF4E0));
        [c[0], c[1], c[2], hit]
    } else {
        let c = crate::gfx::linear(crate::gfx::rgb(0x801010));
        [c[0], c[1], c[2], hurt]
    };
}

fn team_colour(team: u8, role: Role) -> u32 {
    match (team, role) {
        (_, Role::Wingmate) => COOL,
        (ENEMY_TEAM, _) => HOT,
        (PREY_TEAM, _) => GOLD,
        (NEUTRAL_TEAM, Role::Carrier) => 0x70E0D0,
        _ => DIM,
    }
}

/// The fight's feedback, from `play.aim`: the soft lock's ring, hit and
/// break markers on the target, and red wedges at the edge toward where you
/// were struck from.
fn draw_aim(out: &mut Layer, play: &Play, u: i32) {
    let aim = &play.aim;
    let s = &play.sortie;
    let cam = play.chase.cam();
    let (w, h) = (out.w, out.h);
    let uf = u as f32;
    let target = aim
        .target
        .and_then(|i| s.actors.get(i))
        .and_then(|a| cam.project_point(a.bird.pos, w, h));
    if let Some((x, y, _)) = target {
        // The assist pulling: a ring that closes as it pulls harder.
        if aim.pull > 0.02 {
            let r = uf * (14.0 - 6.0 * aim.pull);
            let n = 16;
            for k in 0..n {
                if k % 2 == 1 {
                    continue;
                }
                let a0 = k as f32 / n as f32 * std::f32::consts::TAU + play.t;
                let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU + play.t;
                out.line(
                    (x + a0.cos() * r, y + a0.sin() * r),
                    (x + a1.cos() * r, y + a1.sin() * r),
                    if aim.in_reach { GOLD } else { COOL },
                );
            }
        }
        // A landed blow: four ticks flung out from the target.
        if aim.hit > 0.0 {
            let k = 1.0 - aim.hit / 0.6;
            let (r0, r1) = (uf * (4.0 + 10.0 * k), uf * (9.0 + 12.0 * k));
            let c = if aim.hit_clean { GOLD } else { INK };
            for (dx, dy) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                out.line((x + dx * r0, y + dy * r0), (x + dx * r1, y + dy * r1), c);
            }
        }
    }
    // The target broke or fell.
    if aim.kill > 0.0 {
        hud::centered(out, h as i32 * 2 / 5, u * 2, "BROKEN", GOLD);
    }
    // Struck from: a wedge at the edge of the screen toward the striker.
    for (dir, left) in &aim.hurt_from {
        let (rx, ry) = (dir.dot(cam.right), dir.dot(cam.up));
        let l = (rx * rx + ry * ry).sqrt().max(1e-3);
        let (ux, uy) = (rx / l, -ry / l);
        let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
        let k = (cx / ux.abs().max(1e-3)).min(cy / uy.abs().max(1e-3)) * 0.7;
        let (x, y) = (cx + ux * k, cy + uy * k);
        let size = uf * (6.0 + 6.0 * left.min(1.0));
        out.triangle_add(
            (x + ux * size, y + uy * size),
            (x - uy * size * 0.8, y + ux * size * 0.8),
            (x + uy * size * 0.8, y - ux * size * 0.8),
            HOT,
        );
    }
}

/// The flight HUD, on the full-size window.
fn draw_hud(out: &mut Layer, play: &Play, mind: &Mind, show_mind: bool, manual: bool, aces: bool) {
    let u = hud::unit(out);
    let lh = hud::line_height(u);
    let s = &play.sortie;
    let Some(p) = s.player() else { return };
    let b = &p.bird;
    let cam = play.chase.cam();
    let (w, h) = (out.w, out.h);

    // Where you are actually going.
    if let Some((x, y, _)) = cam.project_point(b.pos + b.path() * 60.0, w, h) {
        let r = (3 * u) as f32;
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, -1.0)] {
            out.line(
                (x + dx * r, y + dy * r),
                (x + dx * r * 2.0, y + dy * r * 2.0),
                INK,
            );
        }
        out.line((x - r * 0.5, y + r * 0.5), (x, y), INK);
        out.line((x + r * 0.5, y + r * 0.5), (x, y), INK);
    }

    // Other birds: brackets, names, what they are doing, relative height.
    for (i, a) in s.actors.iter().enumerate().skip(1) {
        if !a.active() {
            continue;
        }
        let d = (a.bird.pos - b.pos).length();
        if d > 900.0 {
            continue;
        }
        let colour = team_colour(a.team, a.role);
        let locked = s.lock == Some(i);
        let closing = (a.bird.vel - b.vel).dot((b.pos - a.bird.pos).normalize_or_zero());
        let urgent = a.team == ENEMY_TEAM && a.tactic == Tactic::Attack && a.target == Some(0);
        match cam.project_point(a.bird.pos, w, h) {
            Some((x, y, _)) if x > 0.0 && y > 0.0 && x < w as f32 && y < h as f32 => {
                let r = (5 * u) as f32 + if locked { 4.0 * u as f32 } else { 0.0 };
                for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let (cx, cy) = (x + dx * r, y + dy * r);
                    out.line((cx, cy), (cx - dx * r * 0.5, cy), colour);
                    out.line((cx, cy), (cx, cy - dy * r * 0.5), colour);
                }
                // A committed attacker gets a wedge you cannot miss.
                if urgent {
                    let g = (play.t * 8.0).sin().abs() * 3.0 * u as f32 + 10.0 * u as f32;
                    out.triangle(
                        (x, y + r + 2.0),
                        (x - g, y + r + g),
                        (x + g, y + r + g),
                        HOT,
                    );
                    out.triangle(
                        (x, y - r - 2.0),
                        (x - g, y - r - g),
                        (x + g, y - r - g),
                        HOT,
                    );
                    if closing > 2.0 {
                        hud::text(
                            out,
                            x as i32 + r as i32 + 2 * u,
                            y as i32 - 3 * u,
                            u * 2,
                            &format!("{:.1}S", d / closing),
                            HOT,
                        );
                    }
                }
                if d < 400.0 || locked {
                    let dy = a.bird.pos.y - b.pos.y;
                    let ace = if a.ace.is_some() { "ACE " } else { "" };
                    let label = format!("{ace}{} {:.0}M {:+.0}", a.name, d, dy);
                    hud::text(
                        out,
                        x as i32 + r as i32 + 2,
                        y as i32 - r as i32,
                        u,
                        &label,
                        colour,
                    );
                    if a.team == ENEMY_TEAM || a.role == Role::Carrier || a.role == Role::Wingmate {
                        let extra = if a.role == Role::Carrier {
                            format!("PRESSED {:.0}%", (a.pressure * 100.0).min(100.0))
                        } else {
                            format!("{} NERVE {:.0}", a.tactic.label(), a.resolve.max(0.0))
                        };
                        hud::text(
                            out,
                            x as i32 + r as i32 + 2,
                            y as i32 - r as i32 + lh,
                            u,
                            &extra,
                            colour,
                        );
                    }
                }
            }
            _ => {
                // Off screen: an arrow at the edge for the locked target and for attackers.
                if !locked && !urgent {
                    continue;
                }
                let rel = a.bird.pos - cam.pos;
                let (rx, ry) = (rel.dot(cam.right), rel.dot(cam.up));
                let l = (rx * rx + ry * ry).sqrt().max(1e-3);
                let (ux, uy) = (rx / l, -ry / l);
                let (cx, cy) = (w as f32 * 0.5, h as f32 * 0.5);
                let k = (cx / ux.abs().max(1e-3)).min(cy / uy.abs().max(1e-3)) * 0.86;
                let (x, y) = (cx + ux * k, cy + uy * k);
                let s2 = (8 * u) as f32;
                out.triangle(
                    (x + ux * s2, y + uy * s2),
                    (x - uy * s2 * 0.7, y + ux * s2 * 0.7),
                    (x + uy * s2 * 0.7, y - ux * s2 * 0.7),
                    colour,
                );
                if urgent {
                    let label = if closing > 2.0 {
                        format!("{:.1}S", d / closing)
                    } else {
                        format!("{d:.0}M")
                    };
                    hud::text(out, x as i32 - 8 * u, y as i32 + 5 * u, u, &label, colour);
                }
            }
        }
    }
    // The pass predictor: how close you will pass if nothing changes, and
    // the point to steer for so that you meet it.
    let aimed = play.aim.target;
    if let Some(a) = aimed.and_then(|i| s.actors.get(i)) {
        let rel = a.bird.pos - b.feet();
        let rv = a.bird.vel - b.vel;
        let t = (-rel.dot(rv) / rv.dot(rv).max(0.01)).clamp(0.0, 12.0);
        let miss = (rel + rv * t).length();
        if t > 0.05
            && t < 8.0
            && let Some((x, y, _)) = cam.project_point(b.pos + b.vel * t, w, h)
        {
            let good = miss < a.bird.sp.span * 0.2 + b.sp.span * 0.12 + 0.7 + s.tuning.reach;
            let c = if good { GOLD } else { 0xA0A0A0 };
            let r = (2 * u) as f32;
            out.line((x - r, y - r), (x + r, y + r), c);
            out.line((x - r, y + r), (x + r, y - r), c);
            hud::text(
                out,
                x as i32 + 3 * u,
                y as i32 - 2 * u,
                u,
                &format!(
                    "{:.1}S MISS {:.1}M{}",
                    t,
                    miss,
                    if good { " F NOW" } else { "" }
                ),
                c,
            );
        }
        if let Some(lead) = intercept_time(rel, a.bird.vel, b.vel.length().max(8.0))
            && let Some((x, y, _)) = cam.project_point(a.bird.pos + a.bird.vel * lead, w, h)
        {
            let r = (5 * u) as f32;
            let pts = [(x, y - r), (x + r, y), (x, y + r), (x - r, y)];
            for (&p0, &p1) in pts.iter().zip(pts.iter().cycle().skip(1)) {
                out.line(p0, p1, GOLD);
            }
        }
    }
    draw_aim(out, play, u);
    // The place the goal is about: the nest to guard, home, the ledge.
    if let Some(at) = play.aim.objective
        && let Some((x, y, _)) = cam.project_point(at, w, h)
    {
        let r = (4 * u) as f32;
        let pts = [(x, y - r), (x + r, y + r), (x - r, y + r)];
        for (&p0, &p1) in pts.iter().zip(pts.iter().cycle().skip(1)) {
            out.line(p0, p1, COOL);
        }
        hud::text(
            out,
            x as i32 + 5 * u,
            y as i32 - 2 * u,
            u,
            &format!("{:.0}M", (at - b.pos).length()),
            COOL,
        );
    }
    // Where the rivals expect you.
    if show_mind
        && let Some(g) = s.ghost
        && let Some((x, y, _)) = cam.project_point(g, w, h)
    {
        let r = (3 * u) as f32;
        out.line((x - r, y), (x + r, y), 0xC080FF);
        out.line((x, y - r), (x, y + r), 0xC080FF);
        hud::text(
            out,
            x as i32 + 4 * u,
            y as i32,
            u,
            "WHERE THEY EXPECT YOU",
            0xC080FF,
        );
    }

    // The flight panel, bottom left.
    let x0 = 6 * u;
    let top = h as i32 - lh * 7 - 4 * u;
    let (v, agl) = (b.tele.airspeed, b.tele.agl);
    let shape = if b.tuck > 0.8 {
        "STOOP TUCK"
    } else if b.tuck > 0.3 {
        "SWEPT"
    } else if b.brake > 0.3 {
        "BRAKING"
    } else {
        "SPREAD"
    };
    let load = if manual {
        format!(
            "LOAD {:.1} G  AOA {:.0} DEG  ADVANCED FLIGHT",
            b.tele.load,
            b.alpha.to_degrees()
        )
    } else {
        format!(
            "LOAD {:.1} G  DRAG {:.1} N  WINGS {}{}",
            b.tele.load,
            b.tele.drag,
            shape,
            if b.tele.tail > 0.5 { " TAIL" } else { "" }
        )
    };
    let lines = [
        (format!("AIR {:.0} M/S  {:.0} KM/H", v, v * 3.6), INK),
        (
            format!("HEIGHT {:.0} M  ({:.0} ABOVE SEA)", agl, b.pos.y),
            INK,
        ),
        (
            format!("CLIMB {:+.1} M/S  AIR {:+.1}", b.vel.y, b.tele.air_up),
            if b.tele.air_up > 0.4 { GOLD } else { INK },
        ),
        (
            load,
            if b.tele.load > b.sp.g_cap * 0.8 {
                HOT
            } else {
                INK
            },
        ),
    ];
    let bw = 40 * u;
    let bars = [
        (
            "POWER",
            b.tele.power / b.polar.p_burst.max(1.0),
            if b.ctrl.burst && b.reserve > 0.0 {
                HOT
            } else {
                GOLD
            },
        ),
        ("BURST", b.reserve / b.reserve_max.max(1.0), COOL),
        (
            "NERVE",
            p.resolve / 100.0,
            if p.resolve < 30.0 { HOT } else { INK },
        ),
    ];
    let mut y = top;
    for (text, colour) in &lines {
        hud::text(out, x0, y, u, text, *colour);
        y += lh;
    }
    for (name, fill, colour) in bars {
        hud::text(out, x0, y, u, name, DIM);
        hud::bar(out, x0 + 7 * 6 * u, y + u, bw, 5 * u, fill, colour);
        y += lh;
    }
    if b.injury > 0.05 {
        hud::text(
            out,
            x0 + 7 * 6 * u + bw + 4 * u,
            y - lh,
            u,
            &format!("HURT {:.0}%", b.injury * 100.0),
            HOT,
        );
    }

    // Warnings: above the bird, never on it.
    let warn = 76 * u;
    let stalled = b.tele.panels.iter().map(|q| q.stalled).fold(0.0, f32::max);
    if stalled > 0.5 && !b.perched && b.grip.is_none() {
        hud::centered(
            out,
            warn,
            u * 2,
            "STALL - EASE OFF (W)",
            if (play.t * 6.0).sin() > 0.0 { HOT } else { INK },
        );
    } else if b.vel.y < -12.0 && !b.perched && b.grip.is_none() {
        let n = (b.sp.g_cap - 0.5).max(1.5);
        let r = campaign::pullout_radius(b.vel.length(), n);
        let short = agl < r * 1.15;
        let text = format!("PULL-OUT NEEDS {:.0} M AT {:.1} G", r, n);
        hud::centered(out, warn, u, &text, if short { HOT } else { DIM });
    }
    if b.perched {
        hud::centered(out, warn, u, "PERCHED - SPACE TO TAKE OFF", INK);
    }

    // A locked grapple: the fall, the spin, the ground.
    if let Some(g) = s.grips.iter().find(|g| g.a == 0 || g.b == 0) {
        let fall = b.vel.length();
        let need = 25.0 + fall * fall / crate::world::G;
        let c = if agl < need { HOT } else { GOLD };
        hud::centered(out, warn, u * 2, "TALONS LOCKED", c);
        let line = if b.sp.grip > 0.0 {
            format!(
                "{:.1} TURNS  {:.0} M FALLEN  {:.0} M TO THE GROUND  LET GO OF F TO BREAK",
                g.angle / std::f32::consts::TAU,
                g.start_y - b.pos.y,
                agl
            )
        } else {
            format!("HELD BY FEET YOU CANNOT BREAK  {agl:.0} M TO THE GROUND")
        };
        hud::centered(out, warn + lh * 2 + u, u, &line, c);
    }

    // Holding Tab: which way the target is from your nose, in words.
    if let Some(a) = s.lock.and_then(|l| s.actors.get(l))
        && a.active()
    {
        let rel = a.bird.pos - b.pos;
        let e = b.path();
        let f = vec3(e.x, 0.0, e.z);
        let flat = vec3(rel.x, 0.0, rel.z);
        if f.length() > 1e-3 && flat.length() > 1e-3 {
            let (f, fl) = (f.normalize_or_zero(), flat.normalize_or_zero());
            let angle = (f.x * fl.z - f.z * fl.x).atan2(f.dot(fl)).to_degrees();
            let side = if angle > 0.0 { "RIGHT" } else { "LEFT" };
            let text = format!("TARGET {:.0} DEG {side}, {:+.0} M", angle.abs(), rel.y);
            let tw = text_width(&text, u);
            hud::text(
                out,
                w as i32 - tw - 4 * u,
                h as i32 - lh * 2,
                u,
                &text,
                team_colour(a.team, a.role),
            );
        }
    }

    // The soaring coach.
    if matches!(s.goal, Goal::Soar { .. }) {
        let air = b.tele.air_up;
        // Circling in the weak edge of a column you have felt the core of.
        let off_core = play.coach.best.is_some_and(|(_, up)| air < up - 1.2);
        let (text, c) = if agl < 45.0 {
            ("TOO LOW: TURN AWAY FROM THE GROUND".to_string(), HOT)
        } else if v < b.polar.v_stall * 1.2 {
            ("TOO SLOW: EASE THE PULL (W)".to_string(), HOT)
        } else if v > b.sp.v_best * 1.5 {
            (
                "TOO FAST: LET GO, OR PULL (S) TO SLOW DOWN".to_string(),
                HOT,
            )
        } else if air > 0.8 && !off_core && b.tele.bank.abs() > 0.8 {
            (
                "BANK IS TOO STEEP: EASE IT TO ABOUT 30 DEGREES".to_string(),
                GOLD,
            )
        } else if air > 0.8 && !off_core {
            (
                format!("LIFT {air:+.1} M/S: HOLD A OR D TO 30 DEGREES, CIRCLE HERE"),
                GOLD,
            )
        } else if let Some((at, up)) = play.coach.best {
            let rel = at - b.pos;
            let e = b.path();
            let right = e.cross(Vec3::Y);
            let dir = if rel.dot(right) > 0.0 {
                "RIGHT"
            } else {
                "LEFT"
            };
            let behind = if rel.dot(e) < 0.0 { "BEHIND AND " } else { "" };
            (
                format!("BEST LIFT WAS {up:+.1} M/S, {behind}TO YOUR {dir}"),
                COOL,
            )
        } else {
            (
                "FLY TOWARD A CUMULUS OR THE RIDGE'S SUNLIT FACE".to_string(),
                DIM,
            )
        };
        hud::centered(out, warn + lh * 2, u, &text, c);
        if let Some((at, _)) = play.coach.best
            && let Some((x, y, _)) = cam.project_point(at, w, h)
        {
            let r = (4 * u) as f32;
            out.line((x - r, y), (x + r, y), GOLD);
            out.line((x, y - r), (x, y + r), GOLD);
        }
    }

    // The goal, top left; the rivals' mind, top right.
    let goal = goal_text(s);
    hud::text(out, x0, 4 * u, u, &goal, GOLD);
    if let Some(limit) = s.limit {
        hud::text(
            out,
            x0,
            4 * u + lh,
            u,
            &format!("{:.0} S LEFT", (limit - s.time).max(0.0)),
            DIM,
        );
    }
    let reading = mind.reading();
    let ml = if !s.watched {
        "UNSEEN".to_string()
    } else if mind.samples < 30 {
        format!("WATCHED ({} SAMPLES)", mind.samples)
    } else if show_mind {
        format!(
            "MISS {:.1} M VS LINE {:.1} M{}",
            mind.err_mind,
            mind.err_line,
            if aces { " + ACES" } else { "" }
        )
    } else {
        format!("WATCHED: THEY READ {:.0}%", reading * 100.0)
    };
    hud::text(
        out,
        w as i32 - text_width(&ml, u) - 4 * u,
        4 * u,
        u,
        &ml,
        0xC080FF,
    );

    // Popups and banner.
    for (k, (text, _, colour)) in play.popups.iter().enumerate() {
        hud::centered(out, 104 * u + k as i32 * lh, u, text, *colour);
    }
    if play.banner.0 > 0.0 {
        hud::page(out, 4 * u + lh * 2, 44 * u, u, &[(&play.banner.1, INK)]);
    }
    match &s.outcome {
        Outcome::Won => {
            hud::centered(out, h as i32 / 3, u * 2, "DONE", GOLD);
        }
        Outcome::Lost(why) => {
            hud::centered(out, h as i32 / 3, u * 2, why, HOT);
        }
        Outcome::Running => {}
    }
}

/// The pause menu over the world, the flight's HUD put away.
fn draw_pause(out: &mut Layer, pick: usize, items: &[&str], hits: &mut Vec<(Rect, Click)>) {
    let u = hud::unit(out);
    let lh = hud::line_height(u);
    let (w, h) = (out.w as i32, out.h as i32);
    out.dim(0, 0, w, h);
    hud::centered(out, h / 5, u * 2, "PAUSED", INK);
    for (i, it) in items.iter().enumerate() {
        let c = if i == pick { GOLD } else { DIM };
        let b = hud::shaded(out, h / 5 + (i as i32 + 2) * lh * 3 / 2, u, it, c);
        hits.push((b, Click::Entry(i)));
    }
    hud::centered(
        out,
        h - lh * 2,
        (u * 2 / 3).max(1),
        "MOUSE/WASD BANK AND PITCH   LEFT MOUSE/SPACE FLAP   RIGHT MOUSE/F TALONS   MIDDLE MOUSE/ESC PAUSE   SHIFT TUCK   CTRL BRAKE   G AIM ASSIST   C CALL   T TARGET   TAB LOOK   V BACK   R AIR   M MIND   X FLIGHT MODE",
        DIM,
    );
}

fn goal_text(s: &Sortie) -> String {
    match &s.goal {
        Goal::Rings(r) => format!("RINGS {}/{}", s.ring.min(r.len()), r.len()),
        Goal::Soar { gain } => {
            let climbed = s.player().map(|p| p.bird.pos.y).unwrap_or(0.0) - s.centre.y;
            let share = 100.0 * s.stats.flapping / s.stats.seconds.max(1.0);
            format!(
                "CLIMB {:.0}/{:.0} M, FLAPPING {:.0}% (UNDER 10%)",
                climbed.max(0.0),
                gain,
                share
            )
        }
        Goal::Stoop { speed } => format!(
            "STOOP TO {:.0} M/S ({:.0} KM/H), THEN PULL OUT",
            speed,
            speed * 3.6
        ),
        Goal::Wingover => "FLY A WINGOVER".to_string(),
        Goal::Hunt(n) => format!("PREY {}/{}", s.stats.caught, n),
        Goal::DriveOff => format!("DRIVE THEM OFF: {} LEFT", s.foes_left()),
        Goal::Pirate(n, _) => {
            let holding = s.player().is_some_and(|p| p.carrying.is_some());
            let next = if holding && s.stats.banked + 1 < *n {
                " - CARRY IT TO THE LEDGE"
            } else if holding {
                " - HOLD IT"
            } else {
                ""
            };
            format!("STOLEN {}/{}{next}", s.stats.banked + u32::from(holding), n)
        }
        Goal::Evade(n) => format!(
            "MAKE {} PASSES MISS: {} SO FAR, {} BREAKS",
            n, s.stats.evaded, s.moves.breaks
        ),
        Goal::Grapple { fall, turns } => format!(
            "LOCK TALONS. FALL {:.0} M, {:.0} TURN, LET GO, RECOVER",
            fall, turns
        ),
        Goal::Deliver(home) => format!(
            "CARRY IT HOME: {:.0} M",
            s.player()
                .map(|p| (p.bird.pos - *home).length())
                .unwrap_or(0.0)
        ),
        Goal::Escape(to) => format!(
            "REACH SAFETY: {:.0} M",
            s.player()
                .map(|p| (p.bird.pos - *to).length())
                .unwrap_or(0.0)
        ),
        Goal::Defend { nest, hold } => {
            let (d, side) = s.player().map_or((0.0, ""), |p| {
                let rel = *nest - p.bird.pos;
                (
                    rel.length(),
                    assist::side_of(&p.bird, rel.normalize_or_zero()),
                )
            });
            format!(
                "GUARD THE NEST ({d:.0} M {side}): {:.0} S LEFT, RAIDED {:.0}%",
                (hold - s.time).max(0.0),
                s.raid
            )
        }
        Goal::Free => "FREE FLIGHT".to_string(),
    }
}

impl Game {
    fn draw_screen(&self, out: &mut Layer, hits: &mut Vec<(Rect, Click)>) {
        let u = hud::unit(out);
        let room = out.w as i32 - 8;
        let lh = hud::line_height(u);
        let h = out.h as i32;
        let foot = (u * 2 / 3).max(1);
        match &self.screen {
            Screen::Menu => {
                hud::centered(out, h / 7, u * 4, "EYRIE", GOLD);
                hud::shaded(out, h / 7 + lh * 4, u, &format!("\"{}\"", self.prompt), DIM);
                // Entries 1.5 lines apart, closer (and higher) when the
                // window is short, always above the footer.
                let n = MENU.len() as i32;
                let room = h - lh * 2 - lh / 2;
                let top = h / 7 + lh * 6;
                let step = ((room - top) / n).clamp(lh, lh * 3 / 2);
                let top = top.min(room - n * step);
                let labels: Vec<String> = MENU
                    .iter()
                    .map(|item| {
                        if *item == Item::Forget && self.confirm == Some(Confirm::Forget) {
                            "CLICK AGAIN: FORGET THE MIND AND ALL PROGRESS IN THIS WORLD"
                                .to_string()
                        } else {
                            self.menu_label(*item)
                        }
                    })
                    .collect();
                // A shade behind the entries keeps them legible over bright
                // hillsides.
                let wide = labels.iter().map(|l| text_width(l, u)).max().unwrap_or(0) + lh * 2;
                out.dim(
                    (out.w as i32 - wide) / 2,
                    top - lh / 2,
                    wide,
                    (n - 1) * step + lh * 2,
                );
                for (i, label) in labels.iter().enumerate() {
                    let c = if i == self.pick { GOLD } else { INK };
                    let b = hud::centered(out, top + i as i32 * step, u, label, c);
                    hits.push((b, Click::Entry(i)));
                }
                let (scale, hint, colour) = if self.confirm == Some(Confirm::Quit) {
                    (u, "CLICK QUIT OR PRESS ESC AGAIN TO QUIT", HOT)
                } else {
                    let hint = "CLICK OR ENTER CHOOSES   WHEEL OR UP/DOWN MOVES   ESC QUIT";
                    (foot, hint, DIM)
                };
                hud::shaded(out, h - lh * 2, scale, hint, colour);
            }
            Screen::Pick {
                purpose,
                faction,
                bird,
            } => self.draw_pick(out, *purpose, *faction, *bird, hits),
            Screen::Map => self.draw_map(out, hits),
            Screen::HowTo(page) => {
                let page = *page;
                hud::centered(out, lh, u * 2, "HOW TO FLY", GOLD);
                let x0 = out.w as i32 / 8;
                let top = lh * 3;
                let mut y = top;
                let mut rows: Vec<String> = vec!["CONTROLS".to_string()];
                for (i, (name, _)) in LESSONS.iter().enumerate() {
                    let done = self.progress.lessons & (1 << i) != 0;
                    rows.push(format!("{}{}", if done { "DONE  " } else { "" }, name));
                }
                out.dim(
                    x0 - lh,
                    top - lh / 2,
                    out.w as i32 - 2 * x0 + 2 * lh,
                    lh * 11,
                );
                for (i, r) in rows.iter().enumerate() {
                    let c = if page == i {
                        GOLD
                    } else if r.starts_with("DONE") {
                        COOL
                    } else {
                        INK
                    };
                    if page == i {
                        hud::text(out, x0 - lh / 2, y, u, ">", GOLD);
                    }
                    hud::text(out, x0 + lh, y, u, r, c);
                    hits.push((hud::text_box(x0 + lh, y, u, r), Click::Row(i)));
                    y += lh;
                }
                let detail = if page == 0 {
                    "MOUSE OR A/D BANK, W/S PITCH (S PULLS). LEFT MOUSE OR SPACE FLAPS (HOLD FOR A BURST). SHIFT TUCKS THE WINGS. WHEEL SWEEPS THEM PART WAY. CTRL BRAKES. RIGHT MOUSE OR F OPENS THE TALONS. MIDDLE MOUSE OR ESC PAUSES; AIM ASSIST (OFF, SOFT LOCK, AUTO) IS ON THE PAUSE MENU, OR G. Q/E SLIP. C CALLS KIN. T PICKS A TARGET, TAB LOOKS AT IT. V LOOKS BACK. R SHOWS THE AIR. X SWITCHES TO ADVANCED FLIGHT: THE STICK MOVES ROLL RATE AND ANGLE OF ATTACK DIRECTLY, AND NOTHING SAVES YOU."
                } else {
                    LESSONS.get(page - 1).map(|l| l.1).unwrap_or("")
                };
                hud::page(out, y + lh, h - y - lh * 5, u, &[(detail, INK)]);
                let mut acts = vec![("BACK", Click::Back)];
                if page > 0 {
                    acts.push(("FLY THIS LESSON", Click::Go));
                }
                self.buttons(out, None, h - lh * 2, room, &acts, hits);
            }
            Screen::Guide(page) => {
                let sp = PLAYABLE.get(*page).copied().unwrap_or(species::PEREGRINE);
                let pol = sp.polar();
                hud::centered(out, lh, u * 2, sp.name, GOLD);
                let text = [
                    format!("{}  -  {}", sp.latin, faction_of(&sp).name()),
                    format!(
                        "MASS {:.3} KG   SPAN {:.3} M   WING AREA {:.4} M2   ASPECT RATIO {:.1}",
                        sp.mass, sp.span, sp.area, pol.aspect
                    ),
                    format!(
                        "WING LOADING {:.1} N/M2   STALL AT 1 G {:.1} M/S   MAX LIFT COEFFICIENT {:.1}",
                        sp.loading(),
                        pol.v_stall,
                        sp.cl_max
                    ),
                    format!(
                        "BEST GLIDE {:.1} M/S AT L/D {:.0} AND CL {:.2}   MINIMUM POWER AT {:.1} M/S",
                        sp.v_best, sp.ld, pol.cl_best, pol.v_min_power
                    ),
                    format!("DRAG POLAR CD = {:.4} + {:.4} CL^2", pol.cd0, pol.k),
                    format!(
                        "POWER {:.1} W SUSTAINED, {:.1} W IN A BURST   LOAD CAP {:.1} G",
                        pol.p_cont, pol.p_burst, sp.g_cap
                    ),
                    format!(
                        "FULL TUCK: {:.0}% OF THE WING LEFT, TERMINAL STOOP {:.0} M/S ({:.0} KM/H)",
                        sp.tuck_area * 100.0,
                        campaign::terminal(&sp),
                        campaign::terminal(&sp) * 3.6
                    ),
                    if sp.grip > 0.0 {
                        "ITS FEET CAN LOCK ANOTHER BIRD'S IN THE AIR: GRIP AND HOLD AS YOU FALL"
                            .to_string()
                    } else if sp.silent {
                        "SOFT-EDGED FEATHERS: ITS WINGBEATS CANNOT BE HEARD".to_string()
                    } else {
                        "FIVE-PANEL FORCE MODEL: FOUR WING PANELS AND A SPREADING TAIL".to_string()
                    },
                    format!("SOURCE: {}", sp.source),
                ];
                let paras: Vec<(&str, u32)> = text.iter().map(|t| (t.as_str(), INK)).collect();
                hud::page(out, lh * 3, h - lh * 6, u, &paras);
                let acts = [
                    ("< BIRD", Click::Page(-1)),
                    ("BACK", Click::Back),
                    ("BIRD >", Click::Page(1)),
                ];
                self.buttons(out, None, h - lh * 2, room, &acts, hits);
            }
            Screen::MindPanel => {
                let m = &self.mind;
                hud::centered(out, lh, u * 2, "WHAT THE RIVALS KNOW", 0xC080FF);
                let aces = match &self.aces.report {
                    Some(r) => format!(
                        "Aces: {} generations of evolution on {} worker threads against a recording of your flying ({} s of it). On flying the evolution never saw, the best ace scores {:.2} against the plain rules' {:.2}, closing to {:.1} m against {:.1} m. {}",
                        self.aces.generations,
                        crate::aces::WORKERS,
                        self.aces.shadow.samples() / 10,
                        r.held_ace.fitness,
                        r.held_rules.fitness,
                        r.held_ace.closest,
                        r.held_rules.closest,
                        if self.aces.champion().is_some() {
                            "Named rivals now fly with it."
                        } else {
                            "It has not beaten the rules yet, so rivals keep the rules."
                        }
                    ),
                    None => format!(
                        "Aces: none yet. A recording of you is taken while rivals can see you ({} s so far); evolution starts once there is enough of it.",
                        self.aces.shadow.samples() / 10
                    ),
                };
                let text = [
                    "While a rival can see you, the rivals' mind watches you the way a bird could: your speed, bank, load, wing shape, how you are turning, your height, and where the nearest rival is. It guesses where you will be 0.8 s later, beyond what a straight line predicts. Unseen, it learns nothing.".to_string(),
                    format!("It has scored {} guesses, each before it ever trained on it (held out): it misses by {:.2} m on average, where the straight line misses by {:.2} m. So it reads {:.0}% of what the straight line cannot. Rivals aim their passes at the point it expects you; prey flee it.", m.samples, m.err_mind, m.err_line, m.reading() * 100.0),
                    format!("Network: 17 inputs, 20 hidden, 3 outputs; trained online by gradient descent on a replay of your flying. Sorties watched: {}.", m.hunts),
                    aces,
                    "Their flying is rules, with those two learned aims: they steer the same body you do, with the same limits, and act only on what they have seen or heard.".to_string(),
                ];
                let paras: Vec<(&str, u32)> = text.iter().map(|t| (t.as_str(), INK)).collect();
                hud::page(out, lh * 3, h - lh * 6, u, &paras);
                hud::centered(out, h - lh * 2, foot, "CLICK OR ANY KEY: BACK", DIM);
            }
            Screen::Results(sum) => {
                hud::centered(
                    out,
                    h / 6,
                    u * 3,
                    if sum.won { "SUCCESS" } else { "FAILED" },
                    if sum.won { GOLD } else { HOT },
                );
                hud::centered(out, h / 6 + lh * 3, u, &sum.title, INK);
                let mut paras: Vec<(&str, u32)> = Vec::new();
                if !sum.reason.is_empty() {
                    paras.push((sum.reason.as_str(), HOT));
                }
                for l in &sum.lines {
                    paras.push((l.as_str(), INK));
                }
                let mind = format!(
                    "RIVALS' MIND READING YOU: {:.0}% BEFORE, {:.0}% NOW",
                    sum.reading.0 * 100.0,
                    sum.reading.1 * 100.0
                );
                paras.push((mind.as_str(), 0xC080FF));
                hud::page(out, h / 6 + lh * 5, h / 2, u, &paras);
                let acts: &[(&str, Click)] = match sum.mode {
                    Mode::Campaign(..) => &[
                        ("FLY IT AGAIN (R)", Click::Again),
                        ("TO THE MAP (ENTER)", Click::Go),
                    ],
                    Mode::Lesson(k) if sum.won && k + 1 < LESSONS.len() => &[
                        ("MENU (ESC)", Click::Back),
                        ("AGAIN (R)", Click::Again),
                        ("NEXT LESSON (ENTER)", Click::Go),
                    ],
                    Mode::Trial(k) if sum.won && k + 1 < TRIALS.len() => &[
                        ("MENU (ESC)", Click::Back),
                        ("AGAIN (R)", Click::Again),
                        ("NEXT TRIAL (ENTER)", Click::Go),
                    ],
                    _ => &[("AGAIN (R)", Click::Again), ("MENU (ENTER)", Click::Go)],
                };
                self.buttons(out, None, h - lh * 2, room, acts, hits);
            }
            _ => {}
        }
    }

    /// A row of clickable buttons (`hud::buttons`), listed in `hits`.
    fn buttons(
        &self,
        out: &mut Layer,
        x: Option<i32>,
        y: i32,
        room: i32,
        acts: &[(&str, Click)],
        hits: &mut Vec<(Rect, Click)>,
    ) {
        let labels: Vec<&str> = acts.iter().map(|a| a.0).collect();
        let boxes = hud::buttons(out, x, y, hud::unit(out), room, &labels, self.cursor);
        hits.extend(boxes.into_iter().zip(acts.iter().map(|a| a.1)));
    }

    fn draw_pick(
        &self,
        out: &mut Layer,
        purpose: Purpose,
        faction: usize,
        bird: usize,
        hits: &mut Vec<(Rect, Click)>,
    ) {
        let u = hud::unit(out);
        let lh = hud::line_height(u);
        let h = out.h as i32;
        let f = Faction::from_index(faction);
        let panel_w = out.w as i32 * 47 / 100;
        out.dim(0, 0, panel_w, h);
        let x0 = 4 * u;
        let mut y = 2 * u;
        let mut put = |out: &mut Layer, scale: i32, text: &str, c: u32| {
            let scale = hud::fit(text, scale, panel_w - 2 * x0);
            hud::text(out, x0, y, scale, text, c);
            let b = hud::text_box(x0, y, scale, text);
            y += hud::line_height(scale);
            b
        };
        put(out, u * 2, f.name(), f.colour());
        put(out, u, f.creed(), INK);
        put(out, u, &format!("WEAKNESS: {}", f.weakness()), DIM);
        for (i, sp) in f.birds().iter().enumerate() {
            let c = if i == bird { GOLD } else { DIM };
            let b = put(
                out,
                u,
                &format!("{} {}", if i == bird { ">" } else { " " }, sp.name),
                c,
            );
            hits.push((b, Click::Row(i)));
        }
        let sp = f.birds().get(bird).copied().unwrap_or(species::PEREGRINE);
        let pol = sp.polar();
        let stats = [
            sp.latin.to_string(),
            format!("MASS {:.2} KG   SPAN {:.2} M", sp.mass, sp.span),
            format!("WING LOADING {:.0} N/M2", sp.loading()),
            format!("BEST GLIDE {:.1} M/S AT {:.0}:1", sp.v_best, sp.ld),
            format!("STALL {:.1} M/S", pol.v_stall),
            format!(
                "STOOP {:.0} M/S ({:.0} KM/H)",
                campaign::terminal(&sp),
                campaign::terminal(&sp) * 3.6
            ),
            format!("POWER {:.0} W, BURST {:.0} W", pol.p_cont, pol.p_burst),
            format!("LOAD CAP {:.1} G", sp.g_cap),
        ];
        for line in &stats {
            put(out, u, line, INK);
        }
        if sp.grip > 0.0 {
            put(out, u, "CAN LOCK TALONS AND HOLD ON", GOLD);
        }
        if sp.silent {
            put(out, u, "SILENT WINGS", GOLD);
        }
        let what = match purpose {
            Purpose::Campaign => {
                let won = self.progress.won.get(faction).copied().unwrap_or(0);
                format!("CAMPAIGN: {won}/{SORTIES} SORTIES WON")
            }
            Purpose::Free => "FREE FLIGHT".to_string(),
            Purpose::Dogfight => "QUICK DOGFIGHT".to_string(),
            Purpose::Trials(k) => format!(
                "COMBAT TRIAL {} OF {}: {}",
                k + 1,
                TRIALS.len(),
                TRIALS.get(k).map(|t| t.title).unwrap_or("")
            ),
            Purpose::Lesson(k) if k == GRAPPLE_LESSON => {
                "LESSON: GRAPPLE (FLOWN AS THE EAGLE)".to_string()
            }
            Purpose::Lesson(k) => format!("LESSON: {}", LESSONS.get(k).map(|l| l.0).unwrap_or("")),
        };
        hud::text(
            out,
            x0,
            h - lh * 3,
            hud::fit(&what, u, panel_w - 2 * x0),
            &what,
            INK,
        );
        let mut acts = vec![
            ("< FACTION", Click::Faction(-1)),
            ("FACTION >", Click::Faction(1)),
        ];
        if matches!(purpose, Purpose::Trials(_)) {
            acts.extend([("< TRIAL", Click::Trial(-1)), ("TRIAL >", Click::Trial(1))]);
        }
        acts.extend([("BACK", Click::Back), ("FLY", Click::Go)]);
        self.buttons(
            out,
            Some(x0),
            h - lh * 2 + 2 * u,
            panel_w - 2 * x0,
            &acts,
            hits,
        );
    }

    fn draw_map(&self, out: &mut Layer, hits: &mut Vec<(Rect, Click)>) {
        let u = hud::unit(out);
        let lh = hud::line_height(u);
        let (w, h) = (out.w as i32, out.h as i32);
        let f = Faction::from_index(self.faction);
        hud::centered(out, lh / 2, u * 2, "THE VALLEY", GOLD);
        // A map of the twelve sites, coloured by who holds them.
        let sites = campaign::sites(&self.backdrop);
        let (mx, my, mw, mh) = (w / 2 - 95 * u, lh * 9 / 4, 190 * u, 112 * u);
        out.dim(mx, my, mw, mh);
        let (x0, x1, z0, z1) = (-2600.0, 2600.0, -3000.0, 1800.0);
        let to_px = |x: f32, z: f32| {
            (
                mx as f32 + (x - x0) / (x1 - x0) * mw as f32,
                my as f32 + (z - z0) / (z1 - z0) * mh as f32,
            )
        };
        // Territory: every part of the land goes to the nearest site's holder.
        let step = (2 * u).max(2);
        let world_at = |px: i32, py: i32| {
            (
                x0 + (px - mx) as f32 / mw as f32 * (x1 - x0),
                z0 + (py - my) as f32 / mh as f32 * (z1 - z0),
            )
        };
        let mut py = my;
        while py < my + mh {
            let mut px = mx;
            while px < mx + mw {
                let (x, z) = world_at(px + step / 2, py + step / 2);
                let (nearest, _) = sites
                    .iter()
                    .enumerate()
                    .fold((0, f32::MAX), |best, (i, s)| {
                        let d = (s.pos.x - x).powi(2) + (s.pos.z - z).powi(2);
                        if d < best.1 { (i, d) } else { best }
                    });
                let owner = self.progress.owners.get(nearest).copied().unwrap_or(9);
                if owner < 4 && z < self.backdrop.coast(x) {
                    let shade = mix(Faction::from_index(owner as usize).colour(), 0x000000, 0.58);
                    out.rect(px, py, step, step, shade);
                }
                px += step;
            }
            py += step;
        }
        // Coast and ridge lines.
        let mut last_c = None;
        let mut last_r = None;
        for i in 0..=60 {
            let x = x0 + (x1 - x0) * i as f32 / 60.0;
            let c = to_px(x, self.backdrop.coast(x));
            let r = to_px(x, self.backdrop.ridge_line(x));
            if let Some(l) = last_c {
                out.line(l, c, 0x4AA0C0);
            }
            if let Some(l) = last_r {
                out.line(l, r, 0x8A7A68);
            }
            last_c = Some(c);
            last_r = Some(r);
        }
        let mut last = None;
        for i in 0..=60 {
            let z = z0 + (z1 - z0) * i as f32 / 60.0;
            let p = to_px(self.backdrop.river(z), z);
            if let Some(l) = last {
                out.line(l, p, 0x3A80B0);
            }
            last = Some(p);
        }
        let next = self.next_spec();
        let flash = (self.menu_t * 5.0).sin() > 0.0;
        for (i, s) in sites.iter().enumerate() {
            let owner = self.progress.owners.get(i).copied().unwrap_or(9);
            let c = if owner < 4 {
                Faction::from_index(owner as usize).colour()
            } else {
                DIM
            };
            let (x, y) = to_px(s.pos.x, s.pos.z);
            let r = (2 * u).max(2);
            let changed = self.changes.iter().any(|c| c.site == i);
            if !changed || flash {
                out.rect(x as i32 - r, y as i32 - r, 2 * r, 2 * r, c);
            }
            if next.as_ref().is_some_and(|n| n.site == i) && (self.menu_t * 3.0).sin() > 0.0 {
                out.rect(x as i32 - r * 2, y as i32 - r * 2, 4 * r, 1, GOLD);
                out.rect(x as i32 - r * 2, y as i32 + r * 2, 4 * r, 1, GOLD);
            }
            hud::text(
                out,
                x as i32 + r + 2,
                y as i32 - r,
                (u * 2 / 3).max(1),
                s.name,
                c,
            );
        }
        let won = self.progress.won.get(self.faction).copied().unwrap_or(0);
        let mut y = my + mh + lh / 2;
        let held = self
            .progress
            .owners
            .iter()
            .filter(|o| **o as usize == self.faction)
            .count();
        hud::shaded(
            out,
            y,
            u,
            &format!(
                "{}: {}/{} SORTIES, HOLDING {} OF 12 SITES",
                f.name(),
                won,
                SORTIES,
                held
            ),
            f.colour(),
        );
        y += lh;
        if let Some(c) = self.changes.last() {
            let text = format!(
                "LAST TURN: {} TOOK {}",
                Faction::from_index(c.to as usize).name(),
                sites.get(c.site).map(|s| s.name).unwrap_or("")
            );
            hud::shaded(out, y, (u * 2 / 3).max(1), &text, COOL);
            y += lh;
        }
        match next {
            Some(spec) => {
                let site = sites.get(spec.site).map(|s| s.name).unwrap_or("");
                hud::shaded(
                    out,
                    y,
                    u,
                    &format!(
                        "{} - {} - {}",
                        SEASONS.get(spec.season).copied().unwrap_or(""),
                        spec.title,
                        site
                    ),
                    GOLD,
                );
                y += lh;
                let help = campaign::support(&self.progress.owners, self.faction, &spec);
                let mut notes = Vec::new();
                if help.reinforced {
                    notes.push("A RIVAL HOLDS THIS SITE: ONE MORE DEFENDER".to_string());
                }
                if help.height > 0.0 {
                    notes.push(format!(
                        "YOUR LIFT SITES: START {:.0} M HIGHER",
                        help.height
                    ));
                }
                if help.wingmates > 0 {
                    notes.push("YOUR ROOST SENDS ONE MORE WINGMATE".to_string());
                }
                if !notes.is_empty() {
                    hud::shaded(out, y, (u * 2 / 3).max(1), &notes.join("   "), COOL);
                    y += hud::line_height((u * 2 / 3).max(1));
                }
                hud::page(out, y, h - y - lh * 3, u, &[(spec.brief, INK)]);
                let acts = [("BACK", Click::Back), ("FLY THIS SORTIE", Click::Go)];
                self.buttons(out, None, h - lh * 2, w - 8, &acts, hits);
            }
            None => {
                hud::shaded(out, y, u, "THE VALLEY IS YOURS. EVERY SEASON WON.", GOLD);
                self.buttons(out, None, h - lh * 2, w - 8, &[("BACK", Click::Back)], hits);
            }
        }
    }
}

/// The flight's picture: the fly camera's eye while it flies, else the
/// chase's, at the chase's field of view.
fn flight_cam(play: &Play) -> crate::camera::Cam {
    let eye = play.fly.eye().unwrap_or_else(|| play.chase.eye());
    crate::camera::Cam::from_eye(eye, play.chase.fov.to_radians())
}

#[cfg(test)]
mod fly_tests {
    use super::*;

    /// Switched on, the fly camera shows what the chase showed: the same
    /// place, the same way and the chase's 74 degrees of view (a fly view
    /// once came out a degree tall).
    #[test]
    fn the_fly_camera_starts_as_the_chase_camera_shows() {
        let mut g = Game::new("test coast".to_string(), None, Audio::silent());
        g.start(Mode::Free, crate::species::PEREGRINE);
        let Screen::Play(play) = &mut g.screen else {
            panic!("no flight");
        };
        let chase = flight_cam(play);
        let mut input = window::Input::default();
        input.focused = true;
        input.press(window::Button::Key(view::FLY_KEY));
        let world = &play.sortie.world;
        let on = play.fly.frame(
            &input,
            &view::Look::default(),
            play.chase.eye(),
            0.0,
            |x, z| world.surface(x, z),
        );
        assert!(on.is_some());
        let fly = flight_cam(play);
        assert!(
            (fly.fov - 74f32.to_radians()).abs() < 1e-6,
            "{} rad",
            fly.fov
        );
        assert!(
            (chase.fov - 74f32.to_radians()).abs() < 1e-6,
            "{} rad",
            chase.fov
        );
        let d = |a: Vec3, b: Vec3| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs();
        assert!(d(fly.pos, chase.pos) < 1e-3 && d(fly.fwd, chase.fwd) < 1e-4);
    }
}
