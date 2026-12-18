//! The card of anything picked that is not a plane or an airport (those
//! have the plane card and the airport board): what it is in plain
//! words, the numbers that matter in his units, when it was issued and
//! until when, whose data it is, and a page to open when there is one.

use crate::app::App;
use crate::pick::{Item, Shape, Src};
use crate::units::Units;
use skyfeeds::Source;
use skyfeeds::air::airspace::{Datum, Kind, Limit};
use skyfeeds::geo::{self, FT};
use skyfeeds::lookup::Answer;

const TEXT: u32 = 0xeef3fa;
const ACCENT: u32 = 0xffc857;
const WARN: u32 = 0xffb347;
const DIM: u32 = 0x9fb0c6;

pub struct Card {
    pub title: String,
    /// What it is, in a line or two (each with its colour).
    pub sub: Vec<(String, u32)>,
    pub rows: Vec<(String, String)>,
    /// Whose data it is.
    pub source: String,
    /// A page about it, and what that page is ("the NWS page").
    pub link: Option<(String, &'static str)>,
}

/// "SAN DIEGO" as "San Diego"; short all-capital words ("VIP") kept.
pub fn title_case(s: &str) -> String {
    if s.chars().any(char::is_lowercase) {
        return s.to_string();
    }
    // Letters said one by one stay capitals.
    const SAID: [&str; 12] = [
        "VIP", "TFR", "FAA", "NWS", "UAS", "SAR", "VOR", "NDB", "DME", "USA", "US", "NAS",
    ];
    let mut out = String::with_capacity(s.len());
    for (i, w) in s.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        if SAID.contains(&w) || (w.len() == 1 && w != "A") {
            out.push_str(w);
        } else {
            let mut cs = w.chars();
            if let Some(f) = cs.next() {
                out.extend(f.to_uppercase());
                for ch in cs {
                    out.extend(ch.to_lowercase());
                }
            }
        }
    }
    out
}

/// An airspace's floor or ceiling in his units: "the surface", "10,000
/// ft", "1,200 ft above the ground", "FL180 (about 18,000 ft)".
pub fn limit(u: &Units, l: &Limit) -> String {
    match l.datum {
        Datum::Ground if l.feet <= 0.0 => "the surface".into(),
        Datum::Ground => format!("{} above the ground", u.alt(l.feet * FT)),
        Datum::Msl => u.alt(l.feet * FT),
        Datum::Standard => format!("FL{:03.0} (about {})", l.feet / 100.0, u.alt(l.feet * FT)),
    }
}

/// Wave height in both units (sailors read either).
pub fn waves(_: &Units, m: f64) -> String {
    format!("{m:.1} m ({:.0} ft)", m / FT)
}

/// The clock at `t` (hours `off` from UTC), with the day when it is not
/// today: "6:05 pm" or "Tue 6:05 pm".
pub fn day_clock(u: &Units, t: f64, off: f64, now: f64) -> String {
    let day = |x: f64| ((x + off * 3600.0) / 86_400.0).floor() as i64;
    let clock = u.clock(t, off, false);
    let d = day(t);
    if d == day(now) {
        return clock;
    }
    // 1 January 1970 was a Thursday.
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    let name = DAYS.get(d.rem_euclid(7) as usize).copied().unwrap_or("");
    if (d - day(now)).abs() > 6 {
        format!("{} {clock}", skyfeeds::astro::date(t + off * 3600.0))
    } else {
        format!("{name} {clock}")
    }
}

impl App {
    /// "6:05 pm (in 2 h)" or "6:05 pm (35 min ago)", home time.
    pub fn when(&self, t: f64) -> String {
        let (off, _) = self.settings.offset(t);
        let c = day_clock(&self.settings.units, t, off, self.now);
        let d = t - self.now;
        if d.abs() < 60.0 {
            format!("{c} (now)")
        } else if d > 0.0 {
            format!("{c} (in {})", crate::units::span(d))
        } else {
            format!("{c} ({} ago)", crate::units::span(d))
        }
    }

    /// The card of `it`; none for planes and airports.
    pub fn card_of(&self, it: &Item) -> Option<Card> {
        let u = self.settings.units;
        let mut c = Card {
            title: it.name.clone(),
            sub: Vec::new(),
            rows: Vec::new(),
            source: String::new(),
            link: None,
        };
        let row = |c: &mut Card, k: &str, v: String| {
            if !v.is_empty() {
                c.rows.push((k.to_string(), v));
            }
        };
        let credit = |s: Source| s.credit().to_string();
        let heights = |base: Option<f64>, top: Option<f64>| match (base, top) {
            (Some(b), Some(t)) => format!("from {} to {}", u.alt(b * FT), u.alt(t * FT)),
            (None, Some(t)) => format!("up to {}", u.alt(t * FT)),
            (Some(b), None) => format!("above {}", u.alt(b * FT)),
            (None, None) => String::new(),
        };
        let from_until = |c: &mut Card, from: Option<f64>, until: Option<f64>| {
            if let Some(f) = from {
                row(
                    c,
                    if f > self.now { "Starts" } else { "Since" },
                    self.when(f),
                );
            }
            if let Some(t) = until {
                row(c, "Until", self.when(t));
            }
        };
        match &it.src {
            Src::Plane(_) | Src::Airport(_) => return None,
            Src::Metar(a) => {
                let m = a.get()?;
                let what = match m.category.as_deref() {
                    Some("VFR") => "Good flying weather (VFR): pilots can fly by sight",
                    Some("MVFR") => "Marginal (MVFR): low clouds or haze",
                    Some("IFR") => "Poor (IFR): pilots fly by instruments",
                    Some("LIFR") => "Very poor (LIFR): very low clouds or fog",
                    _ => "The airport's weather report",
                };
                c.title = format!("{} weather", m.station);
                c.sub.push((it.detail.clone(), TEXT));
                c.sub.push((
                    what.into(),
                    crate::convert::category_rgb(m.category.as_deref()),
                ));
                c.sub.push((m.plain(), DIM));
                if let Some(t) = m.temp_c {
                    row(&mut c, "Temperature", u.temp(t));
                }
                if let Some(d) = m.dewpoint_c {
                    row(&mut c, "Dew point", u.temp(d));
                }
                let kt = |k: f64| u.speed(k * geo::KT);
                let wind = match (m.wind_dir, m.wind_kt) {
                    (_, Some(s)) if s < 0.5 => "calm".to_string(),
                    (Some(d), Some(s)) => format!(
                        "from the {} at {}{}",
                        skyfeeds::words::direction(d),
                        kt(s),
                        m.gust_kt
                            .map(|g| format!(", gusting {}", kt(g)))
                            .unwrap_or_default()
                    ),
                    (None, Some(s)) => format!("variable at {}", kt(s)),
                    _ => String::new(),
                };
                row(&mut c, "Wind", wind);
                if let Some(v) = m.visibility_mi {
                    row(&mut c, "Visibility", u.dist(v * 1609.344));
                }
                if let Some(a) = m.altimeter_hpa {
                    row(
                        &mut c,
                        "Pressure",
                        format!("{a:.0} hPa ({:.2} inHg)", a * 0.02953),
                    );
                }
                row(&mut c, "Observed", self.when(m.time));
                row(&mut c, "Report", m.raw.clone());
                c.source = credit(Source::Metars);
                c.link = Some((
                    format!(
                        "https://aviationweather.gov/data/metar/?ids={}&decoded=yes",
                        m.station
                    ),
                    "the decoded report",
                ));
            }
            Src::Quake(a) => {
                let q = a.get()?;
                let size = match q.mag {
                    m if m < 3.0 => "minor: rarely felt",
                    m if m < 4.0 => "minor: felt by people nearby, little damage",
                    m if m < 5.0 => "light: felt widely, things rattle and fall",
                    m if m < 6.0 => "moderate: can damage weak buildings",
                    m if m < 7.0 => "strong: damage in towns near it",
                    _ => "major: serious damage over a wide area",
                };
                c.sub.push((q.place.clone(), TEXT));
                c.sub
                    .push((format!("Magnitude {:.1}, {size}", q.mag), ACCENT));
                if q.tsunami {
                    c.sub.push((
                        "USGS flags it for a possible tsunami: check NOAA tsunami.gov".into(),
                        WARN,
                    ));
                }
                row(&mut c, "When", self.when(q.time));
                row(&mut c, "Depth", u.dist(q.depth_km * 1000.0));
                if let Some(n) = q.felt.filter(|n| *n > 0) {
                    row(
                        &mut c,
                        "Felt by",
                        format!(
                            "{} people who told USGS",
                            crate::units::thousands(f64::from(n))
                        ),
                    );
                }
                if let Some(al) = &q.alert {
                    row(
                        &mut c,
                        "Alert",
                        format!("PAGER {al} (USGS's estimate of losses)"),
                    );
                }
                c.source = credit(Source::Quakes);
                c.link = Some((
                    format!("https://earthquake.usgs.gov/earthquakes/eventpage/{}", q.id),
                    "the USGS page",
                ));
            }
            Src::Fire(a) => {
                let x = a.get()?;
                c.sub.push((
                    "A hot spot a satellite saw: a wildfire, a farm or brush burn, a gas flare or industry".into(),
                    TEXT,
                ));
                if let Some(t) = x.time {
                    row(&mut c, "Seen", self.when(t));
                }
                row(
                    &mut c,
                    "Heat",
                    format!("{:.0} MW of fire radiative power", x.frp),
                );
                row(&mut c, "Confidence", x.confidence.clone());
                row(&mut c, "Pass", if x.day { "day" } else { "night" }.into());
                c.source = credit(Source::Fires);
                c.link = Some((
                    format!(
                        "https://firms.modaps.eosdis.nasa.gov/map/#d:24hrs;@{:.3},{:.3},11.0z",
                        x.pos.lon, x.pos.lat
                    ),
                    "the FIRMS fire map",
                ));
            }
            Src::HmsFire(a) => {
                let x = a.get()?;
                c.sub.push((
                    "A fire an analyst marked from satellite images, with the smoke it makes"
                        .into(),
                    TEXT,
                ));
                row(&mut c, "Seen", self.when(x.time));
                if let Some(p) = x.frp_mw {
                    row(&mut c, "Heat", format!("{p:.0} MW of fire radiative power"));
                }
                row(&mut c, "Satellite", x.satellite.clone());
                c.source = credit(Source::Smoke);
                c.link = Some((
                    "https://www.ospo.noaa.gov/products/land/hms.html".into(),
                    "NOAA's Hazard Mapping System",
                ));
            }
            Src::Smoke(a) => {
                let s = a.get()?;
                c.sub
                    .push((format!("Smoke from fires: {}", s.density.plain()), TEXT));
                from_until(&mut c, s.start, s.end);
                if let Some(sat) = &s.satellite {
                    row(&mut c, "Satellite", sat.clone());
                }
                c.source = credit(Source::Smoke);
                c.link = Some((
                    "https://www.ospo.noaa.gov/products/land/hms.html".into(),
                    "NOAA's Hazard Mapping System",
                ));
            }
            Src::Wildfire(a) => {
                let p = a.get()?;
                c.sub.push((
                    "The edge of a large wildfire, as mapped by the fire crews".into(),
                    TEXT,
                ));
                if let Some(x) = p.acres {
                    row(
                        &mut c,
                        "Size",
                        format!(
                            "{} acres ({:.0} square km)",
                            crate::units::thousands(x),
                            x * 0.004_046_86
                        ),
                    );
                }
                if let Some(x) = p.contained_pct {
                    row(&mut c, "Contained", format!("{x:.0}%"));
                }
                if let Some(t) = p.discovered {
                    row(&mut c, "Started", self.when(t));
                }
                if let Some(t) = p.mapped {
                    row(&mut c, "Mapped", self.when(t));
                }
                c.source = credit(Source::Wildfires);
                c.link = Some(("https://inciweb.wildfire.gov/".into(), "InciWeb"));
            }
            Src::Warning(a) => {
                let w = a.get()?;
                c.title = w.event.clone();
                if let Some(m) = skyfeeds::nws::meaning(&w.event) {
                    c.sub.push((m.to_string(), ACCENT));
                }
                if let Some(h) = &w.headline {
                    c.sub.push((h.clone(), TEXT));
                }
                row(&mut c, "Where", w.area_desc.clone());
                from_until(&mut c, w.onset, w.ends);
                row(
                    &mut c,
                    "How bad",
                    format!("{}, {}, {}", w.severity, w.urgency, w.certainty).to_lowercase(),
                );
                if let Some(i) = &w.instruction {
                    row(&mut c, "What to do", short(i, 260));
                }
                row(&mut c, "Details", short(&w.description, 360));
                row(&mut c, "Issued by", w.sender.clone());
                c.source = credit(Source::NwsAlerts);
                c.link = Some((
                    format!(
                        "https://forecast.weather.gov/MapClick.php?lat={:.4}&lon={:.4}",
                        it.at.lat, it.at.lon
                    ),
                    "the NWS forecast here",
                ));
            }
            Src::Airspace(a) => {
                let s = a.get()?;
                c.title = skyfeeds::air::airspace::title(&s.name);
                c.sub.push((
                    format!(
                        "From {} to {} here",
                        limit(&u, &s.floor),
                        limit(&u, &s.ceiling)
                    ),
                    ACCENT,
                ));
                c.sub.push((airspace_meaning(&s.kind).into(), TEXT));
                row(&mut c, "Kind", s.kind.plain());
                row(&mut c, "Floor", limit(&u, &s.floor));
                row(&mut c, "Ceiling", limit(&u, &s.ceiling));
                if let Some(h) = &s.hours {
                    row(&mut c, "Hours", h.clone());
                }
                if let Some(x) = &s.controller {
                    row(&mut c, "Controlled by", x.clone());
                }
                c.source = s.source.to_string();
                c.link = Some(match s.kind {
                    Kind::Class(_) => (
                        "https://en.wikipedia.org/wiki/Airspace_class_(United_States)".into(),
                        "Wikipedia on airspace classes",
                    ),
                    _ => (
                        "https://en.wikipedia.org/wiki/Special_use_airspace".into(),
                        "Wikipedia on special use airspace",
                    ),
                });
            }
            Src::Tfr(a) => {
                let t = a.get()?;
                c.title = match &t.name {
                    Some(n) if !n.is_empty() => format!("TFR: {}", title_case(n)),
                    _ => it.name.clone(),
                };
                c.sub.push((
                    format!("No flying here without permission, for {}", t.reason()),
                    ACCENT,
                ));
                let place = [t.city.clone(), t.state.clone()]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(", ");
                row(&mut c, "Where", title_case(&place));
                if let Some(x) = t.areas.first() {
                    row(
                        &mut c,
                        "Heights",
                        format!("from {} to {}", limit(&u, &x.floor), limit(&u, &x.ceiling)),
                    );
                }
                from_until(&mut c, t.from, t.until);
                if let Some(p) = &t.purpose {
                    row(&mut c, "Purpose", short(p, 200));
                }
                row(&mut c, "NOTAM", t.id.clone());
                c.source = credit(Source::Tfrs);
                c.link = Some((
                    format!(
                        "https://tfr.faa.gov/tfr3/?page=detail_{}",
                        t.id.replace('/', "_")
                    ),
                    "the FAA's TFR page",
                ));
            }
            Src::Cwa(a) => {
                let w = a.get()?;
                c.sub.push((
                    "A short-notice warning from an air traffic centre, for the next two hours"
                        .into(),
                    TEXT,
                ));
                c.sub.push((w.plain(), ACCENT));
                row(&mut c, "Heights", heights(w.base_ft, w.top_ft));
                from_until(&mut c, w.from, w.until);
                row(&mut c, "From", w.centre.clone());
                row(&mut c, "Text", short(&w.raw, 300));
                c.source = credit(Source::PilotReports);
                c.link = Some((
                    "https://aviationweather.gov/gfa/".into(),
                    "the AWC's forecast map",
                ));
            }
            Src::Hazard(a) => {
                let h = a.get()?;
                let what = match h.kind {
                    skyfeeds::wx::HazardKind::Sigmet | skyfeeds::wx::HazardKind::IntlSigmet => {
                        "A SIGMET: weather dangerous to every aircraft"
                    }
                    skyfeeds::wx::HazardKind::Airmet | skyfeeds::wx::HazardKind::GAirmet => {
                        "An AIRMET: weather that matters most to small planes"
                    }
                };
                c.sub.push((what.into(), TEXT));
                c.sub.push((h.plain(), ACCENT));
                row(&mut c, "Heights", heights(h.base_ft, h.top_ft));
                from_until(&mut c, h.from, h.to);
                if let Some(r) = &h.region {
                    row(&mut c, "Region", r.clone());
                }
                c.source = credit(Source::Hazards);
                c.link = Some((
                    match h.kind {
                        skyfeeds::wx::HazardKind::GAirmet => "https://aviationweather.gov/gairmet/",
                        _ => "https://aviationweather.gov/sigmet/",
                    }
                    .into(),
                    "the AWC's page",
                ));
            }
            Src::Airway(a) => {
                let w = a.get()?;
                c.sub.push((
                    "A published route between radio beacons: V (Victor) airways are below 18,000 ft, J (Jet) above; T and Q are their GPS twins".into(),
                    TEXT,
                ));
                row(&mut c, "Kind", w.kind.clone());
                if let Some(l) = &w.level {
                    row(&mut c, "Level", l.clone());
                }
                row(&mut c, "Heights", heights(w.min_ft, w.max_ft));
                let len: f64 = w
                    .path
                    .windows(2)
                    .filter_map(|p| Some(geo::distance(*p.first()?, *p.get(1)?)))
                    .sum();
                row(&mut c, "Length", u.dist(len));
                c.source = credit(Source::Navigation);
                c.link = Some((
                    "https://en.wikipedia.org/wiki/Airway_(aviation)".into(),
                    "Wikipedia on airways",
                ));
            }
            Src::Navaid(a) => {
                let n = a.get()?;
                c.sub.push((n.plain(), TEXT));
                c.sub.push((
                    "A radio beacon on the ground: planes steer by its signal".into(),
                    DIM,
                ));
                row(&mut c, "Kind", n.kind.clone());
                if let Some(f) = n.frequency_khz {
                    row(
                        &mut c,
                        "Frequency",
                        if f >= 10_000.0 {
                            format!("{:.2} MHz", f / 1000.0)
                        } else {
                            format!("{f:.0} kHz")
                        },
                    );
                }
                if let Some(e) = n.elevation_ft {
                    row(&mut c, "Elevation", u.alt(e * FT));
                }
                if let Some(ap) = &n.airport {
                    row(&mut c, "Airport", ap.clone());
                }
                c.source = credit(Source::Navigation);
                c.link = Some((
                    if n.kind.contains("VOR") {
                        "https://en.wikipedia.org/wiki/VHF_omnidirectional_range"
                    } else {
                        "https://en.wikipedia.org/wiki/Non-directional_beacon"
                    }
                    .into(),
                    "Wikipedia on beacons",
                ));
            }
            Src::Pirep(a) => {
                let r = a.get()?;
                c.sub.push((
                    "What a pilot flying here told air traffic control".into(),
                    TEXT,
                ));
                c.sub.push((r.plain(self.now), ACCENT));
                if let Some(x) = r.alt_ft {
                    row(&mut c, "Height", u.alt(x * FT));
                }
                if let Some(x) = &r.aircraft {
                    row(&mut c, "Aircraft", x.clone());
                }
                row(&mut c, "When", self.when(r.time));
                if let Some(t) = r.temp_c {
                    row(&mut c, "Air", u.temp(t));
                }
                row(&mut c, "Report", r.raw.clone());
                c.source = credit(Source::PilotReports);
                c.link = Some((
                    "https://aviationweather.gov/gfa/?tab=obs".into(),
                    "the AWC's report map",
                ));
            }
            Src::Flash(a) => {
                let x = a.get()?;
                c.sub.push((
                    "A lightning flash, seen from space by the GOES lightning mapper".into(),
                    TEXT,
                ));
                row(&mut c, "When", self.when(x.time));
                row(
                    &mut c,
                    "From home",
                    format!(
                        "{} {}",
                        u.dist(geo::distance(self.settings.home, x.pos)),
                        geo::compass(geo::bearing(self.settings.home, x.pos))
                    ),
                );
                c.source = credit(Source::Lightning);
                c.link = Some((
                    "https://www.goes-r.gov/spacesegment/glm.html".into(),
                    "the GOES lightning mapper",
                ));
            }
            Src::Sat(a) => {
                let s = a.get()?;
                let iss = s.norad == skyfeeds::orbit::ISS;
                c.sub.push((
                    if iss {
                        "The International Space Station: people live on it, and it is the brightest thing that moves across the night sky"
                    } else {
                        "A Starlink internet satellite: they pass in lines, like a string of pearls, after a launch"
                    }
                    .into(),
                    TEXT,
                ));
                if let Some(f) = s.at(self.now) {
                    row(&mut c, "Height", u.alt(f.alt_km * 1000.0));
                    row(&mut c, "Speed", u.speed(f.speed_kmh / 3.6));
                    row(
                        &mut c,
                        "Over",
                        self.feeds.below(f.at).unwrap_or_else(|| "the sea".into()),
                    );
                }
                let pass = self.feeds.passes().and_then(|v| {
                    v.iter()
                        .find(|p| p.norad == s.norad && p.set.unix > self.now)
                        .cloned()
                });
                match pass {
                    Some(p) => {
                        row(
                            &mut c,
                            "Next pass",
                            format!(
                                "{}: rises in the {}, highest {:.0}° in the {}, sets in the {}{}",
                                self.when(p.rise.unix),
                                p.rise.compass,
                                p.peak.elevation,
                                p.peak.compass,
                                p.set.compass,
                                if p.visible {
                                    p.magnitude
                                        .map(|m| format!("; you can see it (brightness {m:.1})"))
                                        .unwrap_or_else(|| "; you can see it".into())
                                } else {
                                    "; in daylight or shadow, not visible".into()
                                }
                            ),
                        );
                    }
                    None if iss => row(
                        &mut c,
                        "Next pass",
                        "none worth looking for in the next days".into(),
                    ),
                    None => {}
                }
                c.source = credit(Source::Satellites);
                c.link = Some((
                    format!("https://www.n2yo.com/satellite/?s={}", s.norad),
                    "its live track and passes",
                ));
            }
            Src::Storm(a) => {
                let s = a.get()?;
                c.title = s.plain().split(',').next().unwrap_or("").to_string();
                c.sub.push((s.plain(), ACCENT));
                match it.shape.as_ref() {
                    Shape::Area(_) => c.sub.push((
                        "The cone: where the centre will probably go. The storm is bigger than the cone".into(),
                        TEXT,
                    )),
                    Shape::Line(_) => c.sub.push(("The forecast track of its centre".into(), TEXT)),
                    _ => {}
                }
                row(&mut c, "Kind", s.class.clone());
                if let Some(w) = s.wind_kt {
                    row(&mut c, "Wind", u.speed(w * geo::KT));
                }
                if let Some(p) = s.pressure_mb {
                    row(&mut c, "Pressure", format!("{p:.0} mb"));
                }
                if let Some((d, v)) = s.moving {
                    row(
                        &mut c,
                        "Moving",
                        format!(
                            "{} at {}",
                            skyfeeds::words::direction(d),
                            u.speed(v * geo::KT)
                        ),
                    );
                }
                if let Some(t) = s.updated {
                    row(&mut c, "Updated", self.when(t));
                }
                c.source = credit(Source::Tropical);
                c.link = s.advisory_url.clone().map(|l| (l, "the advisory"));
            }
            Src::Buoy(a) => {
                let b = a.get()?;
                c.sub.push(("A NOAA weather buoy at sea".into(), TEXT));
                if let Some(w) = b.waves_m {
                    let mut s = waves(&u, w);
                    if let Some(p) = b.period_s {
                        s.push_str(&format!(", every {p:.0} s"));
                    }
                    if let Some(d) = b.waves_from {
                        s.push_str(&format!(", from the {}", skyfeeds::words::direction(d)));
                    }
                    row(&mut c, "Waves", s);
                }
                if let Some(w) = b.wind {
                    let mut s = u.speed(w);
                    if let Some(d) = b.wind_from {
                        s = format!("from the {} at {s}", skyfeeds::words::direction(d));
                    }
                    if let Some(g) = b.gust {
                        s.push_str(&format!(", gusting {}", u.speed(g)));
                    }
                    row(&mut c, "Wind", s);
                }
                if let Some(t) = b.water_c {
                    row(&mut c, "Water", u.temp(t));
                }
                if let Some(t) = b.air_c {
                    row(&mut c, "Air", u.temp(t));
                }
                if let Some(p) = b.pressure_hpa {
                    row(&mut c, "Pressure", format!("{p:.0} hPa"));
                }
                if let Some(v) = b.visibility_nmi {
                    row(&mut c, "Visibility", u.dist(v * geo::NM));
                }
                row(&mut c, "Observed", self.when(b.time));
                c.source = credit(Source::Buoys);
                c.link = Some((
                    format!(
                        "https://www.ndbc.noaa.gov/station_page.php?station={}",
                        b.id
                    ),
                    "the buoy's page",
                ));
            }
            Src::Tide(t) => {
                c.sub.push((
                    "The tide gauge in the bay: highs and lows ahead".into(),
                    TEXT,
                ));
                if let Some((at, m)) = t.level {
                    row(
                        &mut c,
                        "Water now",
                        format!("{} above the lowest low tide ({})", u.alt(m), self.when(at)),
                    );
                }
                for x in t.tides.iter().filter(|x| x.time > self.now).take(4) {
                    row(
                        &mut c,
                        if x.high { "High" } else { "Low" },
                        format!("{}, {}", self.when(x.time), u.alt(x.feet * FT)),
                    );
                }
                c.source = credit(Source::Tides);
                c.link = Some((
                    format!(
                        "https://tidesandcurrents.noaa.gov/stationhome.html?id={}",
                        t.station
                    ),
                    "the station's page",
                ));
            }
            Src::Volcano(a) => {
                let v = a.get()?;
                c.sub.push((format!("{}, {}", v.kind, v.country), TEXT));
                c.sub.push((short(&v.summary, 300), DIM));
                row(&mut c, "Report", v.period.clone());
                let ash = self.feeds.volcanic_ash();
                let tops: Vec<String> = ash
                    .iter()
                    .flat_map(|x| x.iter())
                    .filter(|x| x.volcano.eq_ignore_ascii_case(&v.volcano))
                    .filter_map(|x| x.top_ft)
                    .map(|t| u.alt(t * FT))
                    .collect();
                if let Some(t) = tops.first() {
                    row(&mut c, "Ash", format!("up to {t} (Washington VAAC)"));
                }
                c.source = credit(Source::Volcanoes);
                c.link = Some((v.link.clone(), "the Smithsonian's report"));
            }
            Src::Ash(a) => {
                let x = a.get()?;
                c.sub.push((
                    "Volcanic ash in the air: jets fly round it, it can stop their engines".into(),
                    WARN,
                ));
                row(&mut c, "Heights", heights(x.base_ft, x.top_ft));
                if let Some(t) = x.valid {
                    row(
                        &mut c,
                        if x.forecast_h > 0.0 {
                            "Forecast for"
                        } else {
                            "Seen"
                        },
                        self.when(t),
                    );
                }
                c.source = credit(Source::Volcanoes);
                c.link = Some((
                    "https://www.ssd.noaa.gov/VAAC/washington.html".into(),
                    "the Washington VAAC",
                ));
            }
            Src::Launch(a) => {
                let l = a.get()?;
                c.title = format!(
                    "{}: {}",
                    l.rocket,
                    if l.mission.is_empty() {
                        &l.name
                    } else {
                        &l.mission
                    }
                );
                if matches!(it.shape.as_ref(), Shape::Line(_)) {
                    c.sub
                        .push(("The way it will fly (estimated from its orbit)".into(), DIM));
                }
                let vis = l.visibility(self.settings.home);
                c.sub.push((vis.hint.clone(), ACCENT));
                row(&mut c, "When", self.when(l.net));
                if l.window_end > l.window_start + 60.0 {
                    let (off, _) = self.settings.offset(l.window_start);
                    row(
                        &mut c,
                        "Window",
                        format!(
                            "{} to {}",
                            day_clock(&u, l.window_start, off, self.now),
                            day_clock(&u, l.window_end, off, self.now)
                        ),
                    );
                }
                row(&mut c, "Status", l.status.clone());
                if let Some(p) = l.probability {
                    row(
                        &mut c,
                        "Weather",
                        format!("{p:.0}% chance it allows the launch"),
                    );
                }
                row(&mut c, "Rocket", format!("{} ({})", l.rocket, l.provider));
                row(
                    &mut c,
                    "From",
                    format!("{}, {}", l.pad.name, l.pad.location),
                );
                row(&mut c, "Orbit", l.orbit_name.clone());
                row(
                    &mut c,
                    "Heading",
                    format!(
                        "{} ({})",
                        skyfeeds::words::direction(l.ascent(50.0, 100.0).azimuth),
                        l.ascent(50.0, 100.0).note
                    ),
                );
                row(&mut c, "Mission", short(&l.description, 260));
                c.source = credit(Source::Launches);
                c.link = l.webcast.clone().map(|w| {
                    (
                        w,
                        if l.webcast_live {
                            "the live webcast"
                        } else {
                            "the webcast"
                        },
                    )
                });
            }
            Src::Aurora(a) => {
                let here = self.pick_ground.or(Some(self.centre()));
                if let Some(g) = here {
                    c.title = format!("Aurora chance here: {:.0}%", a.chance(g.lat, g.lon) * 100.0);
                }
                c.sub.push((
                    "The chance of seeing an aurora overhead in the next hour, from the solar wind reaching Earth now".into(),
                    TEXT,
                ));
                row(&mut c, "Strongest", format!("{:.0}%", a.peak() * 100.0));
                row(&mut c, "Observed", self.when(a.observed));
                row(&mut c, "For", self.when(a.forecast));
                if let Some(k) = self.feeds.space_weather().and_then(|s| s.kp_now) {
                    row(
                        &mut c,
                        "Kp",
                        format!("{:.1}: {}", k.kp, skyfeeds::space::kp_words(k.kp)),
                    );
                }
                c.source = credit(Source::Aurora);
                c.link = Some((
                    "https://www.swpc.noaa.gov/products/aurora-30-minute-forecast".into(),
                    "NOAA's aurora forecast",
                ));
            }
            Src::Landmark(m) => {
                match self.feeds.wiki_summary(&m.title) {
                    Answer::Known(s) => {
                        if let Some(d) = &s.description {
                            c.sub.push((d.clone(), ACCENT));
                        }
                        c.sub.push((short(&s.extract, 420), TEXT));
                        c.link = Some((s.link.clone(), "the Wikipedia article"));
                    }
                    Answer::Pending => c.sub.push(("Looking it up on Wikipedia...".into(), DIM)),
                    Answer::Unknown => {}
                }
                if c.link.is_none() {
                    c.link = Some((
                        format!("https://en.wikipedia.org/?curid={}", m.page_id),
                        "the Wikipedia article",
                    ));
                }
                c.source = "Wikipedia (CC BY-SA 4.0)".into();
            }
        }
        if !matches!(it.shape.as_ref(), Shape::Field) {
            let home = self.settings.home;
            let d = geo::distance(home, it.at);
            row(
                &mut c,
                "From home",
                if d < 1000.0 {
                    "here".into()
                } else {
                    format!("{} {}", u.dist(d), geo::compass(geo::bearing(home, it.at)))
                },
            );
        }
        Some(c)
    }
}

/// What an airspace means for a pilot, in a line.
fn airspace_meaning(k: &Kind) -> &'static str {
    match k {
        Kind::Class('B') => {
            "The busy airspace round a big airport: you need a clearance from air traffic control to enter"
        }
        Kind::Class('C') => {
            "Round a busy airport: pilots must be talking to approach control before they enter"
        }
        Kind::Class('D') => {
            "Round an airport with a tower: pilots call the tower before they enter"
        }
        Kind::Restricted => {
            "Firing ranges, missile tests and the like: no entry without permission while it is active"
        }
        Kind::Prohibited => "No flying at all",
        Kind::Moa => "Military training: other pilots may fly through, but watch out",
        Kind::Warning => "Military activity over the sea, beyond the 12-mile limit",
        Kind::Alert => "Lots of pilot training or unusual flying",
        Kind::Danger => "Activity dangerous to aircraft",
        _ => "Controlled airspace",
    }
}

/// `s` cut to about `n` characters, at a word.
fn short(s: &str, n: usize) -> String {
    let mut out = String::with_capacity(s.len().min(n + 4));
    let mut len = 0;
    let mut cut = false;
    for w in s.split_whitespace() {
        let wl = w.chars().count();
        if len + wl > n {
            cut = true;
            break;
        }
        if len > 0 {
            out.push(' ');
            len += 1;
        }
        out.push_str(w);
        len += wl;
    }
    if cut {
        out.push_str("...");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_read_well() {
        assert_eq!(title_case("SAN DIEGO CLASS B"), "San Diego Class B");
        assert_eq!(title_case("VIP"), "VIP");
        assert_eq!(title_case("Point Loma"), "Point Loma");
        assert_eq!(short("one two three four", 9), "one two...");
    }

    #[test]
    fn a_time_on_another_day_names_the_day() {
        let u = Units::default();
        // Noon on Sunday 15 November 2026 in San Diego (UTC-8).
        let now = 1_794_772_800.0;
        assert_eq!(day_clock(&u, now + 600.0, -8.0, now), "12:10 pm");
        assert_eq!(day_clock(&u, now + 86_400.0, -8.0, now), "Mon 12:00 pm");
        assert_eq!(
            day_clock(&u, now - 13.0 * 3600.0, -8.0, now),
            "Sat 11:00 pm"
        );
    }

    #[test]
    fn aurora_card_displays_percentages_not_fractions() {
        let dir = std::env::temp_dir().join(format!("skywatch-aurora-{}", std::process::id()));
        let feeds = skyfeeds::Feeds::start(skyfeeds::Config {
            cache: skyfeeds::net::Cache { dir },
            sources: Vec::new(),
            ..skyfeeds::Config::default()
        });
        let mut app = App::new(feeds, crate::settings::Settings::default());
        let json = br#"{"Observation Time":"2026-11-15T06:00:00Z","Forecast Time":"2026-11-15T06:30:00Z","coordinates":[[0,65,65],[10,70,82]]}"#;
        let res = skyfeeds::space::parse_ovation(json);
        assert!(res.is_ok(), "{res:?}");
        let Ok(aurora) = res else { return };
        let aurora = std::sync::Arc::new(aurora);
        app.pick_ground = Some(skyfeeds::geo::LatLon::new(65.0, 0.0));
        let item = Item::field("aurora", "Aurora chance".into(), 0x50ff90, Src::Aurora(aurora));
        let card = app.card_of(&item);
        assert!(card.is_some());
        if let Some(card) = card {
            assert_eq!(card.title, "Aurora chance here: 65%");
            assert!(card.rows.iter().any(|(k, v)| k == "Strongest" && v == "82%"), "{:?}", card.rows);
        }
    }
}
