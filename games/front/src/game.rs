//! The game in its window: what the player does to a war, and when days pass.
//! Everything drawn is in [`crate::screen`].

use crate::bots::{Style, ideas};
use crate::layer::{FrontLayer, Shot};
use crate::sim::intel::OFFICERS;
use crate::sim::orders::Plan;
use crate::sim::peace::{Deal, Verdict};
use crate::sim::{DIALS, Field, GREAT, Kind, Land, NONE, Order, POWERS, Phase as Stage, Rules, Sim, Stroke, get};
use crate::sound::{Cue, Sound};
use crate::war::War;
use board::{Board, Cx, Event, Hand, Map, Now, Phase, Ui, shown};
use engine::geo::{Feed, lines::Line};
use std::sync::Arc;
use window::{KeyCode, MouseButton, data};
use work::{Budget, Later, par_map};

/// The powers' inks, as the screen shows them.
pub const INKS: [u32; POWERS] = [0x4f8fd0, 0x3fa58c, 0xd9a441, 0xc0523f, 0x8a7fb8, 0xa88a5e, 0x7f98a8, 0x9a7a6a];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Look,
    Attack,
    Hold,
    Yield,
    Rub,
    Border(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Staff,
    Home,
    Powers,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Seat(u8),
    Begin,
    Continue,
    Reseed,
    Quit,
    Pause,
    Speed(u8),
    Menu,
    Title,
    Save,
    Volume,
    Pick(Tool),
    Page(Page),
    Wider(i8),
    Later(i8),
    Commit,
    Drop,
    Halt(u32),
    GoTo(u16),
    Dial(usize),
    Ask(u8),
    Supply,
    Border(u8),
    AsItRuns(u8),
    Send,
    Answer(u8, bool),
    Next,
    Skip,
    Again,
    Moment(usize),
}

/// A stroke drawn and not yet ordered.
#[derive(Clone, Debug)]
pub struct Draft {
    pub stroke: Stroke,
    pub width: u8,
    /// Days until it starts; the staff's advice until the player says.
    pub wait: Option<u16>,
    pub plan: Result<Plan, String>,
}

impl Draft {
    pub fn days(&self) -> u16 {
        self.wait.unwrap_or_else(|| self.plan.as_ref().map_or(14, |p| (p.days + 1) as u16))
    }
}

/// A border drawn and not yet sent.
#[derive(Clone, Debug)]
pub struct Treaty {
    pub with: u8,
    pub stroke: Stroke,
    pub deal: Deal,
    pub verdict: Verdict,
}

/// What an officer's runs of the war came to.
#[derive(Clone, Debug)]
pub struct Forecast {
    pub officer: u8,
    /// The front in each run, as lines on the map.
    pub fronts: Vec<Vec<[(f32, f32); 2]>>,
    /// The city aimed at, and in how many runs it was taken.
    pub city: Option<usize>,
    pub taken: usize,
    pub runs: usize,
    /// Divisions lost by us and by the others, on the mean.
    pub cost: f32,
    pub toll: f32,
    pub due: u32,
}

pub const AHEAD: u32 = 45;
const RUNS: u64 = 8;

/// How often each officer called a city right.
#[derive(Clone, Copy, Debug, Default)]
pub struct Record {
    pub right: u32,
    pub of: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    War,
    Menu,
    End,
}

pub struct Front {
    pub screen: Screen,
    pub seat: u8,
    pub seed: u64,
    pub saved: Option<String>,
    land: Arc<Land>,
    /// The war, away while a day is reckoned.
    war: Option<Box<War>>,
    away: Option<Later<(Box<War>, Shot)>>,
    loading: Option<Later<Result<Box<War>, String>>>,
    /// Orders given while it was away.
    waiting: Vec<Order>,
    /// The war as last seen: what is drawn and planned on.
    pub sim: Arc<Sim>,
    pub me: u8,
    pub paused: bool,
    pub speed: u8,
    owed: f32,
    pub tool: Tool,
    pub page: Page,
    pub supply: bool,
    pub draft: Option<Draft>,
    /// What is being drawn just now.
    pub stroke: Stroke,
    pub treaty: Option<Treaty>,
    pub forecast: Option<Forecast>,
    asking: Option<Later<Forecast>>,
    pub records: [Record; 3],
    calls: Vec<(u8, usize, bool, u32)>,
    pub note: Option<(String, f64)>,
    pub banner: Option<(String, f64)>,
    told: usize,
    pub lesson: Option<usize>,
    pub hint: Option<Stroke>,
    moved: bool,
    pub width: u8,
    pub film: Reel,
    sound: Option<Sound>,
    pub muted: bool,
    /// The camera is to show all of Europe, for the film.
    refit: bool,
    fresh: Option<(Shot, f32)>,
    lines: Option<Arc<Vec<Line>>>,
    lined: u32,
    pub time: f64,
}

/// The ending's film.
#[derive(Clone, Debug, Default)]
pub struct Reel {
    pub at: f32,
    shown: usize,
    pub moments: Vec<(crate::sim::News, f32)>,
    pub frames: Vec<crate::war::Frame>,
}

/// Days a second at each speed.
pub const SPEEDS: [f32; 4] = [0.6, 1.5, 4.0, 10.0];

fn saves() -> Option<std::path::PathBuf> {
    data::data_dir("front").map(|d| d.join("war.json"))
}

impl Front {
    pub fn new(seed: u64) -> Result<Front, String> {
        let land = crate::ground::land()?;
        let sim = Arc::new(Sim::new(land.clone(), Arc::new(Rules::default()), seed));
        let saved = saves().and_then(|p| data::read(&p));
        let mut front = Front {
            screen: Screen::Title,
            seat: 0,
            seed,
            saved,
            land,
            war: None,
            away: None,
            loading: None,
            waiting: Vec::new(),
            sim,
            me: 0,
            paused: true,
            speed: 1,
            owed: 0.0,
            tool: Tool::Look,
            page: Page::Staff,
            supply: false,
            draft: None,
            stroke: Vec::new(),
            treaty: None,
            forecast: None,
            asking: None,
            records: [Record::default(); 3],
            calls: Vec::new(),
            note: None,
            banner: None,
            told: 0,
            lesson: None,
            hint: None,
            moved: false,
            width: 3,
            film: Reel::default(),
            sound: (!window::scripted()).then(|| Sound::new(seed)),
            muted: false,
            refit: false,
            fresh: None,
            lines: None,
            lined: u32::MAX,
            time: 0.0,
        };
        front.fresh = Some((Shot::of(&front.sim, None), 0.0));
        Ok(front)
    }

    pub fn loading(&self) -> bool {
        self.loading.is_some()
    }

    pub fn asking(&self) -> bool {
        self.asking.is_some()
    }

    fn cue(&self, cue: Cue) {
        if let Some(s) = &self.sound {
            s.play(cue);
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        self.note = Some((text.into(), self.time + 6.0));
    }

    fn begin(&mut self) {
        let styles = War::rivals(self.seed);
        let war = War::new(self.land.clone(), Rules::default(), self.seed, self.seat, styles);
        self.open(Box::new(war));
        self.lesson = Some(0);
    }

    /// Puts a war on the table, new or loaded.
    fn open(&mut self, war: Box<War>) {
        self.me = war.me;
        self.sim = Arc::new(war.sim().clone());
        self.told = self.sim.news.len();
        self.fresh = Some((Shot::of(&self.sim, Some(self.me)), 0.0));
        self.war = Some(war);
        self.away = None;
        self.waiting.clear();
        self.screen = Screen::War;
        self.paused = true;
        self.tool = Tool::Look;
        self.draft = None;
        self.treaty = None;
        self.forecast = None;
        self.asking = None;
        self.records = [Record::default(); 3];
        self.calls.clear();
        self.banner = None;
        self.lesson = None;
        self.hint = None;
        self.lined = u32::MAX;
    }

    fn save(&mut self) {
        self.settle();
        let Some(war) = &self.war else { return };
        if war.sim().over.is_some() {
            return;
        }
        let made = war.save().and_then(|text| {
            let path = saves().ok_or("there is no folder for saves")?;
            data::write_whole(&path, text.as_bytes()).map_err(|e| e.to_string())?;
            Ok(text)
        });
        match made {
            Ok(text) => self.saved = Some(text),
            Err(e) => self.say(format!("Not saved: {e}")),
        }
    }

    /// Waits for the day being reckoned.
    fn settle(&mut self) {
        if let Some((war, shot)) = self.away.take().and_then(Later::into_inner) {
            self.arrive(war, shot);
        }
    }

    fn come_back(&mut self) {
        if self.away.as_mut().is_some_and(|a| a.get().is_some()) {
            self.settle();
        }
    }

    fn arrive(&mut self, mut war: Box<War>, shot: Shot) {
        for o in std::mem::take(&mut self.waiting) {
            if let Err(e) = war.order(o) {
                self.note = Some((e, self.time + 6.0));
            }
        }
        self.sim = Arc::new(war.sim().clone());
        self.war = Some(war);
        self.fresh = Some((shot, 1.0 / get(&SPEEDS, self.speed)));
        self.news();
        self.judge();
        if self.sim.day.is_multiple_of(30) && !window::scripted() {
            self.save();
        }
        if self.sim.over.is_some() && self.screen == Screen::War {
            self.finish();
        }
    }

    /// Gives an order now, or as soon as the day is done.
    fn order(&mut self, order: Order) -> bool {
        let Some(war) = &mut self.war else {
            // Tried on a copy, so that a refusal is told at once.
            let mut trial = (*self.sim).clone();
            return match trial.order(self.me, &order) {
                Ok(()) => {
                    self.waiting.push(order);
                    self.sim = Arc::new(trial);
                    true
                }
                Err(e) => {
                    self.cue(Cue::Refuse);
                    self.say(e);
                    false
                }
            };
        };
        match war.order(order) {
            Ok(()) => {
                self.sim = Arc::new(war.sim().clone());
                true
            }
            Err(e) => {
                self.cue(Cue::Refuse);
                self.say(e);
                false
            }
        }
    }

    /// Tells what happened since last time.
    fn news(&mut self) {
        let sim = self.sim.clone();
        let mut loud = false;
        for n in sim.news.iter().skip(self.told) {
            let mine = n.who == self.me || n.whom == self.me;
            let great = matches!(n.kind, Kind::War | Kind::Peace | Kind::Fallen | Kind::End) || (mine && n.kind == Kind::City && n.size >= 2.0);
            if great {
                self.banner = Some((n.text.clone(), self.time + 5.0));
                loud = true;
            } else if mine && matches!(n.kind, Kind::City | Kind::Pocket | Kind::Spent | Kind::Refused) {
                self.cue(Cue::Wire);
            }
        }
        self.told = sim.news.len();
        if loud && let Some(s) = &mut self.sound {
            s.drum();
        }
        // An offer waits for no one: the clock stops for it once.
        if sim.offers.iter().any(|o| o.to == self.me && o.until == sim.day + 19) {
            // (A script cannot answer; it plays on.)
            self.paused |= !window::scripted();
            self.page = Page::Powers;
            self.cue(Cue::Wire);
        }
    }

    /// Holds the officers' forecasts against what came.
    fn judge(&mut self) {
        let (day, me, sim) = (self.sim.day, self.me, self.sim.clone());
        let records = &mut self.records;
        self.calls.retain(|(who, city, yes, due)| {
            let ours = sim.land.cities.get(*city).is_some_and(|c| sim.owner.at(usize::from(c.cell)) == me);
            // A city taken in time settles it at once.
            if day < *due && !ours {
                return true;
            }
            if let Some(r) = records.get_mut(usize::from(*who)) {
                r.of += 1;
                r.right += u32::from(ours == *yes);
            }
            false
        });
    }

    fn finish(&mut self) {
        self.screen = Screen::End;
        self.refit = true;
        self.paused = true;
        self.tool = Tool::Look;
        self.draft = None;
        self.forecast = None;
        self.lesson = None;
        if let Some(war) = &self.war {
            self.film = Reel { at: 0.0, shown: usize::MAX, moments: war.film.moments(&war.sim().news, 7), frames: war.film.frames.clone() };
        }
        if let Some(p) = saves().filter(|_| !window::scripted()) {
            // (A war that is over is no war to go back to.)
            let _ = std::fs::remove_file(p);
        }
        self.saved = None;
    }

    fn redraft(&mut self) {
        if let Some(d) = &mut self.draft {
            d.plan = self.sim.plan(self.me, &d.stroke, d.width);
        }
        self.forecast = None;
    }

    fn drawn(&mut self, path: &[(f64, f64)], phase: Phase) {
        let stroke: Stroke = path.iter().map(|(a, b)| (*a as f32, *b as f32)).collect();
        match phase {
            Phase::Dropped => self.stroke.clear(),
            Phase::Drawing => {
                if stroke.len() > self.stroke.len() + 6 && !self.muted {
                    self.cue(Cue::Pencil);
                }
                self.stroke = stroke;
                if self.tool == Tool::Attack {
                    let plan = self.sim.plan(self.me, &self.stroke, self.width);
                    self.draft = Some(Draft { stroke: self.stroke.clone(), width: self.width, wait: None, plan });
                    self.forecast = None;
                }
            }
            Phase::Done => {
                self.stroke.clear();
                self.cue(Cue::Pencil);
                match self.tool {
                    Tool::Attack => {
                        let plan = self.sim.plan(self.me, &stroke, self.width);
                        self.draft = Some(Draft { stroke, width: self.width, wait: None, plan });
                        self.forecast = None;
                        self.page = Page::Staff;
                        self.paused = true;
                    }
                    Tool::Hold => {
                        self.order(Order::Hold { path: stroke });
                    }
                    Tool::Yield => {
                        self.order(Order::Yield { path: stroke });
                    }
                    Tool::Rub => {
                        self.order(Order::Rub { path: stroke });
                    }
                    Tool::Border(q) => self.treat(q, stroke),
                    Tool::Look => {}
                }
            }
        }
    }

    fn treat(&mut self, with: u8, stroke: Stroke) {
        let deal = self.sim.deal(self.me, with, &stroke);
        let verdict = self.sim.verdict(with, self.me, &deal);
        self.treaty = Some(Treaty { with, stroke, deal, verdict });
        self.page = Page::Powers;
        self.paused = true;
    }

    fn act(&mut self, act: Act, cx: &mut Cx<'_>) {
        if !matches!(act, Act::Dial(_)) {
            self.cue(Cue::Click);
        }
        match act {
            Act::Seat(p) => {
                self.seat = p;
                let (lat, lon) = self.home(p);
                cx.fly(lat, lon, HOME_ZOOM - 0.55);
            }
            Act::Begin => {
                self.begin();
                self.look_at_front(cx);
            }
            Act::Continue => {
                if let Some(text) = self.saved.clone() {
                    let land = self.land.clone();
                    self.loading = Some(Later::new("load", move || War::load(land, &text).map(Box::new)));
                }
            }
            Act::Reseed => {
                self.seed = seed::next_seed(self.seed) % 100_000;
                self.sim = Arc::new(Sim::new(self.land.clone(), Arc::new(Rules::default()), self.seed));
                self.fresh = Some((Shot::of(&self.sim, None), 0.6));
            }
            Act::Quit => {
                if self.screen != Screen::Title {
                    self.save();
                }
                cx.quit();
            }
            Act::Pause => self.paused = !self.paused,
            Act::Speed(k) => {
                self.speed = k;
                self.paused = false;
            }
            Act::Menu => {
                self.screen = if self.screen == Screen::Menu { Screen::War } else { Screen::Menu };
                self.paused = true;
            }
            Act::Title => {
                self.save();
                self.screen = Screen::Title;
                self.war = None;
                self.fresh = Some((Shot::of(&self.sim, None), 0.6));
            }
            Act::Save => {
                self.save();
                self.say("Saved.");
            }
            Act::Volume => {
                self.muted = !self.muted;
                let v = if self.muted { 0.0 } else { 1.0 };
                if let Some(s) = &mut self.sound {
                    s.set_volume(v);
                }
            }
            Act::Pick(tool) => {
                self.tool = tool;
                if tool != Tool::Attack {
                    self.draft = None;
                    self.forecast = None;
                }
                if !matches!(tool, Tool::Border(_)) {
                    self.treaty = None;
                }
            }
            Act::Page(p) => self.page = p,
            Act::Wider(by) => {
                self.width = (self.width as i8 + by).clamp(2, 12) as u8;
                if let Some(d) = &mut self.draft {
                    d.width = self.width;
                }
                self.redraft();
            }
            Act::Later(by) => {
                if let Some(d) = &mut self.draft {
                    d.wait = Some((i32::from(d.days()) + i32::from(by)).clamp(1, 120) as u16);
                }
                self.forecast = None;
            }
            Act::Commit => self.commit(),
            Act::Drop => {
                self.draft = None;
                self.treaty = None;
                self.forecast = None;
                self.stroke.clear();
            }
            Act::Halt(op) => {
                self.order(Order::Halt { op });
            }
            Act::GoTo(cell) => {
                let (lat, lon) = self.land.latlon(usize::from(cell));
                cx.fly(f64::from(lat), f64::from(lon), HOME_ZOOM + 0.4);
            }
            Act::Dial(_) => {}
            Act::Ask(who) => self.ask(who),
            Act::Supply => self.supply = !self.supply,
            Act::Border(q) => {
                self.tool = Tool::Border(q);
                self.treaty = None;
                self.draft = None;
            }
            Act::AsItRuns(q) => self.treat(q, Vec::new()),
            Act::Send => {
                if let Some(t) = self.treaty.take()
                    && self.order(Order::Propose { to: t.with, border: t.stroke })
                {
                    self.cue(Cue::Stamp);
                    self.say(format!("The border goes to {}. They have twenty days.", get(&crate::sim::NAMES, t.with)));
                    self.tool = Tool::Look;
                }
            }
            Act::Answer(from, yes) => {
                if self.order(Order::Answer { from, yes }) {
                    self.cue(Cue::Stamp);
                }
            }
            Act::Next => self.lesson = self.lesson.map(|l| l + 1).filter(|l| *l < LESSONS),
            Act::Skip => {
                self.lesson = None;
                self.hint = None;
            }
            Act::Again => {
                self.film.at = 0.0;
            }
            Act::Moment(k) => {
                let day = self.film.moments.get(k).map_or(0, |m| m.0.day);
                self.film.at = self.film.frames.iter().position(|f| f.day + 12 >= day).unwrap_or(0) as f32;
            }
        }
    }

    fn commit(&mut self) {
        let Some(d) = self.draft.clone() else { return };
        let calls = self.forecast.clone();
        if self.order(Order::Attack { path: d.stroke.clone(), width: d.width, wait: d.days() }) {
            self.cue(Cue::Stamp);
            if let Some(f) = calls
                && let Some(city) = f.city
            {
                self.calls.push((f.officer, city, f.taken * 2 > f.runs, f.due));
            }
            self.draft = None;
            self.forecast = None;
            self.tool = Tool::Look;
        }
    }

    /// Sets an officer to run the war on from here, with the draft if there
    /// is one.
    fn ask(&mut self, who: u8) {
        if self.asking.is_some() {
            return;
        }
        let draft = self.draft.clone().filter(|d| d.plan.is_ok());
        if !self.order(Order::Ask { officer: who }) {
            return;
        }
        let (sim, me) = (self.sim.clone(), self.me);
        let run = move || forecast(&sim, me, who, draft.as_ref());
        if window::scripted() {
            self.forecast = Some(run());
        } else {
            self.asking = Some(Later::new("staff", run));
        }
    }

    pub fn home(&self, p: u8) -> (f64, f64) {
        let (lat, lon) = self.land.latlon(usize::from(get(&self.land.capitals, p)));
        (f64::from(lat), f64::from(lon))
    }

    /// The camera to the middle of our front.
    fn look_at_front(&mut self, cx: &mut Cx<'_>) {
        let (mut lat, mut lon, mut n) = (0.0, 0.0, 0.0);
        for i in (0..self.land.len()).filter(|i| self.sim.owner.at(*i) == self.me && self.sim.front.at(*i) == 0) {
            let (a, b) = self.land.latlon(i);
            (lat, lon, n) = (lat + f64::from(a), lon + f64::from(b), n + 1.0);
        }
        if n > 0.0 {
            cx.fly(lat / n, lon / n, HOME_ZOOM);
        }
    }

    fn day(&mut self) {
        let Some(mut war) = self.war.take() else { return };
        let work = move || {
            war.day();
            let shot = Shot::of(war.sim(), Some(war.me));
            (war, shot)
        };
        if window::scripted() {
            let (war, shot) = work();
            self.arrive(war, shot);
        } else {
            self.away = Some(Later::new("day", work));
        }
    }

    /// The lesson moves on when its thing is done.
    fn teach(&mut self) {
        let Some(step) = self.lesson else { return };
        let mine = |s: Stage| self.sim.ops.iter().any(|o| o.power == self.me && o.phase == s);
        let done = match step {
            0 => self.moved,
            1 => self.draft.as_ref().is_some_and(|d| d.plan.is_ok()) || mine(Stage::Gathering),
            2 => mine(Stage::Gathering) || mine(Stage::Rolling),
            3 => mine(Stage::Rolling),
            4 => self.supply,
            5 => self.sim.marks.iter().any(|m| m.power == self.me),
            6 => self.page == Page::Home,
            7 => self.page == Page::Powers,
            _ => false,
        };
        if done {
            self.lesson = Some(step + 1).filter(|l| *l < LESSONS);
        }
        // A stroke worth drawing, shown to be traced.
        if self.lesson == Some(1) && self.hint.is_none() {
            self.tool = Tool::Attack;
            self.hint = ideas(&self.sim, self.me, 3, 9.0, false)
                .into_iter()
                .max_by(|a, b| {
                    let s = |i: &crate::bots::Idea| i.points * i.odds.min(3.0) * i.manned.min(1.0) / (4.0 + i.depth);
                    s(a).total_cmp(&s(b))
                })
                .map(|i| i.stroke);
        }
        if self.lesson.is_none_or(|l| l > 2) {
            self.hint = None;
        }
    }
}

pub const LESSONS: usize = 9;
pub const HOME_ZOOM: f64 = 3.9;

/// Runs the war as `me` believes it to be, `RUNS` times over.
pub fn forecast(sim: &Sim, me: u8, who: u8, draft: Option<&Draft>) -> Forecast {
    let officer = get2(&OFFICERS, usize::from(who));
    let city = draft.and_then(|d| {
        let end = usize::from(*d.plan.as_ref().ok()?.path.last()?);
        let cities = sim.land.cities.iter().enumerate();
        cities
            .filter(|(_, c)| sim.owner.at(usize::from(c.cell)) != me)
            .map(|(k, c)| (k, sim.land.far(usize::from(c.cell), end)))
            .filter(|(_, d)| *d < 5.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(k, _)| k)
    });
    let seeds: Vec<u64> = (0..RUNS).map(|k| seed::mix(u64::from(sim.day), k * 8 + u64::from(who))).collect();
    let made = par_map(&seeds, &Budget::process(), |s| {
        let mut fork = sim.imagined(me, officer, *s);
        if let Some(d) = draft {
            let _ = fork.order(me, &Order::Attack { path: d.stroke.clone(), width: d.width, wait: d.days() });
        }
        let (own, all) = (lost(&fork, me), lost_all(&fork));
        for _ in 0..AHEAD {
            fork.tick();
        }
        let taken = city.and_then(|k| fork.land.cities.get(k)).is_some_and(|c| fork.owner.at(usize::from(c.cell)) == me);
        let cost = lost(&fork, me) - own;
        (outline(&fork, me), taken, cost, lost_all(&fork) - all - cost)
    });
    let made: Vec<_> = made.into_iter().flatten().collect();
    let n = made.len().max(1) as f32;
    Forecast {
        officer: who,
        city,
        taken: made.iter().filter(|m| m.1).count(),
        runs: made.len(),
        cost: made.iter().map(|m| m.2).sum::<f32>() / n,
        toll: made.iter().map(|m| m.3).sum::<f32>() / n,
        fronts: made.into_iter().map(|m| m.0).collect(),
        due: sim.day + AHEAD,
    }
}

fn get2(all: &[crate::sim::intel::Bias], i: usize) -> crate::sim::intel::Bias {
    let plain = crate::sim::intel::Bias { name: "", about: "", enemy: 1.0, struck: false };
    crate::sim::get2(all, i, plain)
}

fn lost(sim: &Sim, p: u8) -> f32 {
    sim.power(p).map_or(0.0, |w| w.lost)
}

fn lost_all(sim: &Sim) -> f32 {
    sim.powers.iter().map(|w| w.lost).sum::<f32>()
}

/// The edges between a power and those it is at war with, as short lines.
pub fn outline(sim: &Sim, me: u8) -> Vec<[(f32, f32); 2]> {
    let mut made = Vec::new();
    for i in (0..sim.land.len()).filter(|i| sim.owner.at(*i) == me && sim.front.at(*i) == 0) {
        let (a, b) = sim.land.latlon(i);
        for (d, j) in sim.land.near(i) {
            if d == 6 || !sim.at_war(me, sim.owner.at(j)) {
                continue;
            }
            let (c, e) = sim.land.latlon(j);
            // The side two cells share stands across the line between them.
            let (my, mx) = ((a + c) * 0.5, (b + e) * 0.5);
            let (dy, dx) = ((c - a) * 0.29, (e - b) * 0.29);
            let k = crate::sim::land::DLON / crate::sim::land::DLAT;
            made.push([(my - dx / k, mx + dy * k), (my + dx / k, mx - dy * k)]);
        }
    }
    made
}

/// The ways supply runs, as lines on the map: wide where much passes, dark
/// where little of what is needed comes through.
fn ways(sim: &Sim, me: u8) -> Vec<Line> {
    let mut made = Vec::new();
    for i in (0..sim.land.len()).filter(|i| sim.owner.at(*i) == me) {
        let (load, up) = (sim.load.at(i), sim.parent.at(i));
        if load < 1.2 || up == NONE || usize::from(up) == i {
            continue;
        }
        let (a, b) = (sim.land.latlon(usize::from(up)), sim.land.latlon(i));
        let fed = sim.supply.at(i).clamp(0.0, 1.0);
        let c = [1.6 * fed + 0.3, 0.95 * fed * fed + 0.05, 0.28 * fed + 0.1, 0.9];
        let mut line = Line::new(vec![[a.0, a.1, 0.0], [b.0, b.1, 0.0]], c, (0.8 + load.sqrt() * 0.75).min(6.0));
        line.dash_km = 60.0;
        line.flow_kmps = 45.0;
        made.push(line);
    }
    made
}

impl Board for Front {
    type Act = Act;

    fn layers(&mut self, map: &mut Map<'_>) -> Result<(), String> {
        let rivers: Vec<Line> = crate::ground::great_rivers()
            .map(|r| {
                let points = r.path.points().map(|(a, b)| [a as f32, b as f32, 0.0]).collect();
                Line::new(points, shown(0x3d6076, 0.75), 2.0 - 0.15 * r.rank.min(6) as f32)
            })
            .collect();
        let colours = INKS.map(|c| shown(c, 1.0));
        let layer = FrontLayer::new(map.gpu, map.geo(), map.shore.clone(), colours);
        map.add("front", 10, Box::new(layer));
        map.lines("great rivers", 5);
        self.lines = Some(Arc::new(rivers));
        map.lines("ways", 20);
        Ok(())
    }

    fn event(&mut self, event: Event<Act>, cx: &mut Cx<'_>) {
        match event {
            Event::Press(a) => self.act(a, cx),
            Event::Slide(Act::Dial(k), v) => {
                let Some(w) = self.sim.power(self.me) else { return };
                // The others give way in proportion.
                let mut dials = w.dials;
                let old = get(&dials, k);
                let rest = (1.0 - old).max(1e-3);
                let v = v.clamp(0.0, 0.9);
                for (i, d) in dials.iter_mut().enumerate() {
                    *d = if i == k { v } else { (*d + 1e-3) * (1.0 - v) / (rest + 1e-3 * (DIALS as f32 - 1.0)) };
                }
                self.order(Order::Dials(dials));
            }
            Event::Slide(..) => {}
            Event::Click { button: MouseButton::Right, .. } => {
                self.tool = Tool::Look;
                self.draft = None;
                self.treaty = None;
                self.forecast = None;
            }
            Event::Click { .. } => {}
            Event::Stroke { path, phase, .. } => self.drawn(&path, phase),
            Event::Key(key, _) => self.key(key, cx),
        }
    }

    fn frame(&mut self, cx: &mut Cx<'_>, dt: f32) {
        self.time = cx.time;
        if let Some(l) = self.lines.take() {
            cx.feed("great rivers", Feed::Lines(l));
        }
        if cx.input.wheel.iter().any(|w| *w != 0.0) {
            self.moved = true;
        }
        self.come_back();
        if self.loading.as_mut().is_some_and(|l| l.get().is_some()) {
            match self.loading.take().and_then(Later::into_inner) {
                Some(Ok(war)) => {
                    self.open(war);
                    self.look_at_front(cx);
                }
                Some(Err(e)) => self.say(e),
                None => {}
            }
        }
        if self.asking.as_mut().is_some_and(|l| l.get().is_some()) {
            self.forecast = self.asking.take().and_then(Later::into_inner);
        }
        if self.screen == Screen::War {
            self.teach();
            if !self.paused {
                self.owed = (self.owed + dt * get(&SPEEDS, self.speed)).min(1.5);
                if self.owed >= 1.0 && self.war.is_some() {
                    self.owed -= 1.0;
                    self.day();
                }
            }
        }
        if self.screen == Screen::End {
            if std::mem::take(&mut self.refit) {
                cx.fly(48.0, 21.5, 3.2);
            }
            self.play(dt);
        }
        *cx.hand = if self.tool == Tool::Look || self.screen != Screen::War { Hand::Pan } else { Hand::Draw };
        let supply = if self.supply && self.screen == Screen::War { 1.0 } else { 0.0 };
        let ending = self.screen == Screen::End;
        if let Some(l) = cx.layer::<FrontLayer>("front") {
            if let Some((shot, seconds)) = self.fresh.take() {
                l.show(shot, seconds);
            }
            l.supply += (supply - l.supply) * (dt * 6.0).min(1.0);
            l.viewer = self.me;
            l.armies = if ending { 0.0 } else { 1.0 };
        }
        cx.show("ways", supply > 0.0);
        if supply > 0.0 && self.lined != self.sim.day / 3 {
            self.lined = self.sim.day / 3;
            cx.feed("ways", Feed::Lines(Arc::new(ways(&self.sim, self.me))));
        }
        self.listen(cx, dt);
    }

    fn draw(&mut self, ui: &mut Ui<Act>, now: &Now) {
        crate::screen::draw(self, ui, now);
    }

    fn status(&self) -> String {
        format!(
            "screen={:?} day={} me={} ops={} standing={:.0} lesson={:?} tool={:?} draft={} note={:?}",
            self.screen,
            self.sim.day,
            self.me,
            self.sim.running(self.me),
            self.sim.standing(self.me),
            self.lesson,
            self.tool,
            self.draft.as_ref().map_or("none".into(), |d| match &d.plan {
                Ok(p) => format!("{} cells", p.path.len()),
                Err(e) => e.clone(),
            }),
            self.note.as_ref().map(|n| &n.0),
        )
    }
}

impl Front {
    fn key(&mut self, key: KeyCode, cx: &mut Cx<'_>) {
        if self.screen != Screen::War {
            match (self.screen, key) {
                (Screen::Menu, KeyCode::Escape) => self.act(Act::Menu, cx),
                (Screen::Title, KeyCode::Enter) => self.act(Act::Begin, cx),
                _ => {}
            }
            return;
        }
        let act = match key {
            KeyCode::Space => Act::Pause,
            KeyCode::Digit1 => Act::Pick(Tool::Look),
            KeyCode::Digit2 => Act::Pick(Tool::Attack),
            KeyCode::Digit3 => Act::Pick(Tool::Hold),
            KeyCode::Digit4 => Act::Pick(Tool::Yield),
            KeyCode::Digit5 => Act::Pick(Tool::Rub),
            KeyCode::Tab | KeyCode::Digit6 => Act::Supply,
            KeyCode::Equal | KeyCode::NumpadAdd => Act::Speed((self.speed + 1).min(SPEEDS.len() as u8 - 1)),
            KeyCode::Minus | KeyCode::NumpadSubtract => Act::Speed(self.speed.saturating_sub(1)),
            KeyCode::BracketLeft => Act::Wider(-1),
            KeyCode::BracketRight => Act::Wider(1),
            KeyCode::Enter if self.draft.is_some() => Act::Commit,
            KeyCode::Enter if self.treaty.is_some() => Act::Send,
            KeyCode::Escape if self.draft.is_some() || self.treaty.is_some() || self.forecast.is_some() => Act::Drop,
            KeyCode::Escape if self.tool != Tool::Look => Act::Pick(Tool::Look),
            KeyCode::Escape => Act::Menu,
            _ => return,
        };
        self.act(act, cx);
    }

    /// The film runs, slower where a moment is.
    fn play(&mut self, dt: f32) {
        let last = self.film.frames.len().saturating_sub(1) as f32;
        let day = self.film.frames.get(self.film.at as usize).map_or(0, |f| f.day);
        let near = self.film.moments.iter().any(|m| day + 2 >= m.0.day && day <= m.0.day + 16);
        self.film.at = (self.film.at + dt * if near { 3.5 } else { 11.0 }).min(last);
        let at = self.film.at as usize;
        if at != self.film.shown
            && let Some(f) = self.film.frames.get(at)
        {
            self.film.shown = at;
            let firm: Field<f32> = Field::new(self.land.len(), 1.0);
            self.fresh = Some((Shot::map(&self.land, &f.owner, &|i| firm.at(i), f.day), 0.1));
        }
    }

    fn listen(&mut self, cx: &mut Cx<'_>, dt: f32) {
        let Some(sound) = &mut self.sound else { return };
        let sim = &self.sim;
        let rolling = sim.ops.iter().filter(|o| o.phase == Stage::Rolling).count() as f32;
        let mine = sim.ops.iter().filter(|o| o.phase == Stage::Rolling && (o.power == self.me)).count() as f32;
        let heat = match self.screen {
            Screen::Title => 0.15,
            Screen::End => 0.5,
            _ => (0.12 + 0.09 * rolling + 0.12 * mine).min(0.95),
        };
        let mut near = 0.0f32;
        for o in sim.ops.iter().filter(|o| o.phase == Stage::Rolling) {
            let at = o.path.get(usize::from(o.tip)).map_or(0, |c| usize::from(*c));
            let (lat, lon) = sim.land.latlon(at);
            if let Some([x, y]) = cx.view.screen(cx.size, f64::from(lat), f64::from(lon), 0.0)
                && x > 0.0
                && y > 0.0
                && x < cx.size[0] as f32
                && y < cx.size[1] as f32
            {
                near += 0.35;
            }
        }
        sound.frame(heat, near.min(1.0), !self.paused && self.screen == Screen::War, dt);
    }

    /// Who holds the seats, for the title and the ending.
    pub fn commanders(&self) -> [Style; GREAT] {
        self.war.as_ref().map_or_else(|| War::rivals(self.seed), |w| w.styles)
    }
}
