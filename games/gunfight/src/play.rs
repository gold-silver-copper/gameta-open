//! A run as the screen plays it, the same in a window and headless: the
//! world from its seed, the player's input into the player's intent each
//! step, and the pages over it. Esc pauses (the world is not stepped, so
//! the run's clock stops) and resumes; F1 shows the controls card (also at
//! the first start); I opens the field journal, the world held as under
//! the pause page (`journal`); the run's end (`gunfight_sim::run`: the player dead, or the
//! last room cleared) shows the death page or the cleared page a beat
//! later (`END_BEAT_STEPS`: the world plays on, no page opens, and the
//! fight's keys still under the player's fingers, R reloading, Q leaning,
//! choose nothing);
//! from a page, the same seed again, a new seed, or quit. A button still
//! held, or pressed and not yet read, as a page or the inventory gives the
//! fight its input back (a click on a page is down for several steps) does
//! nothing in the fight until pressed again.

mod days;
mod journal;
mod sandbox;
mod session;
mod travel;

use std::sync::Arc;

use glam::Vec2;

use gunfight_draw::{
    Quad, View,
    inventory::{Gestures, Inventory},
};
use gunfight_sim::{Content, World, body::Condition, run::Ending};

use crate::{
    bindings::Action,
    camera::{self, Camera},
    input::Input,
    kept::{Kept, Prefs},
    killed,
    pages::{self, Choices, Page},
};

/// How long the world plays on after the run's end before its page shows
/// (steps): a second.
const END_BEAT_STEPS: u64 = gunfight_sim::STEPS_PER_S as u64;

/// Where a run begins: the map's seed, the room (from 1, `--room N`;
/// none: the first), and the theme every site is forced to (`--theme`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub seed: u32,
    pub room: Option<usize>,
    pub theme: Option<String>,
}

/// How much of the player's input the fight reads: none under a page (or
/// once the run has ended), the keys alone under the inventory (its mouse
/// is the inventory's), all of it in the fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reads {
    Nothing,
    Keys,
    All,
}

/// A page shown over the fight while it is under way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    Paused,
    Card,
    Journal,
}

pub struct Play {
    session: session::Session,
    pub world: World,
    pub start: Start,
    /// The cursor over the window as the last frame saw it.
    pub cursor: Option<Vec2>,
    pub camera: Camera,
    pub eyes: Option<crate::first::Eyes>,
    /// How many of the window's pixels an interface pixel takes: the
    /// interface is laid out on a picture this many times smaller and
    /// enlarged by it, a whole number, so it stays on the pixel grid.
    ui: f32,
    /// The window's scale factor (`fit`).
    factor: f64,
    /// The profile's settings (the defaults headless).
    prefs: Prefs,
    content: Arc<Content>,
    /// The inventory, open over the fight or not (it does not pause it).
    pub inventory: Inventory,
    atlas: crate::atlas::Atlas,
    shown: Option<Shown>,
    journal: journal::Journal,
    /// The fight was given more of the input since the last step (a page
    /// or the inventory closed), and read this much before: what is still
    /// held of the rest (the click that closed a page, a drag) was not
    /// meant for it, and is let go at the next step.
    let_go: Option<Reads>,
    /// The run's end, once the screen has taken it in (the best time kept).
    ending: Option<Ending>,
    /// Whether `Action::Again` has been seen released since a loss began:
    /// a key held or already pressed at death must be released before a fresh
    /// press restarts during `END_BEAT_STEPS`.
    again_armed: bool,
    /// The last grenade gone off (`killed::Blast`), for the death page.
    blast: Option<killed::Blast>,
    /// A mind plays the player (headless `BOT=1`).
    bot: bool,
    /// Where the last frame's choices were, for a click.
    choices: Choices,
    /// The player asked to quit.
    pub quit: bool,
    /// What is kept between runs (none headless: nothing is read or
    /// written).
    kept: Option<Kept>,
    /// The cleared run was a new best.
    best: bool,
    /// Ten days out, while that is what is played (`days`).
    days: Option<days::Days>,
    sandbox: Option<crate::title::Setup>,
    pub hearing_loss_s: f32,
    /// The picture's size as the last frame had it.
    size: [u32; 2],
    /// Which journey is played or will be at the next beginning (chosen
    /// on its first briefing; never changed under way).
    route: gunfight_sim::campaign::Route,
    /// The title has been or can be reached (a journey, or a run that
    /// came from the title): its pages offer the way back to it.
    menu: bool,
}

impl Play {
    /// A run from `start`; with `kept`, the controls card shown first at the
    /// first start, and the best time kept.
    pub fn new(
        content: Arc<Content>,
        start: Start,
        bot: bool,
        kept: Option<Kept>,
    ) -> Result<Self, String> {
        let world = begin(&content, start.clone(), bot)?;
        let mut play = Self::over(content, start, world, bot, kept);
        play.first_card();
        Ok(play)
    }

    /// The title over a quick world of `start` as its backdrop: no card is
    /// shown (nor counted as seen) until a game is begun from it.
    pub fn for_title(content: Arc<Content>, start: Start, kept: Option<Kept>) -> Result<Self, String> {
        let world = begin(&content, start.clone(), false)?;
        let mut play = Self::over(content, start, world, false, kept);
        play.title();
        Ok(play)
    }

    /// The controls card at the profile's first quick game or world, shown
    /// once and only then counted as seen. A journey never opens on it:
    /// its briefing names the key.
    fn first_card(&mut self) {
        if self.kept.is_some_and(|k| !k.seen_card) {
            self.see_card();
        }
    }

    /// The controls card shown, and counted as seen from now.
    fn see_card(&mut self) {
        self.shown = Some(Shown::Card);
        if let Some(kept) = &mut self.kept
            && !kept.seen_card
        {
            kept.seen_card = true;
            kept.save();
        }
    }

    /// The screen over a world already made.
    fn over(content: Arc<Content>, start: Start, world: World, bot: bool, kept: Option<Kept>) -> Self {
        let prefs = kept.map(|k| k.prefs).unwrap_or_default();
        let camera = opening_view(&world, 1.0, prefs.steady);
        Self {
            session: Default::default(),
            kept,
            best: false,
            world,
            start,
            cursor: None,
            camera,
            eyes: None,
            ui: 1.0,
            factor: 1.0,
            prefs,
            content,
            inventory: Inventory::default(),
            atlas: Default::default(),
            shown: None,
            journal: Default::default(),
            let_go: None,
            ending: None,
            again_armed: false,
            blast: None,
            bot,
            choices: Vec::new(),
            quit: false,
            days: None,
            sandbox: None,
            hearing_loss_s: 0.0,
            size: [1280, 720],
            route: Default::default(),
            menu: false,
        }
    }

    /// Fitted to a window of `scale_factor` (physical pixels a logical
    /// one): the camera at play density, the interface enlarged by the
    /// nearest whole number to it, or as the profile says.
    /// The picture's size, known before the first frame (a status asked
    /// at once reads the right pixels).
    pub fn sized(&mut self, size: [u32; 2]) {
        self.size = size;
    }

    pub fn fit(&mut self, scale_factor: f64) {
        self.factor = scale_factor;
        self.camera = opening_view(&self.world, scale_factor, self.prefs.steady);
        self.ui = self.enlarged(None);
    }

    /// How many times the interface is enlarged: by the window's scale
    /// factor, or the profile's own number, no more than a window of
    /// `size` fits.
    fn enlarged(&self, size: Option<[u32; 2]>) -> f32 {
        let most = size.map_or(u32::MAX, crate::title::most_scale);
        match self.prefs.scale {
            0 => (self.factor.round() as f32).max(1.0),
            n => n.min(most) as f32,
        }
    }

    pub fn prefs(&self) -> Prefs {
        self.prefs
    }

    /// The profile's settings changed: taken up, and kept.
    fn set_prefs(&mut self, prefs: Prefs) {
        self.prefs = prefs;
        self.camera.steady = prefs.steady;
        if let Some(kept) = &mut self.kept {
            kept.prefs = prefs;
            kept.save();
        }
    }

    /// The interface's picture for a window of `size`, and the cursor on it.
    fn on_interface(&self, size: [u32; 2]) -> ([u32; 2], Option<Vec2>) {
        let ui = self.ui as u32;
        (size.map(|v| v / ui), self.cursor.map(|c| c / self.ui))
    }

    /// Whether the world steps: no page holds it.
    fn running(&self) -> bool {
        !self.at_title() && self.shown.is_none() && self.end_page().is_none() && !self.carded()
    }

    /// The run's end once its page shows: a beat after it.
    fn end_page(&self) -> Option<Ending> {
        self.ending.filter(|e| {
            let (Ending::Won { step } | Ending::Lost { step, .. }) = *e;
            self.session.id.is_some() || self.world.steps >= step.saturating_add(END_BEAT_STEPS)
        })
    }

    /// How much of the input the fight reads now.
    fn reads(&self) -> Reads {
        if self.on_page() || self.ending.is_some() {
            Reads::Nothing
        } else if self.inventory.open || self.atlas.open() {
            Reads::Keys
        } else {
            Reads::All
        }
    }

    pub fn looking(&self) -> bool {
        self.eyes.is_some() && !self.at_title() && self.reads() == Reads::All
    }

    /// Whether a page is shown over the fight.
    fn on_page(&self) -> bool {
        self.shown.is_some() || self.end_page().is_some() || self.carded()
    }

    /// Once a frame, before its steps: the presses since the last frame
    /// read by the page shown (or the screen's own keys in the fight), and
    /// the inventory's mouse.
    pub fn frame(&mut self, input: &mut window::Input, size: [u32; 2]) -> Result<(), String> {
        self.cursor = Input(input).cursor();
        self.ui = self.enlarged(Some(size));
        self.size = size;
        if self.at_title() {
            self.menu(input, size);
            return Ok(());
        }
        if let Err(reason) = self.poll_save() {
            // No key pressed before the save failed belongs to the new page.
            input.release_all();
            self.choices.clear();
            self.save_failed(reason);
            return Ok(());
        }
        let before = self.reads();
        let mut input = Input(input);
        if self.days_frame(&mut input)? {
            return Ok(());
        }
        if !self.on_page() && self.ending.is_none() && !self.inventory.open && !self.bot {
            let opened = self.atlas.open();
            if (input.take(Action::Map) || (opened && input.take(Action::Pause)))
                && let Err(reason) = self.atlas.toggle(&self.world)
            {
                self.session.notice = Some((reason, self.world.steps.saturating_add(150)));
            }
            if self.atlas.open() {
                let (logical, cursor) = self.on_interface(size);
                self.atlas.frame(&mut self.world, input.0, logical, cursor);
            }
            if self.atlas.open() || opened {
                if !self.atlas.open() {
                    self.let_go = Some(Reads::Nothing);
                }
                return Ok(());
            }
        }
        if self.crossing(&mut input) {
            return Ok(());
        }
        self.keys(&mut input)?;
        if !self.at_title() && before == Reads::All {
            self.activity(&mut input);
        }
        if self.running() {
            let (on_ui, ui_cursor) = self.on_interface(size);
            if self.inventory.open && ui_cursor.is_some() {
                let gestures = Gestures {
                    grab: input.take(Action::Drag),
                    held: input.down(Action::Drag),
                    turn: input.take(Action::Turn),
                    take: input.take(Action::Take),
                    unload: input.take(Action::Unload),
                    split: input.take(Action::Split),
                };
                self.inventory
                    .input(&self.world, gestures, ui_cursor, on_ui);
            }
        }
        if self.reads() > before {
            self.let_go = Some(self.let_go.map_or(before, |r| r.min(before)));
        }
        Ok(())
    }

    /// `lines` of the wheel turned: the inventory's panel under the cursor
    /// scrolled, if it scrolls. Whether it was taken (else it zooms).
    pub fn wheel(&mut self, lines: f32, size: [u32; 2]) -> bool {
        if self.shown == Some(Shown::Journal) {
            // Down the wheel is on through the pages.
            self.turn(-lines);
            return true;
        }
        let (on_ui, ui_cursor) = self.on_interface(size);
        let Some(cursor) = ui_cursor.filter(|_| self.running() && lines != 0.0) else {
            return false;
        };
        self.atlas.open() || self.inventory.scroll(&self.world, lines, cursor, on_ui)
    }

    /// One step, fed the player's intent from the presses since the last
    /// step, unless a page holds the world. Whether it stepped.
    pub fn step(&mut self, input: &mut window::Input, size: [u32; 2]) -> bool {
        if !self.running() {
            return false;
        }
        // A button held over from a page or the inventory, or pressed for
        // it and not yet read, is not the fight's: let go and its press
        // dropped here, it acts again once pressed anew.
        if let Some(read) = self.let_go.take() {
            let mouse = |b: &window::Button| matches!(b, window::Button::Mouse(_));
            let theirs: Vec<window::Button> = input
                .held_all()
                .chain(input.pressed_all())
                .filter(|b| read == Reads::Nothing || mouse(b))
                .copied()
                .collect();
            for b in theirs {
                input.release(b);
                input.take(b);
            }
        }
        let input = Input(input);
        if self.in_days() {
            self.world.sky = self.sky();
        }
        let view = self.view();
        let lead = self
            .cursor
            .filter(|_| self.eyes.is_none() && !self.inventory.open && !self.atlas.open());
        let body = player_at(&self.world);
        let mut shown = self.camera.shown(body, size);
        if self.in_days() {
            // On a journey the wheel is for looking, not for cover: hostiles
            // fire at what the opening view would show, however far in it is
            // turned (zoomed right in, nobody beyond arm's length could fire).
            let open = opening_view(&self.world, self.factor, self.prefs.steady);
            // A long pan must not hide a hostile beside the player either.
            let base = open.shown(body, size);
            let min = (shown.centre - shown.half).min(body - base.half);
            let max = (shown.centre + shown.half).max(body + base.half);
            shown.centre = (min + max) * 0.5;
            shown.half = (max - min) * 0.5;
        }
        self.world.bots.shown = Some(if self.eyes.is_some() {
            gunfight_sim::bots::Shown {
                centre: body,
                half: Vec2::splat(gunfight_draw::FirstPerson::RANGE_M),
            }
        } else {
            shown
        });
        let playing = self.ending.is_none() && !self.bot;
        let picked = if self.looking() && playing {
            self.eyes.and_then(|eyes| eyes.aim(&self.world))
        } else {
            lead.filter(|_| playing).and_then(|c| cursor_pick(&self.world, view, c, size))
        };
        let aim = picked.map(|p| p.truncate()).or_else(|| lead.map(|c| camera::on_map(&view, c, size)));
        let aim_z = picked.zip(self.world.me()).map(|(p, me)| p.z - me.at.z);
        let busy = self
            .world
            .player
            .is_some_and(|p| gunfight_sim::tasks::busy(&self.world, p));
        if let Some(person) = self.world.player.and_then(|p| self.world.people.get_mut(p)) {
            if playing && (self.inventory.open || self.atlas.open()) {
                // Both panels own the mouse. Keep walking while reading,
                // without dispatching an old inventory gesture from the map.
                let walking = input.intent(&person.intent, None);
                person.intent = gunfight_sim::Intent {
                    trigger: false,
                    vault: false,
                    use_held: false,
                    act: if self.inventory.open {
                        self.inventory.act(busy)
                    } else {
                        None
                    },
                    ..walking
                };
            } else if playing {
                person.intent = gunfight_sim::Intent {
                    aim_z,
                    ..input.intent(&person.intent, aim)
                };
            } else if !self.bot {
                person.intent = gunfight_sim::Intent {
                    aim: person.intent.aim,
                    ..gunfight_sim::Intent::default()
                };
            }
            if playing && let Some(eyes) = self.eyes {
                person.intent.walk = eyes.walk(person.intent.walk);
            }
        }
        let asleep = gunfight_sim::needs::sleeping(&self.world);
        self.world.step();
        self.days_step();
        self.camera.step(lead, size);
        self.blast = killed::blast(&self.world).or(self.blast);
        if self.ending.is_none() {
            self.ending = self.world.run.ended;
            if matches!(self.ending, Some(Ending::Lost { .. })) && self.session.id.is_none() {
                self.again_armed = !input.down(Action::Again) && !input.pressed(Action::Again);
            }
            if let (Some(Ending::Won { .. }), Some(kept)) = (self.ending, &mut self.kept)
                && self.session.id.is_none() && self.sandbox.is_none()
            {
                let time = gunfight_sim::run::line(&self.world).clock_s;
                self.best = kept.best_s.is_none_or(|b| time < b);
                if self.best {
                    kept.best_s = Some(time);
                    kept.save();
                }
            }
        }
        if self.ending.is_some() {
            self.atlas = Default::default();
        }
        self.completed(asleep);
        true
    }

    /// The screen's keys, and the choice pressed or clicked on a page.
    fn keys(&mut self, input: &mut Input) -> Result<(), String> {
        // The beat after the run's end: no page opens (it would hold the
        // world and the end page behind it), and only a fresh `Again` press
        // after a loss (not held across death, not on victory or a retained
        // world) may skip the wait.
        if self.ending.is_some() && self.end_page().is_none() {
            self.inventory.open = false;
            if matches!(self.ending, Some(Ending::Lost { .. })) && self.session.id.is_none() {
                if !self.again_armed {
                    let _ = input.take(Action::Again);
                    if !input.down(Action::Again) {
                        self.again_armed = true;
                    }
                } else if input.take(Action::Again) {
                    self.restart(self.start.seed)?;
                }
            }
            return Ok(());
        }
        let on_page = self.on_page();
        let cursor = self.cursor.map(|c| c / self.ui);
        let clicked = match cursor {
            Some(c) if on_page && input.take(Action::Fire) => self
                .choices
                .iter()
                .find(|(_, at, s)| crate::hud::inside(c, *at, *s))
                .map(|(a, ..)| *a),
            _ => None,
        };
        if self.ending.is_some() {
            self.inventory.open = false;
        }
        let mut chose = |a: Action| clicked == Some(a) || input.take(a);
        let choosing = on_page && matches!(self.shown, None | Some(Shown::Paused));
        if choosing && self.session.id.is_some() {
            if self.session.failure.is_some() && chose(Action::Discard) {
                self.quit = true;
                return Ok(());
            }
            if chose(Action::SaveMenu) {
                if self.save() {
                    self.title();
                }
                return Ok(());
            }
            if self.ending.is_some() {
                if self.session.failure.is_none() && chose(Action::Menu) {
                    self.title();
                }
                return Ok(());
            }
        }
        // (A mind playing the player, headless: the inventory only shown.)
        if self.shown == Some(Shown::Journal) {
            self.journal_keys(&mut chose);
        } else if !on_page && self.ending.is_none() && chose(Action::Inventory) {
            self.inventory.toggle();
        } else if self.inventory.open && chose(Action::Pause) {
            self.inventory.escape();
        } else if chose(Action::Controls) {
            if self.shown == Some(Shown::Card) {
                self.shown = None;
            } else {
                // Asked for and shown: seen, wherever it was asked from.
                self.see_card();
            }
        } else if self.ending.is_none() && self.shown != Some(Shown::Card) && chose(Action::Journal)
        {
            self.open_journal();
        } else if chose(Action::Pause) {
            self.shown = match self.shown {
                Some(_) => None,
                None if self.ending.is_none() => Some(Shown::Paused),
                None => None,
            };
        } else if choosing && self.session.id.is_some() {
            // A retained world cannot be rerolled from the pause screen.
        } else if choosing && (self.kept.is_some() || self.menu) && chose(Action::Menu) {
            let setup = self.sandbox.take();
            self.title();
            if let (Some(title), Some(setup)) = (&mut self.session.title, setup) {
                title.edit_sandbox(setup);
            }
        } else if choosing && chose(Action::Again) {
            self.restart(self.start.seed)?;
        } else if choosing && chose(Action::NewSeed) {
            self.restart(crate::fresh_seed())?;
        } else if choosing && chose(Action::Quit) {
            self.quit = true;
        }
        Ok(())
    }

    fn restart(&mut self, seed: u32) -> Result<(), String> {
        if let Some(mut setup) = self.sandbox {
            setup.seed = seed;
            if let Err(error) = self.launch_sandbox(setup) {
                self.title();
                if let Some(title) = &mut self.session.title {
                    title.edit_sandbox(setup);
                    title.error(error);
                }
            }
            return Ok(());
        }
        if self.in_days() {
            return self.begin_days_again(seed);
        }
        // The same seed starts in the same room; a new map at its first.
        let room = self.start.room.filter(|_| seed == self.start.seed);
        let start = Start {
            seed,
            room,
            theme: self.start.theme.clone(),
        };
        self.replace_world(begin(&self.content, start.clone(), self.bot)?);
        self.start = start;
        self.session.notice = None;
        println!("gunfight: seed {seed}");
        Ok(())
    }

    /// The camera's view for a picture of `size`.
    pub fn view(&self) -> View {
        self.camera.view(player_at(&self.world))
    }

    /// The interface for a window of `size`: the HUD, the inventory, and
    /// the page shown over it, laid out on the interface's picture and
    /// enlarged onto the window's.
    pub fn quads(&mut self, window: [u32; 2]) -> Vec<Quad> {
        let (size, cursor) = self.on_interface(window);
        let mut quads = if let Some(title) = &self.session.title {
            let mut q = Vec::new();
            title.draw(&mut q, size, cursor);
            q
        } else {
            self.laid_out(window, size, cursor)
        };
        for q in &mut quads {
            (q.at, q.size) = (q.at * self.ui, q.size * self.ui);
            if self.prefs.contrast {
                q.colour = contrast(q.colour);
            }
        }
        quads
    }

    /// The interface on its own picture of `size`, the cursor at `cursor`.
    fn laid_out(&mut self, window: [u32; 2], size: [u32; 2], cursor: Option<Vec2>) -> Vec<Quad> {
        let on_page = self.on_page();
        if self.atlas.open() && !on_page {
            let mut quads = Vec::new();
            self.atlas.draw(&self.world, &mut quads, size, cursor);
            if let Some(p) = cursor {
                pointer(&mut quads, p);
            }
            return quads;
        }
        let crosshair = cursor.filter(|_| self.eyes.is_none() && !on_page && !self.inventory.open);
        // Where a point of the map is on the interface's picture.
        let view = self.view();
        let ui = self.ui;
        let first = self.eyes.is_some();
        let middle = Vec2::new(size[0] as f32, size[1] as f32) * 0.5;
        let project = move |point: Vec2| if first {
            middle + Vec2::Y * 48.0
        } else {
            camera::on_picture(&view, point, window) / ui
        };
        // The inventory open shows the kit itself, to the screen's foot.
        let kit = !self.inventory.open;
        let run = !self.in_days();
        let offer = !self.days_pockets();
        let mut quads = Vec::new();
        if self.looking() {
            quads.push(Quad::rect(middle - Vec2::splat(2.0), Vec2::splat(4.0), [0., 0., 0., 0.7]));
            quads.push(Quad::rect(middle - Vec2::ONE, Vec2::splat(2.0), [1.; 4]));
        }
        if kit && !on_page {
            crate::hud::senses(
                &mut quads, &self.world, size, self.prefs.steady || self.prefs.contrast,
                self.hearing_loss_s,
            );
        }
        quads.extend(crate::hud::quads_with(&self.world, (crosshair, kit, first), &project, size, (run, offer && (!first || !on_page))));
        if self.saving() {
            let label = "Saving world...";
            let x = size[0] as f32 - gunfight_draw::text_width(label, crate::hud::GRID) - 16.0;
            crate::hud::words(
                &mut quads,
                glam::vec2(x, 16.0 + crate::hud::LINE),
                1.0,
                crate::hud::INK,
                label,
            );
        }
        // (A journey lays its notice out with its own lines: `days_quads`.)
        if let Some((text, until)) = &self.session.notice
            && *until > self.world.steps
            && !self.in_days() && kit && !on_page
        {
            crate::hud::words(
                &mut quads,
                glam::vec2(16.0, 16.0 + crate::hud::LINE),
                1.0,
                crate::hud::INK,
                text,
            );
        }
        quads.extend(self.inventory.quads(&self.world, cursor, size));
        self.days_quads(&mut quads, &project, size);
        self.choices = match self.shown {
            Some(Shown::Card) if self.in_days() => self.days_controls(&mut quads, size),
            Some(Shown::Card) => pages::card(&mut quads, cursor, size),
            Some(Shown::Journal) => self.journal_page(&mut quads, cursor, size),
            Some(Shown::Paused) => {
                let place = self.start.theme.as_deref().unwrap_or_default();
                let mut lines = vec![format!("Seed {}   {place}", self.start.seed)];
                if let Some(reason) = &self.session.failure {
                    lines.push(format!("Save failed: {reason}"));
                }
                let choices = if self.session.id.is_some() {
                    let mut retained = if self.ending.is_some() {
                        vec![Action::SaveMenu]
                    } else {
                        vec![
                            Action::Pause,
                            Action::Journal,
                            Action::SaveMenu,
                            Action::Controls,
                        ]
                    };
                    if self.session.failure.is_some() {
                        retained.push(Action::Discard);
                    }
                    retained
                } else {
                    let mut choices = vec![
                        Action::Pause,
                        Action::Again,
                        Action::NewSeed,
                        Action::Journal,
                        Action::Controls,
                    ];
                    if self.kept.is_some() || self.menu {
                        choices.push(Action::Menu);
                    }
                    choices.push(Action::Quit);
                    choices
                };
                let page = Page {
                    title: "PAUSED",
                    lines: &lines,
                    choices: &choices,
                };
                pages::page(&mut quads, &page, cursor, size, self.sandbox.is_some())
            }
            None => match self.end_page() {
                Some(ending) => self.ended(&mut quads, ending, cursor, size),
                None => Vec::new(),
            },
        };
        if (on_page || self.inventory.open)
            && let Some(c) = cursor
        {
            pointer(&mut quads, c);
        }
        quads
    }

    /// The death page or the cleared page.
    fn ended(
        &self,
        quads: &mut Vec<Quad>,
        ending: Ending,
        cursor: Option<Vec2>,
        size: [u32; 2],
    ) -> Choices {
        let mut choices = if self.session.id.is_some() {
            Vec::new()
        } else {
            vec![Action::Again, Action::NewSeed, Action::Quit]
        };
        if self.kept.is_some() || self.menu {
            choices.push(Action::Menu);
        }
        let line = gunfight_sim::run::line(&self.world);
        let (title, lines) = match ending {
            Ending::Lost { .. } => ("DEAD", killed::lines(&self.world, &line, self.blast)),
            Ending::Won { .. } => {
                let hostiles = self.world.run.rooms.iter().flat_map(|r| r.hostiles.iter());
                let downed = hostiles
                    .filter(|&&h| {
                        self.world
                            .people
                            .get(h)
                            .is_some_and(|p| p.condition() == Condition::Down)
                    })
                    .count();
                let all: usize = self.world.run.rooms.iter().map(|r| r.hostiles.len()).sum();
                let best = match self.kept.filter(|_| self.sandbox.is_none()).and_then(|k| k.best_s) {
                    _ if self.best => "  a new best".to_owned(),
                    Some(b) => format!("  best {}", killed::clock(b)),
                    None => String::new(),
                };
                let lines = vec![
                    format!("Time {}{best}", killed::clock(line.clock_s)),
                    format!(
                        "{all} hostiles in {} rooms; {downed} down, still alive",
                        line.rooms
                    ),
                ];
                ("CLEARED", lines)
            }
        };
        let lines = [
            self.days_epitaph(),
            lines,
            vec![format!("Seed {}", self.start.seed)],
        ]
        .concat();
        pages::page(
            quads,
            &Page {
                title,
                lines: &lines,
                choices: &choices,
            },
            cursor,
            size,
            self.sandbox.is_some(),
        )
    }
}

/// An interface colour at high contrast: what is drawn to be read or to
/// back it is solid, the lighter of it lighter still (in the same order,
/// so a row that is off stays the dimmer); a faint veil or highlight is
/// left as it is.
fn contrast([r, g, b, a]: [f32; 4]) -> [f32; 4] {
    if a <= 0.5 {
        return [r, g, b, a];
    }
    let lift = |c: f32| {
        if r.max(g).max(b) > 0.3 {
            c + (1.0 - c) * 0.35
        } else {
            c
        }
    };
    [lift(r), lift(g), lift(b), 1.0]
}

/// A small arrow at the cursor on a page (the system's cursor is hidden).
fn pointer(quads: &mut Vec<Quad>, at: Vec2) {
    let at = crate::hud::snap(at);
    for (colour, shift) in [
        (crate::hud::SHADE, Vec2::splat(crate::hud::GRID)),
        (crate::hud::INK, Vec2::ZERO),
    ] {
        for row in 0..6 {
            let size = glam::vec2((6 - row) as f32, 1.0) * crate::hud::GRID;
            let y = row as f32 * crate::hud::GRID;
            quads.push(Quad::rect(at + shift + glam::vec2(0.0, y), size, colour));
        }
    }
}

/// The world of `start` (its seed, begun in its room), the player played
/// by a mind if `bot`.
pub fn begin(content: &Arc<Content>, start: Start, bot: bool) -> Result<World, String> {
    let districts = match start.theme.as_deref() {
        Some("street") => Some(1),
        Some("block") => Some(2),
        Some("town") => Some(4),
        _ => None,
    };
    let mut world = if let Some(count) = districts {
        if start.room.is_some() {
            return Err("--room requires a room objective".into());
        }
        gunfight_sim::map::town(content.clone(), start.seed, count)?
    } else {
        gunfight_sim::map::world(content.clone(), start.seed, start.theme.as_deref())?
    };
    if let Some(n) = start.room {
        gunfight_sim::run::start_in(&mut world, n)?;
    }
    if bot && let Some(player) = world.player {
        gunfight_sim::bots::adopt(&mut world, player, "operator")?;
    }
    Ok(world)
}

/// One wheel notch closer on the street. Keep the same projection for
/// the picture, pointer and camera bounds, and leave room starts alone.
fn opening_view(world: &World, factor: f64, steady: bool) -> Camera {
    let mut camera = Camera::new(factor, steady);
    if gunfight_sim::residents::outbreak(world) {
        camera.zoom(1.0);
    }
    camera
}

/// Where the player stands on the map (the camera's centre); the map's
/// origin while there is none.
pub fn player_at(world: &World) -> Vec2 {
    world
        .me()
        .or_else(|| {
            world
                .settlement
                .lives
                .last()
                .and_then(|id| world.people.get(*id))
        })
        .map_or(Vec2::ZERO, |p| p.at.truncate())
}

fn cursor_pick(world: &World, view: View, pixel: Vec2, size: [u32; 2]) -> Option<glam::Vec3> {
    use gunfight_sim::sight;
    let by = world.player?;
    let (floor, rise) = view.pixel_line(pixel, size)?;
    let eye = sight::looker(world, by)?;
    world.people.iter().filter_map(|(id, p)| {
        if id == by || gunfight_sim::bots::status(world, id) != gunfight_sim::bots::Status::Active {
            return None;
        }
        let point = p.rig.pick(&world.content.people.rig, floor, rise)?;
        if sight::smoke_blocks(world, eye.eye, point) { return None; }
        if eye.view.share(eye.facing, point.truncate() - eye.eye.truncate()) <= 0.0 { return None; }
        sight::clear(world, (eye.eye, point), &sight::matter(world, id)).then_some(point)
    }).max_by(|a, b| a.z.total_cmp(&b.z))
}

#[cfg(test)]
mod tests {
    use window::{Button, KeyCode};

    use super::*;

    fn play() -> Play {
        let data = std::path::Path::new(crate::ASSETS).join("data");
        let content = Arc::new(Content::load(&data).unwrap());
        Play::new(
            content,
            Start {
                seed: 6,
                room: None,
                theme: None,
            },
            false,
            None,
        )
        .unwrap()
    }

    #[test]
    fn cursor_pick_stays_on_the_visible_rig_off_centre() {
        use gunfight_sim::body::{self, Part};
        let mut p = play();
        let me = p.world.player.unwrap();
        // A clear patch outside the generated layout: no wall or other
        // figure can mask the pick we are measuring here.
        let from = glam::Vec3::new(250., 250., 0.);
        let facing = 0.;
        let actor = p.world.people.get_mut(me).unwrap();
        actor.at = from;
        actor.facing = facing;
        actor.intent.aim = from.truncate() + Vec2::X;
        let spot = from + glam::Vec3::new(3., 0., 0.45);
        let other = body::spawn(&mut p.world, spot, facing);
        body::walk::pose_one(&mut p.world, me);
        let rig = &p.world.people.get(other).unwrap().rig;
        let visible = rig.at(Part::Torso);
        let h = gunfight_draw::Look::load().unwrap().camera_m;
        for dx in [-15., 0., 15.] {
            let view = View { centre: visible.truncate() + Vec2::X * dx, pixels_per_m: 32. };
            let floor = view.centre + (visible.truncate() - view.centre) * (h / (h - visible.z));
            let pixel = camera::on_picture(&view, floor, [1280, 720]);
            assert!(gunfight_sim::sight::clear(&p.world, (p.world.me().unwrap().head(), visible), &[]));
            let point = cursor_pick(&p.world, view, pixel, [1280, 720]).expect("visible rig under cursor");
            assert!(rig.ray(&p.content.people.rig, (point, glam::Vec3::Z, 0.)).is_some(), "{dx}: {point} outside the rig");
        }
        let view = View { centre: visible.truncate(), pixels_per_m: 32.0 };
        let pick = |world: &World| cursor_pick(world, view, Vec2::new(640., 360.), [1280, 720]);
        p.world.smokes.push(gunfight_sim::world::SmokeCloud {
            born: 0, life: 900, at: from.lerp(visible, 0.5), radius_m: 2.0,
        });
        p.world.steps = 150;
        assert!(pick(&p.world).is_none());
        p.world.steps = 901;
        assert!(pick(&p.world).is_some());
        p.world.people.get_mut(other).unwrap().health.down = true;
        assert!(pick(&p.world).is_none());
    }

    #[test]
    fn cursor_distance_blends_both_rest_poses_and_click_leaves_rest() {
        use gunfight_sim::{body::walk, weapon};
        let mut play = play();
        let mut checked = [false; 2];
        for seed in 0..32 {
            play.begin_days(seed, false).unwrap();
            let id = play.world.player.unwrap();
            let short = weapon::held_handgun(&play.world, id);
            if checked[usize::from(short)] { continue; }
            let mut pose = |range, trigger| {
                let p = play.world.people.get_mut(id).unwrap();
                p.at = glam::Vec3::new(250., 250., 0.);
                p.facing = 0.;
                p.intent.aim = p.at.truncate() + Vec2::X * range;
                p.intent.trigger = trigger;
                walk::pose_one(&mut play.world, id);
                let held = play.world.me().unwrap().held.unwrap();
                (held.at.translation.x, held.at.matrix3.x_axis)
            };
            let (out, _) = pose(4., false);
            let (mid, _) = pose(1.4, false);
            let (close, relaxed) = pose(0.55, false);
            let (_, active) = pose(0.55, true);
            assert!(out > mid && mid > close, "short={short}: {out} {mid} {close}");
            assert!(active.z > relaxed.z);
            if !short { assert!(relaxed.y > active.y + 0.2); }
            checked[usize::from(short)] = true;
            if checked == [true; 2] { return; }
        }
        panic!("missing pose coverage: {checked:?}");
    }

    #[test]
    fn bleeding_player_can_crawl_shoot_and_dress_a_wound() {
        use gunfight_sim::{Act, Intent, Pace, body::{Part, health::Wound}, items};
        let mut play = play();
        let me = play.world.player.unwrap();
        let threshold = play.world.content.people.health.down_hp;
        let p = play.world.people.get_mut(me).unwrap();
        p.health.hp = threshold;
        p.health.wounds.push(Wound { part: Part::Torso, bleed_hp_s: 1.0, stopped: false });
        let start = p.at;
        p.intent.walk = Vec2::X;
        p.intent.pace = Pace::Run;
        p.intent.vault = true;
        for _ in 0..30 {
            play.world.step();
        }
        let p = play.world.me().unwrap();
        assert!(p.health.crawling(threshold) && p.ragdoll.is_none());
        assert!(p.head().z - p.at.z < 0.75 && p.vault.is_none());
        assert!(p.at.x > start.x && p.velocity.length() < 1.5);

        let size = [1280, 720];
        let mut input = window::Input::default();
        input.cursor = Some([900., 360.]);
        input.press(Button::Mouse(window::MouseButton::Left));
        play.frame(&mut input, size).unwrap();
        play.step(&mut input, size);
        assert!(play.world.events.iter().any(|e| matches!(e, gunfight_sim::Event::Shot { by, .. } if *by == me)));
        let mut input = window::Input::default();
        input.press(Button::Key(KeyCode::Tab));
        play.frame(&mut input, size).unwrap();
        assert!(play.inventory.open);

        let world = &mut play.world;
        world.people.get_mut(me).unwrap().intent = Intent {
            act: Some(Act::PutAway),
            ..Intent::default()
        };
        for _ in 0..90 {
            world.step();
            if items::in_hands(&world.items, me).is_none() {
                break;
            }
        }
        let def = world.content.item_id("med.bandage").unwrap();
        let at = world.me().unwrap().at;
        let item = world.items.insert(items::Item::new(def, items::Place::Ground(at)));
        let take = items::Move { item, to: items::To::Hands };
        items::plan(world, me, take).unwrap();
        world.people.get_mut(me).unwrap().intent = Intent {
            act: Some(Act::Move(take)),
            use_held: true,
            ..Intent::default()
        };
        for _ in 0..300 {
            world.step();
            if world.me().unwrap().health.hp > threshold {
                break;
            }
        }
        let p = world.me().unwrap();
        assert!(p.health.wounds.iter().all(|w| w.stopped));
        assert!(p.health.hp > threshold && !p.health.crawling(threshold));
    }

    #[test]
    fn first_person_walk_and_fire_follow_the_same_eye_not_the_cursor() {
        let mut p = play();
        let size = [1280, 720];
        let mut input = window::Input::default();
        input.cursor = Some([0., 0.]);
        input.focused = true;
        input.captured = window::Capture::Locked;
        let mut eyes = crate::first::Eyes::new(&p.world);
        let before = eyes.camera(&p.world).unwrap();
        input.look = [180., -80.];
        eyes.turn(&input, 1. / 60.);
        let camera = eyes.camera(&p.world).unwrap();
        assert!(camera.forward.z > before.forward.z);
        let ahead = camera.forward.truncate().normalize();
        assert!(ahead.perp_dot(before.forward.truncate()) > 0.);
        p.eyes = Some(eyes);
        input.press(Button::Key(KeyCode::KeyW));
        for _ in 0..6 {
            p.frame(&mut input, size).unwrap();
            p.step(&mut input, size);
            input.seen();
        }
        assert!(p.world.me().unwrap().intent.walk.distance(ahead) < 1e-5);
        input.press(Button::Mouse(window::MouseButton::Left));
        p.frame(&mut input, size).unwrap();
        p.step(&mut input, size);
        let by = p.world.player.unwrap();
        assert!(p.world.events.iter().any(|event| matches!(event,
            gunfight_sim::Event::Shot { by: id, toward, .. }
                if *id == by && toward.normalize().dot(camera.forward) > 0.94
        )));
        p.inventory.open = true;
        assert!(!p.looking());
    }

    #[test]
    fn cursor_click_uses_this_step_not_the_last_pose() {
        let mut p = play();
        let size = [1280, 720];
        p.camera.steady = true;
        let mut input = window::Input::default();
        input.cursor = Some([900., 360.]);
        for _ in 0..5 {
            p.frame(&mut input, size).unwrap();
            p.step(&mut input, size);
            input.seen();
        }
        input.cursor = Some([640., 120.]);
        input.press(Button::Mouse(window::MouseButton::Left));
        p.frame(&mut input, size).unwrap();
        p.step(&mut input, size);
        let by = p.world.player.unwrap();
        let direction = p.world.events.iter().find_map(|e| match e {
            gunfight_sim::Event::Shot { by: id, toward, .. } if *id == by => Some(toward.truncate().normalize_or_zero()),
            _ => None,
        }).expect("a click in play");
        assert!(direction.y > 0.95, "clicked above, got {direction:?}");
    }

    /// A real click stays down for several steps: the click that closes
    /// a page (the controls card, the pause page's resume) is the page's,
    /// and the button still held after it fires nothing in the fight.
    #[test]
    fn a_click_that_closes_a_page_fires_no_shot() {
        let size = [1280, 720];
        let left = Button::Mouse(window::MouseButton::Left);
        for (page, choice) in [
            (Shown::Card, Action::Controls),
            (Shown::Paused, Action::Pause),
            (Shown::Journal, Action::Pause),
        ] {
            let mut play = play();
            play.shown = Some(page);
            play.quads(size);
            let (_, at, wide) = *play
                .choices
                .iter()
                .find(|(a, ..)| *a == choice)
                .expect("the page's choice");
            let middle = at + wide / 2.0;
            // The frame takes the press (and the engine takes it from the
            // steps' input too); the button stays held for 8 steps.
            let mut frame = window::Input::default();
            frame.cursor = Some([middle.x, middle.y]);
            frame.press(left);
            play.frame(&mut frame, size).unwrap();
            assert_eq!(play.shown, None, "{page:?}: the click closed it");
            let mut steps = window::Input::default();
            steps.cursor = frame.cursor;
            steps.press(left);
            steps.take(left);
            let me = play.world.player.unwrap();
            for _ in 0..8 {
                play.step(&mut steps, size);
                let shot = play
                    .world
                    .events
                    .iter()
                    .any(|e| matches!(e, gunfight_sim::Event::Shot { by, .. } if *by == me));
                assert!(!shot, "{page:?}: the click that closed it fired a shot");
            }
        }
    }

    fn press(play: &mut Play, key: KeyCode) {
        let mut input = window::Input::default();
        input.press(Button::Key(key));
        play.frame(&mut input, [1280, 720]).unwrap();
    }

    fn click(play: &mut Play, choice: Action) {
        play.quads([1280, 720]);
        let (_, at, wide) = *play
            .choices
            .iter()
            .find(|(a, ..)| *a == choice)
            .expect("the page's choice");
        let middle = at + wide / 2.0;
        let mut input = window::Input::default();
        input.cursor = Some([middle.x, middle.y]);
        input.press(Button::Mouse(window::MouseButton::Left));
        play.frame(&mut input, [1280, 720]).unwrap();
    }

    /// I opens the journal from the fight and from the pause page (there
    /// also clicked), and it leaves the way it came, by I, Esc or its
    /// choice; the world is not stepped while it is read.
    #[test]
    fn the_journal_holds_the_world_and_leaves_the_way_it_came() {
        let size = [1280, 720];
        let mut play = play();
        assert!(play.step(&mut window::Input::default(), size));
        let steps = play.world.steps;
        for leave in [KeyCode::KeyI, KeyCode::Escape] {
            press(&mut play, KeyCode::KeyI);
            assert_eq!(play.shown, Some(Shown::Journal));
            assert!(!play.step(&mut window::Input::default(), size));
            press(&mut play, leave);
            assert_eq!(play.shown, None, "{leave:?} from the fight's journal");
            press(&mut play, KeyCode::Escape);
            press(&mut play, KeyCode::KeyI);
            assert_eq!(play.shown, Some(Shown::Journal));
            press(&mut play, leave);
            assert_eq!(play.shown, Some(Shown::Paused), "{leave:?} back to pause");
            click(&mut play, Action::Journal);
            assert_eq!(
                play.shown,
                Some(Shown::Journal),
                "clicked on the pause page"
            );
            assert!(!play.step(&mut window::Input::default(), size));
            click(&mut play, Action::Pause);
            assert_eq!(play.shown, Some(Shown::Paused), "its choice, back to pause");
            press(&mut play, KeyCode::Escape);
            assert_eq!(play.shown, None);
        }
        assert_eq!(play.world.steps, steps, "the clock stood still throughout");
        assert!(play.step(&mut window::Input::default(), size));
    }

    /// Under the journal the pause page's keys (again, new seed, quit, the
    /// title, save) and the fight's choose nothing, and neither do they once
    /// it is left for the pause page; its pages turn no further than the
    /// first and the last, by A and D and by the wheel.
    #[test]
    fn the_journal_reads_only_its_own_keys() {
        use KeyCode as K;
        let size = [1280, 720];
        let mut play = play();
        for _ in 0..3 {
            play.step(&mut window::Input::default(), size);
        }
        let (steps, seed) = (play.world.steps, play.world.seed);
        press(&mut play, K::Escape);
        press(&mut play, K::KeyI);
        for key in [
            K::KeyR,
            K::KeyN,
            K::KeyQ,
            K::KeyM,
            K::KeyP,
            K::Tab,
            K::Delete,
        ] {
            press(&mut play, key);
            assert_eq!(play.shown, Some(Shown::Journal), "{key:?} left the journal");
        }
        press(&mut play, K::Escape);
        assert_eq!(play.shown, Some(Shown::Paused));
        assert!(!play.quit && !play.at_title() && !play.inventory.open);
        assert_eq!((play.world.steps, play.world.seed), (steps, seed));
        press(&mut play, K::KeyI);
        play.quads(size);
        let last = play.journal.pages - 1;
        for _ in 0..=last {
            press(&mut play, K::KeyD);
        }
        assert_eq!(play.journal.page, last, "D stops at the last page");
        assert!(play.wheel(-3.0, size), "the journal takes the wheel");
        assert_eq!(play.journal.page, last);
        assert!(play.wheel(last as f32 + 2.0, size));
        press(&mut play, K::KeyA);
        assert_eq!(play.journal.page, 0, "the wheel and A stop at the first");
    }

    /// A long journal on the smallest picture (400 by 240) is more pages,
    /// never less of it: every page keeps its choices on the picture, and
    /// the pages turn only when there is more than one.
    #[test]
    fn a_long_journal_is_paged_onto_a_small_picture() {
        use gunfight_sim::journal::Section;
        let line = "a long entry about water, bread and a promise to the neighbour";
        let long: Vec<Section> = ["Condition", "Provisions", "Commitments", "Map marks"]
            .into_iter()
            .map(|title| Section {
                title,
                lines: vec![line.to_owned(); 7],
            })
            .collect();
        let short = [Section {
            title: "Condition",
            lines: vec!["Well".to_owned()],
        }];
        let mut counts = Vec::new();
        for size in [[400, 240], [1280, 720]] {
            let (w, h) = (size[0] as f32, size[1] as f32);
            let (_, pages) = pages::journal(&mut Vec::new(), &long, (0, "back"), None, size);
            assert!(pages > 1, "{size:?}: the long journal is one page");
            for page in 0..pages + 2 {
                let mut quads = Vec::new();
                let (choices, n) = pages::journal(&mut quads, &long, (page, "back"), None, size);
                assert_eq!(n, pages, "the page shown changes no count");
                for a in [Action::Earlier, Action::Later, Action::Pause] {
                    let (_, at, s) = choices.iter().find(|(c, ..)| *c == a).expect("a choice");
                    assert!(at.x >= 0.0 && at.y >= 0.0 && at.x + s.x <= w && at.y + s.y <= h);
                }
                let written = quads.iter().filter(|q| q.text.is_some());
                // (The heading, the count and three choices, each shadowed.)
                assert!(written.clone().count() > 10, "page {page} is blank");
                assert!(written.into_iter().all(|q| q.at.x + q.size.x <= w));
            }
            let (choices, n) = pages::journal(&mut Vec::new(), &short, (9, "back"), None, size);
            assert_eq!((n, choices.len()), (1, 1), "a short journal only leaves");
            counts.push(pages);
        }
        assert!(counts[0] > counts[1], "the small picture takes more pages");
    }

    /// The inventory's mouse is not the fight's: the left button held in
    /// it (a drag) as Tab shuts it fires nothing until it is let go.
    #[test]
    fn a_button_held_as_the_inventory_shuts_fires_no_shot() {
        let size = [1280, 720];
        let left = Button::Mouse(window::MouseButton::Left);
        let mut play = play();
        play.inventory.toggle();
        let mut frame = window::Input::default();
        frame.cursor = Some([640.0, 360.0]);
        frame.press(left);
        play.frame(&mut frame, size).unwrap();
        let mut frame = window::Input::default();
        frame.cursor = Some([640.0, 360.0]);
        frame.press(left);
        frame.take(left);
        frame.press(Button::Key(KeyCode::Tab));
        play.frame(&mut frame, size).unwrap();
        assert!(!play.inventory.open, "Tab shut it");
        let mut steps = window::Input::default();
        steps.cursor = frame.cursor;
        steps.press(left);
        steps.take(left);
        let me = play.world.player.unwrap();
        for _ in 0..8 {
            play.step(&mut steps, size);
            let shot = play
                .world
                .events
                .iter()
                .any(|e| matches!(e, gunfight_sim::Event::Shot { by, .. } if *by == me));
            assert!(!shot, "the button held from the inventory fired a shot");
        }
        // Let go and clicked again: it fires.
        steps.release(left);
        play.step(&mut steps, size);
        steps.press(left);
        let mut fired = false;
        for _ in 0..8 {
            play.step(&mut steps, size);
            fired |= play
                .world
                .events
                .iter()
                .any(|e| matches!(e, gunfight_sim::Event::Shot { by, .. } if *by == me));
        }
        assert!(fired, "a fresh click fires");
    }

    /// A press not yet read when the inventory shuts (the left button and
    /// Tab in the same frame, the click even let go before the step) was
    /// the inventory's: it fires nothing.
    #[test]
    fn a_click_pressed_with_tab_as_the_inventory_shuts_fires_no_shot() {
        let size = [1280, 720];
        let left = Button::Mouse(window::MouseButton::Left);
        for let_go in [false, true] {
            let mut play = play();
            play.inventory.toggle();
            let mut frame = window::Input::default();
            frame.cursor = Some([640.0, 360.0]);
            frame.press(left);
            frame.press(Button::Key(KeyCode::Tab));
            play.frame(&mut frame, size).unwrap();
            assert!(!play.inventory.open, "Tab shut it");
            // The steps' input: the click still pending (the frame never
            // read it), held or already let go.
            let mut steps = window::Input::default();
            steps.cursor = frame.cursor;
            steps.press(left);
            if let_go {
                steps.release(left);
            }
            let me = play.world.player.unwrap();
            for _ in 0..8 {
                play.step(&mut steps, size);
                steps.seen();
                let shot = play
                    .world
                    .events
                    .iter()
                    .any(|e| matches!(e, gunfight_sim::Event::Shot { by, .. } if *by == me));
                assert!(!shot, "let go {let_go}: the inventory's click fired a shot");
            }
        }
    }

    /// No page opens in the beat after the run's end (F1's controls card
    /// would hold the world and the end page behind it): the beat runs
    /// on and the end page shows if the player does nothing. Keys held across
    /// death (R reloading) and non-retry keys (Q leaning) never choose during
    /// the beat.
    #[test]
    fn in_the_beat_after_the_end_no_page_opens_and_the_fights_keys_choose_nothing() {
        let size = [1280, 720];
        let mut play = play();
        let player = play.world.player.unwrap();
        play.world.people.get_mut(player).unwrap().health.hp = -1.0;
        // R held across death (reloading): must not trigger Again.
        let mut death_input = window::Input::default();
        death_input.press(Button::Key(KeyCode::KeyR));
        assert!(play.step(&mut death_input, size));
        assert!(
            play.world.run.ended.is_some(),
            "the run ends with the player dead"
        );
        // Keep R held across subsequent frames during the beat.
        for _ in 0..3 {
            let mut held_r = window::Input::default();
            held_r.press(Button::Key(KeyCode::KeyR));
            play.frame(&mut held_r, size).unwrap();
            let mut q = window::Input::default();
            q.press(Button::Key(KeyCode::KeyQ));
            // Q frame has R up; test Q alone without releasing R first by keeping R down.
            q.press(Button::Key(KeyCode::KeyR));
            play.frame(&mut q, size).unwrap();
            play.step(&mut window::Input::default(), size);
        }
        for key in [KeyCode::F1, KeyCode::Escape] {
            let mut input = window::Input::default();
            input.press(Button::Key(key));
            input.press(Button::Key(KeyCode::KeyR));
            play.frame(&mut input, size).unwrap();
            assert_eq!(play.shown, None, "{key:?} opened a page in the beat");
        }
        assert!(
            play.world.run.ended.is_some() && !play.quit,
            "a held reload or fight key chose during the beat"
        );
        while play.world.steps < END_BEAT_STEPS {
            assert!(
                play.step(&mut window::Input::default(), size),
                "the beat runs on"
            );
        }
        let stopped = play.world.steps;
        assert!(!play.step(&mut window::Input::default(), size));
        assert_eq!(play.world.steps, stopped, "a displayed result freezes time");
        assert!(
            play.end_page().is_some(),
            "the end page shows after the beat"
        );
        let mut input = window::Input::default();
        input.press(Button::Key(KeyCode::KeyR));
        play.frame(&mut input, size).unwrap();
        assert!(
            play.world.run.ended.is_none(),
            "R on the page begins the run again"
        );
    }

    /// A fresh Again press after loss restarts immediately during the beat,
    /// while an Again key held across death waits until released and pressed
    /// anew; victory still runs the full beat.
    #[test]
    fn fresh_again_restarts_during_loss_beat_but_held_waits_for_release() {
        let size = [1280, 720];
        // 1. Clean fresh press on the very first frame after loss.
        let mut play = play();
        let player = play.world.player.unwrap();
        play.world.people.get_mut(player).unwrap().health.hp = -1.0;
        assert!(play.step(&mut window::Input::default(), size));
        assert!(play.ending.is_some() && play.end_page().is_none());
        let mut fresh = window::Input::default();
        fresh.press(Button::Key(KeyCode::KeyR));
        play.frame(&mut fresh, size).unwrap();
        assert!(play.ending.is_none(), "fresh Again restarted immediately");
        assert!(play.world.run.ended.is_none());
        assert!(play.changed(), "restart flagged world swap");

        // 2. Held across death: ignored while held, arms on release, then restarts.
        let mut play = super::tests::play();
        let player = play.world.player.unwrap();
        play.world.people.get_mut(player).unwrap().health.hp = -1.0;
        let mut held = window::Input::default();
        held.press(Button::Key(KeyCode::KeyR));
        assert!(play.step(&mut held, size));
        held.seen();
        play.frame(&mut held, size).unwrap();
        assert!(play.ending.is_some(), "still held R does not restart");
        held.release(Button::Key(KeyCode::KeyR));
        play.frame(&mut held, size).unwrap();
        assert!(play.ending.is_some(), "releasing R only arms retry");
        held.press(Button::Key(KeyCode::KeyR));
        play.frame(&mut held, size).unwrap();
        assert!(play.ending.is_none(), "fresh press after release restarts");

        // 3. Victory does not skip the beat on Again.
        let mut play = super::tests::play();
        play.ending = Some(Ending::Won { step: play.world.steps });
        play.again_armed = true;
        let mut press = window::Input::default();
        press.press(Button::Key(KeyCode::KeyR));
        play.frame(&mut press, size).unwrap();
        assert!(play.ending.is_some(), "victory keeps its beat");
    }

    /// Quick play as picked on the title keeps its place and seed through
    /// the same again and a new seed; a plain quick play forces no theme.
    #[test]
    fn customized_quick_play_begins_again_as_it_was_picked() {
        let mut play = play();
        let seed = Some(11);
        for place in ["open", "street"] {
            let place = Some(place.to_owned());
            let custom = crate::title::Choice::Custom {
                seed,
                place: place.clone(),
            };
            play.choose(custom).unwrap();
            assert_eq!((play.world.seed, &play.start.theme), (11, &place));
            assert!(!play.at_title() && play.shown.is_none() && play.ending.is_none());
            play.restart(play.start.seed).unwrap();
            assert_eq!((play.world.seed, &play.start.theme), (11, &place));
            play.restart(12).unwrap();
            assert_eq!((play.world.seed, &play.start.theme), (12, &place));
            assert!(play.step(&mut window::Input::default(), [1280, 720]));
        }
        let nowhere = crate::title::Choice::Custom {
            seed,
            place: Some("nowhere".to_owned()),
        };
        assert!(play.choose(nowhere).is_err(), "an unknown place is refused");
        play.choose(crate::title::Choice::Quick).unwrap();
        assert_eq!(play.start.theme, None);
    }

    #[test]
    fn high_contrast_is_solid_and_keeps_the_order_of_what_is_read() {
        use crate::hud::{DIM, INK, SHADE};
        let lum = |c: [f32; 4]| c[0] + c[1] + c[2];
        let (ink, dim, shade) = (contrast(INK), contrast(DIM), contrast(SHADE));
        assert!(lum(ink) > lum(dim) && lum(dim) > lum(DIM) && lum(shade) == 0.0);
        assert!([ink, dim, shade].iter().all(|c| c[3] == 1.0));
        let faint = [1.0, 1.0, 1.0, 0.08];
        assert_eq!(contrast(faint), faint);
    }

    /// Fair is what the screen shows now: zoomed all the way in, a hostile
    /// a few metres off, outside the picture, is not on the camera (and so
    /// holds its fire); at the zoom the game starts at, the same point is.
    #[test]
    fn the_hostiles_camera_is_the_picture_at_its_zoom() {
        let size = [1280, 720];
        let mut play = play();
        let at = player_at(&play.world);
        let off = at + Vec2::new(6.0, 0.0);
        play.step(&mut window::Input::default(), size);
        assert!(
            gunfight_sim::bots::on_camera(&play.world, off),
            "6 m off is in the picture"
        );
        play.camera.zoom(10.0);
        play.step(&mut window::Input::default(), size);
        let half = play.world.bots.shown.unwrap().half;
        let picture = play.camera.view(at).pixels_per_m;
        assert_eq!(
            half,
            Vec2::new(640.0, 360.0) / picture,
            "the picture's own half"
        );
        assert!(
            !gunfight_sim::bots::on_camera(&play.world, off),
            "zoomed in, 6 m off is not"
        );
    }
}
