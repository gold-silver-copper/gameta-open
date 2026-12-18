//! Understanding a flight in words: what it is, where it goes, what it is
//! doing now, for captions (TV mode) and the plane card.

use crate::app::App;

/// The aircraft's type in words from a pre-fetched info lookup, best source first.
pub(crate) fn type_words_with(
    a: &skyfeeds::aircraft::Aircraft,
    info: &skyfeeds::lookup::Answer<skyfeeds::lookup::AircraftInfo>,
) -> Option<String> {
    info.known()
        .and_then(|i| match (&i.manufacturer, &i.type_name) {
            (Some(m), Some(t)) if !t.starts_with(m.as_str()) => Some(format!("{m} {t}")),
            (_, Some(t)) => Some(t.clone()),
            _ => None,
        })
        .or_else(|| {
            a.type_code
                .as_deref()
                .and_then(skyfeeds::words::type_name)
                .map(String::from)
        })
        .or_else(|| a.type_name.clone())
        .or_else(|| a.type_code.clone())
}

impl App {
    /// The aircraft's type in words, best source first.
    pub fn type_words(&self, h: u32) -> Option<String> {
        let tr = self.track(h)?;
        let info = self.feeds.aircraft_info(h);
        type_words_with(&tr.now, &info)
    }

    /// One line on a flight: "Boeing 737-800, Oakland to San Diego,
    /// descending through 4,300 ft at 180 kt".
    pub fn plane_line(&self, h: u32) -> String {
        let Some(tr) = self.track(h) else {
            return String::new();
        };
        let u = &self.settings.units;
        let a = &tr.now;
        let f = tr.at(self.now);
        let mut parts = Vec::new();
        if let Some(t) = self.type_words(h) {
            parts.push(t);
        }
        if let Some(r) = self.route_of(tr) {
            fn name(p: &skyfeeds::lookup::Place) -> &str {
                p.city.as_deref().unwrap_or(&p.name)
            }
            parts.push(format!("{} to {}", name(&r.origin), name(&r.destination)));
        }
        let speed = a
            .speed
            .map(|s| format!(" at {}", u.speed(s)))
            .unwrap_or_default();
        let doing = if a.on_ground {
            "on the ground".to_string()
        } else {
            match a.vertical_rate {
                Some(v) if v > 2.5 => format!("climbing through {}{speed}", u.alt(f.alt)),
                Some(v) if v < -2.5 => format!("descending through {}{speed}", u.alt(f.alt)),
                _ => format!("level at {}{speed}", u.alt(f.alt)),
            }
        };
        parts.push(doing);
        parts.join(", ")
    }
}

impl App {
    /// AIR's reading of a flight's trail: the selected plane's is kept
    /// from the last second (it looks through every airport).
    pub fn reading(&self, h: u32) -> Option<skyfeeds::air::phase::Reading> {
        match &self.sel_reading {
            Some((x, r)) if *x == h => r.clone(),
            _ => self.feeds.flight_phase(h),
        }
    }

    /// What the flight is doing now, in a sentence (AIR's reading of its
    /// trail: climbing, cruising, on approach, holding, a go-around,
    /// diverting).
    pub fn phase_words(&self, h: u32) -> Option<String> {
        let mut r = self.reading(h)?;
        let tr = self.track(h);
        // A diversion is judged against the route on file; when that route
        // does not fit this flight (a reused callsign), there is none.
        if tr.is_some_and(|t| self.route_of(t).is_none()) {
            r.diverting = None;
        }
        let alt = tr.map(|t| self.settings.units.alt(t.at(self.now).alt));
        // A helicopter circling (police, news, medical) isn't holding for
        // a runway: say it circles.
        let heli = tr.is_some_and(|t| crate::convert::is_helicopter(t));
        let mut s = if heli && r.turns.abs() >= 0.9 {
            format!(
                "circling ({:.0} turns in 15 minutes)",
                r.turns.abs().round()
            )
        } else {
            r.plain()
        };
        use skyfeeds::air::phase::Phase;
        if let Some(a) = alt
            && matches!(
                r.phase,
                Phase::Climb | Phase::Cruise | Phase::Descent | Phase::Level
            )
        {
            s += &format!(" at {a}");
        }
        let mut c = s.chars();
        Some(
            c.next()
                .map_or(String::new(), |f| f.to_uppercase().chain(c).collect()),
        )
    }

    /// Why the flight is probably late, in words: the FAA's delays and
    /// ground stops at its destination (or at its origin while it is still
    /// near it), holding, a strong headwind, poor weather where it goes.
    pub fn late_reasons(&self, h: u32) -> Vec<String> {
        let mut why = Vec::new();
        let Some(tr) = self.track(h) else { return why };
        let route = self.route_of(tr);
        if let Some(r) = &route {
            why.extend(
                self.feeds
                    .why_late(&r.destination.icao)
                    .into_iter()
                    .filter(|s| !s.starts_with("Landing on")),
            );
            let near_origin = skyfeeds::geo::distance(tr.now.pos, r.origin.pos) < 30_000.0;
            if near_origin {
                why.extend(
                    self.feeds
                        .why_late(&r.origin.icao)
                        .into_iter()
                        .filter(|s| s.starts_with("Departures") || s.starts_with("Ground")),
                );
            }
        }
        if route.is_some()
            && let Some(p) = self.reading(h)
            && p.turns.abs() >= 0.9
        {
            why.push("it is holding, circling until it may land".into());
        }
        let f = tr.at(self.now);
        if !tr.now.on_ground
            && let Some((along, _, _)) = self.wind_along(f.pos, f.alt, f.track)
            && along < -25.0
        {
            why.push(format!("a {} headwind", self.settings.units.speed(-along)));
        }
        if let Some(r) = &route
            && let Some(m) = self.metar_at(&r.destination.icao)
            && let Some(cat) = m.flight_category()
            && matches!(cat, "IFR" | "LIFR")
        {
            let city = r
                .destination
                .city
                .as_deref()
                .unwrap_or(&r.destination.icao);
            why.push(format!(
                "poor weather at {city} ({})",
                skyfeeds::words::category_meaning(cat)
            ));
        }
        why
    }

    /// The aircraft itself: its age and maker from the FAA registry (US
    /// aircraft), and what its type is (ICAO and FAA type data).
    pub fn aircraft_words(&self, h: u32) -> Vec<(String, String)> {
        let mut rows = Vec::new();
        let Some(tr) = self.track(h) else { return rows };
        if let skyfeeds::lookup::Answer::Known(r) = self.feeds.registration(h) {
            let (y, _, _) = skyfeeds::astro::civil((self.now / 86_400.0).floor() as i64);
            let age = r.year_built.map(|b| {
                let n = (y - i64::from(b)).max(0);
                format!("built {b} ({n} year{} old)", if n == 1 { "" } else { "s" })
            });
            let mut v: Vec<String> = Vec::new();
            v.extend(age);
            if let (Some(m), Some(e)) = (&r.engine_maker, &r.engine_model) {
                v.push(format!("engines {m} {e}"));
            }
            if let Some(s) = r.seats {
                v.push(format!("{s} seats"));
            }
            if !v.is_empty() {
                rows.push(("Built".to_string(), v.join(", ")));
            }
            if let Some(o) = &r.owner {
                let place = match (&r.city, &r.state) {
                    (Some(c), Some(s)) => format!(", {}, {s}", skyfeeds::air::airspace::title(c)),
                    _ => String::new(),
                };
                rows.push(("Registered to".to_string(), format!("{o}{place}")));
            }
        }
        if let Some(ti) = tr
            .now
            .type_code
            .as_deref()
            .and_then(|t| self.feeds.type_info(t))
        {
            // The designator's ICAO name can be a military variant's ("Boeing
            // C-40" for a B737): name it as the card does, keep the facts.
            let plain = ti.plain();
            let facts = plain
                .split_once(": ")
                .map_or(plain.as_str(), |x| x.1)
                .to_string();
            let name = self.type_words(h).unwrap_or_default();
            rows.push((
                "Type".to_string(),
                if name.is_empty() {
                    plain
                } else {
                    format!("{name}: {facts}")
                },
            ));
        }
        rows
    }

    /// The METAR of `station` (ICAO), if the feed has it.
    pub fn metar_at(&self, station: &str) -> Option<skyfeeds::wx::Metar> {
        self.feeds
            .metars()?
            .iter()
            .find(|m| m.station == station)
            .cloned()
    }

    /// The wind at a plane (GFS, between the model levels round its
    /// height): along its track (+ tail) and across it, m/s, and the levels.
    pub fn wind_along(
        &self,
        pos: skyfeeds::geo::LatLon,
        alt: f64,
        heading: f64,
    ) -> Option<(f64, f64, (skyfeeds::gfs::Level, skyfeeds::gfs::Level))> {
        let w = self.feeds.winds()?.wind_at(alt, pos.lat, pos.lon)?;
        let (sin, cos) = (w.from + 180.0 - heading).to_radians().sin_cos();
        Some((w.speed * cos, w.speed * sin, w.between))
    }
}

impl App {
    /// "Seattle now: 9 °C, light rain, wind from the south at 12 knots;
    /// 11:05 pm there".
    pub fn destination_line(&self, r: &skyfeeds::lookup::Route) -> String {
        let d = &r.destination;
        let city = d.city.clone().unwrap_or(d.name.clone());
        let u = &self.settings.units;
        let wx = self.metar_at(&d.icao).map(|m| {
            let mut v = Vec::new();
            if let Some(t) = m.temp_c {
                v.push(u.temp(t));
            }
            if let Some(w) = &m.weather {
                v.push(skyfeeds::words::weather(w));
            } else if let Some((cover, _)) = m.clouds.first() {
                v.push(skyfeeds::words::cloud(cover, None));
            }
            v.extend(skyfeeds::words::wind(m.wind_dir, m.wind_kt, m.gust_kt));
            v.join(", ")
        });
        let om = self.feeds.weather_at(d.pos);
        let om = om.known();
        let wx = wx.or_else(|| om.map(|w| w.plain()));
        let (off, zone) = match om {
            Some(w) => (w.utc_offset_s / 3600.0, w.zone_abbrev.clone()),
            None => self.local_offset(d.pos),
        };
        let clock = format!("{} {zone}", u.clock(self.now, off, false));
        match wx {
            Some(w) if !w.is_empty() => format!("{city} now: {w}; {clock} there"),
            _ => format!("{city}: {clock} there"),
        }
    }

    /// Hours from UTC at `p` and the zone's name: home's own zone near
    /// home, else the sun's time at its longitude (labelled so).
    pub fn local_offset(&self, p: skyfeeds::geo::LatLon) -> (f64, String) {
        if skyfeeds::geo::distance(p, self.settings.home) < 400_000.0 {
            return self.settings.offset(self.now);
        }
        let h = (p.lon / 15.0).round();
        (h, "by the sun".into())
    }
}

impl App {
    /// Below the selected plane: "Below: over Chula Vista, California ·
    /// Otay Lake" and a line about the landmark (Wikipedia), when known.
    pub fn below_words(&self) -> Option<(String, String)> {
        let tr = self.track(self.sel?)?;
        let pos = tr.at(self.now).pos;
        let town = self.feeds.below(pos);
        let mark = self
            .feeds
            .landmarks(pos)
            .known()
            .and_then(|v| v.first().cloned());
        let about = mark.as_ref().and_then(|m| {
            self.feeds.wiki_summary(&m.title).known().map(|s| {
                let first = s
                    .extract
                    .split(". ")
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if first.is_empty() || first.ends_with('.') {
                    first
                } else {
                    first + "."
                }
            })
        });
        let title = match (&town, &mark) {
            (Some(t), Some(m)) => format!("Below: {t} · {}", m.title),
            (Some(t), None) => format!("Below: {t}"),
            (None, Some(m)) => format!("Below: {}", m.title),
            (None, None) => return None,
        };
        let line = about.map_or(String::new(), |a| format!("{a} (Wikipedia)"));
        Some((title, line))
    }
}
