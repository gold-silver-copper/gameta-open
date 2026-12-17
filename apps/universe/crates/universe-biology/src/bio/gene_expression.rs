//! A gene read in two dozen cells: now and then the gene is transcribed into an mRNA,
//! each mRNA is translated into protein now and then for as long as it lasts, and mRNA
//! and protein each break down as a first-order reaction. The counts settle where making
//! and breaking down balance.

use crate::chem::first_order::{Clock, FirstOrder};
use crate::math::Decays;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Tape,
    Trace, ink,
};

/// Cells, side by side.
const CELLS: usize = 24;
/// Model minutes a second of the viewer's, and the step, min.
pub const GENE_PACE: f64 = 2.;
pub const GENE_TICK: f64 = 0.01;

pub const GENE_PARAMS: &[Param] = &[
    Param::new("transcription", 0.5, 4., 2.).of::<PerMinute>(),
    Param::new("translation, each mRNA", 2., 20., 10.).of::<PerMinute>(),
    Param::new("mRNA breakdown", 0.2, 1.5, 0.5).of::<PerMinute>(),
    Param::new("protein breakdown", 0.1, 0.5, 0.2).of::<PerMinute>(),
];

/// One cell's mRNA and protein, each a first-order reaction fed as it goes.
#[derive(Clone)]
pub struct GeneCell {
    pub mrna: FirstOrder,
    pub protein: FirstOrder,
    /// Time-summed counts since the averaging began: mRNA, protein.
    pub sum: [f64; 2],
}

#[derive(Clone)]
pub struct GeneExpression {
    pub cells: Vec<GeneCell>,
    pub tx: f64,
    pub tl: f64,
    pub gm: f64,
    pub gp: f64,
    pub breakdown: bool,
    pub t: f64,
    /// Minutes averaged over so far.
    pub span: f64,
    pub dice: Dice,
    /// The part of a tick owed to the next frame.
    pub owed: crate::Carry,
    pub trace: Tape,
    /// Translations and mRNAs made, since the start.
    pub made: [u64; 2],
    /// Set by a holder: whether each cell's gene can be read now (its operator free). The
    /// mean then depends on how often each is free, so it is not measured against the law.
    pub open: Option<Vec<bool>>,
}

/// Where cell `k` sits in the picture: its corner and size.
pub fn cell_box(k: usize) -> ([f32; 2], [f32; 2]) {
    let (w, h) = (0.25_f32, 0.19_f32);
    let (col, row) = ((k % 6) as f32, (k / 6) as f32);
    ([0.04 + col * (w + 0.012), 0.1 + row * (h + 0.012)], [w, h])
}

/// The protein that fills every place of a cell in the scene.
pub const PROTEIN_FULL: f64 = 800.;
/// Where the scene reads each cell: mRNAs, protein's share of places, a repressor on its gene.
pub const XP_SLOTS: usize = 16;

impl GeneExpression {
    /// The two dozen cells in three dimensions, cut open: each with its gene, as many mRNA
    /// strands as it holds (up to 16 drawn) and its protein as dense as its count over
    /// [`PROTEIN_FULL`]; with `blocked`, a repressor on the gene of each blocked cell, and the
    /// inducer in the medium as dense as `inducer` (0 to 1). `D(XP_SLOTS + 3k)`,
    /// `D(XP_SLOTS + 3k + 1)`, `D(XP_SLOTS + 3k + 2)` cell k's mRNAs, protein, repressor.
    pub fn solid_with(&self, blocked: Option<&[bool]>, inducer: f32) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let mut s = Solid::new(
            "expression",
            View {
                at: [0., 0., 0.25],
                distance: 4.7,
                yaw: 0.,
                pitch: 0.85,
            },
        );
        s.put(1, if blocked.is_some() { 1. } else { 0. });
        s.put(2, inducer);
        let (mut m_all, mut p_all) = (0, 0);
        for (k, c) in self.cells.iter().enumerate() {
            let (m, p) = (c.mrna.sample.nuclei.left(), c.protein.sample.nuclei.left());
            (m_all, p_all) = (m_all + m, p_all + p);
            s.put(XP_SLOTS + 3 * k, m as f32);
            s.put(
                XP_SLOTS + 3 * k + 1,
                (p as f64 / PROTEIN_FULL).min(1.) as f32,
            );
            let on = blocked.and_then(|b| b.get(k)).copied().unwrap_or(false);
            s.put(XP_SLOTS + 3 * k + 2, if on { 1. } else { 0. });
        }
        let n = self.cells.len().max(1);
        s.key(&[
            (
                format!("mRNA {} a cell", crate::short(m_all as f64 / n as f64)),
                ink::GOLD,
            ),
            (
                format!("protein {} a cell", crate::short(p_all as f64 / n as f64)),
                ink::GREEN,
            ),
        ]);
        s.spots = vec![Some([-2.25, 0.03, -0.9]), Some([-2.25, 0.05, -0.85])];
        s
    }
}

/// Ended units long past their flash, let go so the count stays small.
fn let_go(d: &mut Decays) {
    d.compact(crate::Dt::new(0.2 / d.rate.per().max(1e-9)).unwrap_or_default());
    // Its clock begins again every five lifetimes, as a reaction refilled does, so its own
    // trace of ln [A] stays in its window.
    if d.time() > 5. / d.rate.per().max(1e-9) {
        d.restart_clock();
    }
}

impl GeneExpression {
    pub fn new(seed: u64) -> Self {
        let cells = (0..CELLS as u64)
            .map(|k| GeneCell {
                mrna: FirstOrder::of(
                    seed ^ (k * 31 + 1),
                    0,
                    0.5,
                    1.,
                    (
                        crate::units::Given::of::<crate::units::count::Molecules>(),
                        Clock::Minute,
                    ),
                ),
                protein: FirstOrder::of(
                    seed ^ (k * 37 + 2),
                    0,
                    0.2,
                    1.,
                    (
                        crate::units::Given::of::<crate::units::count::Molecules>(),
                        Clock::Minute,
                    ),
                ),
                sum: [0.; 2],
            })
            .collect();
        Self {
            cells,
            tx: 2.,
            tl: 10.,
            gm: 0.5,
            gp: 0.2,
            breakdown: true,
            t: 0.,
            span: 0.,
            dice: Dice::new(seed ^ 0x9e3),
            owed: crate::Carry::default(),
            trace: Tape::new(600),
            made: [0; 2],
            open: None,
        }
    }
    /// Minutes before the averaging begins: four of the slower lifetime.
    pub fn settle(&self) -> f64 {
        4. / self.gm.min(self.gp)
    }
    fn restart(&mut self) {
        self.t = 0.;
        self.owed = crate::Carry::default();
        self.span = 0.;
        self.trace.clear();
        for c in &mut self.cells {
            c.sum = [0.; 2];
            for (f, k) in [(&mut c.mrna, self.gm), (&mut c.protein, self.gp)] {
                f.k = k;
                f.sample.nuclei.rate = crate::Rate::or_none(k);
            }
        }
    }
    /// The means a cell, mRNA and protein, now.
    fn now(&self) -> [f64; 2] {
        let n = self.cells.len().max(1) as f64;
        self.cells.iter().fold([0.; 2], |[m, p], c| {
            [
                m + c.mrna.sample.nuclei.left() as f64 / n,
                p + c.protein.sample.nuclei.left() as f64 / n,
            ]
        })
    }
    /// The time-averaged means a cell, each with its standard error across the cells.
    pub fn averages(&self) -> Option<[(f64, f64); 2]> {
        if self.span < 1. {
            return None;
        }
        let n = self.cells.len() as f64;
        let avg = |i: usize| {
            let each: Vec<f64> = self
                .cells
                .iter()
                .map(|c| c.sum.get(i).copied().unwrap_or(0.) / self.span)
                .collect();
            let mean = each.iter().sum::<f64>() / n;
            let var = each.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.);
            (mean, (var / n).sqrt())
        };
        Some([avg(0), avg(1)])
    }
    /// The steady state of the mean counts: making over breaking down, independent of the
    /// event-by-event steps.
    pub fn law(&self) -> [f64; 2] {
        let m = self.tx / self.gm;
        [m, m * self.tl / self.gp]
    }
    /// After a frame's ticks: ended units let go of, the mean protein traced.
    pub fn tidy(&mut self) {
        for c in &mut self.cells {
            let_go(&mut c.mrna.sample.nuclei);
            let_go(&mut c.protein.sample.nuclei);
        }
        let [_, p] = self.now();
        self.trace.push([self.t, p]);
    }
    pub fn tick(&mut self, h: crate::Dt) {
        for (k, c) in self.cells.iter_mut().enumerate() {
            let open = self
                .open
                .as_ref()
                .is_none_or(|o| o.get(k).copied().unwrap_or(true));
            if open && self.dice.chance(self.tx * h.s()) {
                c.mrna.sample.nuclei.add(1);
                self.made[1] += 1;
            }
            let mrna = 0..c.mrna.sample.nuclei.left();
            let born = mrna.filter(|_| self.dice.chance(self.tl * h.s())).count();
            if born > 0 {
                c.protein.sample.nuclei.add(born);
                self.made[0] += born as u64;
            }
            if self.breakdown {
                c.mrna.sample.advance(h);
            }
            c.protein.sample.advance(h);
        }
        self.t += h.s();
        if self.t > self.settle() {
            self.span += h.s();
            for c in &mut self.cells {
                c.sum[0] += c.mrna.sample.nuclei.left() as f64 * h.s();
                c.sum[1] += c.protein.sample.nuclei.left() as f64 * h.s();
            }
        }
    }
}

impl Model for GeneExpression {
    fn set(&mut self, values: &[f64]) {
        let v: [f64; 4] = crate::kit::read(values, GENE_PARAMS);
        if v != [self.tx, self.tl, self.gm, self.gp] {
            [self.tx, self.tl, self.gm, self.gp] = v;
            self.restart();
        }
    }
    fn switch(&mut self, index: usize, on: bool) {
        if index == 0 && on != self.breakdown {
            self.breakdown = on;
            self.restart();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        // A frame with no tick of the cells' clock records nothing.
        let ticks = crate::kit::trials(&mut self.owed, dt, crate::rate!(GENE_PACE / GENE_TICK));
        if ticks == 0 {
            return;
        }
        for _ in 0..ticks {
            self.tick(crate::dt!(GENE_TICK));
        }
        self.tidy();
    }
    fn observables(&self) -> Vec<Observable> {
        let [lm, lp] = self.law();
        let [m, p] = self.now();
        let mut out = Vec::new();
        // Judged by the spread chance gives the law's steady cells, not by the cells' own (a
        // broken model's cells spread as far as it breaks): a cell's mRNA is Poisson's, its
        // protein made in bursts of b = k_tl/γ_m from each mRNA, p(1 + b/(1 + γ_p/γ_m)) (the
        // two-stage model); a mean of n cells has 1/√n of it, and averaging over time only
        // narrows it more.
        let n = self.cells.len().max(1) as f64;
        let b = self.tl / self.gm;
        let sm = (lm / n).sqrt();
        let sp = (lp * (1. + b / (1. + self.gp / self.gm)) / n).sqrt();
        match self.averages() {
            Some([(am, _), (ap, _)]) => {
                out.push(
                    Observable::new("mRNA a cell, averaged", am)
                        .word("molecules")
                        .against(lm)
                        .spread(sm),
                );
                out.push(
                    Observable::new("protein a cell, averaged", ap)
                        .word("molecules")
                        .against(lp)
                        .spread(sp),
                );
            }
            None => {
                out.push(Observable::new("mRNA a cell, now", m).word("molecules"));
                out.push(Observable::new("protein a cell, now", p).word("molecules"));
            }
        }
        if self.open.is_some() {
            out.iter_mut().for_each(|o| *o = o.unscored());
        }
        let [tl, tx] = self.made;
        out.push(Observable::new(
            "proteins made from each mRNA",
            tl as f64 / tx.max(1) as f64,
        ));
        out.push(Observable::new("time", self.t).of::<Minute>());
        out
    }
    fn draw(&self, stage: &mut Stage) {
        // The key: the gene, an mRNA, a protein.
        stage.line([0.05, 0.05], [0.09, 0.05], 0.004, ink::VIOLET, 1., 0.4);
        stage.tag([0.1, 0.05], "gene", ink::MUTED, Anchor::Start);
        stage.line([0.22, 0.035], [0.22, 0.065], 0.0018, ink::GOLD, 1., 0.5);
        stage.tag([0.235, 0.05], "mRNA", ink::MUTED, Anchor::Start);
        stage.disc([0.36, 0.05], 0.004, ink::GREEN, 0.9, 0.4);
        stage.tag([0.375, 0.05], "two proteins", ink::MUTED, Anchor::Start);
        stage.tag(
            [1.55, 0.05],
            "a cell's mRNA · protein",
            ink::MUTED,
            Anchor::End,
        );
        for (k, c) in self.cells.iter().enumerate() {
            let (o, [w, h]) = cell_box(k);
            stage.rect(o, [o[0] + w, o[1] + h], 0.03, ink::WARM, 0.12, 0.1);
            // The gene, and its mRNAs beside it.
            stage.line(
                [o[0] + 0.02, o[1] + 0.03],
                [o[0] + 0.08, o[1] + 0.03],
                0.004,
                ink::VIOLET,
                1.,
                0.4,
            );
            let m = c.mrna.sample.nuclei.left();
            for j in 0..m.min(14) {
                let x = o[0] + 0.1 + 0.01 * j as f32;
                let wave: Vec<[f32; 2]> = (0..5)
                    .map(|q| [x, o[1] + 0.015 + 0.007 * q as f32])
                    .map(|[x, y]| [x + 0.003 * ((y * 900.).sin()), y])
                    .collect();
                stage.path(&wave, 0.0018, ink::GOLD, 1., 0.5);
            }
            let p = c.protein.sample.nuclei.left();
            stage.pile(
                [o[0] + 0.01, o[1] + 0.06],
                [o[0] + w - 0.01, o[1] + h - 0.03],
                p / 2,
                0.0105,
                ink::GREEN,
            );
            stage.tag(
                [o[0] + w - 0.01, o[1] + h - 0.012],
                format!("{m} · {p}"),
                ink::INK,
                Anchor::End,
            );
        }
    }
    fn plot(&self) -> Plot {
        let [_, lp] = self.law();
        let pts = self.trace.to_vec();
        let t0 = pts.first().map_or(0., |q| q[0]);
        Plot {
            x: Axis::new("time", t0, self.t.max(t0 + 1.)).of::<crate::units::Minute>(),
            y: Axis::fit("protein a cell", pts.iter().map(|q| q[1]).chain([lp * 1.3]))
                .of::<crate::units::MoleculeCount>(),
            series: vec![
                Series::measured("mean of the cells", Trace::Line, pts, ink::GREEN),
                Series::theory("making over breakdown", Trace::Level, vec![[t0, lp]]),
            ],
        }
    }
    fn poke(&mut self) {
        for c in &mut self.cells {
            for f in [&mut c.mrna, &mut c.protein] {
                f.sample.nuclei.restart(0);
            }
        }
        self.restart();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.17, 0.12]), Some([0.16, 0.22])]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.solid_with(None, 0.))
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        // The first cell's: every cell runs the same two.
        self.cells.first().map_or(Vec::new(), |c| {
            vec![
                ("first-order", &c.mrna as &dyn Model),
                ("first-order", &c.protein as &dyn Model),
            ]
        })
    }
    fn part_mut(&mut self, at: usize) -> Option<&mut dyn Model> {
        let c = self.cells.first_mut()?;
        match at {
            0 => Some(&mut c.mrna),
            1 => Some(&mut c.protein),
            _ => None,
        }
    }
    fn hand(&self, at: usize) -> Option<crate::Hand> {
        (at < 2 && !self.cells.is_empty()).then_some(crate::Hand::Switch)
    }
    // Taken away in every cell.
    fn changed_inside(&mut self, at: usize, rest: &[usize], change: crate::Change<'_>) {
        for c in &mut self.cells {
            let f = if at == 0 { &mut c.mrna } else { &mut c.protein };
            crate::change_inside(f, rest, change);
        }
    }
}

pub const GENE_EXPRESSION: Lens = Lens {
    scale: Some(-6),
    built_from: &["first-order"],
    params: GENE_PARAMS,
    switches: &[Switch::part(
        "mRNA broken down",
        "first-order",
        &["mRNA a cell, averaged", "protein a cell, averaged"],
    )
    .after(30.)],
    poke: Some("Start from no mRNA"),
    ..Lens::new(
        "gene-expression",
        "A gene read: mRNA, then protein",
        Level::Biology,
        "1B",
        |seed| Box::new(GeneExpression::new(seed)),
    )
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame with no tick of the cells' clock (none at all, or less than the part of a tick
    /// owed) records nothing: the trace keeps the run, and the next tick adds one point.
    #[test]
    fn a_frame_without_a_tick_keeps_history() {
        let mut m = GeneExpression::new(3);
        m.step(crate::dt!(1.));
        m.owed = crate::Carry::default();
        let before = m.trace.to_vec();
        for _ in 0..5 {
            m.step(crate::dt!(0.));
            m.step(crate::dt!(1e-9));
        }
        assert_eq!(m.trace.to_vec(), before);
        m.step(crate::dt!(GENE_TICK / GENE_PACE));
        assert_eq!(m.trace.len(), before.len() + 1);
    }

    /// A run started again by a change owes nothing of the last run's tick: a little over half
    /// a tick before the change and half a tick after it make no tick under the new setting.
    #[test]
    fn a_run_started_again_owes_no_part_of_a_tick() {
        let mut m = GeneExpression::new(3);
        let half = 0.5 * GENE_TICK / GENE_PACE;
        m.step(crate::Dt::new(1.2 * half).unwrap());
        m.switch(0, false);
        m.step(crate::Dt::new(half).unwrap());
        assert_eq!(m.t, 0.);
    }

    /// A second of a screen of any frame rate runs the model its pace's worth, to a tick.
    #[test]
    fn a_fast_screen_runs_the_model_as_far_as_a_slow_one() {
        let mut m = GeneExpression::new(3);
        for _ in 0..300 {
            m.step(crate::dt!(1. / 300.));
        }
        assert!((m.t - GENE_PACE).abs() <= GENE_TICK + 1e-9, "{}", m.t);
    }

    #[test]
    fn each_cell_shows_its_own_mrna_and_protein() {
        let mut g = GeneExpression::new(3);
        for _ in 0..60 {
            g.step(crate::dt!(0.1));
        }
        let s = g.solid_with(None, 0.);
        for (k, c) in g.cells.iter().enumerate() {
            let d = |i: usize| s.data.get(XP_SLOTS + 3 * k + i).copied().unwrap_or(-1.);
            assert_eq!(d(0), c.mrna.sample.nuclei.left() as f32);
            let p = c.protein.sample.nuclei.left() as f64 / PROTEIN_FULL;
            assert_eq!(d(1), p.min(1.) as f32);
            assert_eq!(d(2), 0.);
        }
        // The law's protein a cell fits the scene's places with room to spare.
        assert!(g.law()[1] < PROTEIN_FULL * 0.6, "{:?}", g.law());
    }

    #[test]
    fn the_counts_settle_at_making_over_breakdown() {
        let mut g = GeneExpression::new(4);
        g.set(&[3., 8., 0.6, 0.25]);
        for _ in 0..400 {
            g.step(crate::dt!(0.1));
        }
        let Some([(m, sm), (p, sp)]) = g.averages() else {
            panic!("not averaged yet");
        };
        // Independent of the steps: the mean of a birth-and-death process, made at a rate
        // and gone at a rate each, is the ratio; protein is made from each mRNA in turn.
        let (lm, lp) = (3. / 0.6, 3. / 0.6 * 8. / 0.25);
        assert!((m - lm).abs() < 3. * sm + 0.02 * lm, "{m} ± {sm}, {lm}");
        assert!((p - lp).abs() < 3. * sp + 0.02 * lp, "{p} ± {sp}, {lp}");
        // Proteins made in each mRNA's life: translation over the mRNA's breakdown.
        let b = g.made[0] as f64 / g.made[1] as f64;
        assert!((b / (8. / 0.6) - 1.).abs() < 0.12, "{b}");
        // The ended units are let go of: the cells keep no more than they hold.
        let held: usize = g
            .cells
            .iter()
            .map(|c| c.protein.sample.nuclei.units().len())
            .sum();
        assert!(held < 3 * lp as usize * CELLS, "{held}");
    }
}
