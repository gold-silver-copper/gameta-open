//! TV mode (`T`): SKYWATCH runs a slow tour on its own, for leaving on.
//! Shots follow each other, each with a caption: home from above, a chase
//! of an interesting flight near home, the weather, a remarkable flight
//! somewhere in the world, the cockpit of an arrival, the night side with
//! the city lights, and a launch when one is on. At golden hour at home
//! the tour stays with chases over home. Any key ends it.

use crate::app::{Act, App, Cam};
use engine::geo::{Projection, Side};
use skyfeeds::geo::{self, LatLon};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shot {
    /// The globe over home, turning slowly.
    Home,
    /// Behind a flight near home.
    Chase(u32),
    /// From the cockpit of a flight near home.
    Cockpit(u32),
    /// The weather: a layer over the region.
    Weather(&'static str),
    /// A remarkable flight somewhere else, followed on the map.
    World(u32),
    /// The night side and its lights.
    Night,
    /// A launch site and the rocket's way, when a launch is on.
    Launch(LatLon),
}

pub struct Tv {
    pub shot: Shot,
    /// App seconds the shot began, and how long it lasts.
    pub since: f64,
    pub length: f64,
    /// The caption: a title and a line.
    pub caption: (String, String),
    n: usize,
    /// The layers as they were (put back at the end).
    before: Vec<(&'static str, bool)>,
    /// Flights shown lately (not shown again soon).
    shown: VecDeque<u32>,
    /// A launch the app knows about: where, and the caption's words.
    pub launch: Option<(LatLon, String, String)>,
}

/// The layers a shot turns on for itself.
const SHOT_LAYERS: [&str; 6] = [
    "radar",
    "clouds_ir",
    "wind_jet",
    "night",
    "satellites",
    "trails",
];

impl Tv {
    pub fn new(app: &App) -> Tv {
        Tv {
            shot: Shot::Home,
            since: f64::MIN,
            length: 0.0,
            caption: (String::new(), String::new()),
            n: 0,
            before: SHOT_LAYERS
                .iter()
                .map(|id| (*id, app.layers.is_on(id)))
                .collect(),
            shown: VecDeque::new(),
            launch: None,
        }
    }

    /// How far into the shot, 0..1.
    pub fn progress(&self, t: f64) -> f64 {
        ((t - self.since) / self.length.max(1.0)).clamp(0.0, 1.0)
    }
}

impl App {
    /// Starts or ends TV mode.
    pub fn toggle_tv(&mut self) {
        match self.tv.take() {
            Some(tv) => {
                for (id, on) in tv.before {
                    self.layers.set(id, on);
                }
                if self.cam != Cam::Map {
                    self.leave_cam();
                }
                self.sel = None;
                self.follow = false;
                self.chase_orbit = 0.0;
                self.say("TV mode off");
            }
            None => {
                self.panel = crate::app::Panel::None;
                self.overlay = crate::app::Overlay::None;
                self.replay = None;
                self.tv = Some(Tv::new(self));
                self.say("TV mode: any key ends it");
            }
        }
    }

    /// Runs TV mode on: the next shot when this one is over, and the
    /// shot's slow camera move.
    pub fn tv_step(&mut self, dt: f64) {
        let Some(tv) = &self.tv else { return };
        let over = self.t - tv.since > tv.length;
        // A chased flight that is gone ends its shot.
        let lost = match tv.shot {
            Shot::Chase(h) | Shot::Cockpit(h) | Shot::World(h) => self.track(h).is_none(),
            _ => false,
        };
        if over || lost {
            self.tv_next();
        }
        let Some(tv) = &self.tv else { return };
        match tv.shot {
            Shot::Home | Shot::Night | Shot::Weather(_) | Shot::Launch(_) if self.fly_is_done() => {
                // A slow drift: the globe turns, a map pans.
                let k = if tv.shot == Shot::Night { 9.0 } else { 4.0 };
                let h = f64::from(self.scene[1]);
                self.view.drag(-k * dt * h / 1080.0, 0.0, h);
            }
            Shot::Chase(_) => {
                // Swing slowly from behind round to the side and back.
                let k = tv.progress(self.t);
                self.chase_orbit = 70.0 * (k * std::f64::consts::PI * 2.0).sin();
            }
            _ => {}
        }
    }

    fn tv_next(&mut self) {
        let Some(mut tv) = self.tv.take() else { return };
        // Back to the map and the layers as they were.
        if self.cam != Cam::Map {
            self.leave_cam();
        }
        for (id, on) in &tv.before {
            self.layers.set(id, *on);
        }
        self.sel = None;
        self.follow = false;
        let home = self.settings.home;
        let sun = skyfeeds::astro::sun_height(self.now, home);
        let golden = (-3.0..12.0).contains(&sun);
        let order: [u8; 7] = [0, 1, 2, 3, 4, 5, 6];
        let mut shot = None;
        for _ in 0..order.len() {
            let pick = order.get(tv.n % order.len()).copied().unwrap_or(0);
            tv.n += 1;
            // Golden hour: stay with the planes over home.
            let pick = if golden && matches!(pick, 2 | 3 | 5) {
                if pick == 3 { 4 } else { 1 }
            } else {
                pick
            };
            shot = match pick {
                0 => Some(Shot::Home),
                1 => self.tv_pick_near(&tv.shown, false).map(Shot::Chase),
                2 => Some(Shot::Weather(self.tv_weather())),
                3 => self.tv_pick_world(&tv.shown).map(Shot::World),
                4 => self
                    .tv_pick_near(&tv.shown, true)
                    .map(Shot::Cockpit)
                    .or_else(|| self.tv_pick_near(&tv.shown, false).map(Shot::Chase)),
                5 => Some(Shot::Night),
                _ => tv.launch.as_ref().map(|l| Shot::Launch(l.0)),
            };
            if shot.is_some() {
                break;
            }
        }
        let shot = shot.unwrap_or(Shot::Home);
        if let Shot::Chase(h) | Shot::Cockpit(h) | Shot::World(h) = shot {
            tv.shown.push_back(h);
            while tv.shown.len() > 12 {
                tv.shown.pop_front();
            }
        }
        tv.shot = shot;
        tv.since = self.t;
        let golden_words = if golden { " at golden hour" } else { "" };
        let (length, caption) = match shot {
            Shot::Home => {
                let mut s = crate::app::home_side(home);
                s.zoom = 6.2;
                s.tilt = 35.0;
                self.tv_fly(s, 5.0);
                let n = self.overhead().len();
                (
                    30.0,
                    (
                        format!("Over {}{golden_words}", self.settings.home_name),
                        format!(
                            "{n} aircraft within {} now, {} in all",
                            self.settings.units.dist(40_000.0),
                            crate::units::thousands(self.traffic.tracks.len() as f64)
                        ),
                    ),
                )
            }
            Shot::Chase(h) | Shot::Cockpit(h) => {
                self.select(h, false);
                self.act(if matches!(shot, Shot::Chase(_)) {
                    Act::Chase
                } else {
                    Act::Cockpit
                });
                let line = self.plane_line(h);
                let view = if matches!(shot, Shot::Chase(_)) {
                    "Behind"
                } else {
                    "From the cockpit of"
                };
                (
                    45.0,
                    (format!("{view} {}{golden_words}", self.label_of(h)), line),
                )
            }
            Shot::Weather(layer) => {
                self.layers.set(layer, true);
                let mut s = Side::new(Projection::Globe, home.lat - 4.0, home.lon - 6.0);
                s.zoom = if layer == "radar" { 4.2 } else { 3.2 };
                s.tilt = 15.0;
                self.tv_fly(s, 6.0);
                let words = match layer {
                    "radar" => "Rain radar now (RainViewer)",
                    "wind_jet" => "Winds at jet level now (NOAA GFS)",
                    _ => "Clouds now, infrared (NASA GIBS, GOES)",
                };
                (30.0, ("The weather".to_string(), words.to_string()))
            }
            Shot::World(h) => {
                self.layers.set("trails", true);
                self.select(h, true);
                self.follow = true;
                let why = self
                    .feeds
                    .interesting(self.fix_pos(h).unwrap_or(home), 50.0, self.now)
                    .into_iter()
                    .find(|i| i.hex == h)
                    .map_or(String::new(), |i| i.reasons.join(", "));
                (
                    35.0,
                    (
                        format!("Elsewhere: {}", self.label_of(h)),
                        format!(
                            "{}{}",
                            self.plane_line(h),
                            if why.is_empty() {
                                String::new()
                            } else {
                                format!(" ({why})")
                            }
                        ),
                    ),
                )
            }
            Shot::Night => {
                // Over the evening: where the Sun is setting now.
                let (_, sun_lon) = skyfeeds::astro::subsolar(self.now);
                let lon = geo::wrap_lon(sun_lon + 100.0);
                let mut s = Side::new(Projection::Globe, 25.0, lon);
                s.zoom = 1.4;
                self.layers.set("night", true);
                self.tv_fly(s, 7.0);
                (
                    30.0,
                    (
                        "The night side".to_string(),
                        "where the Sun has set now, with the city lights (NASA Black Marble)"
                            .to_string(),
                    ),
                )
            }
            Shot::Launch(at) => {
                let mut s = Side::new(Projection::Globe, at.lat, at.lon);
                s.zoom = 6.0;
                s.tilt = 30.0;
                self.tv_fly(s, 5.0);
                let (title, line) = tv
                    .launch
                    .as_ref()
                    .map_or((String::new(), String::new()), |l| {
                        (l.1.clone(), l.2.clone())
                    });
                (40.0, (title, line))
            }
        };
        tv.length = length;
        tv.caption = caption;
        self.tv = Some(tv);
    }

    fn tv_fly(&mut self, s: Side, dur: f64) {
        if self.view.target().proj != Projection::Globe {
            self.act(Act::Globe);
        }
        self.fly_to(s, dur);
    }

    /// The weather worth showing: radar when it rains near home, else the
    /// clouds, else the jet stream.
    fn tv_weather(&self) -> &'static str {
        let n = self.tv.as_ref().map_or(0, |t| t.n);
        match n / 7 % 3 {
            0 => "clouds_ir",
            1 => "radar",
            _ => "wind_jet",
        }
    }

    /// The best flight near home to ride along with: interesting ones
    /// first, else an airborne one near home (low ones for the cockpit).
    fn tv_pick_near(&self, shown: &VecDeque<u32>, low: bool) -> Option<u32> {
        let home = self.settings.home;
        let fresh = |h: &u32| !shown.contains(h);
        if !low
            && let Some(i) = self
                .feeds
                .interesting(home, 150.0, self.now)
                .into_iter()
                .filter(|i| fresh(&i.hex))
                .find(|i| self.track(i.hex).is_some_and(|t| !t.now.on_ground))
        {
            return Some(i.hex);
        }
        let mut v: Vec<(f64, u32)> = self
            .traffic
            .tracks
            .values()
            .filter(|t| !t.now.on_ground && t.now.speed.unwrap_or(0.0) > 40.0)
            .filter(|t| fresh(&t.now.hex))
            .filter_map(|t| {
                let f = t.at(self.now);
                let d = geo::distance(f.pos, home);
                if d > 120_000.0 {
                    return None;
                }
                // Low and descending for the cockpit (an arrival), else
                // the nearest with a known type.
                let score = if low {
                    if f.alt > 4000.0 || t.now.vertical_rate.unwrap_or(0.0) > -1.0 {
                        return None;
                    }
                    d
                } else {
                    d + if t.now.type_code.is_some() {
                        0.0
                    } else {
                        50_000.0
                    }
                };
                Some((score, t.now.hex))
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.first().map(|x| x.1)
    }

    /// The most remarkable flight anywhere (not near home).
    fn tv_pick_world(&self, shown: &VecDeque<u32>) -> Option<u32> {
        let home = self.settings.home;
        self.traffic
            .interesting(home, 2.1e7, self.now, |h| {
                self.feeds.aircraft_info(h).known().cloned()
            })
            .into_iter()
            .filter(|i| !shown.contains(&i.hex) && i.distance_m > 300_000.0)
            .find(|i| self.track(i.hex).is_some_and(|t| !t.now.on_ground))
            .map(|i| i.hex)
    }

    pub fn label_of(&self, h: u32) -> String {
        self.track(h)
            .map_or(String::from("a flight"), |t| t.now.label())
    }

    fn fix_pos(&self, h: u32) -> Option<LatLon> {
        self.track(h).map(|t| t.at(self.now).pos)
    }
}
