//! One packet's way from London to Sydney: the shortest path over the
//! cable map. The cables are TeleGeography's routes (in service, not
//! planned); where the path goes over land (from London to a landing
//! station, between landing stations, from the last one to Sydney) the
//! fibre is modelled as 1.25 times the great circle. Light in glass runs at
//! c / 1.468.

use crate::signal::data::{Cable, Landing, haversine_km};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

/// The speed of light in fibre, km/s (c over silica's group index 1.468).
pub const FIBRE_KM_S: f64 = 299_792.458 / 1.468;
/// Land fibre over the great circle (a model: roads and railways wander).
pub const LAND_DETOUR: f64 = 1.25;
/// The longest modelled land link, km.
const LAND_MAX_KM: f64 = 700.0;
pub const LONDON: (f64, f64) = (51.507, -0.128);
pub const SYDNEY: (f64, f64) = (-33.869, 151.209);

/// A leg of the way: points (lat, lon), by sea on cable `cable` or over
/// land (`None`).
#[derive(Clone, Debug)]
pub struct Leg {
    pub points: Vec<(f64, f64)>,
    pub cable: Option<usize>,
    pub km: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Route {
    pub legs: Vec<Leg>,
    pub sea_km: f64,
    pub land_km: f64,
}

impl Route {
    pub fn km(&self) -> f64 {
        self.sea_km + self.land_km
    }
    /// One way, seconds.
    pub fn one_way_s(&self) -> f64 {
        self.km() / FIBRE_KM_S
    }
    /// The cables it rides, in order, each once.
    #[cfg(test)]
    pub fn cables(&self) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        for l in &self.legs {
            if let Some(c) = l.cable
                && out.last() != Some(&c)
            {
                out.push(c);
            }
        }
        out
    }
}

#[derive(Clone, Copy)]
struct Edge {
    to: usize,
    km: f64,
    cable: Option<usize>,
}

#[derive(PartialEq)]
struct Item(f64, usize);
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Item {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.total_cmp(&self.0)
    }
}

struct Graph {
    pos: Vec<(f64, f64)>,
    adj: Vec<Vec<Edge>>,
    snap: HashMap<(i64, i64), usize>,
}

impl Graph {
    fn node(&mut self, p: (f64, f64)) -> usize {
        let key = ((p.0 * 20.0).round() as i64, (p.1 * 20.0).round() as i64);
        if let Some(&i) = self.snap.get(&key) {
            return i;
        }
        let i = self.pos.len();
        self.pos.push(p);
        self.adj.push(Vec::new());
        self.snap.insert(key, i);
        i
    }
    fn free(&mut self, p: (f64, f64)) -> usize {
        let i = self.pos.len();
        self.pos.push(p);
        self.adj.push(Vec::new());
        i
    }
    fn link(&mut self, a: usize, b: usize, km: f64, cable: Option<usize>) {
        if a == b {
            return;
        }
        if let Some(v) = self.adj.get_mut(a) {
            v.push(Edge { to: b, km, cable });
        }
        if let Some(v) = self.adj.get_mut(b) {
            v.push(Edge { to: a, km, cable });
        }
    }
}

/// The shortest way from `from` to `to` over the cables in service by
/// `year` and modelled land links.
pub fn shortest(cables: &[Cable], landings: &[Landing], year: f32, from: (f64, f64), to: (f64, f64)) -> Option<Route> {
    let mut g = Graph {
        pos: Vec::new(),
        adj: Vec::new(),
        snap: HashMap::new(),
    };
    let mut ends: Vec<usize> = Vec::new();
    for (ci, c) in cables.iter().enumerate() {
        if c.planned || c.year > year {
            continue;
        }
        for line in &c.lines {
            let ids: Vec<usize> = line.iter().map(|p| g.node(*p)).collect();
            for (w, pw) in ids.windows(2).zip(line.windows(2)) {
                if let ([a, b], [pa, pb]) = (w, pw) {
                    g.link(*a, *b, haversine_km(*pa, *pb), Some(ci));
                }
            }
            ends.extend(ids.first().copied());
            ends.extend(ids.last().copied());
        }
    }
    ends.sort_unstable();
    ends.dedup();
    let land: Vec<usize> = landings.iter().map(|l| g.free((l.lat, l.lon))).collect();
    let a = g.free(from);
    let b = g.free(to);
    // Stations reach the cable ends that come ashore beside them.
    for &l in &land {
        let lp = g.pos.get(l).copied().unwrap_or_default();
        for &e in &ends {
            let ep = g.pos.get(e).copied().unwrap_or_default();
            let d = haversine_km(lp, ep);
            if d < 30.0 {
                g.link(l, e, d, None);
            }
        }
    }
    // Land links between stations, and from the two cities.
    let mut hubs = land.clone();
    hubs.push(a);
    hubs.push(b);
    for (i, &p) in hubs.iter().enumerate() {
        for &q in hubs.iter().skip(i + 1) {
            let (pp, qp) = (g.pos.get(p).copied().unwrap_or_default(), g.pos.get(q).copied().unwrap_or_default());
            let d = haversine_km(pp, qp);
            if d < LAND_MAX_KM && !(p == a && q == b) {
                g.link(p, q, d * LAND_DETOUR, None);
            }
        }
    }
    // Dijkstra.
    let n = g.pos.len();
    let mut dist = vec![f64::INFINITY; n];
    let mut prev: Vec<Option<(usize, Edge)>> = vec![None; n];
    let mut heap = BinaryHeap::new();
    if let Some(d) = dist.get_mut(a) {
        *d = 0.0;
    }
    heap.push(Item(0.0, a));
    while let Some(Item(d, u)) = heap.pop() {
        if u == b {
            break;
        }
        if d > dist.get(u).copied().unwrap_or(f64::INFINITY) {
            continue;
        }
        for e in g.adj.get(u).into_iter().flatten() {
            let nd = d + e.km;
            if let Some(slot) = dist.get_mut(e.to)
                && nd < *slot
            {
                *slot = nd;
                if let Some(p) = prev.get_mut(e.to) {
                    *p = Some((u, *e));
                }
                heap.push(Item(nd, e.to));
            }
        }
    }
    if !dist.get(b).is_some_and(|d| d.is_finite()) {
        return None;
    }
    // Walk back, then group the steps into legs.
    let mut steps: Vec<(usize, usize, Edge)> = Vec::new();
    let mut at = b;
    while let Some(Some((p, e))) = prev.get(at) {
        steps.push((*p, at, *e));
        at = *p;
    }
    steps.reverse();
    let mut route = Route::default();
    for (p, q, e) in steps {
        let (pp, qp) = (g.pos.get(p).copied().unwrap_or_default(), g.pos.get(q).copied().unwrap_or_default());
        match route.legs.last_mut() {
            Some(l) if l.cable == e.cable => {
                l.points.push(qp);
                l.km += e.km;
            }
            _ => route.legs.push(Leg {
                points: vec![pp, qp],
                cable: e.cable,
                km: e.km,
            }),
        }
        if e.cable.is_some() {
            route.sea_km += e.km;
        } else {
            route.land_km += e.km;
        }
    }
    Some(route)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cable(lines: Vec<Vec<(f64, f64)>>) -> Cable {
        Cable {
            id: "x".into(),
            name: "X".into(),
            lines,
            year: 2000.0,
            planned: false,
            length_km: 0.0,
            owners: String::new(),
        }
    }

    /// Two cables meeting at a station carry the way; land links reach
    /// them from the cities.
    #[test]
    fn the_way_rides_the_cables() {
        let cables = vec![cable(vec![vec![(50.0, -5.0), (40.0, -20.0), (20.0, -30.0)]]), cable(vec![vec![(20.0, -30.0), (0.0, 0.0), (-30.0, 20.0)]])];
        let landings = vec![
            Landing { lat: 50.0, lon: -5.0 },
            Landing { lat: -30.0, lon: 20.0 },
        ];
        let r = shortest(&cables, &landings, 2026.0, (51.5, -0.1), (-30.5, 22.0)).unwrap_or_default();
        assert_eq!(r.cables(), vec![0, 1]);
        assert!(r.sea_km > 8000.0 && r.land_km > 300.0 && r.land_km < 800.0, "{r:?}");
        assert!(shortest(&cables, &landings, 1990.0, (51.5, -0.1), (-30.5, 22.0)).is_none(), "not yet built");
    }
}

#[cfg(test)]
mod real {
    #[test]
    #[ignore]
    fn london_to_sydney() {
        let c = crate::signal::data::cables().unwrap();
        let l = crate::signal::data::landings().unwrap();
        let t = std::time::Instant::now();
        let r = super::shortest(&c, &l, 2026.0, super::LONDON, super::SYDNEY).unwrap();
        println!("{:?}", t.elapsed());
        for leg in &r.legs {
            println!("{:>8.0} km {:?} {:?} -> {:?}", leg.km, leg.cable.and_then(|i| c.get(i)).map(|c| &c.name), leg.points.first(), leg.points.last());
        }
        println!("sea {:.0} land {:.0} total {:.0} one way {:.1} ms", r.sea_km, r.land_km, r.km(), r.one_way_s() * 1000.0);
        let years: Vec<f32> = c.iter().map(|c| c.year).collect();
        println!("unknown years {}, planned {}", years.iter().filter(|y| **y == 0.0).count(), c.iter().filter(|c| c.planned).count());
        let mut h = std::collections::BTreeMap::new();
        for y in years { *h.entry(y as i32 / 5 * 5).or_insert(0) += 1; }
        println!("{h:?}");
    }
}
