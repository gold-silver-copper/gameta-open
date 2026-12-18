//! The weather, earth and space sources' place in the hub: what they hold,
//! how often they are asked, and the [`Feeds`] methods that read them.
//! The parsing lives in each source's module (`nws`, `tropical`, `smoke`,
//! `sea`, `openmeteo`, `volcano`, `below`, `satview`, `space`,
//! `launches`, `passes`, `planets`, `hrrr`, `mrms`).
//!
//! Two kinds of source: those polled on a cadence (alerts, storms,
//! smoke...), and those asked about a point on request (the weather at a
//! plane's destination, the landmarks below it), answered in the
//! background like the aircraft lookups: ask every frame, get
//! [`Answer::Pending`] until it is in.

use crate::below::{self, Landmark, Places, Summary};
use crate::geo::{self, LatLon};
use crate::lookup::Answer;
use crate::net::{self, Cache, Fail, now};
use crate::openmeteo::{self, Air, Weather};
use crate::{
    Feeds, Got, Hub, Ledger, Slot, Source, hrrr, launches, mrms, nws, passes, planets, run,
    satview, sea, smoke, space, tropical, volcano,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, Weak};

// ---------------------------------------------------------------- what is held

/// Answers to questions about points, kept `life` seconds and dropped when
/// nobody has asked for `forget` seconds.
pub(crate) struct Asks<V> {
    have: HashMap<String, (Answer<V>, f64, f64)>,
    queue: VecDeque<String>,
    life: f64,
    forget: f64,
}

impl<V> Asks<V> {
    fn new(life: f64, forget: f64) -> Asks<V> {
        Asks {
            have: HashMap::new(),
            queue: VecDeque::new(),
            life,
            forget,
        }
    }

    fn get(&mut self, key: &str, t: f64) -> Answer<V> {
        let (life, forget) = (self.life, self.forget);
        self.have.retain(|_, (_, _, asked)| t - *asked < forget);
        match self.have.get_mut(key) {
            Some((a, at, asked)) => {
                *asked = t;
                let a = a.clone();
                if t - *at > life
                    && !matches!(a, Answer::Pending)
                    && !self.queue.iter().any(|q| q == key)
                {
                    self.queue.push_back(key.to_string());
                }
                a
            }
            None => {
                self.have.insert(key.to_string(), (Answer::Pending, t, t));
                self.queue.push_front(key.to_string());
                while self.queue.len() > 32 {
                    if let Some(evicted) = self.queue.pop_back()
                        && self
                            .have
                            .get(&evicted)
                            .is_some_and(|(a, _, _)| matches!(a, Answer::Pending))
                    {
                        self.have.remove(&evicted);
                    }
                }
                Answer::Pending
            }
        }
    }

    fn next(&mut self) -> Option<String> {
        while let Some(k) = self.queue.pop_front() {
            if self.have.contains_key(&k) {
                return Some(k);
            }
        }
        None
    }

    fn answer(&mut self, key: &str, t: f64, a: Answer<V>) {
        if let Some(e) = self.have.get_mut(key) {
            // A failed refresh keeps what was known.
            if matches!(a, Answer::Unknown) && matches!(e.0, Answer::Known(_)) {
                e.1 = t;
                return;
            }
            e.0 = a;
            e.1 = t;
        }
    }

    fn len(&self) -> usize {
        self.have.len()
    }
}

/// A point rounded to `step` degrees, as a key ("32.70,-117.20").
fn key(p: LatLon, step: f64) -> String {
    let r = |x: f64| (x / step).round() * step;
    format!("{:.3},{:.3}", r(p.lat), r(wrap(p.lon)))
}

fn wrap(lon: f64) -> f64 {
    geo::wrap_lon(lon)
}

fn unkey(k: &str) -> Option<LatLon> {
    let (a, b) = k.split_once(',')?;
    Some(LatLon::new(a.parse().ok()?, b.parse().ok()?))
}

/// The tides at one station, and the water now.
#[derive(Clone, Debug, PartialEq)]
pub struct Tides {
    pub station: String,
    pub name: String,
    /// Highs and lows over the next two days.
    pub tides: Vec<sea::Tide>,
    /// (time, metres above mean lower low water).
    pub level: Option<(f64, f64)>,
}

/// The space weather now.
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceWeather {
    /// The 1-minute estimate's newest, and the 3-hour values (oldest
    /// first).
    pub kp_now: Option<space::Kp>,
    pub kp: Vec<space::Kp>,
    pub scales: Option<space::Scales>,
    /// Newest first.
    pub alerts: Vec<space::Alert>,
}

/// The NWS forecast for a point.
#[derive(Clone, Debug, PartialEq)]
pub struct Forecast {
    pub point: nws::Point,
    pub periods: Vec<nws::Period>,
}

/// Everything the weather, earth and space sources hold.
pub(crate) struct Store {
    alerts: Slot<Vec<nws::Alert>>,
    zones: Mutex<HashMap<String, Arc<nws::Zone>>>,
    forecasts: Mutex<Asks<Forecast>>,
    storms: Slot<Vec<tropical::Storm>>,
    smoke: Slot<Vec<smoke::Smoke>>,
    hms_fires: Slot<Vec<smoke::HmsFire>>,
    wildfires: Slot<Vec<smoke::Perimeter>>,
    weather: Mutex<Asks<Weather>>,
    air: Mutex<Asks<Air>>,
    buoys: Slot<Vec<sea::Buoy>>,
    tides: Slot<Tides>,
    ash: Slot<Vec<volcano::Ash>>,
    volcanoes: Slot<Vec<volcano::Activity>>,
    places: Slot<Places>,
    landmarks: Mutex<Asks<Vec<Landmark>>>,
    summaries: Mutex<Asks<Summary>>,
    satview: Slot<satview::SatView>,
    space: Slot<SpaceWeather>,
    aurora: Slot<space::Aurora>,
    launches: Slot<Vec<launches::Launch>>,
    passes: Slot<Vec<passes::Pass>>,
    hrrr: Slot<hrrr::Hrrr>,
    mrms: Slot<mrms::Mrms>,
    /// When the app last asked for each heavy source: they download only
    /// while it is shown.
    asked: Mutex<HashMap<Source, f64>>,
    /// States whose NWS alerts are fetched: home's and the view's.
    states: Mutex<Vec<String>>,
}

impl Default for Store {
    fn default() -> Store {
        Store {
            alerts: Slot::new(),
            zones: Mutex::new(HashMap::new()),
            forecasts: Mutex::new(Asks::new(1800.0, 3600.0)),
            storms: Slot::new(),
            smoke: Slot::new(),
            hms_fires: Slot::new(),
            wildfires: Slot::new(),
            weather: Mutex::new(Asks::new(1800.0, 3600.0)),
            air: Mutex::new(Asks::new(3600.0, 3600.0)),
            buoys: Slot::new(),
            tides: Slot::new(),
            ash: Slot::new(),
            volcanoes: Slot::new(),
            places: Slot::new(),
            landmarks: Mutex::new(Asks::new(30.0 * 86_400.0, 1800.0)),
            summaries: Mutex::new(Asks::new(30.0 * 86_400.0, 1800.0)),
            satview: Slot::new(),
            space: Slot::new(),
            aurora: Slot::new(),
            launches: Slot::new(),
            passes: Slot::new(),
            hrrr: Slot::new(),
            mrms: Slot::new(),
            asked: Mutex::new(HashMap::new()),
            states: Mutex::new(vec!["CA".into()]),
        }
    }
}

// ---------------------------------------------------------------- pacing

/// How often each source is asked, seconds.
pub(crate) fn every() -> [(Source, f64); 18] {
    [
        (Source::NwsAlerts, 300.0),
        (Source::NwsForecasts, 1.0),
        (Source::Tropical, 900.0),
        (Source::Smoke, 1800.0),
        (Source::Wildfires, 1800.0),
        (Source::OpenMeteo, 1.0),
        (Source::Buoys, 600.0),
        (Source::Tides, 3600.0),
        (Source::Volcanoes, 1800.0),
        (Source::Places, 7.0 * 86_400.0),
        (Source::Wikipedia, 1.0),
        (Source::SatView, 600.0),
        (Source::SpaceWeather, 300.0),
        (Source::Aurora, 600.0),
        (Source::Launches, 1800.0),
        (Source::Passes, 60.0),
        (Source::Hrrr, 300.0),
        (Source::Mrms, 120.0),
    ]
}

/// How old a source's data may be before it is stale, where its time is
/// the data's own rather than the fetch's.
pub(crate) fn stale_after(s: Source) -> Option<f64> {
    match s {
        // GIBS is 20 to 60 minutes behind the satellites.
        Source::SatView => Some(2.0 * 3600.0),
        // An hourly analysis, out about 55 minutes after its hour.
        Source::Hrrr => Some(3.0 * 3600.0),
        Source::Mrms => Some(900.0),
        _ => None,
    }
}

/// Sources answering on request: never stale.
pub(crate) fn on_request(s: Source) -> bool {
    matches!(
        s,
        Source::NwsForecasts | Source::OpenMeteo | Source::Wikipedia
    )
}

/// The faintest pass listed (estimated magnitude).
const NAKED_EYE: f64 = 4.0;

/// Open-Meteo's free tier allows 10,000 calls a day; this keeps under half.
const OPENMETEO_DAILY: f64 = 4000.0;

/// The User-Agent with a contact, which the NWS and Wikipedia ask for.
fn ua(hub: &Hub) -> String {
    let contact = hub.cfg.contact.as_deref().unwrap_or(crate::photo::CONTACT);
    format!("{} (+{contact})", net::USER_AGENT)
}

fn get(hub: &Hub, url: &str) -> Result<Vec<u8>, Fail> {
    let ua = ua(hub);
    net::get(url, &[("User-Agent", ua.as_str())])
}

/// `name` from the cache if younger than `max_age`, else fetched.
fn fresh(hub: &Hub, name: &str, max_age: f64, url: &str) -> Result<(Vec<u8>, f64), Fail> {
    hub.cfg.cache.fresh(name, max_age, || get(hub, url))
}

fn got(items: usize, updated: f64) -> Result<Got, Fail> {
    Ok(Got { items, updated })
}

/// The heavy sources (HRRR, MRMS, the satellite view) download only
/// while the app has asked for them in this long.
const SHOWN_FOR: f64 = 600.0;

fn wanted(hub: &Hub, s: Source) -> bool {
    hub.earth
        .asked
        .lock()
        .ok()
        .and_then(|a| a.get(&s).copied())
        .is_some_and(|t| now() - t < SHOWN_FOR)
}

/// A heavy source not asked for: quiet, and says so.
fn unwanted(hub: &Hub, s: Source) -> Result<Got, Fail> {
    hub.note(s, "not shown: fetched while the app asks for it".into());
    idle(hub, s, Ok::<_, ()>(hub.book(s, |b| b.items).unwrap_or(0)))
}

/// The view moved far: the view-following sources ask again soon.
pub(crate) fn moved(hub: &Hub) {
    hub.kick(Source::SatView, 30.0);
    hub.kick(Source::NwsAlerts, 60.0);
}

// ---------------------------------------------------------------- the pollers

pub(crate) fn start(w: &Weak<Hub>, cache: &Cache) {
    start_weather(w);
    start_earth(w, cache);
    start_grid(w);
    start_space(w);
}

fn start_weather(w: &Weak<Hub>) {
    // Alerts for the states of home and the view (each a few hundred KB),
    // and the shapes of the zones those without a polygon name (cached
    // for a month: they change once a year or so).
    run(w.clone(), Source::NwsAlerts, 300.0, |hub: &Hub| {
        let states = hub
            .earth
            .states
            .lock()
            .map(|s| s.clone())
            .unwrap_or_default();
        let mut all: Vec<nws::Alert> = Vec::new();
        let mut at = now();
        for st in &states {
            let url = format!("{}&area={st}", nws::ALERTS);
            let (b, t) = fresh(hub, &format!("nws/alerts-{st}.json"), 299.0, &url)?;
            at = at.min(t);
            all.extend(nws::parse_alerts(&b)?);
        }
        let mut seen = HashSet::new();
        all.retain(|a| seen.insert(a.id.clone()));
        let wanted: Vec<String> = all
            .iter()
            .filter(|a| a.areas.is_empty())
            .flat_map(|a| a.zones.iter().cloned())
            .collect();
        let mut fetched = 0;
        for z in wanted {
            let have = hub
                .earth
                .zones
                .lock()
                .map(|m| m.contains_key(&z))
                .unwrap_or(true);
            let Some(url) = nws::zone_url(&z).filter(|_| !have && fetched < 40) else {
                continue;
            };
            fetched += 1;
            match fresh(hub, &nws::zone_file(url), 30.0 * 86_400.0, url)
                .map_err(|e| e.to_string())
                .and_then(|(b, _)| nws::parse_zone(&b))
            {
                Ok(zone) => {
                    if let Ok(mut m) = hub.earth.zones.lock() {
                        m.insert(z, Arc::new(zone));
                    }
                }
                Err(e) => eprintln!("skyfeeds: nws zone {z}: {e}"),
            }
        }
        // Each alert carries the shapes of its zones.
        if let Ok(m) = hub.earth.zones.lock() {
            for a in all.iter_mut().filter(|a| a.areas.is_empty()) {
                a.areas = a
                    .zones
                    .iter()
                    .filter_map(|z| m.get(z))
                    .flat_map(|z| z.areas.iter().cloned())
                    .collect();
            }
        }
        all.sort_by_key(nws::Alert::rank);
        let n = all.len();
        hub.earth.alerts.set(all);
        got(n, at)
    });
    // Forecasts on request: the point's grid, then its periods.
    run(w.clone(), Source::NwsForecasts, 1.0, |hub: &Hub| {
        let Some(k) = hub.earth.forecasts.lock().ok().and_then(|mut a| a.next()) else {
            return idle(
                hub,
                Source::NwsForecasts,
                hub.earth.forecasts.lock().map(|a| a.len()),
            );
        };
        let answer = unkey(&k)
            .ok_or(Fail::Parse(format!("point {k}")))
            .and_then(|p| {
                let name = format!("nws/points/{}.json", k.replace(',', "_"));
                let (b, _) = fresh(hub, &name, 30.0 * 86_400.0, &nws::point_url(p))?;
                let point = nws::parse_point(&b)?;
                let fname = format!("nws/forecasts/{}.json", k.replace(',', "_"));
                let (b, _) = fresh(hub, &fname, 1799.0, &point.forecast)?;
                Ok(Forecast {
                    periods: nws::parse_forecast(&b)?,
                    point,
                })
            });
        let a = match answer {
            Ok(f) => Answer::Known(Arc::new(f)),
            // Outside the US: no NWS forecast (404).
            Err(Fail::Http(404, _)) => Answer::Unknown,
            Err(e) => {
                eprintln!("skyfeeds: nws forecast {k}: {e}");
                Answer::Unknown
            }
        };
        if let Ok(mut f) = hub.earth.forecasts.lock() {
            f.answer(&k, now(), a);
        }
        idle(
            hub,
            Source::NwsForecasts,
            hub.earth.forecasts.lock().map(|a| a.len()),
        )
    });
    // Tropical storms: NHC's list and each storm's cone and track (cached
    // per advisory), JTWC's warnings and their overlays.
    run(w.clone(), Source::Tropical, 900.0, |hub: &Hub| {
        let (b, at) = fresh(hub, "tropical/nhc.json", 899.0, tropical::NHC)?;
        let mut storms = tropical::parse_nhc(&b)?;
        match fresh(hub, "tropical/jtwc.rss", 899.0, tropical::JTWC)
            .map_err(|e| e.to_string())
            .and_then(|(b, _)| tropical::parse_jtwc(&b))
        {
            Ok(j) => storms.extend(j),
            Err(e) => eprintln!("skyfeeds: jtwc: {e}"),
        }
        for s in &mut storms {
            for url in [s.cone_kmz.clone(), s.track_kmz.clone()]
                .into_iter()
                .flatten()
            {
                let file = url.rsplit('/').next().unwrap_or("x").to_string();
                // JTWC's overlay keeps its name between warnings.
                let life = if s.centre == tropical::Centre::Jtwc {
                    899.0
                } else {
                    86_400.0
                };
                match fresh(hub, &format!("tropical/{file}"), life, &url)
                    .map_err(|e| e.to_string())
                    .and_then(|(b, _)| tropical::add_kmz(s, &b))
                {
                    Ok(()) => {}
                    Err(e) => eprintln!("skyfeeds: storm {}: {e}", s.id),
                }
            }
        }
        let n = storms.len();
        hub.earth.storms.set(storms);
        got(n, at)
    });
}

/// Drops the files under `dir` older than `age` seconds (the daily
/// files would pile up).
fn prune(cache: &Cache, dir: &str, age: f64) {
    let t = now();
    if let Ok(rd) = std::fs::read_dir(cache.path(dir)) {
        for e in rd.flatten() {
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .is_some_and(|m| t - m.as_secs_f64() > age);
            if old {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// An on-request source's quiet poll: how many answers it holds.
fn idle(hub: &Hub, s: Source, n: Result<usize, impl Sized>) -> Result<Got, Fail> {
    let updated = hub.book(s, |b| b.updated).flatten().unwrap_or(now());
    got(n.unwrap_or(0), updated)
}

fn start_earth(w: &Weak<Hub>, cache: &Cache) {
    // Smoke and the checked fires: today's file (filled in through the
    // day), else yesterday's.
    run(w.clone(), Source::Smoke, 1800.0, |hub: &Hub| {
        let t = now();
        prune(&hub.cfg.cache, "smoke", 3.0 * 86_400.0);
        let mut last = None;
        for day in [t, t - 86_400.0] {
            let name = format!("smoke/{}.kml", satview::iso(day).get(..10).unwrap_or(""));
            match fresh(hub, &name, 1799.0, &smoke::smoke_url(day))
                .and_then(|(b, at)| Ok((smoke::parse_smoke(&b)?, at)))
            {
                Ok((s, at)) if !s.is_empty() || day < t => {
                    let fname = format!(
                        "smoke/fires-{}.txt",
                        satview::iso(day).get(..10).unwrap_or("")
                    );
                    let fires = fresh(hub, &fname, 1799.0, &smoke::fires_url(day))
                        .map_err(|e| e.to_string())
                        .and_then(|(b, _)| smoke::parse_hms_fires(&b));
                    match fires {
                        Ok(f) => hub.earth.hms_fires.set(f),
                        Err(e) => eprintln!("skyfeeds: hms fires: {e}"),
                    }
                    let n = s.len();
                    hub.earth.smoke.set(s);
                    return got(n, at);
                }
                Ok(_) => {}
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or(Fail::Parse("hms: no smoke file".into())))
    });
    run(w.clone(), Source::Wildfires, 1800.0, |hub: &Hub| {
        let (b, at) = fresh(hub, "smoke/wfigs.geojson", 1799.0, smoke::WFIGS)?;
        let p = smoke::parse_wfigs(&b)?;
        let n = p.len();
        hub.earth.wildfires.set(p);
        got(n, at)
    });
    // Open-Meteo on request: the weather (and the local time) at a point,
    // and its air; within a daily budget.
    let ledger = Arc::new(Mutex::new(Ledger::load(cache, "openmeteo")));
    run(w.clone(), Source::OpenMeteo, 1.0, move |hub: &Hub| {
        let count = |hub: &Hub| {
            hub.earth.weather.lock().map(|a| a.len()).unwrap_or(0)
                + hub.earth.air.lock().map(|a| a.len()).unwrap_or(0)
        };
        let ask = hub
            .earth
            .weather
            .lock()
            .ok()
            .and_then(|mut a| a.next())
            .map(|k| (k, false))
            .or_else(|| {
                hub.earth
                    .air
                    .lock()
                    .ok()
                    .and_then(|mut a| a.next())
                    .map(|k| (k, true))
            });
        let Some((k, air)) = ask else {
            return idle(hub, Source::OpenMeteo, Ok::<_, ()>(count(hub)));
        };
        let p = unkey(&k).ok_or(Fail::Parse(format!("point {k}")))?;
        let url = if air {
            openmeteo::air_url(p)
        } else {
            openmeteo::forecast_url(p)
        };
        let b = crate::metered(
            hub,
            &ledger,
            OPENMETEO_DAILY,
            1.0,
            &url,
            &[("User-Agent", ua(hub).as_str())],
        );
        let t = now();
        if air {
            let a = match b
                .map_err(|e| e.to_string())
                .and_then(|b| openmeteo::parse_air(&b))
            {
                Ok(v) => Answer::Known(Arc::new(v)),
                Err(e) => {
                    eprintln!("skyfeeds: open-meteo air {k}: {e}");
                    Answer::Unknown
                }
            };
            if let Ok(mut q) = hub.earth.air.lock() {
                q.answer(&k, t, a);
            }
        } else {
            let a = match b
                .map_err(|e| e.to_string())
                .and_then(|b| openmeteo::parse_forecast(&b))
            {
                Ok(v) => Answer::Known(Arc::new(v)),
                Err(e) => {
                    eprintln!("skyfeeds: open-meteo {k}: {e}");
                    Answer::Unknown
                }
            };
            if let Ok(mut q) = hub.earth.weather.lock() {
                q.answer(&k, t, a);
            }
        }
        got(count(hub), t)
    });
    run(w.clone(), Source::Buoys, 600.0, |hub: &Hub| {
        let (b, at) = fresh(hub, "sea/ndbc.txt", 599.0, sea::NDBC)?;
        let v = sea::parse_ndbc(&b)?;
        let n = v.len();
        hub.earth.buoys.set(v);
        got(n, at)
    });
    run(w.clone(), Source::Tides, 3600.0, |hub: &Hub| {
        let st = sea::SAN_DIEGO_TIDES;
        let t = now();
        let (b, at) = fresh(
            hub,
            "sea/tides.json",
            3599.0,
            &sea::tides_url(st, t - 3.0 * 3600.0, 51),
        )?;
        let tides = sea::parse_tides(&b)?;
        let level = get(hub, &sea::level_url(st))
            .map_err(|e| e.to_string())
            .and_then(|b| sea::parse_level(&b));
        let (level, name) = match level {
            Ok((t, m, name)) => (Some((t, m)), name),
            Err(e) => {
                eprintln!("skyfeeds: water level: {e}");
                (None, String::new())
            }
        };
        let n = tides.len();
        hub.earth.tides.set(Tides {
            station: st.into(),
            name,
            tides,
            level,
        });
        got(n, at)
    });
    // Ash clouds of the advisories in the last day, and the week's
    // activity.
    run(w.clone(), Source::Volcanoes, 1800.0, |hub: &Hub| {
        let (b, at) = fresh(hub, "volcano/vaac.html", 1799.0, volcano::VAAC)?;
        let t = now();
        let mut ash = Vec::new();
        for a in volcano::parse_vaac_list(&b)?
            .into_iter()
            .filter(|a| t - a.issued < 86_400.0)
        {
            let file = a.kml.rsplit('/').next().unwrap_or("x").to_string();
            match fresh(hub, &format!("volcano/{file}"), f64::INFINITY, &a.kml)
                .map_err(|e| e.to_string())
                .and_then(|(b, _)| volcano::parse_ash(&b, &a))
            {
                Ok(v) => ash.extend(v),
                Err(e) => eprintln!("skyfeeds: vaac {}: {e}", a.volcano),
            }
        }
        match fresh(hub, "volcano/gvp.xml", 12.0 * 3600.0, volcano::GVP)
            .map_err(|e| e.to_string())
            .and_then(|(b, _)| volcano::parse_gvp(&b))
        {
            Ok(v) => hub.earth.volcanoes.set(v),
            Err(e) => eprintln!("skyfeeds: gvp: {e}"),
        }
        let n = ash.len();
        hub.earth.ash.set(ash);
        got(n, at)
    });
    // The towns, once a month (5.7 MB zipped).
    run(w.clone(), Source::Places, 7.0 * 86_400.0, |hub: &Hub| {
        let (a, _) = fresh(hub, "below/admin1.txt", 30.0 * 86_400.0, below::ADMIN1)?;
        let (b, at) = fresh(hub, "below/cities5000.zip", 30.0 * 86_400.0, below::CITIES)?;
        let p = below::parse_cities(&b, &below::parse_admin1(&a))?;
        let n = p.all.len();
        hub.earth.places.set(p);
        got(n, at)
    });
    // Wikipedia on request: landmarks near a point, then summaries.
    run(w.clone(), Source::Wikipedia, 1.0, |hub: &Hub| {
        let count = |hub: &Hub| {
            hub.earth.landmarks.lock().map(|a| a.len()).unwrap_or(0)
                + hub.earth.summaries.lock().map(|a| a.len()).unwrap_or(0)
        };
        if let Some(k) = hub.earth.landmarks.lock().ok().and_then(|mut a| a.next()) {
            let a = unkey(&k)
                .ok_or(Fail::Parse(format!("point {k}")))
                .and_then(|p| {
                    let name = format!("below/wiki-{}.json", k.replace(',', "_"));
                    let (b, _) = fresh(
                        hub,
                        &name,
                        30.0 * 86_400.0,
                        &below::geosearch_url(p, 10_000.0, 30),
                    )?;
                    Ok(below::parse_geosearch(&b)?)
                });
            let a = match a {
                Ok(v) => Answer::Known(Arc::new(v)),
                Err(e) => {
                    eprintln!("skyfeeds: wikipedia {k}: {e}");
                    Answer::Unknown
                }
            };
            if let Ok(mut q) = hub.earth.landmarks.lock() {
                q.answer(&k, now(), a);
            }
        } else if let Some(title) = hub.earth.summaries.lock().ok().and_then(|mut a| a.next()) {
            let a = match get(hub, &below::summary_url(&title))
                .map_err(|e| e.to_string())
                .and_then(|b| below::parse_summary(&b))
            {
                Ok(v) => Answer::Known(Arc::new(v)),
                Err(e) => {
                    eprintln!("skyfeeds: wikipedia summary {title}: {e}");
                    Answer::Unknown
                }
            };
            if let Ok(mut q) = hub.earth.summaries.lock() {
                q.answer(&title, now(), a);
            }
        }
        idle(hub, Source::Wikipedia, Ok::<_, ()>(count(hub)))
    });
    // The satellite view round the camera: the newest slot GIBS has.
    run(w.clone(), Source::SatView, 600.0, |hub: &Hub| {
        if !wanted(hub, Source::SatView) {
            return unwanted(hub, Source::SatView);
        }
        hub.note(Source::SatView, "shown: every 10 min".into());
        let v = hub.view();
        let t = now();
        let Some(bird) = satview::bird_for(v.centre) else {
            hub.note(
                Source::SatView,
                "no geostationary view here (Meteosat is not on GIBS)".into(),
            );
            return got(0, t);
        };
        let layer = satview::layer_for(bird, v.centre, t);
        let radius_km = (v.radius_nm * geo::NM / 1000.0 * 1.5).clamp(100.0, 1500.0);
        let bounds = satview::view_box(v.centre, radius_km);
        let mut last = None;
        for slot in satview::slots(t) {
            match get(hub, &satview::url(layer, bounds, 1024, 1024, slot))
                .and_then(|b| Ok(crate::imagery::decode_png(&b)?))
            {
                Ok(img) if !satview::is_blank(&img) => {
                    hub.earth.satview.set(satview::SatView {
                        satellite: bird.name,
                        layer,
                        time: slot,
                        bounds,
                        image: img,
                    });
                    return got(1, slot);
                }
                Ok(_) => {}
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or(Fail::Parse(format!(
            "gibs: no {layer} image in the last 90 minutes"
        ))))
    });
}

fn start_grid(w: &Weak<Hub>) {
    // HRRR: a new cycle each hour, out 50 to 60 minutes after its hour;
    // its rain comes in a file of its own a little later.
    run(w.clone(), Source::Hrrr, 300.0, |hub: &Hub| {
        if !wanted(hub, Source::Hrrr) {
            return unwanted(hub, Source::Hrrr);
        }
        hub.note(Source::Hrrr, "shown: each new hourly cycle".into());
        let t = now();
        if let Some(h) = hub.earth.hrrr.get()
            && t < h.time + 3600.0 + 50.0 * 60.0
            && h.field(hrrr::Which::PrecipRate).is_some()
        {
            return got(h.fields.len(), h.time);
        }
        let h = hrrr::fetch_latest(&hub.cfg.cache, t)?;
        let (n, at) = (h.fields.len(), h.time);
        hub.earth.hrrr.set(h);
        got(n, at)
    });
    // MRMS: a new map every two minutes.
    run(w.clone(), Source::Mrms, 120.0, |hub: &Hub| {
        if !wanted(hub, Source::Mrms) {
            return unwanted(hub, Source::Mrms);
        }
        hub.note(Source::Mrms, "shown: every 2 min".into());
        let m = mrms::fetch_latest(&hub.cfg.cache, now())?;
        let at = m.time;
        if hub.earth.mrms.get().is_none_or(|old| old.time < at) {
            hub.earth.mrms.set(m);
        }
        got(1, at)
    });
}

fn start_space(w: &Weak<Hub>) {
    run(w.clone(), Source::SpaceWeather, 300.0, |hub: &Hub| {
        let (b, at) = fresh(hub, "space/kp-1m.json", 299.0, space::KP_1M)?;
        let kp_now = space::parse_kp(&b)?.last().cloned();
        let part = |name: &str, max: f64, url: &str| {
            fresh(hub, name, max, url).map(|(b, _)| b).map_err(|e| {
                eprintln!("skyfeeds: swpc {name}: {e}");
                e
            })
        };
        let kp = part("space/kp-3h.json", 3599.0, space::KP_3H)
            .ok()
            .and_then(|b| space::parse_kp(&b).ok())
            .unwrap_or_default();
        let scales = part("space/scales.json", 299.0, space::SCALES)
            .ok()
            .and_then(|b| space::parse_scales(&b).ok());
        let alerts = part("space/alerts.json", 299.0, space::ALERTS)
            .ok()
            .and_then(|b| space::parse_alerts(&b).ok())
            .unwrap_or_default();
        let n = alerts.len();
        hub.earth.space.set(SpaceWeather {
            kp_now,
            kp,
            scales,
            alerts,
        });
        got(n, at)
    });
    run(w.clone(), Source::Aurora, 600.0, |hub: &Hub| {
        let (b, at) = fresh(hub, "space/ovation.json", 599.0, space::OVATION)?;
        let a = space::parse_ovation(&b)?;
        hub.earth.aurora.set(a);
        got(1, at)
    });
    // Launch Library 2 allows 15 anonymous requests an hour: two.
    run(w.clone(), Source::Launches, 1800.0, |hub: &Hub| {
        let (b, at) = fresh(hub, "space/launches.json", 1799.0, launches::UPCOMING)?;
        let l = launches::parse_launches(&b)?;
        let n = l.len();
        hub.earth.launches.set(l);
        got(n, at)
    });
    // The visible passes over home in the next two days, of the bright
    // ones (the stations and CelesTrak's "visual" group): worked out again
    // every half hour, when new elements come, or when home moves.
    let mut done: Option<(f64, usize, LatLon)> = None;
    run(w.clone(), Source::Passes, 60.0, move |hub: &Hub| {
        let Some(sats) = hub.satellites.get() else {
            return Err(Fail::Net("waiting for the satellites".into()));
        };
        let (t, home) = (now(), hub.view().home);
        if let Some((at, n, h)) = done
            && t - at < 1800.0
            && n == sats.len()
            && h == home
        {
            return got(hub.book(Source::Passes, |b| b.items).unwrap_or(0), at);
        }
        let mut p: Vec<passes::Pass> = sats
            .iter()
            .filter(|s| matches!(s.group, "stations" | "visual"))
            .flat_map(|s| passes::passes(s, home, t, 48.0, 10.0))
            // Seen with the eye from a suburb: magnitude 4 or brighter.
            .filter(|p| p.visible && p.magnitude.is_some_and(|m| m <= NAKED_EYE))
            .collect();
        p.sort_by(|a, b| a.rise.unix.total_cmp(&b.rise.unix));
        done = Some((t, sats.len(), home));
        let n = p.len();
        hub.note(
            Source::Passes,
            "the bright satellites over home, the next 48 h".into(),
        );
        hub.earth.passes.set(p);
        got(n, t)
    });
}

// ---------------------------------------------------------------- reading

impl Feeds {
    fn store(&self) -> &Store {
        &self.hub.earth
    }

    /// The NWS alerts in force round home and the view, warnings first;
    /// each has its areas (its own polygon, or its zones' shapes once
    /// fetched).
    pub fn weather_alerts(&self) -> Option<Arc<Vec<nws::Alert>>> {
        self.store().alerts.get()
    }

    /// The alerts in force at `p`.
    pub fn alerts_at(&self, p: LatLon) -> Vec<nws::Alert> {
        let t = now();
        self.weather_alerts()
            .map(|a| {
                a.iter()
                    .filter(|a| a.active(t) && a.covers(p))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Which US states' alerts to fetch ("CA", "AZ"; marine areas like
    /// "PZ" work too).
    pub fn set_alert_states(&self, states: &[&str]) {
        if let Ok(mut s) = self.store().states.lock() {
            *s = states.iter().map(|s| s.to_ascii_uppercase()).collect();
        }
        self.hub.kick(Source::NwsAlerts, 10.0);
    }

    /// The NWS forecast at `p` (US only; Unknown elsewhere).
    pub fn nws_forecast(&self, p: LatLon) -> Answer<Forecast> {
        self.store()
            .forecasts
            .lock()
            .map(|mut a| a.get(&key(p, 0.02), now()))
            .unwrap_or(Answer::Pending)
    }

    /// The tropical storms in force, with their cones and tracks.
    pub fn storms(&self) -> Option<Arc<Vec<tropical::Storm>>> {
        self.store().storms.get()
    }

    pub fn smoke(&self) -> Option<Arc<Vec<smoke::Smoke>>> {
        self.store().smoke.get()
    }
    pub fn hms_fires(&self) -> Option<Arc<Vec<smoke::HmsFire>>> {
        self.store().hms_fires.get()
    }
    pub fn wildfires(&self) -> Option<Arc<Vec<smoke::Perimeter>>> {
        self.store().wildfires.get()
    }

    /// The weather now and for two days at `p` (to a tenth of a degree),
    /// with its local time: Open-Meteo, anywhere.
    pub fn weather_at(&self, p: LatLon) -> Answer<Weather> {
        self.store()
            .weather
            .lock()
            .map(|mut a| a.get(&key(p, 0.1), now()))
            .unwrap_or(Answer::Pending)
    }

    pub fn air_at(&self, p: LatLon) -> Answer<Air> {
        self.store()
            .air
            .lock()
            .map(|mut a| a.get(&key(p, 0.25), now()))
            .unwrap_or(Answer::Pending)
    }

    pub fn buoys(&self) -> Option<Arc<Vec<sea::Buoy>>> {
        self.store().buoys.get()
    }

    /// The buoys within `km` of `p` reporting in the last three hours,
    /// nearest first.
    pub fn buoys_near(&self, p: LatLon, km: f64) -> Vec<(sea::Buoy, f64)> {
        let t = now();
        let mut v: Vec<(sea::Buoy, f64)> = self
            .buoys()
            .map(|b| {
                b.iter()
                    .filter(|b| t - b.time < 3.0 * 3600.0)
                    .map(|b| (b.clone(), geo::distance(p, b.at)))
                    .filter(|(_, d)| *d <= km * 1000.0)
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v
    }

    pub fn tides(&self) -> Option<Arc<Tides>> {
        self.store().tides.get()
    }

    /// Ash clouds observed and forecast (the Americas).
    pub fn volcanic_ash(&self) -> Option<Arc<Vec<volcano::Ash>>> {
        self.store().ash.get()
    }
    /// The week's volcanic activity, worldwide.
    pub fn volcanoes(&self) -> Option<Arc<Vec<volcano::Activity>>> {
        self.store().volcanoes.get()
    }

    pub fn places(&self) -> Option<Arc<Places>> {
        self.store().places.get()
    }

    /// What is below `p` in words: "over Chula Vista, California", "12 km
    /// north of Tijuana, Baja California"; none until the towns are in, or
    /// over empty places.
    pub fn below(&self, p: LatLon) -> Option<String> {
        self.places()?.describe(p)
    }

    /// Wikipedia's articles within 10 km of `p` (to a twentieth of a
    /// degree), nearest to the rounded point first.
    pub fn landmarks(&self, p: LatLon) -> Answer<Vec<Landmark>> {
        self.store()
            .landmarks
            .lock()
            .map(|mut a| a.get(&key(p, 0.05), now()))
            .unwrap_or(Answer::Pending)
    }

    /// An article's summary (by its title, as `landmarks` gives it).
    pub fn wiki_summary(&self, title: &str) -> Answer<Summary> {
        self.store()
            .summaries
            .lock()
            .map(|mut a| a.get(title, now()))
            .unwrap_or(Answer::Pending)
    }

    /// Notes that the app shows `s`: the first ask fetches at once.
    fn shown(&self, s: Source) {
        let t = now();
        let first = self
            .store()
            .asked
            .lock()
            .map(|mut a| a.insert(s, t).is_none_or(|was| t - was > SHOWN_FOR))
            .unwrap_or(false);
        if first {
            self.hub.kick(s, 0.0);
        }
    }

    /// The newest geostationary image round the view (fetched while
    /// asked for: call it every frame it is shown).
    pub fn satellite_view(&self) -> Option<Arc<satview::SatView>> {
        self.shown(Source::SatView);
        self.store().satview.get()
    }

    /// NOAA's HRRR analysis over the US (3 km, hourly): winds aloft,
    /// cloud, ceiling, visibility, rain, gusts and a turbulence index.
    /// About 18 MB a cycle and 160 MB held, so it is fetched only while
    /// asked for: call it every frame it is used.
    pub fn hrrr(&self) -> Option<Arc<hrrr::Hrrr>> {
        self.shown(Source::Hrrr);
        self.store().hrrr.get()
    }

    /// NOAA's MRMS radar mosaic over the US (1 km, every 2 minutes; 1.2 MB
    /// a map): fetched only while asked for, so call it every frame the
    /// radar is shown. RainViewer stays the radar elsewhere.
    pub fn mrms(&self) -> Option<Arc<mrms::Mrms>> {
        self.shown(Source::Mrms);
        self.store().mrms.get()
    }

    pub fn space_weather(&self) -> Option<Arc<SpaceWeather>> {
        self.store().space.get()
    }
    pub fn aurora(&self) -> Option<Arc<space::Aurora>> {
        self.store().aurora.get()
    }
    /// The next launches worldwide, soonest first; see
    /// [`launches::near`] and [`launches::Launch::visibility`].
    pub fn launches(&self) -> Option<Arc<Vec<launches::Launch>>> {
        self.store().launches.get()
    }
    /// The passes of the bright satellites over home in the next two days
    /// that the eye can see (sunlit, in a dark sky, estimated magnitude 4
    /// or brighter), in time order.
    pub fn passes(&self) -> Option<Arc<Vec<passes::Pass>>> {
        self.store().passes.get()
    }

    /// The planets from home at `t`, brightest first (computed).
    pub fn planets(&self, t: f64) -> Vec<planets::Sighting> {
        planets::sky(self.home(), t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_answer_refresh_and_forget() {
        let mut a: Asks<u32> = Asks::new(100.0, 1000.0);
        assert_eq!(a.get("k", 0.0), Answer::Pending);
        assert_eq!(a.get("k", 1.0), Answer::Pending);
        assert_eq!(a.next().as_deref(), Some("k"));
        assert_eq!(a.next(), None, "asked once");
        a.answer("k", 2.0, Answer::Known(Arc::new(7)));
        assert_eq!(a.get("k", 50.0), Answer::Known(Arc::new(7)));
        assert_eq!(a.next(), None, "still fresh");
        assert_eq!(
            a.get("k", 200.0),
            Answer::Known(Arc::new(7)),
            "stale: kept while refreshed"
        );
        assert_eq!(a.next().as_deref(), Some("k"));
        a.answer("k", 201.0, Answer::Unknown);
        assert_eq!(
            a.get("k", 202.0),
            Answer::Known(Arc::new(7)),
            "a failed refresh keeps it"
        );
        a.get("other", 2000.0);
        assert_eq!(a.len(), 1, "k forgotten after nobody asked");
    }

    #[test]
    fn keys_round_trip() {
        let k = key(LatLon::new(32.7336, -117.1897), 0.1);
        assert_eq!(k, "32.700,-117.200");
        assert_eq!(unkey(&k), Some(LatLon::new(32.7, -117.2)));
        assert_eq!(key(LatLon::new(0.0, 190.0), 0.5), "0.000,-170.000");
    }

    #[test]
    fn asks_queue_overflow_does_not_strand_pending_keys() {
        let mut a: Asks<u32> = Asks::new(100.0, 1000.0);
        for i in 0..40 {
            assert_eq!(a.get(&format!("k{i}"), 0.0), Answer::Pending);
        }
        assert_eq!(a.next().as_deref(), Some("k39"), "newest request served first");
        // Evicted pending key k0 was removed so re-asking enqueues it again.
        assert_eq!(a.get("k0", 1.0), Answer::Pending);
        assert_eq!(a.next().as_deref(), Some("k0"));
    }

    #[test]
    fn every_source_is_paced() {
        for (s, e) in every() {
            assert!(e > 0.0 && Source::ALL.contains(&s), "{s:?}");
        }
    }
}
