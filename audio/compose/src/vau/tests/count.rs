//! How the hands of a song move from chord to chord, counted: what a listener
//! told of the chords that were "a chord button slid about". Kept apart from
//! the laws that ask it, so that it can be run by itself.

/// A note as it sounds, and whether the page named it as one of a chord.
#[derive(Clone, Debug)]
pub struct Tone {
    pub who: String,
    pub at: f64,
    pub end: f64,
    pub pitch: i32,
    pub chord: bool,
    /// Which scene of its song it begins in.
    pub scene: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Count {
    /// Bars that begin with a chord, and those of them with nothing else.
    pub bars: usize,
    pub one_strike: usize,
    /// Bar lines with a chord on them that is not the last bar's.
    pub lines: usize,
    pub lines_one_way: usize,
    pub lines_root: usize,
    pub lines_far: Vec<f64>,
    /// Chords that change, wherever they are struck.
    pub changes: usize,
    pub one_way: usize,
    pub far: Vec<f64>,
    /// The same without the lowest voice where nobody plays a bass: that is
    /// one then, and goes as they do.
    pub led: Vec<f64>,
    /// Strikes, and those with mud in them.
    pub strikes: usize,
    pub mud: usize,
    /// How high the hands are, strike by strike.
    pub height: Vec<f64>,
    /// Bars of a tune over a chord; those in which a voice has the tune's own
    /// note, and those in which the tune is in the midst of the chord.
    pub sung: f64,
    pub doubled: f64,
    pub covered: f64,
    /// And those with a voice over the tune and near it.
    pub masked: f64,
    /// Bars of a chord over somebody who has the bottom, and those in which
    /// its lowest note is under him.
    pub based: f64,
    pub under: f64,
    /// Strikes with nobody at the bottom, and those on the chord's root; and
    /// the same of the first of all, if nobody is there yet.
    pub bare: usize,
    pub rooted: usize,
    pub first: usize,
    pub first_rooted: usize,
    /// Strikes on another note than the root with nobody at all under it: a
    /// chord turned round, whoever is thought to be the bass.
    pub turned: usize,
}

type Hand = Vec<i32>;

fn one_way(a: &Hand, b: &Hand) -> bool {
    let ways: Vec<i32> = a.iter().zip(b).map(|(a, b)| (b - a).signum()).collect();
    a.len() == b.len() && ways.windows(2).all(|w| w[0] == w[1])
}

fn far(a: &Hand, b: &Hand) -> Option<f64> {
    let sum: i32 = a.iter().zip(b).map(|(a, b)| (b - a).abs()).sum();
    (a.len() == b.len()).then(|| f64::from(sum) / a.len() as f64)
}

/// A triad in root position, as close as it goes (or a seventh on one).
fn root_position(h: &Hand) -> bool {
    h.windows(2).take(2).all(|w| matches!(w[1] - w[0], 3 | 4))
}

fn classes(h: &Hand) -> u16 {
    h.iter().fold(0, |t, p| t | 1 << p.rem_euclid(12))
}

pub fn mean(all: &[f64]) -> f64 {
    all.iter().sum::<f64>() / all.len().max(1) as f64
}

pub fn share(n: usize, of: usize) -> f64 {
    n as f64 / of.max(1) as f64
}

impl Count {
    pub fn add(&mut self, o: &Count) {
        self.bars += o.bars;
        self.one_strike += o.one_strike;
        self.lines += o.lines;
        self.lines_one_way += o.lines_one_way;
        self.lines_root += o.lines_root;
        self.lines_far.extend(&o.lines_far);
        self.changes += o.changes;
        self.one_way += o.one_way;
        self.far.extend(&o.far);
        self.led.extend(&o.led);
        self.strikes += o.strikes;
        self.mud += o.mud;
        self.height.extend(&o.height);
        self.sung += o.sung;
        self.doubled += o.doubled;
        self.covered += o.covered;
        self.masked += o.masked;
        self.based += o.based;
        self.under += o.under;
        self.bare += o.bare;
        self.rooted += o.rooted;
        self.first += o.first;
        self.first_rooted += o.first_rooted;
        self.turned += o.turned;
    }

    /// The hands of `who` in a song whose bars are `bar` long, `page` the same
    /// song as it is written: there a chord's lowest note is its root. `hands`
    /// are those who hold chords in it.
    pub fn of(all: &[Tone], page: &[Tone], hands: &[String], who: &str, bar: f64) -> Count {
        let mut out = Count::default();
        let mut own: Vec<&Tone> = all.iter().filter(|t| t.who == who && t.chord).collect();
        own.sort_by(|a, b| a.at.total_cmp(&b.at).then(a.pitch.cmp(&b.pitch)));
        let strikes: Vec<(f64, f64, Hand)> = (own.chunk_by(|a, b| a.at == b.at))
            .map(|s| {
                let end = s.iter().map(|t| t.end).fold(0.0, f64::max);
                (s[0].at, end, s.iter().map(|t| t.pitch).collect())
            })
            .collect();
        // Bar by bar.
        let bar_of = |at: f64| ((at + 1e-6) / bar).floor() as i64;
        let mut before: Option<(i64, Hand)> = None;
        for now in strikes.chunk_by(|a, b| bar_of(a.0) == bar_of(b.0)) {
            let n = bar_of(now[0].0);
            if before.as_ref().is_some_and(|b| b.0 < n - 1) {
                before = None;
            }
            let on_it = (now[0].0 - n as f64 * bar).abs() < 1e-3;
            if !on_it || now[0].2.len() < 3 {
                if let Some(b) = &mut before {
                    b.0 = n;
                }
                continue;
            }
            let hand = &now[0].2;
            out.bars += 1;
            out.one_strike += usize::from(now.len() == 1);
            if let Some((_, was)) = before.filter(|b| b.1 != *hand) {
                out.lines += 1;
                out.lines_one_way += usize::from(one_way(&was, hand));
                out.lines_root += usize::from(root_position(hand));
                out.lines_far.extend(far(&was, hand));
            }
            before = Some((n, hand.clone()));
        }
        // Strike by strike.
        let tune: Vec<&Tone> = all.iter().filter(|t| t.who != who && !t.chord).collect();
        let full = strikes.iter().filter(|s| s.2.len() >= 3);
        let full: Vec<_> = full.collect();
        let scene = |at: f64| own.iter().find(|t| t.at == at).map_or(0, |t| t.scene);
        let mut lows: std::collections::BTreeMap<usize, Vec<&Tone>> = Default::default();
        for s in &full {
            lows.entry(scene(s.0)).or_insert_with_key(|k| {
                let low = low_ones(page, *k, hands, who);
                all.iter().filter(|t| low.contains(&t.who)).collect()
            });
        }
        let others: Vec<&Tone> = all.iter().filter(|t| t.who != who).collect();
        let root = |at: f64| {
            let there = page
                .iter()
                .filter(|t| t.who == who && t.chord && t.at == at);
            there.map(|t| t.pitch).min().unwrap_or(0).rem_euclid(12)
        };
        let mut alone = Vec::with_capacity(full.len());
        for (k, s) in full.iter().enumerate() {
            let over: Vec<&&Tone> = (lows[&scene(s.0)].iter())
                .filter(|t| t.at < s.1 && t.end > s.0)
                .collect();
            let mut cuts: Vec<f64> = over.iter().flat_map(|t| [t.at, t.end]).collect();
            cuts.retain(|c| *c > s.0 && *c < s.1);
            cuts.extend([s.0, s.1]);
            cuts.sort_by(f64::total_cmp);
            let (mut based, mut under) = (0.0, 0.0);
            for w in cuts.windows(2).filter(|w| w[1] > w[0]) {
                let there = over.iter().filter(|t| t.at <= w[0] && t.end >= w[1]);
                if let Some(b) = there.map(|t| t.pitch).min() {
                    based += w[1] - w[0];
                    under += if s.2[0] < b { w[1] - w[0] } else { 0.0 };
                }
            }
            out.based += based;
            out.under += under;
            let stands = s.2[0].rem_euclid(12) == root(s.0);
            let below = |t: &&Tone| t.at < s.1 && t.end > s.0 && t.pitch < s.2[0];
            out.turned += usize::from(!stands && !others.iter().any(below));
            alone.push(based < 0.5 * (s.1 - s.0));
            if based < 0.5 * (s.1 - s.0) {
                out.bare += 1;
                out.rooted += usize::from(stands);
            }
            if k == 0 && based < 0.5 * (s.1 - s.0) {
                out.first += 1;
                out.first_rooted += usize::from(stands);
            }
        }
        for s in &full {
            let over = tune.iter().filter(|t| t.at < s.1 && t.end > s.0);
            for t in over.filter(|t| t.pitch >= 52) {
                let time = t.end.min(s.1) - t.at.max(s.0);
                let within = s.2[0] < t.pitch && t.pitch < s.2[s.2.len() - 1];
                let near = s.2.iter().any(|p| (1..=7).contains(&(p - t.pitch)));
                out.sung += time;
                out.masked += time * f64::from(u8::from(near));
                out.doubled += time * f64::from(u8::from(s.2.contains(&t.pitch)));
                out.covered += time * f64::from(u8::from(within));
            }
            out.strikes += 1;
            out.height
                .push(f64::from(s.2.iter().sum::<i32>()) / s.2.len() as f64);
            out.mud += usize::from(s.2.windows(2).any(|w| w[1] - w[0] < 5 && w[0] < 48));
        }
        for (w, bare) in full.windows(2).zip(alone.iter().skip(1)) {
            if classes(&w[0].2) != classes(&w[1].2) && w[1].0 - w[0].1 <= bar {
                out.changes += 1;
                out.one_way += usize::from(one_way(&w[0].2, &w[1].2));
                out.far.extend(far(&w[0].2, &w[1].2));
                let over = usize::from(*bare);
                out.led
                    .extend(far(&w[0].2[over..].to_vec(), &w[1].2[over..].to_vec()));
            }
        }
        out
    }
}

/// Who plays under g in a scene, and lower than `own`, and is no chord hand:
/// a bass, a guitar on its low fifths, a tuba on the roots of the chords.
fn low_ones(
    page: &[Tone],
    scene: usize,
    hands: &[String],
    own: &str,
) -> std::collections::BTreeSet<String> {
    let mut all: std::collections::BTreeMap<&str, (f64, f64)> = Default::default();
    let mut struck: std::collections::BTreeMap<(&str, u64), usize> = Default::default();
    for t in page.iter().filter(|t| t.scene == scene) {
        let (sum, time) = all.entry(&t.who).or_default();
        *sum += f64::from(t.pitch) * (t.end - t.at);
        *time += t.end - t.at;
        if t.chord && hands.contains(&t.who) {
            *struck.entry((&t.who, t.at.to_bits())).or_default() += 1;
        }
    }
    let holds = |who: &str| struck.iter().any(|((w, _), n)| *w == who && *n >= 3);
    let mean = |(sum, time): &(f64, f64)| sum / time.max(1e-9);
    let least = all.get(own).map_or(55.0, |a| mean(a).min(55.0));
    (all.iter())
        .filter(|(w, a)| mean(a) < least && !holds(w))
        .map(|(w, _)| (*w).to_owned())
        .collect()
}

impl std::fmt::Display for Count {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let per = |n, of| 100.0 * share(n, of);
        write!(
            f,
            "bar lines {:5}: one way {:3.0} % root position {:3.0} % far {:.1} | one strike a bar {:3.0} % | changes {:5}: one way {:3.0} % far {:.1} ({:.1}) | strikes {:5}: mud {:.0} % | the tune's own note {:.0} % among them {:.0} % close over it {:.0} % | at {:.1} | under the bass {:.1} % | no bass {:4}: on its root {:3.0} % | begins so {} of {} | turned round {:.1} %",
            self.lines,
            per(self.lines_one_way, self.lines),
            per(self.lines_root, self.lines),
            mean(&self.lines_far),
            per(self.one_strike, self.bars),
            self.changes,
            per(self.one_way, self.changes),
            mean(&self.far),
            mean(&self.led),
            self.strikes,
            per(self.mud, self.strikes),
            100.0 * self.doubled / self.sung.max(1e-9),
            100.0 * self.covered / self.sung.max(1e-9),
            100.0 * self.masked / self.sung.max(1e-9),
            mean(&self.height),
            100.0 * self.under / self.based.max(1e-9),
            self.bare,
            per(self.rooted, self.bare),
            self.first_rooted,
            self.first,
            per(self.turned, self.strikes),
        )
    }
}
