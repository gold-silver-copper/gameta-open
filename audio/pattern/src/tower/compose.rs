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
    // Prefer a genuinely different answer if the pool has one.
    let alternatives: Vec<_> = h.rows.iter().filter(|r| *r != primary).collect();
    let reply = rng.pick(&alternatives).copied().unwrap_or(primary);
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
    // Two bars of call with a breath before the reply. The answer keeps
    // its attack rhythm, turns the contour and lands back on the tonic.
    let mut degree = 0;
    for bar in 0..2 {
        let mut step = 0;
        let end = if bar == 0 { 15 } else { 13 };
        while step < end {
            let len =
                i64::from(*pick(&mut rng, spec.voices.lengths, "motif length")?).min(end - step);
            if len == 0 {
                return refuse("zero motif length");
            }
            motif.push(MotifNote {
                at: Q::sixteenths(16 * bar + step),
                len: Q::sixteenths(len),
                degree,
            });
            step += len;
            degree = (degree + *pick(&mut rng, &[-2, -1, 1, 1, 2, 3], "interval")?).clamp(-2, 6);
        }
    }
    let last = motif.len().saturating_sub(1);
    for i in 0..=last {
        if let Some(m) = motif.get(i).copied() {
            motif.push(MotifNote {
                at: m.at.plus(Q::bars(2))?,
                degree: if i == last { 0 } else { 2 - m.degree },
                ..m
            });
        }
    }
    Plan::new(bpm, key, scale, Q::bars(total), sections, chords, motif)
}

/// Occurrences are local to their function, not to their name. An extra
/// opening therefore doesn't change which hard section is the return.
pub(super) fn occurrences(plan: &Plan) -> impl Iterator<Item = (usize, &PlannedSection)> {
    let mut counts = std::collections::HashMap::new();
    plan.sections.iter().map(move |s| {
        let count = counts.entry(s.role).or_insert(0);
        let pass = *count;
        *count += 1;
        (pass, s)
    })
}

#[derive(Clone, Copy)]
struct Position {
    pass: usize,
    local: usize,
}

impl Position {
    fn phrase(self) -> usize {
        self.local / 4
    }
    fn turn(self) -> bool {
        self.local % 4 == 3
    }
    fn answer(self) -> bool {
        !(self.phrase() + self.pass).is_multiple_of(2)
    }

    // Keep the downbeat for the root, move the reply around the snare.
    fn rhythm(self, role: Kind, [call, reply]: [u16; 2]) -> u16 {
        let mask = if self.local.is_multiple_of(2) {
            call
        } else {
            reply
        };
        if mask == 0 {
            return 0;
        }
        match role {
            Kind::Bass if self.turn() => {
                (mask & 0x0fff) | if self.answer() { 0x5000 } else { 0x2000 }
            }
            Kind::Bass if self.answer() => mask ^ 0x0040,
            Kind::Chords if self.turn() => (mask & 0x0fff) | 0x0800,
            Kind::Chords if self.answer() => mask.rotate_left(2),
            Kind::Colour if self.answer() => mask.rotate_left(3),
            _ => mask,
        }
    }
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
    for (pass, s) in occurrences(p) {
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
            let pos = Position { pass, local };
            let closing = Q::bars(b + 1) >= s.span.to();
            let fill = (pos.turn() || closing) && (s.role == Role::Hard || rng.chance(r.fill));
            let long = (local % 8 == 7 || closing) && rng.chance(0.5 + 0.5 * r.fill);
            let beat = grid / 4;
            let feel = match (r.feel, s.role, pos.answer()) {
                (Feel::Half, Role::Hard, true) => Feel::Straight,
                (Feel::Straight, Role::Hard, true) => Feel::Double,
                _ => r.feel,
            };
            // Let the closing beat accelerate into a lift's hand-off.
            // Rolls are durations and rates, not independent hat attacks.
            let rising = s.role == Role::Lift;
            let roll_rate = f32::from(r.roll_rate) * p.bpm.get() as f32 / 60.0;
            for step in 0..grid {
                let at = Q::bars(b).plus(unit.times(step)?)?;
                if !s.span.holds(at) {
                    continue;
                }
                // A climb rolls in measured beats rather than firing a
                // machine gun of independent, equally loud strokes.
                if rising && step % beat == 0 {
                    let beats_left = s.span.to().minus(at)?.times(4)?;
                    let rate = if beats_left <= Q::bars(2) {
                        8.0
                    } else if beats_left <= Q::bars(8) {
                        4.0
                    } else {
                        2.0
                    };
                    notes.push(Placed {
                        at,
                        len: Q::ratio::<1, 4>().min(s.span.to().minus(at)?),
                        v: Struck {
                            drum: Drum::Snare,
                            vel: Vel::new(0.28 + 0.62 * f64::from(heat))?,
                            tune: 8.0 * heat - 3.0,
                            roll: Some(rate * p.bpm.get() as f32 / 60.0),
                        },
                    });
                }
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
                if fill && !rising && step >= grid - beat * (if long { 2 } else { 1 }) {
                    // A falling tom run alternates with a snare pick-up.
                    // Every fourth turn leaves a hole for the downbeat.
                    let left = grid - step;
                    let drum = match (pos.answer(), left) {
                        (_, 1) if local % 16 == 15 => continue,
                        (true, 1) => Drum::Kick,
                        (true, _) if left % 2 == 0 => Drum::Snare,
                        (true, _) => Drum::Ghost,
                        (false, 1) => Drum::FloorTom,
                        (false, 2) => Drum::MidTom,
                        (false, _) => Drum::HighTom,
                    };
                    strike(drum, if drum == Drum::Ghost { 0.44 } else { 0.83 }, false)?;
                    continue;
                }
                let backbeat = match feel {
                    Feel::Half => step == 2 * beat,
                    Feel::Straight => step % (2 * beat) == beat,
                    Feel::Double => step % beat == beat / 2,
                };
                if backbeat && !rising && rng.chance(density) {
                    strike(Drum::Snare, 0.94, false)?;
                }
                for lane in r.groove {
                    if lane.drum == Drum::Snare && (rising || backbeat) {
                        continue;
                    }
                    let [call, answer] = lane.masks;
                    let mask = if local.is_multiple_of(2) {
                        call
                    } else {
                        answer
                    };
                    let mut hit = mask & (1u32 << step) != 0;
                    if pos.answer() && step > 0 {
                        if lane.drum == Drum::Kick && step == grid - beat - 1 {
                            hit = !hit;
                        }
                        if lane.drum == Drum::Hat && step % beat == beat - 1 {
                            hit = true;
                        }
                    }
                    if !hit || (step != 0 && !rng.chance(density)) {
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

fn events(
    v: PartSpec,
    p: &Plan,
    b: usize,
    pos: Position,
    role: Kind,
) -> Result<Vec<MotifNote>, Refused> {
    let local = pos.local;
    let origin = Q::bars(b as i64);
    let mut events = Vec::new();
    match v.figure {
        Figure::Motif => {
            let cycle = p.motif.iter().map(|m| m.at.floor()).max().unwrap_or(0) + 1;
            for m in &p.motif {
                if m.at.floor() == local as i64 % cycle {
                    let at = origin.plus(m.at.minus(Q::bars(m.at.floor()))?)?;
                    // On returns split the tail of a held note into a
                    // neighbour and a resolution. Keep its breath intact.
                    let ornament = pos.answer() && local % 2 == 1 && m.len >= Q::sixteenths(3);
                    let len = if ornament {
                        m.len.minus(Q::sixteenths(1))?
                    } else {
                        m.len
                    };
                    events.push(MotifNote {
                        at,
                        len,
                        degree: m.degree,
                    });
                    if ornament {
                        events.push(MotifNote {
                            at: at.plus(len)?,
                            len: Q::sixteenths(1),
                            degree: m.degree.saturating_add(if pos.turn() { -1 } else { 1 }),
                        });
                    }
                }
            }
        }
        Figure::Sustain => {
            let c = p.chords.get(b);
            if local.is_multiple_of(4) || b.checked_sub(1).and_then(|i| p.chords.get(i)) != c {
                let bars = p
                    .chords
                    .iter()
                    .skip(b)
                    .take(4 - local % 4)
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
            let mask = pos.rhythm(role, v.masks);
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
    for (pass, s) in occurrences(p) {
        if !s.active.contains(role) {
            continue;
        }
        for (b, &c) in p.chords.iter().enumerate() {
            let bar = Q::bars(b as i64);
            if bar >= s.span.to() || bar.plus(Q::BAR)? <= s.span.from() {
                continue;
            }
            let local = b - s.span.from().floor() as usize;
            let pos = Position { pass, local };
            let heat = intensity(s, b as i64);
            let mut rng = Rng::stream(
                seed,
                seed::from_text("pitch").wrapping_add(role as u64),
                b as u64,
            );
            let tones = harmony(p, c);
            for m in events(v, p, b, pos, role)? {
                if !s.span.holds(m.at) || !rng.chance(v.density) {
                    continue;
                }
                let short =
                    rng.chance(v.short) || (role == Kind::Chords && pos.answer() && local % 2 == 1);
                let accent = m.at == bar || rng.chance(v.accent);
                let join = rng.chance(v.joined);
                let joined = !short
                    && join
                    && notes
                        .last()
                        .is_some_and(|prev| prev.at.plus(prev.len) == Ok(m.at));
                let jump =
                    rng.chance(v.octave) || (role == Kind::Lead && pass > 0 && local % 4 < 2);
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
                    if matches!(v.figure, Figure::Stack | Figure::Sustain) && pos.answer() {
                        // Invert by carrying the root over the upper voices.
                        pitch = lo + (pc - lo).rem_euclid(12);
                        if pc % 12 == root && pitch + 12 <= hi {
                            pitch += 12;
                        }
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
                        let pos = (m.degree as usize + local + pass + pos.phrase()) % tones.len();
                        if let Some(&tone) = tones.get(pos) {
                            add(tone)?;
                        }
                    }
                    Figure::Motif => {
                        let answer = if pos.answer() && !pos.turn() {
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
