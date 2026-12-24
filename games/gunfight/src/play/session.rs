//! The menu owns the decision to retain a world. No game system reads its id.
use super::{Play, Reads, Shown, Start};
use crate::{
    bindings::{Action, shown},
    input::Input,
    store,
    title::{Choice, Title},
};
use gunfight_sim::{World, map, needs, run::Ending};
use std::sync::Arc;

fn outbreak_hint() -> String {
    format!(
        "{} loot   {} kit",
        shown(Action::Interact),
        shown(Action::Inventory)
    )
}

#[derive(Default)]
pub(super) struct Session {
    pub title: Option<Title>,
    pub id: Option<store::Token>,
    autosave: store::Autosave,
    pub notice: Option<(String, u64)>,
    pub failure: Option<String>,
    pub changed: bool,
}

impl Play {
    pub fn title(&mut self) {
        let (entries, issue) = match store::list(&self.content) {
            Ok(entries) => (entries, None),
            Err(e) => (Vec::new(), Some(e)),
        };
        let themes = self.content.plan.map.themes.keys().cloned().collect();
        let mut title = Title::new(entries, self.start.seed).offering(themes, self.prefs);
        if let Some(e) = issue {
            title.error(e);
        }
        self.session = Session {
            title: Some(title),
            ..Session::default()
        };
        self.shown = None;
        self.days = None;
        self.sandbox = None;
        self.menu = true;
        self.inventory = Default::default();
        self.choices.clear();
    }

    pub fn at_title(&self) -> bool {
        self.session.title.is_some()
    }

    pub fn changed(&mut self) -> bool {
        std::mem::take(&mut self.session.changed)
    }

    pub(super) fn menu(&mut self, input: &mut window::Input, size: [u32; 2]) {
        let (logical, cursor) = self.on_interface(size);
        let Some(title) = &mut self.session.title else {
            return;
        };
        title.fits(crate::title::most_scale(size));
        let choice = title.frame(input, logical, cursor);
        let prefs = title.prefs();
        if prefs != self.prefs {
            self.set_prefs(prefs);
        }
        if let Some(choice) = choice {
            input.release_all();
            if let Err(reason) = self.choose(choice)
                && let Some(t) = &mut self.session.title
            {
                t.error(reason);
            }
        }
    }

    /// A thrown-away round from `seed`, in `theme` if one is picked.
    fn quick(&mut self, seed: u32, theme: Option<String>) -> Result<(), String> {
        let start = Start {
            seed,
            room: None,
            theme,
        };
        let world = super::begin(&self.content, start.clone(), false)?;
        let notice = (!world.settlement.places.is_empty()).then(outbreak_hint);
        self.enter(world, None, notice);
        self.start = start;
        Ok(())
    }

    pub(super) fn choose(&mut self, choice: Choice) -> Result<(), String> {
        let (world, id, notice) = match choice {
            Choice::Quit => {
                self.quit = true;
                return Ok(());
            }
            Choice::Delete(id) => {
                let result = store::delete(&id);
                self.title();
                return result;
            }
            Choice::Days => return self.begin_days(crate::fresh_seed(), true),
            Choice::Sandbox(setup) => return self.launch_sandbox(setup),
            Choice::Quick => return self.quick(crate::fresh_seed(), None),
            Choice::Custom { seed, place } => {
                return self.quick(seed.unwrap_or_else(crate::fresh_seed), place);
            }
            Choice::New {
                name,
                seed,
                districts,
            } => {
                let world = map::town(self.content.clone(), seed, districts)?;
                // (A browser has nowhere to keep it: played, and gone with the page.)
                if cfg!(target_family = "wasm") {
                    (world, None, Some("Not saved: a browser keeps no worlds".into()))
                } else {
                    let id = store::create(name, &world)?;
                    (world, Some(id), Some(outbreak_hint()))
                }
            }
            Choice::Load(id) => {
                let (world, id, notice) = store::load(&id, Arc::clone(&self.content))?;
                if world.player.is_none() {
                    return Err("Choose a new arrival for this world".into());
                }
                (world, Some(id), notice)
            }
            Choice::Arrive(id) => {
                let (mut world, mut id, notice) = store::load(&id, Arc::clone(&self.content))?;
                map::successor(&mut world)?;
                store::save(&mut id, &world)?;
                (world, Some(id), notice)
            }
        };
        self.enter(world, id, notice);
        Ok(())
    }

    fn enter(&mut self, world: World, id: Option<store::Token>, notice: Option<String>) {
        self.start = Start {
            seed: world.seed,
            room: None,
            theme: None,
        };
        let notice = notice.map(|s| (s, world.steps.saturating_add(600)));
        self.days = None;
        self.session = Session {
            id,
            notice,
            changed: true,
            ..Session::default()
        };
        self.replace_world(world);
        self.first_card();
    }

    pub(super) fn replace_world(&mut self, world: World) {
        self.world = world;
        self.reset_view();
    }

    /// What the screen kept of the world it showed, let go for another.
    pub(super) fn reset_view(&mut self) {
        self.atlas = Default::default();
        self.camera = super::opening_view(&self.world, self.factor, self.prefs.steady);
        self.inventory = Default::default();
        self.choices.clear();
        self.let_go = Some(Reads::Nothing);
        self.shown = None;
        self.hearing_loss_s = 0.0;
        self.ending = None;
        self.again_armed = false;
        self.best = false;
        self.blast = None;
        self.session.changed = true;
    }

    /// Keep a failed commit in memory. The page stays open and the live world
    /// cannot be replaced by a successor or an older on-disk copy.
    pub fn save(&mut self) -> bool {
        if let Some(id) = &mut self.session.id
            && let Err(e) = self.session.autosave.flush(id, &self.world)
        {
            self.save_failed(e);
            return false;
        }
        self.session.failure = None;
        true
    }

    pub(super) fn save_failed(&mut self, reason: String) {
        eprintln!("world save: {reason}");
        self.session.failure = Some(reason.chars().take(55).collect());
        self.session.notice = None;
        self.shown = Some(Shown::Paused);
    }

    fn saved(&mut self) {
        self.session.failure = None;
        self.session.notice = Some(("World saved".into(), self.world.steps.saturating_add(120)));
    }

    pub(super) fn poll_save(&mut self) -> Result<(), String> {
        if self.session.autosave.finished()
            && let Some(id) = &mut self.session.id
        {
            self.session.autosave.join(id)?;
            self.saved();
        }
        Ok(())
    }

    pub(super) fn saving(&self) -> bool {
        self.session.autosave.busy()
    }

    pub(super) fn completed(&mut self, asleep: bool) {
        let Some(id) = &mut self.session.id else {
            return;
        };
        if matches!(self.ending, Some(Ending::Lost { .. })) {
            self.world.player = None;
            self.save();
            return;
        }
        if self.world.steps.is_multiple_of(18_000) || (asleep && !needs::sleeping(&self.world)) {
            self.session.autosave.request();
        }
        match self.session.autosave.start(id, &self.world) {
            Ok(true) => self.saved(),
            Ok(false) => {}
            Err(reason) => self.save_failed(reason),
        }
    }

    pub(super) fn activity(&mut self, input: &mut Input) {
        // (Eating, drinking and sleeping are no part of a journey.)
        if !self.running() || self.ending.is_some() || self.inventory.open || self.bot || self.in_days() {
            return;
        }
        let Some(who) = self.world.player else { return };
        for (key, action) in [
            (Action::Drink, needs::Action::Drink),
            (Action::Eat, needs::Action::Eat),
            (Action::Rest, needs::Action::Rest),
        ] {
            if input.take(key) {
                self.session.notice = needs::act(&mut self.world, who, action)
                    .err()
                    .map(|e| (e, self.world.steps.saturating_add(120)));
                break;
            }
        }
    }
}
