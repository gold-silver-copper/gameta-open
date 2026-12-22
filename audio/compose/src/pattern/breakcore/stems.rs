//! The recorded theme and the hook cut from it.
use super::*;

impl Stems {
    /// Bar `i` of the theme from `at` as `recast` plays it, the lead's
    /// plays `lead` (the octave's too), the band's and the pad's `band`.
    fn theme(&mut self, recast: Recast, (at, i): (Q, i64), lead: Vec<Play>, band: Vec<Play>) {
        let bar = i;
        let g = straight(bar, 8);
        if recast == Recast::Octaves {
            self.octave.push(phrase(at, g.clone(), lead.clone()));
        }
        if recast != Recast::Thin {
            self.band.push(phrase(at, g.clone(), band.clone()));
        }
        self.pad.push(phrase(at, g.clone(), band));
        self.lead.push(phrase(at, g, lead));
    }

    pub(super) fn bar(
        &mut self,
        pos: Position,
        beat: &Beat,
        low: &Low,
        open: f32,
    ) -> Result<(), Refused> {
        let Position { s, i, n, at, bar } = pos;
        let tb = s.theme_bar(i);
        let moves = &beat.moves;
        let band_out = |k: Kind| k.stops() || k.retriggers() || k == Kind::Barrage;
        if let Some(st) = &s.singing {
            let (lead, band) = match s.kind {
                Sec::Mislead => (Vec::new(), Vec::new()),
                Sec::Slam | Sec::Outro | Sec::Breakdown => {
                    let v = match s.kind {
                        Sec::Slam => 0.9,
                        Sec::Outro => 0.8,
                        _ => 0.75,
                    };
                    (at_velocity(v), at_velocity(v))
                }
                _ => (
                    muted(&held(moves, |k| k.stops() || k == Kind::Barrage), 0.8),
                    muted(&held(moves, band_out), 0.7),
                ),
            };
            self.theme(st.recast, (at, tb), lead, band);
        }
        let ground = &beat.ground;
        let labels = &s.deck.record.labels;
        match s.hook {
            Hook::Stabs => {
                let on: &[Mark] = match s.kind {
                    Sec::Finale => &[Mark::Kick, Mark::Snare],
                    _ => &[Mark::Snare],
                };
                let (g, plays) = stabs(low.t, (ground, labels, on), (tb, bar), moves)?;
                self.hook.push(phrase(at, g, plays));
            }
            Hook::Chopped(order) => {
                let from = tb.rem_euclid(8) as usize * 16;
                let g: Bar = (0..16)
                    .map(|x| {
                        let eighth = order.get(x / 2).copied().unwrap_or(0) as usize;
                        from + 2 * eighth + x % 2
                    })
                    .collect();
                self.hook
                    .push(phrase(at, g, muted(&held(moves, band_out), 0.55)));
            }
            Hook::Out => match s.kind {
                Sec::Tease | Sec::Rise | Sec::HookFirst => {
                    let v = match s.kind {
                        Sec::Tease => 0.45,
                        Sec::Rise => 0.75,
                        _ => 0.85,
                    };
                    if s.kind != Sec::Tease {
                        let (hz, until) = if s.kind == Sec::Rise {
                            (400.0, n - 1)
                        } else {
                            (500.0, n - 2)
                        };
                        if i == 0 {
                            step(&mut self.hook_lp, at, hz, EDGE)?;
                        }
                        if i == until {
                            self.hook_lp.to(at.plus(Q::BAR)?, 6000.0)?;
                        }
                    }
                    self.hook.push(phrase(at, straight(i, 8), at_velocity(v)));
                }
                Sec::Hole => step(&mut self.hook_lp, at, open, EDGE)?,
                Sec::Cadence => {
                    self.theme(Recast::Thin, (at, 6 + i.min(1)), Vec::new(), Vec::new())
                }
                Sec::End if i == 0 => {
                    let tonic = (0..8i64).rev().find(|t| low.h.chord(*t) == 0).unwrap_or(0);
                    self.theme(Recast::Plain, (at, tonic), Vec::new(), Vec::new());
                }
                _ => {}
            },
        }
        if let Some(from) = beat.handed {
            for tape in [
                &mut self.lead,
                &mut self.octave,
                &mut self.band,
                &mut self.pad,
                &mut self.hook,
            ] {
                if let Some(c) = tape.last_mut().filter(|c| c.at == at) {
                    truncate(c, from);
                    if from < 16 {
                        c.plays.push(play(from, 16 - from, vec![Edit::Rest]));
                    }
                }
            }
        }
        Ok(())
    }
}
