//! Beats nobody has listed: where a kick, a snare and the time belong, and a
//! song's own choice among those places.

/// How much a kick is wanted on each sixteenth of a bar.
const KICKS: [f64; 16] = [
    3.0, 0.05, 0.25, 0.4, 0.12, 0.1, 0.55, 0.35, 0.4, 0.15, 0.65, 0.3, 0.1, 0.15, 0.55, 0.25,
];
/// Where a snare answers the backbeat, softly.
const PICKUPS: [usize; 6] = [15, 14, 7, 10, 2, 6];

/// Where the snare falls: on two and four, or on three.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feel {
    Back,
    Half,
}

impl Feel {
    fn beats(self) -> &'static [usize] {
        match self {
            Feel::Back => &[4, 12],
            Feel::Half => &[8],
        }
    }
}

fn text(bars: &[[char; 16]]) -> String {
    let bars: Vec<String> = bars.iter().map(|b| b.iter().collect()).collect();
    bars.join("|")
}

fn set(bar: &mut [char; 16], at: usize, c: char) {
    if let Some(x) = bar.get_mut(at) {
        *x = c;
    }
}

/// Two bars of kicks, about so many in each: the second says the first
/// again with one of them moved, never on the snare.
pub fn kicks(each: usize, feel: Feel, dice: &mut dyn FnMut() -> f64) -> String {
    let free = |i: usize, taken: &[usize], near: bool| {
        !feel.beats().contains(&i)
            && !taken.contains(&i)
            && (near || taken.iter().all(|t| t.abs_diff(i) > 1))
    };
    let mut one = |taken: &[usize], near: bool| -> Option<usize> {
        let all: Vec<(usize, f64)> = (KICKS.iter().copied().enumerate())
            .filter(|(i, _)| free(*i, taken, near))
            .collect();
        let mut at = dice() * all.iter().map(|x| x.1).sum::<f64>();
        for (i, w) in &all {
            at -= w;
            if at <= 0.0 {
                return Some(*i);
            }
        }
        all.last().map(|x| x.0)
    };
    let mut first: Vec<usize> = Vec::new();
    for k in 0..each.clamp(1, 8) {
        first.extend(one(&first, k == 2));
    }
    // (The one that is wanted least goes somewhere else.)
    let want = |i: &usize| KICKS.get(*i).copied().unwrap_or(0.0);
    let least = first
        .iter()
        .copied()
        .min_by(|a, b| want(a).total_cmp(&want(b)));
    let moved = one(&first, true);
    let mut second = first.clone();
    if first.len() > 1 {
        second.retain(|i| Some(*i) != least);
    }
    second.extend(moved);
    let bar = |hits: &[usize]| {
        let mut b = ['-'; 16];
        for i in hits {
            set(&mut b, *i, if *i == 0 || i % 4 == 2 { 'X' } else { 'x' });
        }
        b
    };
    text(&[bar(&first), bar(&second)])
}

/// Two bars of snare: the backbeat, and in the second something after it.
pub fn snares(feel: Feel, dice: &mut dyn FnMut() -> f64) -> String {
    let mut first = ['-'; 16];
    for i in feel.beats() {
        set(&mut first, *i, 'X');
    }
    let mut second = first;
    let soft = |b: &mut [char; 16], dice: &mut dyn FnMut() -> f64| {
        let at = PICKUPS.get((dice() * 6.0) as usize).copied().unwrap_or(15);
        if b.get(at) == Some(&'-') {
            set(b, at, 'x');
        }
    };
    if dice() < 0.4 {
        soft(&mut first, dice);
    }
    soft(&mut second, dice);
    // (Now and then the last one comes early, or late.)
    if dice() < 0.3 {
        let last = feel.beats().last().copied().unwrap_or(12);
        set(&mut second, last, '-');
        set(
            &mut second,
            if dice() < 0.6 { last - 2 } else { last + 1 },
            'X',
        );
    }
    text(&[first, second])
}

/// A bar, or two, of what keeps the time: every so many sixteenths, leant on
/// where the drummer leans, with a hole where he breathes.
pub fn ticks(dice: &mut dyn FnMut() -> f64) -> String {
    let every = match dice() {
        d if d < 0.14 => 4,
        d if d < 0.6 => 2,
        d if d < 0.8 => 3,
        _ => 1,
    };
    let lean = [4, 8, 6, 3]
        .get((dice() * 4.0) as usize)
        .copied()
        .unwrap_or(4);
    let off = if every == 4 && dice() < 0.5 { 2 } else { 0 };
    let hole = (dice() * 16.0) as usize;
    let mut bar = ['-'; 16];
    for i in (off..16).step_by(every) {
        let c = match () {
            () if i % lean == off % lean => 'X',
            () if every == 1 && i % 2 == 1 => 'o',
            () => 'x',
        };
        set(&mut bar, i, c);
    }
    if every < 4 && hole.is_multiple_of(every) && hole != 0 {
        set(&mut bar, hole, '-');
    }
    text(&[bar])
}

/// What a right hand does between two leans on the string.
const CELLS: [&str; 8] = [
    "X..", "X.x", "Xx.", "X.xx", "X...", "Xx..x", "X.x..", "XX..",
];
/// How long a riff is (sixteenths): never what divides its bars.
const LONG: [usize; 8] = [11, 13, 15, 17, 19, 21, 23, 29];

/// A riff in a length of its own: it leans on the bar somewhere new each
/// time round.
pub fn chug(dice: &mut dyn FnMut() -> f64) -> String {
    let long = LONG.get((dice() * 8.0) as usize).copied().unwrap_or(17);
    // (Two or three shapes of the hand, come back to: a riff, not a list.)
    let kinds = 2 + usize::from(dice() < 0.5);
    let hand: Vec<&str> = (0..kinds)
        .filter_map(|_| CELLS.get((dice() * 8.0) as usize).copied())
        .collect();
    let mut out = String::new();
    while out.len() < long {
        let k = (dice() * hand.len() as f64) as usize;
        out.push_str(hand.get(k).copied().unwrap_or("X.."));
    }
    out.truncate(long);
    out
}

/// The feet under a riff, for as many bars: every lean, and what of the
/// rest a foot would play, the same each time round.
pub fn feet(riff: &str, bars: usize, dice: &mut dyn FnMut() -> f64) -> String {
    let kept: Vec<char> = riff
        .chars()
        .map(|c| match c {
            'X' => 'X',
            'x' if dice() < 0.6 => 'x',
            _ => '-',
        })
        .collect();
    let all: Vec<char> = kept.iter().copied().cycle().take(16 * bars).collect();
    let bars: Vec<String> = all.chunks(16).map(|b| b.iter().collect()).collect();
    bars.join("|")
}
