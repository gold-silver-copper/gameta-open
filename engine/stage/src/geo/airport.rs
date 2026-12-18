//! Airports in 3D from OpenStreetMap (ODbL), anywhere in the world: every
//! `aeroway` round a point (runways, taxiways, aprons, stopways, helipads,
//! terminals and hangars, jet bridges, gates, stands and holding
//! positions) and the buildings inside the aerodrome, laid flat on the
//! ground at the airport's elevation (Terrarium), painted (runway edges,
//! centrelines, threshold bars, aiming points, touchdown zones and
//! numbers; yellow taxiway centrelines, lead-in lines and hold bars), and
//! lit at night (runway edge, centreline, threshold and end lights,
//! approach lights with their running strobes and PAPIs that turn red and
//! white with the glide path; blue taxiway edges, green centrelines),
//! fading in as the Sun goes down. Downloaded once through Overpass (in a
//! background thread unless [`crate::assets::blocking`]).
//!
//! Drawn close up only, like the terrain: it shows while a local camera
//! does ([`super::ProjView::local_weight`]). Its surfaces are drawn a
//! little nearer the eye than they are (every vertex pulled towards it by
//! a fraction of its distance, which leaves the picture as it is), so they
//! sit on the terrain without fighting it, each kind over the one below.
//!
//! ```ignore
//! let mut ap = engine::geo::airport::Airport::new(gpu, geo);
//! ap.load(32.7336, -117.1897, 4000.0);
//! scene.add(Meta::new("airport3d", "Airport in 3D", 19).only_3d(), Box::new(ap));
//! ```

use super::city::{self, Ground, area2, triangulate};
use super::model::{Mesh, Pose};
use super::proj::{EARTH_M, geo_dir};
use super::{GeoGpu, GeoLayer, Prepare, depth};
use crate::gfx::{Gpu, PipeDesc, entries, uniform_entry};
use bytemuck::{Pod, Zeroable};
use glam::{DMat4, DVec3};
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::mpsc;

/// The contact the Overpass requests carry by default.
pub const CONTACT: &str = "https://github.com/gold-silver-copper/gameta-open";
/// The Overpass instance asked.
const OVERPASS: &str = "https://overpass-api.de/api/interpreter";

/// A point in metres (east, north) from the airport's centre.
type P = (f64, f64);

// ---------------------------------------------------------------- the plan

/// A runway: its two ends (the pavement's), width, the number painted at
/// each end and how far each end's threshold is displaced.
#[derive(Clone, Debug, PartialEq)]
pub struct Runway {
    pub ends: [P; 2],
    pub width_m: f64,
    /// The number at each end, read by a pilot landing over it ("09",
    /// "27R").
    pub numbers: [String; 2],
    pub displaced_m: [f64; 2],
}

impl Runway {
    pub fn length(&self) -> f64 {
        dist(self.ends[0], self.ends[1])
    }

    /// The frame of end `i`: there, looking down the runway.
    fn frame(&self, i: usize) -> Frame {
        let (a, b) = if i == 0 {
            (self.ends[0], self.ends[1])
        } else {
            (self.ends[1], self.ends[0])
        };
        Frame::new(a, b)
    }
}

/// A line with a width (taxiways, stopways, jet bridges).
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub line: Vec<P>,
    pub width_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Terminal,
    Hangar,
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    pub ring: Vec<P>,
    pub height_m: f64,
    pub kind: Kind,
}

/// What surface an area is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Area {
    Apron,
    Taxiway,
    Runway,
}

/// An airport as OpenStreetMap maps it, in metres round its centre.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub runways: Vec<Runway>,
    pub taxiways: Vec<Path>,
    pub stopways: Vec<Path>,
    pub areas: Vec<(Vec<P>, Area)>,
    pub buildings: Vec<Building>,
    pub bridges: Vec<Path>,
    /// Gates (where, ref).
    pub gates: Vec<(P, String)>,
    /// Stands' lead-in lines, and stands mapped as points.
    pub stands: Vec<Vec<P>>,
    pub stand_points: Vec<P>,
    pub holds: Vec<P>,
}

/// An OSM element as Overpass gives it with `out geom`.
struct El {
    id: u64,
    tags: BTreeMap<String, String>,
    /// A node's point, or a way's line.
    pts: Vec<P>,
    /// A relation's outer rings.
    rings: Vec<Vec<P>>,
}

impl El {
    fn tag(&self, k: &str) -> Option<&str> {
        self.tags.get(k).map(String::as_str)
    }

    /// The closed ring of a way (without its repeated last point), or
    /// none.
    fn ring(&self) -> Option<Vec<P>> {
        let (first, last) = (self.pts.first()?, self.pts.last()?);
        if self.pts.len() < 4 || dist(*first, *last) > 0.01 {
            return None;
        }
        Some(self.pts.get(..self.pts.len() - 1)?.to_vec())
    }

    /// Every ring it is: a closed way's, or a relation's outers.
    fn areas(&self) -> Vec<Vec<P>> {
        match self.ring() {
            Some(r) => vec![r],
            None => self.rings.clone(),
        }
    }
}

/// A length in metres from an OSM value ("45", "45 m", "200 ft", "150'").
pub fn metres(v: &str) -> Option<f64> {
    let v = v.trim();
    let (num, k) = if let Some(n) = v.strip_suffix("ft").or_else(|| v.strip_suffix('\'')) {
        (n, 0.3048)
    } else {
        (v.strip_suffix('m').unwrap_or(v), 1.0)
    };
    num.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite() && *x > 0.0)
        .map(|x| x * k)
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Clockwise from north, degrees, from `a` to `b`.
fn bearing(a: P, b: P) -> f64 {
    (b.0 - a.0).atan2(b.1 - a.1).to_degrees().rem_euclid(360.0)
}

/// The two-digit number of a heading ("27" for 270, "36" for 0).
fn number_of(h: f64) -> String {
    let n = (h / 10.0).round() as u32 % 36;
    format!("{:02}", if n == 0 { 36 } else { n })
}

/// Joins pieces of line that share ends into closed rings.
fn join_rings(mut pieces: Vec<Vec<P>>) -> Vec<Vec<P>> {
    let mut out = Vec::new();
    while let Some(mut ring) = pieces.pop() {
        while let (Some(&first), Some(&last)) = (ring.first(), ring.last()) {
            if ring.len() > 3 && dist(first, last) < 0.01 {
                ring.pop();
                out.push(ring);
                break;
            }
            let next = pieces.iter().position(|p| {
                p.first().is_some_and(|&q| dist(q, last) < 0.01)
                    || p.last().is_some_and(|&q| dist(q, last) < 0.01)
            });
            let Some(i) = next else { break };
            let mut p = pieces.swap_remove(i);
            if p.first().is_some_and(|&q| dist(q, last) >= 0.01) {
                p.reverse();
            }
            ring.extend(p.into_iter().skip(1));
        }
    }
    out
}

impl Plan {
    /// The airport in an Overpass answer (`out geom`), round (lat, lon).
    pub fn parse(bytes: &[u8], lat: f64, lon: f64) -> Result<Plan, String> {
        let json: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|e| format!("airport: {e}"))?;
        let elements = json
            .get("elements")
            .and_then(|e| e.as_array())
            .ok_or("airport: no elements")?;
        let k = std::f64::consts::PI / 180.0 * EARTH_M;
        let local = |p: &serde_json::Value| -> Option<P> {
            let (la, lo) = (p.get("lat")?.as_f64()?, p.get("lon")?.as_f64()?);
            Some(((lo - lon) * k * lat.to_radians().cos(), (la - lat) * k))
        };
        let line = |g: Option<&serde_json::Value>| -> Vec<P> {
            g.and_then(|g| g.as_array())
                .map(|g| g.iter().filter_map(local).collect())
                .unwrap_or_default()
        };
        let els: Vec<El> = elements
            .iter()
            .map(|e| {
                let tags = e
                    .get("tags")
                    .and_then(|t| t.as_object())
                    .map(|t| {
                        t.iter()
                            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                            .collect()
                    })
                    .unwrap_or_default();
                let pts = match local(e) {
                    Some(p) => vec![p],
                    None => line(e.get("geometry")),
                };
                let outers = e
                    .get("members")
                    .and_then(|m| m.as_array())
                    .map(|m| {
                        m.iter()
                            .filter(|m| {
                                m.get("role").and_then(|r| r.as_str()).unwrap_or("outer") == "outer"
                            })
                            .map(|m| line(m.get("geometry")))
                            .filter(|l| l.len() > 1)
                            .collect()
                    })
                    .unwrap_or_default();
                El {
                    id: e.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
                    tags,
                    pts,
                    rings: join_rings(outers),
                }
            })
            .collect();
        Ok(Plan::of(&els))
    }

    fn of(els: &[El]) -> Plan {
        let mut plan = Plan::default();
        // Runway pieces: (line, ref, width, displaced).
        let mut pieces: Vec<Piece> = Vec::new();
        for el in els {
            let aeroway = el.tag("aeroway").unwrap_or("");
            let area = el.tag("area") == Some("yes");
            let width = el.tag("width").and_then(metres);
            let is_building = el.tag("building").is_some_and(|b| b != "no");
            if is_building || matches!(aeroway, "terminal" | "hangar") {
                let kind = match (aeroway, el.tag("building")) {
                    ("terminal", _) | (_, Some("terminal")) => Kind::Terminal,
                    ("hangar", _) | (_, Some("hangar")) => Kind::Hangar,
                    _ => Kind::Other,
                };
                let height = el
                    .tag("height")
                    .and_then(metres)
                    .or_else(|| {
                        el.tag("building:levels")
                            .and_then(|l| l.trim().parse::<f64>().ok())
                            .map(|l| l * 4.0 + 1.0)
                    })
                    .unwrap_or(match kind {
                        Kind::Terminal => 16.0,
                        Kind::Hangar => 18.0,
                        Kind::Other => 8.0,
                    })
                    .clamp(3.0, 120.0);
                for ring in el.areas().into_iter().filter(|r| r.len() >= 3) {
                    // The same footprint mapped twice (a building and its
                    // part) once.
                    let a = area2(&ring).abs();
                    let c = centroid(&ring);
                    let twin = plan.buildings.iter().any(|b| {
                        dist(centroid(&b.ring), c) < 3.0
                            && (area2(&b.ring).abs() - a).abs() < 0.15 * a
                    });
                    if !twin {
                        plan.buildings.push(Building {
                            ring,
                            height_m: height,
                            kind,
                        });
                    }
                }
                continue;
            }
            let surface = match aeroway {
                "apron" | "helipad" => Some(Area::Apron),
                "taxiway" | "taxilane" if area => Some(Area::Taxiway),
                "runway" if area => Some(Area::Runway),
                _ => None,
            };
            if let Some(s) = surface {
                plan.areas.extend(
                    el.areas()
                        .into_iter()
                        .filter(|r| r.len() >= 3)
                        .map(|r| (r, s)),
                );
                continue;
            }
            let lines = el.pts.len() >= 2;
            match aeroway {
                "runway" if lines => pieces.push((
                    el.pts.clone(),
                    el.tag("ref")
                        .map(str::to_string)
                        .unwrap_or(format!("#{}", el.id)),
                    width,
                    el.tag("runway") == Some("displaced_threshold"),
                )),
                "taxiway" | "taxilane" if lines => plan.taxiways.push(Path {
                    line: el.pts.clone(),
                    width_m: width.unwrap_or(if aeroway == "taxiway" { 23.0 } else { 12.0 }),
                }),
                "stopway" if lines => plan.stopways.push(Path {
                    line: el.pts.clone(),
                    width_m: width.unwrap_or(45.0),
                }),
                "jet_bridge" if lines => plan.bridges.push(Path {
                    line: el.pts.clone(),
                    width_m: width.unwrap_or(3.5).clamp(2.0, 6.0),
                }),
                "parking_position" if lines => plan.stands.push(el.pts.clone()),
                "parking_position" => plan.stand_points.extend(el.pts.first()),
                "gate" => {
                    if let Some(&p) = el.pts.first() {
                        plan.gates
                            .push((p, el.tag("ref").unwrap_or_default().to_string()));
                    }
                }
                "holding_position" => plan.holds.extend(el.pts.first()),
                _ => {}
            }
        }
        plan.runways = runways(pieces);
        plan
    }
}

/// A piece of runway: its line, ref, width, whether it is a displaced
/// threshold.
type Piece = (Vec<P>, String, Option<f64>, bool);

/// Runways from their pieces: those that share a ref and touch are one
/// runway, from end to end, its thresholds displaced by the pieces mapped
/// as displaced.
fn runways(pieces: Vec<Piece>) -> Vec<Runway> {
    // Groups of touching pieces with one ref.
    let mut groups: Vec<Vec<Piece>> = Vec::new();
    for p in pieces {
        let touches = |g: &Vec<Piece>| {
            g.iter().any(|q| {
                q.1 == p.1
                    && [q.0.first(), q.0.last()].iter().flatten().any(|&&a| {
                        [p.0.first(), p.0.last()]
                            .iter()
                            .flatten()
                            .any(|&&b| dist(a, b) < 1.0)
                    })
            })
        };
        let hits: Vec<usize> = (0..groups.len())
            .filter(|&i| groups.get(i).is_some_and(touches))
            .collect();
        let mut merged = vec![p];
        for &i in hits.iter().rev() {
            merged.extend(groups.swap_remove(i));
        }
        groups.push(merged);
    }
    groups
        .into_iter()
        .filter_map(|g| {
            let ends: Vec<P> = g
                .iter()
                .flat_map(|p| [p.0.first(), p.0.last()])
                .flatten()
                .copied()
                .collect();
            let mut best = (0.0, (0.0, 0.0), (0.0, 0.0));
            for &a in &ends {
                for &b in &ends {
                    if dist(a, b) > best.0 {
                        best = (dist(a, b), a, b);
                    }
                }
            }
            let (len, a, b) = best;
            if len < 50.0 {
                return None;
            }
            let width = g
                .iter()
                .filter_map(|p| p.2)
                .fold(None, |m: Option<f64>, w| Some(m.map_or(w, |m| m.max(w))))
                .unwrap_or(45.0)
                .clamp(10.0, 100.0);
            let mut displaced = [0.0, 0.0];
            for piece in g.iter().filter(|p| p.3) {
                let l: f64 = piece
                    .0
                    .windows(2)
                    .map(|w| match w {
                        [x, y] => dist(*x, *y),
                        _ => 0.0,
                    })
                    .sum();
                let mid = centroid(&piece.0);
                let i = usize::from(dist(mid, b) < dist(mid, a));
                if let Some(d) = displaced.get_mut(i) {
                    *d += l;
                }
            }
            let r = g.first().map(|p| p.1.clone()).unwrap_or_default();
            let parts: Vec<&str> = if r.starts_with('#') {
                Vec::new()
            } else {
                r.split('/').map(str::trim).collect()
            };
            let number = |h: f64| {
                parts
                    .iter()
                    .filter_map(|p| {
                        let n: f64 = p
                            .trim_end_matches(|c: char| c.is_alphabetic())
                            .parse()
                            .ok()?;
                        let off = (n * 10.0 - h).rem_euclid(360.0);
                        Some((off.min(360.0 - off), p.to_uppercase()))
                    })
                    .min_by(|x, y| x.0.total_cmp(&y.0))
                    .filter(|x| x.0 < 45.0)
                    .map(|x| x.1)
                    .unwrap_or_else(|| number_of(h))
            };
            Some(Runway {
                ends: [a, b],
                width_m: width,
                numbers: [number(bearing(a, b)), number(bearing(b, a))],
                displaced_m: displaced,
            })
        })
        .collect()
}

fn centroid(p: &[P]) -> P {
    let n = p.len().max(1) as f64;
    let s = p.iter().fold((0.0, 0.0), |a, q| (a.0 + q.0, a.1 + q.1));
    (s.0 / n, s.1 / n)
}

fn inside(ring: &[P], q: P) -> bool {
    let mut on = false;
    for i in 0..ring.len() {
        let (Some(&a), Some(&b)) = (ring.get(i), ring.get((i + 1) % ring.len())) else {
            continue;
        };
        if (a.1 > q.1) != (b.1 > q.1) && q.0 < a.0 + (q.1 - a.1) / (b.1 - a.1) * (b.0 - a.0) {
            on = !on;
        }
    }
    on
}

/// The distance from `q` to a line, and the unit direction of the nearest
/// segment.
fn to_line(line: &[P], q: P) -> (f64, P) {
    let mut best = (f64::MAX, (1.0, 0.0));
    for w in line.windows(2) {
        let [a, b] = w else { continue };
        let d = (b.0 - a.0, b.1 - a.1);
        let l2 = (d.0 * d.0 + d.1 * d.1).max(1e-9);
        let t = (((q.0 - a.0) * d.0 + (q.1 - a.1) * d.1) / l2).clamp(0.0, 1.0);
        let r = dist(q, (a.0 + d.0 * t, a.1 + d.1 * t));
        if r < best.0 {
            let l = l2.sqrt();
            best = (r, (d.0 / l, d.1 / l));
        }
    }
    best
}

/// A runway end's frame: `s` metres down the runway, `t` to the left.
#[derive(Clone, Copy)]
struct Frame {
    o: P,
    u: P,
    v: P,
}

impl Frame {
    fn new(a: P, b: P) -> Frame {
        let l = dist(a, b).max(1e-9);
        let u = ((b.0 - a.0) / l, (b.1 - a.1) / l);
        Frame {
            o: a,
            u,
            v: (-u.1, u.0),
        }
    }

    fn at(&self, s: f64, t: f64) -> P {
        (
            self.o.0 + self.u.0 * s + self.v.0 * t,
            self.o.1 + self.u.1 * s + self.v.1 * t,
        )
    }
}

// ---------------------------------------------------------------- the mesh

/// A vertex of the airport: metres (east, up, north) from its centre, its
/// normal and colour, and what it is ([`Kind`] numbers in the shader).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub colour: [f32; 3],
    pub kind: f32,
}

/// A light: where (metres, as [`Vertex`]) and how big (m); its colour (HDR)
/// and kind (0 steady, 1 a strobe, 2 a PAPI unit); the way it shines (none:
/// all round) and its phase (a strobe's in its sequence, a PAPI's angle).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Light {
    pub pos: [f32; 4],
    pub colour: [f32; 4],
    pub dir: [f32; 4],
}

// Surface kinds (the shader's).
const K_BUILDING: f32 = 0.0;
const K_APRON: f32 = 1.0;
const K_TAXI: f32 = 2.0;
const K_RUNWAY: f32 = 3.0;
const K_PAINT: f32 = 4.0;
const K_GLASS: f32 = 5.0;

const ASPHALT: [f32; 3] = [0.085, 0.087, 0.09];
const TAXI: [f32; 3] = [0.13, 0.13, 0.13];
const CONCRETE: [f32; 3] = [0.32, 0.31, 0.29];
const WHITE: [f32; 3] = [0.75, 0.75, 0.72];
const YELLOW: [f32; 3] = [0.72, 0.5, 0.06];
const BRIDGE: [f32; 3] = [0.55, 0.56, 0.58];

const L_WHITE: [f32; 3] = [6.0, 5.6, 4.6];
const L_YELLOW: [f32; 3] = [6.0, 4.2, 1.0];
const L_RED: [f32; 3] = [6.0, 0.35, 0.2];
const L_GREEN: [f32; 3] = [0.6, 6.0, 1.6];
const L_BLUE: [f32; 3] = [0.25, 0.45, 2.8];
const L_TAXI_GREEN: [f32; 3] = [0.12, 1.4, 0.35];

/// The airport's geometry and lights, ready to upload.
#[derive(Clone, Debug, Default)]
pub struct Built {
    pub verts: Vec<Vertex>,
    pub lights: Vec<Light>,
    /// The airport's elevation (m).
    pub elev_m: f64,
}

/// Builds the mesh: flat things on the curved ground at `elev`.
struct Out {
    verts: Vec<Vertex>,
    lights: Vec<Light>,
    elev: f64,
}

impl Out {
    /// The ground's height at `p` (the Earth curving away from the centre).
    fn z(&self, p: P, lift: f64) -> f64 {
        self.elev + lift - (p.0 * p.0 + p.1 * p.1) / (2.0 * EARTH_M)
    }

    fn v(&self, p: P, z: f64, normal: [f32; 3], colour: [f32; 3], kind: f32) -> Vertex {
        Vertex {
            pos: [p.0 as f32, z as f32, p.1 as f32],
            normal,
            colour,
            kind,
        }
    }

    /// A flat triangle facing up.
    fn tri(&mut self, a: P, b: P, c: P, lift: f64, colour: [f32; 3], kind: f32) {
        let ccw = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) > 0.0;
        let (b, c) = if ccw { (c, b) } else { (b, c) };
        for p in [a, b, c] {
            let z = self.z(p, lift);
            let v = self.v(p, z, [0.0, 1.0, 0.0], colour, kind);
            self.verts.push(v);
        }
    }

    fn quad(&mut self, q: [P; 4], lift: f64, colour: [f32; 3], kind: f32) {
        let [a, b, c, d] = q;
        self.tri(a, b, c, lift, colour, kind);
        self.tri(a, c, d, lift, colour, kind);
    }

    /// A rectangle in a frame, `s0..s1` along and `t0..t1` across, cut
    /// every 100 m so it keeps to the curved ground.
    fn rect(&mut self, f: &Frame, s: (f64, f64), t: (f64, f64), lift: f64, c: [f32; 3], k: f32) {
        let n = ((s.1 - s.0).abs() / 100.0).ceil().max(1.0) as usize;
        for i in 0..n {
            let a = s.0 + (s.1 - s.0) * i as f64 / n as f64;
            let b = s.0 + (s.1 - s.0) * (i + 1) as f64 / n as f64;
            self.quad(
                [f.at(a, t.0), f.at(b, t.0), f.at(b, t.1), f.at(a, t.1)],
                lift,
                c,
                k,
            );
        }
    }

    /// A ribbon `w` wide along a line, with round joints.
    fn ribbon(&mut self, line: &[P], w: f64, lift: f64, c: [f32; 3], k: f32) {
        for seg in line.windows(2) {
            let [a, b] = seg else { continue };
            if dist(*a, *b) < 1e-3 {
                continue;
            }
            self.rect(
                &Frame::new(*a, *b),
                (0.0, dist(*a, *b)),
                (-w / 2.0, w / 2.0),
                lift,
                c,
                k,
            );
        }
        for &p in line.iter().skip(1).take(line.len().saturating_sub(2)) {
            self.disc(p, w / 2.0, lift, c, k);
        }
    }

    fn disc(&mut self, p: P, r: f64, lift: f64, c: [f32; 3], k: f32) {
        let n = 12;
        for i in 0..n {
            let a = i as f64 / n as f64 * std::f64::consts::TAU;
            let b = (i + 1) as f64 / n as f64 * std::f64::consts::TAU;
            self.tri(
                p,
                (p.0 + r * a.cos(), p.1 + r * a.sin()),
                (p.0 + r * b.cos(), p.1 + r * b.sin()),
                lift,
                c,
                k,
            );
        }
    }

    fn polygon(&mut self, ring: &[P], lift: f64, c: [f32; 3], k: f32) {
        for [i, j, l] in triangulate(ring) {
            let (Some(&a), Some(&b), Some(&d)) = (ring.get(i), ring.get(j), ring.get(l)) else {
                continue;
            };
            self.tri(a, b, d, lift, c, k);
        }
    }

    /// Walls and a roof from `bottom` to `top` metres above the ground at
    /// the ring's centre (`ground`), and a floor if `floor`.
    fn solid(
        &mut self,
        ring: &[P],
        ground: f64,
        (bottom, top): (f64, f64),
        c: [f32; 3],
        k: f32,
        floor: bool,
    ) {
        let drop = self.elev - self.z(centroid(ring), 0.0);
        let mut m = Mesh(Vec::new());
        city::extrude(&mut m, ring, ground + bottom - drop, ground + top - drop, c);
        if floor {
            for [i, j, l] in triangulate(ring) {
                let (Some(&a), Some(&b), Some(&d)) = (ring.get(i), ring.get(j), ring.get(l)) else {
                    continue;
                };
                let z = ground + bottom - drop;
                let v = |p: P| DVec3::new(p.0, z, p.1);
                // Facing down: the other way round from the roof.
                if area2(ring) > 0.0 {
                    m.tri(v(a), v(b), v(d), c);
                } else {
                    m.tri(v(a), v(d), v(b), c);
                }
            }
        }
        self.verts.extend(m.0.into_iter().map(|v| Vertex {
            pos: v.pos,
            normal: v.normal,
            colour: v.colour,
            kind: k,
        }));
    }

    fn light(&mut self, p: P, lift: f64, size: f64, colour: [f32; 3], dir: Option<P>) {
        self.lamp(p, lift, size, colour, 0.0, dir, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn lamp(
        &mut self,
        p: P,
        lift: f64,
        size: f64,
        c: [f32; 3],
        kind: f32,
        dir: Option<P>,
        phase: f32,
    ) {
        let z = self.z(p, lift) as f32;
        let d = dir.unwrap_or((0.0, 0.0));
        self.lights.push(Light {
            pos: [p.0 as f32, z, p.1 as f32, size as f32],
            colour: [c[0], c[1], c[2], kind],
            dir: [d.0 as f32, 0.0, d.1 as f32, phase],
        });
    }
}

/// 7-segment strokes of a character in a cell 1 wide and 3 tall: (x0, x1,
/// y0, y1) in strokes of 0.25.
fn glyph(ch: char) -> Vec<[f64; 4]> {
    let s = 0.25;
    let seg = |c: char| -> [f64; 4] {
        match c {
            'a' => [0.0, 1.0, 3.0 - s, 3.0],
            'b' => [1.0 - s, 1.0, 1.5, 3.0],
            'c' => [1.0 - s, 1.0, 0.0, 1.5],
            'd' => [0.0, 1.0, 0.0, s],
            'e' => [0.0, s, 0.0, 1.5],
            'f' => [0.0, s, 1.5, 3.0],
            _ => [0.0, 1.0, 1.5 - s / 2.0, 1.5 + s / 2.0],
        }
    };
    let segs = match ch {
        '0' => "abcdef",
        '1' => return vec![[0.5 - s / 2.0, 0.5 + s / 2.0, 0.0, 3.0]],
        '2' => "abged",
        '3' => "abgcd",
        '4' => "fgbc",
        '5' => "afgcd",
        '6' => "afgedc",
        '7' => "abc",
        '8' => "abcdefg",
        '9' => "abcdfg",
        'L' => "fed",
        'C' => "afed",
        'R' => "abfeg",
        _ => "",
    };
    segs.chars().map(seg).collect()
}

impl Plan {
    /// The airport's mesh and lights at `elev` metres, its buildings on
    /// `ground` where it is known.
    pub fn build(&self, elev: f64, ground: Option<&Ground>) -> Built {
        let mut o = Out {
            verts: Vec::new(),
            lights: Vec::new(),
            elev,
        };
        for (ring, a) in &self.areas {
            let (lift, c, k) = match a {
                Area::Apron => (0.15, CONCRETE, K_APRON),
                Area::Taxiway => (0.2, TAXI, K_TAXI),
                Area::Runway => (0.25, ASPHALT, K_RUNWAY),
            };
            o.polygon(ring, lift, c, k);
        }
        for t in &self.taxiways {
            o.ribbon(&t.line, t.width_m, 0.25, TAXI, K_TAXI);
        }
        for t in &self.stopways {
            o.ribbon(&t.line, t.width_m, 0.28, [0.11, 0.105, 0.1], K_RUNWAY);
        }
        for r in &self.runways {
            self.runway(&mut o, r);
        }
        self.taxi_paint(&mut o);
        for b in &self.buildings {
            let g = ground.map_or(elev, |g| g.at(centroid(&b.ring).0, centroid(&b.ring).1));
            let (c, k) = match b.kind {
                Kind::Terminal => ([0.6, 0.63, 0.66], K_GLASS),
                Kind::Hangar => ([0.52, 0.54, 0.55], K_BUILDING),
                Kind::Other => ([0.6, 0.56, 0.5], K_BUILDING),
            };
            o.solid(&b.ring, g.max(elev), (-2.0, b.height_m), c, k, false);
        }
        self.bridges_and_gates(&mut o);
        Built {
            verts: o.verts,
            lights: o.lights,
            elev_m: elev,
        }
    }

    /// A runway: its pavement, its paint and its lights.
    fn runway(&self, o: &mut Out, r: &Runway) {
        let (l, w) = (r.length(), r.width_m);
        let f = r.frame(0);
        o.rect(&f, (0.0, l), (-w / 2.0, w / 2.0), 0.3, ASPHALT, K_RUNWAY);
        let paint = 0.36;
        let line = if w >= 30.0 { 0.9 } else { 0.45 };
        // Edges.
        for side in [-1.0, 1.0] {
            let t = side * (w / 2.0 - 1.0);
            o.rect(
                &f,
                (0.0, l),
                (t - line / 2.0, t + line / 2.0),
                paint,
                WHITE,
                K_PAINT,
            );
        }
        // The centreline, between the numbers.
        let (from, to) = (r.displaced_m[0] + 100.0, l - r.displaced_m[1] - 100.0);
        let mut s = from;
        while s + 36.0 <= to {
            o.rect(
                &f,
                (s, s + 36.0),
                (-line / 2.0, line / 2.0),
                paint,
                WHITE,
                K_PAINT,
            );
            s += 60.0;
        }
        for i in 0..2 {
            self.runway_end(o, r, i);
        }
        // Edge lights every 60 m or less, each shining both ways: yellow
        // the last 600 m ahead, red short of a displaced threshold.
        let n = (l / 60.0).ceil().max(1.0) as usize;
        for k in 0..=n {
            let s = l * k as f64 / n as f64;
            for side in [-1.0, 1.0] {
                let p = f.at(s, side * (w / 2.0 + 1.5));
                for (dir, ahead, short) in [
                    ((-f.u.0, -f.u.1), l - s, s < r.displaced_m[0]),
                    (f.u, s, l - s < r.displaced_m[1]),
                ] {
                    let c = if short {
                        L_RED
                    } else if ahead < 600.0 && l > 1500.0 {
                        L_YELLOW
                    } else {
                        L_WHITE
                    };
                    o.light(p, 0.45, 0.5, c, Some(dir));
                }
            }
        }
        // Centreline lights every 15 m on long runways: red and white the
        // last 900 m, red the last 300.
        if l >= 1800.0 && w >= 40.0 {
            let mut s = r.displaced_m[0];
            let mut k = 0;
            while s <= l - r.displaced_m[1] {
                for (dir, ahead) in [((-f.u.0, -f.u.1), l - s), (f.u, s)] {
                    let c = if ahead < 300.0 || (ahead < 900.0 && k % 2 == 1) {
                        L_RED
                    } else {
                        L_WHITE
                    };
                    o.light(f.at(s, 0.6), 0.38, 0.5, c.map(|x| x * 0.6), Some(dir));
                }
                s += 15.0;
                k += 1;
            }
        }
    }

    /// End `i` of a runway: threshold bars, number, aiming point and
    /// touchdown zone; threshold, end and approach lights and a PAPI.
    fn runway_end(&self, o: &mut Out, r: &Runway, i: usize) {
        let f = r.frame(i);
        let (l, w) = (r.length(), r.width_m);
        let disp = r.displaced_m.get(i).copied().unwrap_or(0.0);
        let paint = 0.36;
        // A displaced threshold: arrows up to a bar across.
        if disp > 30.0 {
            let mut s = 20.0;
            while s + 30.0 < disp - 10.0 {
                o.rect(&f, (s, s + 20.0), (-0.45, 0.45), paint, WHITE, K_PAINT);
                for side in [-1.0, 1.0] {
                    let tip = f.at(s + 30.0, 0.0);
                    let q = [
                        tip,
                        f.at(s + 30.0 - 1.3, 0.0),
                        f.at(s + 22.0, side * 4.0),
                        f.at(s + 23.3, side * 4.0),
                    ];
                    o.quad(q, paint, WHITE, K_PAINT);
                }
                s += 60.0;
            }
            o.rect(
                &f,
                (disp - 3.0, disp),
                (-w / 2.0, w / 2.0),
                paint,
                WHITE,
                K_PAINT,
            );
        }
        // Threshold bars: stripes either side of the centre.
        let stripes = ((w / 3.8).round() as usize / 2).clamp(2, 8);
        let half = w / 2.0 - 3.0;
        let pitch = (half - 1.8) / stripes as f64;
        for k in 0..stripes {
            let t = 1.8 + pitch * (k as f64 + 0.5);
            let sw = (pitch * 0.55).min(1.8);
            for side in [-1.0, 1.0] {
                let t = side * t;
                o.rect(
                    &f,
                    (disp + 6.0, disp + 51.0),
                    (t - sw / 2.0, t + sw / 2.0),
                    paint,
                    WHITE,
                    K_PAINT,
                );
            }
        }
        // The number (and its letter nearer the threshold), 18 m tall.
        let number = r.numbers.get(i).cloned().unwrap_or_default();
        let digits: Vec<char> = number.chars().filter(char::is_ascii_digit).collect();
        let letter: Vec<char> = number.chars().filter(|c| c.is_alphabetic()).collect();
        let (cell, gap) = (6.0, 3.0);
        let mut row = disp + 64.0;
        for chars in [letter, digits] {
            if chars.is_empty() {
                continue;
            }
            let width = chars.len() as f64 * (cell + gap) - gap;
            for (k, ch) in chars.iter().enumerate() {
                let x0 = k as f64 * (cell + gap) - width / 2.0;
                for [a, b, c, d] in glyph(*ch) {
                    // Left to right as the pilot reads it: towards -t.
                    o.rect(
                        &f,
                        (row + c * cell, row + d * cell),
                        (-(x0 + b * cell), -(x0 + a * cell)),
                        paint,
                        WHITE,
                        K_PAINT,
                    );
                }
                if *ch == 'R' {
                    let q = [
                        f.at(row + 1.5 * cell, -(x0 + 0.5 * cell)),
                        f.at(row + 1.5 * cell, -(x0 + 0.5 * cell + 1.5)),
                        f.at(row, -(x0 + cell)),
                        f.at(row, -(x0 + cell - 1.5)),
                    ];
                    o.quad(q, paint, WHITE, K_PAINT);
                }
            }
            row += 3.0 * cell + 6.0;
        }
        // The aiming point and touchdown zone, on runways long enough.
        let lat = (w * 0.2 + 4.5).min(w / 2.0 - 5.0);
        if l > 1300.0 {
            for side in [-1.0, 1.0] {
                let t = side * lat;
                o.rect(
                    &f,
                    (disp + 300.0, disp + 345.0),
                    (t - 4.5, t + 4.5),
                    paint,
                    WHITE,
                    K_PAINT,
                );
            }
        }
        if l > 2100.0 {
            for (s, bars) in [(150.0, 3), (450.0, 2), (600.0, 2), (750.0, 1), (900.0, 1)] {
                for side in [-1.0, 1.0] {
                    for b in 0..bars {
                        let t = side * (lat - 3.0 + b as f64 * 3.0);
                        o.rect(
                            &f,
                            (disp + s, disp + s + 22.5),
                            (t - 0.9, t + 0.9),
                            paint,
                            WHITE,
                            K_PAINT,
                        );
                    }
                }
            }
        }
        let out = (-f.u.0, -f.u.1);
        // Threshold lights (green, to the approach) and end lights (red,
        // to a plane rolling out towards this end), every 3 m across.
        let n = (w / 3.0).round().max(2.0) as usize;
        for k in 0..=n {
            let t = -w / 2.0 + w * k as f64 / n as f64;
            o.light(f.at(disp, t), 0.4, 0.8, L_GREEN, Some(out));
            o.light(f.at(0.0, t), 0.4, 0.8, L_RED, Some(f.u));
        }
        if l < 1500.0 {
            return;
        }
        // Approach lights: a bar every 30 m out to 900 m, a crossbar at
        // 300 m, and strobes running in towards the runway.
        let mut s = 30.0;
        while s <= 900.0 {
            for k in -2..=2 {
                o.light(
                    f.at(disp - s, f64::from(k) * 1.0),
                    1.5,
                    1.0,
                    L_WHITE,
                    Some(out),
                );
            }
            if (s - 300.0).abs() < 1.0 {
                for k in -10i32..=10 {
                    if k.abs() > 2 {
                        o.light(
                            f.at(disp - s, f64::from(k) * 1.5),
                            1.5,
                            1.0,
                            L_WHITE,
                            Some(out),
                        );
                    }
                }
            }
            if s >= 330.0 {
                let phase = ((900.0 - s) / 600.0) as f32 * 0.5;
                o.lamp(
                    f.at(disp - s, 0.0),
                    2.2,
                    1.4,
                    [9.0, 9.0, 10.0],
                    1.0,
                    Some(out),
                    phase,
                );
            }
            s += 30.0;
        }
        // A PAPI left of the touchdown zone: from the runway out, units
        // white above 3.5, 3.17, 2.83 and 2.5 degrees.
        for (k, angle) in [3.5f32, 3.17, 2.83, 2.5].iter().enumerate() {
            let t = w / 2.0 + 15.0 + k as f64 * 9.0;
            o.lamp(
                f.at(disp + 300.0, t),
                0.9,
                1.2,
                L_WHITE,
                2.0,
                Some(out),
                *angle,
            );
        }
    }

    /// Whether `q` is on pavement other than `own` (a taxiway's index),
    /// `margin` metres in.
    fn paved(&self, q: P, own: Option<usize>, margin: f64) -> bool {
        self.on_runway(q, margin)
            || self
                .taxiways
                .iter()
                .enumerate()
                .any(|(i, t)| Some(i) != own && to_line(&t.line, q).0 < t.width_m / 2.0 - margin)
            || self.areas.iter().any(|(r, _)| inside(r, q))
    }

    fn on_runway(&self, q: P, margin: f64) -> bool {
        self.runways.iter().any(|r| {
            let f = r.frame(0);
            let d = (q.0 - f.o.0, q.1 - f.o.1);
            let (s, t) = (d.0 * f.u.0 + d.1 * f.u.1, d.0 * f.v.0 + d.1 * f.v.1);
            (-margin..r.length() + margin).contains(&s) && t.abs() < r.width_m / 2.0 + margin
        })
    }

    /// Taxiway centrelines (off the runways), lead-in lines, hold bars;
    /// the taxiways' lights.
    fn taxi_paint(&self, o: &mut Out) {
        for (ti, t) in self.taxiways.iter().enumerate() {
            // The centreline in short steps, the ones on a runway left out;
            // green lights every 15 m along it, blue every 30 m on the edges
            // where no other pavement is.
            let mut walked = 0.0;
            for seg in t.line.windows(2) {
                let [a, b] = seg else { continue };
                let len = dist(*a, *b);
                if len < 1e-3 {
                    continue;
                }
                let f = Frame::new(*a, *b);
                let n = (len / 8.0).ceil() as usize;
                for k in 0..n {
                    let (s0, s1) = (len * k as f64 / n as f64, len * (k + 1) as f64 / n as f64);
                    if !self.on_runway(f.at((s0 + s1) / 2.0, 0.0), 2.0) {
                        o.rect(&f, (s0, s1 + 0.2), (-0.25, 0.25), 0.32, YELLOW, K_PAINT);
                    }
                }
                let mut s = (15.0 - walked % 15.0) % 15.0;
                while s < len {
                    let p = f.at(s, 0.0);
                    let at = walked + s;
                    if !self.on_runway(p, 5.0) {
                        o.light(p, 0.35, 0.4, L_TAXI_GREEN, None);
                        if (at / 15.0).round() as i64 % 2 == 0 {
                            for side in [-1.0, 1.0] {
                                let e = f.at(s, side * (t.width_m / 2.0 + 1.0));
                                if !self.paved(e, Some(ti), -0.5) {
                                    o.light(e, 0.4, 0.45, L_BLUE, None);
                                }
                            }
                        }
                    }
                    s += 15.0;
                }
                walked += len;
            }
        }
        for line in &self.stands {
            o.ribbon(line, 0.3, 0.3, YELLOW, K_PAINT);
        }
        for &p in &self.stand_points {
            o.rect(
                &Frame::new(p, (p.0, p.1 + 1.0)),
                (-2.0, 2.0),
                (-0.2, 0.2),
                0.3,
                YELLOW,
                K_PAINT,
            );
            o.rect(
                &Frame::new(p, (p.0, p.1 + 1.0)),
                (-0.2, 0.2),
                (-2.0, 2.0),
                0.3,
                YELLOW,
                K_PAINT,
            );
        }
        // Hold bars across the taxiway: two solid lines on the taxiway's
        // side, two dashed on the runway's.
        for &h in &self.holds {
            let Some((d, dir, w)) = self
                .taxiways
                .iter()
                .map(|t| {
                    let (d, dir) = to_line(&t.line, h);
                    (d, dir, t.width_m)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
            else {
                continue;
            };
            if d > 20.0 {
                continue;
            }
            let ahead = (h.0 + dir.0 * 20.0, h.1 + dir.1 * 20.0);
            let behind = (h.0 - dir.0 * 20.0, h.1 - dir.1 * 20.0);
            let to_runway = if self.nearest_runway(ahead) < self.nearest_runway(behind) {
                1.0
            } else {
                -1.0
            };
            let f = Frame::new(h, (h.0 + dir.0 * to_runway, h.1 + dir.1 * to_runway));
            for k in 0..4 {
                let s = (k as f64 - 1.5) * 0.6;
                if k < 2 {
                    o.rect(
                        &f,
                        (s - 0.15, s + 0.15),
                        (-w / 2.0, w / 2.0),
                        0.33,
                        YELLOW,
                        K_PAINT,
                    );
                } else {
                    let mut t = -w / 2.0;
                    while t < w / 2.0 {
                        o.rect(
                            &f,
                            (s - 0.15, s + 0.15),
                            (t, (t + 1.0).min(w / 2.0)),
                            0.33,
                            YELLOW,
                            K_PAINT,
                        );
                        t += 2.0;
                    }
                }
            }
        }
    }

    fn nearest_runway(&self, q: P) -> f64 {
        self.runways
            .iter()
            .map(|r| to_line(&[r.ends[0], r.ends[1]], q).0)
            .fold(f64::MAX, f64::min)
    }

    /// Jet bridges: the mapped ones, else one from the nearest terminal to
    /// each gate standing off it; gates on an apron marked.
    fn bridges_and_gates(&self, o: &mut Out) {
        let bridge = |o: &mut Out, a: P, b: P, w: f64| {
            let f = Frame::new(a, b);
            let l = dist(a, b);
            let ring = [
                f.at(0.0, -w / 2.0),
                f.at(l, -w / 2.0),
                f.at(l, w / 2.0),
                f.at(0.0, w / 2.0),
            ];
            o.solid(&ring, o.elev, (3.4, 6.2), BRIDGE, K_BUILDING, true);
            // A leg near the outer end.
            let leg = |s: f64, t: f64| f.at(l * 0.8 + s, t);
            let ring = [
                leg(-0.5, -0.5),
                leg(0.5, -0.5),
                leg(0.5, 0.5),
                leg(-0.5, 0.5),
            ];
            o.solid(
                &ring,
                o.elev,
                (0.0, 3.4),
                [0.3, 0.3, 0.32],
                K_BUILDING,
                false,
            );
        };
        for b in &self.bridges {
            for seg in b.line.windows(2) {
                if let [a, c] = seg
                    && dist(*a, *c) > 0.5
                {
                    bridge(o, *a, *c, b.width_m);
                }
            }
        }
        for (g, _) in &self.gates {
            let mapped = self.bridges.iter().any(|b| to_line(&b.line, *g).0 < 25.0);
            let edge = self
                .buildings
                .iter()
                .filter(|b| b.kind == Kind::Terminal)
                .filter_map(|b| {
                    let mut ring = b.ring.clone();
                    ring.extend(b.ring.first());
                    let (d, _) = to_line(&ring, *g);
                    (!inside(&b.ring, *g)).then_some((d, ring))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, ring)) = edge.filter(|e| (8.0..60.0).contains(&e.0) && !mapped) {
                // The nearest point on the terminal's wall.
                let mut best = (f64::MAX, *g);
                for w in ring.windows(2) {
                    let [a, b] = w else { continue };
                    let dd = (b.0 - a.0, b.1 - a.1);
                    let l2 = (dd.0 * dd.0 + dd.1 * dd.1).max(1e-9);
                    let t = (((g.0 - a.0) * dd.0 + (g.1 - a.1) * dd.1) / l2).clamp(0.0, 1.0);
                    let p = (a.0 + dd.0 * t, a.1 + dd.1 * t);
                    if dist(p, *g) < best.0 {
                        best = (dist(p, *g), p);
                    }
                }
                bridge(o, best.1, *g, 3.5);
            }
            if self
                .areas
                .iter()
                .any(|(r, a)| *a == Area::Apron && inside(r, *g))
            {
                let f = Frame::new(*g, (g.0, g.1 + 1.0));
                o.rect(&f, (-1.5, 1.5), (-0.25, 0.25), 0.3, YELLOW, K_PAINT);
                o.rect(&f, (-0.25, 0.25), (-1.5, 1.5), 0.3, YELLOW, K_PAINT);
            }
        }
    }

    /// The airport's elevation: the median of the ground under its
    /// runways and taxiways.
    pub fn elevation(&self, ground: &Ground) -> f64 {
        let mut h: Vec<f64> = self
            .runways
            .iter()
            .flat_map(|r| {
                (0..=10).map(move |k| {
                    let t = f64::from(k) / 10.0;
                    let [a, b] = r.ends;
                    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
                })
            })
            .chain(self.taxiways.iter().flat_map(|t| t.line.iter().copied()))
            .map(|p| ground.at(p.0, p.1))
            .collect();
        h.sort_by(f64::total_cmp);
        h.get(h.len() / 2).copied().unwrap_or(0.0)
    }
}

// ---------------------------------------------------------------- fetching

/// The Overpass query: every aeroway round the point but the aerodromes
/// themselves, and the buildings inside them.
fn query(lat: f64, lon: f64, radius_m: f64) -> String {
    let around = format!("(around:{radius_m:.0},{lat:.5},{lon:.5})");
    format!(
        "[out:json][timeout:90];nwr[\"aeroway\"=\"aerodrome\"]{around}->.ad;.ad map_to_area->.a;\
         (nwr[\"aeroway\"][\"aeroway\"!=\"aerodrome\"]{around};way[\"building\"](area.a););out geom;"
    )
}

/// The Overpass answer round (lat, lon), from the data root if it was
/// downloaded before; else asked for once with `contact` in the
/// User-Agent, again after a pause if the server is busy (429, 504).
pub fn fetch(lat: f64, lon: f64, radius_m: f64, contact: &str) -> Result<Vec<u8>, String> {
    let name = format!("airport_{lat:.3}_{lon:.3}_{radius_m:.0}.json");
    let path = crate::assets::data_root().join(&name);
    if let Ok(b) = std::fs::read(&path) {
        return Ok(b);
    }
    let q = query(lat, lon, radius_m);
    let agent = format!("demos-airports/0.1 (+{contact})");
    let mut last = String::new();
    for wait in [0u64, 20, 60] {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        let resp = ureq::post(OVERPASS)
            .header("User-Agent", &agent)
            .send_form([("data", q.as_str())]);
        match resp {
            Ok(mut r) => {
                let bytes = r
                    .body_mut()
                    .with_config()
                    .limit(64 << 20)
                    .read_to_vec()
                    .map_err(|e| format!("{OVERPASS}: {e}"))?;
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                }
                let part = path.with_extension("part");
                std::fs::write(&part, &bytes).map_err(|e| format!("{}: {e}", part.display()))?;
                std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))?;
                return Ok(bytes);
            }
            Err(ureq::Error::StatusCode(c @ (429 | 504))) => last = format!("{OVERPASS}: {c}"),
            Err(e) => return Err(format!("{OVERPASS}: {e}")),
        }
    }
    Err(last)
}

/// The airport round (lat, lon): fetched, parsed, laid on the ground.
pub fn build(lat: f64, lon: f64, radius_m: f64, contact: &str) -> Result<Built, String> {
    let bytes = fetch(lat, lon, radius_m, contact)?;
    let plan = Plan::parse(&bytes, lat, lon)?;
    let ground = Ground::new(lat, lon, radius_m).ok();
    let elev = ground.as_ref().map_or(0.0, |g| plan.elevation(g));
    Ok(plan.build(elev, ground.as_ref()))
}

// ---------------------------------------------------------------- the layer

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct AirU {
    m: [[f32; 4]; 4],
    at: [f32; 4],
    sun: [f32; 4],
    up: [f32; 4],
    look: [f32; 4],
    screen: [f32; 4],
}

const GATTRS: [wgpu::VertexAttribute; 4] = wgpu::vertex_attr_array![
    0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32
];
const LATTRS: [wgpu::VertexAttribute; 3] =
    wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];

/// Where an airport was asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Want {
    lat: f64,
    lon: f64,
    radius_m: f64,
}

/// An airport as a layer: empty until [`Airport::load`] has fetched one.
pub struct Airport {
    ground: wgpu::RenderPipeline,
    lamps: wgpu::RenderPipeline,
    ubuf: wgpu::Buffer,
    group: wgpu::BindGroup,
    mesh: Option<(wgpu::Buffer, u32)>,
    lights: Option<(wgpu::Buffer, u32)>,
    want: Option<Want>,
    rx: Option<mpsc::Receiver<Result<Built, String>>>,
    on: bool,
    /// The contact sent to Overpass (the owner's public profile by default).
    pub contact: String,
    pub exposure: f32,
    /// The lights' gain at night.
    pub light_gain: f32,
    /// Why the last load failed, if it did.
    pub error: Option<String>,
    /// The loaded airport's elevation (m).
    pub elev_m: Option<f64>,
}

impl Airport {
    /// An empty airport layer.
    pub fn new(gpu: &Gpu, geo: &GeoGpu) -> Airport {
        let vf = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let size = std::mem::size_of::<AirU>() as u64;
        let layout = gpu
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("airport"),
                entries: &[uniform_entry(0, vf, false, size)],
            });
        let ubuf = gpu.empty("airport", wgpu::BufferUsages::UNIFORM, size);
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("airport"),
            layout: &layout,
            entries: &entries(&[ubuf.as_entire_binding()]),
        });
        let pl = geo.pipeline_layout(gpu, "airport", &[&layout]);
        let module = super::shaders().module(gpu, "geo::airport");
        let gb = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &GATTRS,
        })];
        let ground = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            depth: depth(true),
            buffers: &gb,
            ..PipeDesc::scene(gpu, "airport", &pl, &module, "vs_ground", "fs_ground")
        });
        let lb = [Some(wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Light>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &LATTRS,
        })];
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        let lamps = gpu.pipeline(PipeDesc {
            blend: Some(wgpu::BlendState {
                color: add,
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Zero,
                    dst_factor: wgpu::BlendFactor::One,
                    operation: wgpu::BlendOperation::Add,
                },
            }),
            depth: depth(false),
            buffers: &lb,
            ..PipeDesc::scene(gpu, "airport lights", &pl, &module, "vs_light", "fs_light")
        });
        Airport {
            ground,
            lamps,
            ubuf,
            group,
            mesh: None,
            lights: None,
            want: None,
            rx: None,
            on: false,
            contact: CONTACT.to_string(),
            exposure: 1.0,
            light_gain: 1.0,
            error: None,
            elev_m: None,
        }
    }

    /// Starts fetching the airport within `radius_m` of (lat, lon) (at
    /// once in blocking mode, else in the background: it shows when it is
    /// ready). Nothing happens if it holds or is fetching that one.
    pub fn load(&mut self, lat: f64, lon: f64, radius_m: f64) {
        let want = Want { lat, lon, radius_m };
        if self.want == Some(want) {
            return;
        }
        self.want = Some(want);
        self.mesh = None;
        self.lights = None;
        self.error = None;
        self.elev_m = None;
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let contact = self.contact.clone();
        if crate::assets::blocking() {
            let _ = tx.send(build(lat, lon, radius_m, &contact));
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("airport".into())
            .spawn(move || {
                let _ = tx.send(build(lat, lon, radius_m, &contact));
            });
        if let Err(e) = spawned {
            self.error = Some(format!("airport: {e}"));
        }
    }

    /// Whether an airport is loaded and ready to draw.
    pub fn ready(&self) -> bool {
        self.mesh.is_some()
    }

    fn receive(&mut self, gpu: &Gpu) {
        let Some(rx) = &self.rx else { return };
        match rx.try_recv() {
            Ok(Ok(b)) => {
                self.rx = None;
                self.elev_m = Some(b.elev_m);
                if !b.verts.is_empty() {
                    let buf = gpu.buffer(
                        "airport",
                        wgpu::BufferUsages::VERTEX,
                        bytemuck::cast_slice(&b.verts),
                        40,
                    );
                    self.mesh = Some((buf, b.verts.len() as u32));
                }
                if !b.lights.is_empty() {
                    let buf = gpu.buffer(
                        "airport lights",
                        wgpu::BufferUsages::VERTEX,
                        bytemuck::cast_slice(&b.lights),
                        48,
                    );
                    self.lights = Some((buf, b.lights.len() as u32));
                }
            }
            Ok(Err(e)) => {
                self.rx = None;
                eprintln!("airport: {e}");
                self.error = Some(e);
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => self.rx = None,
        }
    }
}

/// How lit the lights are with the Sun `s` (its sine of elevation) up:
/// dimly at dusk, fully at night, not by day.
fn darkness(s: f64) -> f64 {
    let step = |a: f64, b: f64, x: f64| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    0.3 * step(0.2, 0.02, s) + 0.7 * step(0.03, -0.1, s)
}

impl GeoLayer for Airport {
    fn prepare(&mut self, cx: &mut Prepare<'_>) {
        self.receive(cx.gpu);
        let view = &cx.frame.view;
        let w = view.local_weight();
        let Some(want) = self.want.filter(|_| w > 0.0 && self.mesh.is_some()) else {
            self.on = false;
            return;
        };
        self.on = true;
        let pose = Pose {
            lat: want.lat,
            lon: want.lon,
            ..Pose::default()
        };
        let rot_t = view.globe_rot().transpose();
        let g = DVec3::from_array(geo_dir(want.lat, want.lon));
        let cam = view.camera();
        let at = view.globe_world(g, 0.0) - cam.eye;
        let m = rot_t * pose.axes() * (1.0 / EARTH_M);
        let sun_g = cx.frame.sun.normalize_or(DVec3::Z);
        let sun = rot_t * sun_g;
        let up = rot_t * g;
        let eye_h = (cam.eye.length() - 1.0) * EARTH_M;
        let s = sun_g.dot(g);
        let [sw, sh] = cx.frame.size;
        let focal = f64::from(sh.max(1)) / 2.0 / (cam.fov.to_radians() / 2.0).tan().max(1e-6);
        let u = AirU {
            m: DMat4::from_mat3(m).as_mat4().to_cols_array_2d(),
            at: [at.x as f32, at.y as f32, at.z as f32, cx.fade * w as f32],
            sun: [sun.x as f32, sun.y as f32, sun.z as f32, self.exposure],
            up: [up.x as f32, up.y as f32, up.z as f32, eye_h as f32],
            look: [
                (darkness(s) as f32) * self.light_gain,
                (1.0 - (s + 0.1) / 0.2).clamp(0.0, 1.0) as f32,
                focal as f32,
                0.0,
            ],
            screen: [sw as f32, sh as f32, 1.0, 0.0],
        };
        cx.gpu
            .queue
            .write_buffer(&self.ubuf, 0, bytemuck::bytes_of(&u));
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        if !self.on {
            return;
        }
        pass.set_bind_group(2, &self.group, &[]);
        if let Some((buf, n)) = &self.mesh {
            pass.set_pipeline(&self.ground);
            pass.set_vertex_buffer(0, buf.slice(..));
            pass.draw(0..*n, 0..1);
            crate::gfx::count_draws(1);
        }
        if let Some((buf, n)) = &self.lights {
            pass.set_pipeline(&self.lamps);
            pass.set_vertex_buffer(0, buf.slice(..));
            pass.draw(0..6, 0..*n);
            crate::gfx::count_draws(1);
        }
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// San Diego (KSAN) as Overpass answered, trimmed: runway 09/27 in
    /// three pieces (one its displaced threshold), North Island's 18/36,
    /// a stopway, taxiways, an apron, Terminal 1, a gate, a jet bridge, a
    /// hold and a hangar mapped as a multipolygon of three buildings.
    fn ksan() -> Plan {
        let bytes = include_bytes!("../../tests/samples/ksan_overpass.json");
        Plan::parse(bytes, 32.7336, -117.1897).unwrap()
    }

    /// A relation's outer ring in pieces, some backwards, joins up.
    #[test]
    fn rings_join() {
        let pieces = vec![
            vec![(0.0, 0.0), (10.0, 0.0)],
            vec![(10.0, 10.0), (10.0, 0.0)],
            vec![(10.0, 10.0), (0.0, 10.0), (0.0, 0.0)],
        ];
        let rings = join_rings(pieces);
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0].len(), 4);
        assert!((area2(&rings[0]).abs() - 200.0).abs() < 1e-9);
    }

    #[test]
    fn lengths_parse() {
        assert_eq!(metres("45"), Some(45.0));
        assert_eq!(metres("45 m"), Some(45.0));
        assert!((metres("200 ft").unwrap() - 60.96).abs() < 1e-9);
        assert!((metres("150'").unwrap() - 45.72).abs() < 1e-9);
        assert_eq!(metres("wide"), None);
    }

    #[test]
    fn runways_parse_with_widths_and_numbers() {
        let p = ksan();
        assert_eq!(p.runways.len(), 2, "{:?}", p.runways);
        let main = p
            .runways
            .iter()
            .find(|r| r.numbers.contains(&"27".to_string()))
            .unwrap();
        // 9400 ft of runway and the 1000 ft displaced threshold.
        assert!((main.width_m - 60.96).abs() < 0.01);
        assert!((main.length() - 2865.0).abs() < 30.0, "{}", main.length());
        // 27 is at the east end (planes landing on it head west, 286 true).
        let [a, b] = main.ends;
        let east = if a.0 > b.0 { 0 } else { 1 };
        assert_eq!(main.numbers[east], "27");
        assert_eq!(main.numbers[1 - east], "09");
        // The displaced piece as mapped (209 m; its tag says 1000 ft).
        assert!(
            (main.displaced_m[1 - east] - 209.2).abs() < 1.0,
            "{:?}",
            main.displaced_m
        );
        assert_eq!(main.displaced_m[east], 0.0);
        let ni = p
            .runways
            .iter()
            .find(|r| r.numbers.contains(&"18".to_string()))
            .unwrap();
        assert_eq!(ni.width_m, 61.0);
        assert_eq!(p.taxiways.len(), 3);
        assert!(p.taxiways.iter().all(|t| t.width_m == 23.0));
        assert_eq!((p.gates.len(), p.bridges.len(), p.holds.len()), (1, 1, 1));
    }

    #[test]
    fn areas_and_buildings_triangulate() {
        let p = ksan();
        // Terminal 1 and the hangar's three outer rings.
        assert_eq!(p.buildings.len(), 4);
        assert!(p.buildings.iter().any(|b| b.kind == Kind::Terminal));
        for ring in p
            .buildings
            .iter()
            .map(|b| &b.ring)
            .chain(p.areas.iter().map(|a| &a.0))
        {
            let t = triangulate(ring);
            assert_eq!(t.len(), ring.len() - 2);
            let sum: f64 = t
                .iter()
                .map(|[a, b, c]| area2(&[ring[*a], ring[*b], ring[*c]]).abs() / 2.0)
                .sum();
            let want = area2(ring).abs() / 2.0;
            assert!((sum - want).abs() < 1e-6 * want.max(1.0), "{sum} {want}");
        }
        // Every surface faces up, and the mesh is whole triangles.
        let b = p.build(5.0, None);
        assert!(b.verts.len() > 1000 && b.verts.len().is_multiple_of(3));
        assert!(
            b.verts
                .iter()
                .filter(|v| v.kind != K_BUILDING && v.kind != K_GLASS)
                .all(|v| v.normal[1] == 1.0)
        );
        for tri in b.verts.chunks(3).filter(|t| t[0].normal[1] == 1.0) {
            let [a, bb, c] = [tri[0].pos, tri[1].pos, tri[2].pos];
            let n = (bb[2] - a[2]) * (c[0] - a[0]) - (bb[0] - a[0]) * (c[2] - a[2]);
            assert!(n >= -1e-3, "a flat triangle facing down");
        }
    }

    /// Edge lights stand 1.5 m off both edges every 60 m or less, white,
    /// yellow towards the end; green at the thresholds, red at the ends.
    #[test]
    fn lights_line_the_runway_edges() {
        let p = ksan();
        let r = p
            .runways
            .iter()
            .find(|r| r.numbers.contains(&"27".to_string()))
            .unwrap();
        let f = r.frame(0);
        let b = p.build(5.0, None);
        let st = |l: &Light| {
            let d = (f64::from(l.pos[0]) - f.o.0, f64::from(l.pos[2]) - f.o.1);
            (d.0 * f.u.0 + d.1 * f.u.1, d.0 * f.v.0 + d.1 * f.v.1)
        };
        let edge = r.width_m / 2.0 + 1.5;
        let mut left: Vec<f64> = b
            .lights
            .iter()
            .filter(|l| l.colour[3] == 0.0)
            .map(st)
            .filter(|(s, t)| (t - edge).abs() < 0.01 && (-1.0..r.length() + 1.0).contains(s))
            .map(|(s, _)| s)
            .collect();
        left.sort_by(f64::total_cmp);
        left.dedup_by(|a, b| (*a - *b).abs() < 0.01);
        assert!(left.len() as f64 >= r.length() / 60.0, "{}", left.len());
        for w in left.windows(2) {
            assert!((40.0..=60.0).contains(&(w[1] - w[0])), "{:?}", w);
        }
        assert!(left.first().unwrap().abs() < 0.01);
        assert!((left.last().unwrap() - r.length()).abs() < 0.01);
        let green = b.lights.iter().filter(|l| l.colour[..3] == L_GREEN).count();
        let red_ends = b
            .lights
            .iter()
            .filter(|l| l.colour[..3] == L_RED)
            .map(st)
            .filter(|(s, t)| s.abs() < 0.01 && t.abs() <= r.width_m / 2.0 + 0.01)
            .count();
        assert!(green >= 2 * 20 && red_ends >= 20, "{green} {red_ends}");
    }

    #[test]
    #[ignore = "asks Overpass (live)"]
    fn ksan_live() {
        let b = fetch(32.7336, -117.1897, 4000.0, CONTACT).unwrap();
        let p = Plan::parse(&b, 32.7336, -117.1897).unwrap();
        assert!(
            p.runways
                .iter()
                .any(|r| r.numbers.contains(&"27".to_string()))
        );
        assert!(p.taxiways.len() > 20 && p.buildings.iter().any(|b| b.kind == Kind::Terminal));
    }
}
