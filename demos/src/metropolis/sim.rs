//! The city alive: cars that drive the real street graph (one-way streets,
//! lanes, traffic lights, the intelligent driver model for following),
//! people walking the sidewalks and footpaths, and trains on the mapped
//! railways.

use crate::metropolis::osm::{City, Instance};
use glam::Vec3;

/// The fixed step the traffic moves by.
const DT: f32 = 1.0 / 30.0;
// Intelligent driver model.
const ACCEL: f32 = 1.6;
const BRAKE: f32 = 2.8;
const HEADWAY: f32 = 1.3;
const GAP0: f32 = 2.2;
const LANE_W: f32 = 3.3;
/// Traffic light cycle (s): axis A green, amber, all red, axis B green, amber.
const CYCLE: f32 = 46.0;

#[derive(Clone)]
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn below(&mut self, n: usize) -> usize {
        ((self.next() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

#[derive(Clone, Copy)]
struct Car {
    edge: usize,
    next: Option<usize>,
    s: f32,
    v: f32,
    v0: f32,
    lane: u8,
    len: f32,
    width: f32,
    height: f32,
    kind: f32,
    colour: [f32; 3],
    braking: bool,
    /// Smoothed lateral offset (m), so lane changes at junctions glide.
    lat: f32,
    /// Seconds without moving.
    stuck: f32,
}

#[derive(Clone, Copy)]
struct Walker {
    edge: usize,
    s: f32,
    v: f32,
    side: f32,
    colour: [f32; 3],
    height: f32,
}

#[derive(Clone)]
pub struct Sim {
    /// The traffic's own clock (the lights' cycle).
    t: f64,
    /// Time stepped short of a whole step, carried to the next.
    lag: f32,
    cars: Vec<Car>,
    walkers: Vec<Walker>,
    rng: Rng,
    /// Per (edge, lane): the cars on it, front first.
    occupancy: Vec<Vec<usize>>,
    acc: Vec<f32>,
    left_hand: bool,
    city_key: usize,
}

fn lanes_of(c: &City, e: usize) -> u8 {
    c.drive
        .edges
        .get(e)
        .map(|e| {
            if e.oneway {
                e.lanes.max(1)
            } else {
                (e.lanes / 2).max(1)
            }
        })
        .unwrap_or(1)
        .min(4)
}

/// Is the light green for a car arriving at the end of `edge` at time `t`?
fn green(c: &City, edge: usize, t: f64) -> bool {
    let Some(e) = c.drive.edges.get(edge) else {
        return true;
    };
    let Some(node) = c.drive.nodes.get(e.to) else {
        return true;
    };
    let Some((axis, offset)) = node.signal else {
        return true;
    };
    let d = e.end_dir();
    let ang = d.z.atan2(d.x);
    let on_axis = (ang - axis).cos().abs() > 0.707;
    let ph = ((t as f32 + offset).rem_euclid(CYCLE)) / CYCLE * 46.0;
    if on_axis {
        ph < 21.0
    } else {
        (24.0..43.0).contains(&ph)
    }
}

impl Sim {
    pub fn new(city: &City, t: f64) -> Sim {
        let spec = city.spec();
        let mut sim = Sim {
            t,
            lag: 0.0,
            cars: Vec::new(),
            walkers: Vec::new(),
            rng: Rng(0x9E37_79B9_7F4A_7C15 ^ ((city.spec as u64 + 1) * 0x2545_F491)),
            occupancy: vec![Vec::new(); city.drive.edges.len() * 4],
            acc: Vec::new(),
            left_hand: spec.left_hand,
            city_key: city.spec,
        };
        // Cars, spread along the streets (more on the big ones), each in
        // a free slot nine metres long.
        let mut slots: Vec<(usize, u8, f32, f32)> = Vec::new();
        for (i, e) in city.drive.edges.iter().enumerate() {
            let under = e.pts.iter().all(|p| p.y < -1.0);
            let w = if under { 0.2 } else { 1.0 } * (1.0 + f32::from(e.class));
            for lane in 0..lanes_of(city, i) {
                let n = (e.len / 9.0).floor() as usize;
                for k in 0..n {
                    slots.push((i, lane, k as f32 * 9.0 + 6.0, w * sim.rng.next()));
                }
            }
        }
        slots.sort_by(|a, b| b.3.total_cmp(&a.3));
        let (n, walkers) = census(city);
        for (i, &(edge, lane, s, _)) in slots.iter().take(n).enumerate() {
            let mut car = sim.spawn_car(city, edge, i);
            car.lane = lane;
            car.s = s.min(city.drive.edges.get(edge).map(|e| e.len).unwrap_or(s));
            car.lat = sim.lateral(city, &car);
            sim.cars.push(car);
        }
        if !city.walk.edges.is_empty() {
            for _ in 0..walkers {
                let edge = sim.rng.below(city.walk.edges.len());
                let len = city.walk.edges.get(edge).map(|e| e.len).unwrap_or(1.0);
                let tint = sim.rng.next();
                let palette = [
                    [0.05, 0.05, 0.06],
                    [0.55, 0.55, 0.58],
                    [0.12, 0.18, 0.35],
                    [0.6, 0.12, 0.1],
                    [0.75, 0.7, 0.6],
                    [0.2, 0.3, 0.2],
                ];
                let colour = palette
                    .get(sim.rng.below(palette.len()))
                    .copied()
                    .unwrap_or([0.3; 3]);
                let w = Walker {
                    edge,
                    s: sim.rng.next() * len,
                    v: 1.1 + 0.5 * sim.rng.next(),
                    side: if sim.rng.next() < 0.5 { -1.0 } else { 1.0 },
                    colour: colour.map(|c| c * (0.8 + 0.4 * tint)),
                    height: 1.55 + 0.3 * sim.rng.next(),
                };
                sim.walkers.push(w);
            }
        }
        // Let the queues at the lights form before anyone looks.
        for _ in 0..240 {
            sim.step(city, 0.25);
        }
        // The warm-up was before `t`.
        sim.t = t;
        sim
    }

    /// This traffic as it stands, carried on from demo time `t` (after a
    /// seek: settled, without replaying the time between).
    pub fn restarted(&self, t: f64) -> Sim {
        Sim {
            t,
            lag: 0.0,
            ..self.clone()
        }
    }

    fn spawn_car(&mut self, city: &City, edge: usize, i: usize) -> Car {
        let e = city.drive.edges.get(edge);
        let len = e.map(|e| e.len).unwrap_or(1.0);
        let r = self.rng.next();
        let bus = r < 0.05;
        let taxi_share = match city.spec().key {
            "newyork" => 0.35,
            "tokyo" => 0.2,
            _ => 0.08,
        };
        let taxi = self.city_key == 2 && self.rng.next() < taxi_share;
        let c = self.rng.next();
        let colour = if taxi {
            [0.95, 0.62, 0.05]
        } else if bus {
            match city.spec().key {
                "newyork" => [0.15, 0.3, 0.65],
                "tokyo" => [0.75, 0.8, 0.75],
                "paris" => [0.35, 0.55, 0.4],
                _ => [0.8, 0.2, 0.15],
            }
        } else if c < 0.3 {
            [0.85, 0.85, 0.85]
        } else if c < 0.5 {
            [0.02, 0.02, 0.025]
        } else if c < 0.68 {
            [0.45, 0.47, 0.5]
        } else if c < 0.78 {
            [0.2, 0.2, 0.22]
        } else if c < 0.86 {
            [0.5, 0.04, 0.03]
        } else if c < 0.94 {
            [0.04, 0.1, 0.3]
        } else {
            [0.35, 0.3, 0.2]
        };
        let lanes = lanes_of(city, edge);
        let mut car = Car {
            edge,
            next: None,
            s: self.rng.next() * len,
            v: 0.0,
            v0: e.map(|e| e.speed).unwrap_or(10.0) * (0.85 + 0.3 * self.rng.next()),
            lane: (self.rng.below(usize::from(lanes))) as u8,
            len: if bus {
                12.0
            } else {
                4.2 + 0.8 * self.rng.next()
            },
            width: if bus { 2.5 } else { 1.8 },
            height: if bus {
                3.1
            } else {
                1.4 + 0.25 * self.rng.next()
            },
            kind: if bus { 1.0 } else { 0.0 },
            colour,
            braking: false,
            lat: 0.0,
            stuck: 0.0,
        };
        let _ = i;
        car.next = self.choose_next(city, edge);
        car.lat = self.lateral(city, &car);
        car
    }

    fn choose_next(&mut self, city: &City, edge: usize) -> Option<usize> {
        let e = city.drive.edges.get(edge)?;
        let node = city.drive.nodes.get(e.to)?;
        let d = e.end_dir();
        let weight = |o: usize| -> Option<f32> {
            let oe = city.drive.edges.get(o)?;
            if oe.seg == e.seg && node.out.len() > 1 {
                return None;
            }
            let straight = oe.start_dir().dot(d);
            Some((1.0 + f32::from(oe.class) * 1.2) * (0.6 + straight.max(0.0) * 1.6))
        };
        let mut total = 0.0f32;
        let mut last = None;
        for &o in &node.out {
            if let Some(w) = weight(o) {
                total += w;
                last = Some(o);
            }
        }
        let mut x = self.rng.next() * total;
        for &o in &node.out {
            if let Some(w) = weight(o) {
                x -= w;
                if x <= 0.0 {
                    return Some(o);
                }
            }
        }
        last
    }

    /// Metres right of the centre line (left in left-hand countries).
    fn lateral(&self, city: &City, car: &Car) -> f32 {
        let Some(e) = city.drive.edges.get(car.edge) else {
            return 0.0;
        };
        let lanes = lanes_of(city, car.edge);
        let lane = f32::from(car.lane.min(lanes - 1));
        let off = if e.oneway {
            (lane - (f32::from(lanes) - 1.0) * 0.5) * LANE_W
        } else {
            (lane + 0.5) * LANE_W.min(e.width * 0.5 / f32::from(lanes))
        };
        if self.left_hand { -off } else { off }
    }

    /// Moves the traffic on by `dt` seconds, in whole steps (at most
    /// twenty a call: a slow frame drops the rest).
    pub fn advance(&mut self, city: &City, dt: f32) {
        self.lag += dt.max(0.0);
        let mut n = 0;
        while self.lag >= DT && n < 20 {
            self.step(city, DT);
            self.lag -= DT;
            n += 1;
        }
        self.lag = self.lag.min(DT);
    }

    fn step(&mut self, city: &City, dt: f32) {
        let edges = &city.drive.edges;
        for o in &mut self.occupancy {
            o.clear();
        }
        for (i, c) in self.cars.iter().enumerate() {
            if let Some(o) = self
                .occupancy
                .get_mut(c.edge * 4 + usize::from(c.lane.min(3)))
            {
                o.push(i);
            }
        }
        for o in &mut self.occupancy {
            if o.len() > 1 {
                o.sort_unstable_by(|&a, &b| {
                    let sa = self.cars.get(a).map(|c| c.s).unwrap_or(0.0);
                    let sb = self.cars.get(b).map(|c| c.s).unwrap_or(0.0);
                    sb.total_cmp(&sa)
                });
            }
        }
        let t = self.t;
        let two_sqrt_ab = 2.0 * (ACCEL * BRAKE).sqrt();
        self.acc.clear();
        self.acc.resize(self.cars.len(), 0.0);
        for (lane_list, slot) in self.occupancy.iter().zip(0..) {
            let edge = slot / 4;
            let Some(e) = edges.get(edge) else { continue };
            for (k, &ci) in lane_list.iter().enumerate() {
                let Some(car) = self.cars.get(ci) else {
                    continue;
                };
                // What is ahead: the car in front on this lane, else the
                // last car on the next street, else the stop line at a red.
                let mut gap = f32::MAX;
                let mut lead_v = car.v;
                if let Some(&li) = k.checked_sub(1).and_then(|j| lane_list.get(j)) {
                    if let Some(l) = self.cars.get(li) {
                        gap = l.s - l.len - car.s;
                        lead_v = l.v;
                    }
                } else if let Some(nx) = car.next {
                    let nl = lanes_of(city, nx);
                    let nslot = nx * 4 + usize::from(car.lane.min(nl - 1));
                    if let Some(&li) = self.occupancy.get(nslot).and_then(|v| v.last())
                        && let Some(l) = self.cars.get(li)
                    {
                        gap = e.len - car.s + l.s - l.len;
                        lead_v = l.v;
                    }
                }
                let to_end = e.len - car.s;
                let stop_needed = !green(city, edge, t) && to_end > 1.5;
                if stop_needed && to_end - 2.0 < gap {
                    gap = (to_end - 2.0).max(0.01);
                    lead_v = 0.0;
                }
                let v = car.v;
                let s_star = GAP0 + (v * HEADWAY + v * (v - lead_v) / two_sqrt_ab).max(0.0);
                let free = 1.0 - (v / car.v0.max(0.5)).powi(4);
                let inter = if gap < f32::MAX {
                    (s_star / gap.max(0.1)).powi(2)
                } else {
                    0.0
                };
                if let Some(a) = self.acc.get_mut(ci) {
                    *a = (ACCEL * (free - inter)).clamp(-9.0, ACCEL);
                }
            }
        }
        for i in 0..self.cars.len() {
            let a = self.acc.get(i).copied().unwrap_or(0.0);
            let Some(car) = self.cars.get(i).copied() else {
                continue;
            };
            let mut c = car;
            c.v = (c.v + a * dt).max(0.0);
            c.braking = a < -0.8 || c.v < 0.3;
            c.stuck = if c.v < 0.1 { c.stuck + dt } else { 0.0 };
            c.s += c.v * dt;
            let len = edges.get(c.edge).map(|e| e.len).unwrap_or(0.0);
            if c.stuck > 60.0 {
                // Stuck a minute (a knot no light will untie): it parks, and
                // another car sets off somewhere else.
                let edge = self.rng.below(edges.len());
                c = self.spawn_car(city, edge, i);
                c.s = 0.0;
            } else if c.s >= len {
                match c.next {
                    Some(nx) => {
                        c.s -= len;
                        c.edge = nx;
                        c.lane = c.lane.min(lanes_of(city, nx) - 1);
                        c.v0 = edges.get(nx).map(|e| e.speed).unwrap_or(10.0)
                            * (0.85 + 0.3 * self.rng.next());
                        c.next = self.choose_next(city, nx);
                    }
                    None => {
                        // A dead end: it parks, and another car starts somewhere.
                        let edge = self.rng.below(edges.len());
                        c = self.spawn_car(city, edge, i);
                    }
                }
            }
            let target = self.lateral(city, &c);
            c.lat += (target - c.lat) * (dt * 3.0).min(1.0);
            if let Some(slot) = self.cars.get_mut(i) {
                *slot = c;
            }
        }
        // Walkers.
        let wedges = &city.walk.edges;
        for i in 0..self.walkers.len() {
            let Some(mut w) = self.walkers.get(i).copied() else {
                continue;
            };
            w.s += w.v * dt;
            let len = wedges.get(w.edge).map(|e| e.len).unwrap_or(0.0);
            if w.s >= len {
                let Some(e) = wedges.get(w.edge) else {
                    continue;
                };
                w.s -= len;
                if let Some(node) = city.walk.nodes.get(e.to) {
                    let count = node
                        .out
                        .iter()
                        .filter(|&&o| wedges.get(o).is_some_and(|oe| oe.seg != e.seg))
                        .count();
                    w.edge = if count == 0 {
                        node.out.first().copied().unwrap_or(w.edge)
                    } else {
                        node.out
                            .iter()
                            .copied()
                            .filter(|&o| wedges.get(o).is_some_and(|oe| oe.seg != e.seg))
                            .nth(self.rng.below(count))
                            .unwrap_or(w.edge)
                    };
                }
            }
            if let Some(slot) = self.walkers.get_mut(i) {
                *slot = w;
            }
        }
        self.t += f64::from(dt);
    }

    /// Everything that moves, as instances to draw: cars, walkers, and the
    /// trains where they are at demo time `t`.
    pub fn instances(&self, city: &City, t: f64, out: &mut Vec<Instance>) {
        for c in &self.cars {
            let Some(e) = city.drive.edges.get(c.edge) else {
                continue;
            };
            let (p, d) = e.at(c.s - c.len * 0.5);
            let right = Vec3::new(-d.z, 0.0, d.x);
            let q = p + right * c.lat;
            out.push(Instance {
                pos: [q.x, q.y, q.z, d.z.atan2(d.x)],
                size: [c.len, c.width, c.height, c.kind],
                colour: [
                    c.colour[0],
                    c.colour[1],
                    c.colour[2],
                    if c.braking { 1.0 } else { 0.0 },
                ],
            });
        }
        for w in &self.walkers {
            let Some(e) = city.walk.edges.get(w.edge) else {
                continue;
            };
            let (p, d) = e.at(w.s);
            let right = Vec3::new(-d.z, 0.0, d.x);
            let off = if e.class >= 5 {
                0.7
            } else {
                e.width * 0.5 + 1.4
            };
            let q = p + right * w.side * off;
            out.push(Instance {
                pos: [q.x, q.y, q.z, d.z.atan2(d.x)],
                size: [0.35, 0.5, w.height, 2.0],
                colour: [w.colour[0], w.colour[1], w.colour[2], w.s],
            });
        }
        trains(city, t, out);
    }
}

/// How many cars and people a city's traffic has: at most one car in five
/// nine-metre slots of its lanes (denser than that is a jam).
pub fn census(city: &City) -> (usize, usize) {
    let spec = city.spec();
    let slots: usize = city
        .drive
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| usize::from(lanes_of(city, i)) * (e.len / 9.0).floor() as usize)
        .sum();
    let walkers = if city.walk.edges.is_empty() {
        0
    } else {
        spec.walkers
    };
    (spec.cars.min(slots / 5), walkers)
}

/// Trains run end to end along each rail route, both ways, about 80 s
/// apart; where they are is a function of the time alone.
fn trains(city: &City, t: f64, out: &mut Vec<Instance>) {
    let (cars, car_len, speed, colour): (usize, f32, f32, [f32; 3]) = match city.spec().key {
        "tokyo" => (10, 20.0, 15.0, [0.72, 0.75, 0.74]),
        "paris" => (5, 15.0, 11.0, [0.8, 0.8, 0.82]),
        "newyork" => (10, 18.0, 12.0, [0.6, 0.62, 0.65]),
        _ => (5, 17.0, 16.0, [0.7, 0.74, 0.8]),
    };
    for (ri, r) in city.routes.iter().enumerate() {
        let train_len = cars as f32 * car_len;
        let lap = r.len + train_len + 400.0;
        // A train every ~1.2 km of the line each way (at least one).
        let every = (lap / 1200.0).floor().max(1.0);
        for (k, dir) in [(0usize, 1.0f32), (1, -1.0)] {
            for n in 0..every as usize {
                let phase = (ri * 37 + k * 101) as f32 * 13.0 + n as f32 * lap / every;
                let head = ((t as f32 * speed + phase).rem_euclid(lap)) - 200.0;
                for c in 0..cars {
                    let s = head - c as f32 * car_len - car_len * 0.5;
                    if s < 0.0 || s > r.len {
                        continue;
                    }
                    let s = if dir > 0.0 { s } else { r.len - s };
                    let (p, d) = r.at(s);
                    let d = d * dir;
                    // Trains keep to the right-hand track of a pair.
                    let right = Vec3::new(-d.z, 0.0, d.x);
                    let q =
                        p + right * if city.spec().left_hand { -2.0 } else { 2.0 } + Vec3::Y * 0.1;
                    out.push(Instance {
                        pos: [q.x, q.y, q.z, d.z.atan2(d.x)],
                        size: [car_len - 0.8, 2.9, 3.7, 3.0],
                        colour: [
                            colour[0],
                            colour[1],
                            colour[2],
                            if r.tunnel { 2.0 } else { 0.0 },
                        ],
                    });
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;

    /// The real cities keep moving through the whole demo (needs the
    /// downloaded data: `cargo test --release -- --ignored`).
    #[test]
    #[ignore]
    fn real_cities_do_not_jam() {
        for i in 0..4 {
            let Ok(city) = crate::metropolis::osm::build(i) else {
                continue;
            };
            let mut sim = Sim::new(&city, 0.0);
            let speed = |sim: &Sim| {
                sim.cars.iter().map(|c| c.v).sum::<f32>() / sim.cars.len().max(1) as f32
            };
            let start = speed(&sim);
            for _ in 0..(240 * 30) {
                sim.advance(&city, 1.0 / 30.0);
            }
            let end = speed(&sim);
            println!(
                "{}: mean speed {start:.1} m/s at the start, {end:.1} m/s four minutes on",
                city.spec().key
            );
            assert!(
                end > start * 0.5,
                "{}: traffic slowed from {start} to {end}",
                city.spec().key
            );
        }
    }

    /// On a grid with traffic lights, cars keep moving, keep their distance
    /// in their lane, and wait at red lights.
    #[test]
    fn traffic_flows_and_stops_at_lights() {
        let city = crate::metropolis::osm::tests::grid_city();
        let mut sim = Sim::new(&city, 0.0);
        assert!(!sim.cars.is_empty());
        let mut moved = 0.0;
        let mut waiting_at_red = 0;
        for _ in 0..1800 {
            let before: Vec<f32> = sim.cars.iter().map(|c| c.s).collect();
            sim.advance(&city, 1.0 / 30.0);
            moved += sim
                .cars
                .iter()
                .zip(&before)
                .map(|(c, b)| if c.s >= *b { c.s - b } else { c.s })
                .sum::<f32>();
            waiting_at_red += sim
                .cars
                .iter()
                .filter(|c| {
                    c.v < 0.3
                        && !green(&city, c.edge, sim.t)
                        && city.drive.edges[c.edge].len - c.s < 30.0
                })
                .count();
        }
        let per_car = moved / sim.cars.len() as f32;
        assert!(
            per_car > 150.0,
            "each car drove {per_car} m in a minute (a jam drives about 40)"
        );
        assert!(waiting_at_red > 0, "someone waits at a red light");
        // Nobody sits inside the car in front.
        let mut overlaps = 0;
        for (i, a) in sim.cars.iter().enumerate() {
            for b in sim.cars.iter().skip(i + 1) {
                if a.edge == b.edge && a.lane == b.lane && (a.s - b.s).abs() < 2.0 {
                    overlaps += 1;
                }
            }
        }
        assert!(
            overlaps <= sim.cars.len() / 50,
            "{overlaps} cars inside another"
        );
    }
}
