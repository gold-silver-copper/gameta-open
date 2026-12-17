use crate::kit;
use crate::psych::decision::Decision;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace,
    ink, value,
};
const PARAMS: &[Param] = &[Param::new("follow unanimous answer", 0., 1., 0.55).word("share")];
const ROW: &str = "public matches reference";
// A unanimous panel has given the shorter (incorrect) line. A respondent either
// reports the panel answer or reports the choice reached by their own evidence.
struct Panel {
    private: Decision,
    dice: Dice,
    copy: f64,
    // Fixed fractions within each private-answer stratum, not a second noisy vote.
    allocation: [f64; 2],
    independent: bool,
    pressure: bool,
    public: usize,
    n: usize,
    last: Option<(bool, bool)>,
    clock: crate::Carry,
}
impl Panel {
    fn reset(&mut self) {
        self.clock = crate::Carry::default();
        self.allocation = [0.; 2];
        self.public = 0;
        self.n = 0;
        self.last = None;
        self.private.clear();
    }
    fn once(&mut self) {
        let (a, b) = (self.private.right, self.private.wrong);
        self.private.once();
        let (r, w) = (
            (self.private.right - a) as usize,
            (self.private.wrong - b) as usize,
        );
        for i in 0..r + w {
            let own = if self.independent {
                i < r
            } else {
                self.dice.chance(0.5)
            };
            let [wrong, right] = &mut self.allocation;
            let balance = if own { right } else { wrong };
            *balance += self.copy;
            let follows_panel = *balance >= 1.;
            if follows_panel {
                *balance -= 1.;
            }
            let said = own && !(self.pressure && follows_panel);
            self.public += usize::from(said);
            self.n += 1;
            self.last = Some((own, said));
        }
    }
    fn rate(&self) -> f64 {
        self.public as f64 / self.n.max(1) as f64
    }
    fn expected(&self, p: f64) -> f64 {
        (1. - p) * self.private.law()
    }
}
/// The slider drawn under the picture.
const RAIL: crate::kit::Rail = crate::kit::Rail::new(0, [0.16, 1.44], 0.94, 0.86, (0., 1.));

impl Model for Panel {
    fn set(&mut self, v: &[f64]) {
        let p = value(v, PARAMS, 0);
        if self.copy != p {
            self.copy = p;
            self.reset();
        }
    }
    fn switch(&mut self, i: usize, on: bool) {
        let flag = match i {
            0 => &mut self.independent,
            1 => &mut self.pressure,
            _ => return,
        };
        if *flag == on {
            return;
        }
        *flag = on;
        self.reset();
    }
    fn step(&mut self, dt: crate::Dt) {
        for _ in 0..kit::trials(&mut self.clock, dt, crate::rate!(90.)) {
            self.once();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let p = self.expected(self.copy);
        let row = Observable::new(ROW, self.rate())
            .word("share")
            .against(p)
            .spread(
                (1. - self.copy)
                    * (self.private.law() * (1. - self.private.law()) / self.n.max(1) as f64)
                        .sqrt(),
            );
        vec![
            // No match yet, within chance: none measured.
            row.waiting_if(crate::none_yet(self.public as f64, p, self.n as f64)),
            Observable::new("responses", self.n as f64).word("votes"),
        ]
    }
    fn draw(&self, s: &mut Stage) {
        // The cards on their easel: the reference line, and lines A (shorter) and B (as long).
        // At the table the panel, each saying A; at the end the respondent, its own judgement
        // in a thought bubble and what it said aloud beside it (the latest response).
        let board = [0.93, 0.93, 0.9];
        for (min, max) in [([0.2, 0.1], [0.58, 0.44]), ([0.7, 0.1], [1.3, 0.44])] {
            s.rect(min, max, 0.008, board, 1., 0.);
        }
        s.line([0.39, 0.44], [0.33, 0.56], 0.006, ink::WALL, 1., 0.);
        s.line([1.0, 0.44], [1.06, 0.56], 0.006, ink::WALL, 1., 0.);
        let pen = [0.1, 0.1, 0.12];
        for (x, h, label) in [
            (0.39, 0.24, None),
            (0.88, 0.14, Some("A")),
            (1.12, 0.24, Some("B")),
        ] {
            s.line([x, 0.38 - h], [x, 0.38], 0.007, pen, 1., 0.);
            if let Some(l) = label {
                s.tag([x, 0.42], l, pen, Anchor::Middle);
            }
        }
        s.rect([0.08, 0.76], [1.52, 0.8], 0.006, [0.42, 0.3, 0.2], 1., 0.);
        let said = |b: bool| if b { "B" } else { "A" };
        let seats = [0.22f32, 0.5, 0.78, 1.25];
        for (i, &x) in seats.iter().enumerate() {
            let me = i == 3;
            let c = if me { ink::GOLD } else { ink::COOL };
            kit::Figure::new([x, 0.8], 0.17, c).draw(s);
            let answer = if me {
                self.last.map_or("–", |(_, out)| said(out))
            } else {
                "A"
            };
            bubble(s, [x + 0.07, 0.55], answer, false);
        }
        if let Some((own, _)) = self.last {
            bubble(s, [1.42, 0.46], said(own), true);
        }
        s.tag([0.12, 0.86], "Panel", ink::COOL, Anchor::Start);
        s.tag(
            [1.04, 0.86],
            format!("said B: {} of {}", self.public, self.n),
            ink::GOLD,
            Anchor::Start,
        );
        RAIL.draw(s, self.copy, 0.02, ink::GOLD);
    }
    fn grab(&self, at: [f32; 2]) -> Option<(usize, f64)> {
        RAIL.grab(at)
    }
    fn plot(&self) -> Plot {
        Plot {
            x: Axis::new("follow panel", 0., 1.).word("share"),
            y: Axis::new(ROW, 0., 1.).word("share"),
            series: vec![
                Series::theory(
                    "unanimous wrong panel",
                    Trace::Line,
                    vec![[0., self.expected(0.)], [1., 0.]],
                ),
                Series::measured(
                    "votes",
                    Trace::Dots,
                    vec![[self.copy, self.rate()]],
                    ink::GOLD,
                ),
            ],
        }
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("decision", &self.private)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([1.22, 0.78])]
    }
    fn poke(&mut self) {
        self.reset();
    }
}
/// A speech bubble (or, `thought`, a thought bubble with its trail of dots) at `at` holding
/// one answer.
fn bubble(s: &mut Stage, at: [f32; 2], text: &str, thought: bool) {
    let paper = [0.95, 0.95, 0.92];
    if thought {
        s.disc(at, 0.045, paper, 0.9, 0.);
        s.disc([at[0] - 0.06, at[1] + 0.06], 0.012, paper, 0.9, 0.);
        s.disc([at[0] - 0.085, at[1] + 0.085], 0.007, paper, 0.9, 0.);
    } else {
        s.rect(
            [at[0] - 0.04, at[1] - 0.035],
            [at[0] + 0.04, at[1] + 0.035],
            0.02,
            paper,
            1.,
            0.,
        );
        s.line(
            [at[0] - 0.03, at[1] + 0.03],
            [at[0] - 0.055, at[1] + 0.065],
            0.008,
            paper,
            1.,
            0.,
        );
    }
    s.tag([at[0], at[1]], text, [0.1, 0.1, 0.12], Anchor::Middle);
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    built_from: &["decision"],
    params: PARAMS,
    switches: &[
        Switch::part("private evidence", "decision", &[ROW]),
        Switch::term("public conformity", &[ROW]),
    ],
    poke: Some("Fresh respondents"),
    ..Lens::new(
        "conformity",
        "A line judgment before a unanimous panel",
        Level::Psychology,
        "7B",
        |seed| {
            Box::new(Panel {
                private: Decision::new(seed),
                dice: Dice::new(seed ^ 41),
                copy: 0.55,
                allocation: [0.; 2],
                pressure: true,
                independent: true,
                public: 0,
                n: 0,
                last: None,
                clock: crate::Carry::default(),
            })
        },
    )
};
#[cfg(test)]
mod tests {
    use super::*;

    /// A run the student starts again owes nothing of the last one's trial: a step of less
    /// than a trial leaves a part of one owed, and the push clears it.
    #[test]
    fn a_push_owes_no_part_of_a_trial() {
        let mut m = Panel {
            private: Decision::new(1),
            dice: Dice::new(41),
            copy: 0.55,
            allocation: [0.; 2],
            pressure: true,
            independent: true,
            public: 0,
            n: 0,
            last: None,
            clock: crate::Carry::default(),
        };
        m.step(crate::dt!(1e-4));
        assert!(m.clock.part() > 0.);
        m.poke();
        assert_eq!(m.clock.part(), 0.);
    }
    #[test]
    fn unanimous_copying_overrides_even_correct_private_votes() {
        let mut m = LENS.start(17);
        m.set(&[1.]);
        for _ in 0..120 {
            m.step(crate::dt!(1. / 60.));
        }
        assert!(m.observables()[1].value() > 100.);
        assert_eq!(m.observables()[0].value(), 0.);
    }
    #[test]
    fn the_respondent_says_and_thinks_its_latest_answers() {
        let mut m = Panel {
            private: Decision::new(5),
            dice: Dice::new(6),
            copy: 0.55,
            allocation: [0.; 2],
            pressure: true,
            independent: true,
            public: 0,
            n: 0,
            last: None,
            clock: crate::Carry::default(),
        };
        let mut differed = false;
        for _ in 0..200 {
            m.step(crate::dt!(1. / 60.));
            let mut stage = Stage::default();
            m.draw(&mut stage);
            let text: Vec<&str> = stage.tags.iter().map(|t| t.text.as_str()).collect();
            let Some((own, said)) = m.last else { continue };
            differed |= own != said;
            let letter = |b: bool| if b { "B" } else { "A" };
            // Four answers aloud (the panel's three A), then the respondent's own thought.
            let answers: Vec<&str> = text
                .iter()
                .copied()
                .filter(|t| *t == "A" || *t == "B")
                .collect();
            assert_eq!(answers.get(5), Some(&letter(said)));
            assert_eq!(answers.get(6), Some(&letter(own)));
            assert!(text.contains(&format!("said B: {} of {}", m.public, m.n).as_str()));
        }
        assert!(differed);
    }
}
