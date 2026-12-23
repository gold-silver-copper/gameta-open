//! The drum tapes. Each finished bar also tells the band what it heard:
//! the edited ground, the moves, the slam's hits and any handover.

use super::*;

#[derive(Default)]
pub(super) struct Beat {
    pub ground: Bar,
    pub moves: Vec<Mv>,
    pub handed: Option<u32>,
    pub hits: Vec<u32>,
}

impl Beat {
    /// An unedited intro keeps the last answer. A pickup clears it.
    pub(super) fn following(self, kind: Sec, before: Vec<Mv>) -> Vec<Mv> {
        match kind {
            _ if self.handed.is_some() => Vec::new(),
            Sec::Mislead
            | Sec::Tease
            | Sec::Pickup
            | Sec::Rise
            | Sec::Hole
            | Sec::BassFirst
            | Sec::HookFirst
            | Sec::End => before,
            _ => self.moves,
        }
    }
}

/// What the editor remembers across bars.
pub(super) struct Edits<'a> {
    editor: Editor<'a>,
    accents: Vec<Q>,
    pub cells: Cells,
    pub nest: Option<Nest>,
    pub nests: Vec<String>,
    pub motifs: Vec<String>,
    pub quiets: Vec<String>,
}

impl<'a> Edits<'a> {
    pub(super) fn new(
        t: &'a Draw,
        hand: &'a [(Kind, u32)],
        bpm: u32,
        nest: Option<Nest>,
        theme: &Theme,
    ) -> Result<Self, Refused> {
        let editor = Editor {
            t,
            hand,
            bounds: Bounds::at(f64::from(bpm)),
        };
        Ok(Self {
            cells: Cells::draw(t, &editor)?,
            // A slam strikes on the recorded riff's accents.
            accents: theme
                .lead
                .placed()
                .into_iter()
                .filter(|(_, _, v)| *v >= 0.9)
                .map(|(at, _, _)| at)
                .collect(),
            editor,
            nest,
            nests: Vec::new(),
            motifs: Vec::new(),
            quiets: Vec::new(),
        })
    }

    pub(super) fn operations(&self) -> &[CellOp] {
        &self.cells.order
    }

    fn moves(&mut self, pos: Position, heat: f64, before: &[Mv]) -> Result<Vec<Mv>, Refused> {
        let Position { s, i, bar, .. } = pos;
        if let Some((moves, n)) = self.cells.at(i) {
            let name = if n == 0 {
                "intact".to_string()
            } else {
                self.cells.describe(n)
            };
            self.motifs
                .push(format!("{} bar {}: {name}", s.kind.name(), bar + 1));
            return Ok(moves);
        }
        let mut moves = self.editor.bar(heat, i, bar, before)?;
        // A cell stands out because its neighbours carry one move at most.
        if self.cells.beside(i) {
            moves.truncate(1);
        }
        Ok(moves)
    }
}

impl Deck {
    fn play(&self, ground: &mut Bar, moves: &[Mv], again: Option<(u32, Bounds)>) -> Vec<Play> {
        let mut plays = Vec::new();
        for m in moves {
            snared(ground, m, self.snare, self.slices());
            plays.extend(m.applied(ground, self.slices(), again));
        }
        plays
    }
}

fn crush(len: u32, bits: f32, hold: f32) -> Act {
    Act {
        from: 0,
        len,
        op: act::Op::Crush { bits, hold },
        each: None,
        inside: None,
    }
}

impl Drums {
    pub(super) fn bar(
        &mut self,
        pos: Position,
        edits: &mut Edits,
        song: &Song,
        spec: &WorldSpec,
        breaks: &Breaks,
        before: &[Mv],
    ) -> Result<Beat, Refused> {
        let beat = if pos.s.hard() {
            self.hard(pos, edits, song, spec, breaks, before)?
        } else {
            let backing = self.backing(pos, breaks, &edits.accents, song.plan.tease, spec.open)?;
            if let (true, Some(way)) = (pos.i == pos.n - 1, pos.s.way) {
                self.pickup(pos, way, &edits.editor, &breaks.other, spec.open)?
            } else {
                self.quiet(pos, song.t, spec.open, &mut edits.quiets)?;
                backing
            }
        };
        for m in &beat.moves {
            self.cue(pos.at, m)?;
        }
        Ok(beat)
    }

    fn cue(&mut self, at: Q, m: &Mv) -> Result<(), Refused> {
        self.cues.push(Cue {
            span: span_of(at, m)?,
            what: m.gesture(),
        });
        Ok(())
    }

    /// The falling section reads four bars, two twice, one four times,
    /// then half bars. Double time reads every other slice of that ground.
    fn ground(&mut self, pos: Position, bounds: Bounds) -> Result<Bar, Refused> {
        let Position { s, i, at, n, .. } = pos;
        let fall = Act {
            from: 0,
            len: 16,
            op: act::Op::Repeat,
            each: Some(Each {
                keep: 0.5,
                ..Each::laps(4, 0, 0.0)
            }),
            inside: None,
        };
        // (In the falling section, the bar its lap keeps, cut
        // into as many parts as the lap is shorter than a bar.)
        let (src, parts) = match s.falls {
            true => fall.reads(i as u32),
            false => (i as u32, 1),
        };
        let whole = s.chop.bar(i64::from(src));
        let part = (16 / parts.max(1)).max(1) as usize;
        let stride = if s.doubled { 2 } else { 1 };
        let ground = (0..16)
            .map(|x| whole.get((x * stride) % part).copied().unwrap_or(0))
            .collect();
        if s.falls && i >= 4 && i % 4 == 0 {
            let bits = 15.0 - 3.0 * (i / 4) as f32;
            self.crush.extend(crush(4, bits, 2.0).degrades(at, Q::BAR)?);
            self.cues.push(Cue {
                span: Span::new(at, at.plus(Q::bars(4))?.min(s.span.to()))?,
                what: Gesture::Loop,
            });
        }
        if let (Some(r), 0) = (s.crushed, i) {
            let act = crush(n as u32, 5.0, 6.0).again(r, AGAIN, bounds);
            self.crush.extend(act.degrades(at, Q::BAR)?);
        }
        Ok(ground)
    }

    fn nested(
        &mut self,
        pos: Position,
        ground: &mut Bar,
        (x, a, r): (Nest, Act, u32),
        said: &mut Vec<String>,
    ) -> Result<Vec<Play>, Refused> {
        let Position { s, bar, at, .. } = pos;
        let slices = s.deck.slices();
        // (A staircase come round again reads its
        // material two slices further on each time.)
        let on = match x {
            Nest::Staircases { .. } => 2 * said.len(),
            _ => 0,
        };
        for step in ground.iter_mut() {
            *step = (*step + on) % slices.max(1);
        }
        let plays = a.on_bar(ground, slices);
        self.crush.extend(a.degrades(at, Q::sixteenths(1))?);
        self.cues.push(Cue {
            span: Span::new(sx(at, a.from)?, sx(at, a.from + a.len)?)?,
            what: x.gesture(),
        });
        said.push(format!(
            "{} bar {}{}",
            s.kind.name(),
            bar + 1,
            match (r, on) {
                (0, 0) => String::new(),
                (_, 0) => format!(" ({x:?})"),
                (_, on) => format!(" (read {on} on)"),
            }
        ));
        Ok(plays)
    }

    fn hard(
        &mut self,
        pos: Position,
        edits: &mut Edits,
        song: &Song,
        spec: &WorldSpec,
        breaks: &Breaks,
        before: &[Mv],
    ) -> Result<Beat, Refused> {
        let Position { s, i, bar, at, n } = pos;
        let bounds = edits.editor.bounds;
        let mut ground = self.ground(pos, bounds)?;
        let clean = if s.round > 0 { 1 } else { 2 };
        let cadence = s.kind == Sec::Finale && i.rem_euclid(8) >= 6;
        let last = i == n - 1;
        let cut = song
            .plan
            .cut
            .filter(|_| last && song.plan.secs.last().is_some_and(|end| s.span == end.span));
        let nest = edits
            .nest
            .filter(|_| s.nest && i == 7 && n > 8)
            .and_then(|x| {
                let bpm = f64::from(song.plan.bpm);
                let (x, r) = x.again(edits.nests.len() as u32, bpm);
                x.act(bpm).map(|a| (x, a, r))
            });
        let deck = s.deck;
        let mut own = None;
        let moves = match (last, s.way) {
            (true, Some((way @ (Way::Rush | Way::Fill), _))) => {
                let (g, plays) = own_bar(way, deck.snare, deck.bars());
                ground = g;
                own = Some(plays);
                Vec::new()
            }
            (true, Some((way, r))) => handover(song.t, way, true, (bar, r), bounds)?,
            _ if cut.is_some() => cut
                .into_iter()
                .map(|from| Mv {
                    from,
                    len: 16 - from,
                    what: What::Cut,
                })
                .collect(),
            _ if i < clean || cadence => Vec::new(),
            _ => {
                if let Some(nest) = nest {
                    own = Some(self.nested(pos, &mut ground, nest, &mut edits.nests)?);
                    Vec::new()
                } else {
                    edits.moves(pos, s.kind.heat().unwrap_or(0.0) * spec.heat, before)?
                }
            }
        };
        // (A roll into a pitch lands on the bar's bass note.)
        let moves: Vec<Mv> = moves
            .into_iter()
            .map(|m| tuned(m, song.root(bar), bounds))
            .collect();
        let again = (s.round > 0).then_some((s.round, bounds));
        let plays = own.unwrap_or_else(|| deck.play(&mut ground, &moves, again));
        // Even a nest or a drummer's own fill can have the other hats under it.
        self.layers(pos, breaks, &moves)?;
        self.track(deck.which)
            .push(phrase(at, ground.clone(), plays));
        if i == 0 {
            step(&mut self.lead_lp, at, spec.open, EDGE)?;
        }
        Ok(Beat {
            ground,
            moves,
            ..Beat::default()
        })
    }

    fn track(&mut self, deck: DeckOf) -> &mut Vec<Cuts> {
        match deck {
            DeckOf::Lead => &mut self.lead,
            DeckOf::Other => &mut self.other,
            DeckOf::Third => &mut self.third,
        }
    }

    /// A swap borrows the opposite deck. Otherwise the assault may double
    /// the hats, but not through the cuts, stops or barrages.
    fn layers(&mut self, pos: Position, breaks: &Breaks, moves: &[Mv]) -> Result<(), Refused> {
        let Position { s, at, i, .. } = pos;
        let deck = s.deck.which;
        for m in moves {
            match m.what {
                What::Swap => {
                    let other = if deck == DeckOf::Lead {
                        &breaks.other
                    } else {
                        &breaks.lead
                    };
                    self.track(other.which).push(phrase(
                        at,
                        other.chop.bar(i).clone(),
                        only(m.from, m.to()),
                    ));
                }
                What::Crush { bits, hold } => self.crush.push((span_of(at, m)?, bits, hold)),
                _ => {}
            }
        }
        if s.layered && deck != DeckOf::Other && !moves.iter().any(|m| m.what == What::Swap) {
            let hats = breaks.other.chop.bar(i).clone();
            let other = &breaks.other.record;
            let out = held(moves, Kind::clears_lead);
            let plays: Vec<Play> = (0u32..16)
                .filter(|x| {
                    let slice = hats.get(*x as usize).copied();
                    out.iter()
                        .any(|(from, len)| (*from..from + len).contains(x))
                        || slice.and_then(|v| other.labels.get(v).copied().flatten())
                            != Some(Mark::Hat)
                })
                .map(|x| play(x, 1, vec![Edit::Rest]))
                .collect();
            self.other.push(phrase(at, hats, plays));
        }
        Ok(())
    }

    fn slam(&mut self, pos: Position, breaks: &Breaks, accents: &[Q]) -> Vec<u32> {
        let Position { s, i, at, .. } = pos;
        let lead_bars = s.deck.bars();
        let from = Q::bars(i.rem_euclid(8));
        let mut hits: Vec<u32> = (accents.iter())
            .filter(|a| **a >= from && **a < from.plus(Q::BAR).unwrap_or(from))
            .filter_map(|a| a.minus(from).ok()?.times(16).ok().map(|x| x.floor() as u32))
            .filter(|x| *x < 16)
            .collect();
        // (The slam lands on its first downbeat whatever the
        // riff's first bar does.)
        if i == 0 || hits.is_empty() {
            hits.push(0);
        }
        hits.sort_unstable();
        hits.dedup();
        // Each accent strikes a drum of the break: a kick, the
        // next a snare, and so on.
        let mut ground = straight(i, lead_bars);
        let mut plays = Vec::new();
        let mut s16 = 0;
        for (k, h16) in hits.iter().enumerate() {
            if *h16 > s16 {
                plays.push(play(s16, h16 - s16, vec![Edit::Rest]));
            }
            if let Some(slot) = ground.get_mut(*h16 as usize) {
                // (A slam come back strikes its accents the other
                // way round, snare first: the same slam twice read
                // as one bar copied.)
                let first_kick = s.round % 2 == 0;
                *slot = if (k % 2 == 0) == first_kick {
                    breaks.kick
                } else {
                    s.deck.snare
                };
            }
            plays.push(play(*h16, 1, Vec::new()));
            s16 = h16 + 1;
        }
        if s16 < 16 {
            plays.push(play(s16, 16 - s16, vec![Edit::Rest]));
        }
        self.lead.push(phrase(at, ground, plays));
        hits
    }

    /// The break in the quieter sections, before any handover or fill.
    fn backing(
        &mut self,
        pos: Position,
        breaks: &Breaks,
        accents: &[Q],
        tease: Tease,
        open: f32,
    ) -> Result<Beat, Refused> {
        let Position { s, at, i, n, .. } = pos;
        let deck = s.deck;
        let bars = deck.bars();
        let mut beat = Beat::default();
        match s.kind {
            Sec::Tease => {
                let filtered = (tease == Tease::Filtered) == (s.round % 2 == 0);
                let (ground, plays, from, to) = if filtered {
                    (straight(i, bars), Vec::new(), 350.0, 3000.0)
                } else {
                    let (g, p) = halved(i, bars);
                    (g, p, 1200.0, 6000.0)
                };
                self.lead.push(phrase(at, ground, plays));
                if i == 0 {
                    step(&mut self.lead_lp, at, from, EDGE)?;
                }
                if i == n - 2 {
                    self.lead_lp.to(at.plus(Q::BAR)?, to)?;
                }
            }
            Sec::Pickup => {
                let (g, plays) = own_bar(Way::Fill, deck.snare, bars);
                self.lead.push(phrase(at, g, plays));
            }
            Sec::Slam => beat.hits = self.slam(pos, breaks, accents),
            Sec::Half | Sec::Outro | Sec::Breakdown if s.kind != Sec::Breakdown || i >= n / 2 => {
                let (g, mut plays) = halved(i, bars);
                if s.kind != Sec::Half {
                    let fade = if s.kind == Sec::Outro {
                        (0.8 - 0.6 * i as f32 / n.max(1) as f32).max(0.1)
                    } else {
                        0.7
                    };
                    for pl in &mut plays {
                        pl.edits.push(Edit::Velocity(fade));
                    }
                }
                self.lead.push(phrase(at, g, plays));
                if s.kind == Sec::Breakdown && i == n / 2 {
                    step(&mut self.lead_lp, at, 900.0, EDGE)?;
                }
            }
            Sec::Build | Sec::Unwind => {
                let left = n - 1 - i;
                beat.ground = s.chop.bar(i).clone();
                beat.moves = match s.build {
                    Some(kind) => build_moves(kind, left),
                    None => unwound(build_moves(Build::Halving, left)),
                };
                let plays = deck.play(&mut beat.ground, &beat.moves, None);
                self.lead.push(phrase(at, beat.ground.clone(), plays));
            }
            Sec::FalseEnd | Sec::End if i == 0 => {
                let plays = if s.kind == Sec::End {
                    vec![play(0, 4, Vec::new()), play(4, 12, vec![Edit::Rest])]
                } else {
                    vec![play(8, 8, vec![Edit::Brake(1.4)])]
                };
                self.lead.push(phrase(at, straight(0, bars), plays));
            }
            _ => {}
        }
        if matches!(s.kind, Sec::Pickup | Sec::Slam)
            || (i == 0 && matches!(s.kind, Sec::Half | Sec::Build | Sec::Unwind))
        {
            step(&mut self.lead_lp, at, open, EDGE)?;
        }
        Ok(beat)
    }

    /// A handover and a quiet move both replace a suffix of the bar. With
    /// no earlier phrase the rest of the bar stays silent.
    fn replace(&mut self, at: Q, from: u32, ground: Bar, plays: Vec<Play>) {
        if let Some(c) = self.lead.last_mut().filter(|c| c.at == at) {
            truncate(c, from);
            for (slot, slice) in c.ground.iter_mut().zip(ground).skip(from as usize) {
                *slot = slice;
            }
            c.plays.extend(plays);
        } else {
            let mut prefix = only(from, 16);
            prefix.extend(plays);
            self.lead.push(phrase(at, ground, prefix));
        }
    }

    fn pickup(
        &mut self,
        pos: Position,
        (way, r): (Way, u32),
        editor: &Editor,
        other: &Deck,
        open: f32,
    ) -> Result<Beat, Refused> {
        let Position { s, i, at, bar, .. } = pos;
        let lead = s.deck;
        let mut moves = Vec::new();
        let (ground, mut plays) = match way {
            Way::Rush | Way::Fill => own_bar(way, lead.snare, lead.bars()),
            _ => {
                moves = handover(editor.t, way, false, (bar, r), editor.bounds)?;
                let mut g = straight(i, lead.bars());
                let mut plays = lead.play(&mut g, &moves, None);
                for m in moves.iter().filter(|m| m.kind() == Kind::Swap) {
                    self.other
                        .push(phrase(at, straight(i, other.bars()), only(m.from, m.to())));
                }
                if matches!(s.kind, Sec::Mislead | Sec::HookFirst | Sec::BassFirst) {
                    plays.extend(gaps(&moves));
                }
                (g, plays)
            }
        };
        let from = moves.iter().map(|m| m.from).min().unwrap_or(8);
        plays.retain(|p| p.step >= from);
        self.replace(at, from, ground, plays);
        step(&mut self.lead_lp, sx(at, from)?, open, EDGE)?;
        Ok(Beat {
            moves,
            handed: Some(from),
            ..Beat::default()
        })
    }

    fn quiet(
        &mut self,
        pos: Position,
        t: &Draw,
        open: f32,
        quiets: &mut Vec<String>,
    ) -> Result<(), Refused> {
        let Position { s, i, at, bar, n } = pos;
        let last = i == n - 1;
        let quiet = match (s.kind, last) {
            (_, true) => None,
            (Sec::Mislead, _) if n >= 12 && i == 5 && t.chance(D::Quiet, bar, 0.3) => {
                Some(QuietMove::Burst(0))
            }
            (Sec::Breakdown, _) if i % 2 == 1 && t.chance(D::Quiet, bar, 0.3) => Some(*t.pick(
                D::Quiet,
                bar + 1,
                &[(QuietMove::Roll, 1), (QuietMove::Burst(8), 1)],
            )?),
            (Sec::Tease | Sec::Outro, _) if i % 4 == 3 => Some(QuietMove::Reverse),
            _ => None,
        };
        let Some(q) = quiet else { return Ok(()) };
        quiets.push(format!("{} bar {bar} {q:?}", s.kind.name()));
        let (from, ground, plays) = match q {
            QuietMove::Burst(from) => {
                // Full level stood 10.5 dB out of a quiet breakdown.
                let plays = (from..16)
                    .map(|k| play(k, 1, vec![Edit::Velocity(0.55)]))
                    .collect();
                (from, s.chop.bar(i).clone(), plays)
            }
            QuietMove::Roll | QuietMove::Reverse => {
                let what = if q == QuietMove::Reverse {
                    // A reverse behind the tease's low-pass was a hole.
                    step(&mut self.lead_lp, sx(at, 12)?, open, EDGE)?;
                    What::Reverse
                } else {
                    What::Roll {
                        strokes: 12,
                        ratio: 0.94,
                        fall: -1.0,
                    }
                };
                let m = Mv {
                    from: 12,
                    len: 4,
                    what,
                };
                self.cue(at, &m)?;
                let mut ground = vec![s.deck.snare; 16];
                let plays = s.deck.play(&mut ground, &[m], None);
                (12, ground, plays)
            }
        };
        self.replace(at, from, ground, plays);
        Ok(())
    }
}
