//! Each aircraft's drawn point, kept between frames and rebuilt only when
//! it is due: the selected plane and the planes in or near the view often
//! (they ease onto new reports), the rest of the world now and then (the
//! GPU flies every point on between builds). A frame rebuilds the most
//! needed first and stops at a time budget, so no frame pays for the whole
//! world at once.

use engine::geo::points::Point;
use skyfeeds::geo::{LatLon, Reach};
use skyfeeds::traffic::Traffic;
use std::collections::HashMap;
use std::sync::Arc;

/// What an aircraft needs to be drawn at its true height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surface {
    /// The local altimeter setting, hPa.
    pub qnh: Option<f64>,
    /// Its wheels under its origin, m.
    pub wheels: f64,
    /// Close to the ground near the view: the ground under it is looked up.
    pub low: bool,
    /// When it was worked out (app seconds).
    pub at: f64,
}

/// One plane as last built.
#[derive(Clone, Copy, Debug)]
pub struct Built {
    pub point: Point,
    pub pos: LatLon,
    /// Its drawn height, m.
    pub alt: f64,
    /// When it was built (app seconds).
    pub at: f64,
    pub surface: Surface,
    /// Drawn (a replay may have no place for it at its moment).
    pub shown: bool,
    pub military: bool,
    pub emergency: bool,
}

impl Built {
    /// A plane with nothing to draw yet (kept so it is looked at again).
    pub fn hidden(pos: LatLon, at: f64, surface: Surface) -> Built {
        let mut point = Point::new(
            pos.lat as f32,
            pos.lon as f32,
            0.0,
            0.0,
            0.0,
            0.0,
            engine::geo::points::Shape::Aircraft,
            0.0,
            [0.0; 4],
        );
        point.set_flag(engine::geo::points::HIDDEN, true);
        Built {
            point,
            pos,
            alt: 0.0,
            at,
            surface,
            shown: false,
            military: false,
            emergency: false,
        }
    }
}

/// How often planes are due, and which are near.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// The planes in or near the view.
    pub near: Reach,
    /// Seconds between builds of a near plane, and of any other.
    pub near_every: f64,
    pub far_every: f64,
    pub sel: Option<u32>,
}

#[derive(Default)]
pub struct Fleet {
    items: HashMap<u32, Built>,
    /// The traffic the items were last matched against.
    synced: Option<Arc<Traffic>>,
    /// The planes due, most needed first ([`Fleet::give_back`] returns it,
    /// so its memory is reused).
    due: Vec<u32>,
    /// Planes the traffic has that were never built.
    fresh: Vec<u32>,
    /// The planes due, by class (kept to reuse their memory).
    buckets: [Vec<u32>; 4],
    /// Something changed since the last [`Fleet::published`].
    pub dirty: bool,
}

impl Fleet {
    /// Forgets the planes `traffic` no longer has (once per new snapshot).
    pub fn sync(&mut self, traffic: &Arc<Traffic>) {
        if self
            .synced
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(s, traffic))
        {
            return;
        }
        let before = self.items.len();
        self.items.retain(|hex, _| traffic.tracks.contains_key(hex));
        self.dirty |= self.items.len() != before;
        self.fresh.clear();
        self.fresh.extend(
            traffic
                .tracks
                .keys()
                .filter(|hex| !self.items.contains_key(hex)),
        );
        self.synced = Some(traffic.clone());
    }

    /// Every plane is due now (a replay moved the clock).
    pub fn stale_all(&mut self) {
        for b in self.items.values_mut() {
            b.at = f64::NEG_INFINITY;
        }
    }

    /// `hex` is due now (selected or let go).
    pub fn stale(&mut self, hex: u32) {
        if let Some(b) = self.items.get_mut(&hex) {
            b.at = f64::NEG_INFINITY;
        }
    }

    pub fn get(&self, hex: u32) -> Option<&Built> {
        self.items.get(&hex)
    }

    pub fn put(&mut self, hex: u32, b: Built) {
        self.items.insert(hex, b);
        self.dirty = true;
    }

    pub fn iter(&self) -> impl Iterator<Item = (&u32, &Built)> {
        self.items.iter()
    }

    /// The planes of `traffic` due a new point at `t`, most needed first:
    /// the selected one, then those near the view (new ones first), then
    /// the rest (new ones first). Call [`Fleet::sync`] first.
    pub fn take_due(&mut self, traffic: &Traffic, plan: &Plan, t: f64) -> Vec<u32> {
        let [b0, b1, b2, b3] = &mut self.buckets;
        for b in [&mut *b0, &mut *b1, &mut *b2, &mut *b3] {
            b.clear();
        }
        let items = &self.items;
        self.fresh.retain(|hex| !items.contains_key(hex));
        for hex in &self.fresh {
            if Some(*hex) == plan.sel {
                continue;
            }
            if let Some(tr) = traffic.tracks.get(hex) {
                if plan.near.may_hold(tr.now.pos) {
                    b0.push(*hex);
                } else {
                    b2.push(*hex);
                }
            }
        }
        for (hex, b) in items {
            if Some(*hex) == plan.sel {
                continue;
            }
            let age = t - b.at;
            if age < plan.near_every {
                continue;
            }
            if plan.near.may_hold(b.pos) {
                b1.push(*hex);
            } else if age >= plan.far_every {
                b3.push(*hex);
            }
        }
        let mut due = std::mem::take(&mut self.due);
        due.clear();
        if let Some(s) = plan.sel
            && traffic.tracks.contains_key(&s)
            && items.get(&s).is_none_or(|b| t - b.at >= plan.near_every)
        {
            due.push(s);
        }
        for b in [&*b0, &*b1, &*b2, &*b3] {
            due.extend_from_slice(b);
        }
        due
    }

    pub fn give_back(&mut self, due: Vec<u32>) {
        self.due = due;
    }

    /// Every point, the selected one last (it draws on top), and each
    /// plane's hex, place and height; clears [`Fleet::dirty`].
    pub fn published(&mut self, sel: Option<u32>) -> (Vec<Point>, Vec<(u32, LatLon, f64)>) {
        self.dirty = false;
        let mut pts = Vec::with_capacity(self.items.len());
        let mut fixes = Vec::with_capacity(self.items.len());
        let mut last = None;
        for (hex, b) in &self.items {
            if !b.shown {
                continue;
            }
            fixes.push((*hex, b.pos, b.alt));
            if Some(*hex) == sel {
                last = Some(b.point);
            } else {
                pts.push(b.point);
            }
        }
        pts.extend(last);
        (pts, fixes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skyfeeds::aircraft::Aircraft;
    use skyfeeds::geo::{self, SAN_DIEGO};

    fn traffic(planes: &[(u32, LatLon)]) -> Arc<Traffic> {
        let mut t = Traffic::default();
        let reports: Vec<Aircraft> = planes
            .iter()
            .map(|(hex, pos)| Aircraft {
                hex: *hex,
                callsign: None,
                registration: None,
                type_code: None,
                type_name: None,
                pos: *pos,
                alt_baro: Some(3000.0),
                alt_geom: None,
                on_ground: false,
                speed: Some(200.0),
                track: Some(90.0),
                vertical_rate: None,
                squawk: None,
                category: None,
                emergency: None,
                flags: skyfeeds::aircraft::Flags::default(),
                seen: 1000.0,
                origin: skyfeeds::aircraft::Origin::AdsbLol,
            })
            .collect();
        t.apply(&reports, 1000.0, 600.0, 3600.0);
        Arc::new(t)
    }

    fn built(pos: LatLon, at: f64) -> Built {
        Built {
            point: Point::new(
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                0.0,
                engine::geo::points::Shape::Aircraft,
                1.0,
                [1.0; 4],
            ),
            pos,
            alt: 0.0,
            at,
            surface: Surface::default(),
            shown: true,
            military: false,
            emergency: false,
        }
    }

    /// The selected plane comes first, then new planes near the view, then
    /// near ones due again, then far ones; planes built recently wait.
    #[test]
    fn the_most_needed_planes_are_built_first() {
        let near = geo::travel(SAN_DIEGO, 90.0, 20_000.0);
        let far = LatLon::new(51.5, 0.0);
        let t = traffic(&[
            (1, near),
            (2, near),
            (3, near),
            (4, far),
            (5, far),
            (6, far),
            (7, near),
        ]);
        let mut f = Fleet::default();
        f.sync(&t);
        f.put(2, built(near, 9.8)); // near, built just now: not due
        f.put(3, built(near, 9.0)); // near, due again
        f.put(5, built(far, 8.0)); // far, built 2 s ago: not due
        f.put(6, built(far, 1.0)); // far, due again
        f.put(7, built(near, 9.9)); // selected, built just now
        let plan = Plan {
            near: Reach::new(SAN_DIEGO, 100_000.0),
            near_every: 0.25,
            far_every: 5.0,
            sel: Some(7),
        };
        let due = f.take_due(&t, &plan, 10.0);
        assert_eq!(due, [1, 3, 4, 6]);
        let due = f.take_due(&t, &plan, 10.5);
        assert_eq!(due.first(), Some(&7), "the selected plane first once due");
        let mut again = due.get(2..4).map(<[u32]>::to_vec).unwrap_or_default();
        again.sort_unstable();
        assert_eq!(
            (due.get(1), again, due.get(4..)),
            (Some(&1), vec![2, 3], Some(&[4, 6][..]))
        );
    }

    /// Planes the traffic dropped are forgotten; a replay's seek makes every
    /// plane due; the selected point is published last.
    #[test]
    fn gone_planes_go_and_a_seek_rebuilds_all() {
        let t = traffic(&[(1, SAN_DIEGO), (2, SAN_DIEGO)]);
        let mut f = Fleet::default();
        f.sync(&t);
        f.put(1, built(SAN_DIEGO, 5.0));
        f.put(2, built(SAN_DIEGO, 5.0));
        f.put(9, built(SAN_DIEGO, 5.0));
        let t2 = traffic(&[(1, SAN_DIEGO), (2, SAN_DIEGO)]);
        f.sync(&t2);
        assert_eq!(f.iter().count(), 2);
        let plan = Plan {
            near: Reach::new(SAN_DIEGO, 100_000.0),
            near_every: 1.0,
            far_every: 5.0,
            sel: None,
        };
        assert!(f.take_due(&t2, &plan, 5.5).is_empty());
        f.stale_all();
        let mut due = f.take_due(&t2, &plan, 5.5);
        due.sort_unstable();
        assert_eq!(due, [1, 2]);
        let mut p = built(SAN_DIEGO, 5.0);
        p.point.a[3] = 77.0;
        f.put(1, p);
        let (pts, fixes) = f.published(Some(1));
        assert_eq!(pts.len(), 2);
        assert_eq!(fixes.len(), 2);
        assert_eq!(pts.last().map(|p| p.a[3]), Some(77.0));
        assert!(!f.dirty);
    }
}
