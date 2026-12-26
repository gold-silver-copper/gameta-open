//! Desk, break decks, theme tapes and live instruments, in score order.
use super::*;

pub(super) fn chart(song: &Song, spec: &WorldSpec, cues: &[Cue]) -> Result<Chart, Refused> {
    let p = song.plan;
    let treatment = &spec.play;
    let end = p.secs.last().map_or(Q::ZERO, |s| s.span.to());
    // Each section's own level into the master: the hard sections at 0 dB,
    // the quiet ones under them by their own (the world's share of it), so
    // the master's glue meets them quiet and leaves them so. (Set against
    // his exports by `examples/ears.rs`: his quiet sections sit 5 to 7 LU
    // under his drops.)
    let mut level = Line::new();
    let arc = arc(&p.secs, spec.levels.quiet, treatment.arc);
    for (s, (from, to)) in p.secs.iter().zip(arc) {
        step(
            &mut level,
            s.span.from(),
            from + treatment.trim,
            Q::ratio::<1, 64>(),
        )?;
        // (A build rises through its bars: held at its own level it lost 3
        // to 4 dB bar by bar as its barrages took the break away.)
        if to.to_bits() != from.to_bits() {
            level.to(s.span.to().minus(Q::ratio::<1, 64>())?, to + treatment.trim)?;
        }
    }
    // (A cut is dead silence: the room's return is shut through it too, so
    // nothing played before rings on in the hole.)
    let mut ducked = Line::new();
    ducked.to(Q::ZERO, 0.0)?;
    for c in &joined(lane::spans(cues, |g| g == Gesture::Cut), TICK)? {
        step(&mut ducked, c.from().minus(EDGE)?.max(Q::ZERO), -96.0, EDGE)?;
        // (A cut that ends the song never lets the room back.)
        if c.to() < end {
            step(&mut ducked, c.to(), 0.0, EDGE)?;
        } else {
            // Keep the entire mix closed, including any dry release
            // still in a strip when its last silent span expires.
            step(&mut level, c.from().minus(EDGE)?, -96.0, EDGE)?;
        }
    }
    let (space, room_cut, stage) = treatment.room();
    Ok(Chart {
        bpm: Bpm::whole(p.bpm)?,
        end,
        key: 24 + song.h.key,
        sections: p
            .secs
            .iter()
            .map(|s| Marked {
                name: s.kind.name(),
                role: s.kind.role(),
                span: s.span,
            })
            .collect(),
        desk: Desk {
            // (The dark profile five decibels less into its clip: at its own
            // make-up a song's crest fell under 7 dB and its drops did not
            // arrive; three more decibels of low shelf, for the weight under
            // 60 Hz his heaviest exports carry.)
            master: treatment.master,
            space,
            stage,
            room_low_cut: Some(room_cut),
            echo_return: Line::new(),
            room_return: ducked,
            room_decay: Line::new(),
            level,
        },
    })
}

fn crush(spans: &[(Span, f32, f32)]) -> Result<Option<Box<(Line, Line)>>, Refused> {
    if spans.is_empty() {
        return Ok(None);
    }
    let (mut bits, mut rate) = (Line::new(), Line::new());
    bits.to(Q::ZERO, 16.0)?;
    rate.to(Q::ZERO, lower::RATE as f32)?;
    // (Crushes that meet are one run: the later's numbers from where it
    // starts, as a crush of crushes steps deeper lap by lap.)
    let mut runs: Vec<(Span, Vec<Crushed>)> = Vec::new();
    for (span, b, hold) in spans {
        match runs.last_mut() {
            Some(last) if span.from() <= last.0.to().plus(TICK)? => {
                last.0 = Span::new(last.0.from(), last.0.to().max(span.to()))?;
                let differs = (last.1.last()).is_none_or(|x| x.1 != *b || x.2 != *hold);
                if differs && span.from() > last.0.from() {
                    last.1.push((span.from(), *b, *hold));
                }
            }
            _ => runs.push((*span, vec![(span.from(), *b, *hold)])),
        }
    }
    for (span, steps) in &runs {
        for (at, b, hold) in steps {
            step(&mut bits, *at, *b, EDGE)?;
            step(&mut rate, *at, lower::RATE as f32 / hold, EDGE)?;
        }
        step(&mut bits, span.to(), 16.0, EDGE)?;
        step(&mut rate, span.to(), lower::RATE as f32, EDGE)?;
    }
    Ok(Some(Box::new((bits, rate))))
}

/// A constant filter corner, or no filter.
fn corner(hz: Option<f32>) -> Result<Line, Refused> {
    let mut line = Line::new();
    if let Some(hz) = hz {
        line.to(Q::ZERO, hz)?;
    }
    Ok(line)
}

/// Where each part stands in the world's room (m across, away from the
/// wall behind the pair, and up; the pair is at 3, 1, 1.6): the two
/// drummers either side with the third break behind them, the lead in
/// front, the band and the pads at the back. None where the world has
/// no such room. The kick, the barrage and the sub stand nowhere: dry.
fn stand(score: &Score, name: &str) -> Option<[f32; 3]> {
    score.chart.desk.stage?;
    match name {
        "lead break" => Some([2.2, 3.2, 1.0]),
        "other break" => Some([3.8, 3.2, 1.0]),
        "third break" => Some([3.0, 3.8, 1.0]),
        "theme lead" | "theme octave" => Some([3.0, 2.2, 1.4]),
        "hook" => Some([3.6, 2.4, 1.4]),
        "theme band" => Some([1.4, 3.6, 1.2]),
        "theme pad" => Some([4.8, 4.2, 1.2]),
        "pad" => Some([1.0, 4.4, 1.5]),
        "riser" => Some([3.0, 4.6, 2.0]),
        _ => None,
    }
}

pub(super) fn decks(
    score: &mut Score,
    spec: &WorldSpec,
    breaks: Breaks,
    drums: Drums,
) -> Result<(), Refused> {
    let lead = breaks.lead.record;
    let other = breaks.other.record;
    let third = breaks.third.map(|d| d.record);
    let crushed = crush(&drums.crush)?;
    let bpm = score.chart.bpm;
    // (The other break's top rolled off as the lead's is, where it is
    // played up three semitones or more: a record sped up is brittle; one
    // near its own speed keeps its air.)
    let up = match other.fit {
        Fit::Record => 12.0 * (bpm.get() / other.take.bpm.get()).log2(),
        Fit::Hybrid { semis } => f64::from(semis),
    };
    let other_lp = corner((up >= 3.0).then_some(spec.open))?;
    // (Every song has the part: where it has no third break, its take is
    // silent and it plays nothing.)
    for (name, record, phrases, lowpass) in [
        ("lead break", Some(lead), drums.lead, drums.lead_lp),
        ("other break", Some(other), drums.other, other_lp),
        ("third break", third, drums.third, corner(Some(spec.open))?),
    ] {
        let (take, fit, level, floor) = match record {
            Some(b) => {
                // (A noise break's own floor at 150 Hz: its distorted kick doubled the
                // sub, and at half speed it thudded at 34 Hz.)
                let floor = match b.family {
                    Family::Noise => Some(spec.break_floor.unwrap_or(0.0).max(150.0)),
                    _ => spec.break_floor,
                };
                (b.take, b.fit, b.family.level(), floor)
            }
            None => (
                Take {
                    bpm,
                    players: Vec::new(),
                    chain: spec.play.theme_chain,
                    length: Q::BAR,
                    tail: Q::ZERO,
                    marks: Vec::new(),
                },
                Fit::Record,
                0.0,
                spec.break_floor,
            ),
        };
        let out = Out::Strip(Strip {
            lowpass,
            highpass: corner(floor)?,
            crush: crushed.clone(),
            ..Strip::plain(Track {
                level: level + spec.levels.decks,
                place: stand(score, name),
                room: Some(-20.0),
                bell: Some(synth::fx::desk::Bell {
                    hz: 205.0,
                    q: 1.2,
                    db: 1.6,
                }),
                ..Track::LOW
            })
        });
        score.tape(
            name,
            // (A break's plays are kept inside their slices: chopped, a
            // play read on into the next drum on the reel, a click after
            // the sixteenth, and a swung slice struck the next drum early.)
            Tape {
                take,
                grid: Q::sixteenths(1),
                phrases,
                fit,
                inside: true,
            },
            out,
        )?;
    }
    Ok(())
}

pub(super) fn theme(
    score: &mut Score,
    spec: &WorldSpec,
    theme: Theme,
    mut stems: Stems,
) -> Result<(), Refused> {
    let levels = spec.levels;
    let bpm = score.chart.bpm;
    let take = |players, marks| Take {
        bpm,
        players,
        chain: spec.play.theme_chain,
        length: Q::bars(8),
        tail: Q::BAR,
        marks,
    };
    let mut all = vec![theme.lead.clone()];
    all.extend(theme.band.iter().cloned());
    all.extend(theme.pad.iter().cloned());
    let mut all_marks = [
        theme.lead_marks.clone(),
        theme.band_marks.clone(),
        theme.pad_marks.clone(),
    ]
    .concat();
    all_marks.sort_by_key(|m| m.0);
    let hook_take = take(all, all_marks);
    // (Every song has both parts: where the world has no octave or no pad,
    // the part's take is silent and it plays nothing.)
    let optional = |voice: Option<Box<dyn Voice>>, marks, phrases: &mut Vec<Cuts>| {
        if voice.is_none() {
            phrases.clear();
            return take(Vec::new(), Vec::new());
        }
        take(voice.into_iter().collect(), marks)
    };
    let octave = optional(theme.octave, theme.lead_marks.clone(), &mut stems.octave);
    let pad = optional(theme.pad, theme.pad_marks, &mut stems.pad);
    let lead = take(vec![theme.lead], theme.lead_marks);
    let band = take(theme.band, theme.band_marks);
    let level = levels.lead + theme.lift;
    // (The lead's octave 4 dB under it; the pad at the band's level.)
    for (name, take, phrases, level, lowpass) in [
        ("theme lead", lead, stems.lead, level, Line::new()),
        ("theme band", band, stems.band, levels.band, Line::new()),
        (
            "theme octave",
            octave,
            stems.octave,
            levels.lead - 4.0 + theme.lift,
            Line::new(),
        ),
        ("theme pad", pad, stems.pad, levels.band, Line::new()),
        ("hook", hook_take, stems.hook, levels.hook, stems.hook_lp),
    ] {
        let out = Out::Strip(Strip {
            lowpass,
            ..Strip::plain(Track {
                level,
                place: stand(score, name),
                room: Some(levels.room),
                width: 1.2,
                ..Track::PLAIN
            })
        });
        score.tape(
            name,
            Tape {
                take,
                fit: Fit::Record,
                grid: Q::sixteenths(1),
                phrases,
                inside: false,
            },
            out,
        )?;
    }
    Ok(())
}

pub(super) fn live(
    score: &mut Score,
    spec: &WorldSpec,
    sound: KickSound,
    live: Live,
    cues: &[Cue],
) -> Result<(), Refused> {
    let treatment = &spec.play;
    // (The pad's notes are not punched by the lane: struck again after
    // each cut, they changed how many voices the pad needs across the song,
    // and a host swapping two songs whose edits differ could not keep the
    // pad, so a held chord restarted. Its fader closes through the moves
    // that clear the band instead, and the chord rings on under it.)
    let silent = |level: f32, plain: Track, which: fn(Gesture) -> bool| -> Result<Out, Refused> {
        let mut spans = lane::spans(cues, which);
        spans.extend_from_slice(&live.quiet);
        Ok(Out::Strip(Strip {
            silent: joined(spans, TICK)?,
            ..Strip::plain(Track { level, ..plain })
        }))
    };
    let sound = match sound {
        KickSound::Gabber => gabber::GABBER,
        KickSound::Hard => gabber::HARDKICK,
        KickSound::Boom => gabber::BOOM,
        KickSound::Punch => gabber::PUNCH,
        KickSound::DistortedPunch => gabber::DISTORTED_PUNCH,
        KickSound::Speedcore => gabber::SPEEDCORE,
        KickSound::Terror => gabber::TERROR,
    };
    // (A barrage's hits, each shorter than a sixteenth, on a kick of their
    // own cut at each note's end; the kick's other hits ring as they did.)
    let (barrage, kicks): (Vec<_>, Vec<_>) =
        (live.kick.into_iter()).partition(|n| n.len < Q::sixteenths(1));
    let kick = |notes| Voiced {
        recipe: Gabber::new(sound),
        notes,
        pitch: Some(Gabber::PITCH),
        // (Its own clean sub out: the 808 is the sub, and the two on one
        // pitch cancel or boom beat to beat.)
        levels: vec![(Gabber::SUB, -30.0)],
    };
    let low = silent(-9.0, Track::LOW, Gesture::stops)?;
    score.cut_kick("barrage", kick(barrage), low.clone())?;
    let kick = score.voiced("kick", kick(kicks), low)?;
    let under = silent(spec.sub, Track::LOW, |g| g == Gesture::Cut)?;
    // (The two are on one note and know nothing of each other's phase.
    // Where the kick is the louder of them in the bottom (a gabber or a
    // hard kick over the 808, the witch's boom) the sub ducks under its
    // body, and both get back the bottom that costs: by the `lowpair`
    // example, the pair's level from stroke to stroke spreads 0.8 to 1.5
    // dB for 2.0 to 2.2 untreated, at the same bottom. Where the sub is
    // the louder (the other worlds' punches and booms) a duck takes the
    // louder away, and where they hardly coincide (metal) there is
    // nothing to cure: there they pass as they come.)
    let (cure, lift) = treatment.low_pair;
    match treatment.sound {
        SubSound::Eight(preset) => {
            let sub = Voiced {
                recipe: Eights::new(preset),
                notes: live.sub,
                pitch: Some(Eights::PITCH),
                levels: Vec::new(),
            };
            let sub = score.voiced("sub", sub, under)?;
            score.meet(kick, sub, cure, lift)?;
        }
        SubSound::Tone(preset) => {
            let sub = Voiced {
                recipe: Band::new(preset),
                notes: live.sub,
                pitch: Some(Band::PITCH),
                levels: Vec::new(),
            };
            let sub = score.voiced("sub", sub, under)?;
            score.meet(kick, sub, cure, lift)?;
        }
    }
    score.pads(
        "pad",
        Pads {
            setting: pad::DARK.pad,
            notes: live.pad,
            out: silent(
                spec.levels.pad,
                Track {
                    place: stand(score, "pad"),
                    room: Some(-8.0),
                    width: 1.4,
                    ..Track::PLAIN
                },
                Gesture::clears,
            )?,
        },
    )?;
    score.voiced(
        "riser",
        Voiced {
            recipe: Riser::new(riser::NOISE),
            notes: live.rise,
            pitch: Some(Riser::PITCH),
            levels: Vec::new(),
        },
        silent(
            -14.0,
            Track {
                place: stand(score, "riser"),
                room: Some(-10.0),
                ..Track::PLAIN
            },
            Gesture::stops,
        )?,
    )?;
    Ok(())
}
