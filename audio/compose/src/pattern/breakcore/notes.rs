//! Name what actually played, in publication order.

use super::*;

impl Cells {
    pub(super) fn describe(&self, n: usize) -> String {
        self.order
            .iter()
            .take(n)
            .map(|o| format!("{o:?}"))
            .collect::<Vec<_>>()
            .join("+")
    }
}

pub(super) fn publish(
    score: &mut Score,
    passes: &[Pass],
    edits: Edits,
    song: &Song,
    breaks: &Breaks,
    voice: &str,
) -> Result<(), Refused> {
    score.drew("form", song.plan.form.to_string());
    sections(score, passes, &edits.cells, edits.quiets)?;
    let h = song.h;
    let cells = &edits.cells;
    let drawn_cells: Vec<String> = (cells.cells.iter())
        .map(|c| {
            (c.iter())
                .map(|m| format!("{:?} {}-{}", m.kind(), m.from, m.to()))
                .collect::<Vec<_>>()
                .join(" + ")
        })
        .collect();
    score.drew(
        "falls",
        match passes.iter().find(|s| s.falls) {
            Some(s) => format!("{} from bar {}", s.kind.name(), s.span.from().floor() + 1),
            None => "none".to_string(),
        },
    );
    score.drew(
        "nest",
        match edits.nest {
            Some(x) => format!("{x:?} | {}", edits.nests.join(", ")),
            None => "none".to_string(),
        },
    );
    score.drew(
        "cells",
        format!("{} | {}", drawn_cells.join("; "), edits.motifs.join(", ")),
    );
    score.drew(
        "mode",
        format!(
            "{} {}",
            h.mode(),
            [
                "C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"
            ]
            .get(h.key as usize)
            .copied()
            .unwrap_or("?")
        ),
    );
    let lead = &breaks.lead.record;
    let other = &breaks.other.record;
    let third = breaks.third.as_ref().map(|deck| &deck.record);
    score.drew("lead break", format!("{:?}", lead.family));
    score.drew("other break", format!("{:?}", other.family));
    score.drew("lead body", lead.body.clone());
    score.drew("other body", other.body.clone());
    score.drew(
        "third body",
        third.map_or_else(|| "none".into(), |b| b.body.clone()),
    );
    score.drew(
        "third break",
        third.map_or_else(|| "none".into(), |b| format!("{:?}", b.family)),
    );
    score.drew("kick", format!("{:?}", song.plan.kick));
    score.drew("lead", voice.to_string());
    Ok(())
}

fn sections(
    score: &mut Score,
    passes: &[Pass],
    cells: &Cells,
    quiets: Vec<String>,
) -> Result<(), Refused> {
    let mut said = Vec::new();
    let mut theme = Vec::new();
    let mut bass = Vec::new();
    let mut hook = Vec::new();
    let mut builds = Vec::new();
    let mut treats = Vec::new();
    let mut treated = Vec::new();
    let mut again = Vec::new();
    let mut handovers = Vec::new();
    for (k, s) in passes.iter().enumerate() {
        let name = s.kind.name();
        let at = s.span.from();
        if let Some((way, r)) = s.way {
            said.push((s.span.to().minus(Q::BAR)?, way.said()));
            if r > 0
                && let Some(next) = passes.get(k + 1)
            {
                handovers.push(format!(
                    "{way:?} from the {name} into the {}, {} times",
                    next.kind.name(),
                    r + 1
                ));
            }
        }
        if s.hard() {
            let mut line = format!("{name} {:?}", s.line);
            if s.devs > 0 {
                line.push(' ');
                line.push_str(&cells.describe(s.devs));
            }
            bass.push(line);
            hook.push(format!("{name} {:?}", s.hook));
            if s.round > 0 {
                again.push(format!("{name} {}", s.round + 1));
            }
        }
        if let Some(build) = s.build {
            builds.push(format!("{build:?}"));
        }
        let mut t = Vec::new();
        if let Some(r) = s.crushed {
            t.push(if r == 0 { "crushed" } else { "crushed deeper" });
        }
        for (on, what) in [
            (s.pedal, "pedal"),
            (s.doubled, "doubled"),
            (s.layered, "hats layered"),
            (s.kind == Sec::Slam && s.round % 2 == 1, "turned round"),
        ] {
            if on {
                t.push(what);
            }
        }
        if !t.is_empty() {
            treated.push(format!("{name} {}", t.join("+")));
        }
        treats.extend(t.into_iter().map(|w| (at, w)));
        if s.falls {
            treats.push((at, "falling fragments"));
        }
        if let Some(st) = &s.singing {
            let what = match st.devs {
                0 => format!("{:?}", st.recast),
                n => cells.describe(n),
            };
            theme.push(format!("{name} {what}"));
            for op in cells.order.iter().take(st.devs) {
                let what = match op {
                    CellOp::Fragment => "theme: its first two bars",
                    CellOp::Retrograde => "theme: bars reversed",
                    CellOp::Displace => "theme: answer first",
                    CellOp::Sequence => "theme: up an octave",
                };
                treats.push((at, what));
            }
        }
    }
    score.publish_said(said);
    score.publish_treated(treats);
    again.extend(handovers);
    for (key, items) in [
        ("theme", theme),
        ("bass", bass),
        ("hook", hook),
        ("builds", builds),
        ("quiet moves", quiets),
        ("treated", treated),
        ("each time", again),
    ] {
        score.drew(key, items.join(", "));
    }
    Ok(())
}
