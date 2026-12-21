//! Field season. Sight a pair, not a waypoint: a span across a valley,
//! a near and far peak in transit, or the real sun crossing a rock tooth.
use crate::chunks::{EARTH, scale_at};
use crate::hut::Hut;
use crate::terrain::{Land, Sampler, Store};
use crate::traverse::{START, heading, wrapped};
use crate::walker::{FOOTING, Walker};
use glam::{DVec2, dvec2};
use gpu::{Paint, Rect};
use std::sync::Arc;

mod drawing;
mod season;
use drawing::Plate;
pub use drawing::{Book, Cell, Lens, Photo, Print, SIZE};
pub use season::Study;
use season::{DIP, Disc, Pair, Station};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    at: DVec2,
    height: f64,
}

impl Point {
    fn eye(w: Walker) -> Self {
        Self {
            at: dvec2(w.x(), w.y()),
            height: w.eye(),
        }
    }

    fn ground(land: &mut impl Land, at: DVec2) -> Self {
        Self {
            at,
            height: f64::from(land.ground(at.x, at.y, FOOTING).h),
        }
    }

    fn above(self, height: f64, distance: f64) -> f64 {
        height - self.height - distance * distance / (2. * EARTH)
    }

    // The apparent crown is often a cell or two *in front* of the
    // highest REMA sample. Measure the skyline along its bearing; if a
    // nearer ridge wins outside that crown, the mark really is occulted.
    fn silhouette(self, peak: Self, land: &mut impl Land) -> Option<Self> {
        let distance = self.at.distance(peak.at) * scale_at(self.at.x, self.at.y);
        if distance < 1. {
            return None;
        }
        let mut best = (self.above(peak.height, distance) / distance, distance, peak);
        let mut d = 4.;
        while d < distance {
            let at = self.at.lerp(peak.at, d / distance);
            let height = f64::from(land.ground(at.x, at.y, FOOTING).h);
            let slope = self.above(height, d) / d;
            if slope > best.0 {
                best = (slope, d, Self { at, height });
            }
            d += 8.;
        }
        (distance - best.1 <= 3. * antarctica::tiles::Level::Fine.cell()).then_some(best.2)
    }
}

// Pinhole coordinates at unit depth. Divide by the half-width for the chosen lens.
// The sight marks and the developed image use the very same transform.
fn project(right: f64, forward: f64, above: f64, pitch: f64) -> Option<DVec2> {
    let (s, c) = pitch.sin_cos();
    let depth = c * forward + s * above;
    (depth > 0.01).then(|| dvec2(right, c * above - s * forward) / depth)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Fix {
    study: Study,
    rise: f64,
    waterline: Option<DVec2>,
    sun: Option<Disc>,
    span: f64,
    turn: f64,
    tilt: f64,
    reach: f64,
    marks: [Option<DVec2>; 2],
}

impl Fix {
    fn read(study: Study, eye: Point, pair: Pair, yaw: f64, pitch: f64, time: f64) -> Self {
        let k = scale_at(eye.at.x, eye.at.y);
        let ray = |p: Point| {
            let delta = (p.at - eye.at) * k;
            let up = eye.above(p.height, delta.length());
            (delta, up, delta.length().hypot(up))
        };
        let (rays, sun) = match pair {
            Pair::Rocks(points) => (points.map(ray), None),
            Pair::Sun(peak) => {
                let disc = Disc::at(eye, time);
                ([ray(peak), disc.ray()], Some(disc))
            }
        };
        let waterline = if let Pair::Sun(peak) = pair {
            let d = peak.at - eye.at;
            project(
                d.dot(-heading(yaw).perp()),
                d.dot(heading(yaw)),
                -d.length() * DIP.to_radians().tan(),
                pitch,
            )
            .map(|p| p / study.brief().lens)
        } else {
            None
        };
        let [a, b] = rays.map(|(d, _, _)| d.x.atan2(d.y));
        let arc = wrapped(b - a);
        let centre = a + arc * 0.5;
        let bearings = rays.map(|(d, above, distance)| {
            let mark = project(
                d.dot(-heading(yaw).perp()),
                d.dot(heading(yaw)),
                above,
                pitch,
            )
            .map(|p| p / study.brief().lens);
            (mark, above.atan2(d.dot(heading(centre))), distance)
        });
        let [left, right] = bearings;
        Self {
            study,
            waterline,
            sun,
            span: arc.to_degrees(),
            rise: (right.1 - left.1).to_degrees(),
            turn: wrapped(centre - yaw).to_degrees(),
            tilt: ((left.1 + right.1) * 0.5 - pitch).to_degrees() - study.brief().headroom,
            reach: left.2.max(right.2),
            marks: bearings.map(|b| b.0),
        }
    }

    fn aligned(self) -> bool {
        (self.span - self.study.brief().opening).abs() <= self.study.brief().tolerance
    }

    fn open(self) -> bool {
        self.aligned()
            && match self.study {
                Study::Spires => true,
                Study::Organ => (7.0..=15.0).contains(&self.rise),
                Study::Transit => (season::MIN_RISE..=4.).contains(&self.rise),
            }
    }

    fn rings(self, visible: Visibility) -> impl Iterator<Item = DVec2> {
        // The wires pick up the pair only on the survey arc. At the hut
        // (54 degrees) a projected bearing can lie on a wall or the cat:
        // the terrain profile tests relief, not the buildings in front.
        let paired = self.open() && visible == Visibility::Clear;
        self.marks.into_iter().flatten().filter(move |_| paired)
    }

    fn aim(self, visible: Visibility) -> Result<(), String> {
        if visible == Visibility::Fog {
            return Err(format!(
                "Veiled: need {:.0} m sight. R restore field weather",
                self.reach
            ));
        }
        if visible == Visibility::Inland {
            return Err("Lower wire on ice. Q then move towards the water".into());
        }
        if visible == Visibility::Ridge {
            return Err(match self.study {
                Study::Spires => "Ridge hides a summit. Q lower and skirt north",
                Study::Organ => "Hidden pipe. Q lower and cross the slope",
                Study::Transit => "Skyline blocked. J/K retime or Q change station",
            }
            .into());
        }
        if !self.aligned() {
            return Err(match self.study {
                Study::Spires => {
                    let change = if self.span < self.study.brief().opening {
                        "open"
                    } else {
                        "close"
                    };
                    format!("Q lower   Follow the needle to {change} the angle")
                }
                Study::Organ => "Q lower   Move across the snow to stack the pipes".into(),
                Study::Transit => {
                    let key = if self.span > 0. {
                        "K later"
                    } else {
                        "J earlier"
                    };
                    format!("{key}   Bring the sun over the tooth   R reset")
                }
            });
        }
        if !self.open() {
            return Err(match self.study {
                Study::Transit => "Need 1.3 to 4 deg of sky. R reset or Q shift shore",
                _ => "Need a 7 to 15 deg rise. Q lower and change distance",
            }
            .into());
        }
        if self.turn.abs() > 2. {
            let side = if self.turn < 0. { "left" } else { "right" };
            return Err(format!(
                "Pan {side} {:.0} deg   Centre the pair",
                self.turn.abs()
            ));
        }
        if self.tilt.abs() > 3. {
            let way = if self.tilt > 0. { "up" } else { "down" };
            return Err(format!(
                "Tilt {way} {:.0} deg   Balance the pair",
                self.tilt.abs()
            ));
        }
        if self.study == Study::Transit && !self.waterline.is_some_and(|v| v.y.abs() < 0.48) {
            return Err("Tilt down to include the reflection".into());
        }
        let margin = if self.study == Study::Spires {
            0.32
        } else {
            0.39
        };
        if !self
            .marks
            .iter()
            .all(|p| p.is_some_and(|v| v.x.abs() < 0.94 && v.y.abs() < margin))
        {
            return Err("Both sights must fit. Q then change station".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Visibility {
    Clear,
    Ridge,
    Inland,
    Fog,
}

#[derive(Debug, PartialEq)]
enum Phase {
    Ski,
    // The tripod fixes the origin, not the direction. Only the air
    // and the operator's hands can change the shot after planting.
    Finder { station: Station },
    Plate(Arc<Plate>, Paper),
}

#[derive(Debug, PartialEq)]
enum Paper {
    Exposed,
    Album,
    Filed,
}

#[derive(Debug, PartialEq)]
pub struct Trip {
    pub study: Study,
    pair: Pair,
    phase: Phase,
}

impl Trip {
    pub fn new(study: Study, land: &mut impl Land) -> Self {
        Self {
            study,
            pair: study.brief().subjects.map(|at| Point::ground(land, at)),
            phase: Phase::Ski,
        }
    }

    pub fn face_subject(&self, w: &mut Walker) {
        let fix = self.fix(*w, self.study.brief().departure);
        w.set_yaw((w.yaw() + (fix.turn as f32).to_radians()).rem_euclid(std::f32::consts::TAU));
        w.pitch = (fix.tilt as f32).to_radians() * 0.78;
    }

    pub fn busy(&self) -> bool {
        self.on_tripod() || matches!(self.phase, Phase::Plate(_, Paper::Album))
    }

    pub fn on_tripod(&self) -> bool {
        matches!(self.phase, Phase::Finder { .. })
    }

    pub fn complete(&self) -> bool {
        self.plate().is_some()
    }

    fn plate(&self) -> Option<&Arc<Plate>> {
        match &self.phase {
            Phase::Plate(p, Paper::Album | Paper::Filed) => Some(p),
            _ => None,
        }
    }

    pub fn homeward(&self) -> bool {
        matches!(self.phase, Phase::Plate(_, Paper::Exposed))
    }

    fn fix(&self, w: Walker, time: f64) -> Fix {
        Fix::read(
            self.study,
            Point::eye(w),
            match self.phase {
                Phase::Finder {
                    station: Station::Clear(pair),
                } => pair,
                _ => self.pair,
            },
            f64::from(w.yaw()),
            f64::from(w.pitch),
            time,
        )
    }

    fn visibility(&self, fix: Fix, sight: f32, land: &mut impl Land) -> Visibility {
        match self.phase {
            _ if fix.reach > f64::from(sight) => Visibility::Fog,
            Phase::Finder {
                station: Station::Ridge,
            } => Visibility::Ridge,
            Phase::Finder {
                station: Station::Inland,
            } => Visibility::Inland,
            // Only a plausible exposure needs a trace. The finder,
            // status and shutter all check the very same sight.
            Phase::Finder { .. } if fix.open() && fix.sun.is_some_and(|sun| !sun.clear(land)) => {
                Visibility::Ridge
            }
            _ => Visibility::Clear,
        }
    }

    // Local gradient of bearing B minus bearing A. No waypoint at a
    // solution: a skier can cross the arc anywhere or follow it along.
    pub fn course(&self, w: Walker) -> Option<f64> {
        if !matches!(self.phase, Phase::Ski) {
            return None;
        }
        let peaks = match self.pair {
            Pair::Sun(peak) => {
                let d = peak.at - Point::eye(w).at;
                return Some(wrapped(d.x.atan2(d.y) - f64::from(w.yaw())));
            }
            Pair::Rocks(peaks) => peaks,
        };
        let fix = self.fix(w, 0.);
        if fix.aligned() {
            return None;
        }
        let [a, b] = peaks.map(|p| {
            let d = p.at - Point::eye(w).at;
            d.perp() / d.length_squared().max(1.)
        });
        let dir = (b - a) * (self.study.brief().opening - fix.span).signum();
        Some(wrapped(dir.x.atan2(dir.y) - f64::from(w.yaw())))
    }

    fn plantable(w: Walker, hut: Option<Hut>) -> bool {
        w.on.grounded && !hut.is_some_and(|h| h.on_deck(w)) && w.speed() < 1.
    }

    /// Consume the frame while operating the camera or inspecting a print.
    pub fn operate(
        &mut self,
        w: &mut Walker,
        hut: Option<Hut>,
        land: &mut impl Land,
        sight: f32,
        action: Action,
    ) -> bool {
        match &mut self.phase {
            Phase::Ski if matches!(action, Action::Use(_)) && Self::plantable(*w, hut) => {
                let eye = Point::eye(*w);
                let station = self.pair.station(eye, land);
                w.on.vel = glam::DVec3::ZERO;
                self.phase = Phase::Finder { station };
            }
            Phase::Finder { .. } => match action {
                Action::Pack => self.phase = Phase::Ski,
                Action::Use(time) => {
                    let fix = self.fix(*w, time);
                    if fix.aim(self.visibility(fix, sight, land)).is_ok() {
                        self.phase = Phase::Plate(
                            Arc::new(Plate::expose(land, *w, fix, time)),
                            if hut.is_some() {
                                Paper::Exposed
                            } else {
                                Paper::Album
                            },
                        );
                    }
                }
                Action::Look(turn) => w.look(turn.x, -turn.y, 1.),
            },
            Phase::Plate(_, phase) => match (&*phase, action) {
                (Paper::Album, Action::Use(_) | Action::Pack) if hut.is_none() => {
                    self.phase = Phase::Ski
                }
                (Paper::Album, Action::Use(_) | Action::Pack) => *phase = Paper::Filed,
                (Paper::Album, Action::Look(_)) => (),
                (_, Action::Use(_)) if hut.is_some_and(|h| h.at_radio(*w)) => *phase = Paper::Album,
                _ => return false,
            },
            _ => return false,
        }
        true
    }

    pub fn status(&self, w: Walker, sight: f32, time: f64, store: &Store) -> String {
        let state = match self.phase {
            Phase::Ski => "ski",
            Phase::Finder { .. } => "finder",
            Phase::Plate(_, Paper::Exposed) => "plate",
            Phase::Plate(_, Paper::Album) => "album",
            Phase::Plate(_, Paper::Filed) => "filed",
        };
        let f = self.fix(w, time);
        let visibility = self.visibility(f, sight, &mut Sampler::new(store));
        format!(
            " photo {state} span {:.2} pan {:.2} tilt {:.2} pitch {:.2} visibility {visibility:?} ready {} rise {:.2} study {:?}",
            f.span,
            f.turn,
            f.tilt,
            w.pitch.to_degrees(),
            matches!(self.phase, Phase::Finder { .. }) && f.aim(visibility).is_ok(),
            f.rise,
            self.study
        )
    }

    pub fn guide(&self, w: Walker, hut: Option<Hut>, sight: f32, range: f64, time: f64) -> String {
        let fix = self.fix(w, time);
        if self.complete() {
            return "Twin Spires filed   E at radio: print   M B fieldbook".into();
        }
        if self.homeward() {
            return if hut.is_some_and(|h| h.at_radio(w)) {
                "E develop the plate at Kestrel".into()
            } else if hut.is_some_and(|h| h.on_deck(w)) {
                "Walk inside to the radio   E develop".into()
            } else if w.skis {
                format!("Kestrel {range:.0} m   Follow needle   S brake   G walk")
            } else if range < 24. {
                format!("Walk to the ramp   {range:.0} m   Follow needle")
            } else {
                format!("Kestrel via ramp   {range:.0} m   G skis")
            };
        }
        if hut.is_some_and(|h| h.on_deck(w)) {
            return "Twin Spires   W down ramp   G skis on snow".into();
        }
        if fix.reach > f64::from(sight) {
            return "Snow veil   R field weather   M map".into();
        }
        if self.study == Study::Transit {
            return "Stop when wire reads WATER   E tripod   J/K sun clock".into();
        }
        if fix.open() {
            return if Self::plantable(w, hut) {
                "Angle in range   E plant camera".into()
            } else if w.skis {
                "Angle in range   S brake or G walk   E plant".into()
            } else {
                "Angle in range   Stop and press E to plant".into()
            };
        }
        if self.study == Study::Organ {
            return if fix.aligned() {
                "Aligned   Move closer or back for a 7 to 15 deg rise".into()
            } else {
                "Move with needle   A/D strafe   Shift run   E check".into()
            };
        }
        let change = if fix.span < self.study.brief().opening {
            "widen"
        } else {
            "narrow"
        };
        let travel = if w.skis {
            "W skate   S brake"
        } else {
            "G skis   Walk or run"
        };
        format!("Follow needle to {change}   {travel}   E finder")
    }

    pub fn note(&self, w: Walker, hut: Option<Hut>, time: f64, store: &Store) -> String {
        if let Phase::Plate(plate, _) = &self.phase {
            return format!("Plate secured   {:.1} deg", plate.fix.span);
        }
        if hut.is_some_and(|h| h.on_deck(w)) {
            return format!(
                "Ski NW or north past cat. Open to {} deg",
                self.study.brief().opening
            );
        }
        let fix = self.fix(w, time);
        match self.study {
            Study::Spires => format!(
                "Twin Spires   {:.1} / {} deg",
                fix.span,
                self.study.brief().opening
            ),
            Study::Organ => format!(
                "Ice Organ   Offset {:+.1} deg / 0   Rise {:.1} deg",
                fix.span, fix.rise
            ),
            Study::Transit => {
                let line = if self
                    .pair
                    .reflection(Point::eye(w), &mut Sampler::new(store))
                {
                    "WATER   Stop here"
                } else {
                    "Ice   W follow needle"
                };
                format!("Sun Bridge   Lower wire at -{DIP} deg: {line}")
            }
        }
    }

    pub fn draw(
        &self,
        p: &mut Paint,
        w: Walker,
        sight: f32,
        warmth: f32,
        time: f64,
        store: &Store,
    ) -> bool {
        match &self.phase {
            Phase::Finder { .. } => {
                let fix = self.fix(w, time);
                let visible = self.visibility(fix, sight, &mut Sampler::new(store));
                drawing::finder(p, w, fix, visible, warmth, sight, time);
            }
            Phase::Plate(plate, Paper::Album) => plate.draw(p, false),
            _ => return false,
        }
        true
    }

    pub fn fov(&self, screen: Rect) -> Option<f32> {
        matches!(self.phase, Phase::Finder { .. }).then(|| drawing::fov(screen, self.study))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Look(glam::Vec2),
    Use(f64),
    Pack,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::Ground;
    use crate::traverse::Line;
    use crate::walker::Intent;
    use glam::Vec2;

    #[test]
    fn a_visible_tooth_alone_does_not_make_a_solar_window() {
        struct Strait {
            edge: f64,
            shore: f64,
            background: f64,
        }
        impl Land for Strait {
            fn ground(&mut self, x: f64, y: f64, _: f32) -> Ground {
                Ground {
                    sea: (self.shore..900.).contains(&y),
                    h: if (1450.0..1600.).contains(&y) && x > self.edge {
                        self.background as f32
                    } else {
                        0.
                    },
                    ..Ground::default()
                }
            }
        }
        let eye = Point {
            at: DVec2::ZERO,
            height: 2.,
        };
        let target = Pair::Sun(Point {
            at: DVec2::Y * 1000.,
            height: 100.,
        });
        let mut land = Strait {
            edge: -100.,
            shore: 90.,
            background: 0.,
        };
        assert_eq!(target.station(eye, &mut land), Station::Inland);
        land.shore = 10.;
        assert!(matches!(target.station(eye, &mut land), Station::Clear(_)));
        // The ridge beyond the tooth masks even the highest allowed sun.
        land.background = 500.;
        let mut disc = Disc {
            eye,
            azimuth: 0.,
            altitude: 8_f64.to_radians(),
        };
        assert!(!disc.clear(&mut land));
        // A ridge beyond the right limb leaves a centred disc clear,
        // even though it clips the same disc farther east within the accepted alignment.
        land.edge = 30.;
        assert!(matches!(target.station(eye, &mut land), Station::Clear(_)));
        assert!(disc.clear(&mut land));
        disc.azimuth = 0.85_f64.to_radians();
        assert!(!disc.clear(&mut land));
        land.background = 210.;
        assert!(!disc.clear(&mut land));
        disc.altitude = 9.4_f64.to_radians();
        assert!(disc.clear(&mut land));
    }

    #[test]
    fn field_studies_demand_motion_and_light_and_share_one_book() -> Result<(), String> {
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let land = &mut Sampler::new(&store);
        let mut book = Book::default();
        for study in [Study::Organ, Study::Transit] {
            let brief = study.brief();
            let p = brief.launch;
            assert_eq!(
                land.ground(p.x, p.y, FOOTING).cell,
                antarctica::tiles::Level::Fine.cell() as f32
            );
            let mut w = Walker::set_down(land, p.x, p.y, 0.).ok_or("no landing")?;
            let mut trip = Trip::new(study, land);
            trip.face_subject(&mut w);
            let clear = 150_000.;
            let time = brief.departure + if study == Study::Transit { 1200. } else { 0. };
            let expose = Action::Use(time);
            w.step(land, Intent::default(), 1. / 60.);
            trip.operate(&mut w, None, land, clear, expose);
            let aim = |trip: &Trip, w| {
                let f = trip.fix(w, time);
                Action::Look(Vec2::new(
                    f.turn.to_radians() as f32,
                    f.tilt.to_radians() as f32,
                ))
            };
            let look = aim(&trip, w);
            trip.operate(&mut w, None, land, clear, look);
            trip.operate(&mut w, None, land, clear, expose);
            assert!(trip.on_tripod(), "solvable without moving: {study:?}");
            trip.operate(&mut w, None, land, clear, Action::Pack);
            let mut go = Intent {
                run: true,
                ..Intent::default()
            };
            match study {
                Study::Organ => go.right = 1.,
                _ => go.forward = 1.,
            }
            for _ in 0..3600 {
                w.step(land, go, 1. / 60.);
                if match study {
                    Study::Organ => trip.course(w).is_none(),
                    _ => trip.pair.reflection(Point::eye(w), land),
                } {
                    break;
                }
            }
            for _ in 0..30 {
                w.step(land, Intent::default(), 1. / 60.);
            }
            trip.operate(&mut w, None, land, clear, expose);
            let look = aim(&trip, w);
            trip.operate(&mut w, None, land, clear, look);
            if study == Study::Transit {
                trip.operate(&mut w, None, land, clear, Action::Use(brief.departure));
                assert!(trip.on_tripod(), "the sun has not crossed yet");
            }
            trip.operate(&mut w, None, land, 40., expose);
            book.file(&trip);
            assert!(!book.has(study));
            let fix = trip.fix(w, time);
            assert!(
                fix.aim(trip.visibility(fix, clear, land)).is_ok(),
                "{study:?}: {trip:?} {fix:?}"
            );
            trip.operate(&mut w, None, land, clear, expose);
            book.file(&trip);
            assert!(book.has(study));
            trip.operate(&mut w, None, land, clear, Action::Pack);
            assert!(!trip.complete());
        }
        assert_eq!(book.len(), 2);
        Ok(())
    }

    #[test]
    fn the_apparent_crown_can_move_but_not_onto_a_foreground_ridge() {
        struct Ridge(f64);
        impl Land for Ridge {
            fn ground(&mut self, x: f64, _: f64, _: f32) -> Ground {
                Ground {
                    h: if (x - self.0).abs() < 8. { 120. } else { 0. },
                    ..Default::default()
                }
            }
        }
        let eye = Point {
            at: DVec2::ZERO,
            height: 2.,
        };
        let peak = Point {
            at: DVec2::X * 1000.,
            height: 100.,
        };
        let front = eye.silhouette(peak, &mut Ridge(960.)).unwrap();
        assert!(front.at.x < peak.at.x && front.height > peak.height);
        assert!(eye.silhouette(peak, &mut Ridge(450.)).is_none());
    }

    #[test]
    fn the_finder_does_not_paint_a_summit_through_kestrel() -> Result<(), String> {
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let land = &mut Sampler::new(&store);
        let hut = Hut::build(land, Line::North);
        let mut trip = Trip::new(Study::Spires, land);
        // Just outside the east wall. The bearing to the western summit
        // projects near dead centre, but the operator sees solid cladding.
        let k = scale_at(START.x, START.y);
        let p = START + dvec2(2.5 + 3.4, -15. + 2.4) / k;
        let mut w = Walker::set_down(land, p.x, p.y, 264_f32.to_radians()).ok_or("no footing")?;
        w.pitch = 27_f32.to_radians();
        w.step(land, Intent::default(), 1. / 60.);
        let clear = 150_000.;
        assert!(trip.operate(&mut w, Some(hut), land, clear, Action::Use(0.)));
        let fix = trip.fix(w, 0.);
        let air = trip.visibility(fix, clear, land);
        assert!(air == Visibility::Clear && !fix.open());
        assert!(fix.marks.into_iter().flatten().any(|p| p.length() < 0.1));
        assert!(fix.rings(air).next().is_none());
        assert!(fix.aim(air).is_err());
        Ok(())
    }

    #[test]
    fn two_ski_lines_admit_a_fix_only_after_clearing_the_air_and_framing_it() -> Result<(), String>
    {
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let land = &mut Sampler::new(&store);
        let hut = Hut::build(land, Line::North);
        let use_camera = Action::Use(0.);
        let mut positions = Vec::new();
        for bearing in [0_f32, -45.] {
            let mut trip = Trip::new(Study::Spires, land);
            let p = hut.map_exit();
            let mut w = Walker::set_down(land, p.x, p.y, bearing.to_radians()).ok_or("no snow")?;
            w.skis = true;
            // The needle is the local derivative, not a cached goal.
            let course = trip.course(w).ok_or("no course")?;
            let next = p + heading(course + f64::from(w.yaw()));
            let closer = Walker::set_down(land, next.x, next.y, w.yaw()).ok_or("no footing")?;
            assert!(trip.fix(closer, 0.).span > trip.fix(w, 0.).span);
            for _ in 0..6000 {
                if trip.fix(w, 0.).span >= Study::Spires.brief().opening - 1. {
                    break;
                }
                w.step(
                    land,
                    Intent {
                        forward: 1.,
                        ..Default::default()
                    },
                    1. / 60.,
                );
            }
            for _ in 0..100 {
                w.step(
                    land,
                    Intent {
                        forward: -1.,
                        ..Default::default()
                    },
                    1. / 60.,
                );
            }
            assert!(
                trip.fix(w, 0.).open() && trip.course(w).is_none(),
                "{bearing}: {:?}",
                trip.fix(w, 0.)
            );
            positions.push(Point::eye(w).at);
            let clear = 100_000.;
            assert!(trip.operate(&mut w, Some(hut), land, clear, use_camera));
            // Both bearings fit but the lens is pointed the wrong way.
            trip.operate(&mut w, Some(hut), land, clear, use_camera);
            assert!(!trip.homeward());
            trip.operate(&mut w, Some(hut), land, clear, Action::Pack);
            assert!(matches!(trip.phase, Phase::Ski));
            trip.operate(&mut w, Some(hut), land, clear, use_camera);
            let f = trip.fix(w, 0.);
            assert!(f.rings(Visibility::Fog).next().is_none());
            assert!(f.rings(Visibility::Ridge).next().is_none());
            let delta = Vec2::new(f.turn.to_radians() as f32, f.tilt.to_radians() as f32);
            trip.operate(&mut w, Some(hut), land, clear, Action::Look(delta));
            assert_eq!(trip.fix(w, 0.).rings(Visibility::Clear).count(), 2);
            trip.operate(&mut w, Some(hut), land, 40., use_camera);
            assert!(!trip.homeward());
            trip.operate(&mut w, Some(hut), land, clear, use_camera);
            assert!(trip.homeward() && !trip.complete());
            assert!(
                !trip.operate(&mut w, Some(hut), land, clear, use_camera),
                "cannot develop outside"
            );
            let mut desk = hut.start(land).ok_or("no desk")?;
            trip.operate(&mut desk, Some(hut), land, clear, use_camera);
            assert!(trip.complete() && matches!(trip.phase, Phase::Plate(_, Paper::Album)));
            trip.operate(&mut desk, Some(hut), land, clear, Action::Pack);
            assert!(trip.complete() && matches!(trip.phase, Phase::Plate(_, Paper::Filed)));
        }
        let [a, b] = positions.as_slice() else {
            return Err("missing observation".into());
        };
        assert!(
            a.distance(*b) > 200.,
            "the two fixes must represent distinct sites"
        );
        Ok(())
    }
}
