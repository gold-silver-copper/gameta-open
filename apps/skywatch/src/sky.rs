//! His sky (`O`): what is over home now, the house log (today, this week,
//! records, rare visitors) and what is coming up in the sky (satellite
//! passes he can see, launches). Left/Right changes the tab; Enter on a
//! plane still in range selects it.

use crate::app::App;
use crate::convert;

/// How close to home an aircraft has to come for the house log (the
/// feeds' own circle).
pub const LOG_RADIUS_M: f64 = 8_000.0;

pub const TABS: [&str; 6] = [
    "Over home now",
    "Today",
    "This week",
    "Records",
    "Rare visitors",
    "Passes and launches",
];

/// A row of the panel.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub text: String,
    pub rgb: u32,
    /// The aircraft, when it is still tracked.
    pub hex: Option<u32>,
}

impl Row {
    pub fn note(text: impl Into<String>) -> Row {
        Row {
            text: text.into(),
            rgb: 0x9fb0c6,
            hex: None,
        }
    }
}

impl App {
    /// The rows of the sky panel's tab.
    pub fn sky_rows(&self) -> Vec<Row> {
        match self.sky_tab {
            0 => self.overhead_rows(),
            1 => {
                let (off, _) = self.settings.offset(self.now);
                let log = self.log();
                let v = log.today(self.now, off * 3600.0);
                self.pass_rows(&v, "Nothing logged yet today: the log fills as planes pass")
            }
            2 => {
                let log = self.log();
                let v = log.since(self.now - 7.0 * 86_400.0);
                let mut rows = self.summary_rows(&log, &v);
                rows.extend(self.pass_rows(&v, "Nothing logged this week yet"));
                rows
            }
            3 => self.record_rows(),
            4 => self.rare_rows(),
            _ => self.coming_rows(),
        }
    }

    /// The house log, as of the last few seconds.
    pub fn log(&self) -> std::sync::Arc<skyfeeds::air::log::HouseLog> {
        self.house_log.clone()
    }

    fn pass_line(&self, p: &skyfeeds::air::log::Pass) -> Row {
        let u = &self.settings.units;
        let (off, _) = self.settings.offset(p.closest_t);
        let name = p
            .type_code
            .as_deref()
            .and_then(skyfeeds::words::type_name)
            .map(|n| format!("  {n}"))
            .unwrap_or_default();
        Row {
            text: format!(
                "{}  {}{name}, {} up, {} away",
                u.clock(p.closest_t, off, false),
                p.label(),
                u.alt(p.closest_alt_m),
                u.dist(p.closest_m)
            ),
            rgb: if p.military {
                convert::MILITARY
            } else {
                convert::alt_rgb(p.closest_alt_m, false)
            },
            hex: self.track(p.hex).map(|_| p.hex),
        }
    }

    fn pass_rows(&self, v: &[&skyfeeds::air::log::Pass], empty: &str) -> Vec<Row> {
        if v.is_empty() {
            return vec![Row::note(empty)];
        }
        v.iter().take(200).map(|p| self.pass_line(p)).collect()
    }

    fn summary_rows(
        &self,
        log: &skyfeeds::air::log::HouseLog,
        v: &[&skyfeeds::air::log::Pass],
    ) -> Vec<Row> {
        if v.is_empty() {
            return Vec::new();
        }
        let top = |it: Vec<(String, usize)>| {
            it.into_iter()
                .take(4)
                .map(|(k, n)| format!("{k} {n}"))
                .collect::<Vec<_>>()
                .join(", ")
        };
        vec![
            Row::note(format!(
                "{} passes this week; most seen types (all time): {}",
                v.len(),
                top(log.by_type())
            )),
            Row::note(format!("Airlines (all time): {}", top(log.by_airline()))),
        ]
    }

    fn record_rows(&self) -> Vec<Row> {
        let log = self.log();
        let r = log.records();
        let u = &self.settings.units;
        let mut rows = Vec::new();
        let mut add = |what: &str, p: &Option<skyfeeds::air::log::Pass>, value: String| {
            if let Some(p) = p {
                let day = skyfeeds::astro::date(p.closest_t);
                rows.push(Row {
                    text: format!("{what}: {} on {day}, {value}", p.label()),
                    rgb: 0xeef3fa,
                    hex: self.track(p.hex).map(|_| p.hex),
                });
            }
        };
        add(
            "Highest",
            &r.highest,
            r.highest
                .as_ref()
                .map_or(String::new(), |p| u.alt(p.max_alt_m)),
        );
        add(
            "Lowest",
            &r.lowest,
            r.lowest
                .as_ref()
                .map_or(String::new(), |p| u.alt(p.min_alt_m)),
        );
        add(
            "Fastest",
            &r.fastest,
            r.fastest
                .as_ref()
                .map_or(String::new(), |p| u.speed(p.max_speed)),
        );
        add(
            "Closest",
            &r.closest,
            r.closest.as_ref().map_or(String::new(), |p| {
                format!(
                    "{} away, {} up",
                    u.dist(p.closest_m),
                    u.alt(p.closest_alt_m)
                )
            }),
        );
        if rows.is_empty() {
            rows.push(Row::note(
                "No records yet: the log fills as planes pass over home",
            ));
        }
        rows.push(Row::note(format!(
            "{} passes logged in all",
            log.passes.len()
        )));
        rows
    }

    fn rare_rows(&self) -> Vec<Row> {
        let log = self.log();
        let r = log.records();
        let mut rows: Vec<Row> = r
            .rarest
            .iter()
            .take(40)
            .map(|p| {
                let mut row = self.pass_line(p);
                row.text = format!(
                    "Rare: {} ({})",
                    row.text,
                    skyfeeds::astro::date(p.closest_t)
                );
                row
            })
            .collect();
        rows.extend(r.firsts.iter().take(40).map(|p| {
            let mut row = self.pass_line(p);
            row.text = format!(
                "First of its type: {} ({})",
                row.text,
                skyfeeds::astro::date(p.first)
            );
            row.rgb = 0x9fb0c6;
            row
        }));
        if rows.is_empty() {
            rows.push(Row::note(
                "Nothing yet: rare visitors show here as the log grows",
            ));
        }
        rows
    }

    /// Satellite passes he can see, launches near home, the planets up now.
    fn coming_rows(&self) -> Vec<Row> {
        let u = &self.settings.units;
        let (off, zone) = self.settings.offset(self.now);
        let mut rows = Vec::new();
        let home = self.settings.home;
        if let Some(ls) = self.feeds.launches() {
            for l in skyfeeds::launches::near(&ls, home, 1500.0)
                .into_iter()
                .filter(|l| l.net > self.now - 3600.0)
                .take(4)
            {
                let v = l.visibility(home);
                let day = skyfeeds::astro::date(l.net + off * 3600.0);
                rows.push(Row {
                    text: format!(
                        "Launch {day} {} {zone}: {} from {} ({}). {}",
                        u.clock(l.net, off, false),
                        l.name,
                        l.pad.location,
                        l.status_abbrev,
                        v.hint
                    ),
                    rgb: 0xd08cff,
                    hex: None,
                });
            }
        }
        if let Some(ps) = self.feeds.passes() {
            for p in ps
                .iter()
                .filter(|p| p.visible && p.set.unix > self.now)
                .take(12)
            {
                let from = p.visible_from.unwrap_or(p.rise);
                let mag = p
                    .magnitude
                    .map_or(String::new(), |m| format!(", brightness {m:.1}"));
                rows.push(Row {
                    text: format!(
                        "{} {}: {} from the {}, {:.0}° up in the {}, gone in the {}{mag}",
                        u.clock(from.unix, off, false),
                        zone,
                        p.name,
                        from.compass,
                        p.peak.elevation,
                        p.peak.compass,
                        p.visible_until.unwrap_or(p.set).compass
                    ),
                    rgb: 0xbfe0ff,
                    hex: None,
                });
            }
        }
        for s in self
            .feeds
            .planets(self.now)
            .into_iter()
            .filter(|s| s.altitude > 5.0)
        {
            let name = s.planet.name();
            let mut c = name.chars();
            let name: String = c
                .next()
                .into_iter()
                .chain(c.flat_map(char::to_lowercase))
                .collect();
            rows.push(Row {
                text: format!(
                    "{name} is up now: {:.0}° above the {}, brightness {:.1}",
                    s.altitude, s.compass, s.magnitude
                ),
                rgb: 0xffe6a0,
                hex: None,
            });
        }
        if rows.is_empty() {
            rows.push(Row::note(
                "Nothing visible coming up yet (passes and launches still loading)",
            ));
        }
        rows
    }

    fn overhead_rows(&self) -> Vec<Row> {
        let u = &self.settings.units;
        let mut rows: Vec<Row> = Vec::new();
        // The airspace over the house, from the ground up.
        let mut over: Vec<String> = self
            .feeds
            .airspace_at(self.settings.home, 300.0, 0.0)
            .iter()
            .map(|a| a.plain())
            .collect();
        over.dedup();
        if !over.is_empty() {
            rows.push(Row::note(format!("Over the house: {}", over.join("; "))));
        }
        let planes = self
            .overhead()
            .iter()
            .map(|o| {
                let route = self
                    .track(o.hex)
                    .and_then(|t| self.route_of(t))
                    .map(|r| {
                        format!(
                            ", {} to {}",
                            crate::convert::code(&r.origin),
                            crate::convert::code(&r.destination)
                        )
                    })
                    .unwrap_or_default();
                let ty = self
                    .track(o.hex)
                    .and_then(|t| t.now.type_code.clone())
                    .map(|t| format!(" {t}"))
                    .unwrap_or_default();
                Row {
                    text: format!(
                        "{}{ty}  {}  look {} {:.0}° up, {} away{route}",
                        o.label,
                        u.alt(o.fix.alt),
                        skyfeeds::geo::compass(o.look.bearing),
                        o.look.elevation.max(0.0),
                        u.dist(o.look.ground_m),
                    ),
                    rgb: convert::alt_rgb(o.fix.alt, false),
                    hex: Some(o.hex),
                }
            })
            .collect::<Vec<Row>>();
        if planes.is_empty() {
            rows.push(Row::note(format!(
                "No aircraft within {} right now",
                u.dist(40_000.0)
            )));
        }
        rows.extend(planes);
        rows
    }
}
