//! The alerts the viewer set (settings screen, `S`): an emergency near
//! home, a type he watches for coming near, a flight he watches landing,
//! a launch from the coast. Each one is a banner at the top for a while,
//! with a soft chime; banners queue so none is lost.
//!
//! What was announced is remembered for a day (each entry is dropped
//! after it), so a long run keeps no growing state.

use crate::settings::Alerts;
use skyfeeds::geo::{self, LatLon};
use skyfeeds::traffic::Traffic;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Emergency,
    Type,
    Landed,
    Launch,
}

impl Kind {
    pub fn rgb(self) -> u32 {
        match self {
            Kind::Emergency => 0xb01818,
            Kind::Type => 0x1f5fa8,
            Kind::Landed => 0x1f7a4a,
            Kind::Launch => 0x7a3fb0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Banner {
    pub kind: Kind,
    pub text: String,
    /// The aircraft it is about, for Enter to select it.
    pub hex: Option<u32>,
}

/// A banner stays this long (seconds), the queue's next one after it.
pub const SHOWN_S: f64 = 14.0;

#[derive(Default)]
pub struct Watch {
    /// (kind, what) -> when announced.
    told: HashMap<(Kind, String), f64>,
    /// The watched flights seen in the air (hex -> last airborne report).
    airborne: HashMap<u32, f64>,
    pub queue: VecDeque<Banner>,
    /// The banner on screen and since when (app seconds).
    pub shown: Option<(Banner, f64)>,
    /// A chime is due.
    pub chime: bool,
}

impl Watch {
    fn tell(&mut self, kind: Kind, key: String, now: f64, b: Banner) {
        if self.told.contains_key(&(kind, key.clone())) {
            return;
        }
        self.told.insert((kind, key), now);
        self.queue.push_back(b);
        // Never more than a handful waiting.
        while self.queue.len() > 6 {
            self.queue.pop_front();
        }
    }

    /// Checks the traffic at `now` (Unix seconds) against `rules`;
    /// `airport_near` names the airport nearest a point, if any is close.
    pub fn check(
        &mut self,
        rules: &Alerts,
        home: LatLon,
        traffic: &Traffic,
        now: f64,
        airport_near: impl Fn(LatLon) -> Option<String>,
    ) {
        self.told.retain(|_, t| now - *t < 86_400.0);
        self.airborne.retain(|_, t| now - *t < 3.0 * 3600.0);
        // Emergencies and watched types count only within their distances
        // of home: the rest of the world is passed over in a few
        // comparisons each, unless a watched flight is among them.
        let tracks: Vec<&std::sync::Arc<skyfeeds::traffic::Track>> = if rules.flights.is_empty() {
            let r = rules.emergency_km.max(rules.nearby_km) * 1000.0;
            traffic.near(home, r, now).collect()
        } else {
            traffic.tracks.values().collect()
        };
        for tr in tracks {
            let a = &tr.now;
            let f = tr.at(now);
            let d = geo::distance(f.pos, home);
            let label = a.label();
            // Emergencies.
            let em = match a.squawk.as_deref() {
                Some("7500") => Some("squawking 7500: unlawful interference".to_string()),
                Some("7600") => Some("squawking 7600: radio failure".to_string()),
                Some("7700") => Some("squawking 7700: emergency".to_string()),
                _ => a
                    .emergency
                    .as_ref()
                    .map(|e| format!("declaring an emergency ({e})")),
            };
            if let Some(why) = em
                && rules.emergency_km > 0.0
                && d < rules.emergency_km * 1000.0
            {
                self.tell(
                    Kind::Emergency,
                    format!("{:06x}", a.hex),
                    now,
                    Banner {
                        kind: Kind::Emergency,
                        text: format!("{label} is {why}, {:.0} km from home", d / 1000.0),
                        hex: Some(a.hex),
                    },
                );
            }
            // A watched type nearby.
            if let Some(ty) = a.type_code.as_deref()
                && d < rules.nearby_km * 1000.0
                && rules.types.iter().any(|t| t == ty)
            {
                let name = skyfeeds::words::type_name(ty).unwrap_or(ty);
                let what = if a.on_ground {
                    "on the ground".to_string()
                } else {
                    format!("{:.0} km from home", d / 1000.0)
                };
                self.tell(
                    Kind::Type,
                    format!("{:06x}", a.hex),
                    now,
                    Banner {
                        kind: Kind::Type,
                        text: format!("{name} near home: {label}, {what}"),
                        hex: Some(a.hex),
                    },
                );
            }
            // A watched flight landing: seen in the air, then on the
            // ground (or rolling out low and slow at an airport).
            let watched = rules.flights.iter().any(|w| {
                let m = |s: &Option<String>| {
                    s.as_deref().is_some_and(|s| {
                        s.replace('-', "").eq_ignore_ascii_case(&w.replace('-', ""))
                    })
                };
                m(&a.callsign) || m(&a.registration)
            });
            if watched {
                let low_slow = f.alt < 60.0 && a.speed.is_some_and(|s| s < 45.0);
                if !a.on_ground && !low_slow {
                    self.airborne.insert(a.hex, now);
                } else if self.airborne.remove(&a.hex).is_some() {
                    let at = airport_near(f.pos).map_or(String::new(), |n| format!(" at {n}"));
                    self.tell(
                        Kind::Landed,
                        format!("{:06x}-{}", a.hex, (now / 3600.0) as i64),
                        now,
                        Banner {
                            kind: Kind::Landed,
                            text: format!("{label} has landed{at}"),
                            hex: Some(a.hex),
                        },
                    );
                }
            }
        }
    }

    /// Queues a launch's banner once (`id` is the launch's own).
    pub fn launch(&mut self, id: &str, text: String, now: f64) {
        self.tell(
            Kind::Launch,
            id.to_string(),
            now,
            Banner {
                kind: Kind::Launch,
                text,
                hex: None,
            },
        );
    }

    /// Moves the queue on at app time `t`: the banner shown, if any; a new
    /// one sets `chime`.
    pub fn step(&mut self, t: f64) {
        if self.shown.as_ref().is_some_and(|(_, s)| t - s > SHOWN_S) {
            self.shown = None;
        }
        if self.shown.is_none()
            && let Some(b) = self.queue.pop_front()
        {
            self.shown = Some((b, t));
            self.chime = true;
        }
    }

    /// Esc on a banner: the next one.
    pub fn dismiss(&mut self) {
        self.shown = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skyfeeds::aircraft::{Aircraft, Flags, Origin};

    fn plane(hex: u32, cs: &str, ty: &str, pos: LatLon, alt: f64, ground: bool) -> Aircraft {
        Aircraft {
            hex,
            callsign: Some(cs.into()),
            registration: None,
            type_code: Some(ty.into()),
            type_name: None,
            pos,
            alt_baro: Some(alt),
            alt_geom: None,
            on_ground: ground,
            speed: Some(if ground { 20.0 } else { 120.0 }),
            track: Some(90.0),
            vertical_rate: Some(0.0),
            squawk: None,
            category: None,
            emergency: None,
            flags: Flags::default(),
            seen: 1000.0,
            origin: Origin::AdsbFi,
        }
    }

    /// A watched type near home is told once; a watched flight is told
    /// when it goes from the air to the ground; a far emergency is not.
    #[test]
    fn each_alert_is_told_once_when_it_happens() {
        let home = geo::SAN_DIEGO;
        let near = LatLon::new(32.9, -117.2);
        let rules = Alerts {
            flights: vec!["UAL1".into()],
            ..Alerts::default()
        };
        let mut w = Watch::default();
        let mut tr = Traffic::default();
        let mut em = plane(3, "FAR7700", "B738", LatLon::new(51.0, 0.0), 9000.0, false);
        em.squawk = Some("7700".into());
        tr.apply(
            &[
                plane(1, "BOX1", "A124", near, 3000.0, false),
                plane(2, "UAL1", "B39M", near, 2000.0, false),
                em,
            ],
            1000.0,
            60.0,
            600.0,
        );
        w.check(&rules, home, &tr, 1000.0, |_| None);
        w.check(&rules, home, &tr, 1001.0, |_| None);
        assert_eq!(w.queue.len(), 1, "{:?}", w.queue);
        assert_eq!(w.queue.front().map(|b| b.kind), Some(Kind::Type));
        let landed = Aircraft {
            seen: 1010.0,
            ..plane(2, "UAL1", "B39M", near, 0.0, true)
        };
        tr.apply(&[landed], 1010.0, 60.0, 600.0);
        w.check(&rules, home, &tr, 1010.0, |_| Some("KSAN".into()));
        assert_eq!(
            w.queue.back().map(|b| b.text.as_str()),
            Some("UAL1 has landed at KSAN")
        );
        w.step(0.0);
        assert!(w.chime && w.shown.is_some());
        w.step(SHOWN_S + 1.0);
        assert_eq!(w.shown.as_ref().map(|s| s.0.kind), Some(Kind::Landed));
    }
}
