//! Names the techniques the player flies, from the trajectory alone. Nothing
//! here makes a move happen: a stoop is called a stoop because the wings were
//! tucked and the bird fell fast, and the numbers it reports (height spent,
//! speed won, the pull-out's load) are what the flight model did.

use crate::flight::Bird;
use seed::num::wrap_angle;
use std::collections::VecDeque;

#[derive(Clone, Copy, Default)]
struct Sample {
    t: f32,
    heading: f32,
    y: f32,
    speed: f32,
    bank: f32,
}

#[derive(Default)]
pub struct Moves {
    t: f32,
    sample_in: f32,
    history: VecDeque<Sample>,
    stoop: Option<(f32, f32)>,
    pullout: Option<(f32, f32, f32)>,
    zoom: Option<(f32, f32)>,
    soaring: f32,
    soar_from: f32,
    thermal_time: f32,
    break_cool: f32,
    pub stoops: u32,
    pub wingovers: u32,
    pub thermals: u32,
    pub ridges: u32,
    pub breaks: u32,
    pub zooms: u32,
    /// The best stoop: top speed, m/s.
    pub best_stoop: f32,
}

impl Moves {
    /// A teleport is not a flight: forgets every move in progress and the
    /// flight path, keeps the totals.
    pub fn interrupt(&mut self) {
        self.history.clear();
        self.stoop = None;
        self.pullout = None;
        self.zoom = None;
        self.soaring = 0.0;
        self.thermal_time = 0.0;
    }

    /// Watches one tick; returns the name and numbers of a move just finished.
    pub fn watch(&mut self, b: &Bird, dt: f32) -> Option<String> {
        self.t += dt;
        if b.grip.is_some() || b.perched {
            // A talon lock is a fall, not a stoop.
            self.interrupt();
            return None;
        }
        self.break_cool = (self.break_cool - dt).max(0.0);
        let v = b.tele.airspeed;
        let vy = b.vel.y;
        let mut said = None;

        // Stoop: tucked and falling fast. Then the pull-out, to level.
        if self.stoop.is_none() && self.pullout.is_none() && b.tuck > 0.6 && vy < -15.0 {
            self.stoop = Some((b.pos.y, v));
        }
        if let Some((top_y, top_v)) = self.stoop {
            let top_v = top_v.max(v);
            self.stoop = Some((top_y, top_v));
            if b.tuck < 0.3 || vy > -5.0 {
                self.stoop = None;
                self.pullout = Some((top_y, top_v, 0.0));
            }
        }
        if let Some((top_y, top_v, g)) = self.pullout {
            let g = g.max(b.tele.load);
            self.pullout = Some((top_y, top_v, g));
            if vy > -1.0 {
                self.pullout = None;
                if top_v > 30.0 && top_y > b.pos.y {
                    self.stoops += 1;
                    self.best_stoop = self.best_stoop.max(top_v);
                    said = Some(format!(
                        "STOOP {:.0} M/S ({:.0} KM/H), {:.0} M SPENT, PULL-OUT {:.1} G",
                        top_v,
                        top_v * 3.6,
                        top_y - b.pos.y,
                        g
                    ));
                }
            }
        }

        // Zoom: fast, then climbing hard on the speed.
        if self.zoom.is_none() && v > 26.0 && vy > 8.0 {
            self.zoom = Some((b.pos.y, v));
        }
        if let Some((y0, v0)) = self.zoom
            && vy < 1.0
        {
            self.zoom = None;
            let gain = b.pos.y - y0;
            if gain > 15.0 {
                self.zooms += 1;
                said = said.or(Some(format!("ZOOM +{gain:.0} M FROM {v0:.0} M/S")));
            }
        }

        // A hard break.
        if self.break_cool <= 0.0
            && b.tele.load > b.sp.g_cap * 0.8
            && b.tele.bank.abs() > 1.0
            && b.vel.y.abs() < v * 0.5
        {
            self.break_cool = 5.0;
            self.breaks += 1;
            said = said.or(Some(format!("BREAK {:.1} G", b.tele.load)));
        }

        // Soaring: climbing without flapping.
        let climbing = vy > 0.3 && b.flap < 0.05;
        if climbing {
            if self.soaring == 0.0 {
                self.soar_from = b.pos.y;
                self.thermal_time = 0.0;
            }
            self.soaring += dt;
            // Named from where the lift actually came from.
            if b.tele.thermal > 0.25 {
                self.thermal_time += dt;
            }
        } else if vy < -0.5 || b.flap > 0.05 {
            self.soaring = 0.0;
        }
        if self.soaring > 15.0 && self.soaring - dt <= 15.0 {
            let gain = b.pos.y - self.soar_from;
            let rate = gain / self.soaring;
            if self.thermal_time > self.soaring * 0.5 {
                self.thermals += 1;
                said = said.or(Some(format!("THERMALLING +{gain:.0} M AT {rate:.1} M/S")));
            } else {
                self.ridges += 1;
                said = said.or(Some(format!("RIDGE SOARING +{gain:.0} M AT {rate:.1} M/S")));
            }
        }

        // Wingover: a banked, climbing reversal that trades speed for height
        // and takes it back.
        self.sample_in -= dt;
        if self.sample_in <= 0.0 {
            self.sample_in = 0.1;
            let now = Sample {
                t: self.t,
                heading: b.heading(),
                y: b.pos.y,
                speed: v,
                bank: b.tele.bank,
            };
            self.history.push_back(now);
            while self.history.front().is_some_and(|s| self.t - s.t > 10.0) {
                self.history.pop_front();
            }
            if let Some(found) = self.wingover(now) {
                self.wingovers += 1;
                self.history.clear();
                said = said.or(Some(found));
            }
        }
        said
    }

    fn wingover(&self, now: Sample) -> Option<String> {
        let mut top = f32::MIN;
        let mut slow = f32::MAX;
        let mut steep = 0.0f32;
        for s in self.history.iter().rev() {
            top = top.max(s.y);
            slow = slow.min(s.speed);
            steep = steep.max(s.bank.abs());
            let turned = wrap_angle(now.heading - s.heading).abs();
            if turned > 2.6
                && top - s.y > 12.0
                && now.y < top - 4.0
                && slow < 0.72 * s.speed
                && steep > 0.8
            {
                return Some(format!(
                    "WINGOVER +{:.0} M, {:.0} TO {:.0} M/S AND BACK",
                    top - s.y,
                    s.speed,
                    slow
                ));
            }
        }
        None
    }
}
