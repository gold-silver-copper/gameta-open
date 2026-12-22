//! The tour: a short phrase on one or two presets of every family that is
//! a node, one after another, each through a strip of one desk and its
//! master, with a table of who plays when.
//!
//! The phrase is the catalogue's for the row's role ([`Entry::tour`]): a
//! bass riff with a slide, a lead's line slurred where it can be, a pad's
//! chord held, a colour's arpeggio, a kit's groove; two bars, then a bar's
//! rest.

use crate::etudes::RATE;
use crate::sheet;
use synth::fx::desk::{Desk, Space};
use synth::instruments::node::catalogue::{Entry, PHRASE, catalogue};
use synth::song::{Beat, Song, SongBuilder, SongFrame, Tempo, TempoMap};
use std::io::Write;
use std::path::Path;

/// The rows the tour plays: the first two of each kind (one of a kind with
/// one), in the catalogue's order.
pub fn rows() -> Vec<Box<dyn Entry>> {
    let mut seen: Vec<(&'static str, usize)> = Vec::new();
    let mut out = Vec::new();
    for e in catalogue() {
        let k = e.kind();
        let count = match seen.iter_mut().find(|(n, _)| *n == k) {
            Some((_, c)) => {
                *c += 1;
                *c
            }
            None => {
                seen.push((k, 1));
                1
            }
        };
        if count <= 2 {
            out.push(e);
        }
    }
    out
}

/// One line of the tour's table: the preset, its kind, where it starts and
/// how long its phrase is (seconds).
pub struct Line {
    pub name: &'static str,
    pub kind: &'static str,
    pub start: f32,
    pub duration: f32,
}

/// Seconds in `sixteenths` sixteenths at 120 bpm.
fn seconds(sixteenths: usize) -> f32 {
    sixteenths as f32 * 0.125
}

/// A song of `rows` played one after another, each through a strip of one
/// desk and its master, at 120 bpm; its table, and how long it plays
/// (frames, its tail and latency in).
pub fn song(rows: &[Box<dyn Entry>]) -> Result<(Song, Vec<Line>, usize), String> {
    let tempo = Tempo::hold(120_000).map_err(|e| format!("{e:?}"))?;
    let map = TempoMap::anchored(RATE, (Beat::ZERO, SongFrame(0)), &[(Beat::ZERO, tempo)])
        .map_err(|e| format!("{e:?}"))?;
    let mut s = SongBuilder::new(map);
    let mut desk = Desk::new(&mut s, Space::default());
    let mut lines = Vec::new();
    let mut at = 0usize;
    for e in rows {
        let sixteenth = i64::try_from(at).map_err(|_| "a tour past any song".to_string())?;
        let used = e.tour(&mut s, &mut desk, sixteenth)?;
        lines.push(Line {
            name: e.name(),
            kind: e.kind(),
            start: seconds(at),
            duration: seconds(used),
        });
        at += PHRASE;
    }
    let song = s.build().map_err(|e| format!("the tour: {e:?}"))?;
    let frames = (seconds(at) * RATE as f32) as usize + 2 * RATE as usize + song.latency() as usize;
    Ok((song, lines, frames))
}

/// The tour rendered: interleaved stereo at [`RATE`], and its table.
pub fn tour() -> Result<(Vec<f32>, Vec<Line>), String> {
    let (song, lines, frames) = song(&rows())?;
    let late = song.latency() as usize;
    let all = synth::mixer::render(&song, frames, 2).map_err(|e| format!("the tour: {e:?}"))?;
    let channels = (all.len() / frames.max(1)).max(1);
    let out = all
        .chunks(channels)
        .skip(late)
        .flat_map(|f| {
            [
                f.first().copied().unwrap_or(0.0),
                f.get(1).copied().unwrap_or(0.0),
            ]
        })
        .collect();
    Ok((out, lines))
}

/// The table's first line.
pub const HEADER: &str = "preset\tkind\tstart_s\tduration_s";

/// The tour written to `wav` and its table beside it, both made new (a
/// name taken is refused before anything is rendered).
pub fn write(wav: &Path) -> Result<Vec<Line>, String> {
    let table = sheet::table_path(wav);
    for p in [wav, table.as_path()] {
        if p.exists() {
            return Err(format!(
                "{}: there already (the lab never overwrites a file)",
                p.display()
            ));
        }
    }
    let (out, lines) = tour()?;
    let mut text = String::from(HEADER);
    text.push('\n');
    for l in &lines {
        text.push_str(&format!(
            "{}\t{}\t{:.3}\t{:.3}\n",
            l.name, l.kind, l.start, l.duration
        ));
    }
    let mut table_file = sheet::new_file(&table)?;
    let made = match sheet::reserve_wav(wav) {
        Ok(made) => made,
        Err(e) => {
            if sheet::still_ours(&table, &table_file) {
                let _ = std::fs::remove_file(&table);
            }
            return Err(e);
        }
    };
    table_file
        .write_all(text.as_bytes())
        .map_err(|e| format!("{}: {e}", table.display()))?;
    sheet::fill_wav(made, &out)?;
    Ok(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tour plays one or two rows of every kind in the catalogue, each
    /// its own phrase in its own time.
    #[test]
    fn the_tour_takes_every_kind() {
        let rows = rows();
        let mut kinds: Vec<&str> = catalogue().iter().map(|e| e.kind()).collect();
        kinds.sort_unstable();
        kinds.dedup();
        for k in &kinds {
            let n = rows.iter().filter(|e| e.kind() == *k).count();
            assert!((1..=2).contains(&n), "{k}: {n}");
        }
    }
}
