//! A song as text (`--score PATH`): what plays it again, what the writer
//! drew, its form, its parts and tapes, and then every bar: its section,
//! its chord, what the script says of it, its moves, and what each deck
//! plays on each step.

use crate::genre::{self, Sheet, Tune};
use crate::view::decks::{letter, step_codes};
use std::fmt::Write;

/// A slice's mark as a word.
fn struck(mark: Option<compose::pattern::score::Mark>) -> &'static str {
    use compose::pattern::score::Mark;
    match mark {
        Some(Mark::Kick) => "kick",
        Some(Mark::Snare) => "snare",
        Some(Mark::Ghost) => "ghost",
        Some(Mark::Hat) => "hat",
        Some(Mark::Tom) => "tom",
        Some(Mark::Tone) => "tone",
        None => "tail",
    }
}

/// `tune`'s song, written as `sheet`, as text.
pub fn score(tune: &dyn Tune, sheet: &Sheet) -> String {
    let mut out = String::new();
    // (Writing into a String never fails.)
    let _ = head(&mut out, tune, sheet);
    let _ = bars(&mut out, sheet);
    out
}

fn head(out: &mut String, tune: &dyn Tune, sheet: &Sheet) -> std::fmt::Result {
    writeln!(out, "{} seed {}", sheet.genre, sheet.seed)?;
    writeln!(out, "again: {} {}", crate::NAME, tune.identity())?;
    writeln!(
        out,
        "{:.2} bpm, key {}, {:.2} bars, {:.1} s",
        sheet.bpm,
        genre::pc_name(sheet.key),
        sheet.bars,
        sheet.seconds()
    )?;
    for (what, drawn) in &sheet.drawn {
        writeln!(out, "drawn  {what}: {drawn}")?;
    }
    for (name, take) in tune.groups() {
        writeln!(out, "group  {name}: take {}", take + 1)?;
    }
    for (spec, v) in tune.fields() {
        let name = genre::last(spec.path);
        writeln!(
            out,
            "set    {name} = {}  ({})",
            genre::shown(&spec, v),
            spec.says
        )?;
    }
    writeln!(out, "\nFORM")?;
    for s in &sheet.sections {
        let treated = match s.treated.is_empty() {
            true => String::new(),
            false => format!("  [{}]", genre::treated_said(&s.treated)),
        };
        writeln!(
            out,
            "  bars {:>3}-{:<3} {:<12} heat {:.2}{treated}",
            s.from + 1.0,
            s.to,
            s.name,
            s.energy
        )?;
    }
    writeln!(out, "\nPARTS")?;
    for p in &sheet.parts {
        let band = if p.band { " (band)" } else { "" };
        writeln!(
            out,
            "  {:<14} {}, {} notes{band}",
            p.name,
            p.patch,
            p.notes.len()
        )?;
    }
    if !sheet.tapes.is_empty() {
        writeln!(out, "\nTAPES")?;
    }
    for (d, t) in sheet.tapes.iter().enumerate() {
        let name = sheet.parts.get(t.part).map_or("", |p| p.name);
        writeln!(
            out,
            "  {} {name}: {:.2} bpm, {}, {} slices, {} steps",
            letter(d),
            t.bpm,
            t.fit,
            t.slices.len(),
            t.steps.len()
        )?;
        let marks: Vec<String> = (t.slices.iter().enumerate())
            .map(|(k, s)| format!("{k:02} {}", struck(s.2)))
            .collect();
        writeln!(out, "    {}", marks.join(", "))?;
    }
    Ok(())
}

fn bars(out: &mut String, sheet: &Sheet) -> std::fmt::Result {
    writeln!(out, "\nSCRIPT")?;
    for bar in 0..sheet.bars.ceil().max(0.0) as u32 {
        let from = f64::from(bar);
        let section = sheet.section(from).map_or("", |(_, s)| s.name);
        let chord = sheet.chords.get(bar as usize).map_or("", String::as_str);
        let said = (sheet.script.iter())
            .find(|(at, _)| (*at - from).abs() < 1e-9)
            .map_or("", |(_, s)| s.as_str());
        writeln!(out, "{:>4} {section:<12} {chord:<8} {said}", bar + 1)?;
        for m in sheet
            .moves_in(from, from + 1.0)
            .filter(|m| m.from >= from - 1e-9)
        {
            let step = (m.from - from) * 16.0 + 1.0;
            writeln!(out, "       move at step {step:>5.2}: {}", m.said)?;
        }
        for (d, t) in sheet.tapes.iter().enumerate() {
            let steps = t.within(from, from + 1.0);
            if steps.is_empty() {
                continue;
            }
            let cells: Vec<String> = (steps.iter())
                .map(|s| {
                    let codes: Vec<String> = step_codes(s).into_iter().map(|c| c.1).collect();
                    match (s.held, codes.is_empty()) {
                        (true, _) => "..".to_owned(),
                        (_, true) => format!("{:02}", s.slice),
                        _ => format!("{:02}[{}]", s.slice, codes.join(" ")),
                    }
                })
                .collect();
            writeln!(out, "       {} {}", letter(d), cells.join(" "))?;
        }
    }
    Ok(())
}
