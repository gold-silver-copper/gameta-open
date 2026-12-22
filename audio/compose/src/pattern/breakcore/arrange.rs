//! Choose the breaks and write one arrangement per section. Returns of a
//! section, of a chop and of a handover count independently.

use super::*;
use std::borrow::Cow;

pub(super) struct Deck {
    pub which: DeckOf,
    pub record: Break,
    pub chop: Chop,
    pub snare: usize,
}

impl Deck {
    pub fn bars(&self) -> i64 {
        self.record.family.length() as i64
    }

    pub fn slices(&self) -> usize {
        self.record.family.steps() as usize
    }
}

pub(super) struct Breaks {
    pub lead: Deck,
    pub other: Deck,
    pub third: Option<Deck>,
    second: Chop,
    pub kick: usize,
}

pub(super) fn pair(t: &Draw, world: World, bpm: u32) -> Result<(Break, Break), Refused> {
    let spec = world.spec();
    let lf = *t.pick(D::Lead, 0, spec.leads)?;
    let others: Vec<(Family, u32)> = (spec.others.iter())
        .copied()
        .filter(|x| x.0 != lf)
        .collect();
    let of = *t.pick(D::Other, 0, &others)?;
    let lead = performed(t, lf, world, bpm)?;
    let other = performed(t, of, world, bpm)?;
    Ok((lead, other))
}

pub(super) fn cut(
    t: &Draw,
    world: World,
    bpm: u32,
    (lead, other): (Break, Break),
) -> Result<Breaks, Refused> {
    let first = chop(t, &lead, 1, None)?;
    let second = chop(t, &lead, 2, Some(first.origin))?;
    let switch = chop(t, &other, 3, None)?;
    // A third break in nearly half the songs (the liked build's 45 in a
    // hundred), of the world's other families: it leads the assault and
    // every second switch.
    let rest: Vec<_> = world
        .spec()
        .others
        .iter()
        .copied()
        .filter(|(f, _)| *f != lead.family && *f != other.family)
        .collect();
    let struck = |b: &Break, mark: Mark| {
        Cutter {
            t,
            labels: &b.labels,
            bars: b.family.length(),
            origin: 0,
            salt: 0,
        }
        .source(mark, 7)
    };
    let deck = |which, record: Break, chop| -> Result<Deck, Refused> {
        let snare = struck(&record, Mark::Snare)?;
        Ok(Deck {
            which,
            record,
            chop,
            snare,
        })
    };
    let third = if t.chance(D::Third, 0, 0.45) && !rest.is_empty() {
        let record = performed(t, *t.pick(D::Third, 1, &rest)?, world, bpm)?;
        let c = chop(t, &record, 5, None)?;
        Some(deck(DeckOf::Third, record, c)?)
    } else {
        None
    };
    Ok(Breaks {
        kick: struck(&lead, Mark::Kick)?,
        lead: deck(DeckOf::Lead, lead, first)?,
        other: deck(DeckOf::Other, other, switch)?,
        third,
        second,
    })
}

/// Each of these picks deals a permutation without replacement.
pub(super) fn deal<T: Key + Eq, const N: usize>(
    t: &Draw,
    d: D,
    start: i64,
    choices: [T; N],
) -> Result<Vec<T>, Refused> {
    let mut left = choices.map(|c| (c, 1)).to_vec();
    let mut order = Vec::new();
    for j in start..start + choices.len() as i64 {
        let choice = *t.pick(d, j, &left)?;
        left.retain(|(c, _)| *c != choice);
        order.push(choice);
    }
    Ok(order)
}

/// What each section's last bar does to hand over to what follows,
/// none twice in a song while another of its ways is left (the one
/// used longest ago when all are spent).
/// (Into a kind of section it has handed into before, the same way
/// again, come round once more: a handover remembered.)
fn handovers(t: &Draw, p: &Plan) -> Result<Vec<Option<(Way, u32)>>, Refused> {
    let mut used: Vec<Way> = Vec::new();
    let mut handovers = Vec::new();
    let mut into: Vec<(Sec, Way)> = Vec::new();

    for (k, s) in (0i64..).zip(p.secs.iter()) {
        let next = p.secs.get(k as usize + 1).map(|x| x.kind);
        let before = next.and_then(|nx| into.iter().rev().find(|x| x.0 == nx).map(|x| x.1));
        let own = matches!(
            s.kind,
            Sec::Pickup
                | Sec::Hole
                | Sec::Build
                | Sec::FalseEnd
                | Sec::Rise
                | Sec::End
                | Sec::Slam
                | Sec::Unwind
                | Sec::Cadence
        );
        let way = match next {
            Some(nx) if !own && !(s.kind == Sec::Outro && nx == Sec::End) => {
                let ways = ways(s.kind, nx);
                let fresh: Vec<(Way, u32)> = (ways.iter())
                    .filter(|w| !used.contains(w))
                    .map(|w| (*w, 1))
                    .collect();
                let way = match before.filter(|w| ways.contains(w)) {
                    Some(w) => Some(w),
                    None if fresh.is_empty() => used.iter().find(|w| ways.contains(w)).copied(),
                    None => Some(*t.pick(D::Way, k, &fresh)?),
                };
                if let Some(w) = way {
                    used.retain(|x| *x != w);
                    used.push(w);
                }
                way
            }
            _ => None,
        };
        handovers.push(next.zip(way).map(|pair| {
            let n = into.iter().filter(|x| **x == pair).count() as u32;
            into.push(pair);
            (pair.1, n)
        }));
    }
    Ok(handovers)
}

/// The song's nest, or none, dealt by a Weyl walk over the seeds (the
/// panel's deal: drawn at random, one nest clumped into five songs of
/// forty): each drawable form in about seven songs of a hundred, four
/// in ten or more with none.
pub(super) fn ornaments(t: &Draw, p: &Plan) -> (Option<Nest>, Option<usize>) {
    let walk = t.0 as f64 * 0.618_033_988_749_894_9;
    let nest: Option<Nest> = {
        let bpm = f64::from(p.bpm);
        let able: Vec<Nest> = NESTS.into_iter().filter(|n| n.act(bpm).is_some()).collect();
        let x = walk.fract();
        let each = 0.07;
        match x < (each * able.len() as f64).min(0.6) {
            true => able.get((x / each) as usize).copied(),
            false => None,
        }
    };
    // Falling fragments: a sixteen-bar section in laps of four, keeping half
    // as much each lap. The shifted walk deals them to one song in five.
    let falls = if (walk + 0.63).fract() < 0.2 {
        let mut sixteen = p
            .secs
            .iter()
            .enumerate()
            .filter(|(k, s)| {
                matches!(s.kind, Sec::Drop | Sec::Switch | Sec::Assault)
                    && k + 1 < p.secs.len()
                    && s.span.len().is_ok_and(|l| l.floor() == 16)
            })
            .map(|(k, _)| k);
        let first = sixteen.next();
        sixteen.next().or(first)
    } else {
        None
    };
    (nest, falls)
}

fn hook(t: &Draw, k: i64, kind: Sec) -> Result<Hook, Refused> {
    let keyed: Vec<(usize, u32)> = (0..HOOK_ORDERS.len()).map(|x| (x, 1)).collect();
    let order = HOOK_ORDERS
        .get(*t.pick(D::Hooks, 100 + k, &keyed)?)
        .copied()
        .unwrap_or([0, 1, 2, 3, 4, 5, 6, 7]);
    let chopped = Hook::Chopped(order);
    let ways: &[(Hook, u32)] = match kind {
        Sec::Drop => &[(chopped, 2), (Hook::Stabs, 1)],
        Sec::Switch => &[(Hook::Stabs, 2), (chopped, 1), (Hook::Out, 1)],
        Sec::Assault => &[(chopped, 1), (Hook::Stabs, 1)],
        Sec::Finale => &[(Hook::Stabs, 2), (chopped, 1)],
        _ => return Ok(Hook::Out),
    };
    Ok(*t.pick(D::Hooks, k, ways)?)
}

pub(super) struct Statement {
    pub recast: Recast,
    pub turn: Turn,
    pub devs: usize,
}

/// What the theme plays on its next statement, and the statements
/// already made, so a returning section can find a different one.
struct Statements<'a> {
    theme: &'a Theme,
    order: Vec<Recast>,
    stated: Vec<(Sec, Recast, Turn)>,
}
impl<'a> Statements<'a> {
    fn new(t: &Draw, theme: &'a Theme) -> Result<Self, Refused> {
        Ok(Self {
            theme,
            order: deal(
                t,
                D::Recast,
                0,
                [
                    Recast::Octaves,
                    Recast::Thin,
                    Recast::LoopTwo,
                    Recast::Plain,
                ],
            )?,
            stated: Vec::new(),
        })
    }

    fn next(&mut self, kind: Sec, operations: &[CellOp]) -> Statement {
        let nth = self.stated.len() + 1;
        // (Past its sixth statement a new round begins at one
        // operation: held at all four it was a tic, war 1 playing the
        // same turned theme seven times.)
        let devs = match nth {
            _ if kind == Sec::Finale => 0,
            0..=2 => 0,
            n => (n - 3) % operations.len().max(1) + 1,
        };
        let ops = operations.get(..devs).unwrap_or(&[]);
        let turn = Turn {
            fragment: ops.contains(&CellOp::Fragment),
            retrograde: ops.contains(&CellOp::Retrograde),
            ahead: if ops.contains(&CellOp::Displace) {
                4
            } else {
                0
            },
        };
        let r = if kind == Sec::Finale || ops.contains(&CellOp::Sequence) {
            Recast::Octaves
        } else {
            Recast::Plain
        };
        // (Thinned to the lead and a pad it has not, the band would go,
        // and with it the bass guitar and the line: plain instead; so
        // an octave it has not.)
        let can = |r: Recast| match r {
            Recast::Thin => self.theme.pad.is_some(),
            Recast::Octaves => self.theme.octave.is_some(),
            _ => true,
        };
        let r = if can(r) { r } else { Recast::Plain };
        // A return of a kind of section that would state the theme as
        // an earlier one of its kind did is recast: the next of the
        // song's own order of the recasts that none of its kind has
        // had (all had: as it came).
        // (Not its first two bars round and round where it is turned
        // too: a turned theme is read by its own bars.)
        let had = |r: Recast| self.stated.contains(&(kind, r, turn));
        let fits = |r: Recast| can(r) && !(r == Recast::LoopTwo && turn.turned());
        let r = match had(r) {
            true => (self.order.iter().copied())
                .find(|c| fits(*c) && !had(*c))
                .unwrap_or(r),
            false => r,
        };
        self.stated.push((kind, r, turn));
        Statement {
            recast: r,
            turn,
            devs,
        }
    }
}

/// One section as it is played this time. Its ground borrows the original
/// chop on first hearing and owns its variation on a return.
pub(super) struct Pass<'a> {
    pub kind: Sec,
    pub span: Span,
    pub round: u32,
    pub way: Option<(Way, u32)>,
    pub build: Option<Build>,
    pub deck: &'a Deck,
    pub chop: Cow<'a, Chop>,
    pub mode: KickMode,
    pub hook: Hook,
    pub singing: Option<Statement>,
    pub pedal: bool,
    pub doubled: bool,
    pub layered: bool,
    pub crushed: Option<u32>,
    pub falls: bool,
    pub nest: bool,
    pub line: BassLine,
    pub riff: Vec<RiffNote>,
    /// Number of cell operations heard on the bass riff.
    pub devs: usize,
}

impl Pass<'_> {
    pub fn hard(&self) -> bool {
        self.kind.heat().is_some()
    }

    pub fn theme_bar(&self, i: i64) -> i64 {
        match &self.singing {
            Some(st) if st.recast == Recast::LoopTwo => i.rem_euclid(2),
            Some(st) if st.turn.turned() => st.turn.bar(i),
            _ => i,
        }
    }
}

fn bass(t: &Draw, spec: &WorldSpec, k: i64, kind: Sec) -> Result<BassLine, Refused> {
    // (Witch house's 808 holds and glides: never under the break's
    // kicks, where a trap break's few left it coming and going.)
    let pair = match kind {
        Sec::Drop | Sec::Switch => Some((BassLine::Riff, spec.play.drop_bass)),
        Sec::Assault => Some((BassLine::Locked, BassLine::Riff)),
        Sec::Finale => Some((BassLine::Riff, BassLine::Locked)),
        _ => None,
    };
    Ok(match (!matches!(spec.writer, Writer::Band(_)), pair) {
        (true, _) | (_, None) => BassLine::Sub,
        (_, Some((a, b))) => *t.pick(D::BassLine, k, &[(a, 1), (b, 1)])?,
    })
}

/// The third deck leads the assault and every other switch. The finale
/// returns to the first chop, not to the last drop's reworking of it.
fn sentence<'a>(
    t: &Draw,
    b: &'a Breaks,
    kind: Sec,
    round: u32,
    heard: &mut [u32; 4],
) -> Result<(&'a Deck, Cow<'a, Chop>), Refused> {
    let [drop, assault, switch, third] = heard;
    let (deck, chop, n) = match (kind, &b.third) {
        (Sec::Assault, Some(d)) => (d, &d.chop, third),
        (Sec::Switch, Some(d)) if round % 2 == 1 => (d, &d.chop, third),
        (Sec::Drop | Sec::Finale, _) => (&b.lead, &b.lead.chop, drop),
        (Sec::Assault, _) => (&b.lead, &b.second, assault),
        (Sec::Switch, _) => (&b.other, &b.other.chop, switch),
        _ => return Ok((&b.lead, Cow::Borrowed(&b.lead.chop))),
    };
    let c = if *n == 0 {
        Cow::Borrowed(chop)
    } else {
        Cow::Owned(again(t, &deck.record, chop, *n)?)
    };
    *n += 1;
    Ok((deck, c))
}

pub(super) fn sections<'a>(
    t: &Draw,
    p: &Plan,
    spec: &WorldSpec,
    breaks: &'a Breaks,
    theme: &Theme,
    ops: &[CellOp],
    falls: Option<usize>,
) -> Result<Vec<Pass<'a>>, Refused> {
    let ways = handovers(t, p)?;
    let treatment = &spec.play;
    // The theme fights the break in one middle section, always in the
    // finale, and on the world's singing drops. Metal runs under every one.
    let hard: Vec<_> = (p.secs.iter().enumerate())
        .filter(|(_, s)| s.kind.heat().is_some())
        .map(|(k, _)| (k, 1))
        .collect();
    let later = hard.get(1..).unwrap_or_default();
    let middle = later
        .get(..later.len().saturating_sub(1))
        .unwrap_or_default();
    let drawn = (!middle.is_empty())
        .then(|| t.pick(D::Fights, 0, middle).copied())
        .transpose()?;
    let crushed_at = (treatment.crush && !later.is_empty())
        .then(|| t.pick(D::Treat, 0, later).copied())
        .transpose()?;
    let builds = deal(
        t,
        D::Builds,
        0,
        [Build::SnareRoll, Build::Halving, Build::Kicks, Build::Slam],
    )?;
    let mut builds = builds.into_iter().cycle();
    let mut statements = Statements::new(t, theme)?;
    let riff = bass_riff(t)?;
    let mut played = 0usize;
    let mut heard = [0; 4];
    let mut hard_seen = 0usize;
    let mut passes = Vec::new();
    let mut crushed_kind = None;
    for (k, (s, way)) in p.secs.iter().zip(ways).enumerate() {
        let kind = s.kind;
        let hard = kind.heat().is_some();
        hard_seen += usize::from(hard);
        let round = p.secs.iter().take(k).filter(|x| x.kind == kind).count() as u32;
        let (deck, chop) = sentence(t, breaks, kind, round, &mut heard)?;
        if Some(k) == crushed_at {
            crushed_kind = Some((kind, round));
        }
        let crushed = crushed_kind
            .filter(|(s, _)| *s == kind)
            .map(|(_, first)| round - first);
        let fight = hard
            && (!matches!(spec.writer, Writer::Band(_))
                || Some(k) == drawn
                || (treatment.sing_drops && kind == Sec::Drop)
                || kind == Sec::Finale);
        let sings = fight || matches!(kind, Sec::Mislead | Sec::Breakdown | Sec::Outro | Sec::Slam);
        let singing = sings.then(|| statements.next(kind, ops));
        let [drop, switch, assault, finale] = p.kicks;
        let mode = match kind {
            Sec::Switch => switch,
            Sec::Assault => assault,
            Sec::Finale => finale,
            _ => drop,
        };
        let at = k as i64;
        let pedal = match kind {
            Sec::Drop => 0.3,
            Sec::Switch => 0.4,
            Sec::Assault => 0.6,
            _ => 0.0,
        };
        let assault = kind == Sec::Assault;
        let line = bass(t, spec, at, kind)?;
        // The riff is heard intact twice, then a cell operation more each time.
        let devs = if line == BassLine::Riff {
            played += 1;
            played.saturating_sub(2).min(ops.len())
        } else {
            0
        };
        passes.push(Pass {
            kind,
            span: s.span,
            round,
            way,
            deck,
            chop,
            mode,
            crushed,
            singing,
            build: if kind == Sec::Build {
                builds.next()
            } else {
                None
            },
            hook: hook(t, at, kind)?,
            pedal: t.chance(D::Treat, 10 + at, pedal),
            doubled: assault && p.bpm < 190 && t.chance(D::Treat, 1000 + at, 0.5),
            layered: assault && t.chance(D::Treat, 2000 + at, 0.5),
            falls: Some(k) == falls,
            nest: hard && hard_seen.is_multiple_of(2),
            line,
            devs,
            riff: ops
                .iter()
                .take(devs)
                .fold(riff.clone(), |r, op| op.on_riff(&r)),
        });
    }
    Ok(passes)
}

/// Let the sub, pad, hook and kick read the chords of the recast bars.
pub(super) fn chords(h: &Harmony, passes: &[Pass]) -> Result<Vec<i32>, Refused> {
    let mut chords = Vec::new();
    for s in passes {
        for i in 0..s.span.len()?.floor() {
            chords.push(match s.kind {
                Sec::Cadence => h.chord(6 + i.min(1)),
                Sec::End => 0,
                _ => h.chord(s.theme_bar(i)),
            });
        }
    }
    Ok(chords)
}
