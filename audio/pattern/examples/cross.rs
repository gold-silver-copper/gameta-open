//! Cross FIRST LAST [write]: account for every note, lower and render both
//! assignments. With write, keep the originals and the two new mixes too.
use instruments::{Kind as Role, node};
use pattern::band::{Band, Reason};
use pattern::draw::{Group, Takes};
use pattern::line::Line;
use pattern::score::{Part, Score};
use pattern::{dubstep, measure, thall};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn kit<G: Group>(s: &Score<G>) -> Result<node::KitPreset> {
    s.parts()
        .iter()
        .find_map(|(_, _, p)| match p {
            Part::Kit(k) => Some(k.preset),
            _ => None,
        })
        .ok_or_else(|| "no drum kit".into())
}

fn electric<G: Group>(s: &Score<G>) -> Result<Band> {
    let mut band = Band::new(kit(s)?);
    for (_, _, part) in s.parts() {
        if let Part::Guitars(g) = part {
            match part.line(s.chart.bpm.get())?.role() {
                Role::Chords => band = band.guitar(Role::Bass, "rhythm guitar", g.guitar, g.takes),
                Role::Lead => band = band.guitar(Role::Pad, "lead guitar", g.guitar, g.takes),
                _ => {}
            }
        }
    }
    Ok(band)
}

fn electronic<G: Group>(s: &Score<G>) -> Result<Band> {
    let growl = s
        .parts()
        .iter()
        .find_map(|(_, _, part)| match part {
            Part::Wobble(w) => Some(w.preset),
            _ => None,
        })
        .ok_or("no growl")?;
    let pad = s
        .parts()
        .iter()
        .find_map(|(_, _, part)| match part {
            Part::Pads(p) => Some(p.setting),
            _ => None,
        })
        .ok_or("no pad")?;
    Ok(Band::new(kit(s)?)
        .listed(
            Role::Bass,
            "sub",
            node::Wobble::new(node::wobble::WOBBLE),
            Some(node::Wobble::PITCH),
        )
        .listed(
            Role::Chords,
            "growl",
            node::Wobble::new(growl),
            Some(node::Wobble::PITCH),
        )
        .pad(Role::Chords, "upper chords", pad)
        .pad(Role::Lead, "lead pad", pad)
        .pad(Role::Pad, "pad", pad))
}

fn counts(loss: &[(usize, Reason)]) -> BTreeMap<Reason, usize> {
    let mut counts = BTreeMap::new();
    for (_, reason) in loss {
        *counts.entry(*reason).or_default() += 1;
    }
    counts
}

fn cpu() -> Result<u64> {
    Ok(std::fs::read_to_string("/proc/thread-self/schedstat")?
        .split_whitespace()
        .next()
        .ok_or("no thread time")?
        .parse()?)
}

fn render<G: Group>(s: &Score<G>, name: &str, write: bool) -> Result<()> {
    let seconds = s.chart.end.to_f64() * 240.0 / s.chart.bpm.get();
    let start = cpu()?;
    let audio = measure::render(s, 2.0)?;
    let cost = cpu()?.saturating_sub(start) as f64 * 1e-9 / seconds;
    if !audio.iter().all(|x| x.is_finite()) || !audio.iter().any(|x| x.abs() > 1e-4) {
        return Err(format!("bad render: {name}").into());
    }
    println!("{name} {seconds:.2} s cpu {cost:.4}");
    if write {
        let path = format!("{name}.wav");
        let mut w = play::wav::Writer::create_new(Path::new(&path))?;
        w.push(&audio)?;
        w.finish()?;
    }
    Ok(())
}

fn cross<G: Group>(s: &Score<G>, band: Band, name: &str, write: bool) -> Result<()> {
    let (played, reports) = s.given_to(&band)?;
    let (mut notes, mut lost, mut drums, mut absent) = (0, 0, 0, 0);
    if (played.clone(), reports.clone()) != s.given_to(&band)? {
        return Err("non-deterministic assignment".into());
    }
    if s.parts().len() != reports.len() || played.parts().len() < reports.len() {
        return Err("lost part".into());
    }
    let bpm = s.chart.bpm.get();
    let mut expected = Vec::new();
    let mut actual = Vec::new();
    for (a, r) in s.parts().iter().zip(reports) {
        let missed: BTreeSet<_> = r.missed.iter().map(|(i, _)| *i).collect();
        if missed.len() != r.missed.len() || missed.iter().any(|i| *i >= r.given) {
            return Err("invalid loss report".into());
        }
        match a.2.line(bpm)? {
            Line::Notes(_, src) => {
                if src.len() != r.voices.len() {
                    return Err("lost voice".into());
                }
                let mut i = 0;
                for (voice, assignment) in src.iter().zip(&r.voices) {
                    for n in voice {
                        if !missed.contains(&i) {
                            let seat = assignment.as_ref().ok_or("unreported spill")?;
                            let pitch = n.v.pitch + (12 * seat.octaves) as f32;
                            expected.push((seat.part, n.at, n.len, pitch.to_bits()));
                        }
                        i += 1;
                    }
                }
                if i != r.given {
                    return Err("bad source count".into());
                }
                notes += r.given;
                lost += r.missed.len();
            }
            Line::Sweeps(_) => return Err("unexpected sweep in cross".into()),
            Line::Drums(src) => {
                let dst = played
                    .parts()
                    .iter()
                    .find(|p| p.0 == r.name)
                    .ok_or("missing kit")?;
                if src.len() != r.given
                    || dst.2.line(bpm)? != Line::Drums(src)
                    || !missed.is_empty()
                {
                    return Err("changed stroke".into());
                }
                drums += r.given;
                absent += r.missed.len();
            }
        }
        let seating: Vec<_> = r
            .voices
            .iter()
            .enumerate()
            .map(|(i, seat)| {
                seat.as_ref().map_or_else(
                    || format!("{i}:unseated"),
                    |v| format!("{i}:{}({:+})", v.seat, v.octaves),
                )
            })
            .collect();
        println!(
            "{} {:?}: {} given, {} voices [{}], missed {:?}, gestures {:?}",
            r.name,
            r.role,
            r.given,
            seating.len(),
            seating.join(", "),
            counts(&r.missed),
            counts(&r.gestures)
        );
    }
    for (part, _, p) in played.parts() {
        if let Line::Notes(_, voices) = p.line(bpm)? {
            actual.extend(
                voices
                    .iter()
                    .flatten()
                    .map(|n| (*part, n.at, n.len, n.v.pitch.to_bits())),
            );
        }
    }
    expected.sort();
    actual.sort();
    if expected != actual {
        return Err("unaccounted attack or pitch".into());
    }
    println!("{name} pitched {lost}/{notes} missed, drums {absent}/{drums} missed");
    render(&played, name, write)
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let usage = "cross FIRST LAST [write]";
    let first: u64 = args.next().ok_or(usage)?.parse()?;
    let last: u64 = args.next().ok_or(usage)?.parse()?;
    let write = args.next().as_deref() == Some("write");
    for seed in first..=last {
        let a = thall::thall(&Takes::of(seed), &Default::default())?;
        let b = dubstep::dubstep(&Takes::of(seed), &Default::default())?;
        cross(
            &a,
            electronic(&b)?,
            &format!("thall-{seed}-electronic"),
            write,
        )?;
        cross(
            &b,
            electric(&a)?,
            &format!("dubstep-{seed}-electric"),
            write,
        )?;
        if write {
            render(&a, &format!("thall-{seed}"), true)?;
            render(&b, &format!("dubstep-{seed}"), true)?;
        }
    }
    Ok(())
}
