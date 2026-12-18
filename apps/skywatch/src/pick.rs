//! Pointing at things. Every layer SKYWATCH draws gives its items here,
//! each with its shape (a point, an area with holes, a line or a field)
//! and a way back to its data; one picking path finds what is under the
//! pointer (points and lines by screen distance, areas by the place under
//! the pointer), orders it (planes, points, lines, then areas, smallest
//! first), and [`crate::card`] explains each one in plain words.

use crate::app::App;
use skyfeeds::geo::{self, LatLon};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

/// What kind of shape an item is, in the order a chooser lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Plane,
    Point,
    Line,
    Area,
}

#[derive(Clone, Debug)]
pub enum Shape {
    Point {
        at: LatLon,
        alt_m: f64,
    },
    /// Polygons, each its outer ring then its holes.
    Area(Vec<Vec<Vec<LatLon>>>),
    Line(Vec<LatLon>),
    /// A value everywhere (the aurora's chance): picked where it is high.
    Field,
}

/// One element of a feed's list (the list stays shared, not copied).
pub struct At<T>(pub Arc<Vec<T>>, pub usize);

impl<T> Clone for At<T> {
    fn clone(&self) -> Self {
        At(self.0.clone(), self.1)
    }
}

impl<T> At<T> {
    pub fn get(&self) -> Option<&T> {
        self.0.get(self.1)
    }
}

use skyfeeds::air::{airspace, nav, reports, tfr};
use skyfeeds::{below, glm, launches, nws, orbit, sea, smoke, space, tropical, volcano, world, wx};

/// Where an item's data is.
#[derive(Clone)]
pub enum Src {
    Plane(u32),
    Airport(String),
    Metar(At<wx::Metar>),
    Quake(At<world::Quake>),
    Fire(At<world::Fire>),
    HmsFire(At<smoke::HmsFire>),
    Smoke(At<smoke::Smoke>),
    Wildfire(At<smoke::Perimeter>),
    Warning(At<nws::Alert>),
    Airspace(At<airspace::Airspace>),
    Tfr(At<tfr::Tfr>),
    Cwa(At<reports::Cwa>),
    Hazard(At<wx::Hazard>),
    Airway(At<nav::Airway>),
    Navaid(At<nav::Navaid>),
    Pirep(At<reports::Report>),
    Flash(At<glm::Flash>),
    Sat(At<orbit::Satellite>),
    Storm(At<tropical::Storm>),
    Buoy(At<sea::Buoy>),
    Tide(Arc<skyfeeds::earth::Tides>),
    Volcano(At<volcano::Activity>),
    Ash(At<volcano::Ash>),
    Launch(At<launches::Launch>),
    Aurora(Arc<space::Aurora>),
    Landmark(below::Landmark),
}

/// Something SKYWATCH draws that can be pointed at.
#[derive(Clone)]
pub struct Item {
    /// The layer it belongs to (its on/off switch).
    pub layer: &'static str,
    /// Stays the same while the feed refreshes it.
    pub key: String,
    pub name: String,
    /// A few words for lists: where, or what.
    pub detail: String,
    pub until: Option<f64>,
    /// Where to fly to, and to measure from.
    pub at: LatLon,
    pub shape: Arc<Shape>,
    /// Latitudes, and longitudes as offsets from `at` (so a shape across
    /// the antimeridian has a box too).
    lat: [f64; 2],
    dlon: [f64; 2],
    /// How big it is across, km.
    pub extent_km: f64,
    pub rgb: u32,
    pub src: Src,
}

impl Item {
    pub fn class(&self) -> Class {
        match (&self.src, self.shape.as_ref()) {
            (Src::Plane(_), Shape::Point { .. }) => Class::Plane,
            (_, Shape::Point { .. }) => Class::Point,
            (_, Shape::Line(_)) => Class::Line,
            (_, Shape::Area(_) | Shape::Field) => Class::Area,
        }
    }

    pub fn same(&self, o: &Item) -> bool {
        self.layer == o.layer && self.key == o.key
    }

    /// Whether `p` can be inside its box (`pad` degrees round it).
    fn near(&self, p: LatLon, pad: f64) -> bool {
        let d = geo::wrap_lon(p.lon - self.at.lon);
        let [lo, hi] = self.lat;
        let [w, e] = self.dlon;
        let k = p.lat.to_radians().cos().max(0.05);
        p.lat >= lo - pad && p.lat <= hi + pad && d >= w - pad / k && d <= e + pad / k
    }

    pub fn point(
        layer: &'static str,
        key: String,
        name: String,
        at: LatLon,
        alt_m: f64,
        rgb: u32,
        src: Src,
    ) -> Item {
        Item {
            layer,
            key,
            name,
            detail: String::new(),
            until: None,
            at,
            shape: Arc::new(Shape::Point { at, alt_m }),
            lat: [at.lat, at.lat],
            dlon: [0.0, 0.0],
            extent_km: 0.0,
            rgb,
            src,
        }
    }

    /// An area of `polys` (outer ring, then holes); none if it has no ring.
    pub fn area(
        layer: &'static str,
        key: String,
        name: String,
        polys: Vec<Vec<Vec<LatLon>>>,
        rgb: u32,
        src: Src,
    ) -> Option<Item> {
        let outer: Vec<LatLon> = polys
            .iter()
            .filter_map(|p| p.first())
            .flatten()
            .copied()
            .collect();
        let mut it = Item::line_like(layer, key, name, &outer, rgb, src)?;
        it.shape = Arc::new(Shape::Area(polys));
        Some(it)
    }

    pub fn line(
        layer: &'static str,
        key: String,
        name: String,
        path: Vec<LatLon>,
        rgb: u32,
        src: Src,
    ) -> Option<Item> {
        let mut it = Item::line_like(layer, key, name, &path, rgb, src)?;
        it.shape = Arc::new(Shape::Line(path));
        Some(it)
    }

    /// The box, middle and size of `pts` (the shape is set after).
    fn line_like(
        layer: &'static str,
        key: String,
        name: String,
        pts: &[LatLon],
        rgb: u32,
        src: Src,
    ) -> Option<Item> {
        let first = *pts.first()?;
        let (mut lat, mut dlon) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN]);
        for p in pts {
            let d = geo::wrap_lon(p.lon - first.lon);
            lat = [lat[0].min(p.lat), lat[1].max(p.lat)];
            dlon = [dlon[0].min(d), dlon[1].max(d)];
        }
        let at = LatLon::new(
            (lat[0] + lat[1]) * 0.5,
            geo::wrap_lon(first.lon + (dlon[0] + dlon[1]) * 0.5),
        );
        let shift = geo::wrap_lon(first.lon - at.lon);
        let dlon = [dlon[0] + shift, dlon[1] + shift];
        let k = at.lat.to_radians().cos().abs();
        let extent_km = ((lat[1] - lat[0]) * 111.0).max((dlon[1] - dlon[0]) * 111.0 * k);
        Some(Item {
            layer,
            key,
            name,
            detail: String::new(),
            until: None,
            at,
            shape: Arc::new(Shape::Field),
            lat,
            dlon,
            extent_km,
            rgb,
            src,
        })
    }

    pub fn with(mut self, detail: impl Into<String>, until: Option<f64>) -> Item {
        self.detail = detail.into();
        self.until = until;
        self
    }

    /// A field over the whole Earth.
    pub fn field(layer: &'static str, name: String, rgb: u32, src: Src) -> Item {
        Item {
            layer,
            key: layer.to_string(),
            name,
            detail: String::new(),
            until: None,
            at: LatLon::new(0.0, 0.0),
            shape: Arc::new(Shape::Field),
            lat: [-90.0, 90.0],
            dlon: [-180.0, 180.0],
            extent_km: 40_000.0,
            rgb,
            src,
        }
    }
}

// ------------------------------------------------------------- geometry

/// Whether `p` is inside `ring` (even-odd, in longitudes taken round `p`,
/// so a ring across the antimeridian works).
pub fn ring_has(ring: &[LatLon], p: LatLon) -> bool {
    let Some(first) = ring.first() else {
        return false;
    };
    if ring.len() < 3 {
        return false;
    }
    // The ring's longitudes made continuous (round the antimeridian), and
    // `p` taken to the same side as the ring's middle.
    let (mut prev, mut x) = (first.lon, first.lon);
    let pts: Vec<(f64, f64)> = ring
        .iter()
        .map(|q| {
            x += geo::wrap_lon(q.lon - prev);
            prev = q.lon;
            (x, q.lat)
        })
        .collect();
    let (lo, hi) = pts.iter().fold((f64::MAX, f64::MIN), |(lo, hi), q| {
        (lo.min(q.0), hi.max(q.0))
    });
    let mid = (lo + hi) * 0.5;
    let px = mid + geo::wrap_lon(p.lon - mid);
    let mut inside = false;
    let mut b = pts.last().copied().unwrap_or((0.0, 0.0));
    for a in &pts {
        if (a.1 > p.lat) != (b.1 > p.lat) {
            let cx = a.0 + (p.lat - a.1) * (b.0 - a.0) / (b.1 - a.1);
            if cx > px {
                inside = !inside;
            }
        }
        b = *a;
    }
    inside
}

/// Whether `p` is in the polygon: in its outer ring and none of its holes.
pub fn poly_has(poly: &[Vec<LatLon>], p: LatLon) -> bool {
    let mut rings = poly.iter();
    rings.next().is_some_and(|outer| ring_has(outer, p)) && !rings.any(|h| ring_has(h, p))
}

/// The distance from `p` to the segment `a`-`b`, pixels.
pub fn seg_px(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let k = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (x, y) = (a[0] + dx * k, a[1] + dy * k);
    ((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt()
}

/// The order things under the pointer are listed in: planes, then
/// points, then lines (each nearest first), then areas (smallest first:
/// the most particular one).
pub fn rank(a: (Class, f64), b: (Class, f64)) -> Ordering {
    a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
}

// ------------------------------------------------------------- the lists

/// A layer's items, and what they were made from.
#[derive(Default)]
pub struct Cache {
    lists: HashMap<&'static str, (usize, f64, Arc<Vec<Item>>)>,
}

fn ptr<T>(a: &Arc<T>) -> usize {
    Arc::as_ptr(a) as *const () as usize
}

/// The layers whose items can be pointed at, in the layer panel's sense.
pub const PICKABLE: &[&str] = &[
    "aircraft",
    "path",
    "world",
    "airports",
    "metars",
    "quakes",
    "fires",
    "smoke",
    "wildfires",
    "nws_alerts",
    "airspace",
    "tfrs",
    "cwas",
    "hazards",
    "airways",
    "navaids",
    "pireps",
    "lightning",
    "satellites",
    "storms",
    "buoys",
    "volcanoes",
    "launches",
    "aurora",
    "landmarks",
];

/// "San Diego County Mountains; Coastal Areas" as its first part.
fn first_part(s: &str) -> String {
    s.split([';', ',']).next().unwrap_or("").trim().to_string()
}

fn rings(v: &[Vec<LatLon>]) -> Vec<Vec<Vec<LatLon>>> {
    v.iter()
        .filter(|r| r.len() >= 3)
        .map(|r| vec![r.clone()])
        .collect()
}

impl App {
    /// The layers that are on (or fading), of those with items.
    pub fn pickable_on(&self) -> Vec<&'static str> {
        PICKABLE
            .iter()
            .copied()
            .filter(|id| self.layers.list().any(|e| e.0.id == *id && e.2 > 0.0))
            .collect()
    }

    /// `layer`'s items now (made again when its feed changes, and every
    /// few seconds for those that move or age).
    pub fn items(&mut self, layer: &'static str) -> Arc<Vec<Item>> {
        let every = match layer {
            "aircraft" | "path" => 0.0,
            "satellites" | "world" => 2.0,
            _ => 20.0,
        };
        let src = self.items_source(layer);
        if let Some((p, at, v)) = self.pick.lists.get(layer)
            && *p == src
            && self.t - at < every
            && *at <= self.t
        {
            return v.clone();
        }
        let v = Arc::new(self.build_items(layer));
        self.pick.lists.insert(layer, (src, self.t, v.clone()));
        v
    }

    /// The feed a layer's items come from (its `Arc`'s address).
    fn items_source(&self, layer: &str) -> usize {
        let f = &self.feeds;
        let o = |p: Option<usize>| p.unwrap_or(0);
        match layer {
            "airports" => o(f.airports().map(|a| ptr(&a))),
            "metars" => o(f.metars().map(|a| ptr(&a))),
            "quakes" => o(f.quakes().map(|a| ptr(&a))),
            "fires" => o(f.fires().map(|a| ptr(&a))),
            "smoke" => o(f.smoke().map(|a| ptr(&a))) ^ o(f.hms_fires().map(|a| ptr(&a))),
            "wildfires" => o(f.wildfires().map(|a| ptr(&a))),
            "nws_alerts" => o(f.weather_alerts().map(|a| ptr(&a))),
            "airspace" => {
                o(f.faa_airspace().map(|a| ptr(&a))) ^ o(f.openaip_airspace().map(|a| ptr(&a)))
            }
            "tfrs" => o(f.tfrs().map(|a| ptr(&a))),
            "cwas" => o(f.cwas().map(|a| ptr(&a))),
            "hazards" => o(f.hazards().map(|a| ptr(&a))),
            "airways" => o(f.airways().map(|a| ptr(&a))),
            "navaids" => o(f.navaids().map(|a| ptr(&a))),
            "pireps" => o(f.pilot_reports().map(|a| ptr(&a))),
            "lightning" => o(f.lightning().map(|a| ptr(&a))),
            "satellites" => o(f.satellites().map(|a| ptr(&a))),
            "storms" => o(f.storms().map(|a| ptr(&a))),
            "buoys" => o(f.buoys().map(|a| ptr(&a))) ^ o(f.tides().map(|a| ptr(&a))),
            "volcanoes" => o(f.volcanoes().map(|a| ptr(&a))) ^ o(f.volcanic_ash().map(|a| ptr(&a))),
            "launches" => o(f.launches().map(|a| ptr(&a))),
            "aurora" => o(f.aurora().map(|a| ptr(&a))),
            "landmarks" => match f.landmarks(self.centre()) {
                skyfeeds::lookup::Answer::Known(v) => ptr(&v),
                _ => 0,
            },
            _ => 0,
        }
    }

    /// A plane as an item, where it is drawn now.
    pub fn plane_item(&self, hex: u32) -> Option<Item> {
        let tr = self.track(hex)?;
        let (p, alt, _) = self.fix_of(tr)?;
        Some(
            Item::point(
                "aircraft",
                format!("{hex:06x}"),
                tr.now.label(),
                p,
                alt,
                crate::convert::alt_rgb(alt, tr.now.on_ground),
                Src::Plane(hex),
            )
            .with(
                if tr.now.on_ground {
                    "on the ground".to_string()
                } else {
                    self.settings.units.alt(alt)
                },
                None,
            ),
        )
    }

    fn build_items(&self, layer: &'static str) -> Vec<Item> {
        let f = &self.feeds;
        let now = self.now;
        let u = self.settings.units;
        let mut out: Vec<Item> = Vec::new();
        match layer {
            "aircraft" => {
                out.extend(
                    self.traffic
                        .tracks
                        .keys()
                        .filter_map(|h| self.plane_item(*h)),
                );
            }
            "path" => {
                if let Some(h) = self.sel
                    && let Some(tr) = self.track(h)
                {
                    let mut path: Vec<LatLon> = tr.trail.iter().map(|q| q.pos).collect();
                    path.extend(self.fix_of(tr).map(|f| f.0));
                    if let Some(r) = self.route_of(tr) {
                        path.push(r.destination.pos);
                    }
                    out.extend(Item::line(
                        layer,
                        format!("{h:06x}"),
                        format!("{}'s path", tr.now.label()),
                        path,
                        0xffffff,
                        Src::Plane(h),
                    ));
                }
            }
            "world" => {
                let w = f.world_watch();
                for a in w
                    .emergencies
                    .iter()
                    .chain(&w.military)
                    .chain(&w.rare)
                    .chain(&w.ladd)
                    .chain(&w.pia)
                {
                    if let Some(mut it) = self.plane_item(a.hex) {
                        it.layer = "world";
                        out.push(it);
                    } else {
                        out.push(Item::point(
                            "world",
                            format!("{:06x}", a.hex),
                            a.label(),
                            a.pos,
                            a.alt(),
                            0xffd060,
                            Src::Plane(a.hex),
                        ));
                    }
                }
            }
            "airports" => {
                if let Some(ap) = f.airports() {
                    use skyfeeds::reference::AirportKind;
                    for a in ap
                        .list
                        .iter()
                        .filter(|a| matches!(a.kind, AirportKind::Large | AirportKind::Medium))
                    {
                        let code = a.iata.clone().or(a.icao.clone()).unwrap_or(a.ident.clone());
                        out.push(
                            Item::point(
                                layer,
                                a.ident.clone(),
                                format!("{code} {}", a.name),
                                a.pos,
                                0.0,
                                0xf0f0ff,
                                Src::Airport(a.ident.clone()),
                            )
                            .with(a.city.clone().unwrap_or_default(), None),
                        );
                    }
                }
            }
            "metars" => {
                if let Some(v) = f.metars() {
                    let ap = f.airports();
                    for (i, m) in v.iter().enumerate() {
                        let place = ap
                            .as_ref()
                            .and_then(|a| a.get(&m.station).map(|a| a.name.clone()))
                            .unwrap_or_default();
                        let cat = m
                            .category
                            .clone()
                            .filter(|c| matches!(c.as_str(), "VFR" | "MVFR" | "IFR" | "LIFR"))
                            .unwrap_or_default();
                        out.push(
                            Item::point(
                                layer,
                                m.station.clone(),
                                format!("{} weather {cat}", m.station).trim().to_string(),
                                m.pos,
                                0.0,
                                crate::convert::category_rgb(m.category.as_deref()),
                                Src::Metar(At(v.clone(), i)),
                            )
                            .with(place, None),
                        );
                    }
                }
            }
            "quakes" => {
                if let Some(v) = f.quakes() {
                    for (i, q) in v.iter().enumerate().filter(|(_, q)| q.mag >= 2.5) {
                        out.push(
                            Item::point(
                                layer,
                                q.id.clone(),
                                format!("M{:.1} earthquake", q.mag),
                                q.pos,
                                0.0,
                                0xff7040,
                                Src::Quake(At(v.clone(), i)),
                            )
                            .with(q.place.clone(), None),
                        );
                    }
                }
            }
            "fires" => {
                if let Some(v) = f.fires() {
                    for (i, x) in v.iter().enumerate() {
                        out.push(Item::point(
                            layer,
                            format!("{:.4},{:.4},{:?}", x.pos.lat, x.pos.lon, x.time),
                            "Fire hot spot".into(),
                            x.pos,
                            0.0,
                            0xff6a1a,
                            Src::Fire(At(v.clone(), i)),
                        ));
                    }
                }
            }
            "smoke" => {
                if let Some(v) = f.smoke() {
                    for (i, s) in v.iter().enumerate() {
                        let key = format!(
                            "{:?}{:?}{:?}",
                            s.density,
                            s.start,
                            s.area.first().map(|p| (p.lat, p.lon))
                        );
                        let name = match s.density {
                            smoke::Density::Light => "Light smoke",
                            smoke::Density::Medium => "Medium smoke",
                            smoke::Density::Heavy => "Thick smoke",
                        };
                        out.extend(
                            Item::area(
                                layer,
                                key,
                                name.into(),
                                rings(std::slice::from_ref(&s.area)),
                                0x9a8a78,
                                Src::Smoke(At(v.clone(), i)),
                            )
                            .map(|it| it.with("", s.end)),
                        );
                    }
                }
                if let Some(v) = f.hms_fires() {
                    for (i, x) in v.iter().enumerate() {
                        out.push(Item::point(
                            layer,
                            format!("hms{:.4},{:.4},{}", x.at.lat, x.at.lon, x.time),
                            "Fire seen with its smoke".into(),
                            x.at,
                            0.0,
                            0xff8a3a,
                            Src::HmsFire(At(v.clone(), i)),
                        ));
                    }
                }
            }
            "wildfires" => {
                if let Some(v) = f.wildfires() {
                    for (i, p) in v.iter().enumerate() {
                        out.extend(
                            Item::area(
                                layer,
                                p.name.clone(),
                                p.plain(),
                                rings(&p.areas),
                                0xff5a1a,
                                Src::Wildfire(At(v.clone(), i)),
                            )
                            .map(|it| {
                                let d = p
                                    .contained_pct
                                    .map(|c| format!("{c:.0}% contained"))
                                    .unwrap_or_default();
                                it.with(d, None)
                            }),
                        );
                    }
                }
            }
            "nws_alerts" => {
                if let Some(v) = f.weather_alerts() {
                    for (i, a) in v.iter().enumerate() {
                        let rgb = crate::convert::alert_rgb(&a.event);
                        out.extend(
                            Item::area(
                                layer,
                                a.id.clone(),
                                a.event.clone(),
                                rings(&a.areas),
                                rgb,
                                Src::Warning(At(v.clone(), i)),
                            )
                            .map(|it| it.with(first_part(&a.area_desc), a.ends)),
                        );
                    }
                }
            }
            "airspace" => {
                for v in [f.faa_airspace(), f.openaip_airspace()]
                    .into_iter()
                    .flatten()
                {
                    for (i, a) in v.iter().enumerate() {
                        let Some(rgb) = crate::convert::airspace_rgb(&a.kind) else {
                            continue;
                        };
                        let heights = format!(
                            "{} to {}",
                            crate::card::limit(&u, &a.floor),
                            crate::card::limit(&u, &a.ceiling)
                        );
                        out.extend(
                            Item::area(
                                layer,
                                format!("{}{}", a.source, a.id),
                                airspace::title(&a.name),
                                a.shape.clone(),
                                rgb,
                                Src::Airspace(At(v.clone(), i)),
                            )
                            .map(|it| it.with(heights, None)),
                        );
                    }
                }
            }
            "tfrs" => {
                if let Some(v) = f.tfrs() {
                    for (i, t) in v.iter().enumerate().filter(|(_, t)| {
                        t.active(now) || t.from.is_some_and(|s| s - now < 86_400.0)
                    }) {
                        let polys = t
                            .areas
                            .iter()
                            .filter(|a| a.ring.len() >= 3)
                            .map(|a| vec![a.ring.clone()])
                            .collect();
                        out.extend(
                            Item::area(
                                layer,
                                t.id.clone(),
                                format!("TFR {}", crate::card::title_case(&t.kind)),
                                polys,
                                0xff3060,
                                Src::Tfr(At(v.clone(), i)),
                            )
                            .map(|it| it.with(t.city.clone().unwrap_or_default(), t.until)),
                        );
                    }
                }
            }
            "cwas" => {
                if let Some(v) = f.cwas() {
                    for (i, c) in v.iter().enumerate() {
                        out.extend(
                            Item::area(
                                layer,
                                format!("{}{:?}{:?}", c.centre, c.name, c.from),
                                format!(
                                    "Centre weather advisory: {}",
                                    skyfeeds::words::hazard_name(&c.hazard)
                                ),
                                rings(std::slice::from_ref(&c.area)),
                                0xffd040,
                                Src::Cwa(At(v.clone(), i)),
                            )
                            .map(|it| it.with(c.centre.clone(), c.until)),
                        );
                    }
                }
            }
            "hazards" => {
                if let Some(v) = f.hazards() {
                    for (i, h) in v.iter().enumerate() {
                        let kind = match h.kind {
                            wx::HazardKind::Sigmet => "SIGMET",
                            wx::HazardKind::Airmet => "AIRMET",
                            wx::HazardKind::GAirmet => "G-AIRMET",
                            wx::HazardKind::IntlSigmet => "SIGMET",
                        };
                        out.extend(
                            Item::area(
                                layer,
                                format!(
                                    "{kind}{}{:?}{:?}",
                                    h.hazard,
                                    h.from,
                                    h.area.first().map(|p| (p.lat, p.lon))
                                ),
                                format!("{kind}: {}", skyfeeds::words::hazard_name(&h.hazard)),
                                rings(std::slice::from_ref(&h.area)),
                                crate::convert::hazard_rgb(&h.hazard),
                                Src::Hazard(At(v.clone(), i)),
                            )
                            .map(|it| it.with(h.region.clone().unwrap_or_default(), h.to)),
                        );
                    }
                }
            }
            "airways" => {
                if let Some(v) = f.airways() {
                    for (i, a) in v.iter().enumerate() {
                        out.extend(
                            Item::line(
                                layer,
                                a.ident.clone(),
                                format!("Airway {}", a.ident),
                                a.path.clone(),
                                0x8fd0c0,
                                Src::Airway(At(v.clone(), i)),
                            )
                            .map(|it| it.with(a.kind.clone(), None)),
                        );
                    }
                }
            }
            "navaids" => {
                if let Some(v) = f.navaids() {
                    for (i, n) in v.iter().enumerate() {
                        out.push(
                            Item::point(
                                layer,
                                format!("{}{}", n.ident, n.kind),
                                format!("{} {}", n.ident, crate::card::title_case(&n.name)),
                                n.pos,
                                0.0,
                                0x7fe0ff,
                                Src::Navaid(At(v.clone(), i)),
                            )
                            .with(n.kind.clone(), None),
                        );
                    }
                }
            }
            "pireps" => {
                if let Some(v) = f.pilot_reports() {
                    for (i, r) in v.iter().enumerate() {
                        if now - r.time >= 2.0 * 3600.0 {
                            continue;
                        }
                        let t = r.turbulence.as_ref().map_or(0, |l| l.severity());
                        let ice = r.icing.as_ref().map_or(0, |l| l.severity());
                        let sev = t.max(ice);
                        if sev == 0 {
                            continue;
                        }
                        let what = if ice >= t { "icing" } else { "turbulence" };
                        let word = match sev {
                            1 => "light",
                            2 => "moderate",
                            _ => "severe",
                        };
                        let alt = r.alt_ft.unwrap_or(0.0) * geo::FT;
                        out.push(
                            Item::point(
                                layer,
                                format!("{}{:.3}{:.3}", r.time, r.pos.lat, r.pos.lon),
                                format!("Pilot report: {word} {what}"),
                                r.pos,
                                alt,
                                crate::convert::severity_rgb(sev),
                                Src::Pirep(At(v.clone(), i)),
                            )
                            .with(u.alt(alt), None),
                        );
                    }
                }
            }
            "lightning" => {
                if let Some(v) = f.lightning() {
                    for (i, x) in v.iter().enumerate() {
                        out.push(Item::point(
                            layer,
                            format!("{}{:.3}{:.3}", x.time, x.pos.lat, x.pos.lon),
                            "Lightning".into(),
                            x.pos,
                            0.0,
                            0xfff27a,
                            Src::Flash(At(v.clone(), i)),
                        ));
                    }
                }
            }
            "satellites" => {
                if let Some(v) = f.satellites() {
                    for (i, s) in v.iter().enumerate() {
                        let iss = s.norad == orbit::ISS;
                        if !iss && s.group != "starlink" {
                            continue;
                        }
                        let Some(x) = s.at(now) else { continue };
                        out.push(
                            Item::point(
                                layer,
                                s.norad.to_string(),
                                if iss {
                                    "ISS (the International Space Station)".into()
                                } else {
                                    s.name.clone()
                                },
                                x.at,
                                x.alt_km * 1000.0,
                                if iss { 0xffffff } else { 0x9fc8ff },
                                Src::Sat(At(v.clone(), i)),
                            )
                            .with(u.alt(x.alt_km * 1000.0), None),
                        );
                    }
                }
            }
            "storms" => {
                if let Some(v) = f.storms() {
                    for (i, s) in v.iter().enumerate() {
                        let name = s.plain().split(',').next().unwrap_or("").to_string();
                        let src = || Src::Storm(At(v.clone(), i));
                        if let Some(at) = s.at {
                            out.push(Item::point(
                                layer,
                                format!("{}c", s.id),
                                name.clone(),
                                at,
                                0.0,
                                0xff5070,
                                src(),
                            ));
                        }
                        for (j, tr) in s.track.iter().enumerate() {
                            out.extend(Item::line(
                                layer,
                                format!("{}t{j}", s.id),
                                format!("{name}: forecast track"),
                                tr.clone(),
                                0xff5070,
                                src(),
                            ));
                        }
                        out.extend(Item::area(
                            layer,
                            format!("{}k", s.id),
                            format!("{name}: forecast cone"),
                            rings(&s.cone),
                            0xffffff,
                            src(),
                        ));
                    }
                }
            }
            "buoys" => {
                if let Some(v) = f.buoys() {
                    for (i, b) in v.iter().enumerate() {
                        out.push(
                            Item::point(
                                layer,
                                b.id.clone(),
                                format!("Buoy {}", b.id),
                                b.at,
                                0.0,
                                0x60e0ff,
                                Src::Buoy(At(v.clone(), i)),
                            )
                            .with(
                                b.waves_m
                                    .map(|w| format!("waves {}", crate::card::waves(&u, w)))
                                    .unwrap_or_default(),
                                None,
                            ),
                        );
                    }
                }
                if let Some(t) = f.tides() {
                    out.push(Item::point(
                        layer,
                        t.station.clone(),
                        format!("Tides: {}", crate::card::title_case(&t.name)),
                        sea::SAN_DIEGO_TIDES_AT,
                        0.0,
                        0x60e0ff,
                        Src::Tide(t.clone()),
                    ));
                }
            }
            "volcanoes" => {
                if let Some(v) = f.volcanoes() {
                    for (i, a) in v.iter().enumerate() {
                        if let Some(at) = a.at {
                            out.push(
                                Item::point(
                                    layer,
                                    a.volcano.clone(),
                                    crate::card::title_case(&a.volcano),
                                    at,
                                    0.0,
                                    0xff7030,
                                    Src::Volcano(At(v.clone(), i)),
                                )
                                .with(a.country.clone(), None),
                            );
                        }
                    }
                }
                if let Some(v) = f.volcanic_ash() {
                    for (i, a) in v.iter().enumerate() {
                        out.extend(Item::area(
                            layer,
                            format!("ash{}{}", a.volcano, a.forecast_h),
                            a.plain(),
                            rings(std::slice::from_ref(&a.area)),
                            0xc0a080,
                            Src::Ash(At(v.clone(), i)),
                        ));
                    }
                }
            }
            "launches" => {
                if let Some(v) = f.launches() {
                    let home = self.settings.home;
                    for (i, l) in v.iter().enumerate() {
                        if l.distance_km(home) > 1500.0
                            || l.net < now - 3600.0
                            || l.net > now + 7.0 * 86_400.0
                        {
                            continue;
                        }
                        let (off, _) = self.settings.offset(l.net);
                        let when = crate::card::day_clock(&u, l.net, off, now);
                        let name = format!("Launch: {}", l.rocket);
                        out.push(
                            Item::point(
                                layer,
                                l.id.clone(),
                                name.clone(),
                                l.pad.at,
                                0.0,
                                0xd08cff,
                                Src::Launch(At(v.clone(), i)),
                            )
                            .with(when, None),
                        );
                        let a = l.ascent(20.0, 900.0);
                        if a.points.len() >= 2 && l.net - now < 6.0 * 3600.0 {
                            out.extend(Item::line(
                                layer,
                                format!("{}p", l.id),
                                format!("{name}: its way up (estimated)"),
                                a.points.iter().map(|p| p.0).collect(),
                                0xd08cff,
                                Src::Launch(At(v.clone(), i)),
                            ));
                        }
                    }
                }
            }
            "aurora" => {
                if let Some(a) = f.aurora() {
                    out.push(Item::field(
                        layer,
                        "Aurora chance".into(),
                        0x50ff90,
                        Src::Aurora(a),
                    ));
                }
            }
            "landmarks" => {
                if let skyfeeds::lookup::Answer::Known(v) = f.landmarks(self.centre()) {
                    for m in v.iter() {
                        out.push(Item::point(
                            layer,
                            m.page_id.to_string(),
                            m.title.clone(),
                            m.at,
                            0.0,
                            0xfff0c0,
                            Src::Landmark(m.clone()),
                        ));
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// Window pixels to the scene's.
    fn to_scene(&self, px: [f32; 2]) -> [f32; 2] {
        let k = self.scene[0] as f32 / self.window[0].max(1) as f32;
        [px[0] * k, px[1] * k]
    }

    /// The picking radius for points, scene pixels.
    pub fn pick_r(&self) -> f32 {
        24.0 * self.scene[1] as f32 / 1080.0 * self.ui_scale().max(0.8)
    }

    /// Everything under window pixel `px` (within `r` scene pixels for
    /// points and lines), from every layer that is on, in [`rank`] order.
    pub fn hits(&mut self, px: [f32; 2], r: f32) -> Vec<Item> {
        let p = self.to_scene(px);
        let ground = self.pick_scene(p).map(|(lat, lon)| LatLon::new(lat, lon));
        // How far `r` pixels reach on the ground, degrees (for the boxes).
        let pad = ground
            .and_then(|g| {
                let q = self
                    .pick_scene([p[0] + r, p[1]])
                    .or_else(|| self.pick_scene([p[0] - r, p[1]]))?;
                Some(geo::distance(g, LatLon::new(q.0, q.1)) / 111_000.0 * 1.5 + 0.01)
            })
            .unwrap_or(f64::MAX);
        let mut out: Vec<(Item, (Class, f64))> = Vec::new();
        let scene = self.scene;
        let (vp, eye) = self
            .view
            .matrices(f64::from(scene[0]) / f64::from(scene[1].max(1)));
        let dist = |a: [f32; 2]| ((a[0] - p[0]).powi(2) + (a[1] - p[1]).powi(2)).sqrt();
        for layer in self.pickable_on() {
            // The planes (thousands): only those near the pointer are
            // made into items.
            let items = if layer == "aircraft" {
                // Where each was last built (a quarter second ago close
                // up); only those whose ground is near the pointer's, give
                // or take how far their height can lean them on screen,
                // are projected.
                let near: Vec<u32> = self
                    .fixes
                    .iter()
                    .filter(|(_, q, alt)| {
                        ground.is_none_or(|g| {
                            let pad = pad + alt / 111_000.0 * 3.0;
                            let k = g.lat.to_radians().cos().max(0.05);
                            (q.lat - g.lat).abs() <= pad
                                && geo::wrap_lon(q.lon - g.lon).abs() <= pad / k
                        })
                    })
                    .filter_map(|(hex, q, alt)| {
                        let s = self.view.screen_with(&vp, eye, scene, q.lat, q.lon, *alt)?;
                        (dist(s) <= r).then_some(*hex)
                    })
                    .collect();
                Arc::new(
                    near.into_iter()
                        .filter_map(|h| self.plane_item(h))
                        .collect(),
                )
            } else {
                self.items(layer)
            };
            for it in items.iter() {
                let score = match it.shape.as_ref() {
                    Shape::Point { at, alt_m } => {
                        if *alt_m < 1000.0 && ground.is_some_and(|g| !it.near(g, pad)) {
                            continue;
                        }
                        let Some(s) = self.view.screen_with(&vp, eye, scene, at.lat, at.lon, *alt_m)
                        else {
                            continue;
                        };
                        let d = dist(s);
                        if d > r {
                            continue;
                        }
                        f64::from(d)
                    }
                    Shape::Line(path) => {
                        if ground.is_some_and(|g| !it.near(g, pad)) {
                            continue;
                        }
                        let d = self.line_px(path, p, &vp, eye);
                        if d > r * 0.6 {
                            continue;
                        }
                        f64::from(d)
                    }
                    Shape::Area(polys) => {
                        let Some(g) = ground else { continue };
                        if !it.near(g, 0.0) || !polys.iter().any(|poly| poly_has(poly, g)) {
                            continue;
                        }
                        it.extent_km
                    }
                    Shape::Field => {
                        let Some(g) = ground else { continue };
                        match &it.src {
                            Src::Aurora(a) if a.chance(g.lat, g.lon) >= 10.0 => it.extent_km,
                            _ => continue,
                        }
                    }
                };
                // The selected plane's path is the plane itself.
                if out.iter().any(
                    |(o, _)| matches!((&o.src, &it.src), (Src::Plane(a), Src::Plane(b)) if a == b),
                ) {
                    continue;
                }
                out.push((it.clone(), (it.class(), score)));
            }
        }
        out.sort_by(|a, b| rank(a.1, b.1));
        out.into_iter().map(|x| x.0).collect()
    }

    /// The pixels from `p` to the drawn `path` (its pieces on screen).
    fn line_px(&self, path: &[LatLon], p: [f32; 2], vp: &glam::DMat4, eye: glam::DVec3) -> f32 {
        let mut best = f32::MAX;
        let mut last: Option<[f32; 2]> = None;
        let wide = self.scene[0] as f32 * 0.5;
        for q in path {
            let s = self.view.screen_with(vp, eye, self.scene, q.lat, q.lon, 0.0);
            if let (Some(a), Some(b)) = (last, s)
                && (a[0] - b[0]).abs() < wide
            {
                best = best.min(seg_px(p, a, b));
            }
            last = s;
        }
        best
    }

    /// The things near the middle of the screen (planes left out), in
    /// [`rank`] order: what N cycles through.
    pub fn near_middle(&mut self) -> Vec<Item> {
        let mid = [self.window[0] as f32 * 0.5, self.window[1] as f32 * 0.5];
        let r = self.scene[1] as f32 * 0.3;
        self.hits(mid, r)
            .into_iter()
            .filter(|i| !matches!(i.src, Src::Plane(_)))
            .collect()
    }

    /// A list's line for `it`, measured from `from`: "Red Flag Warning,
    /// Cuyamaca, 40 mi E, until 6:00 pm".
    pub fn row_of(&self, it: &Item, from: Option<LatLon>) -> String {
        let mut parts = vec![it.name.clone()];
        if !it.detail.is_empty() && !it.name.contains(&it.detail) {
            parts.push(it.detail.clone());
        }
        if let Some(c) = from
            && !matches!(it.shape.as_ref(), Shape::Field)
        {
            let d = geo::distance(c, it.at);
            parts.push(if d < 1000.0 {
                "here".into()
            } else {
                format!(
                    "{} {}",
                    self.settings.units.dist(d),
                    geo::compass(geo::bearing(c, it.at))
                )
            });
        }
        if let Some(t) = it.until {
            let (off, _) = self.settings.offset(t);
            parts.push(format!(
                "until {}",
                crate::card::day_clock(&self.settings.units, t, off, self.now)
            ));
        }
        parts.join(", ")
    }

    /// The view centred on `it`, close enough to see all of it.
    pub fn fly_to_item(&mut self, it: &Item) {
        let zoom = if it.extent_km > 0.0 {
            (20_000.0 / (it.extent_km * 1.6)).log2().clamp(2.0, 10.0)
        } else {
            self.view.target().zoom.max(8.0)
        };
        let to = self.side_at(it.at, Some(zoom));
        self.fly_to(to, 1.8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ll(lat: f64, lon: f64) -> LatLon {
        LatLon::new(lat, lon)
    }

    fn square(lat: f64, lon: f64, half: f64) -> Vec<LatLon> {
        vec![
            ll(lat - half, lon - half),
            ll(lat - half, lon + half),
            ll(lat + half, lon + half),
            ll(lat + half, lon - half),
        ]
    }

    #[test]
    fn a_point_is_in_an_area_but_not_its_hole() {
        let poly = vec![square(32.7, -117.2, 1.0), square(32.7, -117.2, 0.2)];
        assert!(poly_has(&poly, ll(32.2, -117.2)));
        assert!(!poly_has(&poly, ll(32.7, -117.2)), "in the hole");
        assert!(!poly_has(&poly, ll(34.0, -117.2)), "outside");
        assert!(!poly_has(&[], ll(0.0, 0.0)));
    }

    #[test]
    fn an_area_across_the_antimeridian() {
        // From 178 E to 178 W, round the date line.
        let ring = vec![
            ll(-10.0, 178.0),
            ll(-10.0, -178.0),
            ll(10.0, -178.0),
            ll(10.0, 178.0),
        ];
        assert!(ring_has(&ring, ll(0.0, 179.5)));
        assert!(ring_has(&ring, ll(0.0, -179.5)));
        assert!(ring_has(&ring, ll(0.0, 180.0)));
        assert!(!ring_has(&ring, ll(0.0, 170.0)));
        assert!(!ring_has(&ring, ll(0.0, 0.0)));
        // Its box is round the date line too, not round the world.
        let it = Item::area(
            "x",
            "k".into(),
            "n".into(),
            vec![vec![ring]],
            0,
            Src::Plane(0),
        )
        .unwrap_or_else(|| Item::field("x", String::new(), 0, Src::Plane(0)));
        assert!(it.extent_km < 2500.0, "{}", it.extent_km);
        assert!(it.near(ll(0.0, -179.0), 0.0));
        assert!(!it.near(ll(0.0, 0.0), 0.0));
        assert!((it.at.lon.abs() - 180.0).abs() < 1e-6, "{:?}", it.at);
    }

    #[test]
    fn a_line_is_near_by_its_pieces() {
        let (a, b) = ([0.0, 0.0], [100.0, 0.0]);
        assert!((seg_px([50.0, 5.0], a, b) - 5.0).abs() < 1e-4);
        assert!(
            (seg_px([-3.0, 4.0], a, b) - 5.0).abs() < 1e-4,
            "past an end"
        );
        assert!((seg_px([3.0, 4.0], a, a) - 5.0).abs() < 1e-4, "a dot");
    }

    #[test]
    fn the_chooser_lists_planes_points_lines_then_the_smallest_area() {
        let mut v = vec![
            (Class::Area, 900.0),
            (Class::Line, 3.0),
            (Class::Point, 12.0),
            (Class::Area, 40.0),
            (Class::Plane, 20.0),
            (Class::Point, 2.0),
        ];
        v.sort_by(|a, b| rank(*a, *b));
        assert_eq!(
            v,
            vec![
                (Class::Plane, 20.0),
                (Class::Point, 2.0),
                (Class::Point, 12.0),
                (Class::Line, 3.0),
                (Class::Area, 40.0),
                (Class::Area, 900.0),
            ]
        );
    }
}
