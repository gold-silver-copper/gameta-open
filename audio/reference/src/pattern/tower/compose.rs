//! One strictly genre-blind interpreter for the five musical specs.
//! Separate named streams keep every substitution local: swapping harmony
//! never redraws the kit, and swapping rhythm never redraws the pitch chart.
use super::genre::{
    Counterpoint, Feel, Figure, FillStyle, GenreSpec, Idiom, Modulation, PartSpec, Pulse,
    RhythmSpec, Shape,
};
use super::{Arrangement, Band, BarChord, MotifNote, Plan, PlannedSection, Report, Scale, Track};
use crate::pattern::form::Placed;
use crate::pattern::line::{Intent, Line, Note, Sweep, Voice};
use crate::pattern::score::{Bpm, Glide, Role, Score, Struck, Vel};
use crate::pattern::time::{Q, Refused, Span, refuse};
use seed::Rng;
use synth::instruments::{Kind, node::Drum};

fn pick<'a, T>(rng: &mut Rng, choices: &'a [T], what: &str) -> Result<&'a T, Refused> {
    rng.pick(choices)
        .ok_or_else(|| Refused(format!("no {what} in spec")))
}

fn class(key: i32, scale: Scale, degree: i32) -> i32 {
    let steps = scale.steps();
    let rank = degree.rem_euclid(steps.len() as i32) as usize;
    (key + steps.get(rank).copied().unwrap_or(0)).rem_euclid(12)
}

/// Maps a continuous signed scale degree to a MIDI pitch anchored around
/// `home_midi`, clamped gently into `[lo, hi]` by octaves — zero mod-12
/// wraparound cliffs when stepping across degree 0.
fn diatonic_midi(key: i32, scale: Scale, home_midi: i32, degree: i32, lo: i32, hi: i32) -> i32 {
    let steps = scale.steps();
    let n = steps.len().max(1) as i32;
    let oct = degree.div_euclid(n);
    let rank = degree.rem_euclid(n) as usize;
    let step_semi = steps.get(rank).copied().unwrap_or(0);
    // Anchor tonic closest to home_midi.
    let base_below = home_midi - (home_midi - key).rem_euclid(12);
    let home_tonic = if (base_below + 12 - home_midi).abs() < (home_midi - base_below).abs() {
        base_below + 12
    } else {
        base_below
    };
    let mut pitch = home_tonic + 12 * oct + step_semi;
    while pitch < lo {
        pitch += 12;
    }
    while pitch > hi {
        pitch -= 12;
    }
    pitch.clamp(lo, hi)
}

/// Nearest diatonic scale degree to `near_degree` whose pitch class belongs
/// to `chord_mask`. Falls back to `root_degree` if mask is empty.
fn nearest_chord_degree(
    key: i32,
    scale: Scale,
    chord_mask: u16,
    root_degree: i32,
    near_degree: i32,
) -> i32 {
    if chord_mask == 0 {
        return root_degree;
    }
    let mut best = root_degree;
    let mut best_dist = i32::MAX;
    for d in (near_degree - 7)..=(near_degree + 7) {
        let pc = class(key, scale, d);
        if chord_mask & (1 << pc) != 0 {
            let dist = (d - near_degree).abs();
            if dist < best_dist {
                best_dist = dist;
                best = d;
            }
        }
    }
    best
}

/// Builds a 4-bar idiomatic motif (bar 0..4) using continuous signed scale
/// degrees. Strictly genre-blind: driven purely by `Idiom`, `lengths`, and RNG.
fn build_motif(idiom: Idiom, lengths: &[u8], rng: &mut Rng) -> Result<Vec<MotifNote>, Refused> {
    if lengths.is_empty() || lengths.contains(&0) {
        return refuse("motif lengths must be non-empty and positive");
    }
    let mut motif = Vec::new();
    let push_note = |out: &mut Vec<MotifNote>, at16: i64, len16: i64, deg: i32| {
        if len16 > 0 && (0..64).contains(&at16) {
            let clamped = len16.min(64 - at16);
            out.push(MotifNote {
                at: Q::sixteenths(at16),
                len: Q::sixteenths(clamped),
                degree: deg,
            });
        }
    };

    match idiom {
        Idiom::Lean => {
            let lift = *pick(rng, &[2, 4, 7], "answer")?;
            for bar in 0..4 {
                let at = bar * 16;
                push_note(&mut motif, at, 3, 0);
                push_note(&mut motif, at + 4, 2, 1);
                push_note(&mut motif, at + 6, 4, 0);
                if bar % 2 == 0 {
                    push_note(&mut motif, at + 12, 3, lift);
                }
            }
        }
        Idiom::Lyric => {
            // Expressive 2-bar call + 2-bar answering period with breathing rests.
            let mut deg = *pick(rng, &[0, 0, 2, 4], "start")?;
            let mut call = Vec::new();
            let arch_up = rng.chance(0.55);
            for bar in 0..2i64 {
                let mut step = if bar == 0 && rng.chance(0.35) { 2 } else { 0 };
                let end = if bar == 0 { 14 } else { 12 };
                while step < end {
                    let raw = i64::from(*pick(rng, lengths, "motif length")?).max(2);
                    let len = raw.min(end - step);
                    call.push((16 * bar + step, len, deg));
                    step += len;
                    if step < end && rng.chance(0.22) {
                        step = (step + 2).min(end);
                    }
                    let delta = if arch_up && bar == 0 {
                        *pick(rng, &[-1, 1, 1, 2, 2], "interval")?
                    } else {
                        *pick(rng, &[-2, -1, -1, 1, 2], "interval")?
                    };
                    deg = (deg + delta).clamp(-3, 7);
                }
            }
            for &(at, len, d) in &call {
                push_note(&mut motif, at, len, d);
            }
            // Answering 2 bars: keep rhythmic contour, answer melodically and resolve to tonic.
            let shift = *pick(rng, &[-1, 1, 2], "answer shift")?;
            let invert = rng.chance(0.4);
            let n = call.len();
            for (i, &(at, len, d)) in call.iter().enumerate() {
                let ans_deg = if i + 1 == n {
                    0
                } else if i + 2 == n {
                    if d >= 0 { 1 } else { -1 }
                } else if invert {
                    (2 - d).clamp(-3, 7)
                } else {
                    (d + shift).clamp(-3, 8)
                };
                push_note(&mut motif, at + 32, len, ans_deg);
            }
        }
        Idiom::Ostinato => {
            // Dark hypnotic sparse 2–4 note hook with generous negative space.
            let cells: &[&[(i64, i64)]] = &[
                &[(0, 3), (4, 3), (10, 4)],
                &[(0, 4), (6, 2), (8, 4)],
                &[(2, 2), (6, 4), (12, 3)],
                &[(0, 6), (8, 2), (12, 4)],
                &[(0, 2), (3, 3), (8, 6)],
                &[(4, 4), (10, 2), (12, 4)],
            ];
            let cell = *pick(rng, cells, "ostinato cell")?;
            let tones: &[&[i32]] = &[
                &[0, 1, 0, -1],
                &[0, 2, 1, 0],
                &[0, 4, 2, 1],
                &[0, 0, 2, 4],
                &[4, 2, 1, 0],
                &[0, 1, 4, 2],
            ];
            let shape = *pick(rng, tones, "ostinato tones")?;
            let tail_bar = rng.chance(0.5);
            for bar in 0..4i64 {
                // Leave breathing room on bar 1 or bar 3 half the time.
                if (bar == 1 && !tail_bar) || (bar == 3 && tail_bar && rng.chance(0.45)) {
                    let deg = if bar == 3 {
                        0
                    } else {
                        shape.get(1 % shape.len()).copied().unwrap_or(0)
                    };
                    push_note(&mut motif, 16 * bar + 8, 6, deg);
                    continue;
                }
                for (k, &(step, len)) in cell.iter().enumerate() {
                    let mut deg = shape.get(k % shape.len()).copied().unwrap_or(0);
                    if bar == 3 && k + 1 == cell.len() {
                        deg = 0;
                    } else if bar == 2 && k == 0 {
                        deg += *pick(rng, &[0, 1, 2], "ostinato lift")?;
                    }
                    push_note(&mut motif, 16 * bar + step, len, deg);
                }
            }
        }
        Idiom::Chug => {
            // Syncopated palm-mute riff: repeated roots + b2/tritone/5th stabs + tight rests.
            let patterns: &[&[(i64, i64, i32)]] = &[
                &[
                    (0, 2, 0),
                    (2, 1, 0),
                    (4, 2, 1),
                    (8, 2, 0),
                    (11, 2, 0),
                    (14, 2, 3),
                ],
                &[
                    (0, 1, 0),
                    (1, 1, 0),
                    (3, 2, 1),
                    (6, 2, 0),
                    (10, 2, 4),
                    (13, 2, 1),
                ],
                &[
                    (0, 2, 0),
                    (3, 1, 0),
                    (5, 2, 0),
                    (8, 3, 1),
                    (12, 2, 0),
                    (14, 2, -1),
                ],
                &[
                    (0, 2, 0),
                    (2, 2, 0),
                    (6, 1, 1),
                    (8, 2, 0),
                    (11, 1, 0),
                    (12, 3, 3),
                ],
                &[
                    (0, 3, 0),
                    (4, 1, 0),
                    (6, 2, 1),
                    (9, 2, 0),
                    (12, 2, 4),
                    (15, 1, 1),
                ],
            ];
            let pat_a = *pick(rng, patterns, "chug pattern a")?;
            let pat_b = *pick(rng, patterns, "chug pattern b")?;
            let accent_deg = *pick(rng, &[1, 3, 4], "chug stab")?;
            for bar in 0..4i64 {
                let pat = if bar % 2 == 0 { pat_a } else { pat_b };
                for &(step, len, d) in pat {
                    let deg = if d > 0 {
                        if bar == 3 { accent_deg } else { d }
                    } else {
                        d
                    };
                    push_note(&mut motif, 16 * bar + step, len, deg);
                }
            }
        }
        Idiom::Tremolo => {
            // Relentless 16th/8th tremolo alternating pedal tone with soaring contour.
            let step_len = if rng.chance(0.55) { 1i64 } else { 2i64 };
            let pedal = *pick(rng, &[0, 4], "tremolo pedal")?;
            let melody: &[&[i32]] = &[
                &[0, 2, 4, 5, 4, 2, 1, 0],
                &[4, 5, 7, 5, 4, 2, 1, 0],
                &[0, 1, 3, 4, 5, 4, 2, 1],
                &[7, 5, 4, 3, 2, 4, 2, 0],
                &[0, 4, 2, 5, 4, 7, 5, 4],
            ];
            let contour = *pick(rng, melody, "tremolo contour")?;
            let alt = rng.chance(0.5);
            for bar in 0..4i64 {
                let mut s = 0i64;
                let mut idx = 0usize;
                while s < 16 {
                    let half = (bar as usize * 2 + (s as usize / 8)) % contour.len();
                    let target = contour.get(half).copied().unwrap_or(0);
                    let deg = if alt && idx % 2 == 1 {
                        pedal
                    } else {
                        target + if s >= 12 && bar == 3 { -1 } else { 0 }
                    };
                    push_note(&mut motif, 16 * bar + s, step_len, deg);
                    s += step_len;
                    idx += 1;
                }
            }
        }
        Idiom::Fugue => {
            // Baroque subject: distinct head leap (4th/5th), flowing 8th/16th stepwise
            // continuation, sequential answer, clean cadential resolution.
            let head_leap = *pick(rng, &[3, 4, -3, 2], "fugue head")?;
            let heads: &[&[(i64, i64, i32)]] = &[
                &[
                    (0, 4, 0),
                    (4, 4, head_leap),
                    (8, 2, head_leap - 1),
                    (10, 2, head_leap - 2),
                    (12, 2, head_leap - 1),
                    (14, 2, head_leap),
                ],
                &[
                    (0, 2, 0),
                    (2, 2, 2),
                    (4, 4, head_leap),
                    (8, 2, head_leap + 1),
                    (10, 2, head_leap),
                    (12, 4, head_leap - 1),
                ],
                &[
                    (2, 2, 0),
                    (4, 2, head_leap),
                    (6, 2, head_leap - 1),
                    (8, 2, head_leap - 2),
                    (10, 2, head_leap - 3),
                    (12, 4, head_leap - 2),
                ],
                &[
                    (0, 4, 0),
                    (4, 2, 1),
                    (6, 2, 2),
                    (8, 4, head_leap),
                    (12, 2, head_leap - 1),
                    (14, 2, head_leap - 2),
                ],
            ];
            let head = *pick(rng, heads, "fugue subject")?;
            let mut deg = 0;
            // Bar 0: Subject head
            for &(s, l, d) in head {
                push_note(&mut motif, s, l, d);
                deg = d;
            }
            // Bar 1: Flowing stepwise continuation into half cadence
            let mut s = 0i64;
            while s < 14 {
                let l = *pick(rng, &[2, 2, 4], "fugue step")?;
                let len = l.min(14 - s);
                let delta = *pick(rng, &[-1, -1, 1, 1, -2], "fugue motion")?;
                deg = (deg + delta).clamp(-2, 7);
                push_note(&mut motif, 16 + s, len, deg);
                s += len;
            }
            // Bar 2: Sequential restatement of head shifted by +1 or -1 degree
            let seq = *pick(rng, &[1, -1, 2], "fugue sequence")?;
            for &(st, l, d) in head {
                push_note(&mut motif, 32 + st, l, (d + seq).clamp(-2, 8));
                deg = (d + seq).clamp(-2, 8);
            }
            // Bar 3: Cadential descent to tonic (degree 0)
            let cadence = [
                (0, 4, (deg - 1).clamp(1, 4)),
                (4, 2, 2),
                (6, 2, 1),
                (8, 2, -1),
                (10, 6, 0),
            ];
            for (st, l, d) in cadence {
                push_note(&mut motif, 48 + st, l, d);
            }
        }
        Idiom::CallResponse => {
            // Punchy rhythmic call in bar 0 & 2, deliberate negative space in bar 1 & 3!
            let calls: &[&[(i64, i64, i32)]] = &[
                &[(0, 2, 0), (2, 2, 2), (6, 4, 4), (12, 3, 2)],
                &[(0, 3, 4), (4, 2, 2), (8, 2, 1), (10, 4, 0)],
                &[(2, 2, 0), (4, 4, 3), (10, 2, 2), (12, 4, 0)],
                &[(0, 4, 0), (6, 2, 4), (8, 2, 5), (10, 4, 4)],
            ];
            let call = *pick(rng, calls, "call figure")?;
            let answer_lift = *pick(rng, &[1, 2, -1], "call lift")?;
            for &(s, l, d) in call {
                push_note(&mut motif, s, l, d);
            }
            // Bar 1: single breathy pickup at end of bar (mostly silence!)
            push_note(&mut motif, 16 + 12, 4, 1);
            // Bar 2: elevated call
            for &(s, l, d) in call {
                push_note(&mut motif, 32 + s, l, (d + answer_lift).clamp(-2, 7));
            }
            // Bar 3: crisp closing punch + rest
            push_note(&mut motif, 48, 4, 2);
            push_note(&mut motif, 52, 6, 0);
        }
        Idiom::ModalDrone => {
            // Slow, spacious, meditative modal chant with long held tones.
            let shapes: &[&[(i64, i64, i32)]] = &[
                &[
                    (0, 12, 0),
                    (12, 4, 2),
                    (16, 14, 4),
                    (32, 10, 2),
                    (42, 6, 1),
                    (48, 16, 0),
                ],
                &[
                    (0, 16, 0),
                    (16, 8, 4),
                    (24, 8, 3),
                    (32, 12, 2),
                    (44, 4, 1),
                    (48, 12, 0),
                ],
                &[
                    (0, 8, 4),
                    (8, 8, 2),
                    (16, 12, 0),
                    (32, 8, 5),
                    (40, 8, 4),
                    (48, 8, 2),
                    (56, 8, 0),
                ],
                &[
                    (0, 10, 0),
                    (10, 6, 1),
                    (16, 10, 2),
                    (26, 6, 4),
                    (32, 14, 3),
                    (48, 14, 0),
                ],
            ];
            let shape = *pick(rng, shapes, "drone chant")?;
            let shift = *pick(rng, &[0, 0, 2], "drone register")?;
            for (i, &(at, len, d)) in shape.iter().enumerate() {
                let deg = if i + 1 == shape.len() { 0 } else { d + shift };
                push_note(&mut motif, at, len, deg);
            }
        }
        Idiom::ArpCascade => {
            // Sweeping broken-chord cascade spanning a wide octave+ arc.
            let step_len = *pick(rng, &[2i64, 2, 4], "arp step")?;
            let patterns: &[&[i32]] = &[
                &[0, 2, 4, 7, 9, 7, 4, 2],
                &[0, 4, 7, 4, 2, 4, 7, 9],
                &[7, 4, 2, 0, 2, 4, 7, 4],
                &[0, 2, 4, 6, 7, 6, 4, 2],
                &[4, 7, 9, 7, 4, 2, 1, 0],
            ];
            let pat = *pick(rng, patterns, "arp cascade")?;
            for bar in 0..4i64 {
                let end = if bar == 1 || bar == 3 { 14 } else { 16 };
                let mut s = 0i64;
                let mut k = 0usize;
                while s < end {
                    let base = pat
                        .get((k + bar as usize) % pat.len())
                        .copied()
                        .unwrap_or(0);
                    let deg = if bar == 3 && s + step_len >= end {
                        0
                    } else if bar == 2 {
                        base + 2
                    } else {
                        base
                    };
                    push_note(&mut motif, 16 * bar + s, step_len.min(end - s), deg);
                    s += step_len;
                    k += 1;
                }
            }
        }
    }
    if motif.is_empty() {
        push_note(&mut motif, 0, 16, 0);
    }
    Ok(motif)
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

    // Pick a section blueprint from `archetypes` (fitting within `total`), falling back to `sections`.
    let blueprint: &[super::genre::SectionSpec] = if !f.archetypes.is_empty() {
        let fitting: Vec<_> = f
            .archetypes
            .iter()
            .copied()
            .filter(|a| !a.is_empty() && total >= a.len() as i64)
            .collect();
        if !fitting.is_empty() {
            rng.pick(&fitting).copied().unwrap_or(f.sections)
        } else {
            f.sections
        }
    } else {
        f.sections
    };

    if blueprint.is_empty()
        || total < blueprint.len() as i64
        || blueprint.iter().any(|s| s.bars == 0)
    {
        return refuse("form needs at least one bar per section");
    }

    // Optionally vary section proportions gently per seed when `pass_evolution` is enabled.
    let weights: Vec<i64> = blueprint
        .iter()
        .map(|s| {
            let base = i64::from(s.bars);
            if f.pass_evolution && base >= 4 && s.role != Role::Gap {
                let scale = rng.range(0.84, 1.18);
                ((base as f32 * scale).round() as i64).max(2)
            } else {
                base
            }
        })
        .collect();
    let weight: i64 = weights.iter().sum();
    let (mut from, mut written) = (0, 0);
    let mut sections = Vec::new();
    let hard_total = blueprint.iter().filter(|s| s.role == Role::Hard).count();
    let mut hard_seen = 0usize;
    let strip_pass0_colour = f.pass_evolution && hard_total >= 2 && rng.chance(0.5);
    let strip_pass0_pad = f.pass_evolution && hard_total >= 2 && rng.chance(0.35);

    for (k, (s, &w)) in blueprint.iter().zip(&weights).enumerate() {
        written += w;
        let left = (blueprint.len() - k - 1) as i64;
        let nearest = 2 * ((written * total + weight) / (2 * weight));
        let to = if left == 0 {
            total
        } else if s.role == Role::Gap {
            // A one-bar breath must not double when its neighbours round
            // to even phrases, nor stretch to fit a longer song.
            (from + i64::from(s.bars)).clamp(from + 1, total - left)
        } else {
            nearest.clamp(from + 1, total - left)
        };
        let mut active = s.active;
        let mut energy = s.energy;
        if s.role == Role::Hard {
            if hard_seen == 0 && hard_total >= 2 {
                // Keep pass 0 slightly leaner so pass 1+ blooms with full orchestration.
                if strip_pass0_colour && active.contains(Kind::Colour) {
                    active = without_role(active, Kind::Colour);
                }
                if strip_pass0_pad && active.contains(Kind::Pad) {
                    active = without_role(active, Kind::Pad);
                }
                energy = (energy * 0.92).clamp(0.45, 1.0);
            } else if hard_seen + 1 == hard_total && hard_total >= 2 {
                energy = (energy * 1.04).clamp(0.5, 1.0);
            }
            hard_seen += 1;
        }
        sections.push(PlannedSection {
            name: s.name,
            role: s.role,
            span: Span::new(Q::bars(from), Q::bars(to))?,
            energy,
            active,
        });
        from = to;
    }

    let h = spec.harmony;
    if h.shapes.is_empty()
        || h.shapes
            .iter()
            .any(|s| matches!(s, Shape::Degrees([]) | Shape::Semitones([])))
        || (h.bars_per_chord == 0 && h.rhythm_bars.is_empty())
    {
        return refuse("empty voicing or harmonic rhythm");
    }
    let mut rng = Rng::stream(seed, seed::from_text("harmony"), 0);
    let scale = *pick(&mut rng, h.scales, "scale")?;
    let secondary_scale = {
        let alts: Vec<_> = h.scales.iter().copied().filter(|&s| s != scale).collect();
        rng.pick(&alts).copied().unwrap_or(scale)
    };
    let hold_u8 = if !h.rhythm_bars.is_empty() {
        *pick(&mut rng, h.rhythm_bars, "harmonic rhythm")?
    } else {
        h.bars_per_chord
    };
    if hold_u8 == 0 {
        return refuse("zero harmonic rhythm");
    }
    let hold = usize::from(hold_u8);

    // Draw variable-length primary & contrasting reply progressions.
    let (primary_prog, reply_prog): (&[i32], &[i32]) = if !h.progressions.is_empty() {
        let primary = *pick(&mut rng, h.progressions, "progression")?;
        let alts: Vec<_> = h
            .progressions
            .iter()
            .copied()
            .filter(|r| *r != primary)
            .collect();
        let reply = rng.pick(&alts).copied().unwrap_or(primary);
        (primary, reply)
    } else {
        let primary = pick(&mut rng, h.rows, "progression")?;
        let alts: Vec<_> = h.rows.iter().filter(|r| *r != primary).collect();
        let reply = rng.pick(&alts).copied().unwrap_or(primary);
        (primary.as_slice(), reply.as_slice())
    };
    if primary_prog.is_empty() || reply_prog.is_empty() {
        return refuse("empty chord progression");
    }

    let modulation = match h.modulation {
        Modulation::Any => *pick(
            &mut rng,
            &[
                Modulation::None,
                Modulation::Dominant,
                Modulation::LiftHalfStep,
                Modulation::LiftMinorThird,
                Modulation::ModalShift,
            ],
            "modulation",
        )?,
        other => other,
    };

    let mut chords = Vec::new();
    let hard_sections = sections.iter().filter(|s| s.role == Role::Hard).count();
    let mut seen_hard = 0usize;
    let total_secs_len = sections.len();

    for (k, s) in sections.iter().enumerate() {
        let is_hard = s.role == Role::Hard;
        if is_hard {
            seen_hard += 1;
        }
        let is_final_hard = is_hard && hard_sections >= 2 && seen_hard == hard_sections;
        let is_mid_contrast = matches!(s.role, Role::Quiet | Role::Lift)
            || (is_hard && seen_hard == 2 && hard_sections >= 3);

        let (key_shift, mode): (i8, Option<Scale>) = match modulation {
            Modulation::None | Modulation::Any => (0, None),
            Modulation::Dominant => {
                if is_mid_contrast {
                    (7, None)
                } else {
                    (0, None)
                }
            }
            Modulation::LiftHalfStep => {
                if is_final_hard {
                    (1, None)
                } else {
                    (0, None)
                }
            }
            Modulation::LiftMinorThird => {
                if is_final_hard {
                    (3, None)
                } else {
                    (0, None)
                }
            }
            Modulation::ModalShift => {
                if (matches!(s.role, Role::Quiet) || is_final_hard) && secondary_scale != scale {
                    (0, Some(secondary_scale))
                } else {
                    (0, None)
                }
            }
        };

        let bar_key = (key + i32::from(key_shift)).rem_euclid(12);
        let bar_scale = mode.unwrap_or(scale);
        let count = s.span.len()?.floor() as usize;

        for bar in 0..count {
            let i = bar / hold;
            let prog = if (k + i / primary_prog.len().max(1)) % 2 == 0 {
                primary_prog
            } else {
                reply_prog
            };
            let last = (i + 1) * hold >= count;
            let mut root = if last && k + 1 == total_secs_len {
                0
            } else {
                prog.get(i % prog.len()).copied().unwrap_or(0)
            };
            // Optional diatonic contrast substitution on phrase reply bars.
            if h.borrow > 0.0 && !last && i % 4 == 3 && rng.chance(h.borrow.clamp(0.0, 1.0)) {
                let sub = *pick(&mut rng, &[3, 4, 5, 6], "diatonic contrast")?;
                if sub != root {
                    root = sub;
                }
            }
            let shape = h
                .shapes
                .get(i % h.shapes.len())
                .ok_or_else(|| Refused("missing chord shape".into()))?;
            let mut mask = 0u16;
            match shape {
                Shape::Degrees(intervals) => {
                    for interval in *intervals {
                        mask |= 1 << class(bar_key, bar_scale, root.saturating_add(*interval));
                    }
                }
                Shape::Semitones(intervals) => {
                    for interval in *intervals {
                        mask |=
                            1 << ((class(bar_key, bar_scale, root) + interval.rem_euclid(12)) % 12);
                    }
                }
            }
            chords.push(BarChord {
                root_degree: root,
                pitch_classes: mask,
                key_shift,
                mode,
            });
        }
    }

    let mut rng = Rng::stream(seed, seed::from_text("motif"), 0);
    let idiom = if !spec.voices.idioms.is_empty() {
        *pick(&mut rng, spec.voices.idioms, "melodic idiom")?
    } else {
        Idiom::Lyric
    };
    let motif = build_motif(idiom, spec.voices.lengths, &mut rng)?;
    Plan::new(bpm, key, scale, Q::bars(total), sections, chords, motif)
}

fn without_role(mask: super::RoleMask, role: Kind) -> super::RoleMask {
    let mut out = super::RoleMask::NONE;
    for r in [
        Kind::Drums,
        Kind::Bass,
        Kind::Chords,
        Kind::Lead,
        Kind::Pad,
        Kind::Colour,
    ] {
        if r != role && mask.contains(r) {
            out = out.with(r);
        }
    }
    out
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

    // Keep the downbeat for the root; optionally keep Bass kick-locked.
    fn rhythm(self, role: Kind, [call, reply]: [u16; 2], lock_bass: bool) -> u16 {
        let mask = if self.local.is_multiple_of(2) {
            call
        } else {
            reply
        };
        if mask == 0 {
            return 0;
        }
        match role {
            Kind::Bass if lock_bass => {
                if self.turn() && self.answer() {
                    mask | 0x4000
                } else {
                    mask
                }
            }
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
        || r.grooves
            .iter()
            .any(|g| g.iter().any(|lane| !probability(lane.velocity)))
    {
        return refuse("invalid groove density, roll, fill or velocity");
    }

    let mut head_rng = Rng::stream(seed, seed::from_text("groove"), 0);
    let primary_groove: &[Pulse] = if !r.grooves.is_empty() {
        pick(&mut head_rng, r.grooves, "groove")?
    } else {
        r.groove
    };
    let secondary_groove: &[Pulse] = if r.grooves.len() > 1 {
        let alts: Vec<_> = r
            .grooves
            .iter()
            .copied()
            .filter(|g| !std::ptr::eq(*g, primary_groove))
            .collect();
        head_rng.pick(&alts).copied().unwrap_or(primary_groove)
    } else {
        primary_groove
    };
    let swing_amt = if r.swing.1 > r.swing.0 && r.swing.0 >= 0.0 {
        head_rng.range(r.swing.0, r.swing.1.min(0.35))
    } else {
        r.swing.0.clamp(0.0, 0.35)
    };
    let swing_shift = if r.grid == 16 && swing_amt >= 0.22 {
        Q::ratio::<1, 48>()
    } else if r.grid == 16 && swing_amt >= 0.12 {
        Q::ratio::<1, 64>()
    } else if r.grid == 16 && swing_amt >= 0.05 {
        Q::ratio::<1, 96>()
    } else {
        Q::ZERO
    };
    let cycle_len: Option<i64> = if !r.riff_cycles.is_empty() {
        let c = *pick(&mut head_rng, r.riff_cycles, "riff cycle")?;
        (c >= 3 && i64::from(c) != i64::from(r.grid)).then_some(i64::from(c))
    } else {
        None
    };

    let grid = i64::from(r.grid);
    let mut notes = Vec::new();
    let unit = Q::BAR.over(Q::bars(grid))?;

    for (pass, s) in occurrences(p) {
        if !s.active.contains(Kind::Drums) {
            continue;
        }
        // A gap with the drummer left in is a throw, not another bar
        // of groove. Keep the stroke on the page for every interpretation.
        if s.throw() {
            for (drum, vel, tune) in [
                (Drum::Snare, Vel::pct::<100>(), -2.0),
                (Drum::Clap, Vel::pct::<85>(), 0.0),
            ] {
                notes.push(Placed {
                    at: s.span.from(),
                    len: unit.min(s.span.len()?),
                    v: Struck {
                        drum,
                        vel,
                        tune,
                        roll: None,
                    },
                });
            }
            continue;
        }
        let active_groove = if pass > 0 && s.role == Role::Hard {
            secondary_groove
        } else {
            primary_groove
        };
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
            let fill_style = if !r.fills.is_empty() {
                *pick(&mut rng, r.fills, "fill style")?
            } else {
                FillStyle::TomRun
            };
            let fill = fill_style != FillStyle::None
                && (pos.turn() || closing)
                && ((s.role == Role::Hard && r.fill > 0.0) || rng.chance(r.fill));
            let long = (local % 8 == 7 || closing) && rng.chance(0.5 + 0.5 * r.fill);
            let beat = grid / 4;
            let feel = if r.feel_shift {
                match (r.feel, s.role, pos.answer()) {
                    (Feel::Half, Role::Hard, true) => Feel::Straight,
                    (Feel::Straight, Role::Hard, true) => Feel::Double,
                    _ => r.feel,
                }
            } else {
                r.feel
            };

            // Only a phrase-ending fill can displace beat three in half time.
            let anchor = s.role == Role::Hard && feel == Feel::Half;
            let long = long && (!anchor || pos.turn());
            let rising = s.role == Role::Lift && r.feel != Feel::None;
            let roll_rate = f32::from(r.roll_rate) * p.bpm.get() as f32 / 60.0;

            for step in 0..grid {
                let mut at = Q::bars(b).plus(unit.times(step)?)?;
                // Apply rational microtiming swing only to off-beat 16ths.
                if swing_shift > Q::ZERO && step % 2 == 1 {
                    let swung = at.plus(swing_shift)?;
                    if swung < s.span.to() {
                        at = swung;
                    }
                }
                if !s.span.holds(at) {
                    continue;
                }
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
                        && !(synth::instruments::node::kit::LEAST_ROLL
                            ..=synth::instruments::node::kit::MOST_ROLL)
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
                            vel: Vel::new(f64::from(
                                (velocity * (0.5 + 0.5 * heat)).clamp(0.05, 1.0),
                            ))?,
                            tune: 0.0,
                            roll,
                        },
                    });
                    Ok(())
                };

                if fill && !rising && step >= grid - beat * (if long { 2 } else { 1 }) {
                    let left = grid - step;
                    match fill_style {
                        FillStyle::None => {}
                        FillStyle::DropOut => {
                            // Dramatic pocket drop-out before the next bar downbeat.
                            if left == beat * (if long { 2 } else { 1 }) {
                                strike(Drum::Snare, 0.88, false)?;
                            }
                            continue;
                        }
                        FillStyle::SnareRush => {
                            if left == 1 && local % 8 == 7 {
                                continue;
                            }
                            if left % 2 == 0 || left <= 2 {
                                strike(Drum::Snare, 0.68 + 0.24 * (1.0 / left as f32), false)?;
                            } else {
                                strike(Drum::Ghost, 0.42, false)?;
                            }
                            continue;
                        }
                        FillStyle::GhostBreak => {
                            if left == 1 {
                                strike(Drum::Kick, 0.86, false)?;
                            } else if left % 2 == 0 {
                                strike(Drum::Ghost, 0.46, false)?;
                            }
                            continue;
                        }
                        FillStyle::DoubleKick => {
                            if left == 1 {
                                strike(Drum::Snare, 0.90, false)?;
                            } else {
                                strike(Drum::Kick, 0.88, false)?;
                            }
                            continue;
                        }
                        FillStyle::Cadence => {
                            if left == beat {
                                strike(Drum::Timpani, 0.72, false)?;
                            }
                            continue;
                        }
                        FillStyle::TomRun => {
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
                    }
                }

                let backbeat = match feel {
                    Feel::None => false,
                    Feel::Half => step == 2 * beat,
                    Feel::Straight => step % (2 * beat) == beat,
                    Feel::Double => step % beat == beat / 2,
                };
                if backbeat && !rising && (rng.chance(density) || anchor) {
                    strike(Drum::Snare, 0.94, false)?;
                }

                for lane in active_groove {
                    if lane.drum == Drum::Snare && (rising || backbeat) {
                        continue;
                    }
                    let [call, answer] = lane.masks;
                    let mask = if local.is_multiple_of(2) {
                        call
                    } else {
                        answer
                    };
                    let mut hit = if let Some(cyc) = cycle_len
                        && matches!(lane.drum, Drum::Kick | Drum::FloorTom)
                    {
                        let abs_step = local as i64 * grid + step;
                        let cstep = (abs_step % cyc) as u32;
                        (mask & (1u32 << (cstep % 32))) != 0
                    } else {
                        (mask & (1u32 << (step as u32))) != 0
                    };
                    if !hit
                        && s.role == Role::Hard
                        && pos.answer()
                        && matches!(lane.drum, Drum::Kick | Drum::Hat | Drum::Ride)
                    {
                        let shifted = (step + grid - beat / 2) % grid;
                        if (answer & (1u32 << (shifted as u32))) != 0 && rng.chance(0.28) {
                            hit = true;
                        }
                    }
                    let clap = anchor && backbeat && lane.drum == Drum::Clap;
                    if !hit || (step != 0 && !rng.chance(density) && !clap) {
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
    let bar_key = (p.key + i32::from(c.key_shift)).rem_euclid(12);
    let bar_scale = c.mode.unwrap_or(p.scale);
    let root = class(bar_key, bar_scale, c.root_degree);
    let mut tones: Vec<_> = (root..root + 12)
        .filter(|pc| c.pitch_classes & (1 << (pc % 12)) != 0)
        .collect();
    if tones.is_empty() {
        tones.push(root);
    }
    tones
}

/// Voice-leads a set of chord pitch classes smoothly into `[lo, hi]`
/// minimizing total semitone motion from `prev` (or centering around mid-range).
fn voice_lead_chord(
    tones: &[i32],
    prev: Option<&[i32]>,
    lo: i32,
    hi: i32,
    invert: bool,
) -> Vec<i32> {
    let center = prev.map_or((lo + hi) / 2, |p| {
        if p.is_empty() {
            (lo + hi) / 2
        } else {
            p.iter().sum::<i32>() / p.len() as i32
        }
    });
    let mut out = Vec::with_capacity(tones.len());
    for (idx, &raw_pc) in tones.iter().enumerate() {
        let pc = raw_pc.rem_euclid(12);
        let target = if let Some(prev_notes) = prev
            && !prev_notes.is_empty()
        {
            prev_notes
                .get(idx.min(prev_notes.len().saturating_sub(1)))
                .copied()
                .unwrap_or(center)
        } else {
            center
                + if invert && idx == 0 {
                    7
                } else {
                    (idx as i32) * 3 - 3
                }
        };
        let mut best = lo + (pc - lo).rem_euclid(12);
        let mut best_dist = (best - target).abs();
        let mut cand = best;
        while cand <= hi {
            let d = (cand - target).abs();
            if d < best_dist {
                best_dist = d;
                best = cand;
            }
            cand += 12;
        }
        if !out.contains(&best) {
            out.push(best);
        }
    }
    out.sort_unstable();
    out
}

fn events(
    v: PartSpec,
    p: &Plan,
    b: usize,
    pos: Position,
    role: Kind,
    lock_bass: bool,
    voice_cycle: Option<i64>,
) -> Result<Vec<MotifNote>, Refused> {
    let local = pos.local;
    let origin = Q::bars(b as i64);
    let mut events = Vec::new();
    match v.figure {
        Figure::Motif | Figure::Hook { .. } => {
            let cycle = p.motif.iter().map(|m| m.at.floor()).max().unwrap_or(0) + 1;
            for m in &p.motif {
                if m.at.floor() == local as i64 % cycle {
                    let at = origin.plus(m.at.minus(Q::bars(m.at.floor()))?)?;
                    let mut len = m.len;
                    if let Figure::Hook { gate, .. } = v.figure {
                        len = len.scale(gate)?;
                        let stop = origin.plus(Q::sixteenths(if local.is_multiple_of(2) {
                            28
                        } else {
                            12
                        }))?;
                        if at >= stop {
                            continue;
                        }
                        len = len.min(stop.minus(at)?);
                    }
                    // On returns subtly ornament a held note into a neighbor + resolution.
                    let ornament = pos.answer() && local % 2 == 1 && len >= Q::sixteenths(4);
                    if ornament {
                        len = len.minus(Q::sixteenths(2))?;
                    }
                    events.push(MotifNote {
                        at,
                        len,
                        degree: m.degree,
                    });
                    if ornament {
                        events.push(MotifNote {
                            at: at.plus(len)?,
                            len: Q::sixteenths(2),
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
            let mask = if v.figure == Figure::Stabs {
                let [call, reply] = v.masks;
                if local.is_multiple_of(2) { call } else { reply }
            } else {
                pos.rhythm(role, v.masks, lock_bass)
            };
            let hit_steps: Vec<i64> = if let Some(cyc) = voice_cycle
                && matches!(role, Kind::Bass | Kind::Chords)
            {
                (0..16i64)
                    .filter(|&i| {
                        let abs_step = local as i64 * 16 + i;
                        let cstep = (abs_step % cyc) as u32;
                        (mask & (1u16 << (cstep % 16))) != 0
                    })
                    .collect()
            } else {
                (0..16i64)
                    .filter(|&i| mask & (1u16 << (i as u32)) != 0)
                    .collect()
            };
            let mut steps = hit_steps.into_iter().peekable();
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

#[derive(Clone, Copy)]
struct PendingNote {
    at: Q,
    len: Q,
    pitch: i32,
    heat: f32,
    short: bool,
    accent: bool,
    joined: bool,
    want_glide: bool,
    jump: bool,
    bar_turn: bool,
}

pub(in crate::pattern) fn part(
    v: PartSpec,
    role: Kind,
    p: &Plan,
    seed: u64,
    counterpoint: Counterpoint,
    lock_bass: bool,
    voice_cycle: Option<i64>,
) -> Result<Line, Refused> {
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

    let home_midi = (lo + hi) / 2;
    let is_mono_role = matches!(role, Kind::Bass | Kind::Lead | Kind::Colour)
        && !matches!(v.figure, Figure::Stack | Figure::Stabs | Figure::Sustain);
    let mut pending: Vec<PendingNote> = Vec::new();
    let mut prev_voicing: Option<Vec<i32>> = None;

    for (pass, s) in occurrences(p) {
        if !s.active.contains(role) {
            prev_voicing = None;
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
            let bar_key = (p.key + i32::from(c.key_shift)).rem_euclid(12);
            let bar_scale = c.mode.unwrap_or(p.scale);
            let tones = harmony(p, c);

            // Handle structured Colour counterpoint dialogue with Lead.
            if role == Kind::Colour && counterpoint != Counterpoint::Independent {
                let mut cp_events = Vec::new();
                let cycle = p.motif.iter().map(|m| m.at.floor()).max().unwrap_or(0) + 1;
                match counterpoint {
                    Counterpoint::CanonFifth => {
                        // Imitate Lead shifted 2 beats later at the diatonic fifth (+4 degrees).
                        for m in &p.motif {
                            let shifted = m.at.plus(Q::ratio::<1, 2>())?;
                            if local == 0 && shifted.floor() >= cycle {
                                continue;
                            }
                            if shifted.floor() % cycle == local as i64 % cycle {
                                let offset = shifted.minus(Q::bars(shifted.floor()))?;
                                let at = bar.plus(offset)?;
                                if s.span.holds(at) {
                                    cp_events.push((at, m.len, m.degree + 4));
                                }
                            }
                        }
                    }
                    Counterpoint::CallAnswer => {
                        // Speak only on odd bars or the second half of bars where Lead breathes.
                        if local % 2 == 1 {
                            for m in &p.motif {
                                if m.at.floor() == local as i64 % cycle {
                                    let offset = m.at.minus(Q::bars(m.at.floor()))?;
                                    if offset >= Q::ratio::<1, 2>() {
                                        let at = bar.plus(offset)?;
                                        if s.span.holds(at) {
                                            cp_events.push((at, m.len, m.degree + 2));
                                        }
                                    }
                                }
                            }
                            if cp_events.is_empty() {
                                let at = bar.plus(Q::ratio::<1, 2>())?;
                                if s.span.holds(at) {
                                    cp_events.push((at, Q::ratio::<1, 4>(), 4));
                                }
                            }
                        }
                    }
                    Counterpoint::ParallelThirds => {
                        if pos.answer() || pass > 0 {
                            for m in &p.motif {
                                if m.at.floor() == local as i64 % cycle {
                                    let offset = m.at.minus(Q::bars(m.at.floor()))?;
                                    let at = bar.plus(offset)?;
                                    if s.span.holds(at) {
                                        cp_events.push((at, m.len, m.degree + 2));
                                    }
                                }
                            }
                        }
                    }
                    Counterpoint::OctaveDouble => {
                        if pass > 0 || pos.turn() {
                            for m in &p.motif {
                                if m.at.floor() == local as i64 % cycle {
                                    let offset = m.at.minus(Q::bars(m.at.floor()))?;
                                    let at = bar.plus(offset)?;
                                    if s.span.holds(at) {
                                        cp_events.push((at, m.len, m.degree));
                                    }
                                }
                            }
                        } else if local.is_multiple_of(2) && s.span.holds(bar) {
                            cp_events.push((bar, Q::ratio::<1, 2>(), 4));
                        }
                    }
                    Counterpoint::PedalCounter => {
                        let ped_deg = if pos.turn() { 3 } else { 4 };
                        if local.is_multiple_of(2) && s.span.holds(bar) {
                            cp_events.push((bar, Q::ratio::<1, 2>(), ped_deg));
                        }
                    }
                    Counterpoint::Independent => {}
                }
                let anchor =
                    nearest_chord_degree(bar_key, bar_scale, c.pitch_classes, c.root_degree, 0);
                for (at, raw_len, deg) in cp_events {
                    if !rng.chance(v.density.max(0.55)) {
                        continue;
                    }
                    let len = raw_len.min(s.span.to().minus(at)?);
                    if len <= Q::ZERO {
                        continue;
                    }
                    let pitch = diatonic_midi(bar_key, bar_scale, home_midi, anchor + deg, lo, hi);
                    pending.push(PendingNote {
                        at,
                        len,
                        pitch,
                        heat: heat * 0.85,
                        short: rng.chance(v.short),
                        accent: at == bar,
                        joined: rng.chance(v.joined),
                        want_glide: false,
                        jump: false,
                        bar_turn: pos.turn(),
                    });
                }
                continue;
            }

            let evs = events(v, p, b, pos, role, lock_bass, voice_cycle)?;
            let anchor =
                nearest_chord_degree(bar_key, bar_scale, c.pitch_classes, c.root_degree, 0);

            for m in evs {
                if !s.span.holds(m.at) || !rng.chance(v.density) {
                    continue;
                }
                let short = rng.chance(v.short)
                    || (role == Kind::Chords && pos.answer() && local % 2 == 1 && v.short > 0.05);
                let accent = m.at == bar || rng.chance(v.accent);
                let joined = !short && rng.chance(v.joined);
                let jump = rng.chance(v.octave);
                let want_glide = rng.chance(v.glide);
                let len = m.len.min(s.span.to().minus(m.at)?);
                let len = if v.figure == Figure::Stabs {
                    len.min(Q::sixteenths(2))
                } else if short {
                    len.min(Q::ratio::<3, 64>())
                } else {
                    len
                };
                if len <= Q::ZERO {
                    continue;
                }

                match v.figure {
                    Figure::Root => {
                        let root = class(bar_key, bar_scale, c.root_degree);
                        let mut pitch = lo + (root - lo).rem_euclid(12);
                        if jump && pitch + 12 <= hi {
                            pitch += 12;
                        }
                        pending.push(PendingNote {
                            at: m.at,
                            len,
                            pitch,
                            heat,
                            short,
                            accent,
                            joined,
                            want_glide,
                            jump,
                            bar_turn: pos.turn(),
                        });
                    }
                    Figure::Stack | Figure::Stabs | Figure::Sustain => {
                        let voiced =
                            voice_lead_chord(&tones, prev_voicing.as_deref(), lo, hi, pos.answer());
                        prev_voicing = Some(voiced.clone());
                        // A staccato chug strikes one string, but a ringing
                        // answer can still open into the full voicing.
                        let strings = if short && v.short > 0.7 {
                            1
                        } else {
                            voiced.len()
                        };
                        for &p_midi in voiced.iter().take(strings) {
                            let mut pitch = p_midi;
                            if jump && pitch + 12 <= hi {
                                pitch += 12;
                            }
                            pending.push(PendingNote {
                                at: m.at,
                                len,
                                pitch,
                                heat,
                                short,
                                accent,
                                joined,
                                want_glide,
                                jump,
                                bar_turn: pos.turn(),
                            });
                        }
                    }
                    Figure::Arpeggio => {
                        let idx = (m.degree as usize + local + pass + pos.phrase()) % tones.len();
                        if let Some(&tone) = tones.get(idx) {
                            let pc = tone.rem_euclid(12);
                            let mut pitch = lo + (pc - lo).rem_euclid(12);
                            // Spread higher chord tones smoothly up an octave when range allows.
                            if idx >= 2 && pitch + 12 <= hi && (local + idx).is_multiple_of(2) {
                                pitch += 12;
                            }
                            if jump && pitch + 12 <= hi {
                                pitch += 12;
                            }
                            pending.push(PendingNote {
                                at: m.at,
                                len,
                                pitch,
                                heat,
                                short,
                                accent,
                                joined,
                                want_glide,
                                jump,
                                bar_turn: pos.turn(),
                            });
                        }
                    }
                    Figure::Motif | Figure::Hook { .. } => {
                        // Continuous diatonic pitch space — ZERO mod-12 octave teleportation!
                        let transformed = if pos.answer() && !pos.turn() {
                            if pass > 0 {
                                m.degree + 2
                            } else {
                                // Gentle inversion around local median (+2), never negating into a cliff.
                                2 - m.degree
                            }
                        } else if pass > 1 {
                            m.degree + 1
                        } else {
                            m.degree
                        };
                        let mut target_deg = anchor + transformed;
                        // Snap strong downbeats & long tones to the nearest chord tone!
                        if m.at == bar || m.len >= Q::ratio::<1, 2>() {
                            target_deg = nearest_chord_degree(
                                bar_key,
                                bar_scale,
                                c.pitch_classes,
                                c.root_degree,
                                target_deg,
                            );
                        }
                        let mut pitch =
                            diatonic_midi(bar_key, bar_scale, home_midi, target_deg, lo, hi);
                        if jump && pitch + 12 <= hi {
                            pitch += 12;
                        }
                        pending.push(PendingNote {
                            at: m.at,
                            len,
                            pitch,
                            heat,
                            short,
                            accent,
                            joined,
                            want_glide,
                            jump,
                            bar_turn: pos.turn(),
                        });
                    }
                }
            }
        }
    }

    // Guarantee strictly non-overlapping single-voice stream for monophonic roles
    // (CelloPlayer, WobblePlayer, mono synths).
    if is_mono_role && !pending.is_empty() {
        pending.sort_by_key(|n| n.at);
        let mut clean: Vec<PendingNote> = Vec::with_capacity(pending.len());
        for note in pending {
            if let Some(prev) = clean.last_mut() {
                if prev.at == note.at {
                    *prev = note;
                    continue;
                }
                let prev_end = prev.at.plus(prev.len)?;
                if prev_end > note.at {
                    let trimmed = note.at.minus(prev.at)?;
                    if trimmed > Q::ZERO {
                        prev.len = trimmed;
                    }
                }
            }
            clean.push(note);
        }
        pending = clean;
    }

    // Realize musical glides (always toward the next distinct onset's pitch or a
    // clean octave/drop bend — never random out-of-key +7 semitone sirens!).
    let mut notes = Voice::with_capacity(pending.len());
    for (i, &cur) in pending.iter().enumerate() {
        let next_pitch = pending.get(i + 1..).and_then(|rest| {
            rest.iter()
                .find(|nxt| nxt.at > cur.at)
                .filter(|nxt| nxt.at.minus(cur.at).is_ok_and(|dt| dt <= Q::BAR))
                .map(|nxt| nxt.pitch)
        });
        let joined = cur.joined
            && notes
                .last()
                .is_some_and(|prev| prev.at.plus(prev.len) == Ok(cur.at));

        let glide = if cur.want_glide {
            let delta = if role == Kind::Chords && (cur.bar_turn || v.short > 0.7) {
                // Downward guitar/chug dive bend.
                Some(-2.0)
            } else if v.glide >= 0.85 {
                // Signature drill/slide mode: prefer clean octave swoops or wide musical bends (>= 5st).
                if let Some(np) = next_pitch
                    && (np - cur.pitch).abs() >= 5
                    && (np - cur.pitch).abs() <= 12
                {
                    Some((np - cur.pitch) as f32)
                } else if cur.pitch + 12 <= hi {
                    Some(12.0)
                } else {
                    Some(-12.0)
                }
            } else if let Some(np) = next_pitch
                && np != cur.pitch
                && (np - cur.pitch).abs() <= 12
            {
                Some((np - cur.pitch) as f32)
            } else if cur.jump && cur.bar_turn {
                Some(-12.0)
            } else {
                None
            };
            if let Some(by) = delta {
                Some(Glide::new(0.0, by, Q::ratio::<1, 2>(), Q::ratio::<7, 8>())?)
            } else {
                None
            }
        } else {
            None
        };

        notes.push(Placed {
            at: cur.at,
            len: cur.len,
            v: Note {
                pitch: cur.pitch as f32,
                vel: Vel::new(f64::from(
                    ((0.4 + 0.55 * cur.heat) * if cur.accent { 1.0 } else { 0.8 }).clamp(0.05, 1.0),
                ))?,
                intent: Intent {
                    short: cur.short,
                    accent: cur.accent,
                    joined,
                    glide,
                    tremolo: false,
                },
            },
        });
    }

    Line::pitched(role, notes)
}

/// Keep the written bends. Once per two-bar call the bass can also
/// answer a hole in the actual performance, including a dropped lead note.
fn answer_hook(bass: &mut Line, lead: &Line, plan: &Plan) -> Result<(), Refused> {
    let (Line::Notes(_, voices), Line::Notes(_, hook)) = (bass, lead) else {
        return refuse("hook answer needs pitched lines");
    };
    let mut answered = None;
    for n in voices.iter_mut().flatten() {
        if n.v.intent.glide.is_some() {
            continue;
        }
        let Some(s) = plan.sections.iter().find(|s| s.span.holds(n.at)) else {
            continue;
        };
        let call = (s.span.from(), n.at.minus(s.span.from())?.floor() / 2);
        if s.role != Role::Hard || answered == Some(call) {
            continue;
        }
        let end = n.at.plus(n.len)?;
        let mut start = n.at.max(end.minus(Q::ratio::<1, 4>())?);
        for voice in hook {
            let played = voice.partition_point(|m| m.at < end);
            if let Some(m) = voice.get(..played).and_then(|v| v.last()) {
                start = start.max(m.at.plus(m.len)?);
            }
        }
        if end.minus(start)? < Q::sixteenths(1) {
            continue;
        }
        let fraction = start.minus(n.at)?.over(n.len)?;
        let by = if n.v.pitch < 36.0 { 12.0 } else { -12.0 };
        n.v.intent.glide = Some(Glide::new(0.0, by, fraction, Q::BAR)?);
        answered = Some(call);
    }
    Ok(())
}

/// The drummer hears the union of the rhythm player's voices. Leave a
/// long breath open without choking cymbals that are already ringing.
fn leave_rests(kit: &mut Line, rhythm: &Line, plan: &Plan, limit: Q) -> Result<(), Refused> {
    use synth::instruments::storm::Group;
    let (Line::Drums(drums), Line::Notes(_, voices)) = (kit, rhythm) else {
        return refuse("expected drums and a pitched rhythm part");
    };
    let mut notes: Vec<_> = voices.iter().flatten().collect();
    notes.sort_by_key(|n| n.at);
    let mut rests = Vec::new();
    let mut until = Q::ZERO;
    for note in notes {
        if note.at.minus(until)? > limit {
            rests.push(Span::new(until, note.at)?);
        }
        until = until.max(note.at.plus(note.len)?);
    }
    if plan.end.minus(until)? > limit {
        rests.push(Span::new(until, plan.end)?);
    }
    drums.retain(|n| {
        if !matches!(n.v.drum.group(), Group::Hats | Group::Cymbals) {
            return true;
        }
        let next = rests.partition_point(|r| r.to() <= n.at);
        !rests.get(next).is_some_and(|r| r.holds(n.at))
            || !plan
                .sections
                .iter()
                .any(|s| s.role == Role::Hard && s.span.holds(n.at))
    });
    Ok(())
}

/// The keys play under the singer. A chord that rings across a hook
/// attack is struck half as hard; the gaps keep the full accompaniment.
fn under_hook(tracks: &mut [Track]) -> Result<(), Refused> {
    let Some(hook) = tracks
        .iter()
        .rfind(|t| t.role == Kind::Lead)
        .map(|t| t.music.clone())
    else {
        return Ok(());
    };
    for t in tracks
        .iter_mut()
        .filter(|t| matches!(t.role, Kind::Pad | Kind::Chords))
    {
        if let Line::Notes(_, voices) = &mut t.music {
            for n in voices.iter_mut().flatten() {
                if hook.overlaps(Span::new(n.at, n.at.plus(n.len)?)?)? {
                    n.v.vel = Vel::new(f64::from(n.v.vel.get()) * 0.5)?;
                }
            }
        }
    }
    Ok(())
}

/// A plan owns time and harmony. A new rhythm or set of voices can be
/// auditioned against exactly the same chart, without rereading form data.
pub fn arrange(spec: &GenreSpec, plan: &Plan, seed: u64) -> Result<Arrangement, Refused> {
    plan.validate()?;
    let v = spec.voices;
    let mut tracks = vec![Track::new("kit", drums(spec.rhythm, plan, seed)?)];
    let mut voice_rng = Rng::stream(seed, seed::from_text("vcycle"), 0);
    let voice_cycle = if !v.riff_cycles.is_empty() {
        let c = *pick(&mut voice_rng, v.riff_cycles, "voice cycle")?;
        (c >= 3 && c != 16).then_some(i64::from(c))
    } else {
        None
    };

    for (role, name, line) in [
        (Kind::Bass, "bass", v.bass),
        (Kind::Chords, "chords", v.chords),
        (Kind::Lead, "lead", v.lead),
        (Kind::Pad, "pad", v.pad),
        (Kind::Colour, "colour", v.colour),
    ] {
        let music = part(
            line,
            role,
            plan,
            seed,
            v.counterpoint,
            v.lock_bass,
            voice_cycle,
        )?;
        if let Figure::Hook { octaves, .. } = line.figure {
            if v.bass.glide > 0.0
                && let Some(bass) = tracks.iter_mut().find(|t| t.role == Kind::Bass)
            {
                answer_hook(&mut bass.music, &music, plan)?;
            }
            // A second take, so even a monophonic player can double the hook.
            if octaves
                && music.count() > 0
                && let Line::Notes(_, mut voices) = music.clone()
            {
                for n in voices.iter_mut().flatten() {
                    n.v.pitch = (n.v.pitch + 12.0).min(108.0);
                    n.v.vel = Vel::new(f64::from(n.v.vel.get()) * 0.7)?;
                }
                tracks.push(Track::new("octave", Line::Notes(role, voices)));
            }
        }
        if role == Kind::Chords
            && let Some(limit) = v.cymbal_rest
            && let Some(kit) = tracks.first_mut()
        {
            leave_rests(&mut kit.music, &music, plan, limit)?;
        }
        if music.count() > 0 {
            tracks.push(Track::new(name, music));
        }
    }
    if matches!(v.lead.figure, Figure::Hook { .. }) {
        under_hook(&mut tracks)?;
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
) -> Result<(Score, Vec<Report>), Refused> {
    band.perform(&compose(spec, seed, target_secs)?)
}

impl GenreSpec {
    fn with_pocket(mut self, seed: u64) -> Self {
        let mut rng = Rng::stream(seed, seed::from_text("pocket"), 0);
        if let Some(p) = rng.pick(self.band.pockets) {
            self.form.tempo = p.tempo;
            self.rhythm.groove = p.groove;
            self.rhythm.grooves = &[];
            self.rhythm.swing = p.swing;
            self.voices.bass.masks = p.strikes;
            self.band.palette.bass = p.bass;
            self.band.palette.drums = p.drums;
        }
        self
    }

    pub(in crate::pattern) fn arrangement(
        &self,
        seed: u64,
    ) -> Result<(Self, Arrangement), Refused> {
        let spec = self.with_pocket(seed);
        let arrangement = compose(&spec, seed, None)?;
        Ok((spec, arrangement))
    }

    /// Write the record on its own players, with the desk following this
    /// plan. Use `perform` instead to give the page to another band.
    pub fn score(&self, seed: u64) -> Result<Score, Refused> {
        let (spec, arr) = self.arrangement(seed)?;
        let house = self.band.pockets.is_empty()
            && !self
                .band
                .palette
                .bass
                .iter()
                .any(|s| matches!(s, super::genre::Sound::Formant(..)));
        let mut band = spec
            .band
            .build_for(&arr.plan, if house { seed } else { seed.max(1) });
        if matches!(spec.voices.lead.figure, Figure::Hook { .. }) {
            band.feature_lead();
        }
        let (mut score, reports) = band.perform(&arr)?;
        for report in reports {
            if let Some(seat) = report.voices.iter().flatten().next() {
                score.drew(report.name, seat.seat.to_owned());
            }
        }
        score.drew("band", band.name.to_owned());
        Ok(score)
    }
}
