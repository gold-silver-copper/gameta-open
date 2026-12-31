//! The game on the screen: a cable room, its chart, and its papers.
//!
//! Everything drawn comes from the player's [`Desk`], and at the very end from
//! the [`Reveal`](crate::sim::world::Reveal). The screen cannot ask for more.

mod chart;
mod ending;
mod panels;
mod teach;
#[cfg(test)]
mod tests;

use crate::sim::atlas::{Fleet, Kind, Medium, Place, Power, atlas};
use crate::sim::desk::{Desk, News};
use crate::sim::game::{Game, Save};
use crate::sim::orders::{Channel, Mark, Order, Page, Story};
use crate::sim::rules::{DAY, MAX_STRENGTH, Resolve, SEASON, SEASONS};
use crate::sound::{Cue, Mood, Sound};
use crate::{lanes, words};
use board::{Board, Cx, Event, Face, Map, Now, Setup, Style, Theme, Ui, rgba, shown};
use engine::geo::{Projection, Side};
use gpu::{Color, rgb};
use std::collections::VecDeque;
use std::path::PathBuf;
use window::{KeyCode, MouseButton};

/// A chart under a lamp: old paper, and the room dark round it.
pub const STYLE: Style = Style {
    back: 0x120c07,
    shore: 0xa9b8a4,
    shelf: 0x97aa9c,
    deep: 0x7b948d,
    lake: 0x97aa9c,
    low: 0xd9c79c,
    hill: 0xcbb17d,
    high: 0xa98556,
    snow: 0xe0d6bf,
    coast: 0x3e2c1c,
    vignette: 0.55,
    ..Style::PAPER
};

/// Brass and mahogany.
pub const THEME: Theme = Theme {
    face: Face::Serif,
    strong: Face::SerifBold,
    size: 16.0,
    radius: 3.0,
    panel: [rgba(0x2c1d12, 0.97), rgba(0x1e130b, 0.97)],
    edge: rgba(0x9b7a42, 0.75),
    text: rgb(0xf0e4c8),
    dim: rgb(0xb8a37c),
    accent: rgb(0xe0b050),
    on_accent: rgb(0x23150a),
    shadow: rgba(0x000000, 0.55),
};

pub const PAPER: Color = rgb(0xeddfbd);
pub const INK: Color = rgb(0x2a1c10);
pub const RED: Color = rgb(0x9c2a1c);

pub fn colour(p: Power) -> Color {
    rgb(match p {
        Power::Britain => 0xb02a3c,
        Power::France => 0x2c55b0,
        Power::Germany => 0x3b3b3b,
        Power::Russia => 0x1f7a4d,
    })
}

/// The same powers on dark wood.
pub fn bright(p: Power) -> Color {
    rgb(match p {
        Power::Britain => 0xe8606c,
        Power::France => 0x7aa2f0,
        Power::Germany => 0xc4c0b4,
        Power::Russia => 0x6cc894,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Own(Fleet),
    Rival(Fleet),
    Quarrel(u8),
    Port(Place),
    Wire(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Telegrams,
    Treasury,
    Secret,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Choose(Power),
    Begin,
    Continue,
    Title,
    Pause,
    Speed(usize),
    Tab(Tab),
    Pick(Pick),
    /// Close the notice and see what it is about.
    Look(Pick),
    Drop,
    // An order being written.
    To(Place),
    Quiet(bool),
    Way(Channel),
    Resolve(Resolve),
    NextFallback,
    Surprise,
    Send,
    // Telegrams.
    Read(u32),
    Ask(u32),
    Mark(u32, Mark),
    MarkCopies(u32, Mark),
    Filter,
    // Money.
    Give(Order),
    Alarm,
    // Stories.
    StoryFleet,
    StoryAt,
    StoryShips(i32),
    StoryBound,
    StorySham,
    StoryTell,
    // The rest.
    Close,
    Help,
    SkipLesson,
    Autopause,
    Mute,
    Globe,
    Save,
    Quit,
    Menu,
    Scrub,
    Moment(usize),
    Resume,
    Concede,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    Room,
    /// The first day of a new season: what happened, and the vote.
    Year,
    Ending,
}

/// An order on the desk, not yet sent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draft {
    pub fleet: Fleet,
    pub to: Option<Place>,
    pub quiet: bool,
    pub channel: Channel,
    pub page: Page,
}

/// A story on the desk, not yet told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tale {
    pub story: Story,
    pub sham: bool,
}

/// Something that stops the clock and wants to be read.
#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub head: String,
    pub text: String,
    pub pick: Option<Pick>,
}

/// What the year brought, kept for its last page.
#[derive(Clone, Debug, Default)]
pub struct Ledger {
    pub start: [i32; 4],
    pub lines: Vec<(String, String, i32)>,
}

pub const SPEEDS: [f32; 3] = [1.2, 3.0, 9.0];

pub struct App {
    pub screen: Screen,
    pub game: Option<Game>,
    pub me: Power,
    pub seed: u64,
    pub pick: Option<Pick>,
    pub tab: Tab,
    pub filter: bool,
    pub draft: Option<Draft>,
    pub tale: Option<Tale>,
    pub read: Option<u32>,
    pub paused: bool,
    pub speed: usize,
    pub autopause: bool,
    pub notices: VecDeque<Notice>,
    pub help: bool,
    pub menu: bool,
    pub note: Option<(String, f64)>,
    pub lesson: Option<teach::Lesson>,
    pub ledger: Ledger,
    pub ending: Option<ending::Ending>,
    pub time: f64,
    owed: f32,
    seen_news: usize,
    seen_reports: u32,
    warned: Vec<(u32, u8)>,
    season: u32,
    /// Letters that came in: from where, when on the wall clock.
    pub flashes: Vec<(Place, f64)>,
    pub sound: Option<Sound>,
    pub muted: bool,
    /// A place to glide to, if the papers cover it.
    bring: Option<(f64, f64)>,
}

impl App {
    pub fn new(seed: u64) -> App {
        App {
            screen: Screen::Title,
            game: None,
            me: Power::Britain,
            seed,
            pick: None,
            tab: Tab::Telegrams,
            filter: false,
            draft: None,
            tale: None,
            read: None,
            paused: true,
            speed: 1,
            autopause: true,
            notices: VecDeque::new(),
            help: false,
            menu: false,
            note: None,
            lesson: None,
            ledger: Ledger::default(),
            ending: None,
            time: 0.0,
            owed: 0.0,
            seen_news: 0,
            seen_reports: 0,
            warned: Vec::new(),
            season: 0,
            flashes: Vec::new(),
            sound: (!window::scripted()).then(|| Sound::new(seed)),
            muted: false,
            bring: None,
        }
    }

    pub fn desk(&self) -> Option<&Desk> {
        self.game.as_ref().map(Game::desk)
    }

    fn cue(&self, c: Cue) {
        if let Some(s) = &self.sound {
            s.cue(c);
        }
    }

    pub fn say(&mut self, s: impl Into<String>) {
        self.note = Some((s.into(), self.time + 5.0));
    }

    fn begin(&mut self) {
        let game = Game::new(self.seed, self.me);
        self.seat(game);
        self.lesson = Some(teach::Lesson::default());
    }

    /// Sit down to a campaign, new or saved.
    fn seat(&mut self, game: Game) {
        self.me = game.player();
        self.seed = game.seed();
        let d = game.desk();
        self.season = d.season;
        self.seen_news = d.news.len();
        self.seen_reports = d.reports.iter().map(|r| r.id).max().unwrap_or(0);
        self.ledger = Ledger {
            start: d.standing.0,
            lines: Vec::new(),
        };
        self.game = Some(game);
        self.screen = Screen::Room;
        self.paused = true;
        self.pick = None;
        self.draft = None;
        self.tale = None;
        self.read = None;
        self.notices.clear();
        self.warned.clear();
        self.lesson = None;
        self.ending = None;
        self.menu = false;
        self.owed = 0.0;
    }

    fn file() -> Option<PathBuf> {
        window::data::data_dir("lag").map(|d| d.join("campaign.json"))
    }

    pub fn saved() -> bool {
        App::file().is_some_and(|f| f.exists())
    }

    pub fn save(&mut self) -> bool {
        let (Some(g), Some(f)) = (&self.game, App::file()) else {
            return false;
        };
        let done = serde_json::to_vec(&g.save())
            .ok()
            .is_some_and(|b| window::data::write_whole(&f, &b).is_ok());
        self.say(if done {
            "Saved."
        } else {
            "The campaign could not be saved."
        });
        done
    }

    fn load(&mut self) {
        let game = App::file()
            .and_then(|f| window::data::read(&f))
            .and_then(|t| serde_json::from_str::<Save>(&t).ok())
            .and_then(|s| Game::load(&s));
        match game {
            Some(g) => {
                self.seat(g);
                self.say("The campaign goes on where you left it.");
            }
            None => self.say("There is no campaign that can be read."),
        }
    }

    // ------------------------------------------------------------------ time

    fn step(&mut self) {
        let Some(g) = &mut self.game else { return };
        g.tick();
        let over = g.over();
        self.listen();
        if over {
            if let Some(g) = &mut self.game {
                g.finish();
            }
            self.close_book();
            if let Some(f) = App::file() {
                // A finished campaign is not to be continued.
                let _ = std::fs::remove_file(f);
            }
            return;
        }
        let season = self.desk().map_or(0, |d| d.season);
        if season != self.season {
            self.season = season;
            self.screen = Screen::Year;
            self.paused = true;
            self.draft = None;
            self.notices.clear();
            self.warned.clear();
            self.pick = None;
            self.read = None;
            self.cue(Cue::Year);
            self.save();
            self.note = None;
        }
    }

    fn close_book(&mut self) {
        let Some(g) = &self.game else { return };
        if let Some(r) = g.reveal() {
            self.ending = Some(ending::Ending::new(g, r));
        }
        self.screen = Screen::Ending;
        self.notices.clear();
        self.lesson = None;
        self.pick = None;
        self.cue(Cue::End);
    }

    /// Reads what came in with the last tick.
    fn listen(&mut self) {
        let Some(g) = &self.game else { return };
        let d = g.desk();
        let me = d.me;
        let mut cues = Vec::new();
        let mut notices = Vec::new();
        let mut lines = Vec::new();
        let time = self.time;
        for n in d.news.iter().skip(self.seen_news) {
            self.flashes.push((n.from, time));
            let (head, text) = words::news(n);
            match n.news {
                News::Quarrel { quarrel } => {
                    cues.push(Cue::Bell);
                    let i = d.case(quarrel).map_or(0, |c| d.interest(c, me));
                    let text = format!("{text}. For us it is {}.", words::interest(i));
                    notices.push(notice(head, text, Some(Pick::Quarrel(quarrel))));
                }
                News::Settled {
                    quarrel,
                    outcome,
                    ours,
                } => {
                    lines.push((head.clone(), text.clone(), n.ours));
                    let guns = matches!(outcome, crate::sim::rules::Outcome::Battle { .. });
                    cues.push(if guns { Cue::Guns } else { Cue::Bell });
                    let gain = match n.ours {
                        0 => "Our standing is unchanged.".into(),
                        g => format!("Our standing: {g:+}."),
                    };
                    let old = words::age(n.sent, d.now);
                    let why = ours.as_ref().map(words::account).unwrap_or_default();
                    let text = format!("{text} {why} {gain} The news is {old}.");
                    notices.push(notice(head, text, Some(Pick::Quarrel(quarrel))));
                }
                News::War(a, b) if self.ledger.lines.iter().chain(&lines).all(|l| l.0 != head) => {
                    lines.push((head.clone(), text.clone(), 0));
                    if a == me || b == me {
                        cues.push(Cue::Guns);
                        notices.push(notice(head, text, None));
                    }
                }
                News::Taken { place, .. } | News::Repelled { place, .. } => {
                    cues.push(Cue::Guns);
                    lines.push((head.clone(), text.clone(), 0));
                    notices.push(notice(head, text, Some(Pick::Port(place))));
                }
                News::Fallen(p) if p != me => notices.push(notice(head, text, None)),
                News::Losses { fleet, .. } => {
                    cues.push(Cue::Guns);
                    notices.push(notice(head, text, Some(Pick::Own(fleet))));
                }
                News::Answer { report, .. } => {
                    cues.push(Cue::Bell);
                    let pick = d.report(report).map(|r| Pick::Rival(r.sight.fleet));
                    notices.push(notice(head, text, pick));
                }
                News::Own { .. } => cues.push(Cue::Key),
                News::Caught { .. } => {
                    cues.push(Cue::Bell);
                    lines.push((head, text, 0));
                }
                _ => cues.push(Cue::Key),
            }
        }
        self.seen_news = d.news.len();
        let last = self.seen_reports;
        for r in d.reports.iter().filter(|r| r.id > last) {
            self.flashes.push((r.from, time));
            cues.push(Cue::Key);
            self.seen_reports = self.seen_reports.max(r.id);
        }
        // The last day a word can still reach the man on the spot.
        for c in d.open_cases() {
            let place = Desk::case_place(c);
            for f in d
                .fleets
                .iter()
                .filter(|f| f.bound() == place && f.strength > 0)
            {
                let key = (d.season, c.quarrel);
                let slack = d.slack(f.fleet, c.deadline);
                if (0..DAY as i32 + 2).contains(&slack) && !self.warned.contains(&key) {
                    self.warned.push(key);
                    cues.push(Cue::Bell);
                    let text = format!(
                        "It is settled in {}, and a letter needs {} to reach the {}. After that he acts on the page he has: \u{201c}{}\u{201d}",
                        words::span(c.deadline - d.now),
                        words::span(
                            d.courier(f.fleet, false)
                                .map_or(0, |x| x.arrives.saturating_sub(d.now))
                        ),
                        words::fleet(f.fleet),
                        f.last_page().resolve.words(),
                    );
                    notices.push(notice(
                        format!("Last word to {}", words::port(place)),
                        text,
                        Some(Pick::Own(f.fleet)),
                    ));
                }
            }
        }
        self.flashes.retain(|f| time - f.1 < 1.6);
        self.ledger.lines.extend(lines);
        for c in cues.into_iter().take(3) {
            self.cue(c);
        }
        if self.autopause && !notices.is_empty() {
            self.paused = true;
        }
        self.notices.extend(notices);
        while self.notices.len() > 6 {
            self.notices.pop_front();
        }
    }

    // --------------------------------------------------------------- choices

    fn choose(&mut self, p: Pick) {
        self.pick = Some(p);
        self.read = None;
        if let Pick::Own(f) = p {
            self.write(f);
        } else {
            self.draft = None;
        }
    }

    /// Lay out a fresh order for a squadron.
    fn write(&mut self, f: Fleet) {
        let Some(o) = self.desk().and_then(|d| d.own(f)) else {
            return;
        };
        self.draft = Some(Draft {
            fleet: f,
            to: None,
            quiet: false,
            channel: Channel::Fastest,
            page: o.last_page(),
        });
    }

    fn give(&mut self, o: Order) -> bool {
        let done = self.game.as_mut().is_some_and(|g| g.order(o));
        self.cue(if done { Cue::Key } else { Cue::Dull });
        if !done {
            self.say("That cannot be done, or not paid for.");
        }
        done
    }

    fn send(&mut self) {
        let Some(d) = self.draft else { return };
        let order = match d.to {
            Some(to) => Order::Sail {
                fleet: d.fleet,
                to,
                quiet: d.quiet,
                page: d.page,
                channel: d.channel,
            },
            None => Order::Instruct {
                fleet: d.fleet,
                page: d.page,
                channel: d.channel,
            },
        };
        if self.give(order) {
            self.cue(Cue::Morse);
            let when = self
                .desk()
                .and_then(|k| k.own(d.fleet))
                .and_then(|o| o.pending.as_ref())
                .map_or(0, |p| p.expected - p.sent);
            self.say(format!(
                "Sent. It should reach him in {}.",
                words::span(when.max(1))
            ));
            self.write(d.fleet);
        }
    }

    fn port_clicked(&mut self, p: Place) {
        if let Some(d) = &mut self.draft
            && atlas().is_port(p)
        {
            d.to = if d.to == Some(p) { None } else { Some(p) };
            if d.to.is_none_or(|t| Some(t) == d.page.fallback) {
                d.page.fallback = None;
            }
            d.page.descend = false;
            self.cue(Cue::Key);
            return;
        }
        if self.tab == Tab::Secret
            && let Some(t) = &mut self.tale
            && atlas().is_port(p)
        {
            t.story.at = p;
            self.cue(Cue::Key);
            return;
        }
        self.choose(Pick::Port(p));
    }

    /// Places a story or a fallback can name: quarrels first, then stations.
    fn named(&self) -> Vec<Place> {
        let Some(d) = self.desk() else {
            return Vec::new();
        };
        let mut v: Vec<Place> = d.open_cases().map(Desk::case_place).collect();
        v.extend(d.stations());
        v.dedup();
        v
    }

    fn new_tale(&self) -> Option<Tale> {
        let d = self.desk()?;
        let f = d
            .fleets
            .iter()
            .filter(|f| f.strength > 0)
            .max_by_key(|f| f.strength)?;
        Some(Tale {
            story: Story {
                fleet: f.fleet,
                at: f.at,
                strength: (f.strength + 2).min(MAX_STRENGTH),
                bound: d.open_cases().map(Desk::case_place).next(),
            },
            sham: false,
        })
    }

    fn cycle<T: Copy + PartialEq>(list: &[T], now: Option<T>, none: bool) -> Option<T> {
        let i = now.and_then(|n| list.iter().position(|x| *x == n));
        match i {
            Some(i) if i + 1 < list.len() => list.get(i + 1).copied(),
            Some(_) if none => None,
            _ => list.first().copied(),
        }
    }

    fn act(&mut self, a: Act, cx: &mut Cx<'_>) {
        if let Some(l) = &mut self.lesson {
            l.saw(&a);
        }
        match a {
            Act::Choose(p) => {
                self.me = p;
                let (lat, lon) = lanes::spot(atlas().capital(p));
                cx.fly(lat - 12.0, lon, 0.4);
            }
            Act::Begin => {
                self.begin();
                cx.project(Projection::EqualEarth);
                cx.fly(8.0, 66.0, 0.3);
            }
            Act::Continue => {
                self.load();
                if self.game.is_some() {
                    cx.project(Projection::EqualEarth);
                    cx.fly(8.0, 66.0, 0.3);
                }
            }
            Act::Title => {
                if self.screen == Screen::Room {
                    self.save();
                }
                self.screen = Screen::Title;
                self.game = None;
                self.ending = None;
                self.menu = false;
                self.lesson = None;
                self.notices.clear();
                self.seed = seed::next_seed(self.seed);
                cx.project(Projection::Globe);
            }
            Act::Pause => {
                self.paused = !self.paused;
                if !self.paused {
                    self.notices.clear();
                }
            }
            Act::Speed(i) => {
                self.speed = i.min(SPEEDS.len() - 1);
                self.paused = false;
                self.notices.clear();
            }
            Act::Tab(t) => {
                self.tab = t;
                if t == Tab::Secret && self.tale.is_none() {
                    self.tale = self.new_tale();
                }
            }
            Act::Pick(Pick::Port(p)) => self.port_clicked(p),
            Act::Pick(p) => {
                // With an order open, a quarrel is a place to go.
                if let (Some(_), Pick::Quarrel(q)) = (self.draft, p)
                    && let Some(place) = atlas().quarrels.get(usize::from(q)).map(|q| q.place)
                {
                    self.port_clicked(place);
                } else {
                    self.choose(p);
                }
                self.cue(Cue::Key);
            }
            Act::Look(p) => {
                self.notices.pop_front();
                self.choose(p);
                let at = match p {
                    Pick::Quarrel(q) => atlas().quarrels.get(usize::from(q)).map(|q| q.place),
                    Pick::Own(f) => self
                        .desk()
                        .and_then(|d| d.own(f))
                        .map(crate::sim::desk::OwnFleet::bound),
                    Pick::Rival(f) => self.desk().and_then(|d| d.belief(f)).map(|b| b.at),
                    Pick::Port(p) => Some(p),
                    Pick::Wire(_) => None,
                };
                self.bring = at.map(lanes::spot);
            }
            Act::Drop => {
                self.pick = None;
                self.draft = None;
                self.read = None;
            }
            Act::To(p) => {
                if let Some(d) = &mut self.draft {
                    d.to = Some(p);
                    d.page.descend = false;
                }
            }
            Act::Quiet(q) => {
                if let Some(d) = &mut self.draft {
                    d.quiet = q;
                }
            }
            Act::Way(c) => {
                if let Some(d) = &mut self.draft {
                    d.channel = c;
                }
            }
            Act::Resolve(r) => {
                if let Some(d) = &mut self.draft {
                    d.page.resolve = r;
                }
            }
            Act::NextFallback => {
                let list = self.named();
                if let Some(d) = &mut self.draft {
                    let list: Vec<Place> = list.into_iter().filter(|p| Some(*p) != d.to).collect();
                    d.page.fallback = App::cycle(&list, d.page.fallback, true);
                }
            }
            Act::Surprise => {
                if let Some(d) = &mut self.draft {
                    d.page.descend = !d.page.descend;
                    if d.page.descend {
                        d.page.fallback = None;
                    }
                }
            }
            Act::Send => self.send(),
            Act::Read(id) => {
                self.read = if self.read == Some(id) {
                    None
                } else {
                    Some(id)
                };
                if let Some(f) = self
                    .desk()
                    .and_then(|d| d.report(id))
                    .map(|r| r.sight.fleet)
                {
                    self.pick = Some(Pick::Rival(f));
                    self.draft = None;
                }
            }
            Act::Ask(id) => {
                if self.give(Order::Trace { report: id }) {
                    self.cue(Cue::Morse);
                    self.say("Asked. The answer has to travel there and back.");
                }
            }
            Act::Mark(id, m) => {
                self.give(Order::Mark {
                    report: id,
                    mark: m,
                });
            }
            Act::MarkCopies(id, m) => {
                let ids: Vec<u32> = self.desk().map_or(Vec::new(), |d| {
                    d.report(id)
                        .map_or(Vec::new(), |r| d.echoes(r).map(|e| e.id).collect())
                });
                for i in ids {
                    self.give(Order::Mark { report: i, mark: m });
                }
            }
            Act::Filter => self.filter = !self.filter,
            Act::Give(o) => {
                if self.give(o) {
                    self.cue(Cue::Coin);
                }
            }
            Act::StoryFleet => {
                let list: Vec<Fleet> = atlas().fleets().collect();
                if let Some(t) = &mut self.tale {
                    t.story.fleet =
                        App::cycle(&list, Some(t.story.fleet), false).unwrap_or(t.story.fleet);
                    t.sham = false;
                }
            }
            Act::StoryAt => {
                let list: Vec<Place> = atlas().places().filter(|p| atlas().is_port(*p)).collect();
                if let Some(t) = &mut self.tale {
                    t.story.at = App::cycle(&list, Some(t.story.at), false).unwrap_or(t.story.at);
                }
            }
            Act::StoryShips(n) => {
                if let Some(t) = &mut self.tale {
                    t.story.strength = (t.story.strength + n).clamp(1, MAX_STRENGTH);
                }
            }
            Act::StoryBound => {
                let list = self.named();
                if let Some(t) = &mut self.tale {
                    t.story.bound = App::cycle(&list, t.story.bound, true);
                }
            }
            Act::StorySham => {
                if let Some(t) = &mut self.tale {
                    t.sham = !t.sham;
                }
                let own = self
                    .tale
                    .is_some_and(|t| atlas().squadron(t.story.fleet).owner == self.me);
                if !own && let Some(t) = &mut self.tale {
                    t.sham = false;
                    self.say("Only our own squadrons can be sent a sham order.");
                }
            }
            Act::StoryTell => self.tell(),
            Act::Close => {
                self.notices.pop_front();
            }
            Act::Help => self.help = !self.help,
            Act::SkipLesson => self.lesson = None,
            Act::Autopause => self.autopause = !self.autopause,
            Act::Mute => {
                self.muted = !self.muted;
                if let Some(s) = &self.sound {
                    s.mute(self.muted);
                }
            }
            Act::Globe => {
                let globe = cx.view.target().proj == Projection::Globe;
                cx.project(if globe {
                    Projection::EqualEarth
                } else {
                    Projection::Globe
                });
            }
            Act::Save => {
                self.save();
            }
            Act::Quit => {
                if self.screen == Screen::Room || self.screen == Screen::Year {
                    self.save();
                }
                cx.quit();
            }
            Act::Menu => self.menu = !self.menu,
            Act::Moment(i) => {
                if let Some(at) = self.ending.as_mut().and_then(|e| e.jump(i)) {
                    cx.fly(at.0, at.1, 1.6);
                }
            }
            Act::Resume => {
                let start = self.desk().map_or([50; 4], |d| d.standing.0);
                self.ledger = Ledger {
                    start,
                    lines: Vec::new(),
                };
                self.screen = Screen::Room;
                self.tab = Tab::Treasury;
                if let Some(e) = &mut self.ending {
                    e.play = !e.play;
                    self.screen = Screen::Ending;
                }
            }
            Act::Concede => {
                if let Some(g) = &mut self.game {
                    g.finish();
                }
                self.menu = false;
                self.close_book();
            }
            Act::Alarm | Act::Scrub => {}
        }
    }

    fn tell(&mut self) {
        let Some(t) = self.tale else { return };
        let o = if t.sham {
            let Some(to) = t.story.bound else {
                self.say("A sham order needs somewhere to send him.");
                return;
            };
            Order::Sham {
                fleet: t.story.fleet,
                to,
            }
        } else {
            Order::Plant(t.story)
        };
        if self.give(o) {
            self.cue(Cue::Morse);
            self.say(if t.sham {
                "Sent in clear, for whoever is listening."
            } else {
                "The story is on its way to an editor."
            });
        }
    }

    fn mood(&self) -> Mood {
        let Some(d) = self.desk() else {
            return Mood::default();
        };
        let near = d
            .open_cases()
            .map(|c| (c.deadline - d.now) / DAY)
            .min()
            .unwrap_or(99);
        let war = d.me.rivals().any(|r| d.war[r]);
        let tense = 0.12
            + if near < 20 {
                (20 - near) as f32 * 0.03
            } else {
                0.0
            };
        Mood {
            tension: if war { tense.max(0.8) } else { tense },
            late: d.season as f32 / SEASONS as f32,
        }
    }
}

fn notice(head: String, text: String, pick: Option<Pick>) -> Notice {
    Notice { head, text, pick }
}

impl Board for App {
    type Act = Act;

    fn layers(&mut self, map: &mut Map<'_>) -> Result<(), String> {
        map.rivers(5, 2, shown(0x6f8f90, 0.6), 1.2);
        Ok(())
    }

    fn event(&mut self, event: Event<Act>, cx: &mut Cx<'_>) {
        match event {
            Event::Press(a) => self.act(a, cx),
            Event::Slide(Act::Alarm, v) => {
                if let Some(g) = &mut self.game {
                    let level = (10.0 + v * 90.0).round() as u8;
                    if g.desk().alarm != level {
                        g.order(Order::Alarm(level));
                    }
                }
            }
            Event::Slide(Act::Scrub, v) => {
                if let Some(e) = &mut self.ending {
                    e.scrub(v);
                }
            }
            Event::Slide(..) | Event::Stroke { .. } => {}
            Event::Click { button, .. } => {
                if button == MouseButton::Right && self.draft.is_some_and(|d| d.to.is_some()) {
                    if let Some(d) = &mut self.draft {
                        d.to = None;
                    }
                } else {
                    self.act(Act::Drop, cx);
                }
            }
            Event::Key(k, _) => {
                let room = self.screen == Screen::Room;
                match k {
                    KeyCode::Escape if self.help => self.help = false,
                    KeyCode::Escape if self.menu => self.menu = false,
                    KeyCode::Escape if room && self.pick.is_some() => self.act(Act::Drop, cx),
                    KeyCode::Escape if room => self.menu = true,
                    KeyCode::Escape if self.screen == Screen::Year => self.act(Act::Resume, cx),
                    KeyCode::Escape if self.screen == Screen::Ending => self.act(Act::Title, cx),
                    KeyCode::Escape => cx.quit(),
                    KeyCode::F1 | KeyCode::KeyH => self.help = !self.help,
                    KeyCode::KeyG => self.act(Act::Globe, cx),
                    KeyCode::KeyM => self.act(Act::Mute, cx),
                    KeyCode::Space if room && !self.menu => self.act(Act::Pause, cx),
                    KeyCode::Space if self.screen == Screen::Ending => self.act(Act::Resume, cx),
                    KeyCode::Digit1 if room => self.act(Act::Speed(0), cx),
                    KeyCode::Digit2 if room => self.act(Act::Speed(1), cx),
                    KeyCode::Digit3 if room => self.act(Act::Speed(2), cx),
                    KeyCode::F5 if room => self.act(Act::Save, cx),
                    KeyCode::Enter if room && self.draft.is_some() => self.act(Act::Send, cx),
                    KeyCode::Tab if room => {
                        let next = match self.tab {
                            Tab::Telegrams => Tab::Treasury,
                            Tab::Treasury => Tab::Secret,
                            Tab::Secret => Tab::Telegrams,
                        };
                        self.act(Act::Tab(next), cx);
                    }
                    _ => {}
                }
            }
        }
    }

    fn frame(&mut self, cx: &mut Cx<'_>, dt: f32) {
        self.time = cx.time;
        if self.note.as_ref().is_some_and(|n| n.1 < self.time) {
            self.note = None;
        }
        if let Some((lat, lon)) = self.bring.take() {
            let px = cx.view.screen(cx.size, lat, lon, 0.0);
            let [w, h] = cx.size.map(|v| v as f32);
            let open = |[x, y]: [f32; 2]| {
                (0.26..0.72).contains(&(x / w)) && (0.12..0.62).contains(&(y / h))
            };
            if !px.is_some_and(open) {
                let zoom = cx.view.target().zoom;
                cx.fly(lat - 6.0, lon + 4.0, zoom);
            }
        }
        let mood = self.mood();
        if let Some(s) = &mut self.sound {
            s.frame(mood, dt);
        }
        if let Some(e) = &mut self.ending {
            e.frame(dt);
        }
        let stopped = self.paused || self.help || self.menu || self.screen != Screen::Room;
        if stopped {
            return;
        }
        self.owed += dt.min(0.1) * SPEEDS.get(self.speed).copied().unwrap_or(1.0);
        while self.owed >= 1.0 && !self.paused && self.screen == Screen::Room {
            self.owed -= 1.0;
            self.step();
        }
        if self.paused {
            self.owed = 0.0;
        }
        let done = match (&self.lesson, self.desk()) {
            (Some(l), Some(d)) => l.over(d),
            _ => false,
        };
        if done {
            self.lesson = None;
        }
    }

    fn draw(&mut self, ui: &mut Ui<Act>, now: &Now) {
        match self.screen {
            Screen::Title => panels::title(self, ui),
            Screen::Ending => {
                if let Some(e) = &self.ending {
                    ending::draw(e, ui, now);
                }
            }
            Screen::Room | Screen::Year => {
                let part = self.owed.min(1.0);
                chart::draw(self, ui, now, part);
                panels::room(self, ui);
                if self.screen == Screen::Year {
                    panels::year(self, ui);
                }
            }
        }
        if self.menu {
            panels::menu(self, ui);
        }
        if self.help {
            panels::help(ui);
        }
    }

    fn status(&self) -> String {
        let d = self.desk();
        format!(
            "screen={:?} season={} day={} paused={} reports={} pick={:?} draft={} pending={} money={} notices={} standing={:?}",
            self.screen,
            d.map_or(0, |d| d.season),
            d.map_or(0, |d| d.now % SEASON / DAY),
            self.paused,
            d.map_or(0, |d| d.reports.len()),
            self.pick,
            self.draft.is_some(),
            d.map_or(0, |d| d
                .fleets
                .iter()
                .filter(|f| f.pending.is_some())
                .count()),
            d.map_or(0, |d| d.money),
            self.notices.len(),
            d.map(|d| d.standing.0),
        )
    }
}

/// Whether a port is somebody else's coaling station.
pub fn is_rival_station(d: &Desk, p: Place) -> bool {
    atlas().site(p).kind == Kind::Station && d.owner(p).is_some_and(|o| o != d.me)
}

/// A wire that can be broken: one that lies under the sea.
pub fn is_cable(m: Medium) -> bool {
    m == Medium::Cable
}

pub fn setup() -> Setup {
    let mut view = Side::new(Projection::Globe, 22.0, 20.0);
    view.zoom = 0.15;
    Setup {
        view,
        zoom: [-0.2, 5.0],
        style: STYLE,
        theme: THEME,
        tour: include_str!("app/tour.txt"),
        ..Setup::new("lag", "LAG: a war of old news")
    }
}
