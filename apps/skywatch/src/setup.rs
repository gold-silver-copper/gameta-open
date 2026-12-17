//! The settings screen (`S`): home, units, the clock, text size, the
//! layers on at start, alerts, the welcome and the credits. Up/Down
//! chooses a row, Left/Right changes its value, Enter acts or starts
//! typing; every change is saved to the settings file at once.

use crate::app::{App, Overlay};
use crate::layers;
use crate::settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    HomeHere,
    HomeFind,
    HomeName,
    Alt,
    Speed,
    Dist,
    Temp,
    Clock,
    TextSize,
    Picture,
    MaxFps,
    Cache,
    LayersSave,
    LayersReset,
    Emergency,
    Types,
    Nearby,
    Flights,
    Launches,
    Chime,
    Welcome,
    Credits,
}

pub const ROWS: [Row; 22] = [
    Row::HomeHere,
    Row::HomeFind,
    Row::HomeName,
    Row::Alt,
    Row::Speed,
    Row::Dist,
    Row::Temp,
    Row::Clock,
    Row::TextSize,
    Row::Picture,
    Row::MaxFps,
    Row::Cache,
    Row::LayersSave,
    Row::LayersReset,
    Row::Emergency,
    Row::Types,
    Row::Nearby,
    Row::Flights,
    Row::Launches,
    Row::Chime,
    Row::Welcome,
    Row::Credits,
];

/// The section a row starts, if it starts one.
pub fn section(r: Row) -> Option<&'static str> {
    match r {
        Row::HomeHere => Some("Home"),
        Row::Alt => Some("Units"),
        Row::TextSize => Some("Screen"),
        Row::Emergency => Some("Alerts"),
        Row::Welcome => Some("About"),
        _ => None,
    }
}

fn on_off(b: bool) -> String {
    if b { "on".into() } else { "off".into() }
}

impl Row {
    /// Its name, its value now and what Enter or Left/Right does.
    pub fn show(self, app: &App) -> (&'static str, String, &'static str) {
        let s = &app.settings;
        let u = &s.units;
        let typing = |v: String| match &app.editing {
            Some(t) if ROWS.get(app.list_at) == Some(&self) => format!("{t}_"),
            _ => v,
        };
        match self {
            Row::HomeHere => (
                "Home is",
                app.feeds.below(s.home).map_or_else(
                    || format!("at {:.3}, {:.3}", s.home.lat, s.home.lon),
                    |w| u.in_dist(&w),
                ),
                "Enter or click, then click the map where home is",
            ),
            Row::HomeFind => (
                "Find home",
                match &app.editing {
                    Some(t) if ROWS.get(app.list_at) == Some(&self) => match app.home_match(t) {
                        Some(m) => format!("{t}_  ({m})"),
                        None => format!("{t}_"),
                    },
                    _ => "type a town's name".into(),
                },
                "Enter: type a town, Enter again to move home there",
            ),
            Row::HomeName => (
                "Home's name",
                typing(s.home_name.clone()),
                "Enter: type a new name",
            ),
            Row::Alt => ("Altitude", u.alt_name().into(), "Left/Right"),
            Row::Speed => ("Speed", u.speed_name().into(), "Left/Right"),
            Row::Dist => ("Distance", u.dist_name().into(), "Left/Right"),
            Row::Temp => ("Temperature", u.temp_name().into(), "Left/Right"),
            Row::Clock => ("Clock", u.clock_name().into(), "Left/Right"),
            Row::TextSize => (
                "Text size",
                format!("{:.0}%", s.ui_scale * 100.0),
                "Left/Right (also [ and ])",
            ),
            Row::Cache => (
                "Download cache",
                {
                    let used =
                        app.cache_used.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1e9;
                    match s.cache_mb {
                        0 => format!("no limit ({used:.1} GB used)"),
                        mb => format!("at most {:.1} GB ({used:.1} GB used)", mb as f64 / 1000.0),
                    }
                },
                "Left/Right: old map tiles and copies go first; your house log and lookups never",
            ),
            Row::Picture => (
                "Picture",
                match s.picture {
                    None => format!("automatic ({} now)", app.quality_name()),
                    Some(_) => settings::picture_name(s.picture).into(),
                },
                "Left/Right: automatic follows the machine's speed; low also drops edge smoothing",
            ),
            Row::MaxFps => (
                "Frames a second",
                if s.max_fps >= 60 {
                    "up to 60".into()
                } else {
                    format!("up to {} (saves the battery)", s.max_fps)
                },
                "Left/Right",
            ),
            Row::LayersSave => (
                "Layers at start",
                match &s.layers {
                    Some(l) => format!("{} saved", l.len()),
                    None => "SKYWATCH's own".into(),
                },
                "Enter: start with the layers on now",
            ),
            Row::LayersReset => ("", "reset".into(), "Enter: back to SKYWATCH's own layers"),
            Row::Emergency => (
                "Emergencies",
                if s.alerts.emergency_km > 0.0 {
                    format!("within {}", s.units.dist(s.alerts.emergency_km * 1000.0))
                } else {
                    "off".into()
                },
                "Left/Right: how far from home",
            ),
            Row::Types => (
                "Types to watch",
                typing(s.alerts.types.join(", ")),
                "Enter: type ICAO codes (A388, B748, ...)",
            ),
            Row::Nearby => (
                "Types within",
                format!("{} of home", s.units.dist(s.alerts.nearby_km * 1000.0)),
                "Left/Right",
            ),
            Row::Flights => (
                "Flights landing",
                typing(if s.alerts.flights.is_empty() {
                    "none".into()
                } else {
                    s.alerts.flights.join(", ")
                }),
                "Enter: type callsigns or registrations",
            ),
            Row::Launches => (
                "Launches",
                on_off(s.alerts.launches),
                "Enter: from the coast, within the hour",
            ),
            Row::Chime => ("Chime", on_off(s.alerts.chime), "Enter: on or off"),
            Row::Welcome => ("Welcome", String::new(), "Enter: show the welcome again"),
            Row::Credits => (
                "Credits",
                String::new(),
                "Enter: every source and its licence",
            ),
        }
    }

    pub fn types_text(self) -> bool {
        matches!(self, Row::HomeName | Row::Types | Row::Flights)
    }
}

impl App {
    /// The settings row chosen.
    fn setup_row(&self) -> Option<Row> {
        ROWS.get(self.list_at).copied()
    }

    fn setup_saved(&mut self) {
        if let Err(e) = self.settings.save() {
            self.say(format!("Could not save the settings: {e}"));
        }
    }

    /// Left (-1) or Right (+1) on the settings screen.
    pub fn setup_change(&mut self, dir: i32) {
        let Some(r) = self.setup_row() else { return };
        let s = &mut self.settings;
        match r {
            Row::Alt => s.units.cycle(0, dir),
            Row::Speed => s.units.cycle(1, dir),
            Row::Dist => s.units.cycle(2, dir),
            Row::Temp => s.units.cycle(3, dir),
            Row::Clock => s.units.cycle(4, dir),
            Row::TextSize => {
                let k = if dir > 0 { 1.12 } else { 1.0 / 1.12 };
                s.ui_scale = (s.ui_scale * k).clamp(0.6, 2.5);
            }
            Row::Emergency => {
                const STEPS: [f64; 7] = [0.0, 50.0, 100.0, 200.0, 400.0, 800.0, 2000.0];
                let i = STEPS
                    .iter()
                    .position(|x| *x >= s.alerts.emergency_km)
                    .unwrap_or(STEPS.len() - 1) as i32;
                s.alerts.emergency_km = STEPS
                    .get((i + dir).clamp(0, STEPS.len() as i32 - 1) as usize)
                    .copied()
                    .unwrap_or(800.0);
            }
            Row::Nearby => {
                s.alerts.nearby_km =
                    (s.alerts.nearby_km + 10.0 * f64::from(dir)).clamp(10.0, 300.0);
            }
            Row::Picture => {
                use engine::geo::quality::Level;
                const STEPS: [Option<Level>; 4] = [
                    None,
                    Some(Level::High),
                    Some(Level::Medium),
                    Some(Level::Low),
                ];
                let i = STEPS.iter().position(|x| *x == s.picture).unwrap_or(0) as i32;
                s.picture = STEPS
                    .get((i + dir).rem_euclid(STEPS.len() as i32) as usize)
                    .copied()
                    .flatten();
                self.quality = crate::app::quality_of(&self.settings);
            }
            Row::MaxFps => s.max_fps = if s.max_fps >= 60 { 30 } else { 60 },
            Row::Cache => {
                const STEPS: [u64; 6] = [500, 1000, 2000, 5000, 10_000, 0];
                let i = STEPS.iter().position(|x| *x == s.cache_mb).unwrap_or(2) as i32;
                s.cache_mb = STEPS
                    .get((i + dir).rem_euclid(STEPS.len() as i32) as usize)
                    .copied()
                    .unwrap_or(2000);
                self.cache_limit
                    .store(s.cache_mb, std::sync::atomic::Ordering::Relaxed);
            }
            _ => return self.setup_enter(),
        }
        self.setup_saved();
    }

    /// Enter on the settings screen.
    pub fn setup_enter(&mut self) {
        let Some(r) = self.setup_row() else { return };
        if let Some(text) = self.editing.take() {
            match r {
                Row::HomeName if !text.trim().is_empty() => {
                    self.settings.home_name = text.trim().to_string();
                }
                Row::HomeFind => {
                    let found = self.feeds.places().and_then(|p| {
                        p.find(&text, 1)
                            .first()
                            .map(|x| (x.at, x.name.clone(), x.label()))
                    });
                    match found {
                        Some((at, name, label)) => {
                            self.settings.home_name = name;
                            self.move_home(at);
                            self.say(format!("Home is now {label}"));
                        }
                        None if self.feeds.places().is_none() => {
                            self.say("The towns are still downloading: try again in a minute")
                        }
                        None => self.say(format!("No town called \"{}\"", text.trim())),
                    }
                }
                Row::Types => self.settings.alerts.types = settings::list(&text),
                Row::Flights => self.settings.alerts.flights = settings::list(&text),
                _ => {}
            }
            self.setup_saved();
            return;
        }
        match r {
            Row::HomeHere => {
                self.placing_home = true;
                self.panel = crate::app::Panel::None;
                self.say("Click the map where home is (Esc keeps it where it is)");
                return;
            }
            Row::HomeFind => self.editing = Some(String::new()),
            Row::HomeName => self.editing = Some(self.settings.home_name.clone()),
            Row::Types => self.editing = Some(self.settings.alerts.types.join(", ")),
            Row::Flights => self.editing = Some(self.settings.alerts.flights.join(", ")),
            Row::LayersSave => {
                let on: Vec<String> = layers::DEFS
                    .iter()
                    .filter(|d| self.layers.is_on(d.id))
                    .map(|d| d.id.to_string())
                    .collect();
                self.say(format!(
                    "SKYWATCH will start with these {} layers",
                    on.len()
                ));
                self.settings.layers = Some(on);
            }
            Row::LayersReset => {
                self.settings.layers = None;
                self.say("SKYWATCH will start with its own layers");
            }
            Row::Launches => self.settings.alerts.launches = !self.settings.alerts.launches,
            Row::Chime => self.settings.alerts.chime = !self.settings.alerts.chime,
            Row::Welcome => {
                self.overlay = Overlay::Welcome;
                return;
            }
            Row::Credits => {
                self.overlay = Overlay::Credits;
                self.scroll = 0;
                return;
            }
            _ => return self.setup_change(1),
        }
        self.setup_saved();
    }
}
