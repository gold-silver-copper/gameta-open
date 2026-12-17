use crate::Switch;
use crate::math::Coin;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Tape, Trace,
    ink, value,
};

/// A town of two kinds on a grid: anyone with too few neighbours of its own kind moves to
/// an empty place. Mild wishes sort the whole town.
#[derive(Clone)]
pub struct Sorting {
    /// The kinds are dealt by this coin.
    pub deal: Coin,
    pub wish: f64,
    pub moving: bool,
    /// 0 empty, 1 and 2 the two kinds.
    pub cells: Vec<u8>,
    pub moves: u64,
    /// People looked at since the last move.
    pub still: u64,
    pub history: Tape,
    pub frames: f64,
    pub dice: Dice,
    /// The part of a look owed to the next frame.
    clock: crate::Carry,
}

pub const SORT_PARAMS: &[Param] = &[Param::new(
    "wants this share of neighbours its own kind",
    0.1,
    0.7,
    0.35,
)];
pub const BLOCK: usize = 22;

impl Sorting {
    pub fn new(seed: u64) -> Self {
        let mut s = Self {
            deal: Coin::new(seed),
            wish: 0.35,
            moving: true,
            cells: Vec::new(),
            moves: 0,
            still: 0,
            history: Tape::new(600),
            frames: 0.,
            dice: Dice::new(seed ^ 17),
            clock: crate::Carry::default(),
        };
        s.fresh();
        s
    }
    pub fn fresh(&mut self) {
        self.clock = crate::Carry::default();
        self.cells = (0..BLOCK * BLOCK)
            .map(|_| {
                if self.dice.chance(0.12) {
                    0
                } else if self.deal.flip() {
                    1
                } else {
                    2
                }
            })
            .collect();
        self.moves = 0;
        self.still = 0;
        self.frames = 0.;
        self.history.clear();
    }
    /// The neighbours of a place that are of its own kind, and all its neighbours.
    pub fn around(&self, i: usize) -> (u32, u32) {
        let kind = self.cells.get(i).copied().unwrap_or(0);
        let (x, y) = ((i % BLOCK) as i32, (i / BLOCK) as i32);
        let (mut same, mut all) = (0, 0);
        for (dx, dy) in [
            (-1, -1),
            (0, -1),
            (1, -1),
            (-1, 0),
            (1, 0),
            (-1, 1),
            (0, 1),
            (1, 1),
        ] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= BLOCK as i32 || ny >= BLOCK as i32 {
                continue;
            }
            match self.cells.get(nx as usize + ny as usize * BLOCK).copied() {
                Some(0) | None => {}
                Some(k) => {
                    all += 1;
                    same += u32::from(k == kind);
                }
            }
        }
        (same, all)
    }
    /// The mean share of a person's neighbours that are of its own kind.
    pub fn alike(&self) -> f64 {
        let (mut sum, mut n) = (0., 0.);
        for (i, k) in self.cells.iter().enumerate() {
            if *k == 0 {
                continue;
            }
            let (same, all) = self.around(i);
            if all > 0 {
                sum += f64::from(same) / f64::from(all);
                n += 1.;
            }
        }
        if n > 0. { sum / n } else { 0. }
    }
    /// The share of people with as many neighbours of their own kind as they want (or none
    /// at all): those who would not move.
    pub fn content(&self) -> f64 {
        let (mut yes, mut n) = (0., 0.);
        for (i, k) in self.cells.iter().enumerate() {
            if *k == 0 {
                continue;
            }
            let (same, all) = self.around(i);
            n += 1.;
            if all == 0 || f64::from(same) / f64::from(all) >= self.wish {
                yes += 1.;
            }
        }
        if n > 0. { yes / n } else { 1. }
    }
    /// One person looked at: if too few neighbours are its own kind, it moves to an empty place.
    pub fn once(&mut self) {
        let i = self.dice.below(BLOCK * BLOCK);
        self.still += 1;
        let kind = self.cells.get(i).copied().unwrap_or(0);
        if kind == 0 || !self.moving {
            return;
        }
        let (same, all) = self.around(i);
        if all == 0 || f64::from(same) / f64::from(all) >= self.wish {
            return;
        }
        let empty: Vec<usize> = self
            .cells
            .iter()
            .enumerate()
            .filter(|(_, k)| **k == 0)
            .map(|(j, _)| j)
            .collect();
        if empty.is_empty() {
            return;
        }
        // Two empty places come to mind; a coin picks between them.
        let (a, b) = (self.dice.below(empty.len()), self.dice.below(empty.len()));
        let pick = if self.deal.flip() { a } else { b };
        let to = empty.get(pick).copied().unwrap_or(i);
        self.cells.swap(i, to);
        self.moves += 1;
        self.still = 0;
    }
}

impl Model for Sorting {
    fn set(&mut self, values: &[f64]) {
        let w = value(values, SORT_PARAMS, 0);
        if w != self.wish {
            self.wish = w;
            self.fresh();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.moving {
            self.moving = on;
            self.fresh();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // A frame with no move of the town's clock keeps nothing more.
        let moves = crate::kit::trials(&mut self.clock, dt, crate::rate!(1500.));
        if moves == 0 {
            return;
        }
        for _ in 0..moves {
            self.once();
        }
        self.frames += 1.;
        self.history.push([self.frames, self.alike()]);
    }
    fn observables(&self) -> Vec<Observable> {
        vec![
            Observable::new("neighbours of one's own kind", self.alike()).word("share"),
            Observable::new("each wanted at least", self.wish).word("share"),
            // Schelling: moving whenever unhappy, the town settles where no one wants to move.
            // Settled once no one has moved while as many were looked at as there are places.
            Observable::new("content with their neighbours", self.content())
                .word("share")
                .against(1.)
                .waiting_if(self.still < (BLOCK * BLOCK) as u64),
            Observable::new("a mixed town would show", 0.5).word("share"),
            Observable::new("moves so far", self.moves as f64),
        ]
    }
    fn draw(&self, stage: &mut Stage) {
        let cell = 0.036f32;
        let (x0, y0) = (0.8 - cell * BLOCK as f32 / 2., 0.12);
        for (i, k) in self.cells.iter().enumerate() {
            if *k == 0 {
                continue;
            }
            let (x, y) = ((i % BLOCK) as f32, (i / BLOCK) as f32);
            stage.rect(
                [x0 + x * cell + 0.002, y0 + y * cell + 0.002],
                [x0 + (x + 1.) * cell - 0.002, y0 + (y + 1.) * cell - 0.002],
                0.006,
                if *k == 1 { ink::GOLD } else { ink::COOL },
                0.9,
                0.2,
            );
        }
        stage.tag(
            [0.1, 0.07],
            format!(
                "{} % of neighbours are one's own kind",
                crate::short(self.alike() * 100.)
            ),
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let pts = self.history.to_vec();
        let (t0, t1) = (
            pts.first().map_or(0., |p| p[0]),
            pts.last().map_or(1., |p| p[0]).max(1.),
        );
        Plot {
            x: Axis::new("time", t0, t1.max(t0 + 1.)).word("frames"),
            y: Axis::new("neighbours of one's own kind", 0., 1.).word("share"),
            series: vec![
                Series::measured("the town", Trace::Line, pts, ink::GOLD),
                Series::theory("each one's wish", Trace::Level, vec![[0., self.wish]]),
                Series::theory("a mixed town", Trace::Level, vec![[0., 0.5]]),
            ],
        }
    }
    fn poke(&mut self) {
        self.fresh();
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("coin", &self.deal)]
    }
    /// The town in three dimensions: every place a plot, empty or a house roofed in its
    /// household's colour, the one who wants to move out in the street.
    fn solid(&self) -> Option<crate::solid::Solid> {
        let plots: Vec<u8> = (0..self.cells.len())
            .map(|i| {
                let k = self.cells.get(i).copied().unwrap_or(0);
                if self.unhappy(i) { k + 2 } else { k }
            })
            .collect();
        let mut s = crate::socio::town::households(BLOCK, &plots);
        let wanting = plots.iter().filter(|k| **k > 2).count();
        let alike = crate::short(self.alike() * 100.);
        s.key(&[
            (format!("{alike} % of neighbours one's own kind"), ink::INK),
            (format!("{wanting} want to move"), ink::MUTED),
            (format!("{} moves so far", self.moves), ink::MUTED),
        ]);
        s.spots = vec![Some([0., 0.3, 0.])];
        Some(s)
    }
}

impl Sorting {
    /// Whether the household at `i` has too few neighbours of its own kind (and so moves when
    /// it is looked at).
    pub fn unhappy(&self, i: usize) -> bool {
        let (same, all) = self.around(i);
        self.cells.get(i).is_some_and(|k| *k > 0)
            && all > 0
            && f64::from(same) / f64::from(all) < self.wish
    }
}

pub const SORTING: Lens = Lens {
    scale: Some(3),
    built_from: &["coin"],
    params: SORT_PARAMS,
    switches: &[Switch::term(
        "moving when unhappy",
        &["content with their neighbours"],
    )],
    poke: Some("Mix the town"),
    ..Lens::new(
        "sorting",
        "A town sorts itself",
        Level::Sociology,
        "10A",
        |seed| Box::new(Sorting::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A second of a screen of any frame rate runs 1,500 people looked at, to one.
    #[test]
    fn a_fast_screen_looks_at_as_many_people_as_a_slow_one() {
        for hz in [60_u32, 144, 165] {
            let mut m = Sorting::new(1);
            m.moving = false;
            let before = m.still as f64;
            for _ in 0..hz {
                m.step(crate::Dt::new(1. / f64::from(hz)).unwrap());
            }
            let ran = m.still as f64 - before;
            assert!((ran - 1500.).abs() <= 1., "{hz} Hz: {ran}");
        }
    }
    #[test]
    fn mild_wishes_sort_a_town_far_past_what_anyone_asked() {
        let mut s = Sorting::new(8);
        let mixed = s.alike();
        assert!((mixed - 0.5).abs() < 0.05, "{mixed}");
        for _ in 0..60_000 {
            s.once();
        }
        assert!(s.alike() > s.wish + 0.25, "{}", s.alike());
        let mut still = Sorting::new(8);
        still.switch(0, false);
        for _ in 0..60_000 {
            still.once();
        }
        assert!((still.alike() - 0.5).abs() < 0.05);
    }

    #[test]
    fn the_town_shows_each_plot_as_the_model_holds_it() {
        let mut s = Sorting::new(3);
        for round in 0..30 {
            s.step(crate::dt!(0.1));
            let solid = s.solid().unwrap();
            let shown = crate::socio::town::shown(&solid);
            assert_eq!(shown.len(), BLOCK * BLOCK);
            for (i, (v, k)) in shown.iter().zip(&s.cells).enumerate() {
                let kind = if *v > 2. { *v - 2. } else { *v };
                assert_eq!(kind, f32::from(*k), "plot {i}");
                assert_eq!(*v > 2., s.unhappy(i), "plot {i}");
            }
            // Sorting leaves fewer wanting to move.
            if round == 29 {
                let wanting = shown.iter().filter(|v| **v > 2.).count();
                assert!(wanting < BLOCK * BLOCK / 10, "{wanting}");
            }
        }
    }
}
