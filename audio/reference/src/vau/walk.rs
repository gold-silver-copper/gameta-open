//! A form as a closed walk in a group: the switch-ups are the group's
//! generators, and the song is over when their product is nothing.
//!
//! The group acts on the degrees of the mode: x (a degree less one) goes to
//! εx + t, ε = ±1 (mirrored about the tonic or not), t mod 7 (moved so many
//! steps of the mode). These are the symmetries of a heptagon, the dihedral
//! group of order 14. A song is given a few of them as its switch-ups; each
//! section is the one before it moved by one of those, never undoing the
//! last, never home until the end, and the walk is closed: the last section
//! is the first again, exactly, because the switch-ups multiply to nothing.
//! What switch-ups a song has decides its graph, and so how long it can be
//! and how far from home it can get.

/// Steps of the mode.
pub const N: i64 = 7;

/// x -> εx + t.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Turn {
    pub t: i64,
    pub flip: bool,
}

impl Turn {
    pub const HOME: Turn = Turn { t: 0, flip: false };

    pub fn new(t: i64, flip: bool) -> Self {
        Turn {
            t: t.rem_euclid(N),
            flip,
        }
    }

    /// (What it does to a degree; the world does it, in eval.)
    #[cfg(test)]
    pub fn apply(self, x: i64) -> i64 {
        (if self.flip { -x } else { x } + self.t).rem_euclid(N)
    }

    /// `self`, then `next`.
    pub fn then(self, next: Turn) -> Turn {
        let e = if next.flip { -self.t } else { self.t };
        Turn::new(e + next.t, self.flip != next.flip)
    }

    pub fn inverse(self) -> Turn {
        Turn::new(if self.flip { self.t } else { -self.t }, self.flip)
    }

    /// The shift as written: the nearest way round, -3..3.
    pub fn shift(self) -> i64 {
        if self.t > N / 2 { self.t - N } else { self.t }
    }

    pub fn index(self) -> usize {
        (self.t + if self.flip { N } else { 0 }) as usize
    }
}

/// How many switch-ups each element is from home.
pub fn distances(gens: &[Turn]) -> [usize; 14] {
    let mut d = [usize::MAX; 14];
    let mut queue = std::collections::VecDeque::from([Turn::HOME]);
    if let Some(h) = d.get_mut(0) {
        *h = 0;
    }
    while let Some(g) = queue.pop_front() {
        let here = d.get(g.index()).copied().unwrap_or(0);
        for s in gens {
            let n = g.then(*s);
            if let Some(x) = d.get_mut(n.index())
                && *x == usize::MAX
            {
                *x = here + 1;
                queue.push_back(n);
            }
        }
    }
    d
}

/// The switch-ups and their undoings, none of them nothing, each once.
pub fn symmetric(gens: &[Turn]) -> Vec<Turn> {
    let mut out: Vec<Turn> = Vec::new();
    for g in gens.iter().flat_map(|g| [*g, g.inverse()]) {
        if g != Turn::HOME && !out.contains(&g) {
            out.push(g);
        }
    }
    out
}

/// A closed walk of `steps` switch-ups from home, as the element each
/// section is at (`steps + 1` of them, home first and last): never home
/// between, never straight back to where it just was, as few elements twice
/// as can be; the switch-ups tried in an order `order` turns. None if the
/// graph has no such walk.
pub fn closed(gens: &[Turn], steps: usize, order: u64) -> Option<Vec<Turn>> {
    let gens = symmetric(gens);
    if gens.is_empty() || steps < 2 {
        return None;
    }
    let dist = distances(&gens);
    let k = gens.len();
    let turned: Vec<Turn> = (0..k)
        .filter_map(|i| gens.get((i + order as usize) % k).copied())
        .collect();
    for again in 0..=steps {
        let mut path = vec![Turn::HOME];
        let mut budget = 200_000u32;
        if search(&turned, &dist, steps, again, &mut path, &mut budget) {
            return Some(path);
        }
    }
    None
}

fn search(
    gens: &[Turn],
    dist: &[usize; 14],
    steps: usize,
    again: usize,
    path: &mut Vec<Turn>,
    budget: &mut u32,
) -> bool {
    if *budget == 0 {
        return false;
    }
    *budget -= 1;
    let Some(now) = path.last().copied() else {
        return false;
    };
    let left = steps + 1 - path.len();
    if left == 0 {
        return now == Turn::HOME;
    }
    let before = path.len().checked_sub(2).and_then(|i| path.get(i)).copied();
    // (Turned a little each section, so neighbours start differently.)
    let k = gens.len();
    for i in 0..k {
        let Some(s) = gens.get((i + path.len()) % k) else {
            continue;
        };
        let next = now.then(*s);
        let far = dist.get(next.index()).copied().unwrap_or(usize::MAX);
        if Some(next) == before || far > left - 1 {
            continue;
        }
        if next == Turn::HOME && left > 1 {
            continue;
        }
        let seen = path.iter().filter(|p| **p == next).count();
        let twice: usize = repeats(path);
        if seen > 0 && next != Turn::HOME && twice + 1 > again {
            continue;
        }
        path.push(next);
        if search(gens, dist, steps, again, path, budget) {
            return true;
        }
        path.pop();
    }
    false
}

/// How many sections are somewhere it has already been (home at the end
/// not counted).
pub fn repeats(path: &[Turn]) -> usize {
    let path = match path {
        [between @ .., Turn::HOME] if !between.is_empty() => between,
        _ => path,
    };
    let mut seen = Vec::new();
    let mut n = 0;
    for p in path {
        if seen.contains(p) {
            n += 1;
        } else {
            seen.push(*p);
        }
    }
    n
}

/// The walk nearest to `steps` long the graph allows, 4..=20 (the longer
/// of two as near); none if it allows none of them.
pub fn nearest(gens: &[Turn], steps: usize, order: u64) -> Option<Vec<Turn>> {
    let mut tries: Vec<usize> = (4..=20).collect();
    tries.sort_by_key(|s| (s.abs_diff(steps), std::cmp::Reverse(*s)));
    (tries.into_iter()).find_map(|s| closed(gens, s, order))
}
