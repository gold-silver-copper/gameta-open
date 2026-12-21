//! A flagged survey line between the spires of Queen Maud Land. A loaded
//! snowcat carries the skis to the break of slope, then stays where parked.
//! Positions in map metres; velocities, track spacing and limits in ground metres.

use crate::chunks::scale_at;
use crate::hut::{Deck, Hut, Panel};
use crate::render::{ThingVertex, View};
use crate::spires::{Action, Study, Trip};
use crate::stations::Stations;
use crate::terrain::{Land, Sampler};
use crate::walker::{FOOTING, Intent, Walker};
use crate::weather::Air;
use glam::{DVec2, Vec3};
use std::f64::consts::{PI, TAU};

// On committed REMA 34_51: an undulating approach, then a 22% pitch
// down to the snow apron under Ulvetanna. The pole is fictional.
pub const START: DVec2 = DVec2::new(288_960.0, 1_964_928.0);
const POLE: DVec2 = DVec2::new(288_960.0, 1_965_856.0);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    North,
    East,
}

impl Line {
    pub fn mast(self) -> DVec2 {
        match self {
            Self::North => POLE,
            Self::East => START + DVec2::X * 1920.,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::North => "NORTH APRON",
            Self::East => "EAST FLATS",
        }
    }

    fn other(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::North,
        }
    }
}

const GRADE_LIMIT: f64 = 0.18;
const BOARD: f64 = 4.5;
const PARK_SPEED: f64 = 0.6;
const RADIUS: f64 = 6.0;
const RUN: f32 = 8.0;

/// Time-weighted run, not a frame average. Take five pen positions a second.
#[derive(Default)]
struct Record {
    seconds: f32,
    metres: f32,
    gust: f32,
    trace: Vec<f32>,
}

impl Record {
    fn read(&mut self, dt: f32, wind: f32) {
        let step = dt.min(RUN - self.seconds);
        if step <= 0. {
            return;
        }
        self.seconds += step;
        self.metres += step * wind;
        self.gust = self.gust.max(wind);
        while (self.trace.len() as f32) < self.seconds * 5. {
            self.trace.push(wind);
        }
    }

    fn report(&self) -> String {
        format!("mean {:.1}   gust {:.1} m/s", self.metres / RUN, self.gust)
    }
}

// A game reserve, not a medical model. Work reduces net heat loss;
// hands cool fastest while standing still in a katabatic wind.
fn heat_rate(air: Air, sheltered: bool, moving: bool) -> f32 {
    if sheltered {
        return 3.5;
    }
    let cold = (-air.temperature).max(0.) * 0.011 + air.speed.sqrt() * 0.085;
    -(0.18 + cold) * if moving { 0.64 } else { 1. }
}

#[derive(Debug, PartialEq)]
enum Leg {
    Spires(Trip),
    Roam,
    Kit,
    Outbound,
    Survey,
    Count,
    Return,
    Home,
    Complete,
    Rescue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Limit {
    Clear,
    Grade,
    Sea,
    Station,
}

#[derive(Clone, Copy, Debug)]
pub struct Cat {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    // Left/right sprocket speeds at the shoes (m/s) and integrated phase.
    belts: DVec2,
    travel: DVec2,
    rock: DVec2,
    reaction: DVec2,
    slip: f64,
    pub v: DVec2,
    pub impact: Option<f32>,
    coast: crate::yard::Coast,
    yaw_rate: f64,
    throttle: f32,
    limit: Limit,
}

impl Cat {
    fn new(x: f64, y: f64, yaw: f64) -> Self {
        Self {
            x,
            y,
            h: 0.0,
            yaw,
            pitch: 0.0,
            roll: 0.0,
            travel: DVec2::ZERO,
            belts: DVec2::ZERO,
            rock: DVec2::ZERO,
            reaction: DVec2::ZERO,
            slip: 0.0,
            v: DVec2::ZERO,
            impact: None,
            coast: Default::default(),
            yaw_rate: 0.0,
            throttle: 0.0,
            limit: Limit::Clear,
        }
    }
}

pub struct Traverse {
    cat: Cat,
    pub aboard: bool,
    leg: Leg,
    trail: crate::cat::Trail,
    signals: Signals,
    hut: Option<Hut>,
    pub warmth: f32,
    tea: bool,
    record: Record,
}

#[derive(Default)]
struct Signals {
    tension: f32,
    wave: f32,
    flash: f32,
    cups: f32,
}

impl Signals {
    // Integrate gusts rather than multiplying elapsed time by a changing speed.
    fn advance(&mut self, dt: f32, speed: f32) {
        let turn = std::f32::consts::TAU;
        self.tension = speed / (speed + 2.0);
        self.wave = (self.wave + dt * (4.0 + 14.0 * self.tension)) % turn;
        self.flash = (self.flash + dt * turn) % turn;
        self.cups = (self.cups + dt * speed * 0.8) % turn;
    }

    fn pulse(&self, leg: &Leg) -> f32 {
        if *leg == Leg::Return {
            self.flash.cos().max(0.0).powi(4)
        } else {
            0.0
        }
    }

    // A vertical seam at fraction u along the cloth. The hoist stays fixed;
    // the free end hangs low in a lull and lifts as the wind fills it.
    fn seam(&self, wind: Vec3, u: f32) -> (Vec3, Vec3) {
        let t = self.tension;
        let wave = (10.0 * u - self.wave).sin() * t * u;
        let centre = wind * (u * (0.35 + 2.1 * t))
            + Vec3::Y * (4.25 - 2.1 * (1.0 - t) * u + 0.11 * wave)
            + Vec3::Y.cross(wind) * (0.24 * wave);
        let half = Vec3::Y * (0.65 * (1.0 - u));
        (centre + half, centre - half)
    }
}

pub(crate) fn heading(yaw: f64) -> DVec2 {
    DVec2::new(yaw.sin(), yaw.cos())
}

pub(crate) fn wrapped(a: f64) -> f64 {
    (a + PI).rem_euclid(TAU) - PI
}

mod tractor;

impl Traverse {
    pub fn tractor(&self) -> Cat {
        self.cat
    }

    pub fn impact(&self) -> Option<f32> {
        self.cat.impact
    }

    pub fn settled(&self) -> bool {
        self.cat.v == DVec2::ZERO && self.cat.yaw_rate == 0.
    }

    pub fn roaming(&self) -> bool {
        self.leg == Leg::Roam
    }

    /// The port and remote camps have a carrier but no wind line.
    pub fn roam(w: &mut Walker, s: &mut Sampler, stations: &Stations) -> Option<Self> {
        Self::deploy(w, s, stations, Leg::Roam)
    }

    // The remote camps have a carrier but no hut, radio or wind line.
    pub fn field(
        study: Study,
        w: &mut Walker,
        s: &mut Sampler,
        stations: &Stations,
    ) -> Option<Self> {
        let camera = Trip::new(study, s);
        let mut out = *w;
        camera.face_subject(&mut out);
        let mut trip = Self::deploy(&mut out, s, stations, Leg::Spires(camera))?;
        if !trip.board_or_leave(&mut out, s, stations) {
            return None;
        }
        out.skis = false;
        if let Some(camera) = trip.optics() {
            camera.face_subject(&mut out);
        }
        *w = out;
        Some(trip)
    }

    pub fn survey(w: &mut Walker, s: &mut Sampler, stations: &Stations) -> Option<Self> {
        let mut trip = Self::deploy(w, s, stations, Leg::Kit)?;
        let hut = Hut::build(s, Line::North);
        *w = hut.start(s)?;
        trip.hut = Some(hut);
        trip.aboard = false;
        Some(trip)
    }

    fn deploy(w: &mut Walker, s: &mut Sampler, stations: &Stations, leg: Leg) -> Option<Self> {
        let mut cat = Cat::new(w.x(), w.y(), if leg == Leg::Kit { 0.0 } else { w.on.yaw });
        cat.contact(s, stations, scale_at(cat.x, cat.y)).ok()?;
        cat.seat(w);
        Some(Self {
            cat,
            aboard: true,
            leg,
            signals: Signals::default(),
            trail: Default::default(),
            hut: None,
            warmth: 100.,
            tea: false,
            record: Record::default(),
        })
    }

    pub fn belt_speed(&self) -> f32 {
        self.cat.belts.abs().max_element() as f32
    }

    /// The cab hears the two belts working, including a pivot at rest.
    /// Parked, the motor idles until its sound falls away behind the skier.
    pub fn motor(&self, w: Walker) -> (compose::door::sfx::EngineNote, f32) {
        let c = self.cat;
        let throttle = if self.aboard { c.throttle } else { 0.0 };
        let note = compose::door::sfx::EngineNote {
            revs: c.rpm(),
            limit: 3200.,
            cylinders: 6.,
            load: c.load(),
            throttle,
            cut: false,
        };
        let level = (if self.inside(w) { 0.054 } else { 0.39 })
            / (1.0 + (self.cat_range(w) as f32 / 6.).powi(2)).sqrt();
        (note, if self.impact().is_some() { 0. } else { level })
    }

    fn cat_range(&self, w: Walker) -> f64 {
        self.cat.at().distance(DVec2::new(w.x(), w.y())) * scale_at(w.x(), w.y())
    }

    pub fn inside(&self, w: Walker) -> bool {
        self.hut.is_some_and(|h| h.inside(w))
    }

    pub fn on_deck(&self, w: Walker) -> bool {
        self.hut.is_some_and(|h| h.on_deck(w))
    }

    pub fn parked(&self, x: f64, y: f64) -> [f32; 4] {
        let d = self.cat.offset(x, y);
        if self.aboard || d.length_squared() > 2000. * 2000. {
            return [0.; 4];
        }
        let (sin, cos) = self.cat.yaw.sin_cos();
        [d.x as f32, d.y as f32, cos as f32, sin as f32]
    }

    pub fn room(&self, x: f64, y: f64, h: f64) -> glam::Vec4 {
        self.hut.map_or(glam::Vec4::ZERO, |hut| {
            hut.origin(x, y, h)
                .extend(if self.leg == Leg::Kit { 2. } else { 1. })
        })
    }

    /// The ramp, walls and mast are solid during a tumble just as on skis.
    pub fn deck<'a, L: Land>(&self, land: &'a mut L) -> Option<Deck<'a, L>> {
        self.hut.map(|hut| Deck(hut, land, self.mast()))
    }

    pub fn walk(&mut self, land: &mut impl Land, w: &mut Walker, mut want: Intent, dt: f64) {
        let before = *w;
        if let Some(mut deck) = self.deck(land) {
            let Deck(hut, _, mast) = deck;
            if hut.on_deck(before) {
                w.skis = false;
                want.push = [0., 0.];
                want.jump = false;
            }
            // Plant the survey staff for a stationary reading in a gale.
            if let Some(pole) = mast
                && !w.skis
                && want.forward == 0.
                && want.right == 0.
                && DVec2::new(w.x(), w.y()).distance(pole) <= RADIUS / scale_at(w.x(), w.y())
            {
                want.push = [0., 0.];
            }
            w.step(&mut deck, want, dt);
        } else {
            w.step(land, want, dt);
        }
        self.on_snow(before, w);
    }

    // No invisible recorder on the photographic journey. Geometry,
    // collision and bracing all refer to this one physical station.
    fn mast(&self) -> Option<DVec2> {
        self.hut
            .filter(|_| self.optics().is_none())
            .map(|h| h.line.mast())
    }

    fn line(&self) -> Line {
        self.hut.map_or(Line::North, |h| h.line)
    }

    fn at_desk(&self, w: Walker) -> bool {
        self.leg == Leg::Kit && self.hut.is_some_and(|h| h.at_radio(w))
    }

    pub fn pack_camera(&mut self, w: Walker, s: &mut Sampler) {
        if self.at_desk(w) {
            self.leg = Leg::Spires(Trip::new(Study::Spires, s));
            self.tea = true;
        }
    }

    pub fn optics(&self) -> Option<&Trip> {
        match &self.leg {
            Leg::Spires(t) => Some(t),
            _ => None,
        }
    }

    pub fn camera(&mut self, w: &mut Walker, s: &mut Sampler, sight: f32, action: Action) -> bool {
        match &mut self.leg {
            Leg::Spires(t) => t.operate(w, self.hut, s, sight, action),
            _ => false,
        }
    }

    pub fn change_line(&mut self, w: Walker, s: &mut Sampler) {
        if self.at_desk(w) {
            self.hut = Some(Hut::build(s, self.line().other()));
        }
    }

    // Use the same clock and air as the field instruments, at the far end
    // of the selected line. A gust at departure need not last the journey.
    pub fn forecast(&self, w: Walker, store: &crate::terrain::Store, time: f64) -> Option<String> {
        if !self.at_desk(w) {
            return None;
        }
        let distance = self.hut?.outside_leg(GRADE_LIMIT);
        let mut s = Sampler::new(store);
        let p = self.line().mast();
        let h = f64::from(s.ground(p.x, p.y, FOOTING).h);
        let (lat, lon) = antarctica::tiles::proj::to_geo(p.x, p.y);
        let t = time + 180.;
        let sun = crate::sky::sun(t, lat, lon).elevation;
        let air = crate::weather::air(&mut s, p.x, p.y, h, t, sun);
        let across = (p - START)
            .normalize()
            .perp_dot(DVec2::from_array(air.wind))
            .abs();
        // A planning estimate for the exposed return only, starting
        // after the reading. No tea, no stops and no shelter en route.
        let seconds = distance / crate::walker::RUN;
        let loss = -heat_rate(air, false, true) * seconds as f32;
        let sight = if f64::from(air.sight) < distance {
            "Cat beyond sight"
        } else {
            "Profile behind you"
        };
        Some(format!(
            "Mast +3 min   {:.1} m/s   cross {:.1}   sight {:.0} m   {sight}\nReturn run ~{distance:.0} m   ~{loss:.0}% warmth cost",
            air.speed,
            f64::from(air.speed) * across,
            air.sight,
        ))
    }

    fn steady(&self, w: Walker) -> bool {
        !self.aboard
            && w.on.grounded
            && !w.skis
            && w.speed() < 0.2
            && DVec2::new(w.x(), w.y()).distance(self.line().mast()) * scale_at(w.x(), w.y())
                <= RADIUS
    }

    /// E works the equipment in reach; the station is not a menu.
    pub fn interact(&mut self, w: &mut Walker, s: &mut Sampler, stations: &Stations) -> bool {
        let desk = self.hut.is_some_and(|h| h.at_radio(*w));
        match self.leg {
            Leg::Kit if desk => {
                self.leg = Leg::Outbound;
                self.tea = true;
                true
            }
            Leg::Kit | Leg::Count | Leg::Spires(_) => false,
            Leg::Survey if self.steady(*w) => {
                self.record = Record::default();
                self.leg = Leg::Count;
                true
            }
            Leg::Home if desk => {
                self.leg = Leg::Complete;
                true
            }
            _ => self.board_or_leave(w, s, stations),
        }
    }

    fn near_cat(&self, w: Walker) -> bool {
        self.cat_range(w) <= BOARD && (w.h() - self.cat.h).abs() < 1.6
    }

    fn can_board(&self, w: Walker) -> bool {
        w.on.grounded && self.near_cat(w) && self.settled() && self.impact().is_none()
    }

    pub fn board_or_leave(&mut self, w: &mut Walker, s: &mut Sampler, stations: &Stations) -> bool {
        if self.impact().is_some() {
            return false;
        }
        if self.aboard {
            if self.cat.v.length() > PARK_SPEED {
                return false;
            }
            let k = scale_at(self.cat.x, self.cat.y);
            let side = -heading(self.cat.yaw).perp();
            for dir in [side, -side, -heading(self.cat.yaw)] {
                let step = if self.roaming() { 2.35 } else { 3.4 };
                if self.roaming() && dir == -heading(self.cat.yaw) {
                    continue;
                }
                let p = self.cat.at() + dir * (step / k);
                if !self.hut.is_some_and(|h| h.covers(p, 0.35))
                    && !stations
                        .solids(p.x, p.y, step)
                        .any(|b| b.covers(p.x, p.y, 0.45) || b.crosses(self.cat.at(), p))
                    && crate::walker::stands(s, p.x, p.y)
                    && let Some(mut out) =
                        Walker::set_down(s, p.x, p.y, self.cat.yaw.rem_euclid(TAU) as f32)
                    && (out.h() - self.cat.h).abs() < 1.2
                {
                    out.skis = !self.roaming();
                    if self.roaming() {
                        out.set_yaw((-dir.x).atan2(-dir.y) as f32);
                    }
                    *w = out;
                    self.cat.stop();
                    self.aboard = false;
                    return true;
                }
            }
            false
        } else if self.can_board(*w) {
            self.cat.seat(w);
            self.aboard = true;
            match self.leg {
                Leg::Outbound => self.leg = Leg::Survey,
                Leg::Return => self.leg = Leg::Home,
                _ => (),
            }
            true
        } else {
            false
        }
    }

    pub fn drive(
        &mut self,
        s: &mut Sampler,
        stations: &Stations,
        w: &mut Walker,
        input: Intent,
        brake: bool,
        dt: f32,
    ) {
        self.move_cat(s, stations, input, brake, dt);
        self.cat.seat(w);
    }

    pub fn unattended(&mut self, s: &mut Sampler, stations: &Stations, dt: f32) {
        if self.aboard || self.settled() {
            return;
        }
        let brake = self.cat.coast.brake(dt);
        self.move_cat(s, stations, Intent::default(), brake, dt);
        if self.cat.v.length() < PARK_SPEED || self.cat.coast.spent() {
            self.cat.stop();
        }
    }

    fn move_cat(
        &mut self,
        s: &mut Sampler,
        stations: &Stations,
        mut input: Intent,
        brake: bool,
        dt: f32,
    ) {
        if self.impact().is_some() || dt <= 0.0 || !dt.is_finite() {
            return;
        }
        let dt = f64::from(dt.min(0.25));
        let n = (dt * 60.0).ceil();
        input.blue = s.blue(self.cat.x, self.cat.y);
        for _ in 0..n as usize {
            let last = self.cat;
            self.cat.step(s, stations, input, brake, dt / n);
            if self.hut.is_some_and(|h| h.covers(self.cat.at(), 2.85)) {
                self.cat = last;
                self.cat.collide(Limit::Station);
                break;
            }
            self.trail.step(s, &self.cat, input.blue);
            if self.impact().is_some() {
                break;
            }
        }
    }

    pub fn instruments(&self) -> crate::cockpit::Instruments {
        let c = self.cat;
        crate::cockpit::Instruments {
            yaw: wrapped(c.yaw) as f32,
            home: match self.leg {
                Leg::Survey => Some(self.line().mast()),
                Leg::Home => Some(START),
                _ => None,
            }
            .filter(|p| p.distance(c.at()) > 10.)
            .map(|p| {
                let d = p - c.at();
                wrapped(d.x.atan2(d.y) - c.yaw) as f32
            }),
            pitch: c.pitch as f32,
            roll: -c.roll as f32,
            altitude: c.h as f32,
            speed: c.v.dot(heading(c.yaw)) as f32,
            vertical: (c.v.dot(heading(c.yaw)) * c.pitch.tan()
                - c.v.dot(heading(c.yaw).perp()) * c.roll.tan()) as f32,
            throttle: c.throttle,
            belts: c.belts(),
            rpm: c.rpm(),
            slip: c.slip(),
            steer: (c.yaw_rate as f32).clamp(-1., 1.),
            ..Default::default()
        }
    }

    pub fn on_snow(&mut self, before: Walker, w: &mut Walker) {
        let p = DVec2::new(w.x(), w.y());
        let k = scale_at(self.cat.x, self.cat.y);
        let fore = heading(self.cat.yaw);
        let rel = (p - self.cat.at()) * k;
        if rel.dot(fore).abs() < 2.6 && rel.dot(fore.perp()).abs() < 1.55 {
            // Slide on the face we crossed. Keep the walker's vertical
            // integration, landing and jump timers, and the tangent velocity.
            let old = DVec2::new(before.x(), before.y());
            let prev = (old - self.cat.at()) * k;
            let (axis, extent) = if prev.dot(fore).abs() >= 2.6 {
                (fore, 2.6)
            } else {
                (fore.perp(), 1.55)
            };
            let normal = axis * prev.dot(axis).signum();
            let free = p + normal * ((extent + 1e-6 - rel.dot(normal)) / k);
            let away = glam::DVec3::new(normal.x, 0.0, -normal.y);
            w.on.pos.x = free.x;
            w.on.pos.z = -free.y;
            w.on.vel -= away * w.on.vel.dot(away).min(0.0);
            if !w.skis && w.on.grounded {
                w.on.stride = before.on.stride + old.distance(free);
            }
        }
        if self.leg == Leg::Return && p.distance(START) * k < 25. {
            self.leg = Leg::Home;
        }
    }

    fn bearing(&self, w: Walker) -> (f64, f64) {
        let target = match (&self.leg, self.hut) {
            (Leg::Spires(t), Some(hut)) if t.homeward() || t.complete() => hut.bearing_to_door(w),
            (Leg::Spires(t), Some(hut)) if !hut.on_deck(w) => {
                let range = DVec2::new(w.x(), w.y()).distance(START) * scale_at(w.x(), w.y());
                return (range, t.course(w).unwrap_or_default().to_degrees());
            }
            (Leg::Spires(_), Some(hut)) => hut.map_exit(),
            (Leg::Spires(t), None) => {
                return (
                    self.cat_range(w),
                    t.course(w).unwrap_or_default().to_degrees(),
                );
            }
            (Leg::Survey | Leg::Count, _) => self.line().mast(),
            (Leg::Home, _) if self.aboard => START,
            (Leg::Home | Leg::Kit, Some(hut)) => hut.bearing_to_door(w),
            (Leg::Outbound, Some(hut)) if hut.on_deck(w) => hut.map_exit(),
            _ => self.cat.at(),
        };
        let d = target - DVec2::new(w.x(), w.y());
        (
            d.length() * scale_at(w.x(), w.y()),
            wrapped(d.x.atan2(d.y) - w.on.yaw).to_degrees(),
        )
    }

    pub fn status(&self, w: Walker) -> String {
        let (range, turn) = self.bearing(w);
        let leg = match self.leg {
            Leg::Spires(_) => "spires",
            Leg::Roam => "roam",
            Leg::Kit => "kit",
            Leg::Outbound => "outbound",
            Leg::Survey => "survey",
            Leg::Count => "count",
            Leg::Return => "return",
            Leg::Home => "home",
            Leg::Complete => "complete",
            Leg::Rescue => "rescue",
        };
        let limit = match self.cat.limit {
            Limit::Clear => "clear",
            Limit::Grade => "grade",
            Limit::Sea => "sea",
            Limit::Station => "station",
        };
        let line = match self.hut.map(|h| h.line) {
            _ if self.optics().is_some() && self.hut.is_none() => "field",
            _ if self.optics().is_some() => "twin",
            Some(Line::North) => "north",
            Some(Line::East) => "east",
            None => "none",
        };
        let [left, right] = self.cat.belts();
        format!(
            " leg {leg} range {range:.1} turn {turn:.1} cat_range {:.1} limit {limit} inside {} warmth {:.1} tea {} run {:.1} gust {:.1} line {line} belts {left:.2}/{right:.2} rpm {:.0} slip {:.2} yaw_rate {:.2}",
            self.cat_range(w),
            self.inside(w),
            self.warmth,
            self.tea,
            self.record.seconds,
            self.record.gust,
            self.cat.rpm(),
            self.cat.slip(),
            self.cat.yaw_rate.to_degrees(),
        )
    }

    /// Compass needle relative to travel, even while looking sideways.
    /// Hide it when the driver has no destination or can already board.
    pub fn needle(&self, w: Walker) -> Option<f32> {
        match self.leg {
            Leg::Spires(ref t) => {
                if t.complete() || self.hut.is_some_and(|h| t.homeward() && h.at_radio(w)) {
                    return None;
                }
                if !t.homeward() && !self.on_deck(w) {
                    return t.course(w).map(|a| a as f32);
                }
            }
            Leg::Count | Leg::Complete | Leg::Rescue => return None,
            Leg::Home if self.aboard && self.bearing(w).0 < 12. => return None,
            Leg::Home | Leg::Kit if self.hut.is_some_and(|h| h.at_radio(w)) => return None,
            Leg::Outbound | Leg::Return | Leg::Roam
                if self.aboard || self.cat_range(w) <= BOARD =>
            {
                return None;
            }
            _ => (),
        }
        Some(self.bearing(w).1.to_radians() as f32)
    }

    pub fn guide(&self, w: Walker, sight: f32, time: f64) -> String {
        let (range, turn) = self.bearing(w);
        let dir = if turn.abs() < 1.0 {
            "ahead".to_owned()
        } else if turn < 0.0 {
            format!("left {:.0} deg", -turn)
        } else {
            format!("right {turn:.0} deg")
        };
        if self.impact().is_some() && self.near_cat(w) && !self.at_desk(w) && !self.steady(w) {
            return "Snowcat wrecked   Continue on foot".into();
        }
        let action = if self.aboard {
            match self.cat.limit {
                Limit::Grade if w.speed() > PARK_SPEED => "Steep grade - braking",
                Limit::Grade if self.roaming() => "Steep grade - Enter to leave",
                Limit::Grade => "Steep grade - E to ski",
                Limit::Sea => "Ice edge - reverse",
                Limit::Station => "Obstacle - reverse",
                Limit::Clear if w.speed() > PARK_SPEED => "Space brake   Enter jump out",
                Limit::Clear if self.roaming() => "Enter to park and leave",
                Limit::Clear => "E to ski",
            }
        } else if self.can_board(w) {
            "E board"
        } else if self.leg == Leg::Return {
            if w.skis {
                if self.line() == Line::North {
                    "G walk uphill"
                } else {
                    "G walk"
                }
            } else {
                "Shift run"
            }
        } else if !w.skis {
            "G skis"
        } else {
            ""
        };
        match self.leg {
            Leg::Spires(ref t) => t.guide(w, self.hut, sight, range, time),
            Leg::Roam if self.aboard => action.to_owned(),
            Leg::Roam => format!("Snowcat   {range:.0} m   {dir}    {action}"),
            Leg::Kit if self.at_desk(w) => format!(
                "Kestrel   Q {}   E wind kit   P Twin Spires",
                self.line().other().name()
            ),
            Leg::Kit => format!("Return for wind kit   {range:.0} m   {dir}"),
            Leg::Outbound if self.on_deck(w) => "Wind kit packed   W down ramp to snowcat".into(),
            Leg::Outbound => format!("Snowcat   {range:.0} m   {dir}    {action}"),
            Leg::Survey if self.aboard && self.line() == Line::East => {
                let tip = if range < 50. {
                    if w.speed() > PARK_SPEED {
                        "Space brake"
                    } else {
                        "E leave cat   G walk"
                    }
                } else if turn.abs() > 12. && w.speed() < PARK_SPEED {
                    "Space + A/D pivot"
                } else {
                    "W drive   Brake at 50 m"
                };
                format!("East Flats   {range:.0} m   {dir}   {tip}")
            }
            Leg::Survey if self.steady(w) => "E start wind run   Stand still 8 s".into(),
            Leg::Survey if !self.aboard && (range < 32. || self.line() == Line::East) => {
                let tip = if w.skis {
                    "G step off skis"
                } else if range <= RADIUS {
                    "Stand still"
                } else {
                    "Walk within 6 m"
                };
                format!("Recorder   {range:.0} m   {dir}   {tip}")
            }
            Leg::Survey => format!("Wind recorder   {range:.0} m   {dir}    {action}"),
            Leg::Count => format!(
                "Hold still   {:.1} s left    gust {:.1} m/s",
                RUN - self.record.seconds,
                self.record.gust
            ),
            Leg::Return => format!("Chart secured   Cat {range:.0} m   {dir}    {action}"),
            Leg::Home if self.aboard && range < 24. => if w.speed() > PARK_SPEED {
                "Kestrel   Space brake"
            } else {
                "E leave cat   Walk up ramp to radio"
            }
            .into(),
            Leg::Home if self.aboard => {
                format!("Kestrel   {range:.0} m   {dir}    Space + A/D pivot   W drive")
            }
            Leg::Home if self.hut.is_some_and(|h| h.at_radio(w)) => {
                "Kestrel   E transmit from radio".into()
            }
            Leg::Home => format!(
                "Kestrel radio via ramp   {range:.0} m   {dir}   {}",
                if w.skis { "G walk" } else { "" }
            ),
            Leg::Complete => format!(
                "Kestrel received   {}   M then X repeat",
                self.record.report()
            ),
            Leg::Rescue => "Cold injury   Survey lost   M map: X wind or P camera".into(),
        }
    }

    pub fn meter(&self, air: Air) -> Option<crate::explorer::Meter> {
        let t = self.record.seconds;
        let lift = (t.min(RUN - t) / 0.55).clamp(0., 1.);
        (self.leg == Leg::Count).then_some(crate::explorer::Meter {
            raised: lift * lift * (3. - 2. * lift),
            speed: air.speed,
        })
    }

    fn exposed_to_cold(&self) -> bool {
        self.hut.is_some()
            && !matches!(self.leg, Leg::Complete | Leg::Rescue)
            && !self.optics().is_some_and(Trip::complete)
    }

    pub fn field_note(
        &self,
        w: Walker,
        time: f64,
        store: &crate::terrain::Store,
    ) -> Option<String> {
        if self.hut.is_none() {
            return self.optics().map(|trip| trip.note(w, None, time, store));
        }
        if !self.exposed_to_cold() {
            return None;
        }
        if let Some(hut) = self.hut
            && self.at_desk(w)
        {
            let length = hut.line.mast().distance(START) * scale_at(START.x, START.y);
            let ground = match hut.line {
                Line::North => "steep finish / ski down",
                Line::East => "gentle grade / drive to mast",
            };
            return Some(format!(
                "{}   {length:.0} m   drop {:.0} m   {ground}",
                hut.line.name(),
                hut.drop_to_mast()
            ));
        }
        let shelter = self.aboard || self.inside(w);
        let tip = if shelter {
            "sheltered"
        } else if self.tea {
            "T hot tea"
        } else {
            ""
        };
        let reading = if let Some(trip) = self.optics() {
            trip.note(w, self.hut, time, store)
        } else if matches!(self.leg, Leg::Return | Leg::Home) {
            self.record.report()
        } else {
            String::new()
        };
        Some(format!("Warmth {:.0}%   {tip}    {reading}", self.warmth))
    }

    // Use travel time, not the sky clock which can run at 10,000x.
    pub fn advance(
        &mut self,
        w: &mut Walker,
        s: &mut Sampler,
        dt: f32,
        air: Air,
        drink: bool,
    ) -> bool {
        self.signals.advance(dt, air.speed);
        // A broken tractor can't carry the chart home. Guide the surveyor
        // back to the radio on foot instead of back to a useless vehicle.
        if self.leg == Leg::Return && self.impact().is_some() {
            self.leg = Leg::Home;
        }
        if !self.exposed_to_cold() {
            return false;
        }
        let sheltered = self.aboard || self.inside(*w);
        if drink && self.tea && !sheltered && self.warmth < 99. {
            self.tea = false;
            self.warmth += 40.;
        }
        self.warmth =
            (self.warmth + dt * heat_rate(air, sheltered, w.speed() > 1.)).clamp(0., 100.);
        if self.warmth <= 0.
            && let Some(back) = self.hut.and_then(|hut| hut.start(s))
        {
            *w = back;
            self.record = Record::default();
            self.leg = Leg::Rescue;
            return true;
        }
        if self.leg == Leg::Count {
            if !self.steady(*w) {
                self.leg = Leg::Survey;
                self.record = Record::default();
            } else {
                self.record.read(dt, air.speed);
                if self.record.seconds >= RUN {
                    self.leg = Leg::Return;
                    self.signals.flash = 0.;
                }
            }
        }
        false
    }

    pub fn faces(
        &self,
        out: &mut Vec<ThingVertex>,
        view: &View,
        s: &mut Sampler,
        clip: &crate::render::Frustum,
    ) {
        self.trail.faces(out, view);
        let pulse = self.signals.pulse(&self.leg);
        if !self.aboard {
            crate::cat::faces(out, view, &self.cat, pulse, clip);
        }
        if self.leg == Leg::Roam {
            return;
        }
        if let Some(hut) = self.hut {
            if let Some(pole) = self.mast() {
                self.draw_pole(out, view, s, pulse, pole);
            }
            let panel = if let Some(trip) = self.optics() {
                Panel::Spires(trip)
            } else {
                match self.leg {
                    Leg::Kit => Panel::Kit,
                    Leg::Complete => Panel::Wind(&self.record.trace),
                    _ => Panel::Wind(&[]),
                }
            };
            hut.faces(out, view, panel, self.signals.tension, clip);
        }
    }

    fn draw_pole(
        &self,
        out: &mut Vec<ThingVertex>,
        view: &View,
        s: &mut Sampler,
        pulse: f32,
        pole: DVec2,
    ) {
        let k = scale_at(view.x, view.y);
        let d = (pole - DVec2::new(view.x, view.y)) * k;
        if d.length() > 1500.0 {
            return;
        }
        let h = f64::from(s.ground(pole.x, pole.y, FOOTING).h);
        let base = Vec3::new(d.x as f32, (h - view.h) as f32, -d.y as f32);
        if d.length() < 120. {
            crate::hut::recorder(out, base, self.signals.cups);
        }
        let mut triangle = |a: Vec3, b: Vec3, c: Vec3, color| {
            let normal = (b - a).cross(c - a).normalize_or_zero().to_array();
            for p in [a, b, c] {
                out.push(ThingVertex {
                    pos: (base + p).to_array(),
                    normal,
                    color,
                    ..Default::default()
                });
            }
        };
        for side in [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z] {
            let across = Vec3::Y.cross(side);
            for i in -1..5 {
                let a = (side - across) * 0.065 + Vec3::Y * i as f32;
                let b = a + across * 0.13;
                let color = if i % 2 == 0 {
                    [0.05, 0.07, 0.1]
                } else {
                    [0.95, 0.6, 0.04]
                };
                triangle(a, b, b + Vec3::Y, color);
                triangle(a, b + Vec3::Y, a + Vec3::Y, color);
            }
            let a = (side - across) * 0.16 + Vec3::Y * 5.0;
            let b = a + across * 0.32;
            let top = Vec3::Y * 5.4;
            let lens = [0.02, 0.2 + 7.0 * pulse, 0.13 + 3.0 * pulse];
            triangle(a, b, top, lens);
        }
        let color = if !matches!(self.leg, Leg::Return | Leg::Home | Leg::Complete) {
            [1.0, 0.075, 0.01]
        } else {
            [0.01, 0.77, 0.43]
        };
        let [x, z] = view.wind;
        let wind = Vec3::new(x, 0.0, z).try_normalize().unwrap_or(Vec3::X);
        let (mut a, mut b) = self.signals.seam(wind, 0.0);
        for i in 1..=12 {
            let (c, d) = self.signals.seam(wind, i as f32 / 12.0);
            triangle(a, b, c, color);
            triangle(c, b, a, color);
            if i < 12 {
                triangle(c, b, d, color);
                triangle(d, b, c, color);
            }
            (a, b) = (c, d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{Ground, Store};

    #[test]
    fn gusts_lift_the_tip_downwind_without_moving_the_hoist() {
        let mut signals = Signals::default();
        let hoist = signals.seam(Vec3::X, 0.0);
        let calm = signals.seam(Vec3::X, 1.0).0;
        for wind in [Vec3::X, -Vec3::Z, (Vec3::Z - Vec3::X).normalize()] {
            for _ in 0..120 {
                signals.advance(1.0 / 60.0, 12.0);
                assert_eq!(signals.seam(wind, 0.0), hoist);
                let (tip, end) = signals.seam(wind, 1.0);
                assert_eq!(tip, end);
                assert!(tip.y > calm.y && tip.dot(wind) > calm.x);
            }
        }
    }

    #[test]
    fn beacons_pulse_only_on_the_return_leg() {
        let mut signals = Signals::default();
        let mut bright = false;
        let mut dim = false;
        for _ in 0..120 {
            signals.advance(1.0 / 60.0, 0.0);
            for leg in [Leg::Survey, Leg::Roam, Leg::Complete] {
                assert_eq!(signals.pulse(&leg), 0.0);
            }
            let pulse = signals.pulse(&Leg::Return);
            assert!((0.0..=1.0).contains(&pulse));
            bright |= pulse > 0.9;
            dim |= pulse < 0.1;
        }
        assert!(bright && dim);
    }

    struct Shelf;
    impl Land for Shelf {
        fn ground(&mut self, _x: f64, y: f64, _: f32) -> Ground {
            Ground {
                sea: y >= 100.0,
                ..Ground::default()
            }
        }
    }

    fn flat() -> Cat {
        Cat::new(0., 0., 0.)
    }

    #[test]
    fn a_wreck_cannot_recapture_the_surveyor_or_the_return_compass() -> Result<(), String> {
        let store = Store::open(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data"))?;
        let mut s = Sampler::new(&store);
        let stations = Stations::default();
        let mut w = Walker::set_down(&mut s, START.x, START.y, 0.).ok_or("no footing")?;
        let mut t = Traverse::survey(&mut w, &mut s, &stations).ok_or("no survey")?;
        let (exit, _) = t.berth().exit(&stations).ok_or("blocked door")?;
        w = Walker::set_down(&mut s, exit.x, exit.y, 0.).ok_or("no exit")?;
        w.on.grounded = true;
        assert!(t.can_board(w));
        t.leg = Leg::Return;
        t.cat.v = DVec2::X * 11.;
        t.cat.collide(Limit::Station);
        assert!(!t.board_or_leave(&mut w, &mut s, &stations));
        assert!(t.guide(w, 1000., 0.).contains("wrecked"));
        t.advance(&mut w, &mut s, 0.1, Air::default(), false);
        assert!(t.leg == Leg::Home && !t.aboard && t.impact().is_some());
        Ok(())
    }

    #[test]
    fn parked_cat_allows_landing_and_sliding_along_its_side() {
        let mut t = Traverse {
            cat: flat(),
            aboard: false,
            leg: Leg::Survey,
            signals: Signals::default(),
            trail: Default::default(),
            hut: None,
            warmth: 100.,
            tea: false,
            record: Record::default(),
        };
        let k = scale_at(0.0, 0.0);
        let mut w = Walker::set_down(&mut Shelf, 1.8 / k, 0.0, 0.0).unwrap();
        w.step(&mut Shelf, Intent::default(), 0.01);
        let mut airborne = false;
        for i in 0..100 {
            let before = w;
            w.step(
                &mut Shelf,
                Intent {
                    jump: i == 0,
                    right: -1.0,
                    forward: 1.0,
                    ..Intent::default()
                },
                0.01,
            );
            t.on_snow(before, &mut w);
            airborne |= w.h() > 0.1;
            assert!(w.x() * k >= 1.55 - 1e-6, "walked into parked cat");
        }
        assert!(airborne && w.on.grounded, "held aloft at {} m", w.h());
        assert!(w.y() * k > 0.8, "could not slide along track");
    }

    #[test]
    fn ice_extends_stops_and_side_slip_and_rock_costs_speed() {
        let mut snow = flat();
        let mut rock = snow;
        rock.rock = DVec2::ONE;
        let drive = Intent {
            forward: 1.0,
            ..Intent::default()
        };
        for _ in 0..500 {
            snow.forces(drive, false, 0.01);
            rock.forces(drive, false, 0.01);
        }
        assert!(snow.v.y > rock.v.y && rock.v.y > 0.0);
        let mut ice = snow;
        for _ in 0..100 {
            snow.forces(Intent::default(), true, 0.01);
            ice.forces(
                Intent {
                    blue: true,
                    ..Intent::default()
                },
                true,
                0.01,
            );
        }
        assert!(snow.v.length() < ice.v.length());
        snow.v = DVec2::new(2.0, 9.0);
        ice = snow;
        for _ in 0..40 {
            snow.forces(Intent::default(), false, 0.01);
            ice.forces(
                Intent {
                    blue: true,
                    ..Intent::default()
                },
                false,
                0.01,
            );
        }
        assert!(ice.v.x > snow.v.x && snow.v.x.abs() < 0.01);
    }

    #[test]
    fn a_coast_stops_the_cat_but_allows_backing_out_and_pivoting() {
        let stations = Stations::new(&crate::names::Names::parse(""));
        let mut cat = flat();
        let run = |c: &mut Cat, forward, right, count| {
            for _ in 0..count {
                c.step(
                    &mut Shelf,
                    &stations,
                    Intent {
                        forward,
                        right,
                        ..Intent::default()
                    },
                    false,
                    0.01,
                );
            }
        };
        run(&mut cat, 1.0, 0.0, 2000);
        assert!(cat.limit == Limit::Sea && cat.v.length() < PARK_SPEED && cat.y < 100.0);
        let edge = cat.y;
        run(&mut cat, -1.0, 0.0, 200);
        assert!(cat.y < edge && cat.v.y < 0.0);
        let mut pivot = flat();
        run(&mut pivot, 0.0, 1.0, 100);
        assert!(pivot.yaw > 0.5 && pivot.at().length() < 0.01);
    }

    #[test]
    fn a_run_integrates_time_not_frames_and_stops_at_the_bell() {
        let mut short = Record::default();
        let mut long = Record::default();
        for (time, wind) in [(2., 2.), (6., 10.), (1., 40.)] {
            long.read(time, wind);
            for _ in 0..16 {
                short.read(time / 16., wind);
            }
        }
        for run in [short, long] {
            assert_eq!(run.seconds, RUN);
            assert!(run.metres / RUN > 6. && run.metres / RUN < run.gust);
            assert!(run.gust < 40. && !run.trace.is_empty());
        }
    }

    #[test]
    fn wind_cools_work_offsets_it_and_shelter_recovers() {
        let calm = Air {
            temperature: -12.,
            ..Air::default()
        };
        let gale = Air { speed: 20., ..calm };
        assert!(heat_rate(gale, false, false) < heat_rate(calm, false, false));
        assert!(heat_rate(gale, false, true) > heat_rate(gale, false, false));
        assert!(heat_rate(gale, false, true) < 0. && heat_rate(gale, true, false) > 0.);
    }

    #[test]
    fn exposure_uses_one_flask_then_recovers_the_party_without_a_report() -> Result<(), String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let store = Store::open(&dir)?;
        let mut s = Sampler::new(&store);
        let stations = Stations::new(&crate::names::Names::parse(""));
        let mut w = Walker::set_down(&mut s, START.x, START.y, 0.).ok_or("no start")?;
        let mut trip = Traverse::survey(&mut w, &mut s, &stations).ok_or("no cat")?;
        assert!(trip.interact(&mut w, &mut s, &stations));
        w = Walker::set_down(&mut s, POLE.x + 2., POLE.y, 0.).ok_or("no pole")?;
        let air = Air {
            temperature: -28.,
            speed: 17.,
            ..Air::default()
        };
        trip.warmth = 20.;
        trip.advance(&mut w, &mut s, 0.1, air, true);
        let after = trip.warmth;
        assert!(after > 20. && !trip.tea);
        trip.advance(&mut w, &mut s, 0.1, air, true);
        assert!(trip.warmth < after);
        for _ in 0..1500 {
            if trip.advance(&mut w, &mut s, 0.1, air, false) {
                break;
            }
        }
        assert!(
            trip.inside(w) && trip.leg == Leg::Rescue && !trip.interact(&mut w, &mut s, &stations)
        );
        Ok(())
    }

    #[test]
    fn measured_line_stops_the_cat_then_allows_a_round_trip() -> Result<(), String> {
        round_trip(Line::North)
    }

    #[test]
    fn flats_allow_driving_both_ways_but_require_a_walk_and_wind_run() -> Result<(), String> {
        round_trip(Line::East)
    }

    fn round_trip(line: Line) -> Result<(), String> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let store = Store::open(&dir)?;
        let mut s = Sampler::new(&store);
        let mut stations = Stations::new(&crate::names::Names::parse(include_str!(
            "../data/names.tsv"
        )));
        stations.build_near(&mut s, START.x, START.y);
        let mut w = Walker::set_down(&mut s, START.x, START.y, 0.0).ok_or("no start")?;
        let mut t = Traverse::survey(&mut w, &mut s, &stations).ok_or("no cat")?;
        let push = Intent {
            forward: 1.0,
            ..Intent::default()
        };
        assert!(t.inside(w) && !t.aboard && t.leg == Leg::Kit);
        assert_eq!(t.line(), Line::North);
        if line == Line::East {
            let north = t.hut.unwrap();
            t.change_line(w, &mut s);
            let east = t.hut.unwrap();
            assert!(east.outside_leg(GRADE_LIMIT) < north.outside_leg(GRADE_LIMIT));
            assert!(east.drop_to_mast() > 0. && east.drop_to_mast() < north.drop_to_mast());
            assert!(east.line.mast().distance(START) > north.line.mast().distance(START));
        }
        assert_eq!(t.line(), line);
        assert!(t.forecast(w, &store, 0.).is_some());
        assert!(t.interact(&mut w, &mut s, &stations) && t.tea);
        t.change_line(w, &mut s);
        assert_eq!(t.line(), line);
        assert!(t.forecast(w, &store, 0.).is_none());
        for _ in 0..1200 {
            t.walk(&mut s, &mut w, push, 0.01);
            if t.cat_range(w) < BOARD {
                break;
            }
        }
        assert!(
            !t.inside(w) && t.interact(&mut w, &mut s, &stations),
            "{}",
            t.status(w)
        );
        if line == Line::North {
            assert!(t.needle(w).is_some_and(|angle| angle.abs() < 0.01));
            for _ in 0..600 {
                t.drive(&mut s, &stations, &mut w, push, false, 0.1);
                if w.speed() > 5.0 {
                    assert!(!t.board_or_leave(&mut w, &mut s, &stations));
                }
                if t.cat.limit == Limit::Grade && w.speed() < PARK_SPEED {
                    break;
                }
            }
            assert!(
                t.cat.limit == Limit::Grade && (100.0..450.0).contains(&t.bearing(w).0),
                "{}",
                t.status(w)
            );
        } else {
            assert!(t.needle(w).is_some_and(|a| a > 1.));
            assert_eq!(t.instruments().home, t.needle(w));
            follow_compass(&mut t, &mut s, &stations, &mut w, 50.);
            assert!(
                t.cat.limit == Limit::Clear && (RADIUS..50.).contains(&t.bearing(w).0),
                "{}",
                t.status(w)
            );
        }
        assert!(t.board_or_leave(&mut w, &mut s, &stations) && w.skis);
        let parked = t.cat.at();
        // On the flats the player is told to walk the last stretch.
        if line == Line::East {
            unclip_after_exit(&mut t, &mut s, &mut w);
            // A driver braking early can approach from beyond the short
            // recorder cue. Check the walking advice there too.
            let at = line.mast() + DVec2::X * 40.;
            let early = Walker::set_down(&mut s, at.x, at.y, 0.).ok_or("no footing")?;
            let hint = t.guide(early, 150000., 0.);
            assert!(!hint.contains("G skis"), "{hint}");
        }
        for _ in 0..4500 {
            let (range, turn) = t.bearing(w);
            let mut want = push;
            if w.skis {
                // Edge into the indicated bearing, don't set the ski yaw.
                // Start ploughing with room for a 1.6 m/s² downhill stop.
                want.right = (turn as f32 / 15.).clamp(-1., 1.);
                want.blue = s.blue(w.x(), w.y());
                if w.speed().powi(2) > 3.2 * (range - 2.) {
                    want.forward = -1.;
                }
            } else {
                w.on.yaw += turn.to_radians();
            }
            t.walk(&mut s, &mut w, want, 0.01);
            if t.bearing(w).0 < RADIUS && (!w.skis || (w.on.grounded && w.speed() < 2.)) {
                break;
            }
        }
        assert!(
            t.bearing(w).0 < RADIUS && (!w.skis || (w.on.grounded && w.speed() < 2.)),
            "{} speed {:.2}",
            t.status(w),
            w.speed()
        );
        assert!(
            t.leg == Leg::Survey && !t.interact(&mut w, &mut s, &stations),
            "{}",
            t.status(w)
        );
        w.skis = false;
        for _ in 0..200 {
            t.walk(&mut s, &mut w, Intent::default(), 0.01);
            if t.steady(w) {
                break;
            }
        }
        assert!(t.interact(&mut w, &mut s, &stations), "{}", t.status(w));
        let air = Air {
            temperature: -20.,
            speed: 8.,
            ..Air::default()
        };
        t.advance(&mut w, &mut s, 1., air, false);
        assert_eq!(t.leg, Leg::Count);
        w.skis = true;
        t.advance(&mut w, &mut s, 1., air, false);
        assert!(t.leg == Leg::Survey && t.record.seconds == 0.);
        w.skis = false;
        assert!(t.interact(&mut w, &mut s, &stations));
        for _ in 0..81 {
            t.advance(&mut w, &mut s, 0.1, air, false);
        }
        assert!(t.leg == Leg::Return && !t.interact(&mut w, &mut s, &stations));
        for _ in 0..15000 {
            let before = w;
            w.on.yaw += t.bearing(w).1.to_radians();
            w.step(&mut s, Intent { run: true, ..push }, 0.01);
            t.on_snow(before, &mut w);
            if t.board_or_leave(&mut w, &mut s, &stations) {
                break;
            }
        }
        assert!(
            t.aboard && t.leg == Leg::Home && t.cat.at() == parked,
            "{}",
            t.status(w)
        );
        // Pivot by differential track and follow the reciprocal bearing.
        follow_compass(&mut t, &mut s, &stations, &mut w, 24.);
        assert!(
            t.bearing(w).0 < 24. && t.interact(&mut w, &mut s, &stations),
            "{}",
            t.status(w)
        );
        unclip_after_exit(&mut t, &mut s, &mut w);
        for _ in 0..3000 {
            w.on.yaw += t.bearing(w).1.to_radians();
            t.walk(&mut s, &mut w, push, 0.01);
            if t.inside(w) && t.interact(&mut w, &mut s, &stations) {
                break;
            }
        }
        assert!(
            t.inside(w) && !t.aboard && t.leg == Leg::Complete && t.needle(w).is_none(),
            "{}",
            t.status(w)
        );
        Ok(())
    }

    fn unclip_after_exit(t: &mut Traverse, s: &mut Sampler, w: &mut Walker) {
        // Stepping out places the skier at the door; ski contact isn't
        // established until the first physics tick. Hold S before G.
        for _ in 0..30 {
            let brake = Intent {
                forward: -1.,
                blue: s.blue(w.x(), w.y()),
                ..Default::default()
            };
            t.walk(s, w, brake, 0.01);
            if w.on.grounded && w.speed() < 2. {
                break;
            }
        }
        assert!(w.on.grounded && w.speed() < 2.);
        w.skis = false;
        w.ski = Default::default();
    }

    fn follow_compass(
        t: &mut Traverse,
        s: &mut Sampler,
        stations: &Stations,
        w: &mut Walker,
        stop: f64,
    ) {
        let mut brake = false;
        for _ in 0..5000 {
            let (range, turn) = t.bearing(*w);
            brake |= range < stop;
            let intent = Intent {
                forward: if turn.abs() < 6. { 1. } else { 0. },
                right: (turn as f32 * 0.047).clamp(-1., 1.),
                ..Intent::default()
            };
            t.drive(s, stations, w, intent, brake || turn.abs() > 6., 0.05);
            if brake && w.speed() < PARK_SPEED {
                break;
            }
        }
    }
}
