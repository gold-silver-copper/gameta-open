//! The layers of round 3's sources: airspace, flight restrictions,
//! airways and beacons, pilot reports and advisories, weather warnings,
//! smoke, wildfire perimeters, storms, buoys, the aurora, volcanoes and
//! ash, launches, and the rare and military aircraft the world over.
//! Each is made from its feed's `Arc` and rebuilt only when that changes.

use crate::app::{App, Derived};
use crate::convert::{self, lin};
use engine::geo::Feed;
use engine::geo::lines::Line;
use engine::geo::points::{Point, Shape};
use engine::geo::shapes::{Area, Volume};
use engine::geo::surface::Grid;
use skyfeeds::geo::{FT, LatLon};
use std::sync::Arc;

/// A storm layer's cones, tracks and centres.
type Shells = Option<Arc<Vec<Volume>>>;
type LaunchShapes = (Arc<Vec<Point>>, Arc<Vec<Line>>);
type StormShapes = (Arc<Vec<Area>>, Arc<Vec<Line>>, Arc<Vec<Point>>);

#[derive(Default)]
pub struct Extra {
    airspace: Derived<Vec<skyfeeds::air::airspace::Airspace>, Vec<Volume>>,
    openaip: Derived<Vec<skyfeeds::air::airspace::Airspace>, Vec<Volume>>,
    tfrs: Derived<Vec<skyfeeds::air::tfr::Tfr>, Vec<Volume>>,
    airways: Derived<Vec<skyfeeds::air::nav::Airway>, Vec<Line>>,
    navaids: Derived<Vec<skyfeeds::air::nav::Navaid>, Vec<Point>>,
    pireps: Derived<Vec<skyfeeds::air::reports::Report>, Vec<Point>>,
    cwas: Derived<Vec<skyfeeds::air::reports::Cwa>, Vec<Area>>,
    nws: Derived<Vec<skyfeeds::nws::Alert>, Vec<Area>>,
    smoke: Derived<Vec<skyfeeds::smoke::Smoke>, Vec<Area>>,
    wildfires: Derived<Vec<skyfeeds::smoke::Perimeter>, Vec<Area>>,
    storms: Derived<Vec<skyfeeds::tropical::Storm>, StormShapes>,
    buoys: Derived<Vec<skyfeeds::sea::Buoy>, Vec<Point>>,
    aurora: Derived<skyfeeds::space::Aurora, Grid>,
    volcanoes: Derived<Vec<skyfeeds::volcano::Activity>, Vec<Point>>,
    ash: Derived<Vec<skyfeeds::volcano::Ash>, Vec<Area>>,
    launches: Derived<Vec<skyfeeds::launches::Launch>, LaunchShapes>,
    /// The tide gauge's marker (made once).
    tide: Option<Arc<Vec<Point>>>,
    hms: Derived<Vec<skyfeeds::smoke::HmsFire>, Vec<Point>>,
    landmarks: Derived<Vec<skyfeeds::below::Landmark>, Vec<Point>>,
    /// The FAA's and OpenAIP's shells joined, and the two lists they came
    /// from.
    airspace_all: Option<([Shells; 2], Arc<Vec<Volume>>)>,
    /// The world watch's aircraft not already tracked, rebuilt every few
    /// seconds.
    world: Arc<Vec<Point>>,
    world_at: f64,
}

/// A ring of places as the engine's [lat, lon] pairs.
fn pairs(r: &[LatLon]) -> Vec<[f64; 2]> {
    r.iter().map(|p| [p.lat, p.lon]).collect()
}

/// Filled areas, one per ring, in `rgb` (fill and outline alphas).
fn areas<'a>(
    rings: &'a [Vec<LatLon>],
    rgb: u32,
    fill: f32,
    edge: f32,
    width: f32,
) -> impl Iterator<Item = Area> + 'a {
    rings
        .iter()
        .filter(|r| r.len() >= 3)
        .map(move |r| Area::new(pairs(r), lin(rgb, fill), lin(rgb, edge), width))
}

/// Airspace as translucent shells from floor to ceiling.
fn airspace_volumes(v: &[skyfeeds::air::airspace::Airspace]) -> Vec<Volume> {
    use skyfeeds::air::airspace::Kind;
    v.iter()
        .filter_map(|a| {
            // Controlled airspace bolder; the wide military and warning
            // areas faint, so they don't bury the map.
            let rgb = crate::convert::airspace_rgb(&a.kind)?;
            let alpha = match &a.kind {
                Kind::Class('B') => 0.16,
                Kind::Class('C') => 0.14,
                Kind::Class('D') => 0.12,
                Kind::Restricted | Kind::Prohibited => 0.1,
                _ => 0.04,
            };
            // Heights above the ground are taken over sea-level ground
            // (the coast; inland shells sit a little low).
            let floor = a.floor.msl_m(0.0) as f32;
            let ceiling = a.ceiling.msl_m(0.0) as f32;
            Some(a.shape.iter().map(move |poly| {
                Volume {
                    rings: poly
                        .iter()
                        .filter(|r| r.len() >= 3)
                        .map(|r| pairs(r))
                        .collect(),
                    floor_m: floor,
                    ceiling_m: ceiling.max(floor + 30.0),
                    colour: lin(rgb, alpha),
                }
            }))
        })
        .flatten()
        .filter(|v| !v.rings.is_empty())
        .collect()
}

impl App {
    /// Adds the round 3 layers that are on to the frame's `feeds`.
    pub fn extra_feeds(&mut self, feeds: &mut Vec<(&'static str, Feed)>) {
        let layers = self.layers.clone();
        let on = |id: &str| layers.list().any(|e| e.0.id == id && e.2 > 0.0);
        let t = self.app_t(self.epoch);
        fn lines(
            feeds: &mut Vec<(&'static str, Feed)>,
            id: &'static str,
            v: Option<Arc<Vec<Line>>>,
        ) {
            if let Some(v) = v {
                feeds.push((id, Feed::Lines(v)));
            }
        }
        let (reach, centre) = (self.reach_km(), self.centre());
        let f = &self.feeds;
        let x = &mut self.extra;
        let _s = crate::profile::scope("extra: airspace");
        if on("airspace") {
            let faa = x
                .airspace
                .get(f.faa_airspace(), |v| Some(airspace_volumes(v)));
            let aip = x
                .openaip
                .get(f.openaip_airspace(), |v| Some(airspace_volumes(v)));
            // Joined once each time either changes (a new list every frame
            // had the engine build every shell again every frame).
            let same = |a: &Shells, b: &Shells| match (a, b) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            let all = match &x.airspace_all {
                Some((k, all)) if same(&k[0], &faa) && same(&k[1], &aip) => all.clone(),
                _ => {
                    let all: Arc<Vec<Volume>> = Arc::new(
                        faa.iter()
                            .chain(aip.iter())
                            .flat_map(|v| v.iter().cloned())
                            .collect(),
                    );
                    x.airspace_all = Some(([faa, aip], all.clone()));
                    all
                }
            };
            feeds.push(("airspace", Feed::Volumes(all)));
        }
        drop(_s);
        let _s = crate::profile::scope("extra: tfrs");
        if on("tfrs") {
            let now = self.now;
            if let Some(v) = x.tfrs.get(f.tfrs(), |v| {
                Some(
                    v.iter()
                        .filter(|t| t.active(now) || t.from.is_some_and(|s| s - now < 86_400.0))
                        .flat_map(|t| {
                            t.areas
                                .iter()
                                .filter(|a| a.ring.len() >= 3)
                                .map(|a| Volume {
                                    rings: vec![pairs(&a.ring)],
                                    floor_m: a.floor.msl_m(0.0) as f32,
                                    ceiling_m: (a.ceiling.msl_m(0.0) as f32).max(300.0),
                                    colour: lin(0xff3060, 0.16),
                                })
                        })
                        .collect(),
                )
            }) {
                feeds.push(("tfrs", Feed::Volumes(v)));
            }
        }
        drop(_s);
        let _s = crate::profile::scope("extra: airways");
        if on("airways") {
            lines(
                feeds,
                "airways",
                x.airways.get(f.airways(), |v| {
                    Some(
                        v.iter()
                            .filter(|a| a.path.len() >= 2)
                            .map(|a| {
                                let high = a.ident.starts_with('J') || a.ident.starts_with('Q');
                                Line::new(
                                    a.path
                                        .iter()
                                        .map(|p| [p.lat as f32, p.lon as f32, 0.0])
                                        .collect(),
                                    lin(if high { 0x7fb0ff } else { 0x8fd0c0 }, 0.45),
                                    1.0,
                                )
                            })
                            .collect(),
                    )
                }),
            );
        }
        drop(_s);
        let _s = crate::profile::scope("extra: navaids");
        if on("navaids")
            && let Some(p) = x.navaids.get(f.navaids(), |v| {
                Some(
                    v.iter()
                        .map(|n| {
                            let vor = n.kind.contains("VOR");
                            convert::marker(
                                n.pos,
                                0.0,
                                if vor { Shape::Ring } else { Shape::Dot },
                                if vor { 5.0 } else { 3.0 },
                                lin(if vor { 0x7fe0ff } else { 0xc0a0ff }, 0.8),
                                t,
                            )
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("navaids", Feed::Points(p)));
        }
        drop(_s);
        let _s = crate::profile::scope("extra: pireps");
        if on("pireps") {
            let now = self.now;
            if let Some(p) = x.pireps.get(f.pilot_reports(), |v| {
                Some(
                    v.iter()
                        .filter(|r| now - r.time < 2.0 * 3600.0)
                        .filter_map(|r| {
                            let sev = r
                                .turbulence
                                .as_ref()
                                .map(|l| l.severity())
                                .max(r.icing.as_ref().map(|l| l.severity()))?;
                            if sev == 0 {
                                return None;
                            }
                            let rgb = convert::severity_rgb(sev);
                            let ice = r.icing.as_ref().is_some_and(|l| l.severity() == sev);
                            Some(convert::marker(
                                r.pos,
                                (r.alt_ft.unwrap_or(0.0) * FT) as f32,
                                if ice { Shape::Diamond } else { Shape::Square },
                                3.0 + f32::from(sev),
                                lin(rgb, 0.9),
                                t,
                            ))
                        })
                        .collect(),
                )
            }) {
                feeds.push(("pireps", Feed::Points(p)));
            }
        }
        drop(_s);
        let _s = crate::profile::scope("extra: cwas");
        if on("cwas")
            && let Some(a) = x.cwas.get(f.cwas(), |v| {
                Some(
                    v.iter()
                        .filter(|c| c.area.len() >= 3)
                        .map(|c| {
                            Area::new(
                                pairs(&c.area),
                                lin(0xffd040, 0.12),
                                lin(0xffd040, 0.85),
                                2.0,
                            )
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("cwas", Feed::Areas(a)));
        }
        drop(_s);
        let _s = crate::profile::scope("extra: nws_alerts");
        if on("nws_alerts")
            && let Some(a) = x.nws.get(f.weather_alerts(), |v| {
                Some(
                    v.iter()
                        .flat_map(|a| {
                            let rgb = convert::alert_rgb(&a.event);
                            areas(&a.areas, rgb, 0.16, 0.8, 1.6).collect::<Vec<_>>()
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("nws_alerts", Feed::Areas(a)));
        }
        drop(_s);
        let _s = crate::profile::scope("extra: smoke");
        if on("smoke")
            && let Some(a) = x.smoke.get(f.smoke(), |v| {
                use skyfeeds::smoke::Density;
                Some(
                    v.iter()
                        .filter(|s| s.area.len() >= 3)
                        .map(|s| {
                            let a = match s.density {
                                Density::Light => 0.15,
                                Density::Medium => 0.28,
                                Density::Heavy => 0.42,
                            };
                            Area::new(pairs(&s.area), lin(0x9a8a78, a), lin(0x9a8a78, 0.5), 1.0)
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("smoke", Feed::Areas(a)));
        }
        // The fires the smoke analysts marked, with the smoke.
        drop(_s);
        let _s = crate::profile::scope("extra: smoke");
        if on("smoke")
            && let Some(p) = x.hms.get(f.hms_fires(), |v| {
                Some(
                    v.iter()
                        .map(|h| convert::marker(h.at, 0.0, Shape::Dot, 3.0, lin(0xff8a3a, 0.9), t))
                        .collect(),
                )
            })
        {
            feeds.push(("hms_fires", Feed::Points(p)));
        }
        drop(_s);
        let _s = crate::profile::scope("extra: wildfires");
        if on("wildfires")
            && let Some(a) = x.wildfires.get(f.wildfires(), |v| {
                Some(
                    v.iter()
                        .flat_map(|p| {
                            areas(&p.areas, 0xff5a1a, 0.35, 0.95, 2.0).collect::<Vec<_>>()
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("wildfires", Feed::Areas(a)));
        }
        drop(_s);
        let _s = crate::profile::scope("extra: storms");
        if on("storms")
            && let Some(s) = x.storms.get(f.storms(), |v| {
                let mut cones = Vec::new();
                let mut ls = Vec::new();
                let mut pts = Vec::new();
                for s in v.iter() {
                    cones.extend(areas(&s.cone, 0xffffff, 0.12, 0.7, 1.6));
                    for tr in &s.track {
                        if tr.len() >= 2 {
                            let mut l = Line::new(
                                tr.iter()
                                    .map(|p| [p.lat as f32, p.lon as f32, 0.0])
                                    .collect(),
                                lin(0xff5070, 0.9),
                                2.0,
                            );
                            l.dash_km = 40.0;
                            ls.push(l);
                        }
                    }
                    if let Some(at) = s.at {
                        pts.push(convert::marker(
                            at,
                            0.0,
                            Shape::Ring,
                            12.0,
                            lin(0xff5070, 1.0),
                            0.0,
                        ));
                    }
                }
                Some((Arc::new(cones), Arc::new(ls), Arc::new(pts)))
            })
        {
            feeds.push(("storms", Feed::Areas(s.0.clone())));
            feeds.push(("storm_tracks", Feed::Lines(s.1.clone())));
            feeds.push(("storm_points", Feed::Points(s.2.clone())));
        }
        drop(_s);
        let _s = crate::profile::scope("extra: buoys");
        if on("buoys")
            && let Some(p) = x.buoys.get(f.buoys(), |v| {
                Some(
                    v.iter()
                        .map(|b| {
                            let waves = b.waves_m.unwrap_or(0.0);
                            convert::marker(
                                b.at,
                                0.0,
                                Shape::Diamond,
                                (3.0 + waves as f32).min(8.0),
                                lin(0x60e0ff, 0.9),
                                t,
                            )
                        })
                        .collect(),
                )
            })
        {
            feeds.push(("buoys", Feed::Points(p)));
        }
        // The tide gauge in the bay, with the buoys.
        drop(_s);
        let _s = crate::profile::scope("extra: buoys");
        if on("buoys") && f.tides().is_some() {
            let tide = x.tide.get_or_insert_with(|| {
                Arc::new(vec![convert::marker(
                    skyfeeds::sea::SAN_DIEGO_TIDES_AT,
                    0.0,
                    Shape::Square,
                    5.0,
                    lin(0x60e0ff, 0.95),
                    t,
                )])
            });
            feeds.push(("tide", Feed::Points(tide.clone())));
        }
        // Wikipedia's places near the middle, when close enough to tell
        // them apart.
        drop(_s);
        let _s = crate::profile::scope("extra: landmarks");
        if on("landmarks") && reach < 80.0 {
            let answer = match f.landmarks(centre) {
                skyfeeds::lookup::Answer::Known(v) => Some(v),
                _ => None,
            };
            if let Some(p) = x.landmarks.get(answer, |v| {
                Some(
                    v.iter()
                        .map(|m| {
                            convert::marker(m.at, 0.0, Shape::Ring, 5.0, lin(0xfff0c0, 0.9), t)
                        })
                        .collect(),
                )
            }) {
                feeds.push(("landmarks", Feed::Points(p)));
            }
        }
        drop(_s);
        let _s = crate::profile::scope("extra: aurora");
        if on("aurora")
            && let Some(g) = x.aurora.get(f.aurora(), |a| {
                let (w, h) = (360u32, 181u32);
                let values = (0..h)
                    .flat_map(|j| {
                        (0..w).map(move |i| {
                            let lat = 90.0 - f64::from(j);
                            let lon = -180.0 + f64::from(i) + 0.5;
                            a.chance(lat, lon) as f32
                        })
                    })
                    .collect();
                Some(Grid {
                    size: [w, h],
                    channels: 1,
                    values,
                    bounds: [90.5, -90.5, -180.0, 180.0],
                })
            })
        {
            feeds.push(("aurora", Feed::Grid(g)));
        }
        drop(_s);
        let _s = crate::profile::scope("extra: volcanoes");
        if on("volcanoes") {
            if let Some(p) = x.volcanoes.get(f.volcanoes(), |v| {
                Some(
                    v.iter()
                        .filter_map(|a| {
                            Some(convert::marker(
                                a.at?,
                                0.0,
                                Shape::Diamond,
                                8.0,
                                lin(0xff5520, 1.0),
                                t,
                            ))
                        })
                        .collect(),
                )
            }) {
                feeds.push(("volcanoes", Feed::Points(p)));
            }
            if let Some(a) = x.ash.get(f.volcanic_ash(), |v| {
                Some(
                    v.iter()
                        .filter(|a| a.area.len() >= 3)
                        .map(|a| {
                            Area::new(pairs(&a.area), lin(0xc0a080, 0.25), lin(0xc0a080, 0.9), 2.0)
                        })
                        .collect(),
                )
            }) {
                feeds.push(("ash", Feed::Areas(a)));
            }
        }
        drop(_s);
        let _s = crate::profile::scope("extra: launches");
        if on("launches") {
            let now = self.now;
            if let Some(l) = x.launches.get(f.launches(), |v| {
                let mut pts = Vec::new();
                let mut ls = Vec::new();
                let mut paths = 0usize;
                for l in v.iter() {
                    if l.net < now - 3600.0 || l.net > now + 14.0 * 86_400.0 {
                        continue;
                    }
                    pts.push(convert::marker(
                        l.pad.at,
                        0.0,
                        Shape::Diamond,
                        8.5,
                        lin(0xd08cff, 1.0),
                        0.0,
                    ));
                    // Show animated ascent arcs for imminent launches (72 h) or the next few worldwide.
                    let soon = l.net - now < 72.0 * 3600.0 || paths < 8;
                    let a = l.ascent(20.0, 900.0);
                    if soon && a.points.len() >= 2 {
                        let mut line = Line::new(
                            a.points
                                .iter()
                                .map(|(p, km)| [p.lat as f32, p.lon as f32, (km * 1000.0) as f32])
                                .collect(),
                            lin(0xd08cff, 0.85),
                            2.2,
                        );
                        line.dash_km = 30.0;
                        line.flow_kmps = 8.0;
                        ls.push(line);
                        paths += 1;
                    }
                }
                Some((Arc::new(pts), Arc::new(ls)))
            }) {
                feeds.push(("launches", Feed::Points(l.0.clone())));
                feeds.push(("launch_path", Feed::Lines(l.1.clone())));
            }
        }
        drop(_s);
        let _s = crate::profile::scope("extra: world");
        if on("world") {
            if self.t - self.extra.world_at > 1.0 || self.extra.world_at > self.t {
                self.extra.world_at = self.t;
                let w = self.feeds.world_watch();
                // The watch's aircraft are in the traffic too: a ring marks
                // each one where it is drawn.
                let pts: Vec<Point> = w
                    .emergencies
                    .iter()
                    .chain(&w.military)
                    .chain(&w.rare)
                    .chain(&w.ladd)
                    .chain(&w.pia)
                    .map(|a| {
                        let em = a.emergency.is_some()
                            || matches!(a.squawk.as_deref(), Some("7500" | "7600" | "7700"));
                        let rgb = if em {
                            convert::EMERGENCY
                        } else if a.flags.military {
                            convert::MILITARY
                        } else {
                            0xffd060
                        };
                        let (pos, alt) = self.traffic.get(a.hex).map_or((a.pos, a.alt()), |t| {
                            let f = t.at(self.now);
                            (f.pos, f.alt)
                        });
                        convert::marker(pos, alt as f32, Shape::Ring, 12.0, lin(rgb, 0.9), t)
                    })
                    .collect();
                self.extra.world = Arc::new(pts);
            }
            feeds.push(("world", Feed::Points(self.extra.world.clone())));
        }
    }
}
