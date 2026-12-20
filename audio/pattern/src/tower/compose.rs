//! One interpreter for the five specs. Separate named streams make a
//! substitution local: a new chord vocabulary cannot redraw the kit.
use super::genre::{Feel, Figure, GenreSpec, PartSpec, RhythmSpec, Shape};
use super::{
    Arrangement, Band, BarChord, MotifNote, Plan, PlannedSection, Report, Scale, TowerLock, Track,
};
use crate::form::Placed;
use crate::line::{Intent, Line, Note, Sweep, Voice};
use crate::score::{Bpm, Glide, Role, Score, Struck, Vel};
use crate::time::{Q, Refused, Span, refuse};
use instruments::{Kind, node::Drum};
use seed::Rng;

fn pick<'a, T>(rng: &mut Rng, choices: &'a [T], what: &str) -> Result<&'a T, Refused> {
    rng.pick(choices)
        .ok_or_else(|| Refused(format!("no {what} in spec")))
}

fn class(key: i32, scale: Scale, degree: i32) -> i32 {
    let steps = scale.steps();
    let rank = degree.rem_euclid(steps.len() as i32) as usize;
    (key + steps.get(rank).copied().unwrap_or(0)) % 12
}

/// Round the requested length once. Round internal boundaries to two-bar
/// phrases where there is room, reserving a bar for every remaining row.
pub fn plan(spec: &GenreSpec, seed: u64, target_secs: Option<f32>) -> Result<Plan, Refused> {
    let f = spec.form;
    let mut rng = Rng::stream(seed, seed::from_text("form"), 0);
    let (lo, hi) = f.tempo;
    let (a, b) = f.key;
    let secs = target_secs.unwrap_or(f.target_secs);
    if !(20.0..=400.0).contains(&lo)
        || !(lo..=400.0).contains(&hi)
        || !(0..12).contains(&a)
        || !(a..12).contains(&b)
        || !(1.0..=3600.0).contains(&secs)
    {
        return refuse("invalid tempo, key or length");
    }
    let bpm = Bpm::whole(rng.range(lo, hi).round() as u32)?;
    let key = a + rng.below((b - a + 1) as usize) as i32;
    let total = (f64::from(secs) * bpm.get() / 240.0).round() as i64;
    if f.sections.is_empty()
        || total < f.sections.len() as i64
        || f.sections.iter().any(|s| s.bars == 0)
    {
        return refuse("form needs at least one bar per section");
    }
    let weight: i64 = f.sections.iter().map(|s| i64::from(s.bars)).sum();
    let (mut from, mut written) = (0, 0);
    let mut sections = Vec::new();
    for (k, s) in f.sections.iter().enumerate() {
        written += i64::from(s.bars);
        let left = (f.sections.len() - k - 1) as i64;
        let nearest = 2 * ((written * total + weight) / (2 * weight));
        let to = if left == 0 {
            total
        } else {
            nearest.clamp(from + 1, total - left)
        };
        sections.push(PlannedSection {
            name: s.name,
            role: s.role,
            span: Span::new(Q::bars(from), Q::bars(to))?,
            energy: s.energy,
            active: s.active,
        });
        from = to;
    }
    let h = spec.harmony;
    if h.shapes.is_empty()
        || h.shapes
            .iter()
            .any(|s| matches!(s, Shape::Degrees([]) | Shape::Semitones([])))
        || h.bars_per_chord == 0
    {
        return refuse("empty voicing or harmonic rhythm");
    }
    let mut rng = Rng::stream(seed, seed::from_text("harmony"), 0);
    let scale = *pick(&mut rng, h.scales, "scale")?;
    let primary = pick(&mut rng, h.rows, "progression")?;
    let reply = pick(&mut rng, h.rows, "progression")?;
    let mut chords = Vec::new();
    for (k, s) in sections.iter().enumerate() {
        let count = s.span.len()?.floor() as usize;
        let hold = usize::from(h.bars_per_chord);
        for bar in 0..count {
            let i = bar / hold;
            let row = if (k + i / 4) % 2 == 0 { primary } else { reply };
            let last = (i + 1) * hold >= count;
            let root = if last && k + 1 == sections.len() {
                0
            } else {
                row.get(i % 4).copied().unwrap_or(0)
            };
            let shape = h
                .shapes
                .get(i % h.shapes.len())
                .ok_or_else(|| Refused("missing chord shape".into()))?;
            let mut mask = 0;
            match shape {
                Shape::Degrees(intervals) => {
                    for interval in *intervals {
                        mask |= 1 << class(key, scale, root.saturating_add(*interval));
                    }
                }
                Shape::Semitones(intervals) => {
                    for interval in *intervals {
                        mask |= 1 << ((class(key, scale, root) + interval.rem_euclid(12)) % 12);
                    }
                }
            }
            chords.push(BarChord {
                root_degree: root,
                pitch_classes: mask,
            });
        }
    }
    let mut rng = Rng::stream(seed, seed::from_text("motif"), 0);
    let mut motif = Vec::new();
    let (mut step, mut degree) = (0, 0);
    while step < 32 {
        let len = i64::from(*pick(&mut rng, spec.voices.lengths, "motif length")?).min(32 - step);
        if len == 0 {
            return refuse("zero motif length");
        }
        motif.push(MotifNote {
            at: Q::sixteenths(step),
            len: Q::sixteenths(len),
            degree: if step + len == 32 { 0 } else { degree },
        });
        step += len;
        degree = (degree + *pick(&mut rng, &[-2, -1, 1, 1, 2, 3], "interval")?).clamp(-2, 6);
    }
    Plan::new(bpm, key, scale, Q::bars(total), sections, chords, motif)
}

fn intensity(s: &PlannedSection, bar: i64) -> f32 {
    let length = (s.span.to().to_f64() - s.span.from().to_f64()).max(1.0);
    let progress = ((bar as f64 + 0.5 - s.span.from().to_f64()) / length).clamp(0.0, 1.0) as f32;
    s.energy
        * match s.role {
            Role::Lift => 0.55 + 0.45 * progress,
            Role::Close => 1.0 - 0.6 * progress,
            _ => 1.0,
        }
}

fn probability(x: f32) -> bool {
    (0.0..=1.0).contains(&x)
}

fn drums(r: RhythmSpec, p: &Plan, seed: u64) -> Result<Line, Refused> {
    if !(4..=32).contains(&r.grid) || !r.grid.is_multiple_of(4) {
        return refuse("groove grid must divide into four beats");
    }
    if !probability(r.roll)
        || !probability(r.fill)
        || r.density.iter().any(|(_, d)| !probability(*d))
        || r.groove.iter().any(|lane| !probability(lane.velocity))
    {
        return refuse("invalid groove density, roll, fill or velocity");
    }
    let grid = i64::from(r.grid);
    let mut notes = Vec::new();
    let unit = Q::BAR.over(Q::bars(grid))?;
    for s in &p.sections {
        if !s.active.contains(Kind::Drums) {
            continue;
        }
        let density = r
            .density
            .iter()
            .find(|a| a.0 == s.role)
            .map_or(1.0, |a| a.1);
        for b in s.span.from().floor()..s.span.to().to_f64().ceil() as i64 {
            let mut rng = Rng::stream(seed, seed::from_text("drums"), b as u64);
            let local = (b - s.span.from().floor()) as usize;
            let heat = intensity(s, b);
            let turn = local % 4 == 3 || Q::bars(b + 1) >= s.span.to();
            let fill = turn && rng.chance(r.fill);
            // Let the closing beat accelerate into a lift's hand-off.
            // Rolls are durations and rates, not independent hat attacks.
            let rising = s.role == Role::Lift && r.roll > 0.0;
            let roll_rate = f32::from(r.roll_rate) * p.bpm.get() as f32 / 60.0;
            for step in 0..grid {
                let at = Q::bars(b).plus(unit.times(step)?)?;
                if !s.span.holds(at) {
                    continue;
                }
                let beat = grid / 4;
                let mut strike = |drum, velocity: f32, roll: bool| -> Result<(), Refused> {
                    let len = unit.min(s.span.to().minus(at)?);
                    if roll
                        && !(instruments::node::kit::LEAST_ROLL..=instruments::node::kit::MOST_ROLL)
                            .contains(&roll_rate)
                    {
                        return refuse(format!("hat roll at {roll_rate} strokes/second"));
                    }
                    let roll = roll.then_some(roll_rate);
                    notes.push(Placed {
                        at,
                        len,
                        v: Struck {
                            drum,
                            vel: Vel::new(f64::from(velocity * (0.5 + 0.5 * heat)))?,
                            tune: 0.0,
                            roll,
                        },
                    });
                    Ok(())
                };
                if fill && step >= grid - beat {
                    let tom = match step - (grid - beat) {
                        0 => Drum::HighTom,
                        1 => Drum::MidTom,
                        _ => Drum::FloorTom,
                    };
                    strike(tom, 0.86, false)?;
                    continue;
                }
                let backbeat = match r.feel {
                    Feel::Half => step == 2 * beat,
                    Feel::Straight => step % (2 * beat) == beat,
                    Feel::Double => step % beat == beat / 2,
                };
                if backbeat && rng.chance(density) {
                    strike(Drum::Snare, 0.94, false)?;
                }
                for lane in r.groove {
                    let [call, answer] = lane.masks;
                    let mask = if local.is_multiple_of(2) {
                        call
                    } else {
                        answer
                    };
                    if mask & (1u32 << step) == 0 || (step != 0 && !rng.chance(density)) {
                        continue;
                    }
                    let roll = lane.drum == Drum::Hat
                        && step % beat == beat / 2
                        && ((rising && step >= grid - beat) || rng.chance(r.roll));
                    strike(
                        lane.drum,
                        lane.velocity * if step % beat == 0 { 1.0 } else { 0.88 },
                        roll,
                    )?;
                }
            }
        }
    }
    Ok(Line::Drums(notes))
}

/// A chord in ascending order from its root, independent of the register
/// a player ultimately gives it. A mask of zero leaves only the root.
fn harmony(p: &Plan, c: BarChord) -> Vec<i32> {
    let root = class(p.key, p.scale, c.root_degree);
    let mut tones: Vec<_> = (root..root + 12)
        .filter(|pc| c.pitch_classes & (1 << (pc % 12)) != 0)
        .collect();
    if tones.is_empty() {
        tones.push(root);
    }
    tones
}

fn events(v: PartSpec, p: &Plan, b: usize, local: usize) -> Result<Vec<MotifNote>, Refused> {
    let origin = Q::bars(b as i64);
    let mut events = Vec::new();
    match v.figure {
        Figure::Motif => {
            let cycle = p.motif.iter().map(|m| m.at.floor()).max().unwrap_or(0) + 1;
            for m in &p.motif {
                if m.at.floor() == local as i64 % cycle {
                    let at = origin.plus(m.at.minus(Q::bars(m.at.floor()))?)?;
                    events.push(MotifNote {
                        at,
                        len: m.len,
                        degree: m.degree,
                    });
                }
            }
        }
        Figure::Sustain => {
            let c = p.chords.get(b);
            if local == 0 || b.checked_sub(1).and_then(|i| p.chords.get(i)) != c {
                let bars = p
                    .chords
                    .iter()
                    .skip(b)
                    .take_while(|x| Some(*x) == c)
                    .count();
                events.push(MotifNote {
                    at: origin,
                    len: Q::bars(bars as i64),
                    degree: 0,
                });
            }
        }
        _ => {
            let [call, answer] = v.masks;
            let mask = if local.is_multiple_of(2) {
                call
            } else {
                answer
            };
            let mut steps = (0..16).filter(|i| mask & (1 << i) != 0).peekable();
            while let Some(step) = steps.next() {
                events.push(MotifNote {
                    at: origin.plus(Q::sixteenths(step))?,
                    len: Q::sixteenths(steps.peek().copied().unwrap_or(16) - step),
                    degree: events.len() as i32,
                });
            }
        }
    }
    Ok(events)
}

fn part(v: PartSpec, role: Kind, p: &Plan, seed: u64) -> Result<Line, Refused> {
    let (lo, hi) = (i32::from(v.range.0), i32::from(v.range.1));
    if hi > 127 || hi - lo < 11 {
        return refuse("a register needs at least one octave");
    }
    if ![v.density, v.octave, v.short, v.accent, v.joined, v.glide]
        .into_iter()
        .all(probability)
    {
        return refuse(format!("invalid attack rate for {role:?}"));
    }
    let mut notes = Voice::new();
    for s in &p.sections {
        if !s.active.contains(role) {
            continue;
        }
        for (b, &c) in p.chords.iter().enumerate() {
            let bar = Q::bars(b as i64);
            if bar >= s.span.to() || bar.plus(Q::BAR)? <= s.span.from() {
                continue;
            }
            let local = b - s.span.from().floor() as usize;
            let heat = intensity(s, b as i64);
            let mut rng = Rng::stream(
                seed,
                seed::from_text("pitch").wrapping_add(role as u64),
                b as u64,
            );
            let tones = harmony(p, c);
            for m in events(v, p, b, local)? {
                if !s.span.holds(m.at) || !rng.chance(v.density) {
                    continue;
                }
                let short = rng.chance(v.short);
                let accent = m.at == bar || rng.chance(v.accent);
                let join = rng.chance(v.joined);
                let joined = !short
                    && join
                    && notes
                        .last()
                        .is_some_and(|prev| prev.at.plus(prev.len) == Ok(m.at));
                let jump = rng.chance(v.octave);
                let glide = if rng.chance(v.glide) {
                    let by = if jump || local % 4 == 3 { -12.0 } else { 7.0 };
                    Some(Glide::new(0.0, by, Q::ratio::<1, 3>(), Q::ratio::<5, 6>())?)
                } else {
                    None
                };
                let len = m.len.min(s.span.to().minus(m.at)?);
                let len = if short {
                    len.min(Q::ratio::<3, 64>())
                } else {
                    len
                };
                let mut add = |pc: i32| -> Result<(), Refused> {
                    let root = class(p.key, p.scale, c.root_degree);
                    let base = lo + (root - lo).rem_euclid(12);
                    let mut pitch = base + (pc - root).rem_euclid(12);
                    if pitch > hi {
                        pitch -= 12;
                    }
                    if jump && pitch + 12 <= hi {
                        pitch += 12;
                    }
                    notes.push(Placed {
                        at: m.at,
                        len,
                        v: Note {
                            pitch: pitch as f32,
                            vel: Vel::new(f64::from(
                                (0.4 + 0.55 * heat) * if accent { 1.0 } else { 0.8 },
                            ))?,
                            intent: Intent {
                                short,
                                accent,
                                joined,
                                glide,
                            },
                        },
                    });
                    Ok(())
                };
                match v.figure {
                    Figure::Root => add(class(p.key, p.scale, c.root_degree))?,
                    Figure::Stack | Figure::Sustain => {
                        for &tone in &tones {
                            add(tone)?;
                        }
                    }
                    Figure::Arpeggio => {
                        let pos = (m.degree as usize + local) % tones.len();
                        if let Some(&tone) = tones.get(pos) {
                            add(tone)?;
                        }
                    }
                    Figure::Motif => {
                        let answer = if local % 4 >= 2 {
                            m.degree.saturating_neg()
                        } else {
                            m.degree
                        };
                        add(class(p.key, p.scale, c.root_degree.saturating_add(answer)))?;
                    }
                }
            }
        }
    }
    Line::pitched(role, notes)
}

/// A plan owns time and harmony. A new rhythm or set of voices can be
/// auditioned against exactly the same chart, without rereading form data.
pub fn arrange(spec: &GenreSpec, plan: &Plan, seed: u64) -> Result<Arrangement, Refused> {
    plan.validate()?;
    let v = spec.voices;
    let mut tracks = vec![Track::new("kit", drums(spec.rhythm, plan, seed)?)];
    for (role, name, line) in [
        (Kind::Bass, "bass", v.bass),
        (Kind::Chords, "chords", v.chords),
        (Kind::Lead, "lead", v.lead),
        (Kind::Pad, "pad", v.pad),
        (Kind::Colour, "colour", v.colour),
    ] {
        let music = part(line, role, plan, seed)?;
        if music.count() > 0 {
            tracks.push(Track::new(name, music));
        }
    }
    if v.riser {
        let mut sweeps = Vec::new();
        for s in &plan.sections {
            if s.role == Role::Lift && s.active.contains(Kind::Colour) {
                sweeps.push(Placed {
                    at: s.span.from(),
                    len: s.span.len()?,
                    v: Sweep {
                        from_hz: 250.0,
                        to_hz: 10000.0,
                        vel: Vel::new(f64::from(s.energy))?,
                    },
                });
            }
        }
        if !sweeps.is_empty() {
            tracks.push(Track::new("rise", Line::Sweeps(sweeps)));
        }
    }
    Ok(Arrangement {
        plan: plan.clone(),
        tracks,
    })
}

/// Write all the tracks without instantiating any instrument.
pub fn compose(
    spec: &GenreSpec,
    seed: u64,
    target_secs: Option<f32>,
) -> Result<Arrangement, Refused> {
    arrange(spec, &plan(spec, seed, target_secs)?, seed)
}

/// The supplied band is independent of the spec's default line-up.
pub fn perform(
    spec: &GenreSpec,
    band: &Band,
    seed: u64,
    target_secs: Option<f32>,
) -> Result<(Score<TowerLock>, Vec<Report>), Refused> {
    band.perform(&compose(spec, seed, target_secs)?)
}
