//! The step's stage for what the matter does beyond moving: heat, air,
//! liquids, fire and load. It runs after the bodies are placed, and it is
//! free when idle: with nothing hot, wet, burning, airborne or loaded it is
//! a check of its counters (`Busy`), and its work (`MatterWork`) is all
//! zero.

use std::time::Duration;

use crate::{Key, Physics};

/// One system's work in a step: its time, the items it went through, and
/// how many times it ran.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SystemWork {
    pub time: Duration,
    pub items: usize,
    pub calls: usize,
}

/// The matter stage's work in a step, by system: heat, air, liquids, fire,
/// load, and the edit hub (what the systems booked of the voxels edited).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MatterWork {
    pub heat: SystemWork,
    pub air: SystemWork,
    pub liquids: SystemWork,
    pub fire: SystemWork,
    pub load: SystemWork,
    pub hub: SystemWork,
}

impl MatterWork {
    /// Each system, named, in a fixed order.
    pub fn systems(&self) -> [(&'static str, SystemWork); 6] {
        [
            ("heat", self.heat),
            ("air", self.air),
            ("liquids", self.liquids),
            ("fire", self.fire),
            ("load", self.load),
            ("hub", self.hub),
        ]
    }

    /// Its times (µs), items and calls, named, in a fixed order (for
    /// `Work::counts`).
    pub fn counts(&self) -> Vec<(&'static str, f64)> {
        const NAMES: [[&str; 3]; 6] = [
            ["heat µs", "heat items", "heat calls"],
            ["air µs", "air items", "air calls"],
            ["liquids µs", "liquids items", "liquids calls"],
            ["fire µs", "fire items", "fire calls"],
            ["load µs", "load items", "load calls"],
            ["hub µs", "hub items", "hub calls"],
        ];
        let mut out = Vec::new();
        for ([t, i, c], (_, w)) in NAMES.iter().zip(self.systems()) {
            out.push((*t, w.time.as_secs_f64() * 1e6));
            out.push((*i, w.items as f64));
            out.push((*c, w.calls as f64));
        }
        out
    }

    /// Whether every system did nothing.
    pub fn is_idle(&self) -> bool {
        *self == MatterWork::default()
    }
}

/// What gives the matter stage work, counted as the systems keep it: hot
/// bricks, awake film cells, drops, burning states, hot-layer cells, dirty
/// load components, heat handed in and not yet booked, and liquid voxels
/// on the still matter or a static body (to be laid as films). All zero:
/// the stage does nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Busy {
    pub(crate) hot_bricks: usize,
    pub(crate) awake_films: usize,
    pub(crate) drops: usize,
    pub(crate) burning: usize,
    pub(crate) layer_cells: usize,
    pub(crate) dirty_loads: usize,
    pub(crate) heat_in: usize,
    pub(crate) still_liquid: usize,
    /// Voxels held at a temperature (`Physics::set_temperature`).
    pub(crate) holds: usize,
}

impl Busy {
    fn is_idle(&self) -> bool {
        *self == Busy::default()
    }
}

/// How often each system ticks, and what bounds its work in a step: the
/// heat every `heat_every` steps (its tick spread over them), the hot
/// layer every `air_every`, the films every `films_every`; the load
/// solve's work a step (`load_work`, cell updates), its cells (`bear_cells`
/// voxels a side; 0: the fewest making at least 0.5 m), the layers a
/// gap knocks out of a column (`gap_layers`).
/// The load's part every `load_every` steps (1: each), over their time.
/// The most drops flying (`drops`): past it a new drop joins one near it,
/// a spill poured in fewer, bigger drops. (What bounds the bodies' work is
/// the physics's own: `voxphys::Rates`.)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rates {
    pub heat_every: u32,
    pub air_every: u32,
    pub films_every: u32,
    pub load_work: u32,
    pub bear_cells: u8,
    pub gap_layers: u8,
    pub drops: u32,
    pub load_every: u32,
    /// A body of at least this mass (kg) stopped hard has its matter read
    /// by the load solve that step, what it landed on holding it, and what
    /// gives breaks it up (0: bodies stay rigid, the default).
    pub landing_kg: u32,
    /// A plate along a far stiffer girder at its height is read its share
    /// of the girder's moment, not all of it (off, the default: every link
    /// is read the moment of what it hangs from). It is the better reading
    /// of a deck on girders; off, floors beside stiff frames are over-read,
    /// and a burning tower goes by that (`docs/engine.md`).
    pub plates_share: bool,
}

impl Default for Rates {
    fn default() -> Self {
        Self {
            heat_every: 12,
            air_every: 4,
            films_every: 2,
            load_work: 1_500_000,
            bear_cells: 0,
            gap_layers: 1,
            drops: crate::liquid::DROPS,
            load_every: 1,
            landing_kg: 0,
            plates_share: false,
        }
    }
}

impl<K: Key> Physics<K> {
    /// Sets how often the systems tick (`Rates`). A heat tick already
    /// begun ends as it was cut.
    pub fn set_system_rates(&mut self, rates: Rates) {
        self.rates = rates;
    }

    /// How often the systems tick.
    pub fn system_rates(&self) -> Rates {
        self.rates
    }

    /// What the matter stage did in the last step, by system.
    pub fn matter_work(&self) -> MatterWork {
        self.work
    }

    /// The matter stage of a step of `dt` (s): what this step handed the
    /// heat (crush heat, stripped coats), then each system with work.
    /// Gives its work.
    pub(crate) fn matter_step(&mut self, dt: f32) -> MatterWork {
        self.barriers_step();
        self.heat_inputs();
        self.busy.heat_in = self.heat.pending_len();
        self.busy.dirty_loads = self.load.busy() + self.load_pressed();
        (
            self.busy.awake_films,
            self.busy.drops,
            self.busy.still_liquid,
        ) = self.liquid_busy();
        self.busy.layer_cells = self.air_busy();
        self.busy.burning = self.fire_busy();
        if self.busy.is_idle() {
            return MatterWork::default();
        }
        let b = self.busy;
        let hot = b.hot_bricks + b.heat_in + b.holds + b.burning > 0 || self.layer.active();
        let (time, items) = (self.fire.time, self.fire.items);
        // (The fire runs inside the heat's swaps, the films' heat and the
        // air's tick: its time there is its own.)
        let own = |p: &Self, from: std::time::Duration| p.fire.time.saturating_sub(from);
        let mut heat = if hot {
            self.heat_step(dt)
        } else {
            SystemWork::default()
        };
        heat.time = heat.time.saturating_sub(own(self, time));
        if !self.fire.due.is_empty() {
            self.fire_gave();
        }
        let wet = b.awake_films + b.drops + b.still_liquid + self.fire.lit_films > 0;
        let before = self.fire.time;
        let mut liquids = if wet {
            self.liquid_step(dt)
        } else {
            SystemWork::default()
        };
        liquids.time = liquids.time.saturating_sub(own(self, before));
        let before = self.fire.time;
        let mut air = if b.layer_cells > 0 {
            self.air_step(dt)
        } else {
            SystemWork::default()
        };
        air.time = air.time.saturating_sub(own(self, before));
        let fire = SystemWork {
            time: own(self, time),
            items: self.fire.items.saturating_sub(items),
            calls: usize::from(self.fire.time > time),
        };
        let started = std::time::Instant::now();
        let swaps = self.heat.swaps;
        if self.load.heated(swaps) {
            self.load_heated(swaps);
        }
        let read = started.elapsed();
        self.busy.dirty_loads = self.load.busy() + self.load_pressed();
        // (Every `load_every` steps, over their time: what pressed on the
        // still matter in the steps between is not read.)
        self.load.waited = if self.busy.dirty_loads > 0 {
            self.load.waited + 1
        } else {
            0
        };
        let due = self.load.waited >= self.rates.load_every.max(1);
        let mut load = if self.busy.dirty_loads > 0 && due {
            let over = dt * self.load.waited as f32;
            self.load.waited = 0;
            self.load_step(over)
        } else {
            SystemWork::default()
        };
        self.load_landings(dt);
        load.time += read;
        MatterWork {
            heat,
            air,
            liquids,
            fire,
            load,
            ..MatterWork::default()
        }
    }
}
