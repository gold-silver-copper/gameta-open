//! Ten days out as the screen plays it (`gunfight_sim::campaign`): the
//! day's card before its ground (the day, the place, what is asked, a line
//! or two that only say what happened, how the survivor stands), the
//! objective and door bearings over the fight, the ways out taken with one
//! press of the interact key, the block's storeys kept as they were left,
//! and the journey's end. Nothing here invents a fact: each line is read
//! from the journey or from what the worlds hold.

use glam::{Vec2, vec2};
use gunfight_draw::Quad;
use gunfight_sim::{
    STEPS_PER_S, World,
    campaign::{
        self, DAYS, Goal, Journey, Route, Thing, Way,
        stage::{self, Door, Stage, Terms, To},
    },
    map::travel,
};
use window::KeyCode;

use std::sync::Arc;

use gunfight_sim::Content;
use serde::{Deserialize, Serialize};
use crate::store;

use super::{Play, Reads, Start};
use crate::{
    bindings::{Action, Button, shown},
    camera,
    hud::{DIM, GRID, INK, LINE, MARGIN, words},
    input::{Input, raw},
    killed,
};

const BRASS: [f32; 4] = [0.86, 0.66, 0.26, 1.0];
const NIGHT: [f32; 4] = [0.025, 0.027, 0.03, 1.0];
/// How far down a roomy card begins, of its height.
const HEAD: f32 = 0.09;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Card {
    Day,
    Won,
}

/// A day as it ended.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    number: u8,
    title: String,
    place: String,
    down: usize,
    left: usize,
    hp: f32,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
enum Relief {
    Untouched,
    Calling(u64),
    Reached,
    Lost,
}

#[derive(Serialize, Deserialize)]
pub(super) struct Days {
    #[serde(with = "itinerary")]
    journey: Journey,
    /// Whose road this journey is, from its first briefing to its end.
    route: Route,
    /// The day (from 0) a practice began at; none on a journey.
    practice: Option<usize>,
    /// Today, from 0, and the storey stood on.
    day: usize,
    floor: usize,
    stage: Stage,
    /// The block's other storeys as they were left (none: not yet seen).
    #[serde(skip)]
    shelved: Vec<Option<(World, Stage)>>,
    #[serde(skip)]
    message: Option<String>,
    card: Option<Card>,
    /// What the card says of how the survivor comes to today.
    lines: Vec<String>,
    /// What the card may also say that its foot already shows (the night's
    /// bill in words, the hit points woken on): last, and first to go.
    echo: Vec<String>,
    log: Vec<Record>,
    /// Steps played before this visit to this ground, and the world's
    /// step it began at.
    steps: u64,
    entered: u64,
    /// Whether the block has answered the medicine being taken.
    answered: bool,
    /// What last night took (hp), for the card's state line.
    night: f32,
    /// A landing pass rides inside the jacket (taken with no room for it).
    pass: bool,
    /// How many of those left standing yesterday are still to catch up,
    /// and where today began.
    pursuit: usize,
    relief: Relief,
    rescued: usize,
    lost: usize,
    arrival: Vec2,
    /// The journey's steps played when today began.
    day_began: u64,
    /// The storey the item to recover lies on, while nobody carries it.
    item_floor: usize,
}

// Only the seed is needed for the immutable itinerary. Dynamic state is never regenerated.
mod itinerary {
    use super::*;

    pub(super) fn serialize<S: serde::Serializer>(road: &Journey, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u32(road.seed)
    }

    pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Journey, D::Error> {
        u32::deserialize(d).map(campaign::journey)
    }
}

impl Days {
    fn archive<'a>(&'a self, world: &'a World) -> (impl Serialize + 'a, impl Iterator<Item = &'a World>) {
        let stages: Vec<_> = self.shelved.iter().map(|slot| slot.as_ref().map(|(_, stage)| stage)).collect();
        let worlds = std::iter::once(world).chain(self.shelved.iter().flatten().map(|(w, _)| w));
        ((self, stages), worlds)
    }

    fn resume(content: &Arc<Content>, bytes: &[u8]) -> Result<(World, Self), String> {
        let ((mut days, stages), mut rest): ((Self, Vec<Option<Stage>>), _) = store::unpack_road(bytes)?;
        let day = days.today().ok_or("Invalid day")?;
        let world = store::floor(content, &mut rest)?;
        let seed = day.seed;
        if stages.len() != usize::from(day.floors) || !matches!(stages.get(days.floor), Some(None))
            || world.seed != seed || days.entered > world.steps || days.day_began > days.steps
            || day.goal != days.stage.goal || (usize::from(day.number) == DAYS && days.pursuit != 0)
        {
            return Err("Journey does not match ground".into());
        }
        for stage in stages {
            let slot = match stage {
                Some(stage) => {
                    let w = store::floor(content, &mut rest)?;
                    if w.seed != seed {
                        return Err("Wrong building".into());
                    }
                    Some((w, stage))
                }
                None => None,
            };
            days.shelved.push(slot);
        }
        if !rest.is_empty() {
            return Err("Unexpected storeys".into());
        }
        Ok((world, days))
    }

    /// Whether the road can still be chosen: on the first briefing of a
    /// journey, before its first step, and never again.
    fn choosing(&self) -> bool {
        self.card == Some(Card::Day) && self.day == 0 && self.practice.is_none() && self.log.is_empty()
    }

    /// A local mark only, not another bearing on the compass. The post is
    /// always on the street floor at an actual, reachable supply cache.
    fn post(&self) -> Option<Vec2> {
        if self.floor != 0 || self.practice.is_some() || !(1..DAYS - 1).contains(&self.day)
            || matches!(self.relief, Relief::Lost | Relief::Reached)
        {
            return None;
        }
        self.stage.caches.first().copied()
    }

    fn at_post(&self, world: &World) -> bool {
        self.post().zip(world.me()).is_some_and(|(at, p)| {
            let feet = p.at.truncate();
            feet.distance(at) <= 2.0 && world.nav.line_clear(feet, at)
                && gunfight_sim::sight::clear(world, (feet.extend(1.0), at.extend(1.0)), &[])
        })
    }

    fn call(&mut self, world: &mut World) -> &'static str {
        if !self.at_post(world) || self.relief != Relief::Untouched {
            return "Look for the field post among supplies.";
        }
        if let Err(why) = stage::may_leave(world) {
            return why;
        }
        if self.day.is_multiple_of(2) && !stage::spend_packing(world) {
            return "The clinic needs one rest of medkit packing.";
        }
        self.relief = Relief::Calling(world.steps + 5 * u64::from(STEPS_PER_S));
        if let Some(at) = self.post() {
            stage::overrun(world, &self.stage, at);
        }
        "They heard you! Stay within 2m for 5s or lose the post."
    }

    fn ending(&self, world: &World) -> String {
        if self.rescued >= 3 {
            format!("CONVOY: {} posts answered. Their families crossed with you.", self.rescued)
        } else if self.lost > 0 {
            format!("CUT OFF: {} broken signals. The line closed behind you.", self.lost)
        } else if stage::hp(world).0 < stage::hp(world).1 * 0.5 {
            "EVACUATED: your wounds meant crossing on a stretcher.".into()
        } else {
            format!("ALONE: only {}/3 posts answered. No convoy formed.", self.rescued)
        }
    }

    fn today(&self) -> Option<&campaign::Day> {
        self.journey.days.get(self.day)
    }

    fn clock_s(&self, world: &World) -> f32 {
        (self.steps + world.steps.saturating_sub(self.entered)) as f32 / STEPS_PER_S as f32
    }

    /// Hostiles still up on every storey of today's ground.
    fn left(&self, world: &World) -> usize {
        let shelved = self.shelved.iter().flatten().map(|(w, s)| s.left(w));
        self.stage.left(world) + shelved.sum::<usize>()
    }

    /// Surrender and flight resolve an encounter without putting anyone down.
    fn down(&self, world: &World) -> usize {
        use gunfight_sim::bots::{Status, status};
        let count = |w: &World, s: &Stage| {
            s.hostiles.iter().filter(|&&h| matches!(status(w, h), Status::Incapacitated | Status::Dead)).count()
        };
        count(world, &self.stage) + self.shelved.iter().flatten().map(|(w, s)| count(w, s)).sum::<usize>()
    }
}

/// A route's name as a log line carries it (nothing for the journey as it is).
fn said(route: Route) -> String {
    route.title().map_or_else(String::new, |t| format!(", {}", t.to_lowercase()))
}

/// Rounds in everything the survivor carries: every gun (in hand, slung
/// or stowed), every magazine of any kind, every loose heap. A total of
/// what is carried, not of what the gun in hand can be fed.
fn rounds(world: &World) -> usize {
    let Some(me) = world.player else { return 0 };
    travel::carried(world, me)
        .filter_map(|id| Some((world.items.get(id)?, world.def(id)?)))
        .map(|(i, def)| {
            let loose = if def.ammo().is_some() { i.count as usize } else { 0 };
            i.rounds.len() + loose
        })
        .sum()
}

fn carries(world: &World, thing: Thing) -> bool {
    let (Some(def), Some(me)) = (world.content.item_id(thing.item()), world.player) else {
        return false;
    };
    travel::carried(world, me).any(|id| world.items.get(id).is_some_and(|i| i.def == def))
}

/// How the survivor stands, for a card.
fn condition(world: &World, night: f32) -> String {
    let (hp, most) = stage::hp(world);
    let open = world
        .me()
        .map_or(0, |p| p.health.wounds.iter().filter(|w| !w.stopped).count());
    let mut line = format!("{hp:.0} of {most:.0} hp");
    if night > 0.0 {
        // The night's bill, where it is always read.
        line.push_str(&format!(" ({night:.0} lost overnight)"));
    }
    // Two different numbers, named apart: what is in the gun in hand, and
    // every round carried anywhere (other guns, any magazine, loose), which
    // is not a count of what can be fired.
    match Held::of(world) {
        Held::Gun(loaded) => line.push_str(&format!(" / {loaded} loaded in hand")),
        Held::Nothing | Held::Other => line.push_str(" / no gun in hand"),
    }
    line.push_str(&format!(" / {} rounds carried in all", rounds(world)));
    if open > 0 {
        line.push_str(&format!(" / {open} wound{} open", if open == 1 { "" } else { "s" }));
    }
    if let Some(part) = world.me().and_then(|p| p.health.needs_care()) {
        line.push_str(&format!(" / treat {} with medkit", part.name()));
    }
    match stage::rests(world) {
        0 => line.push_str(" / no medkit"),
        1 => line.push_str(" / medkit: 1 rest"),
        n => line.push_str(&format!(" / medkit: {n} rests")),
    }
    line
}

/// A count as a sentence says it: a word up to twelve, figures beyond.
fn count(n: usize) -> String {
    const WORDS: [&str; 13] = [
        "none", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve",
    ];
    WORDS.get(n).map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

/// The same, to begin a sentence.
fn count_cap(n: usize) -> String {
    let word = count(n);
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// Who was left standing yesterday at `place` (as a sentence says it) and
/// what they are doing about it, said of what is so now: they are coming
/// (not yet here), or, where today goes through a building, will be at its
/// street door when the survivor comes back up or down (`street`).
fn left_behind(left: usize, pursuit: usize, place: &str, street: Option<&str>) -> String {
    let were = if left == 1 { "was" } else { "were" };
    let stood = format!("{} {were} left standing at {place}.", count_cap(left));
    match (pursuit, left, street) {
        (0, 0, _) => format!("Nobody is left at {place} to follow."),
        (0, ..) => stood,
        (1, 1, None) => format!("{stood} That one is coming after you."),
        (1, _, None) => format!("{stood} One of them is coming after you."),
        (n, _, None) if n == left => format!("{stood} They are coming after you."),
        (n, _, None) => format!("{stood} {} of them are coming after you.", count_cap(n)),
        (1, 1, Some(back)) => format!("{stood} That one may be at the street door when you come {back}."),
        (1, _, Some(back)) => format!("{stood} One of them may be at the street door when you come {back}."),
        (n, _, Some(back)) => format!("{stood} Up to {} of them will be at the street door when you come {back}.", count(n)),
    }
}

/// What was observed by the end of a day, for the next card's callbacks:
/// nothing here is supposed, each field is read from the worlds or the log.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    /// The day about to begin (from 1), and yesterday's objective.
    next: u8,
    asked: Goal,
    /// Yesterday: put down, left standing. The journey so far: the same.
    yesterday: (usize, usize),
    journey: (usize, usize),
    /// Hit points on waking (after the night, before any rest), and what
    /// the hands hold.
    hp: f32,
    hands: Held,
    /// What yesterday asked to be recovered, if it is carried now; the
    /// pass is in the jacket, or in the kit.
    thing: Option<Thing>,
    pass: Option<bool>,
    /// Where the journey ends.
    way: Way,
}

/// What the hands hold, as far as a card speaks of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    Nothing,
    /// A gun, with this many rounds in it and its seated magazine.
    Gun(usize),
    /// Something that is not a gun (a dressing, the cold box).
    Other,
}

impl Held {
    fn of(world: &World) -> Self {
        let held = world.player.and_then(|p| gunfight_sim::items::in_hands(&world.items, p));
        let Some(held) = held else {
            return Self::Nothing;
        };
        if world.def(held).is_some_and(|d| d.weapon().is_some()) {
            let (_, inside, magazine) = gunfight_sim::weapon::state(world, held);
            Self::Gun(inside + magazine)
        } else {
            Self::Other
        }
    }
}

/// At most two lines a card says back to the player about their own
/// journey: one of what they carry or have done, one of the state they are
/// in. Every number is one that was counted.
fn callbacks(seen: Seen, place: &str) -> (Option<String>, Option<String>) {
    let (down, left) = seen.yesterday;
    let (all_down, all_left) = seen.journey;
    let days_left = DAYS as u8 + 1 - seen.next;
    let road = format!("{} days to {}.", count_cap(usize::from(days_left)), seen.way.name());
    let carried = match seen.thing {
        Some(Thing::Insulin) => Some("The cold box is with you."),
        Some(Thing::Antibiotics) => Some("The antibiotics are with you."),
        Some(Thing::Filter) => Some("The filter is with you."),
        Some(Thing::Radio) => Some("The radio is with you."),
        // Where the pass is has lines of its own.
        Some(Thing::Pass) | None => None,
    };
    let story = if let Some(carried) = carried {
        Some(format!("{carried} {road}"))
    } else if seen.asked == Goal::Recover && seen.pass == Some(true) {
        Some("The pass is inside your jacket.".to_owned())
    } else if seen.asked == Goal::Recover && seen.pass == Some(false) {
        Some("The pass is in your kit, stamped.".to_owned())
    } else if usize::from(seen.next) == DAYS {
        Some(format!("Nine days: {} put down, {} left standing behind you. One more.", count(all_down), count(all_left)))
    } else if usize::from(seen.next) == DAYS / 2 + 1 {
        Some(format!("Half way. {} put down, {} left standing behind you.", count_cap(all_down), count(all_left)))
    } else if down == 0 && left > 0 {
        Some(format!("You went through {place} without putting anyone down."))
    } else if seen.asked == Goal::Eliminate && left > 0 {
        Some(format!("One was asked for at {place}. You put down {}.", count(down)))
    } else {
        None
    };
    // Said as what was (it stays true whatever is done on the card).
    let state = if seen.hp < 40.0 {
        Some(format!("You woke on {:.0} hp.", seen.hp))
    } else {
        match seen.hands {
            Held::Gun(0) => Some("The gun in your hands is empty.".to_owned()),
            Held::Nothing => Some("Your hands are empty.".to_owned()),
            Held::Gun(_) | Held::Other => None,
        }
    };
    (story, state)
}

impl Play {
    /// Ten days out from `seed`, at day one: its card first if `card`
    /// (a restart goes straight to the house).
    pub fn begin_days(&mut self, seed: u32, card: bool) -> Result<(), String> {
        // From the title or a script: the journey as it is. The other road
        // is chosen on the first briefing.
        self.route = Route::Garrison;
        self.begin_at(seed, (0, false), card)
    }

    /// One day of the journey of `seed` alone (`index` from 0), with the
    /// day-one kit: practice (`gunfight --day N`). It says so on its card
    /// and ends when that day does.
    #[cfg(test)]
    pub fn begin_days_from(&mut self, seed: u32, index: usize, card: bool) -> Result<(), String> {
        self.begin_at(seed, (index, true), card)
    }

    fn begin_at(
        &mut self,
        seed: u32,
        which: (usize, bool),
        card: bool,
    ) -> Result<(), String> {
        let (world, days) = ground(&self.content, seed, which, card, self.route)?;
        self.session = Default::default();
        self.menu = true;
        self.start = Start {
            seed,
            room: None,
            theme: None,
        };
        self.days = Some(days);
        self.replace_world(world);
        println!("gunfight: ten days out, seed {seed}{}", said(self.route));
        Ok(())
    }

    /// A screen opened straight onto Ten days out: the day's ground is the
    /// only world made (`day`: that day alone, as practice).
    pub fn for_days(
        content: Arc<Content>,
        seed: u32,
        (day, route): (Option<usize>, Route),
        kept: Option<crate::kept::Kept>,
    ) -> Result<Self, String> {
        let which = (day.unwrap_or(0), day.is_some());
        let (world, days) = ground(&content, seed, which, true, route)?;
        let start = Start {
            seed,
            room: None,
            theme: None,
        };
        let mut play = Self::over(content, start, world, false, kept);
        play.days = Some(days);
        play.route = route;
        play.menu = true;
        println!("gunfight: ten days out, seed {seed}{}", said(route));
        Ok(play)
    }
}

/// The ground a journey (or a practice) of `seed` begins on, and the
/// journey's state over it.
fn ground(
    content: &Arc<Content>,
    seed: u32,
    (index, practice): (usize, bool),
    card: bool,
    route: Route,
) -> Result<(World, Days), String> {
        let journey = campaign::journey(seed);
        let day = journey.days.get(index).ok_or("--day: a journey has ten days, 1 to 10")?;
        let terms = Terms {
            route,
            ..Terms::default()
        };
        let (world, stage) = stage::build(content, day, terms)?;
        let floors = usize::from(day.floors);
        // The head says PRACTICE; what that is comes after the day's own
        // story, and is the first to go.
        let what = "This day alone, with the day-one kit. It ends with the day.";
        let echo = practice.then(|| what.to_owned()).into_iter().collect();
        let lines = vec![condition(&world, 0.0)];
        let days = Days {
            journey,
            route,
            practice: practice.then_some(index),
            day: index,
            floor: 0,
            stage,
            message: None,
            shelved: (0..floors).map(|_| None).collect(),
            card: card.then_some(Card::Day),
            lines,
            echo,
            log: Vec::new(),
            steps: 0,
            entered: world.steps,
            answered: false,
            pass: false,
            night: 0.0,
            pursuit: 0,
            relief: Relief::Untouched,
            rescued: 0,
            lost: 0,
            day_began: 0,
            arrival: world.me().map_or(Vec2::ZERO, |p| p.at.truncate()),
            item_floor: floors.saturating_sub(1),
        };
        Ok((world, days))
}

impl Play {

    /// From a death or the pause page: the journey again from its house, a
    /// practice again from its day, at once.
    pub(super) fn begin_days_again(&mut self, seed: u32) -> Result<(), String> {
        match self.days.as_ref().and_then(|d| d.practice) {
            Some(day) => self.begin_at(seed, (day, true), false),
            None => self.begin_at(seed, (0, false), false),
        }
    }

    /// Only the live named person is outlined; never on a card.
    pub fn outline(&self) -> Option<gunfight_sim::PersonId> {
        let days = self.days.as_ref()?;
        let who = days.stage.target?;
        (days.card.is_none() && !days.stage.met(&self.world)).then_some(who)
    }

    /// Start with the natural weather, not last step's campaign override.
    /// A dark crossing brings mist, heavy cloud rain, a roof shelter.
    pub fn sky(&self) -> Option<gunfight_sim::calendar::Weather> {
        let days = self.days.as_ref()?;
        let sky = days.today()?.sky(days.floor as u8);
        let own = gunfight_sim::calendar::natural(&self.world);
        Some(gunfight_sim::calendar::Weather {
            daylight: sky.daylight,
            cloud: sky.cloud,
            warmth: sky.warmth,
            green: sky.green,
            rain: if sky.indoors { 0.0 } else if sky.cloud >= 0.9 { 0.7 } else { own.rain },
            fog: if sky.indoors { 0.0 } else if sky.daylight < 0.5 { 0.45 } else { own.fog },
            snow: if sky.indoors { 0.0 } else { own.snow },
            ..own
        })
    }

    pub fn in_days(&self) -> bool {
        self.days.is_some()
    }

    /// Whether a card holds the world.
    pub(super) fn carded(&self) -> bool {
        self.days.as_ref().is_some_and(|d| d.card.is_some())
    }

    fn say(&mut self, text: impl Into<String>, seconds: u64) {
        let until = self.world.steps.saturating_add(seconds * u64::from(STEPS_PER_S));
        self.session.notice = Some((text.into(), until));
    }

    /// The frame's presses read by the card shown, or by a way out within
    /// reach. Whether they were the journey's (nothing else reads them).
    pub(super) fn days_frame(&mut self, input: &mut Input) -> Result<bool, String> {
        let Some(card) = self.days.as_ref().map(|d| d.card) else {
            return Ok(false);
        };
        // A page over the journey (the first start's controls card, the
        // pause page) reads its own keys first.
        if self.shown.is_some() {
            // The first start's controls card goes by Enter or Space as well
            // as its own keys; the day's card is still to come.
            if self.shown == Some(super::Shown::Card)
                && (input.0.take(raw(Button::Key(KeyCode::Enter)))
                    || input.0.take(raw(Button::Key(KeyCode::Space))))
            {
                self.shown = None;
                input.0.release_all();
                self.let_go = Some(Reads::Nothing);
                return Ok(true);
            }
            return Ok(false);
        }
        let key = |input: &mut Input, k: KeyCode| input.0.take(raw(Button::Key(k)));
        let load = key(input, KeyCode::F9);
        if load || (self.ending.is_none() && key(input, KeyCode::F5)) {
            let result = if load {
                store::load_road().and_then(|bytes| self.resume_road(&bytes)).map(|_| "Journey loaded")
            } else if let Some(days) = &self.days {
                let (header, worlds) = days.archive(&self.world);
                store::save_road(&header, worlds).map(|_| "Journey saved")
            } else {
                return Ok(false);
            };
            let message = result.map(str::to_owned).unwrap_or_else(|e| format!("Journey: {e}"));
            if let Some(days) = &mut self.days {
                days.message = Some(message.clone());
            }
            self.say(message, 4);
            input.0.release_all();
            self.let_go = Some(Reads::Nothing);
            return Ok(true);
        }
        match card {
            Some(Card::Day) => {
                if key(input, KeyCode::KeyC) {
                    // The road, only where it is offered. The ground is made
                    // again for it: a choice, not a look.
                    if self.days.as_ref().is_some_and(Days::choosing) && self.world.steps == 0 {
                        self.route = self.route.other();
                        self.begin_at(self.start.seed, (0, false), true)?;
                    }
                } else if key(input, KeyCode::KeyH) {
                    let before = stage::hp(&self.world).0;
                    if stage::rest(&mut self.world)
                        && let Some(d) = &mut self.days
                        && let Some(last) = d.lines.last_mut()
                    {
                        *last = condition(&self.world, d.night);
                        let (now, rests) = (stage::hp(&self.world).0, stage::rests(&self.world));
                        println!("gunfight: rested, {before:.0} to {now:.0} hp, {rests} rests left");
                    }
                } else if key(input, KeyCode::Enter)
                    || key(input, KeyCode::Space)
                    || input.take(Action::Interact)
                    || input.take(Action::Fire)
                {
                    if let Some(d) = &mut self.days {
                        d.card = None;
                        d.message = None;
                    }
                    input.0.release_all();
                    self.let_go = Some(Reads::Nothing);
                } else if input.take(Action::Controls) {
                    // The controls, asked for from the briefing: never put in
                    // front of it unasked, and seen once they are shown.
                    self.see_card();
                } else if input.take(Action::Quit) {
                    self.quit = true;
                } else if input.take(Action::Menu) {
                    self.title();
                }
                Ok(true)
            }
            Some(Card::Won) => {
                if input.take(Action::Again) {
                    match self.days.as_ref().and_then(|d| d.practice) {
                        Some(day) => self.begin_at(self.start.seed, (day, true), true)?,
                        // The same road again: the one this journey was.
                        None => self.begin_at(self.start.seed, (0, false), true)?,
                    }
                } else if input.take(Action::NewSeed) || key(input, KeyCode::Enter) {
                    match self.days.as_ref().and_then(|d| d.practice) {
                        Some(day) => self.begin_at(crate::fresh_seed(), (day, true), true)?,
                        None => self.begin_at(crate::fresh_seed(), (0, false), true)?,
                    }
                } else if input.take(Action::Quit) {
                    self.quit = true;
                } else if input.take(Action::Menu) {
                    self.title();
                }
                Ok(true)
            }
            None => {
                let usable = self.reads() == Reads::All && !self.bot && self.ending.is_none();
                if usable && key(input, KeyCode::F6) && let Some(days) = &mut self.days {
                    let message = days.call(&mut self.world);
                    self.say(message, 5);
                    return Ok(true);
                }
                // One owner for the key: what lies under the hand is taken
                // first (the fight's own F), a way out only with nothing there.
                // A paper the day asks for is never refused for want of room:
                // it goes inside the jacket. (The cold box needs its room.)
                if usable
                    && input.pressed(Action::Interact)
                    && let Some(days) = &mut self.days
                    && days.stage.pocket(&mut self.world)
                {
                    input.take(Action::Interact);
                    days.pass |= days.today().is_some_and(|d| d.item == Some(Thing::Pass));
                    self.say("No room in the kit: the pass goes inside your jacket.", 4);
                    return Ok(true);
                }
                if !usable || !input.pressed(Action::Interact) || self.under_hand() {
                    return Ok(false);
                }
                let Some((door, open)) = self.days.as_ref().and_then(|d| d.stage.door(&self.world))
                else {
                    return Ok(false);
                };
                input.take(Action::Interact);
                if !open {
                    // The prompt at the way out already says why not, for as
                    // long as the survivor stands there: nothing is said twice.
                } else if let Err(why) = stage::may_leave(&self.world) {
                    self.say(why, 2);
                } else if let Some(mut days) = self.days.take() {
                    let result = self.through(&mut days, door);
                    self.days = Some(days);
                    if let Err(why) = result {
                        eprintln!("gunfight: {why}");
                        self.say(why, 4);
                    }
                }
                Ok(true)
            }
        }
    }

    /// Whether the pick-up key would put what lies here inside the jacket
    /// (the journey then says so in place of the fight's own prompt).
    pub(super) fn days_pockets(&self) -> bool {
        let days = self.days.as_ref();
        days.is_some_and(|d| d.card.is_none() && d.stage.refused(&self.world).is_some())
    }

    fn resume_road(&mut self, bytes: &[u8]) -> Result<(), String> {
        let (world, days) = Days::resume(&self.content, bytes)?;
        self.session = Default::default();
        self.start = Start { seed: days.journey.seed, room: None, theme: None };
        self.route = days.route;
        self.days = Some(days);
        self.replace_world(world);
        Ok(())
    }

    /// Whether F would pick something up here.
    fn under_hand(&self) -> bool {
        let player = self.world.player;
        player.is_some_and(|p| gunfight_sim::items::under_hand(&self.world, p).is_some())
    }

    /// The live world put by and `world` played instead.
    fn swap(&mut self, world: World) -> World {
        let old = std::mem::replace(&mut self.world, world);
        self.reset_view();
        old
    }

    fn through(&mut self, days: &mut Days, door: Door) -> Result<(), String> {
        let day = days.today().cloned().ok_or("no such day")?;
        if matches!(days.relief, Relief::Calling(_)) {
            return Err("Finish the call or move away from the post".into());
        }
        let (title, place) = (day.scenario.title, day.scenario.place);
        match door.to {
            To::Up | To::Down => {
                let on = door.to != days.stage.back;
                let next = if on {
                    days.floor + 1
                } else {
                    days.floor.checked_sub(1).ok_or("no storey before this")?
                };
                let kept = days.shelved.get_mut(next).ok_or("no such storey")?.take();
                let (mut world, mut stage) = match kept {
                    Some(kept) => kept,
                    None => {
                        let terms = Terms {
                            floor: next as u8,
                            route: days.route,
                            ..Terms::default()
                        };
                        stage::build(&self.content, &day, terms)?
                    }
                };
                let (deeper, back) = (days.stage.deeper(), days.stage.back);
                let met_by = if on { back } else { deeper };
                let at = stage.doors.iter().find(|d| d.to == met_by).map(|d| d.at);
                stage::arrive(&self.world, &mut world, at, Vec2::ZERO)?;
                stage.pocketed = days.stage.pocketed;
                // The building answers what was taken once, at the street
                // door: more come in the more were left standing inside.
                let mut answer = 0;
                if next == 0 && !days.answered && stage.met(&world) {
                    days.answered = true;
                    let standing = days.left(&self.world) + stage.left(&world);
                    let count = stage::answer(days.route, standing, std::mem::take(&mut days.pursuit));
                    answer = stage::respond(&mut world, &mut stage, count, day.seed ^ 0xD0C);
                }
                // Put down on the storey being left, the item is there now.
                if !days.stage.carrying(&self.world) && days.stage.item_here(&self.world) {
                    days.item_floor = days.floor;
                }
                stage.item_way = if days.item_floor < next { back } else { deeper };
                days.steps += self.world.steps.saturating_sub(days.entered);
                days.entered = world.steps;
                let old_stage = std::mem::replace(&mut days.stage, stage);
                let old = self.swap(world);
                if let Some(slot) = days.shelved.get_mut(days.floor) {
                    *slot = Some((old, old_stage));
                }
                days.floor = next;
                let storey = format!("{place}, storey {} of {}", next + 1, day.floors);
                if answer > 0 {
                    let are = if answer == 1 { "is" } else { "are" };
                    self.say(format!("{storey}. {} {are} at the street door.", count_cap(answer)), 5);
                } else {
                    self.say(storey, 4);
                }
                println!("gunfight: day {} storey {}", day.number, next + 1);
                Ok(())
            }
            To::Out => {
                let left = days.left(&self.world);
                let down = days.down(&self.world);
                let hp = stage::hp(&self.world).0;
                let record = Record {
                    number: day.number,
                    title: title.to_owned(),
                    place: place.to_owned(),
                    down,
                    left,
                    hp,
                };
                println!(
                    "gunfight: day {} done, {down} down, {left} left behind, {hp:.0} hp",
                    day.number
                );
                days.steps += self.world.steps.saturating_sub(days.entered);
                days.entered = self.world.steps;
                if days.day + 1 >= DAYS || days.practice.is_some() {
                    days.log.push(record);
                    days.card = Some(Card::Won);
                    let clock = killed::clock(days.clock_s(&self.world));
                    match days.practice {
                        Some(from) => println!("gunfight: practice of day {} over, in {clock}", from + 1),
                        None => println!("gunfight: out{}, in {clock}", said(days.route)),
                    }
                    return Ok(());
                }
                let next = days.journey.days.get(days.day + 1).cloned().ok_or("no next day")?;
                let last = usize::from(next.number) == DAYS;
                let pass = !last && (days.pass || carries(&self.world, Thing::Pass));
                let terms = Terms {
                    floor: 0,
                    fewer: if pass { 4 } else { 0 },
                    route: days.route,
                };
                let (mut world, stage) = stage::build(&self.content, &next, terms)?;
                let way = next.frame.heading.way() * 10.0;
                let ahead = world.me().map_or(way, |p| p.at.truncate() + way);
                stage::arrive(&self.world, &mut world, None, ahead)?;
                let before = stage::hp(&world).0;
                let closed = stage::night(&mut world);
                let cost = before - stage::hp(&world).0;
                let mut lines = Vec::new();
                // Day 10 is always a pure 1v1 duel: no pursuers join from Day 9.
                let pursuit = if last || days.relief == Relief::Reached { 0 } else { stage::pursuit(days.route, left) };
                match days.relief {
                    Relief::Reached => lines.push(format!("Post saved ({}/3 for convoy). Nobody followed.", days.rescued)),
                    Relief::Lost => lines.push("Signal lost. The post fell; no cover.".into()),
                    _ => {}
                }
                days.relief = Relief::Untouched;
                let street = next.building().map(|b| if b.down { "up" } else { "down" });
                lines.push(left_behind(left, pursuit, day.scenario.said, street));
                // What the foot of the card also shows (the night's bill, the
                // morning's hit points) is said last and is the first to give
                // way when a card is short of rows.
                let mut echo = Vec::new();
                if closed > 0 {
                    echo.push(format!(
                        "{} wound{} went undressed overnight: {cost:.0} hp gone. A dressing before leaving costs nothing.",
                        count_cap(closed),
                        if closed == 1 { "" } else { "s" }
                    ));
                }
                if pass {
                    // A count and not a place: who is missing is not known.
                    let off = count(days.route.thin(usize::from(terms.fewer)));
                    lines.push(format!("The pass takes up to {off} off the guard here. The rest will not look at it."));
                }
                // What the journey says back: counted, not supposed.
                let done = |pick: fn(&Record) -> usize| {
                    days.log.iter().map(pick).sum::<usize>() + pick(&record)
                };
                let seen = Seen {
                    next: next.number,
                    asked: day.goal,
                    yesterday: (record.down, record.left),
                    journey: (done(|r| r.down), done(|r| r.left)),
                    hp: stage::hp(&world).0,
                    hands: Held::of(&world),
                    thing: day.item.filter(|t| carries(&world, *t)),
                    pass: if days.pass {
                        Some(true)
                    } else {
                        carries(&world, Thing::Pass).then_some(false)
                    },
                    way: days.journey.way,
                };
                let (story, state) = callbacks(seen, day.scenario.said);
                lines.extend(story);
                echo.extend(state);
                lines.push(condition(&world, cost));
                days.night = cost;
                days.log.push(record);
                days.day += 1;
                days.floor = 0;
                days.stage = stage;
                days.shelved = (0..next.floors).map(|_| None).collect();
                days.card = Some(Card::Day);
                days.lines = lines;
                days.echo = echo;
                days.entered = world.steps;
                days.answered = false;
                days.pursuit = pursuit;
                days.day_began = days.steps;
                days.arrival = world.me().map_or(Vec2::ZERO, |p| p.at.truncate());
                days.item_floor = usize::from(next.floors).saturating_sub(1);
                self.session.notice = None;
                self.swap(world);
                Ok(())
            }
        }
    }

    /// After a step: the way to what is headed for, walked on the grid, a
    /// few times a second.
    pub(super) fn days_step(&mut self) {
        let Some(days) = &mut self.days else { return };
        if let Relief::Calling(until) = days.relief {
            let message = if !days.at_post(&self.world) {
                days.relief = Relief::Lost;
                days.lost += 1;
                Some("Post lost. The patrols have your trail.")
            } else if self.world.steps >= until {
                days.relief = Relief::Reached;
                days.rescued += 1;
                Some("Post saved. They will cover your tracks tonight.")
            } else {
                None
            };
            if let Some(message) = message {
                self.say(message, 5);
                return;
            }
        }
        if !self.world.steps.is_multiple_of(20) {
            return;
        }
        let Some(me) = self.world.me().map(|p| p.at.truncate()) else {
            return;
        };
        // Woken in a room: six seconds after the card, they come for it.
        let played = self.world.steps.saturating_sub(days.entered);
        if days.stage.home.is_some() && !days.answered && played >= 6 * u64::from(STEPS_PER_S) {
            days.answered = true;
            stage::overrun(&mut self.world, &days.stage, days.arrival);
        }
        // Those coming after catch up once the day is under way: forty
        // seconds of it played (on whatever storey) and thirty metres from
        // where it began, on the ground they can walk in by.
        let today = days.steps + played - days.day_began;
        let under_way = today > 40 * u64::from(STEPS_PER_S)
            && me.distance(days.arrival) > 30.0;
        // (In the block they do not come on their own: they are part of its
        // one answer at the street door.)
        let storeys = days.today().is_some_and(|d| d.floors > 1);
        if days.pursuit > 0 && under_way && !storeys {
            let count = std::mem::take(&mut days.pursuit);
            let seed = self.world.seed ^ 0xF011;
            let came = stage::respond(&mut self.world, &mut days.stage, count, seed);
            if came > 0 {
                let until = self.world.steps.saturating_add(5 * u64::from(STEPS_PER_S));
                let have = if came == 1 { "has" } else { "have" };
                self.session.notice = Some((format!("{} from yesterday {have} caught up, behind you.", count_cap(came)), until));
            }
        }
    }

    /// The journey's part of the interface, over the fight's.
    pub(super) fn days_quads(
        &self,
        quads: &mut Vec<Quad>,
        project: &impl Fn(Vec2) -> Vec2,
        size: [u32; 2],
    ) {
        let Some(days) = &self.days else { return };
        let Some(day) = days.today() else { return };
        let world = &self.world;
        let [w, h] = size.map(|v| v as f32);
        // Under the controls card a briefing is only its dark: two pages of
        // words are never read through each other.
        if self.shown == Some(super::Shown::Card) {
            if days.card.is_some() {
                quads.push(Quad::rect(Vec2::ZERO, vec2(w, h), NIGHT));
            }
            return;
        }
        match days.card {
            Some(Card::Day) => {
                let rest = stage::needs_rest(world) && stage::rests(world) > 0;
                return day_card(quads, (days, day, world), [w, h], rest);
            }
            Some(Card::Won) => return won_card(quads, days, world, [w, h]),
            None => {}
        }
        let Some(me) = world.me().map(|p| p.at.truncate()) else {
            return;
        };
        if !self.inventory.open && let Some(at) = days.post() && at.distance(me) < 9.0
            && (days.at_post(world) || (at.distance(me) > 2.0
                && world.me().is_some_and(|p| gunfight_sim::sight::clear(world, (p.head(), at.extend(0.8)), &[]))))
        {
            let p = project(at);
            quads.push(Quad::rect(p - vec2(6.0, 1.0), vec2(12.0, 2.0), BRASS));
            quads.push(Quad::rect(p - vec2(1.0, 6.0), vec2(2.0, 12.0), BRASS));
            let prompt = match days.relief {
                Relief::Calling(end) => format!("HOLD POST {}s", end.saturating_sub(world.steps).div_ceil(u64::from(STEPS_PER_S))),
                _ if !days.at_post(world) => "FIELD POST".into(),
                _ if days.day.is_multiple_of(2) => "F6 CLINIC: GIVE 1 REST + HOLD 5s / ALERT GUARDS".into(),
                _ => "F6 RADIO: HOLD 5s / ALERT GUARDS".into(),
            };
            let width = gunfight_draw::text_width(&prompt, GRID * 0.5);
            words(quads, vec2((p.x - width / 2.0).clamp(0.0, (w - width).max(0.0)), p.y - LINE), 0.5, BRASS, &prompt);
        }
        // Top right: where in the journey this is.
        let mut where_ = format!("DAY {}/{}  {}", day.number, DAYS, day.scenario.title.to_uppercase());
        if days.route == Route::Column {
            // The lighter road says so wherever the day is named.
            where_ = format!("COLUMN  {where_}");
        }
        if day.floors > 1 {
            where_.push_str(&format!("  STOREY {}/{}", days.floor + 1, day.floors));
        }
        where_.push_str(&format!("  {}", killed::clock(days.clock_s(world))));
        let right = ((w / GRID).floor() - MARGIN) * GRID;
        let small = if gunfight_draw::text_width(&where_, GRID) > w * 0.6 { 0.5 } else { 1.0 };
        let x = right - gunfight_draw::text_width(&where_, GRID * small);
        words(quads, vec2(x, MARGIN * GRID), small, INK, &where_);
        // Top left, under the notice: what is asked, and where.
        let met = days.stage.met(world);
        let toward = |at: Vec2| {
            let off = at - me;
            format!("{} {:.0}m", crate::hud::bearing(off), off.length())
        };
        let lead = days.stage.lead(world);
        let left = days.stage.left(world);
        let line = match (met, lead) {
            (false, lead) => {
                let mut line = day.order().to_uppercase();
                match (day.goal, lead) {
                    (Goal::Clear, _) => line.push_str(&format!("  {left} LEFT")),
                    (_, Some(d)) => {
                        let way = if d.to == To::Down { "DOWN" } else { "UP" };
                        line.push_str(&format!("  STAIRS {way} {}", toward(d.at)));
                    }
                    (_, None) => {}
                }
                line
            }
            (true, Some(d)) => {
                let way = match d.to {
                    // To be reached, the place is the way out: named once.
                    To::Out if day.goal == Goal::Reach => "",
                    To::Out => "WAY OUT ",
                    To::Down => "STAIRS DOWN ",
                    To::Up => "STAIRS UP ",
                };
                let done = match day.goal {
                    Goal::Reach => day.order().to_uppercase(),
                    Goal::Recover => "YOU HAVE IT".to_owned(),
                    _ => "DONE".to_owned(),
                };
                let mut line = format!("{done}  {way}{}", toward(d.at));
                // The block's answer, said while it can still be changed: it
                // is counted when the street floor is reached.
                if day.floors > 1 && !days.answered && days.floor > 0 {
                    match stage::answer(days.route, days.left(world), days.pursuit) {
                        0 => line.push_str("  NOBODY AT THE STREET DOOR"),
                        n => line.push_str(&format!("  UP TO {n} AT THE STREET DOOR")),
                    }
                }
                line
            }
            (true, _) => String::new(),
        };
        let colour = if met { BRASS } else { INK };
        // The kit screen has the left of the picture to itself.
        let line = if self.inventory.open { String::new() } else { line };
        let fits = |text: &str| {
            if gunfight_draw::text_width(text, GRID) + 2.0 * MARGIN * GRID > w { 0.5 } else { 1.0 }
        };
        // The top left, in order, each on rows of its own under the day's
        // line (row 0, top right): the passing notice first, wrapped (two
        // rows, or four at half size if it is longer), then what is asked.
        // With nothing to say the order stays on its usual row.
        let mut row = 1.0;
        // (Not over the kit screen, which has the left of the picture.)
        if let Some((text, until)) = &self.session.notice
            && *until > world.steps
            && !self.inventory.open
        {
            let wide = w - 2.0 * MARGIN * GRID;
            let mut rows = wrap(text, 1.0, wide);
            // A narrow picture has one row to spare for it: half size, two
            // half rows at most.
            let narrow = w < 560.0;
            let scale = if rows.len() > 2 || narrow { 0.5 } else { 1.0 };
            if scale < 1.0 {
                rows = wrap(text, scale, wide);
                let most = if narrow { 2 } else { 4 };
                if rows.len() > most {
                    // What does not fit is owned up to: the last row kept
                    // ends in three dots, inside the width.
                    rows.truncate(most);
                    if let Some(last) = rows.last_mut() {
                        let dot = GRID * scale;
                        let extra = 4.0 * window::font::ADVANCE as f32 * dot;
                        while !last.is_empty()
                            && gunfight_draw::text_width(last, dot) + extra > wide
                        {
                            last.truncate(last.rfind(' ').unwrap_or(0));
                        }
                        last.push_str(" ...");
                    }
                }
            }
            for text in rows {
                words(quads, vec2(MARGIN * GRID, MARGIN * GRID + row * LINE), scale, INK, &text);
                row += scale;
            }
            row = row.ceil();
        }
        let row = row.max(2.0);
        words(quads, vec2(MARGIN * GRID, MARGIN * GRID + row * LINE), fits(&line), colour, &line);
        // What is drawn below these lines starts below them.
        let below = MARGIN * GRID + (row + 1.0) * LINE + 4.0 * GRID;
        // A paper with no room for it: what the key does instead.
        if self.days_pockets() {
            let text = format!(
                "{}  TAKE {}: NO ROOM IN THE KIT, INSIDE YOUR JACKET",
                shown(Action::Interact),
                day.quarry.trim_start_matches("the ").to_uppercase()
            );
            let scale = fits(&text);
            let wide = gunfight_draw::text_width(&text, GRID * scale);
            let at = crate::hud::snap(vec2(((w - wide) / 2.0).max(3.0 * GRID), h * 0.7));
            words(quads, at, scale, BRASS, &text);
        }
        // At a way out: what one press does.
        if let Some((door, open)) = days.stage.door(world) {
            let key = shown(Action::Interact);
            let text = match (door.to, open) {
                _ if self.under_hand() => format!(
                    "{key} TAKES THAT FIRST. STEP OFF IT TO LEAVE ({} KIT)",
                    shown(Action::Inventory)
                ),
                (To::Up, _) => format!("{key}  STAIRS UP"),
                (To::Down, _) => format!("{key}  STAIRS DOWN"),
                (To::Out, false) => format!("NOT YET: {}", day.order().to_uppercase()),
                (To::Out, true) => {
                    let mut text = match days.left(world) {
                        0 => format!("{key}  LEAVE"),
                        n => format!("{key}  LEAVE   {n} LEFT STANDING"),
                    };
                    // What the night will take, while it can still be helped.
                    let (open, cost) = stage::night_bill(world);
                    if open > 0 && days.practice.is_none() && usize::from(day.number) < DAYS {
                        text.push_str(&format!("   {open} OPEN WOUND{}: -{cost:.0} HP BY MORNING", if open == 1 { "" } else { "S" }));
                    }
                    text
                }
            };
            let scale = fits(&text);
            let wide = gunfight_draw::text_width(&text, GRID * scale).min(w - 6.0 * GRID);
            // Above the pick-up prompt, never over it.
            let at = crate::hud::snap(vec2(((w - wide) / 2.0).max(3.0 * GRID), (h * 0.3).max(below)));
            quads.push(Quad::rect(
                at - Vec2::splat(3.0 * GRID),
                vec2(wide + 6.0 * GRID, LINE + 4.0 * GRID),
                [0.0, 0.0, 0.0, 0.6],
            ));
            words(quads, at, scale, if open { BRASS } else { DIM }, &text);
        }
        // Only fixed ways out are marked on the ground.
        // A mark's word is kept on the picture and gives way to any line
        // already there (the mark itself is not a word and stays).
        let label = |quads: &mut Vec<Quad>, at: Vec2, colour: [f32; 4], text: &str| {
            let on = project(at);
            if on.x < 0.0 || on.y < 0.0 || on.x > w || on.y > h {
                return;
            }
            let size = vec2(gunfight_draw::text_width(text, GRID), LINE);
            quads.push(Quad::rect(on - Vec2::splat(GRID), Vec2::splat(2.0 * GRID), colour));
            let corner = crate::hud::snap(on + vec2(-size.x / 2.0, 3.0 * GRID));
            let corner = corner.clamp(Vec2::ZERO, (vec2(w, h) - size - GRID).max(Vec2::ZERO));
            let under = |q: &Quad| {
                q.text.is_some()
                    && corner.cmplt(q.at + q.size).all()
                    && q.at.cmplt(corner + size).all()
            };
            if !quads.iter().any(under) {
                words(quads, corner, 1.0, colour, text);
            }
        };
        for door in &days.stage.doors {
            let (text, colour) = match door.to {
                To::Out if met => ("WAY OUT", BRASS),
                To::Out => ("WAY OUT", DIM),
                To::Up => ("UP", BRASS),
                To::Down => ("DOWN", BRASS),
            };
            label(quads, door.at, colour, text);
        }
    }

    /// A journey's own controls page (F1), whole on any picture; a click
    /// anywhere on it puts it away.
    pub(super) fn days_controls(&self, quads: &mut Vec<Quad>, size: [u32; 2]) -> crate::pages::Choices {
        let [w, h] = size.map(|v| v as f32);
        controls_card(quads, [w, h]);
        vec![(Action::Controls, Vec2::ZERO, vec2(w, h))]
    }

    /// The death page's first lines on a journey.
    pub(super) fn days_epitaph(&self) -> Vec<String> {
        let Some(days) = &self.days else {
            return Vec::new();
        };
        let Some(day) = days.today() else {
            return Vec::new();
        };
        let what = match days.practice {
            Some(from) => format!("Practice of day {}, time", from + 1),
            None => "Journey time".to_owned(),
        };
        vec![
            match days.route.title() {
                Some(road) => format!("{road}, day {} of {}: {}, {}", day.number, DAYS, day.scenario.title, day.scenario.place),
                None => format!("Day {} of {}: {}, {}", day.number, DAYS, day.scenario.title, day.scenario.place),
            },
            format!("{what} {}", killed::clock(days.clock_s(&self.world))),
        ]
    }

    /// The journey as a script reads it (`status`): one line of `key=value`,
    /// computed from the state alone; asking changes nothing.
    pub fn days_status(&self) -> Option<String> {
        let days = self.days.as_ref()?;
        let day = days.today()?;
        let world = &self.world;
        let size = self.size;
        let view = self.view();
        let px = |at: Vec2| {
            let p = camera::on_picture(&view, at, size);
            format!("{:.0},{:.0}", p.x, p.y)
        };
        let xy = |at: Vec2| format!("{:.1},{:.1}", at.x, at.y);
        let card = match days.card {
            Some(Card::Day) => "day",
            Some(Card::Won) => "won",
            None => "none",
        };
        let mut line = format!(
            "days seed={} route={} practice={} day={} floor={}/{} goal={} card={card} met={} left={} clock={:.0}",
            days.journey.seed,
            days.route.name(),
            u8::from(days.practice.is_some()),
            day.number,
            days.floor + 1,
            day.floors,
            day.goal.name(),
            u8::from(days.stage.met(world)),
            days.stage.left(world),
            // (Whole seconds gone, as the clock on the screen shows them.)
            days.clock_s(world).floor(),
        );
        let ended = match world.run.ended {
            Some(gunfight_sim::run::Ending::Lost { .. }) => "lost",
            Some(_) => "won",
            None => "none",
        };
        line.push_str(&format!(" end={ended} page={}", u8::from(self.end_page().is_some())));
        // What the card and the order say in words, a token each (spaces as
        // underscores): the scenario, the place, the order, the way out the
        // journey is for and the side today's ground is left by.
        let token = |words: &str| words.replace(' ', "_");
        line.push_str(&format!(
            " title={} place={} order={} out={} leaves={}",
            token(day.scenario.title),
            token(day.scenario.place),
            token(&day.order()),
            token(days.journey.way.name()),
            day.leaves().name(),
        ));
        let Some(me) = world.me() else {
            return Some(line);
        };
        let at = me.at.truncate();
        let open = me.health.wounds.iter().filter(|w| !w.stopped).count();
        line.push_str(&format!(
            " hp={:.0} open={open} rests={} rounds={} at={} at_px={}",
            me.health.hp,
            stage::rests(world),
            rounds(world),
            xy(at),
            px(at)
        ));
        if let Some(player) = world.player {
            let held = gunfight_sim::items::in_hands(&world.items, player);
            let (ready, inside, magazine) =
                held.map_or((false, 0, 0), |g| gunfight_sim::weapon::state(world, g));
            let name = held.and_then(|g| world.def(g)).map_or("none", |d| d.id.as_str());
            line.push_str(&format!(
                " held={name} ready={} gun={inside} mag={magazine} busy={}",
                u8::from(ready),
                u8::from(gunfight_sim::tasks::busy(world, player))
            ));
        }
        let lead = days.stage.lead(world);
        match lead {
            Some(d) => line.push_str(&format!(" lead=door:{}", xy(d.at))),
            None => line.push_str(" lead=none"),
        }
        // The next corner of the walked way, far enough to steer by.
        // Routes are a script's reading only: walked here on a copy of the
        // grid, so the game pays nothing for them and asking changes nothing.
        let mut nav = world.nav.clone();
        let to = lead.map(|d| d.at);
        let path = to.and_then(|to| nav.whole_path(at, to)).unwrap_or_default();
        let way = path
            .iter()
            .copied()
            .find(|p| p.distance(at) > 0.7)
            .or_else(|| path.last().copied());
        if let Some(way) = way {
            line.push_str(&format!(" way={} way_px={}", xy(way), px(way)));
        }
        match days.stage.door(world) {
            Some((d, open)) => {
                line.push_str(&format!(" door={:?}:{}", d.to, u8::from(open)).to_lowercase());
            }
            None => line.push_str(" door=none"),
        }
        if let Some(player) = world.player {
            // As the prompt says it, by the one decision: taken (into the
            // kit, or inside the jacket), or no room for it.
            if let Some((item, what)) = days.stage.pick_up(world)
                && let Some(def) = world.def(item)
            {
                match what {
                    stage::PickUp::Take => line.push_str(&format!(" under={}", def.id)),
                    stage::PickUp::Pocket => line.push_str(&format!(" under={} pocket=1", def.id)),
                    stage::PickUp::NoRoom => line.push_str(&format!(" refused={}", def.id)),
                }
            }
            let slots: Vec<&str> = world.hands.get(player).map_or_else(Vec::new, |k| {
                k.weapons
                    .iter()
                    .map(|g| g.and_then(|g| world.def(g)).map_or("-", |d| d.id.as_str()))
                    .collect()
            });
            let armour = gunfight_sim::body::health::armour_left(world, player).len();
            line.push_str(&format!(" slots={} armour={armour}", slots.join("|")));
        }
        Some(line)
    }
}

/// `text` broken at spaces into lines no wider than `wide` at `scale`.
fn wrap(text: &str, scale: f32, wide: f32) -> Vec<String> {
    let dot = GRID * scale;
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        if let Some(last) = lines.last_mut() {
            let prev = last.len();
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
            if gunfight_draw::text_width(last, dot) <= wide {
                continue;
            }
            last.truncate(prev);
        }
        lines.push(word.to_owned());
    }
    lines
}

/// A card's rows: each a scale, a colour and its words, wrapped to the
/// card's width; a row with no words is a gap.
type Rows = Vec<(f32, [f32; 4], String)>;

fn tall(rows: &Rows) -> f32 {
    rows.iter().map(|(scale, ..)| row_tall(*scale)).sum()
}

fn row_tall(scale: f32) -> f32 {
    if scale > 1.0 { 8.0 * GRID * scale + GRID } else { LINE }
}

fn wrapped(rows: &[(f32, [f32; 4], String)], wide: f32) -> Rows {
    let mut out = Vec::new();
    for (scale, colour, text) in rows {
        if text.is_empty() {
            out.push((*scale, *colour, String::new()));
        }
        for line in wrap(text, *scale, wide) {
            out.push((*scale, *colour, line));
        }
    }
    out
}

fn draw_rows(quads: &mut Vec<Quad>, rows: &Rows, at: Vec2) {
    let mut y = at.y;
    for (scale, colour, text) in rows {
        if !text.is_empty() {
            words(quads, crate::hud::snap(vec2(at.x, y)), *scale, *colour, text);
        }
        y += row_tall(*scale);
    }
}

/// A card on a picture of any size: `head` from the top, `foot` kept whole
/// at the bottom (what must be read: the order, the state, the keys), and
/// as much of `middle` between them as there is room for. The foot's top.
fn card(
    quads: &mut Vec<Quad>,
    [w, h]: [f32; 2],
    parts: [&[(f32, [f32; 4], String)]; 3],
    (share, roomy): (f32, bool),
) -> f32 {
    quads.push(Quad::rect(Vec2::ZERO, vec2(w, h), NIGHT));
    let (x, top) = if roomy { (w * 0.12, h * HEAD) } else { (4.0 * GRID, 3.0 * GRID) };
    // The words take `share` of the width (the rest is a picture's).
    let wide = (w - 2.0 * x) * share;
    let [head, _, foot] = parts.map(|p| wrapped(p, wide));
    let [_, middle, _] = parts;
    let foot_top = (h - top.min(4.0 * GRID) - tall(&foot)).max(top);
    draw_rows(quads, &head, vec2(x, top));
    let mut room = foot_top - (top + tall(&head));
    // A statement is shown whole or not at all; what is left out is owned
    // up to with three dots, if there is a row for them.
    let mut shown = Rows::new();
    for (n, statement) in middle.iter().enumerate() {
        let lines = wrapped(std::slice::from_ref(statement), wide);
        let more = n + 1 < middle.len();
        let needs = tall(&lines) + if more { LINE } else { 0.0 };
        if tall(&lines) > room || (needs > room && more && tall(&lines) + LINE > room + LINE) {
            if room >= LINE {
                shown.push((1.0, DIM, "...".to_owned()));
            }
            break;
        }
        room -= tall(&lines);
        shown.extend(lines);
    }
    draw_rows(quads, &shown, vec2(x, top + tall(&head)));
    // With room to spare the foot follows the lines, not the picture's edge.
    let after = top + tall(&head) + tall(&shown) + LINE;
    let foot_top = if roomy { foot_top.min(after) } else { foot_top };
    draw_rows(quads, &foot, vec2(x, foot_top));
    foot_top
}

/// The keys of a journey, as bound, a statement a row: what the briefing's
/// F1 shows. Short enough for the smallest picture.
fn controls() -> Vec<String> {
    let k = shown;
    use Action as A;
    vec![
        format!("{} {} {} {} move, {} run", k(A::Up), k(A::Left), k(A::Down), k(A::Right), k(A::Run)),
        format!("{} creep, {} crouch, {} {} lean", k(A::Creep), k(A::Crouch), k(A::LeanLeft), k(A::LeanRight)),
        format!("Mouse aim, {} fire", k(A::Fire)),
        format!("{} reload, {} chamber", k(A::Reload), k(A::Rack)),
        format!("{} take, stairs, way out", k(A::Interact)),
        format!("{} kit / search, {} {} {} guns", k(A::Inventory), k(A::Slot1), k(A::Slot2), k(A::Slot3)),
        format!("Hold {} to {}: dress a wound", k(A::Quick4), k(A::Quick0)),
        format!("{} shove, {} kick, {} vault", k(A::Melee), k(A::Kick), k(A::Vault)),
        format!("{} pause, {} these keys", k(A::Pause), k(A::Controls)),
    ]
}

/// The journey's controls page: its own, whole on any picture.
fn controls_card(quads: &mut Vec<Quad>, [w, h]: [f32; 2]) {
    let roomy = w >= 700.0 && h >= 420.0;
    let head = vec![
        (if roomy { 3.0 } else { 2.0 }, BRASS, "CONTROLS".to_owned()),
    ];
    // On a small picture the long names are shortened, never dropped.
    let short = |row: String| {
        if roomy { row } else { row.replace("Left mouse", "LMB").replace("Left ", "L").replace("Right ", "R") }
    };
    let middle: Vec<_> = controls().into_iter().map(|row| (1.0, INK, short(row))).collect();
    let foot = vec![(1.0, DIM, format!("ENTER or {} back", shown(Action::Controls)))];
    card(quads, [w, h], [&head, &middle, &foot], (1.0, roomy));
}

/// A region's mark on the way: a few boxes that read as what it is.
fn region_mark(quads: &mut Vec<Quad>, region: campaign::Region, at: Vec2, colour: [f32; 4]) {
    use campaign::Region as R;
    let g = GRID;
    let mut b = |x: f32, y: f32, w: f32, h: f32, c: [f32; 4]| {
        quads.push(Quad::rect(at + vec2(x, -y - h) * g, vec2(w, h) * g, c));
    };
    match region {
        R::Home => {
            b(-2.0, 0.0, 4.0, 3.0, colour);
            b(-3.0, 3.0, 6.0, 1.0, colour);
        }
        R::City => {
            b(-4.0, 0.0, 2.0, 5.0, colour);
            b(-1.0, 0.0, 2.0, 7.0, colour);
            b(2.0, 0.0, 2.0, 4.0, colour);
        }
        R::Block => {
            b(-2.0, 0.0, 4.0, 9.0, colour);
            for row in 0..3 {
                b(-1.0, 1.5 + 2.5 * row as f32, 2.0, 1.0, NIGHT);
            }
        }
        R::Country => {
            b(-4.0, 0.0, 8.0, 1.0, colour);
            b(1.0, 1.0, 1.0, 3.0, colour);
            b(0.0, 4.0, 3.0, 2.0, colour);
        }
        R::Industry => {
            b(-4.0, 0.0, 6.0, 3.0, colour);
            b(2.0, 0.0, 1.5, 8.0, colour);
        }
        R::Landing => {
            b(-4.0, 0.0, 8.0, 1.0, colour);
            b(-2.0, 1.0, 4.0, 1.5, colour);
            b(0.0, 2.5, 0.5, 3.0, colour);
        }
    }
}

const RUST: [f32; 4] = [0.62, 0.2, 0.14, 1.0];

fn theme_colour(theme: &str) -> [f32; 4] {
    match theme {
        "home" => [0.42, 0.31, 0.24, 1.0],
        "office" => [0.3, 0.36, 0.44, 1.0],
        "cqb" => [0.38, 0.38, 0.36, 1.0],
        "market" => [0.52, 0.42, 0.2, 1.0],
        "open" => [0.22, 0.33, 0.2, 1.0],
        "warehouse" => [0.28, 0.35, 0.4, 1.0],
        "yard" => [0.44, 0.27, 0.2, 1.0],
        "causeway" => [0.31, 0.34, 0.36, 1.0],
        _ => [0.4, 0.38, 0.34, 1.0],
    }
}

/// What kind of ground a site of `theme` is laid as: what its mark shows.
fn kind_of(world: &World, theme: &str) -> &'static str {
    world.content.plan.map.themes.get(theme).map_or("open", |t| t.layout.name())
}

/// A site on the briefing's plan, cut as what it is from its own box: a
/// house on its lot, an office's rows of windows, the drill yard's
/// partitions, market stalls, hedged fields with trees, a shed's roof
/// ribs, a compound's wall and corner posts. Its theme's colour in three
/// values and nothing else; the same for every site of a kind (it shows
/// the kind of ground, not what is on it today).
fn site_mark(quads: &mut Vec<Quad>, at: Vec2, size: Vec2, theme: &str) {
    let base = theme_colour(theme);
    let tone = |by: f32| [(base[0] * by).min(1.0), (base[1] * by).min(1.0), (base[2] * by).min(1.0), 1.0];
    let (dark, light) = (tone(0.55), tone(1.35));
    // A box given in parts of the site's own (0..1 across, 0..1 down).
    let mut part = |x: (f32, f32), y: (f32, f32), colour: [f32; 4]| {
        let lo = crate::hud::snap(at + vec2(x.0, y.0) * size);
        let hi = crate::hud::snap(at + vec2(x.1, y.1) * size).max(lo + Vec2::splat(GRID)).min(at + size);
        if hi.x > lo.x && hi.y > lo.y {
            quads.push(Quad::rect(lo, hi - lo, colour));
        }
    };
    let (px, py) = (GRID / size.x.max(1.0), GRID / size.y.max(1.0));
    let whole = ((0.0, 1.0), (0.0, 1.0));
    match theme {
        "home" => {
            // The lot, the house on it with its ridge, a shed.
            part(whole.0, whole.1, dark);
            part((0.2, 0.78), (0.22, 0.74), base);
            part((0.2, 0.78), (0.47, 0.47 + py), light);
            part((0.84, 0.95), (0.6, 0.82), base);
        }
        "office" => {
            part(whole.0, whole.1, base);
            for row in 0..3 {
                for col in 0..7 {
                    let (x, y) = (0.1 + 0.125 * col as f32, 0.2 + 0.26 * row as f32);
                    part((x, x + 2.0 * px), (y, y + 2.0 * py), dark);
                }
            }
        }
        "cqb" => {
            // Walls and partitions, open to the sky.
            part(whole.0, whole.1, dark);
            for (x, y) in [((0.0, 1.0), (0.0, py)), ((0.0, 1.0), (1.0 - py, 1.0)), ((0.0, px), (0.0, 1.0)), ((1.0 - px, 1.0), (0.0, 1.0))] {
                part(x, y, light);
            }
            part((0.38, 0.38 + px), (0.0, 0.62), light);
            part((0.38, 1.0), (0.62, 0.62 + py), light);
            part((0.7, 0.7 + px), (0.62, 1.0), light);
        }
        "market" => {
            part(whole.0, whole.1, dark);
            for row in 0..3 {
                for col in 0..5 {
                    let (x, y) = (0.08 + 0.18 * col as f32, 0.16 + 0.3 * row as f32);
                    part((x, x + 0.12), (y, y + 3.0 * py), if (row + col) % 2 == 0 { light } else { base });
                }
            }
        }
        "open" => {
            // Fields: hedges with their gaps, a few trees.
            part(whole.0, whole.1, base);
            part((0.0, 0.42), (0.36, 0.36 + py), dark);
            part((0.52, 1.0), (0.36, 0.36 + py), dark);
            part((0.6, 0.6 + px), (0.36, 0.8), dark);
            for (x, y) in [(0.14, 0.14), (0.8, 0.18), (0.3, 0.7), (0.86, 0.78)] {
                part((x, x + 3.0 * px), (y, y + 3.0 * py), dark);
            }
        }
        "warehouse" => {
            part(whole.0, whole.1, base);
            for rib in 1..6 {
                let x = rib as f32 / 6.0;
                part((x, x + px), (0.06, 0.94), light);
            }
            part((0.0, 1.0), (0.48, 0.48 + py), dark);
        }
        "yard" => {
            // Roads of wagons, their gaps staggered.
            part(whole.0, whole.1, dark);
            for row in 0..4 {
                let y = 0.1 + 0.23 * row as f32;
                let shift = if row % 2 == 0 { 0.04 } else { 0.14 };
                for col in 0..4 {
                    let x = shift + 0.22 * col as f32;
                    part((x, (x + 0.17).min(1.0)), (y, y + 0.1), if (row + col) % 3 == 0 { light } else { base });
                }
            }
        }
        "causeway" => {
            // The deck between its parapets, flats either side, a post or two.
            part(whole.0, whole.1, dark);
            part(whole.0, (0.34, 0.66), base);
            for y in [0.34, 0.66 - py] {
                part((0.0, 0.4), (y, y + py), light);
                part((0.5, 1.0), (y, y + py), light);
            }
            part((0.3, 0.3 + px), (0.36, 0.5), light);
            part((0.72, 0.72 + px), (0.5, 0.64), light);
        }
        _ => {
            // A compound: a yard inside its wall, posts at the corners, a block.
            part(whole.0, whole.1, base);
            part((3.0 * px, 1.0 - 3.0 * px), (3.0 * py, 1.0 - 3.0 * py), dark);
            for (x, y) in [(0.0, 0.0), (1.0 - 3.0 * px, 0.0), (0.0, 1.0 - 3.0 * py), (1.0 - 3.0 * px, 1.0 - 3.0 * py)] {
                part((x, x + 3.0 * px), (y, y + 3.0 * py), light);
            }
            part((0.34, 0.7), (0.3, 0.66), base);
        }
    }
}

/// The briefing's picture, in the box at `at` of `size`: the way (ten
/// days, each marked by its country; under a day behind you, a mark for
/// each left standing there, at most six) and today's ground as it is laid
/// (its sites by kind, where you arrive, the ways on, what is asked for,
/// who is coming after you), or the block in section. Nothing in it is
/// decoration: every mark is read from the journey or the ground.
fn illustrate(quads: &mut Vec<Quad>, days: &Days, world: &World, at: Vec2, size: Vec2) {
    let grey = [0.34, 0.34, 0.34, 1.0];
    words(quads, crate::hud::snap(at), 1.0, DIM, "THE WAY");
    let base = crate::hud::snap(at + vec2(0.0, LINE + 22.0 * GRID));
    quads.push(Quad::rect(base, vec2(size.x, GRID), DIM));
    let step = size.x / DAYS as f32;
    for (n, day) in days.journey.days.iter().enumerate() {
        let x = base.x + step * (n as f32 + 0.5);
        let colour = match n.cmp(&days.day) {
            std::cmp::Ordering::Less => INK,
            std::cmp::Ordering::Equal => BRASS,
            std::cmp::Ordering::Greater => grey,
        };
        region_mark(quads, day.scenario.region, crate::hud::snap(vec2(x, base.y)), colour);
        if let Some(record) = days.log.iter().find(|r| usize::from(r.number) == n + 1) {
            // A mark each up to six; more are written as their number, never
            // drawn as fewer than they were.
            if record.left > 6 {
                let count = record.left.to_string();
                let wide = gunfight_draw::text_width(&count, GRID * 0.5);
                let at = vec2(x - wide / 2.0, base.y + 2.0 * GRID);
                words(quads, crate::hud::snap(at), 0.5, RUST, &count);
            } else {
                for k in 0..record.left {
                    let mark = vec2(x - 6.0 * GRID + 2.0 * GRID * k as f32, base.y + 2.0 * GRID);
                    quads.push(Quad::rect(crate::hud::snap(mark), Vec2::splat(GRID), RUST));
                }
            }
        }
        if n == days.day {
            quads.push(Quad::rect(
                crate::hud::snap(vec2(x - 3.0 * GRID, base.y + 5.0 * GRID)),
                vec2(6.0 * GRID, GRID),
                BRASS,
            ));
        }
    }
    let Some(day) = days.today() else { return };
    // The place, on as many rows as its name needs in this box.
    let mut top = base.y + 10.0 * GRID;
    for row in wrap(&day.scenario.place.to_uppercase(), 1.0, size.x) {
        words(quads, crate::hud::snap(vec2(at.x, top)), 1.0, DIM, &row);
        top += LINE;
    }
    let top = top + 2.0 * GRID;
    let room = vec2(size.x, (at.y + size.y - top).max(0.0));
    let stage = &days.stage;
    let square = |quads: &mut Vec<Quad>, p: Vec2, c: [f32; 4]| {
        quads.push(Quad::rect(crate::hud::snap(p - Vec2::splat(2.0 * GRID)), Vec2::splat(4.0 * GRID), c));
    };
    if let Some(building) = day.building() {
        // The building in section: storeys stacked as they stand, the stairs
        // at alternate ends as they are built, the street door, what is asked
        // for on the last.
        let slab = vec2(room.x * 0.92, (room.y / (f32::from(day.floors) + 0.6)).min(20.0 * GRID));
        for floor in 0..day.floors {
            let above = if building.down { floor } else { day.floors - 1 - floor };
            let y = top + slab.y * 1.2 * f32::from(above);
            let last = floor + 1 == day.floors;
            let fit = building.fit.0;
            let colour = if last && day.goal == Goal::Recover { BRASS } else { theme_colour(kind_of(world, fit.theme())) };
            quads.push(Quad::rect(crate::hud::snap(vec2(at.x, y)), slab, colour));
            let name = if last { building.last } else { fit.name() };
            words(quads, crate::hud::snap(vec2(at.x + 8.0 * GRID, y + slab.y * 0.5 - 4.0 * GRID)), 1.0, NIGHT, name);
            // The stairs on from this storey: at one end, then at the other.
            if !last {
                let east = floor % 2 == 0;
                let x = if east { at.x + slab.x - 5.0 * GRID } else { at.x + 2.0 * GRID };
                quads.push(Quad::rect(crate::hud::snap(vec2(x, if building.down { y + slab.y } else { y - slab.y * 0.2 })), vec2(3.0 * GRID, slab.y * 0.2), BRASS));
            }
            if floor == 0 {
                square(quads, vec2(at.x + 3.0 * GRID, y + slab.y * 0.5), INK);
            }
        }
        for k in 0..days.pursuit.min(3) {
            let street = if building.down { 0 } else { day.floors - 1 };
            let y = top + slab.y * 1.2 * f32::from(street) + slab.y * 0.5;
            square(quads, vec2(at.x - 5.0 * GRID - 5.0 * GRID * k as f32, y), RUST);
        }
        return;
    }
    let span = stage.half * 2.0;
    let scale = (room.x / span.x).min(room.y / span.y);
    if !(scale.is_finite() && scale > 0.0) {
        return;
    }
    let on = |p: Vec2| vec2(at.x + (p.x + stage.half.x) * scale, top + (stage.half.y - p.y) * scale);
    quads.push(Quad::rect(crate::hud::snap(on(vec2(-stage.half.x, stage.half.y))), span * scale, [0.1, 0.11, 0.1, 1.0]));
    for (bounds, theme) in &stage.plan {
        let corner = on(vec2(bounds.min.x, bounds.max.y));
        site_mark(quads, crate::hud::snap(corner), bounds.size() * scale, kind_of(world, theme));
    }
    // The last site is the search area by construction, not a halo
    // centred on the item. The briefing need not read any live positions.
    if let Some(area) = stage.search_area() {
        let corner = on(vec2(area.min.x, area.max.y));
        let span = area.size() * scale;
        let [r, g, b, _] = BRASS;
        quads.push(Quad::rect(corner, span, [r, g, b, 0.45]));
        quads.push(Quad::rect(corner, vec2(span.x, GRID), BRASS));
    }
    for door in &stage.doors {
        square(quads, on(door.at), BRASS);
    }
    square(quads, on(stage.arrival), INK);
    for k in 0..days.pursuit.min(3) {
        square(quads, on(stage.arrival) - vec2(6.0 * GRID + 5.0 * GRID * k as f32, 0.0), RUST);
    }
}

/// The day's card: the day and its name large, the place, ten pips for the
/// journey, the lines, and always whole at the foot what is asked, how the
/// survivor stands and the keys.
fn day_card(
    quads: &mut Vec<Quad>,
    who: (&Days, &campaign::Day, &World),
    size: [f32; 2],
    rest: bool,
) {
    // With its picture where the picture and the large head leave the
    // foot its room; plain otherwise. Never one over the other.
    if size[0] >= 700.0 && size[1] >= 420.0 {
        let mut trial = Vec::new();
        if day_card_as(&mut trial, who, size, (rest, true)) {
            quads.extend(trial);
            return;
        }
    }
    day_card_as(quads, who, size, (rest, false));
}

/// The card laid `roomy` (large head, picture) or plain; whether its head
/// and foot both had their room.
fn day_card_as(
    quads: &mut Vec<Quad>,
    (days, day, world): (&Days, &campaign::Day, &World),
    [w, h]: [f32; 2],
    (rest, roomy): (bool, bool),
) -> bool {
    let gap = |n: usize| vec![(1.0, INK, String::new()); n];
    let mut head = Vec::new();
    let practice = days.practice.is_some();
    // Keep the opening story at full size, even when the route selector
    // has to share a very short card with it.
    let short = (days.choosing() || day.goal == Goal::Recover) && h < 300.0;
    let detail = if short { 0.5 } else { 1.0 };
    if roomy {
        // What the ten days are for, from the first of them.
        let to = days.journey.way.name().to_uppercase();
        let mut over = match days.route.title() {
            Some(road) => format!("TO {to} / {}", road.to_uppercase()),
            None => format!("TEN DAYS TO {to}"),
        };
        if practice {
            over.push_str(" / PRACTICE, ONE DAY");
        }
        let named = practice || days.route != Route::Garrison;
        head.push((1.0, if named { BRASS } else { DIM }, over));
        head.extend(gap(1));
        head.push((5.0, BRASS, format!("DAY {}", day.number)));
        head.push((3.0, INK, day.scenario.title.to_uppercase()));
    } else {
        if let Some(road) = days.route.title() {
            let mut label = road.to_uppercase();
            if days.choosing() {
                label.push_str(" / FEWER GUARDS");
            }
            head.push((1.0, BRASS, label));
        }
        if practice {
            head.push((1.0, BRASS, "PRACTICE, ONE DAY".to_owned()));
        }
        head.push((2.0 * detail, BRASS, format!("DAY {} {}", day.number, day.scenario.title.to_uppercase())));
    }
    // The place, and the hour and sky it will be seen under.
    let sky = day.sky(days.floor as u8).name;
    head.push((detail, INK, format!("{}, {sky}", day.scenario.place)));
    // The pips' own row, drawn below.
    head.extend(gap(if roomy { 3 } else { 1 }));
    let mut middle = Vec::new();
    if roomy && days.route == Route::Column && days.choosing() {
        let road = "The column left fewer guards, fewer pursuers and stripped supply posts.";
        middle.push((1.0, BRASS, road.to_owned()));
    }
    if days.choosing() && days.route == Route::Garrison {
        middle.push((detail, BRASS, "More guards and pursuit; gun and medical caches ahead.".into()));
    }
    // In the order they give way when rows are short, last first: what
    // the foot repeats, then today's own line, then what yesterday left
    // you with (who is coming, what you carry), which is never said
    // anywhere else.
    let told = days.lines.len().saturating_sub(1);
    middle.extend(days.lines.iter().take(told).map(|l| (1.0, INK, l.clone())));
    middle.push((1.0, INK, day.brief.clone()));
    if days.post().is_some() {
        middle.push((detail, BRASS, "Optional: find + by supplies. F6 alerts guards. Hold 5s to stop pursuit; save 3 posts for convoy.".into()));
    }
    middle.extend(days.echo.iter().map(|l| (1.0, DIM, l.clone())));
    let mut order = day.order().to_uppercase();
    let leaves = day.leaves().name().to_uppercase();
    match (day.building(), day.goal) {
        (Some(b), _) => {
            let (on, back) = if b.down { ("DOWN", "UP") } else { ("UP", "DOWN") };
            order.push_str(&format!(". {} STOREYS {on}, SEARCH {}, BACK {back}", day.floors, b.last));
        }
        (None, Goal::Recover) => {
            let kind = days.stage.plan.last().map_or("site", |(_, theme)| match kind_of(world, theme) {
                "home" => "house", "open" => "fields", "cqb" => "block", kind => kind,
            });
            order.push_str(&format!(". SEARCH LAST {}, THEN {leaves}", kind.to_uppercase()));
        }
        (None, Goal::Reach) => order.push_str(&format!(", {leaves}")),
        (None, _) => order.push_str(&format!(", THEN {leaves}")),
    }
    // The keys, said shorter where every row counts.
    let mut keys = if roomy {
        format!("ENTER go / {} controls", shown(Action::Controls))
    } else {
        format!("ENTER go / {} keys", shown(Action::Controls))
    };
    if rest {
        keys.push_str(if roomy { " / H rest: medkit treats one injury, up to 30 hp" } else { " / H rest +30 hp" });
    }
    if days.choosing() {
        // The other road, offered once: here, before the first step.
        keys.push_str(match (days.route, roomy) {
            (Route::Garrison, true) => " / C road: After the Column",
            (Route::Column, true) => " / C road: the full garrison",
            (_, false) => " / C other road",
        });
    }
    keys.push_str(&format!(" / {} title / F5 save F9 load", shown(Action::Menu)));
    if let Some(message) = &days.message {
        middle.insert(0, (1.0, BRASS, message.clone()));
    }
    let mut foot = vec![(if day.goal == Goal::Recover { detail } else { 1.0 }, BRASS, order)];
    foot.extend(days.lines.last().map(|c| (detail, DIM, c.clone())));
    foot.extend(gap(usize::from(roomy)));
    foot.push((detail, INK, keys));
    let share = if roomy { 0.56 } else { 1.0 };
    let wide = (w - 2.0 * if roomy { w * 0.12 } else { 4.0 * GRID }) * share;
    let head_tall = tall(&wrapped(&head, wide));
    // Use the plain layout rather than spend the opening scene on a diagram.
    let required = if days.choosing() { middle.len() } else if day.goal == Goal::Recover { told + 1 } else { 0 };
    let story = middle.get(..required).unwrap_or(&middle);
    if roomy && required > 0 && h * HEAD + head_tall + tall(&wrapped(story, wide))
        + tall(&wrapped(&foot, wide)) + 4.0 * GRID > h
    {
        return false;
    }
    let foot_top = card(quads, [w, h], [&head, &middle, &foot], (share, roomy));
    if roomy {
        illustrate(quads, days, world, vec2(w * 0.6, h * HEAD), vec2(w * 0.3, h * 0.66));
    }
    let top = if roomy { h * HEAD } else { 3.0 * GRID };
    let fits = foot_top >= top + head_tall - 0.5 && foot_top + tall(&wrapped(&foot, wide)) <= h + 0.5;
    // The journey: days done filled, today brass, the rest hollow.
    let (x, top) = if roomy { (w * 0.12, h * HEAD) } else { (4.0 * GRID, 3.0 * GRID) };
    let pip = if roomy { vec2(10.0, 4.0) * GRID } else { vec2(6.0, 3.0) * GRID };
    let y = top + head_tall - if roomy { 2.0 * LINE } else { LINE * 0.8 };
    for n in 0..DAYS {
        let at = crate::hud::snap(vec2(x + n as f32 * (pip.x + 3.0 * GRID), y));
        let colour = match n.cmp(&days.day) {
            std::cmp::Ordering::Less => INK,
            std::cmp::Ordering::Equal => BRASS,
            std::cmp::Ordering::Greater => [0.3, 0.3, 0.3, 0.6],
        };
        quads.push(Quad::rect(at, pip, colour));
        if n > days.day {
            quads.push(Quad::rect(at + Vec2::splat(GRID), pip - Vec2::splat(2.0 * GRID), NIGHT));
        }
    }
    fits
}

/// The journey's end: every day as it went.
fn won_card(quads: &mut Vec<Quad>, days: &Days, world: &World, [w, h]: [f32; 2]) {
    let roomy = w >= 700.0 && h >= 420.0;
    let down: usize = days.log.iter().map(|r| r.down).sum();
    let left: usize = days.log.iter().map(|r| r.left).sum();
    let clock = killed::clock(days.clock_s(world));
    let head = match (days.practice, roomy) {
        // A practice is not a journey and its card never says it was one.
        (Some(from), true) => vec![
            (3.0, DIM, "PRACTICE OVER".to_owned()),
            (1.0, INK, format!(
                "Day {} alone{}, with the day-one kit, in {clock}. Not a journey: no day before it was lived and none follows.",
                from + 1,
                // A practice on the emptier road says which road it was.
                days.route.title().map_or_else(String::new, |road| format!(" on the road {road}")),
            )),
            (1.0, INK, String::new()),
        ],
        (Some(from), false) => {
            let mut head = Vec::new();
            if let Some(road) = days.route.title() {
                head.push((1.0, BRASS, road.to_uppercase()));
            }
            head.push((2.0, DIM, format!("PRACTICE DAY {} {clock}", from + 1)));
            head
        }
        (None, true) => vec![
            (5.0, BRASS, "OUT".to_owned()),
            (1.0, INK, match days.route.title() {
                // The lighter road is named on its ending: it is not the other.
                Some(road) => format!(
                    "{road}: {} took you. Ten days in {clock} on the emptier road. {down} down, {left} left standing.",
                    days.journey.way.name(),
                ),
                None => format!(
                    "The {} took you. Ten days in {clock}. {down} down, {left} left standing.",
                    days.journey.way.name().trim_start_matches("the "),
                ),
            }),
            (1.0, INK, String::new()),
        ],
        (None, false) => match days.route.title() {
            Some(road) => vec![
                (1.0, BRASS, road.to_uppercase()),
                (2.0, BRASS, format!("OUT {clock}")),
            ],
            None => vec![(2.0, BRASS, format!("OUT {clock}"))],
        },
    };
    let mut head = head;
    if days.practice.is_none() {
        head.push((if roomy { 1.0 } else { 0.5 }, BRASS, days.ending(world)));
    }
    let middle: Vec<_> = days
        .log
        .iter()
        .map(|r| {
            let line = if roomy {
                format!(
                    "{:>2}  {:<12} {:<34} {:>2} down {:>2} left  {:>3.0} hp",
                    r.number, r.title, r.place, r.down, r.left, r.hp
                )
            } else {
                format!("{:>2} {:<11} {}d {}l {:.0}hp", r.number, r.title, r.down, r.left, r.hp)
            };
            (1.0, DIM, line)
        })
        .collect();
    let other = if days.practice.is_some() { "another seed" } else { "new journey" };
    let keys = format!(
        "{} again / {} {other} / {} title / {} quit",
        shown(Action::Again),
        shown(Action::NewSeed),
        shown(Action::Menu),
        shown(Action::Quit)
    );
    let mut foot = Vec::new();
    if roomy {
        foot.push((1.0, DIM, format!("Journey {}", days.journey.seed)));
    }
    if let Some(message) = &days.message {
        foot.push((1.0, BRASS, message.clone()));
    }
    foot.push((1.0, INK, keys));
    card(quads, [w, h], [&head, &middle, &foot], (1.0, roomy));
}

#[cfg(test)]
mod tests {
    use gunfight_sim::{DefId, items};
    use window::{Button as B, KeyCode as K};

    use super::*;
    use crate::title::Choice;

    const SIZE: [u32; 2] = [1280, 720];

    /// The first journey with a day as `like` says, and that day (from 0).
    fn a_day(like: impl Fn(&campaign::Day) -> bool) -> (u32, usize) {
        (0..3000)
            .find_map(|seed| Some((seed, campaign::journey(seed).days.iter().position(&like)?)))
            .expect("some journey has such a day")
    }

    /// The journey of a seed from about `n` on that begins with two days
    /// that only ask to be crossed: each may be left as it is come to.
    fn open_road(n: u32) -> u32 {
        let crossed = |seed: &u32| campaign::journey(*seed).days.iter().take(2).all(|d| d.goal == Goal::Reach);
        (n * 100..).find(crossed).expect("an open road")
    }

    fn play(n: u32) -> Play {
        play_seed(open_road(n))
    }

    fn play_seed(seed: u32) -> Play {
        let data = std::path::Path::new(crate::ASSETS).join("data");
        let content = Arc::new(Content::load(&data).unwrap());
        let start = Start {
            seed,
            room: None,
            theme: Some("cqb".into()),
        };
        let mut play = Play::new(content, start, false, None).unwrap();
        play.begin_days(seed, true).unwrap();
        play
    }

    fn press(play: &mut Play, key: K) {
        let mut input = window::Input::default();
        input.press(B::Key(key));
        play.frame(&mut input, SIZE).unwrap();
    }

    fn step(play: &mut Play) -> bool {
        play.step(&mut window::Input::default(), SIZE)
    }

    fn days(play: &Play) -> &Days {
        play.days.as_ref().unwrap()
    }

    /// The survivor stood at the way `to` of the ground they are on.
    fn stand_at(play: &mut Play, to: To) {
        let at = days(play).stage.doors.iter().find(|d| d.to == to).unwrap().at;
        let me = play.world.player.unwrap();
        play.world.people.get_mut(me).unwrap().at = at.extend(0.0);
        gunfight_sim::body::walk::place(&mut play.world);
    }

    /// What is carried, as kinds and states.
    type Carried = (DefId, Vec<DefId>, u32, u32, u8, u32, Option<DefId>);

    fn kit(play: &Play) -> Vec<Carried> {
        let me = play.world.player.unwrap();
        let mut kit: Vec<_> = travel::carried(&play.world, me)
            .map(|id| {
                let i = play.world.items.get(id).unwrap();
                let parent = i.place.within().map(|id| play.world.items.get(id).unwrap().def);
                (i.def, i.rounds.clone(), i.count, i.left.to_bits(), i.consumed, i.wear, parent)
            })
            .collect();
        kit.sort();
        kit
    }

    fn reload(play: &mut Play) {
        let state = |p: &Play| {
            let me = p.world.me().unwrap();
            (kit(p), p.world.steps, me.at, me.health.clone(), days(p).floor, days(p).card, days(p).relief)
        };
        let before = state(play);
        let bytes = {
            let (header, worlds) = days(play).archive(&play.world);
            store::pack_road(&header, worlds).unwrap()
        };
        assert!(play.resume_road(&bytes[..bytes.len() - 1]).is_err());
        play.resume_road(&bytes).unwrap();
        assert_eq!(before, state(play));
        assert!(!play.world.metabolism);
    }

    /// A risk-taking traveller. Drive ordinary inputs, using only the path
    /// the script can ask for. A casualty is a result, not a broken route.
    #[test]
    #[ignore = "paired route playtest with active guards"]
    fn running_for_the_exit_on_both_roads() {
        for n in [9, 23, 34] {
            for column in [false, true] {
                let mut play = play(n);
                play.sized(SIZE);
                if column { press(&mut play, K::KeyC); }
                let seed = play.start.seed;
                let route = days(&play).route;
                let mut crossed = 0;
                for _ in 0..2 {
                    let d = days(&play).day;
                    press(&mut play, K::Enter);
                    assert!(step(&mut play));
                    let mut nav = play.world.nav.clone();
                    let mut aim = Vec2::ZERO;
                    let mut last = play.world.me().unwrap().at.truncate();
                    for tick in 0..1800 {
                        let at = play.world.me().unwrap().at.truncate();
                        let stage = &days(&play).stage;
                        let goal = stage.lead(&play.world).unwrap().at;
                        if tick % 6 == 0 || at.distance(aim) < 0.35 {
                            let path = nav.whole_path(at, goal).unwrap_or_default();
                            aim = path.iter().copied().find(|p| at.distance(*p) > 0.65).unwrap_or(goal);
                        }
                        let heading = (aim - at).normalize_or_zero();
                        let mut input = window::Input::default();
                        input.cursor = Some(crate::camera::on_picture(&play.view(), at + heading * 2.0, SIZE).to_array());
                        if stage.door(&play.world).is_some_and(|(_, open)| open) {
                            input.press(B::Key(K::KeyF));
                        } else {
                            if heading.x.abs() > 0.32 {
                                input.press(B::Key(if heading.x > 0.0 { K::KeyD } else { K::KeyA }));
                            }
                            if heading.y.abs() > 0.32 {
                                input.press(B::Key(if heading.y > 0.0 { K::KeyW } else { K::KeyS }));
                            }
                            input.press(B::Key(K::ShiftLeft));
                            if tick % 18 == 0 {
                                if last.distance(at) < 0.45 {
                                    input.press(B::Key(if tick % 36 == 0 { K::KeyF } else { K::KeyB }));
                                }
                                last = at;
                            }
                        }
                        play.frame(&mut input, SIZE).unwrap();
                        if days(&play).day != d || !play.step(&mut input, SIZE) || play.ending.is_some() { break; }
                    }
                    if days(&play).day == d { break; }
                    crossed += 1;
                    assert_eq!(days(&play).card, Some(Card::Day));
                    reload(&mut play);
                }
                println!("rush {seed} {route:?}: crossed={crossed} {}", play.days_status().unwrap());
                assert!(play.world.me().unwrap().at.is_finite());
            }
        }
    }

    /// Same wound, same opening shot. Only the decision to spend time and
    /// supplies before withdrawing changes. Assist travel to isolate the bill.
    #[test]
    fn withdrawing_carries_the_spent_round_the_wound_and_the_pursuit() {
        use gunfight_sim::body::{Part, health::Wound};
        let withdraw = |dress: bool| {
            let mut play = play(34);
            press(&mut play, K::Enter);
            assert!(step(&mut play));
            let me = play.world.player.unwrap();
            let before = rounds(&play.world);
            let mut shot = window::Input::default();
            shot.cursor = Some([900., 360.]);
            shot.press(B::Mouse(window::MouseButton::Left));
            play.frame(&mut shot, SIZE).unwrap();
            play.step(&mut shot, SIZE);
            assert!(rounds(&play.world) < before);
            let h = &mut play.world.people.get_mut(me).unwrap().health;
            h.hp -= 12.0;
            h.injury.hit(Part::ForearmR, 12.0, true);
            h.wounds.push(Wound { part: Part::ForearmR, bleed_hp_s: 0.4, stopped: false });
            if dress {
                let mut input = window::Input::default();
                input.press(B::Key(K::Digit4));
                for _ in 0..180 {
                    play.frame(&mut input, SIZE).unwrap();
                    play.step(&mut input, SIZE);
                    input.seen();
                    if play.world.me().unwrap().health.worst().is_none() { break; }
                }
                assert!(play.world.me().unwrap().health.worst().is_none());
                for _ in 0..90 {
                    step(&mut play);
                    if !gunfight_sim::tasks::busy(&play.world, me) { break; }
                }
            }
            stand_at(&mut play, To::Out);
            let spent = rounds(&play.world);
            let left = days(&play).left(&play.world);
            let chasing = stage::pursuit(days(&play).route, left);
            assert!(chasing > 0);
            press(&mut play, K::KeyF);
            assert_eq!(days(&play).day, 1);
            assert_eq!(days(&play).pursuit, chasing);
            assert_eq!(rounds(&play.world), spent);
            let h = &play.world.me().unwrap().health;
            assert!(h.arms() > 0.0 && h.worst().is_none());
            h.hp
        };
        assert!(withdraw(true) > withdraw(false));
    }

    #[test]
    fn a_clinic_requires_a_real_donation_and_failure_is_final() {
        let mut play = play(12);
        leave(&mut play);
        leave(&mut play);
        press(&mut play, K::Enter);
        step(&mut play);
        let at = days(&play).post().expect("street clinic");
        let me = play.world.player.unwrap();
        play.world.people.get_mut(me).unwrap().at = at.extend(0.0);
        while stage::spend_packing(&mut play.world) {}
        press(&mut play, K::F6);
        assert_eq!(days(&play).relief, Relief::Untouched);
        let med = play.content.item_id("med.medkit").unwrap();
        let item = play.world.items.insert(items::Item::new(med, items::Place::Ground(at.extend(0.0))));
        assert!(items::stow(&play.content, &mut play.world.items, me, item));
        let stock = stage::rests(&play.world);
        press(&mut play, K::F6);
        assert!(matches!(days(&play).relief, Relief::Calling(_)));
        assert_eq!(stage::rests(&play.world) + 1, stock);
        // A second press cannot pay twice; leaving loses both aid and post.
        press(&mut play, K::F6);
        play.world.people.get_mut(me).unwrap().at.x += 3.0;
        play.days_step();
        assert_eq!(days(&play).relief, Relief::Lost);
        reload(&mut play);
        play.world.people.get_mut(me).unwrap().at = at.extend(0.0);
        press(&mut play, K::F6);
        assert_eq!(stage::rests(&play.world) + 1, stock);
        assert_eq!(days(&play).relief, Relief::Lost);
        assert!(days(&play).ending(&play.world).starts_with("CUT OFF"));
    }

    #[test]
    fn unfinished_hands_survive_a_save_and_cannot_cross() {
        use gunfight_sim::tasks::{self, Doing, Task};
        let mut play = play(4);
        press(&mut play, K::Enter);
        assert!(step(&mut play));
        stand_at(&mut play, To::Out);
        let me = play.world.player.unwrap();
        let gun = items::in_hands(&play.world.items, me).unwrap();
        let item = play.world.items.get_mut(gun).unwrap();
        item.wear += 5;
        item.rounds.pop();
        let carried = kit(&play);
        for task in [Task::Reload { emergency: false }, Task::Treat] {
            let doing = Doing { task, elapsed_s: 0.5, duration_s: 1.0, done: 0 };
            play.world.hands.of.entry(me).or_default().doing = Some(doing);
            reload(&mut play);
            assert_eq!(tasks::doing(&play.world, me), Some(doing));
            press(&mut play, K::KeyF);
            assert_eq!((days(&play).day, kit(&play)), (0, carried.clone()));
        }
        play.world.hands.of.entry(me).or_default().doing = None;
        press(&mut play, K::KeyF);
        assert_eq!((days(&play).day, kit(&play)), (1, carried));
    }

    /// Exercise the actual cards, steps, door keys, carry and resume over three
    /// complete itineraries. Assist movement and combat; not a balance bot.
    #[test]
    #[ignore = "three full journeys"]
    fn ten_days_with_different_outcomes() {
        let seeds = 1..=3;
        let mut endings = Vec::new();
        for (run, seed) in seeds.take(3).enumerate() {
            let mut play = play_seed(seed);
            if run == 0 { press(&mut play, K::KeyC); }
            for d in 0..DAYS {
                assert_eq!((days(&play).day, days(&play).card), (d, Some(Card::Day)));
                if d + 1 == DAYS {
                    assert_eq!((days(&play).pursuit, days(&play).stage.hostiles.len()), (0, 1));
                }
                press(&mut play, K::Enter);
                assert!(step(&mut play));
                let me = play.world.player.unwrap();
                if run == 2 && d == 0 {
                    let p = play.world.people.get_mut(me).unwrap();
                    p.health.hp = 45.0;
                    p.health.injury.hit(gunfight_sim::body::Part::ThighL, 30.0, true);
                    p.health.wounds.push(gunfight_sim::body::health::Wound {
                        part: gunfight_sim::body::Part::ThighL, bleed_hp_s: 0.5, stopped: false,
                    });
                }
                if run == 2 && d > 0 {
                    let p = play.world.me().unwrap();
                    assert!(p.health.hp < 45.0 && p.health.wounds.iter().any(|w| w.stopped));
                    assert_eq!(p.health.needs_care(), Some(gunfight_sim::body::Part::ThighL));
                    assert!(p.health.legs()[0] > 0.0);
                }
                if run == 1 && d % 2 == 1 && d < DAYS - 1 {
                    let at = days(&play).post().unwrap();
                    play.world.people.get_mut(me).unwrap().at = at.extend(0.0);
                    press(&mut play, K::F6);
                    if d == 1 { reload(&mut play); }
                    let Relief::Calling(until) = days(&play).relief else { panic!("post not active") };
                    if d == 7 {
                        play.world.people.get_mut(me).unwrap().at.x += 4.0;
                        play.days_step();
                        assert_eq!(days(&play).relief, Relief::Lost);
                    } else {
                        play.world.steps = until;
                        play.days_step();
                        assert_eq!(days(&play).relief, Relief::Reached);
                    }
                }
                if d == 4 { reload(&mut play); }
                if days(&play).stage.goal == Goal::Recover {
                    let floors = days(&play).today().unwrap().floors;
                    for floor in 1..floors {
                        let to = days(&play).stage.deeper();
                        stand_at(&mut play, to);
                        press(&mut play, K::KeyF);
                        assert_eq!(days(&play).floor, usize::from(floor));
                    }
                    let me = play.world.player.unwrap();
                    if let Some(held) = items::in_hands(&play.world.items, me) {
                        gunfight_sim::tasks::put_away(&mut play.world, me, held);
                    }
                    let def = days(&play).stage.item.unwrap();
                    let (id, _) = play.world.items.iter().find(|(_, i)| i.def == def && matches!(i.place, items::Place::Ground(_))).unwrap();
                    items::put(&mut play.world.items, id, items::Place::Hands(me));
                    for floor in (1..floors).rev() {
                        let to = days(&play).stage.back;
                        stand_at(&mut play, to);
                        press(&mut play, K::KeyF);
                        assert_eq!(days(&play).floor + 1, usize::from(floor));
                    }
                    assert!(days(&play).stage.met(&play.world));
                }
                let stage = days(&play).stage.clone();
                for who in stage.hostiles {
                    if stage.goal == Goal::Clear || Some(who) == stage.target {
                        play.world.people.get_mut(who).unwrap().health.down = true;
                    }
                }
                let carried = kit(&play);
                stand_at(&mut play, To::Out);
                press(&mut play, K::KeyF);
                assert_eq!(kit(&play), carried);
            }
            assert_eq!((days(&play).card, days(&play).log.len()), (Some(Card::Won), DAYS));
            let ending = days(&play).ending(&play.world);
            reload(&mut play);
            assert_eq!(ending, days(&play).ending(&play.world));
            endings.push(ending);
        }
        assert_eq!(endings.len(), 3);
        assert!(endings[0].starts_with("ALONE") && endings[1].starts_with("CONVOY") && endings[2].starts_with("EVACUATED"), "{endings:?}");
    }

    /// Through a day's card and out of its way on with one press of F.
    fn leave(play: &mut Play) {
        press(play, K::Enter);
        assert!(step(play), "the day plays after its card");
        stand_at(play, To::Out);
        press(play, K::KeyF);
    }

    #[test]
    fn the_card_holds_the_world_until_enter_and_asking_changes_nothing() {
        let mut play = play(21);
        assert!(play.carded() && !step(&mut play), "the card holds the world");
        let status = play.days_status().unwrap();
        assert!(status.contains("day=1") && status.contains("card=day"));
        assert_eq!(status, play.days_status().unwrap(), "status is a pure reading");
        assert_eq!(play.world.steps, 0);
        press(&mut play, K::KeyH);
        assert!(play.carded(), "H without a medkit or a wound is nothing");
        press(&mut play, K::Enter);
        assert!(!play.carded() && step(&mut play));
        let status = play.days_status().unwrap();
        assert!(status.contains("card=none") && status.contains("goal=reach"));
        assert!(!play.quads(SIZE).is_empty());
    }

    #[test]
    fn no_routes_to_people_or_loose_kit_even_in_status() {
        for goal in [Goal::Eliminate, Goal::Recover, Goal::Clear] {
            let (seed, index) = a_day(|day| day.goal == goal && day.floors == 1);
            let mut play = play_seed(seed);
            play.begin_days_from(seed, index, true).unwrap();
            assert!(play.outline().is_none());
            let mut plan = Vec::new();
            illustrate(&mut plan, days(&play), &play.world, Vec2::ZERO, vec2(320., 350.));
            assert!(!plan.iter().any(|q| q.colour == crate::hud::RED));
            press(&mut play, K::Enter);
            assert_eq!(play.outline().is_some(), goal == Goal::Eliminate);
            let status = play.days_status().unwrap();
            assert!(status.contains("lead=none"));
            for leak in [" way=", " way_px=", " kit=", " kit_way=", " foe_px=", " foe_m="] {
                assert!(!status.contains(leak), "{status}");
            }
            let mut hud = Vec::new();
            play.days_quads(&mut hud, &|_| vec2(640., 360.), SIZE);
            assert!(!hud.iter().any(|q| q.text.as_deref() == Some("KIT") || q.colour == crate::hud::RED));
        }
    }

    #[test]
    fn compact_recovery_cards_keep_the_scene_and_the_search_clue() {
        for building in [true, false] {
            let (seed, index) = a_day(|d| d.goal == Goal::Recover && d.building().is_some() == building);
            let mut play = play_seed(seed);
            play.begin_days_from(seed, index, true).unwrap();
            let brief = &days(&play).today().unwrap().brief;
            for size in [[400, 240], [960, 540]] {
                let mut quads = Vec::new();
                play.days_quads(&mut quads, &|p| p, size);
                let mut text: Vec<_> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
                text.dedup();
                let card = text.join(" ");
                assert!(card.contains("SEARCH") && card.contains(brief), "{size:?}: {card}");
            }
        }
    }

    /// One press at the way out: the next day's card, the same body and
    /// kit, those left standing counted, some of them coming after.
    #[test]
    fn one_press_leaves_with_survivors_and_carries_the_survivor_whole() {
        let mut play = play(21);
        press(&mut play, K::Enter);
        step(&mut play);
        let me = play.world.player.unwrap();
        play.world.people.get_mut(me).unwrap().health.hp = 61.0;
        let carried = kit(&play);
        let left = days(&play).stage.left(&play.world);
        assert!(left >= 2 && !carried.is_empty());
        // F anywhere else is not a way out.
        press(&mut play, K::KeyF);
        assert_eq!(days(&play).day, 0);
        stand_at(&mut play, To::Out);
        press(&mut play, K::KeyF);
        let d = days(&play);
        assert_eq!((d.day, d.card), (1, Some(Card::Day)));
        assert_eq!(d.log.last().map(|r| (r.left, r.hp)), Some((left, 61.0)));
        assert_eq!(d.pursuit, left.div_ceil(3).min(3));
        assert_eq!(d.pursuit, stage::pursuit(Route::Garrison, left));
        assert!(d.lines.iter().any(|l| l.contains("coming after you")), "{:?}", d.lines);
        assert!(!d.lines.iter().any(|l| l.contains("overnight")), "no wound, no night's bill");
        assert_eq!(kit(&play), carried, "nothing gained or lost on the road");
        assert_eq!(play.world.me().unwrap().health.hp, 61.0, "no free healing");
        assert!(!step(&mut play), "the next card holds the next day");
        press(&mut play, K::Enter);
        assert!(step(&mut play));
        assert!(play.days_status().unwrap().contains("day=2"));
    }

    #[test]
    fn death_ends_the_journey_and_r_wakes_in_the_house_at_once() {
        let mut play = play(22);
        leave(&mut play);
        press(&mut play, K::Enter);
        step(&mut play);
        assert_eq!(days(&play).day, 1);
        let me = play.world.player.unwrap();
        play.world.people.get_mut(me).unwrap().health.hp = -1.0;
        while step(&mut play) {}
        assert!(play.end_page().is_some(), "the death page");
        assert!(play.days_status().unwrap().contains("end=lost"));
        assert!(play.days_epitaph().iter().any(|l| l.starts_with("Day 2 of 10")));
        stand_at(&mut play, To::Out);
        press(&mut play, K::KeyF);
        assert_eq!(days(&play).day, 1, "the dead leave nowhere");
        press(&mut play, K::KeyR);
        let d = days(&play);
        assert_eq!((d.day, d.card, d.log.len()), (0, None, 0), "day one, no card");
        assert!(play.world.run.ended.is_none() && step(&mut play));
        assert_eq!(play.world.me().unwrap().health.hp, stage::hp(&play.world).1);
    }

    /// The block by its stairs, with real presses: up two storeys, the
    /// medicine, down the same two; a man downed on the way up is still
    /// down, the medicine put down halfway is led back to, and the street
    /// door stays shut without it.
    #[test]
    fn the_block_is_climbed_and_descended_through_the_same_storeys() {
        let carver = (0..).find(|s| {
            let days = campaign::journey(*s).days;
            days[2].scenario.place == "Carver Block" && days[..2].iter().all(|d| d.goal == Goal::Reach)
        });
        let mut play = play_seed(carver.unwrap());
        leave(&mut play);
        leave(&mut play);
        assert_eq!(days(&play).day, 2);
        press(&mut play, K::Enter);
        step(&mut play);
        let carried = kit(&play);
        // Two from the day before are still coming: part of the one answer.
        play.days.as_mut().unwrap().pursuit = 2;
        let downed = days(&play).stage.hostiles[0];
        play.world.people.get_mut(downed).unwrap().health.down = true;
        let ground_left = days(&play).stage.left(&play.world);
        // D3 revisit + reload: leave real bullet damage and blood splatter on storey 0.
        let floor0_at = play.world.me().unwrap().at;
        let ammo556 = play.world.content.items().filter_map(|(_, d)| d.ammo()).find(|a| a.cartridge == "5.56x45").unwrap().clone();
        let me0 = play.world.player.unwrap();
        let hurt = gunfight_sim::rounds::Hurt::of(&play.world.content, &ammo556, 700.0);
        play.world.rounds.push(gunfight_sim::rounds::Round {
            at: floor0_at.with_z(1.0),
            velocity: glam::Vec3::NEG_Z * 700.0,
            projectile: ammo556.projectile(),
            by: me0,
            age_s: 0.0,
            seed: 7,
            tracer: false,
            hurt,
            passed: vec![],
            cracked: false,
        });
        for _ in 0..4 {
            play.world.step();
        }
        gunfight_sim::body::health::splatter_wound(&mut play.world, floor0_at.with_z(1.0), glam::Vec3::X, 45.0);
        let blood_mat = play.world.content.materials.id("blood").unwrap();
        let floor0_still_voxels = play.world.physics.object(gunfight_sim::Owner::Still).map_or(0, |o| o.len());
        let floor0_blood_coats = play.world.physics.object(gunfight_sim::Owner::Still).map_or(0, |o| {
            o.coats().into_iter().filter(|(_, c)| c.laid.is_some_and(|(m, _)| m == blood_mat)).count()
        });
        assert!(floor0_blood_coats > 0, "D3: splatter must lay blood on floor 0 before climbing");
        stand_at(&mut play, To::Out);
        press(&mut play, K::KeyF);
        assert_eq!((days(&play).day, days(&play).floor), (2, 0), "shut without the medicine");
        for floor in [1, 2] {
            stand_at(&mut play, To::Up);
            press(&mut play, K::KeyF);
            assert_eq!(days(&play).floor, floor);
            assert_eq!(kit(&play), carried);
            assert!(step(&mut play), "storey {floor} plays");
        }
        reload(&mut play);
        let def = days(&play).stage.item.unwrap();
        let lead = days(&play).stage.lead(&play.world);
        assert!(lead.is_none(), "{lead:?}");
        let me = play.world.player.unwrap();
        let (insulin, _) = play.world.items.iter().find(|(_, i)| i.def == def).unwrap();
        items::put(&mut play.world.items, insulin, items::Place::Hands(me));
        assert!(days(&play).stage.met(&play.world));
        let with = kit(&play);
        // Upstairs with it, the answer is quoted by the rule that will count it,
        // and nobody has come on their own meanwhile.
        let mut quads = Vec::new();
        play.days_quads(&mut quads, &|p| p, SIZE);
        let hud: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
        let quote = stage::answer(Route::Garrison, days(&play).left(&play.world), 2);
        assert!(quote >= 2 && hud.join(" ").contains(&format!("UP TO {quote} AT THE STREET DOOR")), "{hud:?}");
        assert_eq!(days(&play).pursuit, 2);
        stand_at(&mut play, To::Down);
        press(&mut play, K::KeyF);
        assert_eq!((days(&play).floor, kit(&play) == with), (1, true));
        // Put down on the middle storey and left there.
        let me = play.world.player.unwrap();
        let at = play.world.me().unwrap().at;
        let (insulin, _) = play.world.items.iter().find(|(_, i)| i.def == def).unwrap();
        items::put(&mut play.world.items, insulin, items::Place::Ground(at));
        assert!(!days(&play).stage.met(&play.world));
        stand_at(&mut play, To::Down);
        press(&mut play, K::KeyF);
        assert_eq!(days(&play).floor, 0);
        assert_eq!(kit(&play), carried, "the medicine stayed upstairs");
        let lead = days(&play).stage.lead(&play.world);
        assert!(matches!(lead, Some(d) if d.to == To::Up), "{lead:?}");
        assert_eq!(days(&play).stage.left(&play.world), ground_left, "as it was left");
        assert!(!play.world.up(downed));
        let revisit_voxels = play.world.physics.object(gunfight_sim::Owner::Still).map_or(0, |o| o.len());
        let revisit_blood = play.world.physics.object(gunfight_sim::Owner::Still).map_or(0, |o| {
            o.coats().into_iter().filter(|(_, c)| c.laid.is_some_and(|(m, _)| m == blood_mat)).count()
        });
        assert_eq!(revisit_voxels, floor0_still_voxels, "D3: bullet damage must survive multi-storey revisit & reload");
        assert_eq!(revisit_blood, floor0_blood_coats, "D3: blood coats must survive multi-storey revisit & reload");
        stand_at(&mut play, To::Up);
        press(&mut play, K::KeyF);
        let lead = days(&play).stage.lead(&play.world);
        assert!(lead.is_none(), "it lies here: {lead:?}");
        let (insulin, _) = play
            .world
            .items
            .iter()
            .find(|(_, i)| i.def == def && matches!(i.place, items::Place::Ground(_)))
            .unwrap();
        let _ = me;
        let me = play.world.player.unwrap();
        items::put(&mut play.world.items, insulin, items::Place::Hands(me));
        stand_at(&mut play, To::Down);
        press(&mut play, K::KeyF);
        assert_eq!((days(&play).floor, kit(&play) == with), (0, true));
        assert!(days(&play).answered, "the block answered at the street door");
        let d = days(&play);
        assert_eq!(d.pursuit, 0, "those coming after were part of the answer");
        assert!(d.stage.followers <= 3, "one bounded answer: {}", d.stage.followers);
        assert!(days(&play).stage.left(&play.world) >= ground_left);
        let lead = days(&play).stage.lead(&play.world);
        assert!(matches!(lead, Some(d) if d.to == To::Out), "{lead:?}");
        stand_at(&mut play, To::Out);
        press(&mut play, K::KeyF);
        assert_eq!((days(&play).day, days(&play).card), (3, Some(Card::Day)));
        assert_eq!(kit(&play), with, "the medicine goes on with you");
    }

    #[test]
    fn the_title_and_its_other_games_are_one_key_from_a_journey() {
        let mut play = play(24);
        press(&mut play, K::KeyM);
        assert!(play.at_title() && !play.in_days());
        play.choose(Choice::Quick).unwrap();
        assert!(!play.in_days() && !play.at_title() && step(&mut play));
        play.title();
        play.choose(Choice::Days).unwrap();
        assert!(play.in_days() && play.carded() && !play.at_title());
        // From the pause page of a day under way, too.
        press(&mut play, K::Enter);
        step(&mut play);
        press(&mut play, K::Escape);
        press(&mut play, K::KeyM);
        assert!(play.at_title());
    }

    /// Every card on every picture, down to the smallest the interface is
    /// laid out on: nothing off the picture, and the foot (the order, the
    /// state, the keys) below everything else.
    #[test]
    fn cards_fit_the_smallest_picture() {
        let mut play = play(25);
        let long = "Seven were left standing at District offices, Ferrier Street. \
                    Three of them are coming after you.";
        for card in [Card::Day, Card::Won] {
            let d = play.days.as_mut().unwrap();
            d.card = Some(card);
            d.lines.insert(0, long.to_owned());
            d.lines.insert(0, "3 wounds closed overnight, undressed. It cost blood.".to_owned());
            d.log = (1..=10)
                .map(|number| Record {
                    number,
                    title: "The landing".into(),
                    place: "District offices, Ferrier Street".into(),
                    down: 11,
                    left: 12,
                    hp: 100.0,
                })
                .collect();
            for size in [[400u32, 240], [426, 240], [640, 360], [700, 420], [960, 540], [1280, 720], [1920, 1080]] {
                let mut quads = Vec::new();
                play.days_quads(&mut quads, &|p| p, size);
                // No line of words lies over another (a line and its own
                // shadow apart).
                let lines: Vec<&Quad> = quads.iter().filter(|q| q.text.is_some()).collect();
                for (i, a) in lines.iter().enumerate() {
                    for b in lines.iter().skip(i + 1).filter(|b| b.text != a.text) {
                        let apart = a.at.x + a.size.x <= b.at.x + 2.0
                            || b.at.x + b.size.x <= a.at.x + 2.0
                            || a.at.y + a.size.y <= b.at.y + 2.0
                            || b.at.y + b.size.y <= a.at.y + 2.0;
                        assert!(apart, "{card:?} {size:?}: {:?} over {:?}", a.text, b.text);
                    }
                }
                let [w, h] = size.map(|v| v as f32);
                // What must be read is written: the order, the state and the
                // keys on a day's card, the keys on the last.
                let written: String = quads
                    .iter()
                    .filter_map(|q| q.text.as_deref())
                    .collect::<Vec<_>>()
                    .join(" ");
                let needed: &[&str] = match card {
                    Card::Day => &["DAY 1", "REACH", "hp", "rounds", "ENTER", "title"],
                    Card::Won => &["OUT", "again", "new journey", "title", "quit"],
                };
                for word in needed {
                    assert!(written.contains(word), "{card:?} {size:?}: no {word:?} in {written:?}");
                }
                for q in &quads {
                    let inside = q.at.x >= 0.0
                        && q.at.y >= 0.0
                        && q.at.x + q.size.x <= w + 0.5
                        && q.at.y + q.size.y <= h + 0.5;
                    assert!(inside, "{card:?} {size:?}: {:?} {:?} off the picture", q.at, q.size);
                }
            }
        }
        // A practice says so in its head on the smallest picture, and no
        // statement of the middle is cut: whole, or not there.
        play.begin_days_from(25, 2, true).unwrap();
        for size in [[400u32, 240], [960, 540]] {
            let mut quads = Vec::new();
            play.days_quads(&mut quads, &|p| p, size);
            // Each line once (words are drawn with their shadow), in order.
            let mut written: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
            written.dedup();
            let written = written.join(" ");
            assert!(written.contains("PRACTICE"), "{size:?}: {written}");
            let d = days(&play);
            let brief = d.today().unwrap().brief.clone();
            for statement in [brief.as_str()].into_iter().chain(d.lines.iter().take(d.lines.len() - 1).map(String::as_str)) {
                let words: Vec<&str> = statement.split_whitespace().collect();
                let first = words[..3.min(words.len())].join(" ");
                let last = words[words.len().saturating_sub(3)..].join(" ");
                assert_eq!(
                    written.contains(&first),
                    written.contains(&last),
                    "{size:?}: cut short: {statement:?} in {written:?}"
                );
            }
        }
        for (text, wide) in [(long, 380.0), ("ENTER go   M title", 100.0), ("", 50.0)] {
            for line in wrap(text, 1.0, wide) {
                let one_word = !line.contains(' ');
                assert!(gunfight_draw::text_width(&line, GRID) <= wide || one_word, "{line}");
            }
            let joined = wrap(text, 1.0, wide).join(" ");
            assert_eq!(joined, text.split_whitespace().collect::<Vec<_>>().join(" "));
        }
        let rows = vec![(1.0, INK, long.to_owned())];
        let mut quads = Vec::new();
        let foot = card(&mut quads, [400.0, 240.0], [&rows, &rows, &rows], (1.0, false));
        assert!(foot >= 3.0 * GRID + tall(&wrapped(&rows, 400.0 - 8.0 * GRID)) - 0.5);
    }

    /// F belongs to what lies under the hand: at a way out with something
    /// to take, the press takes it and the day goes on; with nothing
    /// there, it leaves.
    #[test]
    fn what_lies_at_the_way_out_is_taken_before_leaving() {
        let mut play = play(26);
        press(&mut play, K::Enter);
        step(&mut play);
        let real = days(&play).stage.doors[0];
        let cache = days(&play).stage.caches[0];
        play.days.as_mut().unwrap().stage.doors[0].at = cache;
        stand_at(&mut play, To::Out);
        assert!(play.under_hand(), "something lies at this way out");
        assert_eq!(days(&play).stage.door(&play.world), Some((Door { at: cache, ..real }, true)));
        let me = play.world.player.unwrap();
        let lying = items::under_hand(&play.world, me).unwrap();
        let def = play.world.items.get(lying).unwrap().def;
        let had = kit(&play).iter().filter(|k| k.0 == def).count();
        // One real press, through the frame and the steps that follow it.
        let mut input = window::Input::default();
        input.press(B::Key(K::KeyF));
        play.frame(&mut input, SIZE).unwrap();
        play.step(&mut input, SIZE);
        input.release(B::Key(K::KeyF));
        input.seen();
        assert_eq!((days(&play).day, days(&play).card), (0, None), "the press was the item's");
        let taken = |play: &Play| kit(play).iter().filter(|k| k.0 == def).count() > had;
        for _ in 0..150 {
            if taken(&play) {
                break;
            }
            play.step(&mut input, SIZE);
        }
        assert!(taken(&play), "it is in the kit");
        // The same door, nothing under the hand now: the next press leaves,
        // and what was taken goes too.
        for _ in 0..4 {
            if !play.under_hand() {
                break;
            }
            input.press(B::Key(K::KeyF));
            play.frame(&mut input, SIZE).unwrap();
            play.step(&mut input, SIZE);
            input.release(B::Key(K::KeyF));
            input.seen();
            for _ in 0..90 {
                play.step(&mut input, SIZE);
            }
        }
        assert!(!play.under_hand(), "the place is picked clean");
        assert_eq!(days(&play).day, 0, "taking things left nobody anywhere");
        let with = kit(&play);
        press(&mut play, K::KeyF);
        assert_eq!(days(&play).day, 1);
        assert_eq!(kit(&play), with);
    }

    /// Those coming after keep the day's clock, not the storey's: time
    /// spent on other ground counts, and they come only once the day is
    /// forty seconds old and the survivor thirty metres from its start.
    #[test]
    fn pursuit_keeps_the_days_clock_across_ground() {
        let mut play = play(27);
        press(&mut play, K::Enter);
        step(&mut play);
        play.days.as_mut().unwrap().pursuit = 2;
        stand_at(&mut play, To::Out);
        for _ in 0..40 {
            step(&mut play);
        }
        assert_eq!(days(&play).pursuit, 2, "far enough, too soon");
        let before = days(&play).stage.hostiles.len();
        // Forty seconds of the day already played elsewhere.
        play.days.as_mut().unwrap().steps += 41 * u64::from(STEPS_PER_S);
        stand_at(&mut play, To::Out);
        for _ in 0..40 {
            step(&mut play);
        }
        let d = days(&play);
        assert_eq!(d.pursuit, 0, "they have caught up");
        assert_eq!(d.stage.hostiles.len(), before + d.stage.followers);
        assert!(d.stage.followers <= 2);
    }

    /// There is no hunger on a journey however long a day is played: a
    /// quarter of an hour on one ground says nothing of food or water.
    #[test]
    fn a_long_day_makes_nobody_hungry() {
        let mut play = play(44);
        press(&mut play, K::Enter);
        // The clock of the body alone, run on: its needs as they come due.
        for _ in 0..(STEPS_PER_S as usize * 60 * 15) {
            play.world.steps += 1;
            gunfight_sim::needs::step(&mut play.world);
        }
        assert!(gunfight_sim::needs::status(&play.world).is_empty(), "{:?}", gunfight_sim::needs::status(&play.world));
        press(&mut play, K::KeyL);
        assert!(!gunfight_sim::needs::sleeping(&play.world), "the sleep key slept through a day");
    }

    /// The wheel is no cover on a journey: zoomed right in, a hostile six
    /// metres off is still one the camera counts as shown, as it is at the
    /// opening view; zoomed out, the wider picture counts.
    #[test]
    fn zooming_in_hides_nobody_on_a_journey() {
        let mut play = play(28);
        press(&mut play, K::Enter);
        step(&mut play);
        let open = play.world.bots.shown.unwrap().half;
        let at = super::super::player_at(&play.world);
        play.camera.zoom(10.0);
        step(&mut play);
        assert_eq!(play.world.bots.shown.unwrap().half, open);
        assert!(gunfight_sim::bots::on_camera(&play.world, at + Vec2::new(6.0, 0.0)));
        play.camera.zoom(-20.0);
        step(&mut play);
        let wide = play.world.bots.shown.unwrap().half;
        assert!(wide.x >= open.x && wide.y >= open.y);
    }

    /// A practice says what it is from its first card to its last, and
    /// never that a journey was survived.
    #[test]
    fn a_practice_never_passes_for_a_journey() {
        let mut play = play(29);
        play.begin_days_from(open_road(29), 1, true).unwrap();
        assert!(days(&play).echo.iter().any(|l| l.starts_with("This day alone")));
        assert!(play.days_status().unwrap().contains("practice=1 day=2"));
        let said = |play: &Play| {
            let mut quads = Vec::new();
            play.days_quads(&mut quads, &|p| p, SIZE);
            let words: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
            words.join(" ")
        };
        assert!(said(&play).contains("PRACTICE, ONE DAY") && said(&play).contains("day-one kit"));
        // At a window's smallest roomy size the day's own line is told, and
        // what a practice is gives way to it.
        for size in [[960, 540], [1280, 720]] {
            let mut quads = Vec::new();
            play.days_quads(&mut quads, &|p| p, size);
            let mut rows: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
            rows.dedup();
            let card = rows.join(" ");
            let brief = days(&play).today().unwrap().brief.clone();
            let last = brief.rsplit(' ').next().unwrap();
            assert!(card.contains(last) && card.contains("PRACTICE"), "{size:?}: {brief:?} in {card:?}");
        }
        leave(&mut play);
        assert_eq!((days(&play).day, days(&play).card), (1, Some(Card::Won)), "it ends with its day");
        let end = said(&play);
        assert!(end.contains("PRACTICE OVER") && end.contains("Not a journey"), "{end}");
        assert!(!end.contains("took you") && !end.contains("OUT"), "{end}");
        // Again is the same practice, not a journey from the house.
        press(&mut play, K::KeyR);
        assert_eq!((days(&play).day, days(&play).practice), (1, Some(1)));
        // Day one can be practised too, and is still not a journey.
        play.begin_days_from(open_road(29), 0, true).unwrap();
        leave(&mut play);
        assert_eq!((days(&play).day, days(&play).card), (0, Some(Card::Won)));
        assert!(said(&play).contains("PRACTICE OVER"));
        play.begin_days(29, true).unwrap();
        assert!(play.days_status().unwrap().contains("practice=0 day=1"));
    }

    /// A journey opens on its briefing, never on the controls: Enter plays
    /// at once on a fresh start; F1 from the briefing shows the controls
    /// over a held world, Enter puts them away, and the briefing is still
    /// there to be begun.
    #[test]
    fn a_journey_opens_on_its_briefing_and_f1_shows_the_controls() {
        let mut play = play(30);
        assert_eq!(play.shown, None, "no page over the briefing");
        press(&mut play, K::F1);
        assert_eq!(play.shown, Some(super::super::Shown::Card));
        assert!(play.carded() && !step(&mut play), "nothing runs behind the controls");
        assert_eq!(play.world.steps, 0);
        press(&mut play, K::Enter);
        assert_eq!(play.shown, None);
        assert!(play.carded(), "the briefing was not skipped");
        press(&mut play, K::Enter);
        assert!(!play.carded() && step(&mut play));
        let fresh = Play::for_days(Arc::clone(&play.content), 30, (None, Route::Garrison), None).unwrap();
        assert!(fresh.shown.is_none() && fresh.carded() && fresh.in_days());
    }

    /// The gun fires on the first pull of a new day, however long the day
    /// before took: what is carried keeps no clock of the ground it left.
    #[test]
    fn the_gun_fires_on_the_first_pull_of_the_next_day() {
        let mut play = play(31);
        press(&mut play, K::Enter);
        let me = play.world.player.unwrap();
        let held = items::in_hands(&play.world.items, me).unwrap();
        // A long day, and a shot at its very end.
        play.world.steps += 20_000;
        play.world.items.get_mut(held).unwrap().ready_step = play.world.steps;
        step(&mut play);
        stand_at(&mut play, To::Out);
        press(&mut play, K::KeyF);
        press(&mut play, K::Enter);
        assert_eq!(days(&play).day, 1);
        let me = play.world.player.unwrap();
        let held = items::in_hands(&play.world.items, me).unwrap();
        let (ready, ..) = gunfight_sim::weapon::state(&play.world, held);
        if !ready {
            return; // A gun drawn empty or uncocked proves nothing here.
        }
        let mut input = window::Input::default();
        input.cursor = Some([900.0, 360.0]);
        let mut fired = false;
        for n in 0..60 {
            if n == 5 {
                input.press(B::Mouse(window::MouseButton::Left));
            }
            play.frame(&mut input, SIZE).unwrap();
            play.step(&mut input, SIZE);
            input.seen();
            fired |= play
                .world
                .events
                .iter()
                .any(|e| matches!(e, gunfight_sim::Event::Shot { by, .. } if *by == me));
        }
        assert!(fired, "the first pull of the day fired nothing");
    }

    /// An open wound is priced at the way out and billed on the next card:
    /// the same number both times, and the hit points really gone.
    #[test]
    fn the_night_says_its_price_before_and_after() {
        let mut play = play(32);
        press(&mut play, K::Enter);
        step(&mut play);
        let me = play.world.player.unwrap();
        let p = play.world.people.get_mut(me).unwrap();
        p.health.hp = 70.0;
        for _ in 0..2 {
            p.health.wounds.push(gunfight_sim::body::health::Wound {
                part: gunfight_sim::body::Part::ThighL,
                bleed_hp_s: 0.0,
                stopped: false,
            });
        }
        stand_at(&mut play, To::Out);
        let said = |play: &Play| {
            let mut quads = Vec::new();
            play.days_quads(&mut quads, &|p| p, SIZE);
            let words: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
            words.join(" ")
        };
        assert!(said(&play).contains("2 OPEN WOUNDS: -8 HP BY MORNING"), "{}", said(&play));
        press(&mut play, K::KeyF);
        assert_eq!(days(&play).day, 1);
        assert_eq!(play.world.me().unwrap().health.hp, 62.0);
        assert!(said(&play).contains("Two wounds went undressed overnight: 8 hp gone"), "{}", said(&play));
        // On the smallest picture the story may be dropped; the bill is not.
        let mut quads = Vec::new();
        play.days_quads(&mut quads, &|p| p, [400, 240]);
        let small: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
        assert!(small.join(" ").contains("(8 lost overnight)"), "{small:?}");
        assert!(said(&play).contains("62 of 100 hp (8 lost overnight)"));
    }

    /// The journey's controls page is whole on every picture: every row,
    /// with the keys as bound, inside the picture, down to the smallest and
    /// at a high interface scale; a click anywhere puts it away.
    #[test]
    fn the_controls_page_is_whole_on_every_picture() {
        let mut play = play(33);
        press(&mut play, K::F1);
        for size in [[400u32, 240], [426, 240], [640, 360], [960, 540], [1280, 720], [1920, 1080]] {
            let mut quads = Vec::new();
            let choices = play.days_controls(&mut quads, size);
            let [w, h] = size.map(|v| v as f32);
            for q in &quads {
                let inside = q.at.x >= 0.0 && q.at.y >= 0.0 && q.at.x + q.size.x <= w + 0.5 && q.at.y + q.size.y <= h + 0.5;
                assert!(inside, "{size:?}: {:?} {:?} off the picture", q.at, q.size);
            }
            let mut rows: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
            rows.dedup();
            let page = rows.join(" ");
            for said in ["CONTROLS", "move", "run", "creep", "aim", "fire", "reload", "chamber", "take", "kit",
                "guns", "dress a wound", "shove", "kick", "vault", "crouch", "lean", "pause", "back"]
            {
                assert!(page.contains(said), "{size:?}: no {said:?} in {page:?}");
            }
            assert!(!page.contains("..."), "{size:?}: a row was dropped: {page:?}");
            for action in [Action::Reload, Action::Interact, Action::Inventory, Action::Melee, Action::Pause] {
                assert!(page.contains(&shown(action)), "{size:?}: {action:?} not as bound");
            }
            assert_eq!(choices.len(), 1);
        }
        // Through the screen itself at three times the interface's size.
        play.prefs.scale = 3;
        let quads = play.quads([1280, 720]);
        assert!(quads.iter().all(|q| q.at.x >= 0.0 && q.at.x + q.size.x <= 1280.5 && q.at.y + q.size.y <= 720.5));
        let words: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
        assert!(words.join(" ").contains("pause") && !words.join(" ").contains("sleep"));
        // Enter and R stay fast: one press each way.
        press(&mut play, K::Enter);
        assert_eq!(play.shown, None);
        press(&mut play, K::Enter);
        assert!(!play.carded());
    }

    /// The briefing's picture is read from the journey and the ground:
    /// today's mark, a mark for each left standing behind, the arrival, the
    /// way on and what is asked for, all inside its box.
    #[test]
    fn the_briefings_picture_is_drawn_from_the_journey() {
        let mut play = play(34);
        leave(&mut play);
        let d = days(&play);
        let (at, size) = (vec2(600.0, 80.0), vec2(300.0, 360.0));
        let mut quads = Vec::new();
        illustrate(&mut quads, d, &play.world, at, size);
        for q in &quads {
            let inside = q.at.x >= at.x - 40.0 && q.at.x + q.size.x <= at.x + size.x + 0.5 && q.at.y >= at.y;
            assert!(inside && q.at.y + q.size.y <= at.y + size.y + 0.5, "{:?} {:?} outside its box", q.at, q.size);
        }
        let count = |c: [f32; 4]| quads.iter().filter(|q| q.colour == c && q.text.is_none()).count();
        let left = d.log[0].left;
        assert!(left >= 2);
        // Left standing on day one, and those of them coming after you today.
        let marks = if left > 6 {
            let number = left.to_string();
            assert!(quads.iter().any(|q| q.colour == RUST && q.text.as_ref() == Some(&number)));
            0
        } else {
            left
        };
        assert_eq!(count(RUST), marks + d.pursuit.min(3));
        // Nine left standing are written as nine, and the longest place name
        // stays in the narrowest box a card gives its picture (700 wide).
        let mut many = Vec::new();
        let d = play.days.as_mut().unwrap();
        d.log[0].left = 9;
        let narrow = vec2(700.0 * 0.3, 420.0 * 0.66);
        illustrate(&mut many, d, &play.world, vec2(420.0, 60.0), narrow);
        assert!(many.iter().any(|q| q.text.as_deref() == Some("9") && q.colour == RUST));
        let longest = "DISTRICT OFFICES, FERRIER STREET";
        for row in wrap(longest, 1.0, narrow.x) {
            assert!(gunfight_draw::text_width(&row, GRID) <= narrow.x, "{row}");
        }
        for q in many.iter().filter(|q| q.text.is_some()) {
            assert!(q.at.x + q.size.x <= 420.0 + narrow.x + 0.5, "{:?} runs out of the box", q.text);
        }
        let d = days(&play);
        assert!(count(crate::hud::RED) == 0 && count(BRASS) >= 2, "today's mark and the way on");
        let places: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
        let place = d.today().unwrap().scenario.place.to_uppercase();
        let drawn = places.join(" ");
        assert!(place.split_whitespace().all(|word| drawn.contains(word)), "{place} in {drawn}");
    }

    /// A journey has its own hour and weather. Reading the override is pure.
    /// Off a journey the world's weather is the picture's.
    #[test]
    fn a_day_is_shown_under_its_own_sky() {
        let mut play = play(35);
        let steps = play.world.steps;
        let sky = play.sky().expect("a journey has a sky");
        let today = days(&play).today().unwrap().sky(0);
        assert_eq!((sky.daylight, sky.cloud, sky.warmth, sky.green), (today.daylight, today.cloud, today.warmth, today.green));
        let own = gunfight_sim::calendar::weather(&play.world);
        assert_eq!((sky.rain, sky.snow), (own.rain, own.snow), "outdoors the weather falls as it does");
        assert_eq!(play.world.steps, steps);
        assert!(sky.fog > 0.0);
        let (seed, index) = a_day(|d| d.floors == 1 && d.sky(0).cloud >= 0.9);
        play.begin_days_from(seed, index, true).unwrap();
        assert!(play.sky().unwrap().rain > 0.0);
        let (seed, index) = a_day(|d| d.floors > 1);
        play.begin_days_from(seed, index, true).unwrap();
        let block = play.sky().unwrap();
        assert_eq!((block.rain, block.snow, block.fog), (0.0, 0.0, 0.0), "nothing falls indoors");
        let mut quads = Vec::new();
        play.days_quads(&mut quads, &|p| p, SIZE);
        let card: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
        let name = days(&play).today().unwrap().sky(0).name;
assert!(card.join(" ").contains(name), "the card names the hour: {card:?}");
        // On the smallest picture too: the hour is part of the head.
        let mut small = Vec::new();
        play.days_quads(&mut small, &|p| p, [400, 240]);
        let mut rows: Vec<&str> = small.iter().filter_map(|q| q.text.as_deref()).collect();
        rows.dedup();
        let last = name.split_whitespace().last().unwrap_or(name);
        assert!(rows.join(" ").contains(last), "400x240 drops the hour: {rows:?}");
        assert!(small.iter().all(|q| q.at.x + q.size.x <= 400.5 && q.at.y + q.size.y <= 240.5));
        play.title();
        assert!(play.sky().is_none());
    }

    /// The hardest small card: a later day with the longest place name
    /// under its sky, a night's bill, a consequence line and the rest key
    /// offered, on 400x240 and 426x240. Everything that must be read is
    /// there once, inside the picture, no line over another.
    #[test]
    fn the_fullest_card_fits_the_smallest_picture() {
        let (content_seed, index) = a_day(|d| d.scenario.place.starts_with("District offices"));
        let mut play = play_seed(content_seed);
        // Hurt, with a medkit, the morning after a costly night.
        let me = play.world.player.unwrap();
        let def = play.content.item_id("med.medkit").unwrap();
        let kit = play.world.items.insert(items::Item::new(def, items::Place::Hands(me)));
        if !items::stow(&play.content, &mut play.world.items, me, kit) {
            items::put(&mut play.world.items, kit, items::Place::Hands(me));
        }
        play.world.items.get_mut(kit).unwrap().left = 100.0;
        play.world.people.get_mut(me).unwrap().health.hp = 62.0;
        let state = condition(&play.world, 8.0);
        let d = play.days.as_mut().unwrap();
        d.day = index;
        d.night = 8.0;
        d.lines = vec![
            "11 were left standing at Number 2 pumping station. 3 of them are coming after you.".to_owned(),
            "2 wounds went undressed overnight: 8 hp gone. Dressed before leaving, it costs nothing.".to_owned(),
            state,
        ];
        let day = d.today().unwrap().clone();
        let sky = day.sky(0).name;
        for size in [[400u32, 240], [426, 240]] {
            let mut quads = Vec::new();
            play.days_quads(&mut quads, &|p| p, size);
            let [w, h] = size.map(|v| v as f32);
            let lines: Vec<&Quad> = quads.iter().filter(|q| q.text.is_some()).collect();
            for (i, a) in lines.iter().enumerate() {
                assert!(a.at.x >= 0.0 && a.at.y >= 0.0 && a.at.x + a.size.x <= w + 0.5 && a.at.y + a.size.y <= h + 0.5);
                for b in lines.iter().skip(i + 1).filter(|b| b.text != a.text) {
                    let apart = a.at.x + a.size.x <= b.at.x + 2.0
                        || b.at.x + b.size.x <= a.at.x + 2.0
                        || a.at.y + a.size.y <= b.at.y + 2.0
                        || b.at.y + b.size.y <= a.at.y + 2.0;
                    assert!(apart, "{size:?}: {:?} over {:?}", a.text, b.text);
                }
            }
            let mut rows: Vec<&str> = lines.iter().filter_map(|q| q.text.as_deref()).collect();
            rows.dedup();
            let card = rows.join(" ");
            let title = format!("DAY {} {}", day.number, day.scenario.title.to_uppercase());
            let last = sky.split_whitespace().last().unwrap_or(sky);
            for said in [title.as_str(), "Ferrier Street", last, "(8 lost overnight)", "62 of 100 hp", "loaded in hand",
                "rounds carried in all", "H rest", "ENTER go", "title"]
            {
                assert!(card.contains(said), "{size:?}: no {said:?} in {card:?}");
            }
            let order = day.order().to_uppercase();
            let first = order.split_whitespace().next().unwrap_or_default();
            assert!(card.contains(first), "{size:?}: the order is gone: {card:?}");
        }
    }

    /// The card names two numbers apart: what is loaded in the gun in hand,
    /// and every round carried anywhere. Rounds in a gun stowed in the bag
    /// raise only the second, and the status line's total is that same one.
    #[test]
    fn the_card_tells_loaded_from_carried() {
        let mut play = play(36);
        let me = play.world.player.unwrap();
        let held = items::in_hands(&play.world.items, me).unwrap();
        let (_, inside, magazine) = gunfight_sim::weapon::state(&play.world, held);
        let all = rounds(&play.world);
        let line = condition(&play.world, 0.0);
        assert!(line.contains(&format!("{} loaded in hand", inside + magazine)), "{line}");
        assert!(line.contains(&format!("{all} rounds carried in all")), "{line}");
        assert!(all >= inside + magazine);
        // A second gun of the same kind, loaded, lying wherever: carried in
        // all goes up, loaded in hand does not.
        let def = play.world.items.get(held).unwrap().def;
        let other = gunfight_sim::loadout::lay_armed(&mut play.world, me, def, 3).unwrap();
        let extra = play.world.items.get(other).unwrap().rounds.len()
            + items::fed(&play.world.items, other)
                .and_then(|m| play.world.items.get(m))
                .map_or(0, |m| m.rounds.len());
        if !items::stow(&play.content, &mut play.world.items, me, other) {
            items::put(&mut play.world.items, other, items::Place::Worn { person: me, on: items::Wear::Slung(2) });
        }
        let after = condition(&play.world, 0.0);
        assert!(after.contains(&format!("{} loaded in hand", inside + magazine)), "{after}");
        assert!(after.contains(&format!("{} rounds carried in all", all + extra)), "{after}");
        assert!(extra > 0 && play.days_status().unwrap().contains(&format!("rounds={}", all + extra)));
        // Empty-handed is said, not counted as nought.
        items::put(&mut play.world.items, held, items::Place::Ground(glam::Vec3::ZERO));
        assert!(condition(&play.world, 0.0).contains("no gun in hand"));
    }

    /// What a card says back is counted, never supposed: no line without
    /// its fact, every number the one that was observed, two lines at most.
    #[test]
    fn callbacks_say_only_what_was_counted() {
        // (Both lines a card may add, in the order it says them.)
        let callbacks = |seen: Seen, place: &str| -> Vec<String> {
            let (story, state) = super::callbacks(seen, place);
            story.into_iter().chain(state).collect()
        };
        let quiet = Seen {
            next: 5,
            asked: Goal::Clear,
            yesterday: (7, 0),
            journey: (15, 6),
            hp: 88.0,
            hands: Held::Gun(12),
            thing: None,
            pass: None,
            way: Way::Rail,
        };
        assert!(callbacks(quiet, "Corn Hall market").is_empty(), "nothing notable, nothing said");
        // What was fetched is named for what it is, and the road for where
        // this journey goes; with nothing carried nothing is claimed.
        let mut lines = std::collections::BTreeSet::new();
        for thing in Thing::ALL.into_iter().filter(|t| *t != Thing::Pass) {
            for way in Way::ALL {
                let said = callbacks(Seen { next: 4, asked: Goal::Recover, thing: Some(thing), way, ..quiet }, "x");
                assert_eq!(said.len(), 1);
                assert!(said[0].ends_with(&format!("with you. Seven days to {}.", way.name())), "{said:?}");
                assert!(lines.insert(said[0].clone()), "{said:?} twice");
            }
        }
        assert!(callbacks(Seen { next: 4, asked: Goal::Recover, ..quiet }, "Carver Block").is_empty());
        let jacket = Seen { asked: Goal::Recover, pass: Some(true), ..quiet };
        assert_eq!(callbacks(jacket, "x"), ["The pass is inside your jacket."]);
        let kit = Seen { pass: Some(false), ..jacket };
        assert_eq!(callbacks(kit, "x"), ["The pass is in your kit, stamped."]);
        assert!(callbacks(Seen { pass: None, ..jacket }, "x").is_empty(), "no pass seen, none claimed");
        let ghost = Seen { yesterday: (0, 9), ..quiet };
        assert_eq!(callbacks(ghost, "the drill yard"), ["You went through the drill yard without putting anyone down."]);
        let half = callbacks(Seen { next: 6, ..quiet }, "x");
        assert_eq!(half, ["Half way. 15 put down, six left standing behind you."]);
        let last = callbacks(Seen { next: 10, hp: 31.4, hands: Held::Gun(0), ..quiet }, "x");
        assert_eq!(last.len(), 2);
        assert!(last[0].contains("15 put down, six left standing") && last[1] == "You woke on 31 hp.");
        let dry = callbacks(Seen { hands: Held::Gun(0), ..quiet }, "x");
        assert_eq!(dry, ["The gun in your hands is empty."]);
        assert_eq!(callbacks(Seen { hands: Held::Nothing, ..quiet }, "x"), ["Your hands are empty."]);
        // Something that is not a gun in the hands is not empty hands.
        assert!(callbacks(Seen { hands: Held::Other, ..quiet }, "x").is_empty());
        let named = Seen { asked: Goal::Eliminate, yesterday: (3, 5), ..quiet };
        assert_eq!(callbacks(named, "Sedge farm"), ["One was asked for at Sedge farm. You put down three."]);
        // Through the screen: leaving day one with people standing and no
        // one put down says so on day two's card, with the place it was.
        let mut play = play(37);
        leave(&mut play);
        let d = days(&play);
        let (down, left) = (d.log[0].down, d.log[0].left);
        let said = d.lines.iter().any(|l| l.contains("without putting anyone down"));
        assert_eq!(said, down == 0 && left > 0, "{:?}", d.lines);
        assert!(d.lines.len() <= 5, "a card is not a page: {:?}", d.lines);
    }

    /// Two things a card once got wrong: hands holding something that is
    /// not a gun are not "empty", and a line about the morning's hit points
    /// stays true after a rest on that same card.
    #[test]
    fn a_card_does_not_contradict_the_hands_or_its_own_rest() {
        let mut play = play(38);
        press(&mut play, K::Enter);
        step(&mut play);
        let me = play.world.player.unwrap();
        // The gun slung, a medkit in the hands, 31 hp.
        let gun = items::in_hands(&play.world.items, me).unwrap();
        items::put(&mut play.world.items, gun, items::Place::Worn { person: me, on: items::Wear::Slung(2) });
        let def = play.content.item_id("med.medkit").unwrap();
        let kit = play.world.items.insert(items::Item::new(def, items::Place::Hands(me)));
        play.world.items.get_mut(kit).unwrap().left = 100.0;
        assert_eq!(Held::of(&play.world), Held::Other);
        play.world.people.get_mut(me).unwrap().health.hp = 31.0;
        stand_at(&mut play, To::Out);
        press(&mut play, K::KeyF);
        assert_eq!(days(&play).day, 1);
        let all = |play: &Play| {
            let d = days(play);
            d.lines.iter().chain(&d.echo).cloned().collect::<Vec<_>>().join(" | ")
        };
        let lines = all(&play);
        assert!(!lines.contains("hands are empty"), "{lines}");
        assert!(lines.contains("You woke on 31 hp.") && lines.contains("no gun in hand"), "{lines}");
        // Rest on the card: the state line moves, the morning's line stays
        // true, and nothing on the card says 31 is what you have now.
        press(&mut play, K::KeyH);
        assert_eq!(play.world.me().unwrap().health.hp, 61.0);
        let after = all(&play);
        assert!(after.contains("You woke on 31 hp.") && after.contains("61 of 100 hp"), "{after}");
        assert!(!after.contains("31 of 100 hp") && !after.contains("start the day"), "{after}");
        // Truly empty hands are said.
        let held = items::in_hands(&play.world.items, me).unwrap();
        items::put(&mut play.world.items, held, items::Place::Ground(glam::Vec3::ZERO));
        assert_eq!(Held::of(&play.world), Held::Nothing);
    }

    /// The road is chosen with one key on the first briefing and nowhere
    /// else. Choosing makes the same day on the same ground with fewer
    /// people; choosing back makes the journey as it is again; under way,
    /// on later cards, in a practice and after a death it cannot change;
    /// it is named on every card, in play, on the death page and at the
    /// end; the title begins the journey as it is.
    #[test]
    fn the_road_is_chosen_on_the_first_briefing_and_only_there() {
        let said = |play: &Play, size: [u32; 2]| {
            let mut quads = Vec::new();
            play.days_quads(&mut quads, &|p| p, size);
            let [w, h] = size.map(|v| v as f32);
            // A card is whole on its picture (the fight's own labels may run off it).
            let whole = quads.iter().all(|q| q.at.x >= 0.0 && q.at.x + q.size.x <= w + 0.5 && q.at.y + q.size.y <= h + 0.5);
            assert!(whole || !play.carded(), "{size:?}: a card runs off its picture");
            let mut rows: Vec<&str> = quads.iter().filter_map(|q| q.text.as_deref()).collect();
            rows.dedup();
            rows.join(" ")
        };
        // Changing the road must not replace the scenario with an ellipsis.
        for seed in [5, 16] {
            let mut start = play(seed);
            let story = days(&start).today().unwrap().brief.clone();
            for _ in 0..2 {
                for size in [[400, 240], [426, 240], [960, 540]] {
                    let card = said(&start, size);
                    assert!(card.contains(&story), "{size:?}: lost {story:?} in {card}");
                }
                press(&mut start, K::KeyC);
            }
        }
        let mut play = play(40);
        let whole = days(&play).stage.left(&play.world);
        let plan = days(&play).stage.plan.clone();
        assert!(play.days_status().unwrap().contains("route=garrison"));
        assert!(said(&play, SIZE).contains("C road: After the Column") && !said(&play, SIZE).contains("AFTER THE COLUMN"));
        // One press of Enter still begins the journey as it is.
        press(&mut play, K::KeyC);
        let d = days(&play);
        assert_eq!((d.route, d.day, d.card, play.world.steps), (Route::Column, 0, Some(Card::Day), 0));
        let thin = d.stage.left(&play.world);
        assert!(thin >= 2 && thin < whole.max(3), "{thin} of {whole}");
        assert_eq!(d.stage.plan, plan, "the same ground");
        assert!(play.days_status().unwrap().contains("route=column"));
        for size in [SIZE, [960, 540], [400, 240]] {
            let card = said(&play, size);
            assert!(card.contains("AFTER THE COLUMN") && card.contains("ENTER go"), "{size:?}: {card}");
            assert!(card.to_lowercase().contains("fewer guards"), "{size:?}: not explained: {card}");
            assert!(card.contains(&d.today().unwrap().brief), "{size:?}: lost the story: {card}");
            if size[0] < 960 {
                assert!(card.contains("C other road"), "{size:?}: {card}");
            }
        }
        press(&mut play, K::KeyC);
        assert_eq!((days(&play).route, days(&play).stage.left(&play.world)), (Route::Garrison, whole));
        press(&mut play, K::KeyC);
        press(&mut play, K::Enter);
        assert!(step(&mut play) && days(&play).route == Route::Column);
        // Under way the key is the fight's, and the road is named in play.
        press(&mut play, K::KeyC);
        assert_eq!((days(&play).route, days(&play).day, days(&play).stage.left(&play.world)), (Route::Column, 0, thin));
        assert!(said(&play, SIZE).contains("COLUMN  DAY 1/10"));
        let left = days(&play).left(&play.world);
        stand_at(&mut play, To::Out);
        press(&mut play, K::KeyF);
        let d = days(&play);
        assert_eq!((d.day, d.route, d.pursuit), (1, Route::Column, stage::pursuit(Route::Column, left)));
        assert!(d.pursuit <= 2);
        let later = said(&play, SIZE);
        assert!(later.contains("AFTER THE COLUMN") && !later.contains("C road"), "{later}");
        press(&mut play, K::KeyC);
        assert_eq!((days(&play).route, days(&play).day), (Route::Column, 1), "not on a later card");
        // A death and R: the same road, from the house.
        press(&mut play, K::Enter);
        step(&mut play);
        let me = play.world.player.unwrap();
        play.world.people.get_mut(me).unwrap().health.hp = -1.0;
        while step(&mut play) {}
        assert!(play.days_epitaph()[0].starts_with("After the Column, day 2 of 10"));
        press(&mut play, K::KeyR);
        let d = days(&play);
        assert_eq!((d.route, d.day, d.card), (Route::Column, 0, None));
        assert_eq!(d.stage.left(&play.world), thin, "replayed as it was chosen");
        // The end names it; the journey as it is does not borrow the name.
        play.days.as_mut().unwrap().card = Some(Card::Won);
        let end = said(&play, SIZE);
        assert!(end.contains(&format!("After the Column: {} took you.", days(&play).journey.way.name())) && end.contains("emptier road"), "{end}");
        assert!(said(&play, [400, 240]).contains("AFTER THE COLUMN"));
        // R on the end card is the same road again, from its first briefing;
        // so is another seed.
        press(&mut play, K::KeyR);
        let d = days(&play);
        assert_eq!((d.route, d.day, d.card), (Route::Column, 0, Some(Card::Day)));
        assert_eq!(d.stage.left(&play.world), thin);
        play.days.as_mut().unwrap().card = Some(Card::Won);
        press(&mut play, K::KeyN);
        assert_eq!((days(&play).route, days(&play).day), (Route::Column, 0));
        // A practice has no road to choose, and one on the emptier road
        // says so from its card to its end, at both sizes.
        play.begin_days_from(open_road(40), 0, true).unwrap();
        let before = days(&play).route;
        assert_eq!(before, Route::Column);
        press(&mut play, K::KeyC);
        assert_eq!(days(&play).route, before);
        assert!(!said(&play, SIZE).contains("C road") && said(&play, SIZE).contains("AFTER THE COLUMN"));
        leave(&mut play);
        assert_eq!(days(&play).card, Some(Card::Won));
        let over = said(&play, SIZE);
        assert!(over.contains("PRACTICE OVER") && over.contains("on the road After the Column"), "{over}");
        let small = said(&play, [400, 240]);
        assert!(small.contains("AFTER THE COLUMN") && small.contains("PRACTICE DAY 1"), "{small}");
        play.title();
        play.choose(Choice::Days).unwrap();
        let d = days(&play);
        assert_eq!((d.route, d.stage.left(&play.world)), (Route::Garrison, d.stage.left(&play.world)));
        assert!(play.days_status().unwrap().contains("route=garrison"));
    }

    /// In play every line at the top of the picture has rows of its own:
    /// the day's line, a passing notice however long, and what is asked
    /// never lie over one another, on any picture, on either road, with
    /// the way out's prompt showing too; the notice comes before the order.
    #[test]
    fn the_top_of_the_picture_gives_every_line_its_own_rows() {
        let notices = [
            "Carver Block  storey 1 of 3. 3 are at the street door.",
            "No room in the kit: the pass goes inside your jacket.",
            "Not yet. Eliminate the quartermaster.",
            "A notice far longer than any the journey writes today, to be sure that one written \
             tomorrow is wrapped onto rows of its own and never laid over the line beside it.",
        ];
        for column in [false, true] {
            let mut play = play(41);
            if column {
                press(&mut play, K::KeyC);
            }
            press(&mut play, K::Enter);
            step(&mut play);
            stand_at(&mut play, To::Out);
            let order = days(&play).today().unwrap().order().to_uppercase();
            for notice in notices {
                play.session.notice = Some((notice.to_owned(), play.world.steps + 600));
                for size in [[400u32, 240], [640, 360], [960, 540], [1280, 720], [1920, 1080]] {
                    let quads = play.quads(size);
                    let [w, h] = size.map(|v| v as f32);
                    // The lines of the top band and the prompt at the way out.
                    let lines: Vec<&Quad> = quads
                        .iter()
                        .filter(|q| q.text.is_some() && (q.at.y < h * 0.45))
                        .collect();
                    let said: Vec<&str> = lines.iter().filter_map(|q| q.text.as_deref()).collect();
                    let all = said.join(" ");
                    let first = notice.split_whitespace().next().unwrap_or_default();
                    assert!(all.contains(first), "{size:?}: the notice is gone: {all}");
                    // Whole, or cut short and saying so: never silently.
                    let ending = notice.split_whitespace().last().unwrap_or_default();
                    assert!(all.contains(ending) || all.contains(" ..."), "{size:?}: cut without a mark: {all}");
                    assert!(all.contains("DAY 1/10") && all.contains(&order), "{size:?}: {all}");
                    assert_eq!(all.contains("COLUMN"), column, "{size:?}: {all}");
                    assert!(all.contains("LEAVE"), "{size:?}: no prompt at the way out: {all}");
                    for (i, a) in lines.iter().enumerate() {
                        assert!(a.at.x >= 0.0 && a.at.x + a.size.x <= w + 0.5, "{size:?}: {:?} runs off", a.text);
                        for b in lines.iter().skip(i + 1).filter(|b| b.text != a.text) {
                            let apart = a.at.x + a.size.x <= b.at.x + 2.0
                                || b.at.x + b.size.x <= a.at.x + 2.0
                                || a.at.y + a.size.y <= b.at.y + 2.0
                                || b.at.y + b.size.y <= a.at.y + 2.0;
                            assert!(apart, "{size:?} column {column}: {:?} over {:?}", a.text, b.text);
                        }
                    }
                    // Lower down, the readout and the slots: on a narrow picture
                    // the slots are lifted clear of the readout, never across it.
                    let low: Vec<&Quad> = quads
                        .iter()
                        .filter(|q| q.at.y >= h * 0.45)
                        .filter(|q| q.text.as_deref().is_some_and(|t| !["KIT", "WAY OUT", "UP", "DOWN"].contains(&t)))
                        .collect();
                    for (i, a) in low.iter().enumerate() {
                        for b in low.iter().skip(i + 1).filter(|b| b.text != a.text) {
                            let apart = a.at.x + a.size.x <= b.at.x + 2.0
                                || b.at.x + b.size.x <= a.at.x + 2.0
                                || a.at.y + a.size.y <= b.at.y + 2.0
                                || b.at.y + b.size.y <= a.at.y + 2.0;
                            assert!(apart, "{size:?}: {:?} over {:?}", a.text, b.text);
                        }
                    }
                    // The notice is read before the order.
                    let y_of = |word: &str| {
                        lines.iter().find(|q| q.text.as_deref().is_some_and(|t| t.contains(word))).map(|q| q.at.y)
                    };
                    assert!(y_of(first) < y_of(&order), "{size:?}: the order comes first");
                }
            }
            // The longest is cut on the smallest picture, and marked.
            play.session.notice = Some((notices[3].to_owned(), play.world.steps + 600));
            let small = play.quads([400, 240]);
            let said: Vec<&str> = small.iter().filter_map(|q| q.text.as_deref()).collect();
            assert!(said.iter().any(|t| t.ends_with(" ...")) && !said.join(" ").contains("beside it."), "{said:?}");
            // Under the kit screen no notice is drawn at all.
            play.inventory.toggle();
            let kit = play.quads([400, 240]);
            assert!(!kit.iter().any(|q| q.text.as_deref().is_some_and(|t| t.starts_with("A notice far"))), "over the kit");
            play.inventory.toggle();
            // The order does not jump when a notice of one row comes or goes:
            // it is where it is with nothing said (words are drawn with their
            // shadow, so the upper of the two is the line).
            let order_y = |play: &mut Play| {
                let quads = play.quads([960, 540]);
                quads
                    .iter()
                    .filter(|q| q.text.as_deref().is_some_and(|t| t.contains(&order)))
                    .map(|q| q.at.y)
                    .fold(f32::MAX, f32::min)
            };
            play.session.notice = None;
            let quiet = order_y(&mut play);
            play.session.notice = Some(("Not yet.".to_owned(), play.world.steps + 600));
            assert_eq!(order_y(&mut play), quiet, "a one-row notice moved the order");
            play.session.notice = Some((notices[3].to_owned(), play.world.steps + 600));
            assert!(order_y(&mut play) >= quiet, "a notice never pushes the order up");
        }
    }

    /// The slots column is touched only where it would lie over the
    /// readout: every quick slot filled, on a wide but very low picture it
    /// is all there as it always was (nothing collides); on the smallest
    /// picture, where it does collide, what is drawn of it lies over no
    /// line of the readout.
    #[test]
    fn the_slots_column_is_touched_only_where_it_collides() {
        let mut play = play(42);
        press(&mut play, K::Enter);
        step(&mut play);
        let me = play.world.player.unwrap();
        let def = play.content.item_id("med.bandage").unwrap();
        let name = play.content.item(def).unwrap().short().to_uppercase();
        for slot in play.world.hands.of.get_mut(&me).unwrap().quick.iter_mut() {
            *slot = Some(def);
        }
        let filled = play.world.hands.get(me).unwrap().quick.len();
        let rows = |quads: &[Quad]| {
            let mut ys: Vec<i32> = quads
                .iter()
                .filter(|q| q.text.as_deref().is_some_and(|t| t.contains(&name) && t.as_bytes().first().is_some_and(u8::is_ascii_digit)))
                .map(|q| q.at.y.round() as i32 / 4)
                .collect();
            ys.sort_unstable();
            ys.dedup();
            ys.len()
        };
        for size in [[960u32, 240], [1280, 720], [1920, 300]] {
            assert!(rows(&play.quads(size)) >= filled, "{size:?}: slots went missing with nothing in their way");
        }
        let small = play.quads([400, 240]);
        let low: Vec<&Quad> = small
            .iter()
            .filter(|q| q.text.as_deref().is_some_and(|t| !["KIT", "WAY OUT", "UP", "DOWN"].contains(&t)))
            .filter(|q| q.at.y >= 240.0 * 0.4)
            .collect();
        for (i, a) in low.iter().enumerate() {
            for b in low.iter().skip(i + 1).filter(|b| b.text != a.text) {
                let apart = a.at.x + a.size.x <= b.at.x + 2.0
                    || b.at.x + b.size.x <= a.at.x + 2.0
                    || a.at.y + a.size.y <= b.at.y + 2.0
                    || b.at.y + b.size.y <= a.at.y + 2.0;
                assert!(apart, "400x240: {:?} over {:?}", a.text, b.text);
            }
        }
    }

    /// What a card says of those left behind agrees with itself in number
    /// and with the facts in tense: they are coming (not here yet), or may
    /// be waiting; a place inside a sentence is not shouted; counts are
    /// words to twelve.
    #[test]
    fn the_consequence_lines_are_plain_english() {
        let said = |left, pursuit, street| left_behind(left, pursuit, "the drill yard", street);
        let (open, down, up) = (None, Some("down"), Some("up"));
        assert_eq!(said(0, 0, open), "Nobody is left at the drill yard to follow.");
        assert_eq!(said(1, 1, open), "One was left standing at the drill yard. That one is coming after you.");
        assert_eq!(said(5, 1, open), "Five were left standing at the drill yard. One of them is coming after you.");
        assert_eq!(said(5, 2, open), "Five were left standing at the drill yard. Two of them are coming after you.");
        assert_eq!(said(2, 2, open), "Two were left standing at the drill yard. They are coming after you.");
        assert_eq!(said(14, 3, down), "14 were left standing at the drill yard. Up to three of them will be at the street door when you come down.");
        assert_eq!(said(3, 1, down), "Three were left standing at the drill yard. One of them may be at the street door when you come down.");
        assert_eq!(said(1, 1, up), "One was left standing at the drill yard. That one may be at the street door when you come up.");
        // Every pair the rules can produce: no "1 were", no "1 of them are",
        // no place name capitalised after "at".
        for route in [Route::Garrison, Route::Column] {
            for left in 0..16usize {
                for place in campaign::scenarios::POOLS.iter().flat_map(|p| p.iter()).map(|s| s.said) {
                    for street in [open, down, up] {
                        let line = left_behind(left, stage::pursuit(route, left), place, street);
                        for wrong in ["1 were", "One were", " 1 of them", "One of them are", "them is at", " at The ", "at Home,", "  "] {
                            assert!(!line.contains(wrong), "{wrong:?} in {line:?}");
                        }
                        // A sentence: begun with a capital, or with figures where
                        // the count is past twelve ("13 were left …"), and ended.
                        let begun = line.chars().next().is_some_and(|c| c.is_uppercase() || c.is_ascii_digit());
                        assert!(line.ends_with('.') && begun, "{line}");
                        assert_eq!(left > 12, line.starts_with(|c: char| c.is_ascii_digit()), "{line}");
                        assert_eq!(left == 0, line.starts_with("Nobody"), "{line}");
                    }
                }
            }
        }
        assert_eq!((count(1), count(12), count(13), count_cap(7)), ("one".into(), "twelve".into(), "13".into(), "Seven".to_owned()));
    }

    /// The clock a script reads is the clock the screen shows: whole
    /// seconds gone, never one ahead.
    #[test]
    fn the_status_clock_is_the_screens_clock() {
        let mut play = play(43);
        press(&mut play, K::Enter);
        for _ in 0..(STEPS_PER_S as usize * 3 / 2 + 5) {
            step(&mut play);
        }
        let shown = killed::clock(days(&play).clock_s(&play.world));
        assert_eq!(shown, "0:01");
        assert!(play.days_status().unwrap().contains(" clock=1 "), "{}", play.days_status().unwrap());
        let mut quads = Vec::new();
        play.days_quads(&mut quads, &|p| p, SIZE);
        assert!(quads.iter().any(|q| q.text.as_deref().is_some_and(|t| t.ends_with("0:01"))));
    }

    /// A site's mark on the plan is its kind of ground and nothing else:
    /// inside its own box at any size, in its theme's own values (never a
    /// marker's colour), the same every time, and unlike any other kind's.
    #[test]
    fn a_sites_mark_shows_its_kind_inside_its_box() {
        let themes = ["home", "office", "cqb", "market", "open", "warehouse", "compound", "yard", "causeway"];
        let mut seen = std::collections::BTreeSet::new();
        for theme in themes {
            for (at, size) in [(vec2(600.0, 200.0), vec2(120.0, 80.0)), (vec2(40.0, 40.0), vec2(46.0, 30.0)), (vec2(0.0, 0.0), vec2(300.0, 200.0))] {
                let mut quads = Vec::new();
                site_mark(&mut quads, at, size, theme);
                assert!(quads.len() >= 4, "{theme}: a flat box");
                for q in &quads {
                    let inside = q.at.x >= at.x - 0.5 && q.at.y >= at.y - 0.5;
                    assert!(inside && q.at.x + q.size.x <= at.x + size.x + 0.5 && q.at.y + q.size.y <= at.y + size.y + 0.5, "{theme} {size:?}: {:?} {:?}", q.at, q.size);
                    assert!(q.text.is_none() && ![crate::hud::RED, BRASS, INK, RUST].contains(&q.colour), "{theme}: a marker's colour");
                }
                let mut again = Vec::new();
                site_mark(&mut again, at, size, theme);
                assert_eq!(quads, again, "{theme}: not the same twice");
            }
            let mut quads = Vec::new();
            site_mark(&mut quads, Vec2::ZERO, vec2(120.0, 80.0), theme);
            let shape: Vec<String> = quads.iter().map(|q| format!("{:?}{:?}", q.at, q.size)).collect();
            assert!(seen.insert(shape.join(";")), "{theme} is drawn as another kind is");
        }
    }

    /// Genuine unaided ten-day playthroughs driven strictly through normal
    /// keyboard and mouse inputs (zero teleporting, zero enemy downing, zero
    /// timer skips). Exercises lean (After the Column), high-risk (Garrison +
    /// real-time F6 field posts + weapon wear/servicing), and seriously injured
    /// journeys across all 10 days including the Day 10 duel.
    struct UnaidedReport {
        label: &'static str,
        seed: u32,
        won: bool,
        days_reached: usize,
        ending: String,
        shots_fired: usize,
        posts_saved: usize,
        max_wear: u32,
        serviced: bool,
        rests_used: usize,
        dressings_done: usize,
        final_hp: f32,
        final_rounds: usize,
        carrying_injury_days: usize,
    }

    fn run_unaided_journey(
        label: &'static str,
        seed: u32,
        column: bool,
        seek_posts: bool,
        start_injured: bool,
        max_retries: usize,
    ) -> UnaidedReport {
        use gunfight_sim::{body::Part, bots::{self, Status}, tasks, weapon};
        use window::MouseButton;

        fn digit_key(slot: u8) -> K {
            match slot {
                4 => K::Digit4,
                5 => K::Digit5,
                6 => K::Digit6,
                7 => K::Digit7,
                8 => K::Digit8,
                9 => K::Digit9,
                _ => K::Digit0,
            }
        }
        {
            let mut play = play_seed(seed);
            play.sized(SIZE);
            if column {
                press(&mut play, K::KeyC);
            }
            let mut shots_fired = 0usize;
            let mut max_wear = 0u32;
            let mut serviced = false;
            let mut rests_used = 0usize;
            let mut dressings_done = 0usize;
            let mut carrying_injury_days = 0usize;
            let mut injured_applied = false;

            let mut day_idx = 0usize;
            let mut day_retries = 0usize;
            let mut day_save: Option<Vec<u8>> = None;
            let mut avoid_spot: Option<Vec2> = None;
            while day_idx < DAYS {
                if days(&play).card == Some(Card::Won) {
                    break;
                }
                assert_eq!((days(&play).day, days(&play).card), (day_idx, Some(Card::Day)), "{label} day {day_idx}");
                if day_retries == 0 {
                    // Use H rest on day card when genuinely hurt (preserve rest charges on injured runs).
                    let rest_avail = stage::rests(&play.world) > 0;
                    let needs_rest = stage::needs_rest(&play.world);
                    let rest_threshold = if start_injured { if day_idx >= 5 { 65.0 } else { 45.0 } } else { 75.0 };
                    if rest_avail && needs_rest && stage::hp(&play.world).0 < rest_threshold {
                        press(&mut play, K::KeyH);
                        rests_used += 1;
                    }
                    if day_idx > 0 && play.world.me().is_some_and(|p| p.health.legs()[0] > 0.0 || p.health.legs()[1] > 0.0 || p.health.lungs() > 0.0 || p.health.arms() > 0.0) {
                        carrying_injury_days += 1;
                    }
                    if max_retries > 0 {
                        let (header, worlds) = days(&play).archive(&play.world);
                        day_save = Some(store::pack_road(&header, worlds).unwrap());
                    }
                }
                press(&mut play, K::Enter);
                if !step(&mut play) {
                    break;
                }
                if start_injured && day_idx == 0 {
                    let _ = injured_applied;
                    injured_applied = true;
                    let me = play.world.player.unwrap();
                    // Apply a realistic combat leg + penetrating chest hit on Day 1
                    // using the production damage pipeline (no state cheats afterward).
                    let hit_leg = gunfight_sim::body::health::Hit {
                        by: None, part: Part::ThighL, damage: 34.0,
                        threat: gunfight_sim::content::people::Threat::Rifle, local_way: Vec2::X,
                    };
                    let hit_chest = gunfight_sim::body::health::Hit {
                        by: None, part: Part::Torso, damage: 36.0,
                        threat: gunfight_sim::content::people::Threat::Rifle, local_way: Vec2::Y,
                    };
                    let gear = std::mem::take(&mut play.world.items);
                    gunfight_sim::body::health::take(&mut play.world, me, hit_leg, Vec2::ZERO);
                    gunfight_sim::body::health::take(&mut play.world, me, hit_chest, Vec2::ZERO);
                    play.world.items = gear;
                }

                let mut nav = play.world.nav.clone();
                let mut last_floor = days(&play).floor;
                let mut aim_wp = Vec2::ZERO;
                let mut last_pos = play.world.me().unwrap().at.truncate();
                let mut stuck_ticks = 0u32;
                let mut patrol_idx = day_retries;
                let mut active_treat_key: Option<K> = None;
                let mut treat_input = window::Input::default();
                let mut was_bleeding = false;
                let mut day_done = false;
                let mut last_shot_tick = 0u32;
                let mut heard_threat: Option<(Vec2, u32)> = None;
                let mut skip_loot: std::collections::HashSet<gunfight_sim::ItemId> = std::collections::HashSet::new();
                let mut engaged_ticks = 0u32;

                for tick in 0..22000u32 {
                    if days(&play).day != day_idx || days(&play).card == Some(Card::Won) {
                        day_done = true;
                        break;
                    }
                    if play.ending.is_some() {
                        break;
                    }
                    if days(&play).floor != last_floor {
                        last_floor = days(&play).floor;
                        nav = play.world.nav.clone();
                        aim_wp = Vec2::ZERO;
                        patrol_idx = 0;
                    }
                    let me = play.world.player.unwrap();
                    let p = play.world.people.get(me).unwrap();
                    let at = p.at.truncate();
                    let bleeding = p.health.bleed_hp_s() > 0.0;
                    if was_bleeding && !bleeding {
                        dressings_done += 1;
                    }
                    was_bleeding = bleeding;

                    for ev in &play.world.events {
                        if let gunfight_sim::Event::Shot { by, at: shot_at, .. } = ev
                            && *by != me
                            && shot_at.truncate().distance(at) < 26.0
                        {
                            heard_threat = Some((shot_at.truncate(), tick));
                        }
                    }
                    if heard_threat.is_some_and(|(_, t)| tick.saturating_sub(t) > 180) {
                        heard_threat = None;
                    }

                    // Track weapon wear.
                    let held = items::in_hands(&play.world.items, me);
                    if let Some(gun) = held {
                        let w = play.world.items.get(gun).map_or(0, |i| i.wear);
                        max_wear = max_wear.max(w);
                    }

                    // Visible active enemies ON SCREEN ONLY (what a human player actually sees).
                    let view = play.view();
                    let visible_foe = days(&play).stage.hostiles.iter().copied()
                        .filter(|&h| bots::status(&play.world, h) == Status::Active && bots::player_sees(&play.world, h))
                        .filter_map(|h| {
                            let pos = play.world.people.get(h)?.at.truncate();
                            let px = crate::camera::on_picture(&view, pos, SIZE);
                            let on_screen = px.x >= 12.0 && px.x <= SIZE[0] as f32 - 12.0
                                && px.y >= 12.0 && px.y <= SIZE[1] as f32 - 12.0;
                            (on_screen && pos.distance(at) < 22.0).then_some((h, pos))
                        })
                        .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)));

                    let mut input = window::Input::default();

                    // Helper: is the held gun loaded, and do we have any gun with rounds?
                    let loaded = held.map_or(0, |g| {
                        let (_, ch, mag) = weapon::state(&play.world, g);
                        ch + mag
                    });
                    let busy = tasks::busy(&play.world, me);
                    let treat_key = tasks::treat::key_for(&play.world, me).map(digit_key);
                    let holding_post = matches!(days(&play).relief, Relief::Calling(_));

                    // 1. Self-care ONLY when genuinely safe (or critical & not steps from an open exit).
                    let near_open_exit = days(&play).stage.met(&play.world)
                        && days(&play).stage.lead(&play.world).is_some_and(|d| d.at.distance(at) < 16.0);
                    let safe_to_treat = visible_foe.is_none()
                        && heard_threat.is_none_or(|(t, age)| tick.saturating_sub(age) > 240 || t.distance(at) > 18.0);
                    let urgent_treat = bleeding && visible_foe.is_none() && (p.health.hp < 65.0 || p.health.bleed_hp_s() > 0.45);
                    let at_safe_exit = near_open_exit && bleeding && visible_foe.is_none();
                    let want_treat = !holding_post && (at_safe_exit || (!near_open_exit && ((bleeding && (safe_to_treat || urgent_treat))
                        || (!bleeding && safe_to_treat && p.health.needs_care().is_some()))));
                    let holding_usable_med = held.and_then(|id| {
                        let it = play.world.items.get(id)?;
                        let m = play.world.def(id)?.medical()?;
                        let useful = bleeding || (m.treatment == gunfight_sim::content::items::Treatment::Medkit && p.health.needs_care().is_some());
                        (it.left > 0.0 && useful).then_some(())
                    }).is_some();
                    let keep_holding = active_treat_key.filter(|_| holding_usable_med || busy);
                    if want_treat && let Some(k) = keep_holding.or(treat_key) {
                        if active_treat_key != Some(k) || (!holding_usable_med && !busy) {
                            treat_input = window::Input::default();
                            treat_input.press(B::Key(k));
                            active_treat_key = Some(k);
                        }
                        treat_input.cursor = Some([640.0, 360.0]);
                        play.frame(&mut treat_input, SIZE).unwrap();
                        let alive = play.step(&mut treat_input, SIZE);
                        treat_input.seen();
                        if !alive { break; }
                        continue;
                    } else if let Some(k) = active_treat_key.take() {
                        treat_input.release(B::Key(k));
                        input.release(B::Key(k));
                    }

                    // Count how many active foes are simultaneously visible on screen.
                    let visible_count = days(&play).stage.hostiles.iter().copied()
                        .filter(|&h| bots::status(&play.world, h) == Status::Active && bots::player_sees(&play.world, h))
                        .filter(|&h| play.world.people.get(h).is_some_and(|hp| hp.at.truncate().distance(at) < 20.0))
                        .count();

                    // 4. Optional field post (C3): on high-risk route, visit & defend in real time when nearby and safe.
                    let want_post = seek_posts && days(&play).rescued < 2 && days(&play).relief == Relief::Untouched
                        && days(&play).post().is_some()
                        && p.health.hp > 65.0 && rounds(&play.world) > 20
                        && days(&play).post().is_some_and(|pt| pt.distance(at) < 12.0 || days(&play).stage.left(&play.world) <= 8);
                    // On Garrison retry, delay initial advance slightly so patrol timing shifts legitimately.
                    if day_retries > 0 && tick < (day_retries as u32) * 45 && visible_foe.is_none() {
                        input.cursor = Some([640.0, 360.0]);
                        play.frame(&mut input, SIZE).unwrap();
                        if !play.step(&mut input, SIZE) { break; }
                        continue;
                    }

                    // 1.5. If standing directly on an open exit or needed stairs, dress open wounds first if safe, then press F!
                    let dress_before_exit = bleeding && visible_foe.is_none() && treat_key.is_some();
                    if !busy && !holding_post && !dress_before_exit && let Some((door, open)) = days(&play).stage.door(&play.world) {
                        let want_door = match door.to {
                            To::Out => open && !want_post,
                            _ => days(&play).stage.lead(&play.world).is_some_and(|l| l.to == door.to),
                        };
                        if want_door {
                            input.press(B::Key(K::KeyF));
                            input.cursor = Some([640.0, 360.0]);
                            play.frame(&mut input, SIZE).unwrap();
                            let alive = play.step(&mut input, SIZE);
                            if days(&play).day != day_idx || days(&play).card == Some(Card::Won) {
                                day_done = true;
                                break;
                            }
                            if !alive { break; }
                            continue;
                        }
                    }

                    // 2. Combat if an active foe is visible on screen (without stalling forever behind cover).
                    if let Some((_foe, foe_at)) = visible_foe {
                        heard_threat = Some((foe_at, tick));
                        engaged_ticks = engaged_ticks.saturating_add(1);
                        let dist = at.distance(foe_at);
                        let screen = crate::camera::on_picture(&view, foe_at, SIZE);
                        input.cursor = Some(screen.to_array());
                        let held_is_gun = held.and_then(|g| play.world.def(g)).is_some_and(|d| d.weapon().is_some());
                        // On met days when not defending a post, push through to exit/stairs when close, outnumbered, or far.
                        let push_exit = !holding_post && !want_post && days(&play).stage.met(&play.world)
                            && (dist > 8.5 || visible_count >= 2 || days(&play).stage.lead(&play.world).is_some_and(|d| d.at.distance(at) < 10.0));
                        let want_retreat = (loaded == 0 && rounds(&play.world) == 0)
                            || (loaded == 0 && busy)
                            || (p.health.hp < 65.0 && bleeding)
                            || (visible_count >= 2 && dist < 15.0);
                        let best_slot = play.world.hands.get(me).and_then(|h| {
                            [K::Digit1, K::Digit2, K::Digit3].into_iter().enumerate().filter_map(|(idx, key)| {
                                let id = (*h.weapons.get(idx)?)?;
                                let (_, ch, mag) = weapon::state(&play.world, id);
                                let loaded_n = ch + mag;
                                let def = play.world.def(id)?;
                                let power = if def.id.contains("titmouse") { 1 } else if def.id.contains("rook") { 2 } else { 4 };
                                (loaded_n > 0).then_some((power * 100 + loaded_n, id, key))
                            }).max_by_key(|(s, _, _)| *s)
                        });
                        if !held_is_gun && !busy {
                            let key = best_slot.map_or(K::Digit1, |(_, _, k)| k);
                            input.press(B::Key(key));
                        } else if loaded == 0 && !busy {
                            if let Some((_, best_id, best_key)) = best_slot && Some(best_id) != held {
                                input.press(B::Key(best_key));
                            } else {
                                input.press(B::Key(K::KeyR));
                            }
                        } else if !busy && !want_retreat && tick >= last_shot_tick + 2 {
                            // Angular window scales naturally with target distance (wider at point-blank).
                            let to_foe = (foe_at - at).normalize_or_zero();
                            let facing = Vec2::from_angle(p.facing);
                            let min_dot = if dist < 4.5 { 0.96 } else if dist < 9.0 { 0.99 } else { 0.996 };
                            if facing.dot(to_foe) > min_dot && p.intent.aim.distance(foe_at) < 1.8 {
                                input.press(B::Mouse(MouseButton::Left));
                                last_shot_tick = tick;
                            }
                        }
                        if !holding_post {
                            if push_exit {
                                if p.intent.stance == gunfight_sim::Stance::Crouch { input.press(B::Key(K::KeyC)); }
                                let to_exit = days(&play).stage.lead(&play.world).map_or(at - foe_at, |d| {
                                    let path = nav.whole_path(at, d.at).unwrap_or_default();
                                    path.iter().copied().find(|pt| at.distance(*pt) > 0.7).unwrap_or(d.at) - at
                                }).normalize_or_zero();
                                if to_exit.x.abs() > 0.25 { input.press(B::Key(if to_exit.x > 0.0 { K::KeyD } else { K::KeyA })); }
                                if to_exit.y.abs() > 0.25 { input.press(B::Key(if to_exit.y > 0.0 { K::KeyW } else { K::KeyS })); }
                                input.press(B::Key(K::ShiftLeft));
                            } else if want_retreat {
                                if p.intent.stance == gunfight_sim::Stance::Crouch {
                                    input.press(B::Key(K::KeyC));
                                }
                                let retreat_dir = nav.cover_near(at, foe_at, (10.0, 12.0, true), &[])
                                    .map(|c| (c.at - at).normalize_or_zero())
                                    .unwrap_or_else(|| (at - foe_at).normalize_or_zero());
                                if retreat_dir.x.abs() > 0.25 { input.press(B::Key(if retreat_dir.x > 0.0 { K::KeyD } else { K::KeyA })); }
                                if retreat_dir.y.abs() > 0.25 { input.press(B::Key(if retreat_dir.y > 0.0 { K::KeyW } else { K::KeyS })); }
                                input.press(B::Key(K::ShiftLeft));
                            } else if engaged_ticks > 90 && days(&play).stage.met(&play.world) {
                                // Objective already met and standoff dragging on: break contact toward exit!
                                if p.intent.stance == gunfight_sim::Stance::Crouch { input.press(B::Key(K::KeyC)); }
                                let to_exit = days(&play).stage.lead(&play.world).map_or(at - foe_at, |d| d.at - at).normalize_or_zero();
                                if to_exit.x.abs() > 0.25 { input.press(B::Key(if to_exit.x > 0.0 { K::KeyD } else { K::KeyA })); }
                                if to_exit.y.abs() > 0.25 { input.press(B::Key(if to_exit.y > 0.0 { K::KeyW } else { K::KeyS })); }
                                input.press(B::Key(K::ShiftLeft));
                            } else if dist < 5.0 {
                                // Backpedal away from close rushers while shooting!
                                if p.intent.stance == gunfight_sim::Stance::Crouch { input.press(B::Key(K::KeyC)); }
                                let away = (at - foe_at).normalize_or_zero();
                                if away.x.abs() > 0.25 { input.press(B::Key(if away.x > 0.0 { K::KeyD } else { K::KeyA })); }
                                if away.y.abs() > 0.25 { input.press(B::Key(if away.y > 0.0 { K::KeyW } else { K::KeyS })); }
                            } else {
                                // Step toward cover when taking fire or stalemate persists, else crouch when clear.
                                let to_foe = (foe_at - at).normalize_or_zero();
                                let just_hit = p.health.hit_at.is_some_and(|s| play.world.steps.saturating_sub(s) < 90);
                                if just_hit && let Some(cov) = nav.cover_near(at, foe_at, (6.0, 12.0, true), &[]) {
                                    if p.intent.stance == gunfight_sim::Stance::Crouch { input.press(B::Key(K::KeyC)); }
                                    let step_dir = (cov.at - at).normalize_or_zero();
                                    if step_dir.x.abs() > 0.25 { input.press(B::Key(if step_dir.x > 0.0 { K::KeyD } else { K::KeyA })); }
                                    if step_dir.y.abs() > 0.25 { input.press(B::Key(if step_dir.y > 0.0 { K::KeyW } else { K::KeyS })); }
                                } else if engaged_ticks > 60 && engaged_ticks % 60 < 30 {
                                    if p.intent.stance == gunfight_sim::Stance::Crouch { input.press(B::Key(K::KeyC)); }
                                    let flank = Vec2::new(-to_foe.y, to_foe.x) * if (engaged_ticks / 60).is_multiple_of(2) { 1.0 } else { -1.0 };
                                    if flank.x.abs() > 0.25 { input.press(B::Key(if flank.x > 0.0 { K::KeyD } else { K::KeyA })); }
                                    if flank.y.abs() > 0.25 { input.press(B::Key(if flank.y > 0.0 { K::KeyW } else { K::KeyS })); }
                                } else {
                                    let crouch_clear = dist > 5.0 && gunfight_sim::sight::clear(&play.world, ((at + to_foe * 1.1).extend(0.95), (foe_at - to_foe * 0.8).extend(1.15)), &[]);
                                    let toggle_crouch = (crouch_clear && p.intent.stance == gunfight_sim::Stance::Stand)
                                        || (!crouch_clear && p.intent.stance == gunfight_sim::Stance::Crouch);
                                    if toggle_crouch {
                                        input.press(B::Key(K::KeyC));
                                    }
                                }
                            }
                        }
                        let before_shots = play.world.events.iter().filter(|e| matches!(e, gunfight_sim::Event::Shot { by, .. } if *by == me)).count();
                        play.frame(&mut input, SIZE).unwrap();
                        let alive = play.step(&mut input, SIZE);
                        let after_shots = play.world.events.iter().filter(|e| matches!(e, gunfight_sim::Event::Shot { by, .. } if *by == me)).count();
                        if after_shots > before_shots { shots_fired += after_shots - before_shots; }
                        if !alive {
                            if days(&play).day != day_idx || days(&play).card == Some(Card::Won) { day_done = true; }
                            break;
                        }
                        continue;
                    } else {
                        engaged_ticks = 0;
                    }

                    // 3. Back toward cover while finishing a reload/service if threat is nearby.
                    if busy && !holding_post {
                        let look_at = heard_threat.map_or(at + Vec2::X * 4.0, |(t, _)| t);
                        input.cursor = Some(crate::camera::on_picture(&view, look_at, SIZE).to_array());
                        if let Some((threat_at, age)) = heard_threat && tick.saturating_sub(age) < 120 {
                            let retreat = nav.cover_near(at, threat_at, (8.0, 12.0, true), &[])
                                .map(|c| (c.at - at).normalize_or_zero())
                                .unwrap_or_else(|| (at - threat_at).normalize_or_zero());
                            if retreat.x.abs() > 0.25 { input.press(B::Key(if retreat.x > 0.0 { K::KeyD } else { K::KeyA })); }
                            if retreat.y.abs() > 0.25 { input.press(B::Key(if retreat.y > 0.0 { K::KeyW } else { K::KeyS })); }
                        }
                        play.frame(&mut input, SIZE).unwrap();
                        if !play.step(&mut input, SIZE) { break; }
                        continue;
                    }
                    if !holding_post && let Some(gun) = held {
                        let item = play.world.items.get(gun).unwrap();
                        let (_, ch, mag) = weapon::state(&play.world, gun);
                        if ch + mag == 0 && tick % 45 == 0 {
                            // Try reloading occasionally; if no matching ammo, switch to another loaded slot.
                            let alt = play.world.hands.get(me).and_then(|h| {
                                [K::Digit1, K::Digit2, K::Digit3].into_iter().enumerate().find_map(|(idx, key)| {
                                    let id = (*h.weapons.get(idx)?)?;
                                    if id == gun { return None; }
                                    let (_, c2, m2) = weapon::state(&play.world, id);
                                    (c2 + m2 > 0).then_some(key)
                                })
                            });
                            input.press(B::Key(alt.unwrap_or(K::KeyR)));
                        } else if !serviced && item.wear >= 12 && item.cocked && ch + mag > 0 && rounds(&play.world) > 6 && heard_threat.is_none() {
                            input.press(B::Key(K::KeyX));
                            serviced = true;
                        }
                    }
                    // If a hostile just fired nearby (< 12m), hold angle briefly to catch them rounding the corner.
                    if !holding_post && let Some((threat_at, t_tick)) = heard_threat
                        && tick.saturating_sub(t_tick) < 90 && threat_at.distance(at) < 12.0
                        && loaded > 0
                    {
                        input.cursor = Some(crate::camera::on_picture(&view, threat_at, SIZE).to_array());
                        play.frame(&mut input, SIZE).unwrap();
                        if !play.step(&mut input, SIZE) { break; }
                        continue;
                    }

                    // 4. Optional field post (C3): on high-risk route, visit & defend in real time!
                    // (computed above before combat)

                    if holding_post {
                        // Hold within 2m of post and watch around!
                        let angle = (tick as f32 * 0.08).sin_cos();
                        let look = at + Vec2::new(angle.1, angle.0) * 6.0;
                        input.cursor = Some(crate::camera::on_picture(&play.view(), look, SIZE).to_array());
                        if let Some(post_at) = days(&play).post() && at.distance(post_at) > 1.2 {
                            let h = (post_at - at).normalize_or_zero();
                            if h.x.abs() > 0.25 { input.press(B::Key(if h.x > 0.0 { K::KeyD } else { K::KeyA })); }
                            if h.y.abs() > 0.25 { input.press(B::Key(if h.y > 0.0 { K::KeyW } else { K::KeyS })); }
                        }
                        play.frame(&mut input, SIZE).unwrap();
                        if !play.step(&mut input, SIZE) { break; }
                        continue;
                    }

                    if want_post && days(&play).at_post(&play.world) && !busy {
                        input.press(B::Key(K::F6));
                        input.cursor = Some([640.0, 360.0]);
                        play.frame(&mut input, SIZE).unwrap();
                        if !play.step(&mut input, SIZE) { break; }
                        continue;
                    }

                    // Equip better loaded weapon in slots when quiet too.
                    let has_primary = play.world.hands.get(me).is_some_and(|h| {
                        h.weapons.iter().flatten().any(|&id| {
                            let (_, c, m) = weapon::state(&play.world, id);
                            (c + m > 0) && play.world.def(id).is_some_and(|d| !d.id.contains("titmouse") && !d.id.contains("rook"))
                        })
                    });
                    let over_obj = days(&play).stage.pick_up(&play.world).is_some_and(|(id, _)| {
                        play.world.items.get(id).is_some_and(|i| Some(i.def) == days(&play).stage.item)
                    });
                    let holding_good_loaded = held.is_some_and(|id| {
                        let (_, ch, mag) = weapon::state(&play.world, id);
                        ch + mag > 0 && play.world.def(id).is_some_and(|d| d.weapon().is_some() && !d.id.contains("titmouse") && !d.id.contains("rook"))
                    });
                    if !busy
                        && !over_obj
                        && !holding_good_loaded
                        && let Some(h) = play.world.hands.get(me)
                        && let Some((idx, _)) = h.weapons.iter().enumerate().find(|(_, w)| {
                            w.is_some_and(|id| Some(id) != held && play.world.def(id).is_some_and(|d| !d.id.contains("titmouse") && !d.id.contains("rook")) && {
                                let (_, ch, mag) = weapon::state(&play.world, id);
                                ch + mag > 0
                            })
                        })
                        && let Some(&key) = [K::Digit1, K::Digit2, K::Digit3].get(idx)
                    {
                        input.press(B::Key(key));
                        input.cursor = Some([640.0, 360.0]);
                        play.frame(&mut input, SIZE).unwrap();
                        if !play.step(&mut input, SIZE) { break; }
                        continue;
                    }

                    let worn_armor = travel::carried(&play.world, me)
                        .filter(|&id| play.world.def(id).is_some_and(|d| d.armor().is_some()))
                        .count();
                    let med_count = travel::carried(&play.world, me)
                        .filter(|&id| play.world.def(id).is_some_and(|d| d.medical().is_some()))
                        .count();

                    // 5. Aim at nearby Recover objective item so under_hand selects it, then pick up.
                    let near_obj = (days(&play).stage.goal == Goal::Recover && !days(&play).stage.met(&play.world))
                        .then(|| days(&play).stage.item_at.filter(|pt| at.distance(*pt) < 2.2))
                        .flatten();
                    if let Some(item_at) = near_obj && p.intent.aim.distance(item_at) > 0.35 {
                        let screen = crate::camera::on_picture(&view, item_at, SIZE);
                        input.cursor = Some(screen.to_array());
                        play.frame(&mut input, SIZE).unwrap();
                        if !play.step(&mut input, SIZE) { break; }
                        continue;
                    }
                    if let Some((item_id, pick)) = days(&play).stage.pick_up(&play.world) {
                        let is_obj = Some(play.world.items.get(item_id).unwrap().def) == days(&play).stage.item;
                        if is_obj && pick == stage::PickUp::NoRoom && held.is_some() && !busy {
                            // Try holstering first; if pack is full, toss held weapon free so hands can carry the objective.
                            let k = if tick % 8 < 4 { K::KeyH } else { K::KeyT };
                            input.press(B::Key(k));
                            input.cursor = Some([640.0, 360.0]);
                            play.frame(&mut input, SIZE).unwrap();
                            if !play.step(&mut input, SIZE) { break; }
                            continue;
                        }
                        let is_useful = play.world.def(item_id).is_some_and(|d| {
                            (med_count < 4 && d.medical().is_some())
                                || (rounds(&play.world) < 110 && (d.ammo().is_some() || d.magazine().is_some()))
                                || (worn_armor < 2 && d.armor().is_some())
                                || ((!has_primary || rounds(&play.world) < 35) && d.weapon().is_some())
                        });
                        if !is_obj && pick == stage::PickUp::NoRoom {
                            skip_loot.insert(item_id);
                        }
                        if (is_obj && pick != stage::PickUp::NoRoom) || (is_useful && pick == stage::PickUp::Take) {
                            input.press(B::Key(K::KeyF));
                            input.cursor = Some([640.0, 360.0]);
                            play.frame(&mut input, SIZE).unwrap();
                            if !play.step(&mut input, SIZE) { break; }
                            continue;
                        }
                    }

                    // 6. Take exit / stairs when ready.
                    if let Some((door, open)) = days(&play).stage.door(&play.world) {
                        let want_door = match door.to {
                            To::Out => open && !want_post,
                            _ => days(&play).stage.lead(&play.world).is_some_and(|l| l.to == door.to),
                        };
                        if want_door && !busy {
                            input.press(B::Key(K::KeyF));
                            input.cursor = Some([640.0, 360.0]);
                            play.frame(&mut input, SIZE).unwrap();
                            let alive = play.step(&mut input, SIZE);
                            if days(&play).day != day_idx || days(&play).card == Some(Card::Won) {
                                day_done = true;
                                break;
                            }
                            if !alive { break; }
                            continue;
                        }
                    }

                    // 7. Choose navigation goal from player-accessible objectives/exploration.
                    let stage = &days(&play).stage;
                    // Grab nearby reachable armory weapon/armor/meds if we can actually take them.
                    let need_loot = stuck_ticks < 3 && ((tick < 2400 && (!has_primary
                        || (column && day_idx == 0 && worn_armor < 2)))
                        || med_count == 0
                        || rounds(&play.world) < 25);
                    let loot_radius = if rounds(&play.world) < 20 || !has_primary || (day_idx == 0 && worn_armor < 2) { 26.0 } else { 11.0 };
                    let nearby_loot = need_loot.then(|| {
                        play.world.items.iter()
                            .filter_map(|(id, it)| match it.place {
                                items::Place::Ground(pos) => {
                                    let def = play.content.item(it.def)?;
                                    let good = (!has_primary && def.weapon().is_some() && !it.rounds.is_empty())
                                        || (worn_armor < 2 && def.armor().is_some())
                                        || (med_count < 2 && def.medical().is_some())
                                        || (rounds(&play.world) < 35 && (def.weapon().is_some() || def.magazine().is_some()) && !it.rounds.is_empty());
                                    let pt = pos.truncate();
                                    (good && !skip_loot.contains(&id) && pt.distance(at) < loot_radius && nav.cell(pt) == gunfight_sim::nav::Cell::Open).then_some(pt)
                                }
                                _ => None,
                            })
                            .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
                    }).flatten();
                    let goal = if let Some(loot_at) = nearby_loot {
                        loot_at
                    } else if want_post && let Some(post_at) = days(&play).post() {
                        post_at
                    } else if let Some(lead) = stage.lead(&play.world) {
                        lead.at
                    } else if stage.goal == Goal::Recover && let Some(item_at) = stage.item_at {
                        item_at
                    } else {
                        // Explore sites systematically (prioritizing target site on Eliminate, or active areas).
                        let mut waypoints: Vec<Vec2> = Vec::new();
                        if stage.goal == Goal::Eliminate && let Some(t) = stage.target
                            && bots::status(&play.world, t) == Status::Active
                            && let Some(tp) = play.world.people.get(t)
                        {
                            waypoints.push(tp.at.truncate());
                        } else {
                            for &h in &stage.hostiles {
                                if bots::status(&play.world, h) == Status::Active
                                    && let Some(hp) = play.world.people.get(h)
                                {
                                    waypoints.push(hp.at.truncate());
                                }
                            }
                            if day_retries % 2 == 1 { waypoints.reverse(); }
                            waypoints.extend(stage.plan.iter().map(|(b, _)| b.centre()));
                        }
                        if waypoints.is_empty() {
                            stage.doors.first().map_or(at, |d| d.at)
                        } else {
                            let target = waypoints[patrol_idx % waypoints.len()];
                            if at.distance(target) < 2.0 {
                                patrol_idx = patrol_idx.wrapping_add(1);
                            }
                            waypoints[patrol_idx % waypoints.len()]
                        }
                    };

                    if tick % 15 == 0 || at.distance(aim_wp) < 0.45 {
                        let path = if let Some(bad) = avoid_spot && bad.distance(goal) > 4.0 && day_retries % 2 == 1 {
                            match nav.route_flank(at, goal, bad, 24) {
                                gunfight_sim::nav::Routed::Way(w) if !w.is_empty() => w,
                                _ => nav.whole_path(at, goal).unwrap_or_default(),
                            }
                        } else {
                            nav.whole_path(at, goal).unwrap_or_default()
                        };
                        aim_wp = path.iter().copied().find(|pt| at.distance(*pt) > 0.7).unwrap_or(goal);
                    }
                    let heading = (aim_wp - at).normalize_or_zero();
                    let look_at = heard_threat.map_or(at + heading * 4.0, |(t, _)| t);
                    input.cursor = Some(crate::camera::on_picture(&play.view(), look_at, SIZE).to_array());
                    if heading.x.abs() > 0.28 { input.press(B::Key(if heading.x > 0.0 { K::KeyD } else { K::KeyA })); }
                    if heading.y.abs() > 0.28 { input.press(B::Key(if heading.y > 0.0 { K::KeyW } else { K::KeyS })); }
                    if p.intent.stance == gunfight_sim::Stance::Crouch {
                        input.press(B::Key(K::KeyC));
                    }
                    let in_building = days(&play).today().is_some_and(|d| d.floors > 1);
                    if !in_building && p.wind > 0.35 && p.health.legs()[0] < 0.65 && p.health.legs()[1] < 0.65 {
                        input.press(B::Key(K::ShiftLeft));
                    }
                    // Vault over low corridor cover along our path and open closed doors smoothly.
                    if nav.cell(at + heading * 0.6) == gunfight_sim::nav::Cell::Low && tick % 15 == 0 {
                        input.press(B::Key(K::Space));
                    }
                    let near_closed_door = play.world.doors.iter().any(|d| {
                        d.hinge.distance(at) < 1.8 && ((d.hinge - at).dot(heading) > 0.0 || last_pos.distance(at) < 0.5)
                    });
                    if near_closed_door && tick % 12 == 0 {
                        input.press(B::Key(K::KeyF));
                    }
                    if tick % 18 == 0 {
                        if last_pos.distance(at) < 0.35 {
                            stuck_ticks += 1;
                            let act_k = match stuck_ticks % 3 {
                                1 => K::KeyF,
                                2 => K::KeyB,
                                _ => K::Space,
                            };
                            input.press(B::Key(act_k));
                        } else {
                            stuck_ticks = 0;
                        }
                        last_pos = at;
                    }
                    if stuck_ticks >= 3 {
                        // Step laterally around a corridor barricade/corner.
                        let side = Vec2::new(-heading.y, heading.x) * if (stuck_ticks / 3).is_multiple_of(2) { 1.0 } else { -1.0 };
                        if side.x.abs() > 0.25 { input.press(B::Key(if side.x > 0.0 { K::KeyD } else { K::KeyA })); }
                        if side.y.abs() > 0.25 { input.press(B::Key(if side.y > 0.0 { K::KeyW } else { K::KeyS })); }
                    }
                    play.frame(&mut input, SIZE).unwrap();
                    if !play.step(&mut input, SIZE) {
                        if days(&play).day != day_idx || days(&play).card == Some(Card::Won) { day_done = true; }
                        break;
                    }
                }
                if !day_done {
                    if day_retries < max_retries && let Some(bytes) = &day_save {
                        avoid_spot = play.world.me().map(|p| p.at.truncate());
                        day_retries += 1;
                        play.resume_road(bytes).unwrap();
                        continue;
                    }
                    let st = &days(&play).stage;
                    let me_id = play.world.player.unwrap();
                    let p = play.world.people.get(me_id).unwrap();
                    let held_id = items::in_hands(&play.world.items, me_id);
                    let held_name = held_id.and_then(|id| play.world.def(id)).map_or("none", |d| d.id.as_str());
                    eprintln!("  [{label} seed={seed}] stopped d={} fl={} goal={:?} met={} left={} hp={:.1} bleed={:.2} held={held_name} at={:.1?} item_at={:?} lead={:?} pick={:?} end={:?}", days(&play).day + 1, days(&play).floor, st.goal, st.met(&play.world), st.left(&play.world), p.health.hp, p.health.bleed_hp_s(), p.at.truncate(), st.item_at, st.lead(&play.world), st.pick_up(&play.world), play.ending);
                    break;
                }
                day_idx += 1;
                day_retries = 0;
                avoid_spot = None;
            }
            let won = days(&play).card == Some(Card::Won);
            UnaidedReport {
                label,
                seed,
                won,
                days_reached: days(&play).day + 1,
                ending: days(&play).ending(&play.world),
                shots_fired,
                posts_saved: days(&play).rescued,
                max_wear,
                serviced,
                rests_used,
                dressings_done,
                final_hp: stage::hp(&play.world).0,
                final_rounds: rounds(&play.world),
                carrying_injury_days,
            }
        }
    }

    fn log_unaided(r: &UnaidedReport) {
        eprintln!(
            "UNAIDED {}: seed={} won={} days={}/10 hp={:.1} rounds={} shots={} posts={} wear={} serviced={} rests={} dressed={} inj_days={} ending={}",
            r.label, r.seed, r.won, r.days_reached, r.final_hp, r.final_rounds,
            r.shots_fired, r.posts_saved, r.max_wear, r.serviced, r.rests_used,
            r.dressings_done, r.carrying_injury_days, r.ending
        );
    }

    #[test]
    #[ignore = "unaided full ten-day playtest: lean column"]
    fn unaided_lean_column_journey() {
        let lean = run_unaided_journey("lean-column", 28, true, false, false, 6);
        log_unaided(&lean);
        assert!(lean.won && lean.serviced && lean.shots_fired > 30, "lean journey must win 10 days unaided");
    }

    #[test]
    #[ignore = "unaided full ten-day playtest: seriously injured column"]
    fn unaided_injured_column_journey() {
        let injured = run_unaided_journey("injured-column", 18, true, false, true, 6);
        log_unaided(&injured);
        assert!(
            injured.won && injured.carrying_injury_days >= 1 && injured.rests_used >= 1
                && injured.dressings_done >= 1 && injured.serviced,
            "injured journey must carry trauma across days, dress/rest, service weapon and win"
        );
    }

    #[test]
    #[ignore = "unaided full ten-day playtest: high-risk garrison with F6 field posts"]
    fn unaided_high_risk_garrison_journey() {
        let garrison = (77u32..=140)
            .map(|s| run_unaided_journey("high-risk-garrison", s, false, true, false, 4))
            .find(|r| r.won)
            .expect("high-risk Garrison journey must complete 10 days");
        log_unaided(&garrison);
        assert!(garrison.won && garrison.posts_saved >= 1 && garrison.serviced, "high-risk Garrison journey must win 10 days with real-time F6 post defense");
    }
}
