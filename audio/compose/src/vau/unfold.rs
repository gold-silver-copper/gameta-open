//! A song's form, unfolded from numbers instead of picked from a drawer.
//!
//! - How long each section is: the Fibonacci word (long, short, long, long,
//!   short ...), which never repeats and never has two shorts running.
//! - How hot each is: three waves whose lengths are a golden ratio apart,
//!   so they never line up again, leaning on a peak near the golden section.
//! - Who plays: a walk over the corners of a cube, a side for each line. A
//!   step to the next section turns as many lines on or off as the heat
//!   asks, always at least one, those longest unturned first: no two
//!   sections running have the same band, unless every line is wanted and
//!   all of them play, when all of them stay; and how big a switch is is
//!   how far the heat jumped.
//! - What they play: a line stays as it was, or is said another way, its
//!   ways gone round by golden steps; and a peak may be the first of them
//!   over again.

use super::chance::{dice, drift, golden};
use super::walk::{Turn, nearest};

/// One line of the band: how hot it has to be before it is wanted, and the
/// ways it can be said.
pub struct Voice {
    pub from: f64,
    pub name: String,
    pub ways: Vec<String>,
}

/// How a song begins, or ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Cool,
    Burning,
    Alone,
}

impl End {
    fn of(draw: f64) -> Self {
        match draw {
            d if d < 0.5 => End::Cool,
            d if d < 0.72 => End::Burning,
            _ => End::Alone,
        }
    }

    fn heat(self, was: f64, shade: f64) -> f64 {
        match self {
            End::Cool => 0.2 + 0.3 * shade,
            End::Burning => was.max(0.66 + 0.3 * shade),
            End::Alone => 0.18 + 0.12 * shade,
        }
    }
}

/// The nth letter of the Fibonacci word: whether it is a long one.
fn long(n: usize) -> bool {
    const PHI: f64 = std::f64::consts::GOLDEN_RATIO;
    let floor = |k: usize| (k as f64 / PHI).floor();
    floor(n + 2) - floor(n + 1) > 0.5
}

/// The sections of a song of about `bars` bars over `voices`, each written
/// out, standing on `over` (in a bridge on what is said `instead`). `turn` (0..1) and
/// `seed` make it this song's. Refused if `gens` make no closed walk.
pub fn unfold(
    bars: i64,
    (short, longer): (i64, i64),
    voices: &[Voice],
    turn: f64,
    seed: u64,
    gens: &[Turn],
    (over, instead): (Option<&str>, &[(String, String)]),
) -> Result<Vec<String>, String> {
    // The lengths.
    let start = (turn * 89.0) as usize;
    let length = |k: usize| if long(start + k) { longer } else { short };
    let mut lengths = Vec::new();
    let mut sum = 0;
    for k in 0.. {
        if sum >= bars || k > 60 {
            break;
        }
        lengths.push(length(k));
        sum = length(k).saturating_add(sum);
    }
    // Where each section is in the group: a closed walk as near as long as
    // the sections, which then are as many as the walk.
    let path = match gens {
        [] => Vec::new(),
        _ => {
            // (Each place is held for two sections: a riff has to sink in.)
            let steps = (lengths.len() / 2).max(4);
            nearest(gens, steps, (turn * 1000.0) as u64).ok_or_else(|| {
                format!("these switch-ups make no walk home of 4 to 20 steps: {gens:?}")
            })?
        }
    };
    let mut held = 2;
    if !path.is_empty() {
        // (Home once at either end; and the longest way round is not made
        // twice as long.)
        if 2 * path.len() > lengths.len() + 6 {
            held = 1;
        }
        lengths = (0..if held == 2 {
            2 * path.len() - 2
        } else {
            path.len()
        })
            .map(length)
            .collect();
    }
    let total = lengths.iter().fold(0i64, |a, n| a.saturating_add(*n)) as f64;
    // The heat of each, from 0 to 1, taken at its middle.
    let peak = 0.55 + 0.3 * golden(1.0 + 34.0 * turn);
    let mut at = 0;
    let mut heat: Vec<f64> = (lengths.iter())
        .map(|n| {
            let x = (at as f64 + *n as f64 / 2.0) / total;
            at += n;
            let wave = |k: i32, by: f64| {
                let speed = 1.618f64.powi(k) * 1.9;
                by * (std::f64::consts::TAU * (speed * x + golden(f64::from(k) + 13.0 * turn)))
                    .sin()
            };
            let lean = 1.0 - ((x - peak) / if x < peak { peak } else { 1.0 - peak }).powi(2);
            0.35 * lean + wave(0, 0.32) + wave(1, 0.3) + wave(2, 0.2) + 0.15 * drift(seed, 9.0 * x)
        })
        .collect();
    let (lo, hi) = (heat.iter()).fold((f64::MAX, f64::MIN), |r, h| (r.0.min(*h), r.1.max(*h)));
    for h in &mut heat {
        *h = 0.18 + 0.82 * (*h - lo) / (hi - lo).max(1e-6);
    }
    // How it begins and how it ends is its own: cool; or already burning;
    // or with one of them alone.
    let begins = End::of(dice(seed, 901));
    let ends = End::of(dice(seed, 902));
    let shade = dice(seed, 903);
    if let Some(h) = heat.first_mut() {
        *h = begins.heat(*h, shade);
    }
    if let Some(h) = heat.last_mut() {
        *h = ends.heat(*h, 1.0 - shade);
    }
    // When each is wanted is this song's own too, a little: they come in in
    // another order than in the last one.
    let voices: Vec<Voice> = (voices.iter().enumerate())
        .map(|(i, v)| Voice {
            from: v.from + 0.14 * (golden(i as f64 * 5.0 + turn * 61.0) - 0.5),
            name: v.name.clone(),
            ways: v.ways.clone(),
        })
        .collect();
    // Nor is it always the whole band: one or two of those it can do
    // without were never asked.
    let spare = |v: &Voice| {
        matches!(
            &*v.name,
            "upper"
                | "held"
                | "keys"
                | "other"
                | "tape"
                | "second"
                | "monks"
                | "bell"
                | "harp"
                | "drum"
        )
    };
    let mut absent: Vec<usize> = (0..voices.len())
        .filter(|i| voices.get(*i).is_some_and(spare))
        .collect();
    let lot = |i: &usize| dice(seed, 920 + *i as u64);
    absent.sort_by(|a, b| lot(a).total_cmp(&lot(b)));
    // (Half of those at most: a band has to have somebody to send out.)
    let half = absent.len() / 2;
    absent.truncate(match dice(seed, 910) {
        d if d < 0.3 => 0,
        d if d < 0.7 => half.min(1),
        _ => half.min(2),
    });
    let voices: Vec<Voice> = (voices.into_iter().enumerate())
        .filter(|(i, _)| !absent.contains(i))
        .map(|(_, v)| v)
        .collect();
    let voices = voices.as_slice();
    let mut on = vec![false; voices.len()];
    let mut turned = vec![0usize; voices.len()];
    let mut said = vec![0usize; voices.len()];
    // (Which way each was said last.)
    let mut was: Vec<Option<usize>> = vec![None; voices.len()];
    // (And how many times in a row.)
    let mut row = vec![0usize; voices.len()];
    // (Who played last, and how the first of the peaks was played.)
    let mut before: Vec<bool> = Vec::new();
    let mut refrain: Vec<Option<usize>> = vec![None; voices.len()];
    let mut peaks = 0;
    let mut owed = vec![false; voices.len()];
    let mut last_role = "";
    // (Who has said the song's tune, and who the other one.)
    let mut told = [Vec::new(), Vec::new()];
    // One to three sections past the middle have chords and a tune of their
    // own; then what was there before is home.
    let bridge = {
        let from = (lengths.len() as f64 * (0.45 + 0.2 * dice(seed, 904))) as usize;
        let n = 1 + (dice(seed, 905) * 3.0) as usize;
        // (Now and then it is where the song was going, and there is no way
        // back.)
        if dice(seed, 906) < 0.25 {
            from.max(1)..lengths.len()
        } else {
            from.max(1)..(from.max(1) + n).min(lengths.len().saturating_sub(1))
        }
    };
    let mut out = Vec::new();
    let last = heat.len().saturating_sub(1);
    for (k, (n, h)) in lengths.iter().zip(&heat).enumerate() {
        walk(&mut on, &mut turned, voices, (*h, turn), k + 1);
        let alone = (k == 0 && begins == End::Alone) || (k == last && ends == End::Alone);
        if alone {
            // (Somebody who can hold a room: one of those who come in first.)
            let mut first: Vec<usize> = (0..voices.len()).collect();
            let from = |i: &usize| voices.get(*i).map_or(1.0, |v| v.from);
            first.sort_by(|a, b| from(a).total_cmp(&from(b)));
            let who = first
                .get((shade * first.len().min(3) as f64) as usize)
                .copied();
            for (i, x) in on.iter_mut().enumerate() {
                *x = Some(i) == who;
            }
        }
        let next = heat.get(k + 1).copied().unwrap_or(0.0);
        let jump = next - h;
        let role = match h {
            h if k == 0 && *h < 0.62 => "open",
            h if k == last && *h < 0.62 => "close",
            _ if jump > 0.3 => "rise",
            h if *h >= 0.62 => "full",
            h if *h < 0.32 => "still",
            _ => "quiet",
        };
        // A peak is not everybody: often it is the drums, the low end and one
        // or two more.
        let own = |k: usize, what: u64| dice(seed, (k as u64) << 8 | what);
        let mut plays = on.clone();
        if role == "full" {
            for more in 0..4 {
                let size = own(k, 1) + 0.29 * f64::from(more);
                plays = scene(&on, voices, size, own(k, 2), peaks > 0);
                if plays != before {
                    break;
                }
            }
        }
        // A quiet place has room in it: not everybody goes on, more softly.
        if matches!(role, "quiet" | "still") {
            let most = (voices.len() * 5).div_ceil(9).max(3);
            let mut leave: Vec<(f64, usize)> = (voices.iter().enumerate())
                .filter(|(i, v)| plays.get(*i) == Some(&true) && !is_tune(&v.name))
                .map(|(i, v)| {
                    (
                        own(k, 64 + i as u64) - if is_drums(&v.name) { 0.4 } else { 0.0 },
                        i,
                    )
                })
                .collect();
            leave.sort_by(|a, b| a.0.total_cmp(&b.0));
            let over = plays.iter().filter(|p| **p).count().saturating_sub(most);
            for (_, i) in leave.into_iter().take(over) {
                if let Some(p) = plays.get_mut(i) {
                    *p = false;
                }
            }
        }
        // And if they are the very ones who played before, one of them goes or
        // another comes.
        if plays == before && !plays.iter().all(|p| *p) && own(k, 7) > 0.15 {
            let count = plays.iter().filter(|p| **p).count();
            let mut who: Vec<usize> = (voices.iter().enumerate())
                .filter(|(i, v)| {
                    let there = plays.get(*i) == Some(&true);
                    spare(v) && !is_drums(&v.name) && (!there || count > 2)
                })
                .map(|(i, _)| i)
                .collect();
            who.sort_by(|a, b| own(k, 96 + *a as u64).total_cmp(&own(k, 96 + *b as u64)));
            if let Some(p) = who.first().and_then(|i| plays.get_mut(*i)) {
                *p = !*p;
            }
        }
        // A tune nobody has heard yet is not given away on the way up: it
        // comes in where that lands.
        let away = usize::from(bridge.contains(&k));
        let new = |i: usize| told.get(away).is_none_or(|t: &Vec<usize>| !t.contains(&i));
        for (i, v) in voices.iter().enumerate() {
            let others = plays.iter().filter(|p| **p).count() > 2;
            if role == "rise"
                && is_tune(&v.name)
                && new(i)
                && others
                && let Some(p) = plays.get_mut(i)
            {
                *p = false;
            }
        }
        if let Some(t) = told.get_mut(away) {
            t.extend((plays.iter().enumerate()).filter(|p| *p.1).map(|p| p.0));
        }
        before.clone_from(&plays);
        // (And now and then it is the first of them again, to the letter.)
        let again = role == "full" && peaks > 0 && own(k, 3) < 0.35;
        peaks += usize::from(role == "full");
        let mut lines = Vec::new();
        let mut waits = false;
        for (i, v) in voices.iter().enumerate() {
            if !plays.get(i).copied().unwrap_or(false) {
                continue;
            }
            let count = said.get(i).copied().unwrap_or(0);
            let ways = v.ways.len().max(1);
            let place = golden(count as f64 + turn * (i + 3) as f64);
            let mut way = (place * ways as f64) as usize % ways;
            // What goes well goes on; else it is said another way than last
            // time, if there is one.
            let last_way = was.get(i).copied().flatten();
            let stays = own(k, 16 + i as u64) < 0.4;
            match (last_way, refrain.get(i).copied().flatten()) {
                (_, Some(first)) if again => way = first,
                (Some(w), _) if stays => way = w,
                (Some(w), _) if ways > 1 && w == way => way = (way + 1) % ways,
                _ => {}
            }
            // (Another place, another beat.)
            let beats = matches!(&*v.name, "break" | "drums");
            if beats && ways > 1 && last_way == Some(way) && role != last_role {
                way = (way + 1) % ways;
            }
            // (The tune is heard as it is in the first of the peaks, and in
            // every other one after it at least.)
            let plainly = peaks % 2 == 1 || own(k, 6) < 0.25 || owed.get(i) == Some(&true);
            if role == "full" && is_tune(&v.name) && plainly {
                way = 0;
            }
            // (Who is left with the room to themselves, or nearly, does not
            // fall silent in it.)
            let few = plays.iter().filter(|p| **p).count() <= 2;
            let rests = |w: &usize| v.ways.get(*w).is_some_and(|w| w.contains("(rest "));
            let mut can: Vec<usize> = (0..ways).filter(|w| !few || !rests(w)).collect();
            if can.is_empty() {
                can = (0..ways).collect();
            }
            let one = |of: &[usize]| of.get((place * of.len() as f64) as usize).copied();
            if !can.contains(&way) {
                way = one(&can).unwrap_or(way);
            }
            // (And nobody says a tune the same way three times running,
            // whoever has played between.)
            let running = row.get(i).copied().unwrap_or(0);
            if is_tune(&v.name) && running >= 2 && last_way == Some(way) {
                let others: Vec<usize> = can.iter().copied().filter(|w| *w != way).collect();
                way = if way != 0 && can.contains(&0) {
                    0
                } else {
                    one(&others).unwrap_or(way)
                };
            }
            // (What a peak was to hear and did not, the next one does.)
            if role == "full"
                && is_tune(&v.name)
                && let Some(o) = owed.get_mut(i)
            {
                *o = way != 0 && plainly;
            }
            if let Some(r) = row.get_mut(i) {
                *r = if last_way == Some(way) { *r + 1 } else { 1 };
            }
            if role == "full"
                && let Some(r) = refrain.get_mut(i)
            {
                r.get_or_insert(way);
            }
            if let Some(s) = said.get_mut(i) {
                *s += 1;
            }
            if let Some(w) = was.get_mut(i) {
                *w = Some(way);
            }
            let way = v.ways.get(way).map_or("", String::as_str);
            let way = if bridge.contains(&k) {
                other(way, instead)
            } else {
                way.to_owned()
            };
            let way = match path.get(k.div_ceil(held)) {
                Some(g) if *g != Turn::HOME && !matches!(&*v.name, "drums" | "drum") => format!(
                    "(with (shift {}) (flip {}) {way})",
                    g.shift(),
                    u8::from(g.flip)
                ),
                _ => way,
            };
            // One of the newcomers waits for half of the section.
            let late = (*n >= 8 && k > 0 && turned.get(i) == Some(&(k + 1)))
                && golden((k * 7 + i * 3) as f64 + turn) < 0.4
                // (Nor where all that is left of it is its silence.)
                && !way.contains("(rest ")
                && v.name != "wind"
                // (One: a peak without its drums, or with half its band
                // still to come, is no peak.)
                && !waits
                // (Nor who would leave the room empty, or all but.)
                && plays.iter().filter(|p| **p).count() > 2
                && !(role == "full" && is_drums(&v.name));
            waits |= late;
            lines.push(if late {
                let half = n / 2 + 1;
                together(&v.name, |name| format!("(enters {half} ({name} {way}))"))
            } else {
                together(&v.name, |name| format!("({name} {way})"))
            });
        }
        last_role = role;
        // What it does before a rise: everyone holds their breath, or only
        // the drums do, or the low end; or nobody, and it runs straight in.
        let names = |low: bool| -> String {
            let of = voices.iter().enumerate().filter(|(i, v)| {
                let theirs = if low {
                    is_low(&v.name)
                } else {
                    is_drums(&v.name)
                };
                theirs && plays.get(*i).copied().unwrap_or(false)
            });
            of.map(|(_, v)| format!(" {}", v.name.replace('+', " ")))
                .collect()
        };
        if jump > 0.12 && k != last {
            let (drums, low) = (names(false), names(true));
            let beats = if jump > 0.4 { 4 } else { 2 };
            match own(k, 4) {
                d if d < 0.22 => {
                    // (Everyone: what they left ringing goes on.)
                    let all: String = (voices.iter().enumerate())
                        .filter(|(i, _)| plays.get(*i).copied().unwrap_or(false))
                        .map(|(_, v)| format!(" {}", v.name.replace('+', " ")))
                        .collect();
                    lines.push(format!("(out {}{all})", 1 + (jump * 3.0) as i64));
                }
                d if d < 0.5 && !drums.is_empty() => lines.push(format!("(out {beats}{drums})")),
                d if d < 0.75 && !low.is_empty() => lines.push(format!("(out {beats}{low})")),
                _ => {}
            }
        } else if role == "full" && own(k, 5) < 0.3 {
            // A hole in it, at the golden beat.
            let beat = (*n as f64 * 4.0 * golden(1.0 + (k as f64) * 2.0 + turn)).floor();
            let bar = 1.0 + beat / 4.0;
            if beat > 6.0 && beat < *n as f64 * 4.0 - 4.0 {
                lines.push(format!(
                    "(at {bar} (silence {}))",
                    1 + (k + (turn * 7.0) as usize) % 2
                ));
            }
        }
        // (Every section says what it stands on.)
        if let Some(over) = over {
            let mut stands = match bridge.contains(&k) {
                true => other(over, instead),
                false => over.to_owned(),
            };
            if let Some(g) = path.get(k.div_ceil(held)).filter(|g| **g != Turn::HOME) {
                let flip = u8::from(g.flip);
                stands = format!("(with (shift {}) (flip {flip}) {stands})", g.shift());
            }
            lines.insert(0, format!("(over {stands})"));
        }
        out.push(format!("(section {n} {role} {h:.2} {})", lines.join(" ")));
    }
    Ok(out)
}

fn is_drums(name: &str) -> bool {
    matches!(
        name,
        "break" | "other" | "drums" | "drum" | "tape" | "kick" | "clap" | "hats"
    )
}

fn is_low(name: &str) -> bool {
    matches!(
        name,
        "sub" | "growl" | "wub" | "low808" | "bass" | "bass+sub"
    )
}

fn is_tune(name: &str) -> bool {
    matches!(name, "lead" | "bow")
}

/// A line that some play as one (`bass+sub`), written out for each.
fn together(name: &str, line: impl Fn(&str) -> String) -> String {
    let all: Vec<String> = name.split('+').map(line).collect();
    all.join(" ")
}

/// A line with some of its words others.
fn other(way: &str, instead: &[(String, String)]) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        let to = instead.iter().find(|i| i.0 == *word).map(|i| &i.1);
        out.push_str(to.unwrap_or(word));
        word.clear();
    };
    for c in way.chars() {
        if matches!(c, '(' | ')' | ' ' | '"' | '\n') {
            flush(&mut word, &mut out);
            out.push(c);
        } else {
            word.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

/// The lines a genre, or a song, is known by.
pub fn has_a_name_to_keep(name: &str) -> bool {
    let sings = matches!(name, "lead" | "bow" | "guitars" | "organ");
    is_drums(name) || is_low(name) || sings
}

/// Who of those there plays a peak: all of them; or the drums, the low end
/// the tune and one or two of the rest, `who` (0..1) of them.
fn scene(on: &[bool], voices: &[Voice], size: f64, who: f64, heard: bool) -> Vec<bool> {
    let rest: Vec<usize> = (voices.iter().enumerate())
        .filter(|(i, v)| {
            let there = on.get(*i).copied().unwrap_or(false);
            // (What the genre is made of stays; and so does the tune, but
            // now and then, once it has been heard.)
            let rests = heard && size.fract() > 0.86;
            let stays = v.name == "guitars" || v.name == "wind" || (is_tune(&v.name) && !rests);
            there && !is_drums(&v.name) && !is_low(&v.name) && !stays
        })
        .map(|(i, _)| i)
        .collect();
    let most = match size.fract() {
        d if d < 0.3 => return on.to_vec(),
        d if d < 0.68 => 2,
        _ => 1,
    };
    // (The tune does not rest for want of anybody else who could.)
    let tune = |i: &usize| voices.get(*i).is_some_and(|v| is_tune(&v.name));
    if rest.iter().all(tune) {
        return on.to_vec();
    }
    let most = most.min(rest.len() - 1);
    let from = (who * rest.len() as f64) as usize;
    let keep: Vec<usize> = (0..most)
        .filter_map(|k| rest.get((from + k) % rest.len()).copied())
        .collect();
    (on.iter().enumerate())
        .map(|(i, x)| *x && (!rest.contains(&i) || keep.contains(&i)))
        .collect()
}

/// The next corner of the cube: turn on or off until as many play as the
/// heat asks, and at least one line in any case; a corner other than the
/// last, unless every line is wanted and all of them play already.
fn walk(
    on: &mut [bool],
    turned: &mut [usize],
    voices: &[Voice],
    (heat, turn): (f64, f64),
    now: usize,
) {
    let wants = |v: &Voice| v.from <= heat;
    let wanted = voices.iter().filter(|v| wants(v)).count().max(2);
    if wanted >= voices.len() && on.iter().all(|x| *x) {
        return;
    }
    for changed in 0..voices.len() * 2 {
        let playing = on.iter().filter(|x| **x).count();
        let up = playing < wanted;
        if playing == wanted && changed > 0 {
            break;
        }
        // Who turns: on, the coolest that is wanted; off, the hottest that is
        // not; of those alike, the longest as it is.
        let pick = (voices.iter().enumerate())
            .filter(|(i, _)| on.get(*i).copied() != Some(up))
            .filter(|(i, _)| turned.get(*i).copied() != Some(now))
            .min_by(|(i, a), (j, b)| {
                let fit = |v: &Voice| if up { !wants(v) } else { wants(v) };
                let since = |i: usize| turned.get(i).copied().unwrap_or(0);
                let own = |i: usize| golden(i as f64 * 1.7 + turn * 97.0);
                (fit(a).cmp(&fit(b)))
                    .then(since(*i).cmp(&since(*j)))
                    .then(own(*i).total_cmp(&own(*j)))
            })
            .map(|(i, _)| i);
        let Some(i) = pick else {
            break;
        };
        if let (Some(x), Some(t)) = (on.get_mut(i), turned.get_mut(i)) {
            (*x, *t) = (up, now);
        }
    }
}
