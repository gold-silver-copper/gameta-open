use super::beta_decay::{Emitter, half_life};
use super::kernel;
use crate::kit::Graph;
use crate::math::calculus::time_to_grow;
use crate::phys::Sample;
use crate::units::*;
use crate::{
    Anchor, Axis, Dice, Lens, Model, Observable, Param, Plot, Range, Row, Slider, Stage, Trace, ink,
};
use std::f64::consts::LN_2;

/// How old a thing is, from how much of its carbon-14 is left: the atoms decay at the half-life
/// beta decay's law gives carbon-14 (Fermi's rule, its measured log ft), and the dater reads
/// them by the same half-life.
#[derive(Clone)]
pub struct Dating {
    pub sample: Sample,
    /// The half-life the dater reads by: the model's own.
    pub half_life: Q<Year>,
    /// Carbon-14's half-life by Fermi's rule: the one its atoms decay at.
    pub decays_at: Q<Year>,
    pub atoms: Q<count::Atoms>,
    /// The age it is being brought to, and whether it is there.
    pub age: Q<Year>,
    pub there: bool,
    /// Past things: true age, age read off.
    pub read: crate::Tape<(Q<Year>, Q<Year>)>,
    /// How long the thing found has been shown.
    pub rest: Q<Second>,
    pub dice: Dice,
}

/// Carbon-14's half-life as Chemistry 2e prints it ("carbon-14 decays by β emission with a
/// half-life of 5730 years"): the model's is set beside it in the tests.
pub const PRINTED: Q<Year> = Q::new(5730.);

/// Carbon-14's half-life by beta decay's law (none if the table lacks it).
pub fn carbon_14() -> Option<Q<Year>> {
    Some(half_life(&Emitter { z: 6, a: 14 })?.to())
}

/// The slider, in its unit.
const ATOMS: Slider<count::Atoms> = Slider::new(
    0,
    Range::new("atoms at the start", 200., 1600., 1200.)
        .whole()
        .sym("N_0"),
);

const ATOM: Q<count::Atoms> = Q::new(1.);
const ONE: Q<Pure> = Q::new(1.);
/// How long a thing found is shown before the next is buried.
const SHOWN: Q<Second> = Q::new(2.5);

pub const DATING_PARAMS: &[Param] = &[ATOMS.param];

/// The decay law read backwards: the age at which `share` of the atoms are left, the time
/// growth at the rate ln 2/t½ takes from that share back to the whole, ln(N₀/N)·t½/ln 2.
pub fn age_from_share(share: Q<Pure>, half_life: Q<Year>) -> Q<Year> {
    let years = time_to_grow(LN_2 / half_life.value(), share.value(), 1.);
    Q::<Year>::new(1.) * years
}

impl Dating {
    pub fn new(seed: u64) -> Self {
        // Carbon-14's half-life by beta decay's law: the table holds it (a test says so). With
        // none there is no number to stand in for it (never the printed one, labelled as the
        // model's): every row is then not a number, which the tests of finite rows see.
        let decays_at = carbon_14().unwrap_or(Q::new(f64::NAN));
        let mut sample = Sample::new(seed);
        sample.nuclei.unit = crate::units::Given::of::<crate::units::Year>();
        let mut d = Self {
            sample,
            half_life: decays_at,
            decays_at,
            atoms: ATOMS.start(),
            age: Q::new(0.),
            there: false,
            read: crate::Tape::new(60),
            rest: Q::new(0.),
            dice: Dice::new(seed ^ 41),
        };
        d.bury();
        d
    }
    /// A new thing, alive until now; it will be found at some age.
    pub fn bury(&mut self) {
        self.sample.nuclei.rate = crate::Rate::or_none(LN_2 / self.decays_at.value());
        self.sample.nuclei.restart(self.atoms.value() as usize);
        self.sample.afresh();
        self.age = self.half_life * self.dice.range(0.3, 3.);
        (self.there, self.rest) = (false, Q::new(0.));
    }
    /// The atoms left now.
    fn left(&self) -> Q<count::Atoms> {
        ATOM * self.sample.nuclei.left() as f64
    }
    /// The share of the atoms left now.
    fn share(&self) -> Q<Pure> {
        (self.left() / self.atoms.max(ATOM)).to()
    }
    /// The law, read backwards: t = −(1/λ) ln(N/N₀).
    pub fn read_off(&self) -> Q<Year> {
        let left = self.left().max(ATOM);
        age_from_share((left / self.atoms).to(), self.half_life)
    }
    /// How far chance in which atoms are left moves an age read off (at the share that
    /// reading says was left).
    pub fn read_spread(&self, read: Q<Year>) -> Q<Year> {
        let halves: Q<Pure> = (read / self.half_life).to();
        let was = (-LN_2 * halves.value()).exp();
        let atoms = (self.atoms * was).max(ATOM);
        let chance: Q<Pure> = ((ATOM * (1. - was)) / atoms).to();
        self.half_life * (chance.value().sqrt() / LN_2)
    }
    /// Run `years`, up to the thing's age.
    pub fn advance(&mut self, years: Q<Year>) {
        let room = self.age - kernel::run_time::<Year>(&self.sample.nuclei);
        if room.value() > 0. {
            self.sample
                .advance(crate::Dt::new(years.min(room).value()).unwrap_or_default());
        }
        let now = kernel::run_time::<Year>(&self.sample.nuclei);
        if !self.there && now >= self.age - Q::new(1e-6) {
            self.there = true;
            self.read.push((self.age, self.read_off()));
        }
    }
}

impl Model for Dating {
    fn set(&mut self, values: &[f64]) {
        let atoms = ATOMS.read(values);
        if atoms != self.atoms {
            self.atoms = atoms;
            self.read.clear();
            self.bury();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        let dt = dt.at_most(0.1);
        if !self.there {
            // Its whole age in about three seconds.
            self.advance(self.age * (dt.s() / 3.));
        } else {
            self.rest = self.rest + Q::new(1.) * dt.s();
            if self.rest > SHOWN {
                self.bury();
            }
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let mut out = vec![
            Row::new("share left", self.share().to::<Percent>()).row(),
            Row::new("atoms left", self.left()).row(),
        ];
        if let Some((age, read)) = self.read.last() {
            out.insert(
                0,
                Row::new("age read off, last thing found", read)
                    .against(age)
                    .spread(self.read_spread(read))
                    .row(),
            );
            // Every thing found: each reading's miss in its own spread, squared, averaged; by
            // chance alone about one (a chi-square over n, spread √(2/n)).
            let n = self.read.len() as f64;
            let misses = self.read.iter().map(|(a, r)| {
                let z: Q<Pure> = ((*r - *a) / self.read_spread(*r).max(Q::new(1e-9))).to();
                (z * z).to::<Pure>()
            });
            let mean = misses.fold(Q::<Pure>::new(0.), |s, z| s + z) / n;
            out.insert(
                1,
                Row::new("readings' miss², in their spreads", mean)
                    .against(ONE)
                    .spread(ONE * (2. / n).sqrt())
                    .row(),
            );
        }
        if !self.there {
            let since = kernel::run_time::<Year>(&self.sample.nuclei);
            out.push(Row::new("years since it died", since).row());
            // Read off as it ages: the atoms left now give the years so far, within chance.
            let now = self.read_off();
            out.push(
                Row::new("age read off now", now)
                    .against(since)
                    .spread(self.read_spread(now))
                    .row(),
            );
        }
        // Carbon-14's half-life by Fermi's rule (its measured log ft read through the model's
        // f), against the half-life ENSDF measures, within what the model earns.
        if let Some(b) = crate::nuclides::beta_of(6, 14) {
            out.push(
                Row::new("carbon-14's half-life, by Fermi's rule", self.decays_at)
                    .against(b.half_life().to())
                    .within_factor(super::beta_decay::EARNED)
                    .row(),
            );
        }
        out
    }
    /// The half-life the dater reads by: the model's own.
    fn conditions(&self) -> Vec<Observable> {
        vec![Row::new("half-life the dater reads by", self.half_life).row()]
    }
    fn draw(&self, stage: &mut Stage) {
        self.sample
            .nuclei
            .draw_units(stage, [0.15, 0.2], [1.1, 0.9], [ink::GREEN, ink::DIM]);
        // A bar for the share left, ruled at each halving.
        let share = self.share().value() as f32;
        stage.rect([1.25, 0.2], [1.33, 0.9], 0.006, ink::WALL, 1., 0.);
        stage.rect(
            [1.25, 0.9 - 0.7 * share],
            [1.33, 0.9],
            0.006,
            ink::GREEN,
            0.9,
            0.4,
        );
        for k in 1..=3 {
            let y = 0.9 - 0.7 * 0.5f32.powi(k);
            stage.line([1.23, y], [1.35, y], 0.0015, ink::INK, 0.8, 0.);
            stage.tag(
                [1.37, y + 0.012],
                format!("{k} half-li{}", if k == 1 { "fe" } else { "ves" }),
                ink::DIM,
                Anchor::Start,
            );
        }
        stage.tag(
            [0.15, 0.12],
            if self.there {
                format!(
                    "found: {} years since it died",
                    crate::short(self.age.value())
                )
            } else {
                "green: not yet decayed".to_owned()
            },
            ink::INK,
            Anchor::Start,
        );
    }
    fn plot(&self) -> Plot {
        let top = 3.2 * self.half_life.value();
        Graph::<Year, Year>::new(
            Axis::new("true age", 0., top),
            Axis::new("age read off what is left", 0., top * 1.2),
        )
        .measured(
            "things dated",
            Trace::Dots,
            self.read.iter().copied(),
            ink::GREEN,
        )
        .law_named("the same", |t| t)
        .done()
    }
    fn poke(&mut self) {
        self.bury();
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.62, 0.55])]
    }
    fn solid(&self) -> Option<crate::solid::Solid> {
        Some(self.wood())
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("radioactive-decay", &self.sample)]
    }
    crate::inside!(sample);
}

/// Where the atoms start in the scene `dating`'s data, two floats each, room for [`MOST`].
const ATOMS_AT: usize = crate::phys::NUC_AT;
const MOST: usize = 1600;
/// Where the rows of the disc's lattice start: two floats a row, its first atom and its cells
/// either side of the middle.
const ROWS_AT: usize = ATOMS_AT + 2 * MOST;
/// The radius on the wood's face the lattice keeps inside (the scene's `DAT_LATTICE`), and
/// where the dial stands (`DAT_DIAL`).
const LATTICE: f64 = 1.3;
const DIAL: [f32; 3] = [2.3, 0.62, 0.1];

/// Rows of square cells `g` a side wholly inside a circle of `radius`, centred on it: each
/// row's first cell and its cells either side of the middle; and how many cells in all.
pub fn rows_in(radius: f64, g: f64) -> (Vec<[usize; 2]>, usize) {
    let rows = (2. * radius / g).floor() as usize;
    let mut out = Vec::with_capacity(rows);
    let mut start = 0;
    for j in 0..rows {
        let edge = ((j as f64 + 0.5 - rows as f64 / 2.) * g).abs() + g / 2.;
        let half = ((radius * radius - edge * edge).max(0.).sqrt() / g).floor() as usize;
        out.push([start, half]);
        start += 2 * half;
    }
    (out, start)
}

/// The rows of the wood's lattice, the cells as large as still hold `n` atoms: their size
/// and the rows.
fn disc_rows(n: usize) -> (f64, Vec<[usize; 2]>) {
    let mut g = 0.4f64;
    loop {
        let (rows, all) = rows_in(LATTICE, g);
        if all >= n || g < 0.02 {
            return (g, rows);
        }
        g *= 0.98;
    }
}

/// The dial's angle for a share left (the scene's `dat_angle`).
fn dial_angle(share: f64) -> f64 {
    -0.52 + (3.66 + 0.52) * share.clamp(0., 1.)
}

impl Dating {
    /// The thing in three dimensions: a disc sawn from an old log, its carbon-14 atoms in the
    /// wood, each still there or decayed as the model has it and flashing as it goes; a dial
    /// beside it reading the share left, ruled at each halving.
    pub fn wood(&self) -> crate::solid::Solid {
        use crate::solid::{Solid, View};
        let kinds = crate::phys::nucleus_kinds(&self.sample.nuclei, 1);
        let n = kinds.len().min(MOST);
        let (g, rows) = disc_rows(n);
        let share = self.share().value();
        let mut s = Solid::new(
            "dating",
            View {
                at: [0.75, 0.15, 0.],
                distance: 5.0,
                yaw: 0.22,
                pitch: 0.62,
            },
        );
        s.put(0, n as f32);
        s.put(1, rows.len() as f32);
        s.put(2, g as f32);
        s.put(3, share as f32);
        for (i, (k, f)) in kinds.iter().take(n).enumerate() {
            s.put(ATOMS_AT + 2 * i, f32::from(*k));
            s.put(ATOMS_AT + 2 * i + 1, f.min(9.) as f32);
        }
        for (j, [first, half]) in rows.iter().enumerate() {
            s.put(ROWS_AT + 2 * j, *first as f32);
            s.put(ROWS_AT + 2 * j + 1, *half as f32);
        }
        s.spots = vec![Some([0., 0.1, 0.])];
        for (at, text) in [
            (1., "1"),
            (0.5, "1/2"),
            (0.25, "1/4"),
            (0.125, "1/8"),
            (0., "0"),
        ] {
            let a = dial_angle(at) as f32;
            s.label(
                [DIAL[0] + 0.72 * a.cos(), DIAL[1] + 0.72 * a.sin(), DIAL[2]],
                text,
                ink::MUTED,
            );
        }
        s.label([DIAL[0], DIAL[1] + 0.9, DIAL[2]], "share left", ink::GREEN);
        s.flat.tag(
            [0.06, 0.07],
            format!("{}% left", crate::short(share * 100.)),
            ink::GREEN,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.14],
            if self.there {
                format!(
                    "found: {} years since it died",
                    crate::short(self.age.value())
                )
            } else {
                format!(
                    "{} years since it died",
                    crate::short(self.sample.nuclei.time())
                )
            },
            ink::MUTED,
            Anchor::Start,
        );
        s.flat.tag(
            [0.06, 0.92],
            "green: not yet decayed",
            ink::GREEN,
            Anchor::Start,
        );
        s.flat
            .tag([0.06, 0.97], "blue: decayed", ink::COOL, Anchor::Start);
        s
    }
}

pub const DATING: Lens = Lens {
    scale: Some(-1),
    formula: Some("radioactive-decay"),
    params: DATING_PARAMS,
    inside: &[crate::Inside::new(
        "radioactive-decay",
        0,
        &["readings' miss², in their spreads"],
    )],
    poke: Some("Another thing"),
    ..crate::phys::spine::lens_of("dating", "4E", |seed| Box::new(Dating::new(seed)))
};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn carbon_14_decays_by_fermis_rule_and_is_read_by_the_same_half_life() {
        // Fermi's rule with carbon-14's log ft gives about 5800 years, within a few per cent of
        // the 5730 Chemistry 2e prints; the dater reads by the model's own.
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../corpus/openstax/chemistry-2e/m68854.cnxml"
        );
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert!(text.contains("with a half-life of 5730 years"));
        let mut d = Dating::new(1);
        d.set(&[1600.]);
        let fermi = carbon_14().map_or(0., |t| t.value());
        assert_eq!(d.decays_at.value(), fermi);
        // The table's masses, printed to a millionth of a u, give Q to half a per cent, and f
        // grows about as Q⁵ here: a few per cent.
        assert!((fermi / PRINTED.value() - 1.).abs() < 0.05, "{fermi}");
        assert!((kernel::half_life::<Year>(&d.sample.nuclei).value() / fermi - 1.).abs() < 1e-9);
        // The dater reads by the model's half-life, the one its atoms decay at.
        assert_eq!(d.half_life, d.decays_at);
        assert!(carbon_14().is_some());
    }
    #[test]
    fn what_is_left_tells_the_age() {
        // Each thing brought to its age in steps (one advance runs at most 100 000 of the
        // sample's ticks), then read: within four of its own spreads every time.
        let mut d = Dating::new(5);
        for _ in 0..8 {
            d.bury();
            while !d.there {
                d.advance(d.age * 0.05);
            }
            let (age, read) = d.read.last().unwrap_or((Q::new(0.), Q::new(1e9)));
            let z = ((read - age).value() / d.read_spread(read).value()).abs();
            assert!(z < 4., "{z}: {age:?} {read:?}");
        }
    }
    #[test]
    fn the_wood_shows_each_atom_where_the_model_has_it() {
        let mut d = Dating::new(3);
        d.set(&[1600.]);
        d.advance(d.age * 0.6);
        let s = d.wood();
        let kinds = crate::phys::nucleus_kinds(&d.sample.nuclei, 1);
        assert_eq!(kinds.len(), 1600);
        assert!(kinds.iter().any(|k| k.0 == 3) && kinds.iter().any(|k| k.0 == 1));
        let at = |i: usize| s.data.get(i).copied().unwrap_or(f32::NAN);
        for (i, (k, f)) in kinds.iter().enumerate() {
            assert_eq!(at(ATOMS_AT + 2 * i), f32::from(*k));
            assert_eq!(at(ATOMS_AT + 2 * i + 1), f.min(9.) as f32);
        }
        let share = d.sample.nuclei.left() as f64 / 1600.;
        assert!((f64::from(at(3)) - share).abs() < 1e-6);
        // Every atom has its own cell, wholly on the wood inside the lattice's circle.
        let (g, rows) = (f64::from(at(2)), at(1) as usize);
        let mut cells = std::collections::HashSet::new();
        for j in 0..rows {
            let (first, half) = (
                at(ROWS_AT + 2 * j) as usize,
                at(ROWS_AT + 2 * j + 1) as usize,
            );
            let z = (j as f64 + 0.5 - rows as f64 / 2.) * g;
            for c in 0..2 * half {
                let i = first + c;
                if i < 1600 {
                    let x = (c as f64 - half as f64 + 0.5) * g;
                    let corner = (x.abs() + g / 2.).hypot(z.abs() + g / 2.);
                    assert!(corner <= LATTICE + 1e-4, "{i}: {corner}");
                    assert!(cells.insert(i));
                }
            }
        }
        assert_eq!(cells.len(), 1600);
    }
}
