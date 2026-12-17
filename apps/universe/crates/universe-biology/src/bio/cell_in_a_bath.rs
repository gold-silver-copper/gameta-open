use crate::kit;
use crate::units::*;
use crate::{Axis, Model, Observable, Param, Plot, Series, Stage, Tape, Trace, ink};

/// A cell in a bath: the membrane moves, water (the first kind) crosses it, the solute does not;
/// the cell swells or shrinks until the solute is as crowded on both sides.
#[derive(Clone)]
pub struct Cell {
    pub osm: crate::chem::osmosis::Osmosis,
    pub inside: usize,
    pub outside: usize,
    /// The cell's share of the box, a running mean over [`WINDOW`], and the gas's time when
    /// it was last filled.
    pub share: f64,
    pub filled_at: f64,
    pub trace: Tape,
    /// With osmosis taken away, which molecules are solute: all of them then cross the
    /// membrane as the water does.
    pub passes: Option<Vec<bool>>,
}

/// The share's running mean's window, ps.
const WINDOW: f64 = 60.;

/// The gas's own time, ps.
fn m_time(osm: &crate::chem::osmosis::Osmosis) -> f64 {
    osm.p.gas.m().time
}

pub const CELL_PARAMS: &[Param] = &[
    Param::new("solute in the cell", 10., 80., 60.).whole(),
    Param::new("solute in the bath", 10., 80., 20.).whole(),
];

impl Cell {
    pub fn new(seed: u64) -> Self {
        let mut osm = crate::chem::osmosis::Osmosis::new(seed);
        osm.p.gas.mm().membrane_mass = Some(600.);
        let mut c = Self {
            osm,
            inside: 60,
            outside: 20,
            share: 0.5,
            filled_at: 0.,
            trace: Tape::new(600),
            passes: None,
        };
        c.fill();
        c
    }
    /// The membrane back in the middle; solute on each side, the rest water.
    pub fn fill(&mut self) {
        let m = self.osm.p.gas.mm();
        m.membrane = Some(4.);
        m.membrane_v = 0.;
        let r = m.radius;
        let (mut left, mut right) = (0, 0);
        for b in &mut m.balls {
            b.kind = if b.p[0] < 4. - r && left < self.inside {
                left += 1;
                1
            } else if b.p[0] > 4. + r && right < self.outside {
                right += 1;
                1
            } else {
                0
            };
        }
        self.share = self.measured();
        self.filled_at = m_time(&self.osm);
        self.trace.clear();
        if self.passes.is_some() {
            self.let_through();
        }
    }
    /// The membrane lets the solute through: each solute molecule is marked and moves as
    /// water does (the two kinds have one mass).
    pub fn let_through(&mut self) {
        let m = self.osm.p.gas.mm();
        self.passes = Some(m.balls.iter().map(|b| b.kind == 1).collect());
        for b in &mut m.balls {
            b.kind = 0;
        }
    }
    /// Whether the `i`th molecule is solute.
    pub fn is_solute(&self, i: usize) -> bool {
        match &self.passes {
            Some(mask) => mask.get(i).copied().unwrap_or(false),
            None => self.osm.p.gas.m().balls.get(i).is_some_and(|b| b.kind == 1),
        }
    }
    /// The solute left of `x` and in all.
    pub fn solute_left_of(&self, x: f64) -> (usize, usize) {
        let m = self.osm.p.gas.m();
        let (mut left, mut all) = (0, 0);
        for (i, b) in m.balls.iter().enumerate() {
            if self.is_solute(i) {
                all += 1;
                left += usize::from(b.p[0] < x);
            }
        }
        (left, all)
    }
    /// The share of the solute set in the cell: where the law puts the cell when the solute
    /// cannot cross.
    pub fn set_share(&self) -> f64 {
        self.inside as f64 / (self.inside + self.outside).max(1) as f64
    }
    /// The cell's share of the box: from the near wall to the membrane.
    pub fn measured(&self) -> f64 {
        let m = self.osm.p.gas.m();
        let x = m.membrane.unwrap_or(4.);
        (x - m.radius) / (m.size[0] - 2. * m.radius)
    }
    /// Equal crowding on both sides: the cell's share is its share of the solute.
    pub fn law(&self) -> f64 {
        let m = self.osm.p.gas.m();
        let (left, all) = self.solute_left_of(m.membrane.unwrap_or(4.));
        left as f64 / all.max(1) as f64
    }
    /// The share's thermal spread: with the solute as crowded on both sides, the membrane's
    /// place between two ideal gases of n_in and n_out is Beta(n_in + 1, n_out + 1), whose
    /// standard deviation is √(s (1 − s) / (n + 3)).
    pub fn spread(&self) -> f64 {
        let s = self.set_share();
        let n = (self.inside + self.outside) as f64;
        (s * (1. - s) / (n + 3.)).sqrt()
    }
    pub fn advance(&mut self, ps: crate::Dt) {
        self.osm.p.gas.advance(ps);
        let k = (-ps.s() / WINDOW).exp();
        self.share = self.share * k + self.measured() * (1. - k);
        let t = self.osm.p.gas.m().time;
        self.trace.push_timed([t, self.share]);
    }
}

impl Model for Cell {
    fn set(&mut self, values: &[f64]) {
        let [i, o] = crate::kit::read(values, CELL_PARAMS).map(|v: f64| v as usize);
        if (i, o) != (self.inside, self.outside) {
            (self.inside, self.outside) = (i, o);
            self.fill();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index != 0 || on == self.passes.is_none() {
            return;
        }
        if on {
            self.passes = None;
            self.fill();
        } else {
            self.let_through();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        self.advance(dt.at_most(0.1) * 12.);
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            // The share's running mean starts from the half it was filled at: it is read once
            // it has forgotten that start (2.5 of its windows, e^−2.5 of the gap left).
            Observable::new("the cell's share of the box", self.share)
                .against(self.set_share())
                .spread(self.spread())
                .waiting_if(m_time(&self.osm) - self.filled_at < 2.5 * WINDOW),
            Observable::new("solute in the cell", self.solute().0),
            Observable::new("membrane at", self.osm.p.gas.m().membrane.unwrap_or(4.))
                .of::<Nanometre>(),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let m = self.osm.p.gas.m();
        let x = m.membrane.unwrap_or(4.);
        // The cell: everything left of the membrane, tinted.
        let (a, _) = m.project([0., 0., 0.], 0.105);
        let (b, _) = m.project([x, m.size[1], 0.], 0.105);
        stage.rect([a[0], a[1]], [b[0], b[1]], 0.01, ink::WARM, 0.12, 0.);
        m.draw_box(stage, 0.105, |b, _| {
            let i = m.balls.iter().position(|o| std::ptr::eq(o, b));
            if i.is_some_and(|i| self.is_solute(i)) {
                ink::WARM
            } else {
                ink::COOL
            }
        });
        kit::note(
            stage,
            "left of the gold membrane: the cell; orange: solute; blue: water",
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |p| p[0]);
        let t1 = self.osm.p.gas.m().time.max(t0 + 1.);
        Plot {
            x: Axis::new("time", t0, t1).of::<crate::units::Picosecond>(),
            y: Axis::new("the cell's share of the box", 0., 1.),
            series: vec![
                Series::measured("measured", Trace::Line, pts, ink::WARM),
                Series::theory(
                    "its share of the solute",
                    Trace::Level,
                    vec![[t0, self.law()]],
                ),
            ],
        }
    }
    fn poke(&mut self) {
        self.fill();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.63, 0.5])]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("osmosis", &self.osm)]
    }
    /// A red blood cell in its bath, in three dimensions: its volume is the cell's share of the
    /// box over its share as it was put in the bath, and the solute
    /// inside and out is as crowded as the model's counts over each side's share. `D(0)` the
    /// volume ratio, `D(1)` and `D(2)` the share of places filled inside and out.
    fn solid(&self) -> Option<crate::solid::Solid> {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "blood_cell",
            View {
                at: [0., -0.1, 0.],
                distance: 4.2,
                yaw: 0.6,
                pitch: 0.4,
            },
        );
        let share = self.share.clamp(0.02, 0.98);
        let (inside, outside) = self.solute();
        let ratio = share / self.start_share();
        s.put(0, ratio as f32);
        s.put(1, (inside / share * PLACE_PER_SOLUTE) as f32);
        s.put(2, (outside / (1. - share) * PLACE_PER_SOLUTE) as f32);
        s.key(&[
            (
                format!(
                    "volume {ratio} of its volume at the start",
                    ratio = crate::short(ratio)
                ),
                ink::HOT,
            ),
            (
                format!("solute in the cell {inside}", inside = crate::short(inside)),
                ink::COOL,
            ),
            (
                format!(
                    "solute in the bath {outside}",
                    outside = crate::short(outside)
                ),
                ink::COOL,
            ),
        ]);
        s.spots = vec![Some([0.6, 0.1, 0.6])];
        Some(s)
    }
    crate::inside!(osm);
}

/// The share of the scene's places one solute molecule a unit share of the box fills.
pub const PLACE_PER_SOLUTE: f64 = 0.0006;

impl Cell {
    /// The solute in the cell and in the bath now, counted from the model.
    pub fn solute(&self) -> (f64, f64) {
        let m = self.osm.p.gas.m();
        let (left, all) = self.solute_left_of(m.membrane.unwrap_or(4.));
        (left as f64, (all - left) as f64)
    }
    /// The cell's share of the box as it was put in the bath, the membrane in the middle.
    pub fn start_share(&self) -> f64 {
        let m = self.osm.p.gas.m();
        (4. - m.radius) / (m.size[0] - 2. * m.radius)
    }
}

pub const CELL: crate::Lens = crate::Lens {
    scale: Some(-6),
    built_from: &["osmosis"],
    params: CELL_PARAMS,
    // Judged once the membrane has had time to move to where the solute balances.
    switches: &[crate::Switch::part(
        "the membrane holding the solute back",
        "osmosis",
        &["the cell's share of the box"],
    )
    .after(60.)],
    poke: Some("Back to the middle"),
    ..crate::Lens::new(
        "cell-in-a-bath",
        "A cell in a bath swells or shrinks",
        crate::Level::Biology,
        "2A",
        |seed| Box::new(Cell::new(seed)),
    )
};

#[cfg(test)]
mod cell_tests {
    use super::*;

    #[test]
    fn the_scene_swells_as_the_model_does_and_crowds_the_solute_as_counted() {
        let mut c = Cell::new(5);
        c.set(&[60., 20.]);
        for _ in 0..30 {
            c.advance(crate::dt!(20.));
            let s = c.solid().unwrap();
            let d = |i: usize| f64::from(s.data.get(i).copied().unwrap_or(-1.));
            let (inside, outside) = c.solute();
            let share = c.share.clamp(0.02, 0.98);
            assert!((d(0) - share / c.start_share()).abs() < 1e-4);
            assert!((d(1) / d(2) - inside / share / (outside / (1. - share))).abs() < 1e-3);
        }
        // In a bath with less solute than it holds, it has swollen.
        let s = c.solid().unwrap();
        assert!(s.data.first().copied().unwrap_or(0.) > 1.2);
    }

    #[test]
    fn a_membrane_the_solute_crosses_leaves_the_cell_where_it_was() {
        let mut c = Cell::new(4);
        c.set(&[60., 20.]);
        c.switch(0, false);
        c.advance(crate::dt!(600.));
        // Every solute molecule is still one, wherever it went, and the cell kept its size.
        assert_eq!(c.solute_left_of(1e9).1, 80);
        assert!((c.measured() - c.start_share()).abs() < 1e-9);
        c.switch(0, true);
        assert_eq!(
            c.solute_left_of(c.osm.p.gas.m().membrane.unwrap_or(4.)).0,
            60
        );
    }

    #[test]
    fn the_cell_settles_where_the_solute_is_as_crowded_on_both_sides() {
        for (i, o) in [(60, 20), (20, 60)] {
            let mut c = Cell::new(3);
            c.set(&[i as f64, o as f64]);
            c.advance(crate::dt!(600.));
            let mut share = 0.;
            for _ in 0..40 {
                c.advance(crate::dt!(10.));
                share += c.measured() / 40.;
            }
            assert!(
                (share - c.law()).abs() < 0.1,
                "{i} {o}: {share} {}",
                c.law()
            );
        }
    }
}
