//! What moves on a player's strip while a song goes on: how loud they are, how much
//! of them the room and the echo hear, and what is cut off below and above. A page
//! says it on the player's line, `(growl yoi (level (while lead -3 0)))`, or in
//! their sound, where rules can rewrite it.

use super::eval::{Blame, Eval, R};
use super::music::Music;
use super::play::{EDGE, Instrument, Player, both, together};
use super::read::{Form, Node};
use super::turned::{Moving, Settings};
use super::ways::{Piece, Song, Way};
use crate::pattern::form::Line;
use crate::pattern::score::{Out, Part, Strip};
use crate::pattern::time::{Q, Refused};
use crate::pattern::tower::genre::Sound;
use synth::fx::desk::Bus;

/// (On a stage, `pan` moves what is heard straight from a player; the room goes on
/// hearing them where they stand. And `wide` widens what has two sides: of a sound
/// that is the same on both there is nothing to widen.)
///
/// The words, from where to where each goes, and where it is with nobody saying: dB
/// from the player's own, dB into the room and the echo, Hz; where they stand from left
/// to right, how wide; and of a bass that wobbles, how far its mouth is open.
pub const WORDS: &[(&str, f32, f32, f64)] = &[
    ("level", -60.0, 24.0, 0.0),
    ("room", -60.0, 6.0, -60.0),
    ("echo", -60.0, 6.0, -60.0),
    ("cut", 20.0, 2_000.0, 20.0),
    ("top", 200.0, 18_000.0, 18_000.0),
    ("pan", -1.0, 1.0, 0.0),
    ("wide", 0.0, 2.0, 1.0),
    ("mouth", 0.0, 1.0, 0.0),
];

/// How a player's strip goes, word by word: `each` is what their sound was from the
/// beginning, and what it has become since. A sound's level is on top of the
/// player's; of all else it says, it says it in their place. Only what somebody
/// says is there.
pub fn moved(ev: &mut Eval, p: &Player, each: &[(Q, Settings)], music: &Music) -> R<Moving> {
    let by = Node {
        at: p.at.clone(),
        form: Form::Word(p.name.clone()),
    };
    let end = music.len.0.plus(Q::bars(4)).blame(&by)?;
    let mut out = Vec::new();
    for &(word, least, hi, none) in WORDS {
        let says = |s: &Settings| s.iter().rev().find(|w| w.0 == word).map(|w| w.1.clone());
        let theirs = says(&p.ways);
        if theirs.is_none() && each.iter().all(|e| says(&e.1).is_none()) {
            continue;
        }
        let wobbles = matches!(
            p.instrument,
            Instrument::Sound(Sound::Wub(_) | Sound::Formant(..))
        );
        if word == "mouth" && !wobbles {
            return by.fault(format!(
                "{} has no mouth: only a bass that wobbles has one",
                p.name
            ));
        }
        let own = match word {
            // (Nobody's word: what the strip has then, which their notes may ask
            // for. No number says so: see [`over`].)
            "room" => Some(p.channel.room.map_or(f64::NAN, f64::from)),
            "echo" => Some(p.channel.echo.map_or(f64::NAN, f64::from)),
            "cut" => p.cut.map(f64::from),
            // (And a mouth of which nobody speaks swings as it does.)
            "mouth" => Some(f64::NAN),
            "pan" => Some(f64::from(p.channel.pan)),
            // (A bass that speaks is as wide as its voice, whatever its line says.)
            "wide" => Some(f64::from(match p.instrument {
                Instrument::Sound(Sound::Formant(_, voice)) => voice.width,
                _ => p.channel.width,
            })),
            _ => None,
        };
        let by_themselves = own.unwrap_or(none);
        let own = theirs.unwrap_or(Way::Still(by_themselves));
        let by_themselves = own.still().unwrap_or(by_themselves);
        let mut all = Vec::new();
        for (n, (since, sound)) in each.iter().enumerate() {
            let until = each.get(n + 1).map_or(end, |e| e.0);
            if *since >= until {
                continue;
            }
            let mut pieces = |way: &Way, since: Q, span: (Q, Q)| {
                let song = Song {
                    who: &p.name,
                    word,
                    since,
                    own: by_themselves,
                    music,
                    bpm: ev.song.bpm,
                };
                way.pieces(ev, &song, &by, span)
            };
            // (The player's own goes on from the song's beginning, whatever their
            // sound becomes.)
            all.extend(match (says(sound), word) {
                (None, _) => pieces(&own, Q::ZERO, (*since, until))?,
                (Some(way), "level") => {
                    let (a, b) = (
                        pieces(&own, Q::ZERO, (*since, until))?,
                        pieces(&way, *since, (*since, until))?,
                    );
                    super::ways::joined(&a, &b, |a, b| a + b)
                }
                (Some(way), _) => pieces(&way, *since, (*since, until))?,
            });
        }
        let held = |x: f64| x.clamp(f64::from(least), f64::from(hi));
        for one in &mut all {
            (one.from, one.to) = (held(one.from), held(one.to));
        }
        out.push((word, all));
    }
    Ok(out)
}

/// Pieces as a line of the desk's: what jumps goes over in a 256th of a bar, from
/// where it jumps and not before, or a kick's would be heard ahead of it. In
/// `octaves` a way is as long in every octave as it is in the next.
fn line(pieces: &[Piece], octaves: bool) -> Result<Line, Refused> {
    let mut out = Line::new();
    let mut was: Option<f64> = None;
    for p in pieces {
        let long = p.end.minus(p.at)?;
        let value = |t: Q| {
            let along = (t.to_f64() - p.at.to_f64()) / long.to_f64().max(1e-9);
            let far = if octaves && p.from > 0.0 && p.to > 0.0 {
                p.from * (p.to / p.from).powf(along)
            } else {
                p.from + (p.to - p.from) * along
            };
            far as f32
        };
        let mut from = p.at;
        match was {
            None => out.to(p.at, value(p.at))?,
            Some(was) if (was - p.from).abs() > 1e-6 => {
                from = p.at.plus(EDGE.min(long.over(Q::bars(2))?))?;
                out.to(from, value(from))?;
            }
            Some(_) => {}
        }
        let steps = if octaves && p.from != p.to {
            ((p.to / p.from).log2().abs() * 4.0).ceil().clamp(1.0, 32.0) as i64
        } else {
            1
        };
        for k in 1..=steps {
            let t = p.at.plus(long.times(k)?.over(Q::bars(steps))?)?;
            if t > from {
                out.to(t, value(t))?;
            }
        }
        was = Some(p.to);
    }
    Ok(out)
}

/// The strip a part goes out on, if it has one of its own.
pub fn of(part: &mut Part) -> Option<&mut Strip> {
    let out = match part {
        Part::Voiced { out, .. } | Part::Tape { out, .. } => out,
        Part::Pads(p) => &mut p.out,
        Part::Wobble(w) => &mut w.out,
        Part::Guitars(g) => &mut g.out,
    };
    match out {
        Out::Strip(strip) => Some(strip),
        Out::Bus { .. } => None,
    }
}

/// A part's strip moved so, on top of all else that moves it.
pub fn over(part: &mut Part, ways: &Moving) -> Result<(), Refused> {
    let Some(strip) = of(part) else {
        return Ok(());
    };
    for (word, pieces) in ways.iter().filter(|w| w.0 != "mouth") {
        let held = match *word {
            "room" => strip.track.room,
            "echo" => strip.track.echo,
            _ => None,
        };
        // (With no send of their own they are not in the room, until somebody says.)
        let none = f64::from(held.unwrap_or(-60.0));
        let said = |x: f64| if x.is_nan() { none } else { x };
        let pieces: Vec<Piece> = (pieces.iter())
            .map(|p| Piece {
                from: said(p.from),
                to: said(p.to),
                ..*p
            })
            .collect();
        let way = line(&pieces, matches!(*word, "cut" | "top"))?;
        let bus = match *word {
            "level" => {
                strip.gain = together(&way, &strip.gain.take().unwrap_or_default())?;
                continue;
            }
            "cut" => {
                strip.highpass = way;
                continue;
            }
            "top" => {
                strip.lowpass = match strip.lowpass.points().is_empty() {
                    true => way,
                    false => both(&way, &strip.lowpass, f32::min)?,
                };
                continue;
            }
            "pan" => {
                strip.pan = Some(Box::new(way));
                continue;
            }
            "wide" => {
                strip.wide = Some(Box::new(way));
                continue;
            }
            "room" => Bus::Room,
            _ => Bus::Echo,
        };
        let held = match bus {
            Bus::Room => &mut strip.track.room,
            Bus::Echo => &mut strip.track.echo,
        };
        // (What its notes ask for is told from where the send was held.)
        let was = held.unwrap_or(0.0);
        *held = way.points().first().map(|p| p.1).or(*held);
        match strip.rides.iter_mut().find(|r| r.0 == bus) {
            Some((_, ride)) => {
                *ride = both(&way, ride, |a, b| (a + b - was).clamp(-60.0, 6.0))?;
            }
            None => strip.rides.push((bus, way)),
        }
    }
    crossing(strip)
}

/// Who goes from side to side takes all of themselves along, and is as loud on the
/// way: the desk turns one side down, so what was on it is brought to the middle
/// first, and what is lost is given back. (Who stands still stands as ever.)
fn crossing(strip: &mut Strip) -> Result<(), Refused> {
    let Some(pan) = strip.pan.as_deref() else {
        return Ok(());
    };
    let first = pan.points().first().map(|p| p.1);
    if pan.points().iter().all(|p| Some(p.1) == first) {
        return Ok(());
    }
    let (mut narrow, mut back) = (Line::new(), Line::new());
    let mut at = |t: Q, pan: f32| -> Result<(), Refused> {
        let far = pan.abs().min(1.0);
        narrow.to(t, 1.0 - far)?;
        back.to(t, -10.0 * ((1.0 + (1.0 - far).powi(2)) / 2.0).log10())
    };
    let mut was: Option<(Q, f32)> = None;
    for (t, to) in pan.points().iter().copied() {
        if let Some((from, a)) = was {
            // (Neither goes straight where the pan does.)
            let steps = ((to - a).abs() * 8.0).ceil().clamp(1.0, 16.0) as i64;
            for k in 1..steps {
                let part = Q::bars(k).over(Q::bars(steps))?;
                let x = a + (to - a) * part.to_f64() as f32;
                at(from.plus(t.minus(from)?.scale(part)?)?, x)?;
            }
        }
        at(t, to)?;
        was = Some((t, to));
    }
    let wide = match strip.wide.take() {
        Some(wide) => *wide,
        None => {
            let mut own = Line::new();
            own.to(Q::ZERO, strip.track.width)?;
            own
        }
    };
    strip.wide = Some(Box::new(both(&wide, &narrow, |wide, narrow| {
        wide * narrow
    })?));
    strip.gain = together(&back, &strip.gain.take().unwrap_or_default())?;
    Ok(())
}

/// How far a bass's mouth is open where its sound says so, and how much of its own
/// swing is left: none there, and all of it elsewhere.
pub fn mouth(ways: &Moving) -> Result<Option<(Line, Line)>, Refused> {
    let Some((_, pieces)) = ways.iter().find(|w| w.0 == "mouth") else {
        return Ok(None);
    };
    let each = |how: &dyn Fn(f64) -> f64| -> Vec<Piece> {
        (pieces.iter())
            .map(|p| Piece {
                from: how(p.from),
                to: how(p.to),
                ..*p
            })
            .collect()
    };
    let open = each(&|x| if x.is_nan() { 0.0 } else { x });
    let swing = each(&|x| if x.is_nan() { 1.0 } else { 0.0 });
    Ok(Some((line(&open, false)?, line(&swing, false)?)))
}

/// How many dB louder than by itself a player is from then to then, in the mean of
/// what is heard: a note held under a kick is as quiet as the kick makes it for as
/// long as it does.
pub fn level(ways: &Moving, (from, to): (Q, Q)) -> f64 {
    let Some((_, pieces)) = ways.iter().find(|w| w.0 == "level") else {
        return 0.0;
    };
    let power = |db: f64| 10f64.powf(db / 10.0);
    let (mut all, mut long) = (0.0, 0.0);
    let first = pieces.partition_point(|p| p.end <= from);
    for p in pieces.iter().skip(first).take_while(|p| p.at < to) {
        let (at, end) = (p.at.max(from), p.end.min(to));
        let (a, b) = (power(p.value(at)), power(p.value(end)));
        // (Straight in dB: in power its mean is between the two by their logarithm.)
        let mean = if (a / b - 1.0).abs() < 1e-6 {
            a
        } else {
            (a - b) / (a / b).ln()
        };
        let len = end.to_f64() - at.to_f64();
        (all, long) = (all + mean * len, long + len);
    }
    if long > 0.0 {
        10.0 * (all / long).log10()
    } else {
        0.0
    }
}
