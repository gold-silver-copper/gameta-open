use crate::kit;
use crate::math::Galton;
use crate::{
    Anchor, Axis, Dice, Lens, Level, Model, Observable, Param, Plot, Series, Stage, Switch, Trace,
    ink, value,
};
const P: &[Param] = &[
    Param::new("people met who could be friends", 4., 16., 8.)
        .word("people")
        .whole(),
    Param::new("chance each becomes a friend", 0.1, 0.9, 0.5).word("share"),
];
const ROW: &str = "friends of a friend, mean";
const PEOPLE: usize = 60;
// Each newcomer's number of friendships comes from the binomial part (a ball's rights). The
// last sixty people are wired at random: every friendship end is matched with another.
// Following a friendship end to the person at its other side is a survey of friends.
struct Town {
    friends: Galton,
    people: Vec<usize>,
    edges: Vec<(usize, usize)>,
    settings: [f64; 2],
    on: bool,
    dice: Dice,
    ends: f64,
    end_sum: f64,
    heads: f64,
    head_sum: f64,
    wirings: u64,
}
impl Town {
    fn new(seed: u64) -> Self {
        Self {
            friends: Galton::with(seed, 40, 8, 0.5),
            people: Vec::new(),
            edges: Vec::new(),
            settings: [8., 0.5],
            on: true,
            dice: Dice::new(seed ^ 0xf1),
            ends: 0.,
            end_sum: 0.,
            heads: 0.,
            head_sum: 0.,
            wirings: 0,
        }
    }
    // For a binomial count of friends, the mean count met by following a friendship:
    // E[k²]/E[k] = np + (1 − p).
    fn law(&self) -> f64 {
        let [n, p] = self.settings;
        n * p + 1. - p
    }
    /// Where each person stands: ranked by friends, most first, on a sunflower's spiral
    /// from the middle of the square.
    fn places(&self) -> Vec<[f32; 2]> {
        let (cx, cy, r) = (0.45f32, 0.48f32, 0.36f32);
        let mut rank: Vec<usize> = (0..self.people.len()).collect();
        rank.sort_by_key(|&i| std::cmp::Reverse(self.people.get(i).copied().unwrap_or(0)));
        let mut out = vec![[cx, cy]; self.people.len()];
        for (r_i, &i) in rank.iter().enumerate() {
            let a = r_i as f32 * 2.399_963;
            let d = r * ((r_i as f32 + 0.5) / PEOPLE as f32).sqrt();
            if let Some(p) = out.get_mut(i) {
                *p = [cx + d * a.cos() * 1.25, cy + d * a.sin()];
            }
        }
        out
    }
    fn friend_mean(&self) -> f64 {
        self.end_sum / self.ends.max(1.)
    }
    fn own_mean(&self) -> f64 {
        self.head_sum / self.heads.max(1.)
    }
    fn wire(&mut self) {
        let mut stubs: Vec<usize> = self
            .people
            .iter()
            .enumerate()
            .flat_map(|(i, &k)| std::iter::repeat_n(i, k))
            .collect();
        for i in (1..stubs.len()).rev() {
            let j = self.dice.below(i + 1);
            stubs.swap(i, j);
        }
        let degree = self.people.clone();
        self.edges = stubs
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| (a, b))
            .collect();
        for &(a, b) in &self.edges {
            let (Some(&da), Some(&db)) = (degree.get(a), degree.get(b)) else {
                continue;
            };
            self.end_sum += (da + db) as f64;
            self.ends += 2.;
        }
        self.head_sum += degree.iter().sum::<usize>() as f64;
        self.heads += degree.len() as f64;
        self.wirings += 1;
    }
}
/// Newcomers who land together, by their friend counts, in the order they join: in no order
/// of their counts.
fn joining(mut new: Vec<usize>, dice: &mut Dice) -> Vec<usize> {
    new.sort_unstable();
    for i in (1..new.len()).rev() {
        let j = dice.below(i + 1);
        new.swap(i, j);
    }
    new
}

impl Model for Town {
    fn set(&mut self, v: &[f64]) {
        let s = [value(v, P, 0).round(), value(v, P, 1)];
        if s != self.settings {
            self.settings = s;
            self.friends.set(&s);
            self.poke();
        }
    }
    fn poke(&mut self) {
        self.people.clear();
        self.edges.clear();
        (self.ends, self.end_sum, self.heads, self.head_sum) = (0., 0., 0., 0.);
        self.wirings = 0;
    }
    fn switch(&mut self, i: usize, on: bool) {
        if i == 0 && on != self.on {
            self.on = on;
            self.poke();
        }
    }
    fn step(&mut self, dt: crate::Dt) {
        if !self.on {
            return;
        }
        // Each ball of a batch landed is a newcomer, its rights its friendships.
        let new: Vec<usize> = if self.friends.fall(dt) {
            let rights = self.friends.rights().into_iter();
            rights.filter(|k| *k >= 0.).map(|k| k as usize).collect()
        } else {
            Vec::new()
        };
        let new = joining(new, &mut self.dice);
        let arrived = !new.is_empty();
        self.people.extend(new);
        if self.people.len() > PEOPLE {
            let extra = self.people.len() - PEOPLE;
            self.people.drain(..extra);
        }
        // Wire only full towns, so every survey has the same number of people.
        if arrived && self.people.len() == PEOPLE {
            self.wire();
        }
    }
    fn observables(&self) -> Vec<Observable> {
        let [n, p] = self.settings;
        // While friends are drawn, no friendship's end, or no person, counted yet: no mean
        // measured.
        let of = |k: f64, o: Observable| o.waiting_if(self.on && k == 0.);
        vec![
            of(
                self.ends,
                Observable::new(ROW, self.friend_mean())
                    .word("people")
                    .against(self.law()),
            ),
            of(
                self.heads,
                Observable::new("own friends, mean", self.own_mean())
                    .word("people")
                    .against(n * p),
            ),
            Observable::new("towns wired", self.wirings as f64).word("towns"),
        ]
    }
    fn parts(&self) -> Vec<(&'static str, &dyn Model)> {
        vec![("binomial", &self.friends)]
    }
    fn spots(&self) -> Vec<Option<[f32; 2]>> {
        vec![Some([0.45, 0.45])]
    }
    crate::inside!(friends);
    fn draw(&self, s: &mut Stage) {
        // The sixty as people standing on a square, the most befriended in the middle and the
        // fewest at the edge (a sunflower's spiral by rank), each friendship a line between
        // two; colour from few friends (blue) to most (gold). A friendship's end mostly lands
        // in the crowded middle.
        let places = self.places();
        if self.people.len() == PEOPLE {
            for &(a, b) in &self.edges {
                if let (Some(&p), Some(&q)) = (places.get(a), places.get(b)) {
                    s.line(p, q, 0.0015, ink::COOL, 0.3, 0.);
                }
            }
        }
        let top = self.people.iter().copied().max().unwrap_or(1).max(1) as f32;
        let mut order: Vec<usize> = (0..self.people.len()).collect();
        order.sort_by_key(|&i| places.get(i).map_or(0, |p| (p[1] * 1e4) as i64));
        for i in order {
            let (Some(&k), Some(&at)) = (self.people.get(i), places.get(i)) else {
                continue;
            };
            let c = ink::mix(ink::COOL, ink::GOLD, k as f32 / top);
            kit::Figure::new([at[0], at[1] + 0.022], 0.05, c).draw(s);
        }
        s.tag(
            [0.1, 0.08],
            "Town of sixty, wired at random",
            ink::COOL,
            Anchor::Start,
        );
        let base = 0.8;
        let scale = 0.5 / (self.law() as f32 + 1.);
        for (j, (label, v, color)) in [
            ("Own friends", self.own_mean(), ink::COOL),
            ("A friend's friends", self.friend_mean(), ink::GOLD),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 1.05 + 0.25 * j as f32;
            s.rect(
                [x - 0.06, base - scale * v as f32],
                [x + 0.06, base],
                0.006,
                color,
                1.,
                0.,
            );
            s.tag([x, base + 0.05], crate::short(v), color, Anchor::Middle);
            s.tag([x, base + 0.1], label, ink::MUTED, Anchor::Middle);
        }
    }
    fn plot(&self) -> Plot {
        let [n, p] = self.settings;
        Plot {
            x: Axis::new("chance each becomes a friend", 0.1, 0.9).word("share"),
            y: Axis::new("friends", 0., 16.).word("people"),
            series: vec![
                Series::theory(
                    "a friend's friends, binomial moments",
                    Trace::Line,
                    (1..=9)
                        .map(|k| {
                            let q = k as f64 / 10.;
                            [q, n * q + 1. - q]
                        })
                        .collect(),
                ),
                Series::theory(
                    "own friends, binomial mean",
                    Trace::Line,
                    vec![[0.1, n * 0.1], [0.9, n * 0.9]],
                )
                .tinted(ink::COOL),
                Series::measured(
                    "a friend's friends",
                    Trace::Dots,
                    vec![[p, self.friend_mean()]],
                    ink::GOLD,
                ),
                Series::measured(
                    "own friends",
                    Trace::Dots,
                    vec![[p, self.own_mean()]],
                    ink::COOL,
                ),
            ],
        }
    }
}
pub const LENS: Lens = Lens {
    scale: Some(0),
    params: P,
    built_from: &["binomial"],
    switches: &[Switch::part("friend counts by chance", "binomial", &[ROW])],
    poke: Some("Wire again"),
    ..Lens::new(
        "friend-paradox",
        "Friends of friends in a random town",
        Level::Sociology,
        "8C",
        |seed| Box::new(Town::new(seed)),
    )
};
#[cfg(test)]
mod tests {
    use super::*;

    /// Newcomers who land together join in an order that their landing order does not set.
    #[test]
    fn newcomers_join_in_an_order_their_landing_does_not_set() {
        let landed = vec![3, 1, 4, 1, 5, 9, 2, 6];
        let mut backwards = landed.clone();
        backwards.reverse();
        let join = |v| joining(v, &mut Dice::new(7));
        assert_eq!(join(landed), join(backwards));
    }
    #[test]
    fn the_more_befriended_stand_nearer_the_middle_and_every_friendship_is_a_line() {
        let mut m = Town::new(9);
        for _ in 0..400 {
            m.step(crate::dt!(0.05));
        }
        assert_eq!(m.people.len(), PEOPLE);
        let places = m.places();
        let from_mid = |i: usize| {
            let p = places[i];
            ((p[0] - 0.45) / 1.25).hypot(p[1] - 0.48)
        };
        for a in 0..PEOPLE {
            for b in 0..PEOPLE {
                if m.people[a] > m.people[b] {
                    assert!(from_mid(a) < from_mid(b));
                }
            }
        }
        let mut stage = Stage::default();
        m.draw(&mut stage);
        let ties = stage
            .sprites
            .iter()
            .filter(|p| p.shape == crate::Shape::Line && p.color == ink::COOL && p.alpha == 0.3)
            .count();
        assert_eq!(ties, m.edges.len());
    }
    #[test]
    fn following_a_friendship_meets_more_friends_by_the_variance_over_the_mean() {
        let mut m = Town::new(7);
        for s in [[8., 0.5], [16., 0.2], [4., 0.9]] {
            m.set(&s);
            for _ in 0..3000 {
                m.step(crate::dt!(0.05));
            }
            let [n, p] = s;
            // The gap is the binomial's variance over its mean: 1 − p, whatever n.
            let gap = m.friend_mean() - m.own_mean();
            assert!((gap - (1. - p)).abs() < 0.08, "{s:?} {gap}");
            assert!(
                (m.own_mean() - n * p).abs() < 0.15,
                "{s:?} {}",
                m.own_mean()
            );
        }
    }
}
