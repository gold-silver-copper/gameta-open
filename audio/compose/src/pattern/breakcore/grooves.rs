//! The drum families that are written, not copied off a record: each a
//! drummer's groove over two bars with this drummer's habits (strokes he
//! may or may not play, each drawn), in the manner of the doom crawl, trap,
//! half time, rhythmic noise and the gravity blast.

use super::{BcGroup, D, Hit};
use crate::pattern::draw::Takes;
use crate::pattern::time::Refused;
use synth::instruments::node::Drum;

/// How hard: an accent, a stroke, a soft one, a ghost.
const A: f64 = 1.0;
const M: f64 = 0.72;
const S: f64 = 0.45;
const G: f64 = 0.3;

/// What a groove is written into, and what its draws are salted with.
struct Groove<'a> {
    t: &'a Takes<BcGroup>,
    salt: i64,
    hits: Vec<Hit>,
}

impl Groove<'_> {
    fn hit(&mut self, step: i64, piece: Drum, loud: f64) {
        self.hits.push(Hit {
            step,
            piece,
            loud,
            late: 0,
        });
    }

    /// A stroke `late` eighths of a sixteenth off its sixteenth.
    fn off(&mut self, step: i64, piece: Drum, loud: f64, late: i64) {
        self.hits.push(Hit {
            step,
            piece,
            loud,
            late,
        });
    }

    /// The sixteenths of `habits` this drummer plays, each by its chance.
    fn habit(&self, at: i64, habits: &[(i64, f64)]) -> Vec<i64> {
        (habits.iter())
            .filter(|(s, p)| self.t.chance(D::Habit, self.salt + at * 100 + s, *p))
            .map(|(s, _)| *s)
            .collect()
    }

    /// One of `among`, by weight (keys their places).
    fn one<T: Copy>(&self, at: i64, among: &[(T, u32)]) -> Result<T, Refused> {
        let keyed: Vec<(usize, u32)> = (0..among.len())
            .filter_map(|i| among.get(i).map(|x| (i, x.1)))
            .collect();
        let i = *self.t.pick(D::Habit, self.salt + at, &keyed)?;
        among
            .get(i)
            .map(|x| x.0)
            .ok_or_else(|| Refused("a habit drawn and gone".into()))
    }

    fn chance(&self, at: i64, p: f64) -> bool {
        self.t.chance(D::Habit, self.salt + at, p)
    }

    fn drop(&mut self, step: i64, piece: Drum) {
        self.hits.retain(|h| h.step != step || h.piece != piece);
    }
}

/// `n` strokes spread as evenly as sixteenths let over a bar, from `from`.
fn spread(n: i64, from: i64) -> Vec<i64> {
    (0..n).map(|k| (from + (16 * k + n / 2) / n) % 16).collect()
}

/// The doom crawl: a wash of ride (or crash, or china) on the quarters,
/// heavier on the halves; the kick on one and a few of the drummer's own;
/// one snare in two bars, on its first beat, laid back and flammed; now
/// and then the floor tom walking into the turn.
fn doom(g: &mut Groove<'_>) -> Result<(), Refused> {
    let wash = g.one(1, &[(Drum::Ride, 2), (Drum::Crash, 1), (Drum::China, 1)])?;
    for s in (0..32).step_by(4) {
        g.hit(s, wash, if s % 8 == 0 { M } else { S });
    }
    g.hit(0, Drum::Kick, A);
    for k in g.habit(2, &[(2, 0.3), (3, 0.3), (6, 0.25), (10, 0.3), (24, 0.35)]) {
        g.hit(k, Drum::Kick, M);
    }
    let back = g.one(3, &[(1i64, 1), (2, 2), (3, 1)])?;
    g.off(16, Drum::Snare, A, back);
    g.off(16, Drum::Snare, S, back - 1);
    if g.chance(4, 0.5) {
        for (k, v) in [(28, S), (29, S), (30, M), (31, M)] {
            g.hit(k, Drum::FloorTom, v);
        }
    }
    Ok(())
}

/// Trap: the hats in eighths, their rolls inside a sixteenth in
/// thirty-seconds or triplets twice a bar; the kick on one and the
/// drummer's own after it; snare and clap on three; now and then an open
/// hat where a hat was.
fn trap(g: &mut Groove<'_>) -> Result<(), Refused> {
    for s in (0..32).step_by(2) {
        g.hit(s, Drum::Hat, if s % 4 == 0 { M } else { S });
    }
    let kicks = [
        g.habit(
            5,
            &[
                (3, 0.3),
                (6, 0.35),
                (7, 0.3),
                (10, 0.5),
                (11, 0.4),
                (14, 0.3),
            ],
        ),
        g.habit(
            6,
            &[
                (3, 0.3),
                (6, 0.3),
                (10, 0.4),
                (11, 0.4),
                (13, 0.3),
                (15, 0.35),
            ],
        ),
    ];
    for (o, kicks) in [0i64, 16].into_iter().zip(kicks) {
        g.hit(o, Drum::Kick, A);
        for k in kicks {
            g.hit(o + k, Drum::Kick, M);
        }
        g.hit(o + 8, Drum::Snare, A);
        g.hit(o + 8, Drum::Clap, M);
        for r in 0..2 {
            let at = o + 2 * g.one(
                10 + o + r,
                &[(0i64, 1), (1, 1), (2, 1), (3, 1), (5, 1), (6, 1), (7, 1)],
            )?;
            let three = g.chance(20 + o + r, 0.4);
            if three {
                g.off(at, Drum::Hat, S, 3);
                g.off(at, Drum::Hat, S, 5);
            } else {
                g.off(at, Drum::Hat, S, 4);
            }
        }
    }
    if g.chance(7, 0.5) {
        let at = g.one(8, &[(14i64, 1), (30, 1), (22, 1)])?;
        g.drop(at, Drum::Hat);
        g.hit(at, Drum::OpenHat, M);
    }
    Ok(())
}

/// Half time: the kick on one, the snare on three, the hats on the
/// off-beat eighths, an open hat closing each bar; the drummer's ghosts;
/// a kick late in the first bar; two pushed into the second.
fn half_time(g: &mut Groove<'_>) -> Result<(), Refused> {
    for s in (0..32).filter(|s| s % 4 == 2 && *s != 14) {
        g.hit(s, Drum::Hat, if s == 6 { M } else { S });
    }
    let ghosts = g.habit(9, &[(5, 0.3), (13, 0.4), (15, 0.3), (7, 0.2)]);
    for o in [0i64, 16] {
        g.hit(o, Drum::Kick, A);
        g.hit(o + 8, Drum::Snare, A);
        g.hit(o + 14, Drum::OpenHat, S);
        for k in &ghosts {
            g.hit(o + k, Drum::Ghost, G);
        }
    }
    let late = g.one(11, &[(10i64, 1), (11, 1), (12, 1)])?;
    g.hit(late, Drum::Kick, M);
    for (at, among) in [(12, [(3i64, 1), (6, 1)]), (13, [(14, 1), (15, 1)])] {
        let k = 16 + g.one(at, &among)?;
        g.drop(k, Drum::Ghost);
        g.hit(k, Drum::Kick, M);
    }
    Ok(())
}

/// Rhythmic noise: a distorted kick on every beat, chinas in a syncopated
/// figure that repeats like a machine, one noise burst on the snare late
/// in the bar, rattling in the last; nothing swung, nothing soft.
fn noise(g: &mut Groove<'_>) -> Result<(), Refused> {
    let figure = g.one(
        14,
        &[
            ([3i64, 6, 11, 14], 1),
            ([3, 7, 11, 14], 1),
            ([3, 5, 11, 13], 1),
            ([3, 9, 11, 15], 1),
        ],
    )?;
    let extra = g.one(
        15,
        &[(None, 2), (Some(14i64), 1), (Some(10), 1), (Some(15), 1)],
    )?;
    let burst = g.one(16, &[(12i64, 2), (13, 1), (15, 1)])?;
    for o in [0i64, 16] {
        for k in [0, 4, 8, 12] {
            g.hit(o + k, Drum::Kick, A);
        }
        if let Some(e) = extra.filter(|e| !figure.contains(e)) {
            g.hit(o + e, Drum::Kick, M);
        }
        for (n, s) in figure.iter().enumerate() {
            g.hit(o + s, Drum::China, if n == 0 { A } else { M });
        }
        g.hit(o + burst, Drum::Snare, A);
        // (A backbeat on beat two: with the burst alone, one snare a bar,
        // the break sat under its sub.)
        g.hit(o + 4, Drum::Snare, M);
    }
    for late in [3, 5] {
        g.off(16 + burst, Drum::Snare, M, late);
    }
    Ok(())
}

/// The gravity blast: the snare on every sixteenth (accented where the
/// wrist turns), pulled a thirty-second behind; the kick under it but where
/// the drummer breathes; a cymbal line spread over the bar.
fn gravity(g: &mut Groove<'_>) -> Result<(), Refused> {
    let cymbal = g.one(17, &[(Drum::China, 2), (Drum::Crash, 1), (Drum::Ride, 1)])?;
    let every = g.one(18, &[(4i64, 2), (3, 1), (5, 1), (2, 1)])?;
    let n = g.one(19, &[(4i64, 2), (3, 1), (5, 1), (6, 1)])?;
    let from = g.one(20, &[(0i64, 2), (2, 1), (3, 1)])?;
    let line = spread(n, from);
    let mut breath = g.habit(
        21,
        &[
            (7, 0.3),
            (15, 0.5),
            (11, 0.2),
            (3, 0.15),
            (5, 0.1),
            (13, 0.15),
        ],
    );
    if breath.is_empty() {
        breath.push(15);
    }
    for s in 0..32 {
        let k = s % 16;
        g.hit(s, Drum::Snare, if k % every == 0 { A } else { M });
        g.off(s, Drum::Snare, S, 4);
        if !breath.contains(&k) {
            g.hit(s, Drum::Kick, if k % 4 == 0 { A } else { M });
        }
        if line.contains(&k) {
            g.hit(s, cymbal, if k == 0 { A } else { M });
        }
    }
    Ok(())
}

/// The thall stomp: half time, the snare on three alone (a ghost before
/// it now and then), a china on every beat, heavier on the halves; under it
/// a kick cell of five, seven or nine sixteenths chugging in bursts, six
/// kicks a bar at the least, its last sixteenth silent so it turns audibly
/// against the bar.
fn stomp(g: &mut Groove<'_>) -> Result<(), Refused> {
    let len = g.one(40, &[(5i64, 1), (7, 2), (9, 2)])?;
    let mut cell = Vec::new();
    let mut s = 0;
    while s + 1 < len {
        let burst = g.one(41 + s, &[(1i64, 1), (2, 2), (3, 1)])?;
        cell.extend((s..s + burst).filter(|k| *k + 1 < len));
        s += burst + g.one(60 + s, &[(1i64, 2), (2, 1)])?;
    }
    for k in 0..len - 1 {
        if cell.len() as i64 * 16 >= 6 * len {
            break;
        }
        if !cell.contains(&k) {
            cell.push(k);
        }
    }
    for s in (0..32).step_by(4) {
        g.hit(s, Drum::China, if s % 8 == 0 { A } else { M });
    }
    for s in 0..32 {
        if cell.contains(&(s % len)) {
            g.hit(s, Drum::Kick, if s % len == 0 { A } else { M });
        }
    }
    let ghost = g.chance(70, 0.4);
    for o in [0i64, 16] {
        g.hit(o + 8, Drum::Snare, A);
        if ghost && !cell.contains(&((o + 7) % len)) {
            g.hit(o + 7, Drum::Ghost, G);
        }
    }
    Ok(())
}

/// How a written groove ends its take: its last beat stopped, walked
/// down the toms, its last eighth cut, or played on as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fill {
    Stop,
    Orchestrate,
    Cut,
    None,
}

/// The take's last beat as `fill` says.
fn fill(g: &mut Groove<'_>, fill: Fill) {
    let last = 28;
    match fill {
        Fill::Stop => g
            .hits
            .retain(|h| h.step < last || (h.step == last && h.piece == Drum::Kick)),
        Fill::Orchestrate => {
            g.hits.retain(|h| h.step < last || h.piece == Drum::Kick);
            let toms = [Drum::HighTom, Drum::MidTom, Drum::FloorTom, Drum::FloorTom];
            for (k, tom) in (0i64..).zip(toms) {
                g.hit(last + k, tom, 0.8 + 0.05 * k as f64);
            }
        }
        Fill::Cut => g.hits.retain(|h| h.step < last + 2),
        Fill::None => {}
    }
}

/// Which groove is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Written {
    Doom,
    Trap,
    HalfTime,
    Noise,
    Gravity,
    Stomp,
}

/// The two bars of a written family's groove as this drummer plays them.
pub(super) fn write(t: &Takes<BcGroup>, w: Written, salt: i64) -> Result<Vec<Hit>, Refused> {
    let mut g = Groove {
        t,
        salt,
        hits: Vec::new(),
    };
    // Each groove and the fills its drummers end a take with.
    let fills: &[(Fill, u32)] = match w {
        Written::Doom => {
            doom(&mut g)?;
            &[(Fill::Stop, 1), (Fill::Orchestrate, 1), (Fill::None, 2)]
        }
        Written::Trap => {
            trap(&mut g)?;
            &[(Fill::Cut, 1), (Fill::None, 2)]
        }
        Written::HalfTime => {
            half_time(&mut g)?;
            &[(Fill::Stop, 1), (Fill::Orchestrate, 1), (Fill::None, 2)]
        }
        Written::Noise => {
            noise(&mut g)?;
            &[(Fill::Cut, 1), (Fill::Stop, 1), (Fill::None, 2)]
        }
        Written::Stomp => {
            stomp(&mut g)?;
            &[(Fill::Stop, 2), (Fill::None, 1)]
        }
        Written::Gravity => {
            gravity(&mut g)?;
            &[
                (Fill::Stop, 1),
                (Fill::Orchestrate, 1),
                (Fill::Cut, 1),
                (Fill::None, 1),
            ]
        }
    };
    let f = g.one(30, fills)?;
    fill(&mut g, f);
    Ok(g.hits)
}
