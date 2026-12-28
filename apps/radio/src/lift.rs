//! Whoever asks for the next song out of something loud falls into its quiet
//! opening. So that one begins lifted, by as much as its [`Sheet`] says, and the
//! lift goes away by itself before anything loud comes ([`Sheet::lifted`]).
//!   It only ever goes down. What is loud in the opening itself is seen while it is
//! still in the ring, and the lift has given way by the time it is heard; it does not
//! come back, so nothing pumps. And what its sheet says is only reckoned: it is never
//! lifted over what was heard just before it.
//!
//! [`Sheet`]: crate::Sheet
//! [`Sheet::lifted`]: crate::Sheet::lifted

/// No sample is lifted over this (dB). (One that is over it by itself stays as it is.)
pub const CEILING: f32 = -1.0;
/// How much sound there has to be in hand for a whole lift (seconds): with less of it
/// a lift might have to give way at once, and is that much smaller.
const SIGHT: f64 = 0.1;

/// Scratch.
pub static TRACE: std::sync::Mutex<Vec<(u64, f32, f32, f32)>> = std::sync::Mutex::new(Vec::new());

/// From engine frame `from` so many `db` up, and none by `until`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lift {
    pub from: u64,
    pub until: u64,
    pub db: f32,
}

/// Seconds over which it is heard how loud a song is.
const HEARD: f64 = 1.0;

/// What a block in the ring says of itself: how far it can be lifted (dB), and its
/// power.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Block {
    pub room: f32,
    pub power: f32,
}

impl Block {
    pub fn of(block: &[f32]) -> Block {
        let peak = block.iter().fold(1e-6f32, |m, x| m.max(x.abs()));
        let power = block.iter().map(|x| x * x).sum::<f32>() / block.len().max(1) as f32;
        Block {
            room: (CEILING - 20.0 * peak.log10()).max(0.0),
            power,
        }
    }
}

pub fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// A lift as it is heard: which, and how much of it is left (dB); how loud it is of
/// late, and how loud the song before it was (powers).
#[derive(Clone, Copy, Debug, Default)]
pub struct Lifted {
    lift: Lift,
    pub left: f32,
    heard: f32,
    before: f32,
    /// Whether it begins: nothing of it was heard yet.
    begins: bool,
}

impl Lifted {
    /// Frame `n` is heard next, and there are so many `seconds` in hand: the lift that
    /// was said last takes over where its song begins.
    pub fn hears(&mut self, said: Lift, n: u64, seconds: f64) {
        if said.from != self.lift.from && n >= said.from {
            self.lift = said;
            self.left = said.db * (seconds / SIGHT).min(1.0) as f32;
            (self.before, self.begins) = (self.heard, true);
        }
    }

    /// So many `seconds` of a block are heard, as it is in the ring.
    pub fn heard(&mut self, power: f32, seconds: f64) {
        let share = (seconds / HEARD).min(1.0) as f32;
        self.heard += share * (power - self.heard);
    }

    /// The lift at frame `n`, and `frames` later: on its way down, and under what each
    /// block in hand (and where it begins) leaves of it by then; and what is in hand,
    /// lifted, is no louder than the song before it was.
    pub fn over(
        &mut self,
        n: u64,
        frames: u64,
        hand: impl Iterator<Item = (u64, Block)>,
    ) -> (f32, f32) {
        let Lift { from, until, db } = self.lift;
        let still = until.saturating_sub(n + frames) as f32;
        let line = db * still / until.saturating_sub(from).max(1) as f32;
        let (mut now, mut then) = (self.left, self.left.min(line));
        let (mut power, mut blocks, mut last) = (0.0, 0.0, 0);
        for (at, block) in hand {
            let off = at.saturating_sub(n);
            if off == 0 {
                now = now.min(block.room);
            }
            let share = frames as f32 / off.max(frames) as f32;
            then = then.min(self.left - (self.left - block.room).max(0.0) * share);
            (power, blocks, last) = (power + block.power, blocks + 1.0, off);
        }
        let loud = power / f32::max(blocks, 1.0);
        let under = 10.0 * (self.before.max(1e-12) / loud.max(1e-12)).log10();
        let under = under.max(0.0);
        // (As it begins the sound dips anyway.)
        if std::mem::take(&mut self.begins) {
            now = now.min(under);
        }
        let share = frames as f32 / last.max(frames) as f32;
        then = then.min(self.left - (self.left - under).max(0.0) * share);
        then = then.min(now);
        self.left = then;
        TRACE.lock().unwrap().push((n, now, then, line));
        (now, then)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 44_100.0;
    const BLOCK: u64 = 64;
    /// How much is in the ring, in blocks.
    const HAND: usize = 96;

    /// The lift over each block of an opening whose blocks have these rooms.
    fn heard(lift: Lift, rooms: &[f32], hand: usize) -> Vec<(f32, f32)> {
        let blocks: Vec<Block> = (rooms.iter())
            .map(|r| Block {
                room: *r,
                power: 0.001,
            })
            .collect();
        out_of(0.1, lift, &blocks, hand)
    }

    /// The same, after a song of such a power.
    fn out_of(before: f32, lift: Lift, all: &[Block], hand: usize) -> Vec<(f32, f32)> {
        let mut lifted = Lifted::default();
        lifted.heard(before, HEARD);
        let at = |k: usize| lift.from + k as u64 * BLOCK;
        (0..all.len())
            .map(|k| {
                let there = &all[k..all.len().min(k + hand)];
                let ahead = there.len() as u64 * BLOCK;
                lifted.hears(lift, at(k), ahead as f64 / RATE);
                let blocks = there.iter().enumerate().map(|(i, r)| (at(k + i), *r));
                lifted.over(at(k), BLOCK, blocks)
            })
            .collect()
    }

    /// It only goes down, evenly, and is nothing where the first loud scene begins;
    /// where a peak comes it has given way before, over what is in hand, and for good.
    #[test]
    fn a_lift_goes_down_and_under_every_peak() {
        let blocks = 4000;
        let lift = Lift {
            from: 7 * BLOCK,
            until: (7 + 3000) * BLOCK,
            db: 4.0,
        };
        let mut rooms = vec![20.0; blocks];
        (rooms[900], rooms[1500], rooms[1501]) = (1.5, 0.0, 6.0);
        let plain = heard(lift, &vec![20.0; blocks], HAND);
        let given = heard(lift, &rooms, HAND);
        for all in [&plain, &given] {
            assert_eq!(all[0].0, 4.0);
            assert!(all.iter().all(|b| b.1 <= b.0));
            assert!(all.windows(2).all(|w| w[1].0 <= w[0].1));
            assert!(all[2999].1 == 0.0 && all[3000..].iter().all(|b| *b == (0.0, 0.0)));
            // (Nowhere faster than all of it in what is in hand.)
            assert!(all.iter().all(|b| b.0 - b.1 <= 1.5 * 4.0 / HAND as f32));
        }
        assert!(given.iter().zip(&rooms).all(|(b, room)| b.0 <= *room));
        // (Planted: with no lift that gives way it would have gone over.)
        assert!(plain.iter().zip(&rooms).any(|(b, room)| b.0 > *room));
        assert!(plain[700] == given[700] && given[1000].0 <= 1.5);
        assert!(given[1500..].iter().all(|b| *b == (0.0, 0.0)));
    }

    /// With little in hand it begins smaller; and a peak in the first block is under
    /// the ceiling all the same.
    #[test]
    fn a_lift_begins_smaller_with_little_in_hand() {
        let lift = Lift {
            from: 64,
            until: 64_000,
            db: 4.0,
        };
        let half = (0.5 * SIGHT * RATE) as usize / BLOCK as usize;
        let began = heard(lift, &[20.0; 500], half)[0].0;
        assert!((1.8..2.1).contains(&began), "{began}");
        assert_eq!(heard(lift, &[0.5; 500], HAND)[0].0, 0.5);
        let block = Block::of(&[0.0, -0.5, 0.25]);
        assert!((block.room - 5.02).abs() < 0.01 && Block::of(&[1.0]).room == 0.0);
        assert!(0.5 * gain(block.room) < gain(CEILING) + 1e-4);
    }

    /// Whatever its sheet has reckoned: an opening as loud as the song before it is not
    /// lifted, and one that grows as loud is let down by then, smoothly.
    #[test]
    fn nothing_is_lifted_over_what_was_heard_before_it() {
        let lift = Lift {
            from: 64,
            until: 640_000,
            db: 4.0,
        };
        let (quiet, loud) = (0.001, 0.05);
        let block = |power: f32| Block { room: 20.0, power };
        let at_once = out_of(loud, lift, &vec![block(loud); 400], HAND);
        assert!(at_once.iter().all(|b| *b == (0.0, 0.0)), "{at_once:?}");
        let mut grows = vec![block(quiet); 1000];
        grows[500..].fill(block(loud));
        let grown = out_of(loud, lift, &grows, HAND);
        assert!(grown[300].0 > 3.5 && grown[900].0 < 0.1, "{:?}", grown[900]);
        assert!(grown.iter().all(|b| b.0 - b.1 < 0.2));
    }
}
