//! The live pad, rises, kick and bass. The kick answers the drum moves
//! first so a locked bass line can follow the actual strikes.

use super::*;

impl Live {
    fn rise(&mut self, at: Q, len: Q, sweep: Sweep, v: f64) -> Result<(), Refused> {
        self.rise.push(Placed {
            at,
            len,
            v: Sounding {
                hit: sweep,
                vel: Vel::new(v)?,
                glide: None,
            },
        });
        Ok(())
    }

    pub(super) fn arrival(&mut self, s: &Pass, prev: Option<Sec>) -> Result<(), Refused> {
        // Every arrival is risen into: two bars into a drop or the
        // finale, one into the switch and the assault and after a pickup;
        // nothing where the section before is itself a rise (the rise and
        // the build have their own; a tease rises through its second
        // half). A drop's and the finale's noise falls away as it lands.
        // (A false end straight after a hard section is risen into itself:
        // its brake is the last thing before the finale lands.)
        let into = match (s.kind.heat(), prev) {
            (None, Some(p)) if s.kind == Sec::FalseEnd && p != Sec::Build => Some(Q::BAR),
            (None, _) | (_, Some(Sec::Hole | Sec::Build | Sec::FalseEnd | Sec::Tease)) => None,
            (_, Some(Sec::Pickup)) => Some(Q::BAR),
            _ if matches!(s.kind, Sec::Drop | Sec::Finale) => Some(Q::bars(2)),
            _ => Some(Q::BAR),
        };
        if let Some(len) = into {
            let from = s.span.from().minus(len)?.max(Q::ZERO);
            self.rise(from, s.span.from().minus(from)?, Sweep::RISE, 0.8)?;
        }
        if matches!(s.kind, Sec::Drop | Sec::Finale) {
            self.rise(s.span.from(), Q::bars(2), Sweep::FALL, 0.7)?;
        }
        Ok(())
    }

    fn pad(&mut self, pos: Position, song: &Song, end: Q) -> Result<(), Refused> {
        let Position { s, at, bar, i, .. } = pos;
        let h = song.h;
        let (len, degree, intervals, v) = match s.kind {
            Sec::End if i == 0 => (Q::bars(2), 0, [0, 2, 4, 7], 0.7),
            Sec::Mislead
            | Sec::Breakdown
            | Sec::Finale
            | Sec::Outro
            | Sec::HookFirst
            | Sec::Hole
            | Sec::End
            | Sec::Unwind
            | Sec::Cadence => return Ok(()),
            _ if i % 2 != 0 || (s.hard() && s.singing.is_some()) => return Ok(()),
            _ => (
                Q::bars(2).min(end.minus(at)?),
                song.chord(bar),
                [0, 2, 4, 6],
                0.5,
            ),
        };
        for k in intervals {
            self.pad.push(Placed {
                at,
                len,
                v: Swelled {
                    pitch: Pitch::new(48 + h.key + h.degree(degree + k))?,
                    vel: Vel::new(v)?,
                },
            });
        }
        Ok(())
    }

    pub(super) fn bar(
        &mut self,
        pos: Position,
        beat: &Beat,
        before: &[Mv],
        song: &Song,
        spec: &WorldSpec,
        end: Q,
    ) -> Result<(), Refused> {
        let Position { s, i, n, at, bar } = pos;
        let h = song.h;
        let root = if s.pedal {
            fold(24 + h.key, 28)
        } else {
            song.root(bar)
        };
        if matches!(spec.writer, Writer::Band(_)) || s.kind == Sec::End {
            self.pad(pos, song, end)?;
        }
        if beat.handed.is_some() {
            let mut notes = Vec::new();
            song.sub_answers(at, bar, &beat.moves, &mut notes)?;
            self.sub.extend(notes);
            song.answer(at, bar, &beat.moves, Vec::new(), &mut self.kick)?;
        }
        if s.hard() || s.kind == Sec::Build {
            song.kick_bar(
                (s.mode, &s.deck.record.labels),
                &beat.ground,
                (at, bar, i),
                (&beat.moves, before),
                &mut self.kick,
            )?;
            let mut notes = if s.kind == Sec::Build {
                if i == 0 {
                    self.rise(at, Q::bars(n), Sweep::RISE, 0.9)?;
                }
                vec![tone(at, Q::BAR, root, 0.7, None)?]
            } else {
                self.bass(pos, beat, root, song, spec.play.glides)?
            };
            song.sub_answers(at, bar, &beat.moves, &mut notes)?;
            self.sub.extend(notes);
            return Ok(());
        }
        match s.kind {
            Sec::Tease | Sec::HookFirst | Sec::Rise => {
                if s.kind == Sec::Tease && i == n / 2 {
                    self.rise(at, Q::bars(n - i), Sweep::RISE, 0.8)?;
                }
                if s.kind == Sec::Rise && i == 0 {
                    self.rise(at, Q::bars(n), Sweep::RISE, 0.85)?;
                }
                if s.kind == Sec::Rise || i >= n / 2 {
                    self.sub.push(tone(at, Q::BAR, root, 0.6, None)?);
                }
            }
            Sec::Slam => {
                let hits = &beat.hits;
                for (k, h16) in hits.iter().enumerate() {
                    let next = hits.get(k + 1).copied().unwrap_or(16);
                    self.kick.push(boom(
                        sx(at, *h16)?,
                        Q::sixteenths(1),
                        song.kick(bar, 0),
                        0.95,
                    )?);
                    let len = Q::sixteenths(i64::from(next - h16));
                    self.sub.push(tone(sx(at, *h16)?, len, root, 0.85, None)?);
                }
            }
            Sec::BassFirst | Sec::Half => {
                let (kick, sub) = if s.kind == Sec::Half {
                    (0.9, 0.8)
                } else {
                    (0.85, 0.75)
                };
                for step in [0, 8] {
                    self.kick.push(boom(
                        sx(at, step)?,
                        Q::sixteenths(2),
                        song.kick(bar, 0),
                        kick,
                    )?);
                }
                self.sub.push(tone(at, Q::BAR, root, sub, None)?);
            }
            Sec::Outro | Sec::Breakdown if i % 4 == 0 => {
                let len = Q::bars(4.min(n - i));
                let v = if s.kind == Sec::Outro { 0.5 } else { 0.55 };
                self.sub.push(tone(at, len, root, v, None)?);
            }
            Sec::FalseEnd if i == 0 => {
                let half = at.plus(Q::ratio::<1, 2>())?;
                self.sub
                    .push(tone(at, Q::ratio::<1, 2>(), root, 0.8, None)?);
                let dive = Glide::new(0.0, -12.0, Q::ZERO, Q::BAR)?;
                self.sub
                    .push(tone(half, Q::ratio::<1, 2>(), root, 0.8, Some(dive))?);
                self.kick
                    .push(boom(at, Q::sixteenths(2), song.kick(bar, 0), 1.0)?);
            }
            Sec::End if i == 0 => {
                self.kick
                    .push(boom(at, Q::ratio::<1, 4>(), song.kick(0, 0), 1.0)?);
                self.sub
                    .push(tone(at, Q::bars(2), fold(24 + h.key, 28), 0.9, None)?);
            }
            Sec::Hole | Sec::FalseEnd => self.quiet.push(Span::new(at, at.plus(Q::BAR)?)?),
            _ => {}
        }
        Ok(())
    }

    fn bass(
        &self,
        pos: Position,
        beat: &Beat,
        root: i32,
        song: &Song,
        glides: bool,
    ) -> Result<Vec<Placed<Sounding<Tone>>>, Refused> {
        let Position { s, i, at, bar, .. } = pos;
        let h = song.h;
        let riff = &s.riff;
        let close = place(i) == Place::Close;
        let d = if s.pedal { 0 } else { song.chord(bar) };
        let near = |off: i32| {
            let mut x = root + h.degree(d + off) - h.degree(d);
            while x < 26 {
                x += 12;
            }
            while x > 55 {
                x -= 12;
            }
            x
        };
        let mut notes = Vec::new();
        match s.line {
            BassLine::Riff => {
                // (The bar that ends a phrase keeps only the
                // riff's first half.)
                let half = (i.rem_euclid(2) * 16) as u32;
                let mine: Vec<&RiffNote> = (riff.iter())
                    .filter(|r| r.0 >= half && r.0 < half + 16)
                    .filter(|r| !close || r.0 - half < 8)
                    .collect();
                for (j, r) in mine.iter().enumerate() {
                    let pitch = near(r.2);
                    let len = Q::sixteenths(i64::from(r.1));
                    let next = mine.get(j + 1).map_or(pitch, |n| near(n.2));
                    let glide = match r.4 && next != pitch {
                        true => Some(Glide::new(
                            0.0,
                            (next - pitch) as f32,
                            len.over(Q::bars(2))?,
                            len,
                        )?),
                        false => None,
                    };
                    let v = if r.3 { 0.93 } else { 0.8 };
                    notes.push(tone(sx(at, r.0 - half)?, len, pitch, v, glide)?);
                }
            }
            BassLine::Follow => {
                let labels = &s.deck.record.labels;
                let struck = |mark| {
                    beat.ground
                        .iter()
                        .enumerate()
                        .filter_map(|(i, x)| {
                            (labels.get(*x) == Some(&Some(mark))).then_some(i as u32)
                        })
                        .collect::<Vec<_>>()
                };
                let kicks = struck(Mark::Kick);
                for (j, s16) in kicks.iter().enumerate() {
                    let pitch = if j % 3 == 2 && root + 12 <= 55 {
                        root + 12
                    } else {
                        root
                    };
                    let v = if *s16 == 0 { 0.93 } else { 0.8 };
                    notes.push(tone(sx(at, *s16)?, Q::sixteenths(2), pitch, v, None)?);
                }
                // (An answer to each snare: the fifth below, short,
                // on the eighth after it, where no kick is.)
                for a in struck(Mark::Snare)
                    .into_iter()
                    .map(|s| s + 2)
                    .filter(|a| *a < 16)
                {
                    if !kicks.iter().any(|k| *k <= a + 1 && k + 2 > a) {
                        notes.push(tone(sx(at, a)?, Q::sixteenths(1), near(-3), 0.72, None)?);
                    }
                }
            }
            BassLine::Locked => notes = self.locked(pos, near)?,
            BassLine::Sub if close => {
                notes.push(tone(at, Q::ratio::<3, 4>(), root, 0.85, None)?);
                let turn = fold(24 + h.key + h.degree(song.chord(bar) - 3), 26);
                notes.push(tone(sx(at, 12)?, Q::ratio::<1, 4>(), turn, 0.85, None)?);
            }
            BassLine::Sub => {
                // (The witch 808 glides into the next bar's note.)
                let next = song.root(bar + 1);
                let glide = if glides && next != root {
                    Some(Glide::new(
                        0.0,
                        (next - root) as f32,
                        Q::ratio::<3, 4>(),
                        Q::BAR,
                    )?)
                } else {
                    None
                };
                notes.push(tone(at, Q::BAR, root, 0.85, glide)?);
            }
        }
        notes.sort_by_key(|n| n.at);
        Ok(notes)
    }

    fn locked(
        &self,
        pos: Position,
        near: impl Fn(i32) -> i32,
    ) -> Result<Vec<Placed<Sounding<Tone>>>, Refused> {
        let Position { s, i, at, .. } = pos;
        let riff = &s.riff;
        let mut notes = Vec::new();
        // The riff's notes where the kick strikes; its
        // passing notes on the eighths the kick leaves.
        let half = (i.rem_euclid(2) * 16) as u32;
        let off_at = |s16: u32| {
            (riff.iter())
                .rfind(|r| r.0 >= half && r.0 - half <= s16 && r.0 < half + 16)
                .map_or(0, |r| r.2)
        };
        let end = at.plus(Q::BAR)?;
        let mut steps: Vec<u32> = (self.kick.iter())
            .filter(|k| k.at >= at && k.at < end)
            .filter_map(|k| {
                let off = k.at.minus(at).ok()?;
                let n = off.times(16).ok()?.floor();
                (Q::sixteenths(n) == off).then_some(n as u32)
            })
            .collect();
        steps.sort_unstable();
        steps.dedup();
        for (j, s16) in steps.iter().enumerate() {
            let until = steps.get(j + 1).copied().unwrap_or(16);
            let len = Q::sixteenths(i64::from((until - s16).clamp(1, 2)));
            notes.push(tone(sx(at, *s16)?, len, near(off_at(*s16)), 0.93, None)?);
        }
        for s16 in [2u32, 6, 10, 14] {
            if !steps.contains(&s16) && !steps.contains(&(s16 - 1)) {
                let off = if s16 == 14 { -1 } else { 3 };
                notes.push(tone(sx(at, s16)?, Q::sixteenths(1), near(off), 0.72, None)?);
            }
        }
        Ok(notes)
    }
}
impl Live {
    /// The sub under the theme's low notes (the morning check): where the
    /// theme plays under MIDI 45 in a bar, the sub stands a unison, fourth or
    /// fifth from every one of them, on its most-played low note if it must
    /// move, or rests; and it never sits on the pitch a tritone from the key
    /// (lydian's raised fourth, locrian's fifth) but on the key.
    /// (A riff's flat second at MIDI 30 to 42 over the sub's root beat about
    /// three times a second: mud.)
    fn tune(&mut self, h: &Harmony, theme: &Theme, stems: &Stems) {
        let pitched = &theme.pitched;
        let mut over: Vec<(i64, usize)> = Vec::new();
        for c in stems.lead.iter().chain(&stems.band).chain(&stems.hook) {
            over.extend(c.ground.iter().map(|s| (c.at.floor(), s / 16 % 8)));
        }
        over.sort_unstable();
        over.dedup();
        let low = |bar: i64| -> Vec<i32> {
            (over.iter())
                .filter(|x| x.0 == bar)
                .flat_map(|x| pitched.iter().filter(move |n| n.0 as usize == x.1))
                .map(|n| n.1)
                .filter(|p| *p < LOW_REGISTER)
                .collect()
        };
        self.sub.retain_mut(|n| {
            let was = n.v.hit.pitch.round() as i32;
            let mut to = if (was - h.key).rem_euclid(12) == 6 {
                was - 6
            } else {
                was
            };
            let lows = low(n.at.floor());
            if !lows.iter().all(|l| bass_agrees(*l, to)) {
                let most = (lows.iter()).max_by_key(|l| {
                    lows.iter()
                        .filter(|m| (**m - **l).rem_euclid(12) == 0)
                        .count()
                });
                match most {
                    Some(m) if lows.iter().all(|l| bass_agrees(*l, *m)) => {
                        to = fold(*m, to - 6);
                    }
                    // (A dive answers a stop: it never rests, but falls
                    // from the most-played low note.)
                    Some(m) if n.v.glide.is_some() => to = fold(*m, to - 6),
                    _ => return false,
                }
            }
            n.v.hit = Tone::at(to as f32);
            true
        });
    }

    /// What the harmony is, for the laws: the scale, each bar's chord, each
    /// theme bar's, the theme's pitches, and the sub's, the pad's and the
    /// kick's notes (the kick's pitch on the bar's bass note or climbing the
    /// mode).
    fn harmony(&self, song: &Song, theme: &Theme) -> Harmonized {
        let h = song.h;
        let pcs = |pitches: &[i32]| -> u16 {
            pitches
                .iter()
                .fold(0u16, |m, p| m | (1 << p.rem_euclid(12)))
        };
        let triad = |d: i32| pcs(&[0, 2, 4].map(|k| h.key + h.degree(d + k)));

        let mut notes: Vec<(&'static str, i64, i32, bool)> = Vec::new();
        notes.extend(
            self.sub
                .iter()
                // (A dive, an octave's fall, is a passing note.)
                .map(|n| {
                    let pitch = n.v.hit.pitch.round() as i32;
                    ("sub", n.at.floor(), pitch, n.v.glide.is_some())
                }),
        );
        notes.extend(
            self.pad
                .iter()
                .map(|n| ("pad", n.at.floor(), n.v.pitch.get(), false)),
        );
        notes.extend(
            self.kick
                .iter()
                .map(|n| ("kick", n.at.floor(), n.v.hit.pitch.round() as i32, false)),
        );
        Harmonized {
            scale: pcs(&(0..7).map(|d| h.key + h.degree(d)).collect::<Vec<_>>()),
            bars: song.chords.iter().map(|d| triad(*d)).collect(),
            theme: (0..8i64).map(|b| triad(h.chord(b))).collect(),
            theme_notes: (0..8u32)
                .map(|b| {
                    (theme.pitched.iter())
                        .filter(|x| x.0 == b)
                        .map(|x| x.1)
                        .collect()
                })
                .collect(),
            keyed: theme.keyed,
            notes,
        }
    }

    /// Publish pitches after retuning the sub but before sorting and
    /// punching notes. The harmony records the written notes in order.
    pub(super) fn finish(
        &mut self,
        song: &Song,
        theme: &Theme,
        stems: &Stems,
        cues: &[Cue],
    ) -> Result<Harmonized, Refused> {
        self.tune(song.h, theme, stems);
        let harmony = self.harmony(song, theme);
        self.kick.sort_by_key(|k| k.at);
        self.sub.sort_by_key(|k| k.at);
        // (The 808 is one voice: each note ends where the next begins, so how
        // many voices it needs is one in every song, whatever its answers to
        // the moves; a host keeps it through a redraw of the edits.)
        for i in 0..self.sub.len().saturating_sub(1) {
            if let Some(next_at) = self.sub.get(i + 1).map(|n| n.at)
                && let Some(n) = self.sub.get_mut(i)
            {
                let room = next_at.minus(n.at)?;
                if room < n.len && room > Q::ZERO {
                    n.len = room;
                }
            }
        }
        self.pad.sort_by_key(|k| k.at);
        // (A kick struck before a stop or a cut is cut at its start: its tail
        // does not come back where the strip opens again.)
        for c in cues.iter().filter(|c| c.what.stops()) {
            lane::punch(&mut self.kick, c.span, false)?;
        }
        Ok(harmony)
    }
}
