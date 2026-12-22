//! Shape a norm or an archetype to fit the song, then put it on the clock.

use super::{
    ARCHETYPES, D, Draw, Ending, Harmony, Key, KickMode, MORE, Opening, Plan, Q, Refused, Rewrite,
    Sec, Tease, World, sections,
};

/// A form's rows: each section and its bars.
type Rows = Vec<(Sec, i64)>;

/// Where a section goes in before the finale (before a false end that
/// leads into it).
fn before_finale(rows: &[(Sec, i64)]) -> usize {
    let at = (rows.iter())
        .rposition(|r| r.0 == Sec::Finale)
        .unwrap_or(rows.len());
    match at.checked_sub(1).and_then(|k| rows.get(k)) {
        Some((Sec::FalseEnd, _)) => at - 1,
        _ => at,
    }
}

/// Where a section goes in before the finale and all that sets it up: a
/// false end, a build, a slam, a tease, a rise and its hole stay next to
/// what they lead into.
fn before_the_way_in(rows: &[(Sec, i64)]) -> usize {
    let mut at = before_finale(rows);
    let leads = |s: Sec| {
        matches!(
            s,
            Sec::Build | Sec::Slam | Sec::Tease | Sec::Rise | Sec::Hole | Sec::FalseEnd
        )
    };
    while at > 0
        && at
            .checked_sub(1)
            .and_then(|k| rows.get(k))
            .is_some_and(|r| leads(r.0))
    {
        at -= 1;
    }
    at
}

/// A draw of the form's at `k`, in `world`: the world is in every draw of
/// the form, so one seed is not one form in every world.
fn here(world: World, k: i64) -> i64 {
    world.key() as i64 * 4096 + k
}

/// Each section's bars drawn, as records' are: a tease of 4, 8 or 12, a
/// build of 2, 4 or 8, a hard section of 8, 12, 16 or 24 (a third time
/// round, of 8 or 12), a breakdown of 4 to 16, a finale of 12 to 24; and
/// where the world is the kind to (its odd bars), a hard section a bar or
/// a few short or over, so what follows comes early or late. A section's
/// nominal length says which of its ranges it draws from.
///
/// The rows draw at `from` on: a cycle put in later draws at places of its
/// own, whatever the song already holds.
fn vary(t: &Draw, world: World, rows: &mut [(Sec, i64)], from: i64) -> Result<(), Refused> {
    let hard = |s: Sec| s.heat().is_some();
    let mut seen: Vec<Sec> = Vec::new();
    for (k, row) in (from..).zip(rows.iter_mut()) {
        seen.push(row.0);
        let nth = seen.iter().filter(|s| **s == row.0).count();
        let odd = *t.pick(D::Odd, here(world, k), world.spec().odd)?;
        let among: &[(i64, u32)] = match (row.0, row.1) {
            (Sec::Finale, 16..) => &[(12, 1), (16, 3), (20, 1), (24, 2)],
            (Sec::Finale, _) => &[(8, 2), (12, 1)],
            (s, 24..) if hard(s) => &[(12, 1), (16, 2), (24, 2)],
            (s, 16..) if hard(s) && nth >= 3 => &[(8, 2), (12, 1)],
            (s, 16..) if hard(s) => &[(8, 1), (12, 2), (16, 3), (24, 1)],
            (s, _) if hard(s) => &[(4, 1), (8, 3), (12, 1)],
            (Sec::Tease, _) => &[(4, 1), (8, 2), (12, 1)],
            (Sec::Build, _) => &[(2, 1), (4, 2), (8, 1)],
            (Sec::Breakdown, 16..) => &[(8, 1), (12, 1), (16, 2)],
            (Sec::Breakdown, _) => &[(4, 1), (8, 3), (12, 1)],
            (Sec::Mislead, 16..) => &[(8, 1), (12, 1), (16, 2)],
            (Sec::Mislead, _) => &[(8, 2), (12, 1)],
            (Sec::BassFirst | Sec::HookFirst, _) => &[(4, 1), (8, 2)],
            (Sec::Rise, _) => &[(2, 1), (4, 2)],
            (Sec::Outro, 16..) => &[(8, 1), (16, 1)],
            (Sec::FalseEnd, _) => &[(1, 1), (2, 1)],
            _ => continue,
        };
        let bars = *t.pick(D::Bars, here(world, k), among)?;
        row.1 = match row.0 {
            s if hard(s) && bars >= 12 => bars - odd,
            s if hard(s) => bars + odd,
            _ => bars,
        };
    }
    // Each section as the world plays it: metal's build is a slam, witch
    // house's assault its half time.
    let rewrite = world.spec().play.rewrite;
    for row in rows {
        *row = match (rewrite, row.0) {
            (Rewrite::SlamBuilds, Sec::Build) => (Sec::Slam, row.1.min(4)),
            (Rewrite::HalfAssaults, Sec::Assault) => (Sec::Half, 8),
            _ => *row,
        };
    }
    Ok(())
}

fn total(rows: &[(Sec, i64)]) -> i64 {
    rows.iter().map(|row| row.1).sum()
}

/// Halve the last long section before the finale until the form fits.
fn trim(rows: &mut [(Sec, i64)], limit: i64, long: i64) {
    while total(rows) > limit {
        let Some(row) = rows
            .iter_mut()
            .skip(1)
            .rfind(|(s, n)| *n >= long && *s != Sec::Finale)
        else {
            break;
        };
        row.1 /= 2;
    }
}

fn head(opening: Opening) -> Rows {
    match opening {
        Opening::Mislead => vec![(Sec::Mislead, 8), (Sec::Tease, 8)],
        Opening::Cold => vec![(Sec::Pickup, 1)],
        Opening::Rise => vec![(Sec::Rise, 4), (Sec::Hole, 1)],
        Opening::BassFirst => vec![(Sec::BassFirst, 8)],
        Opening::HookFirst => vec![(Sec::HookFirst, 8)],
    }
}

fn prune(rows: Rows) -> Rows {
    let hard = |s: Sec| s.heat().is_some();
    // What is left out: a build that leads nowhere hard, more than two
    // builds, more than two teases or three breakdowns, a rise with no
    // hole after it or a hole with no rise before, a section after one of
    // its own kind (but a mislead), and the archetype's outro (the ending
    // decides what follows the finale).
    let mut kept: Vec<(Sec, i64)> = Vec::new();
    let (mut builds, mut teases, mut breakdowns) = (0, 0, 0);
    let after: Vec<Option<Sec>> = (1..=rows.len()).map(|k| rows.get(k).map(|r| r.0)).collect();
    for (row, next) in rows.into_iter().zip(after) {
        let over = match row.0 {
            Sec::Build => {
                builds += 1;
                builds > 2 || !next.is_some_and(hard)
            }
            Sec::Tease => {
                teases += 1;
                teases > 2
            }
            Sec::Breakdown => {
                breakdowns += 1;
                breakdowns > 3
            }
            Sec::Rise => next != Some(Sec::Hole),
            Sec::Hole => kept.last().map(|r| r.0) != Some(Sec::Rise),
            Sec::Outro => true,
            _ => false,
        };
        let twice = kept.last().map(|r| r.0) == Some(row.0) && row.0 != Sec::Mislead;
        if !(over || twice) {
            kept.push(row);
        }
    }
    // A song with no build is given one before the first hard section
    // after a breakdown.
    let quiet_then_hard = |w: &[(Sec, i64)]| matches!(w, [(Sec::Breakdown, _), (s, _)] if hard(*s));
    if builds == 0
        && let Some(k) = kept.windows(2).position(quiet_then_hard)
    {
        kept.insert(k + 1, (Sec::Build, 4));
    }

    kept
}

fn ending(t: &Draw, kept: &mut Rows) -> Result<Option<u32>, Refused> {
    // After the finale.
    let mut cut = None;
    let endings = [
        (Ending::Hit, 2),
        (Ending::Cut, 1),
        (Ending::Loop, 1),
        (Ending::Cadence, 1),
    ];
    match *t.pick(D::Ending, 0, &endings)? {
        Ending::Hit if t.chance(D::Ending, 1, 0.4) => {
            let outro = *t.pick(D::Ending, 2, &[(2i64, 1), (4, 1)])?;
            kept.extend([(Sec::Outro, outro), (Sec::End, 2)]);
        }
        Ending::Hit => kept.push((Sec::End, 2)),
        // (A dead stop on an off sixteenth of the finale's last bar.)
        Ending::Cut => cut = Some(*t.pick(D::Ending, 3, &[(11u32, 1), (14, 1)])?),
        Ending::Loop => kept.push((Sec::Unwind, 4)),
        Ending::Cadence => kept.push((Sec::Cadence, 2)),
    }

    Ok(cut)
}

/// A cycle the song has not had while any remain, starting at the draw.
fn more(
    t: &Draw,
    world: World,
    j: i64,
    had: &mut Vec<usize>,
) -> Result<&'static [(Sec, i64)], Refused> {
    let keyed: Vec<_> = (0..MORE.len()).map(|k| (k, 1)).collect();
    let drawn = *t.pick(D::More, here(world, j), &keyed)?;
    let k = (0..MORE.len())
        .map(|step| (drawn + step) % MORE.len())
        .find(|k| !had.contains(k))
        .unwrap_or(drawn);
    had.push(k);
    Ok(MORE.get(k).copied().unwrap_or(&[]))
}

/// The song's form: its name and its rows. One of the archetypes fitted
/// to a length (`breakcore-a/src/form.rs` `rows`, with its numbers) and
/// played as the world plays its sections; or the world's own norm. Every
/// draw is the world's own ([`here`]); every section's bars are drawn
/// ([`vary`]); a song too short is given more before its finale
/// ([`MORE`]), never a longer finale.
fn form(t: &Draw, world: World, bpm: u32) -> Result<(&'static str, Rows, Option<u32>), Refused> {
    let bars_of = |seconds: f64| (seconds * f64::from(bpm) / 240.0) as i64;
    let hard = |s: Sec| s.heat().is_some();
    let opening = *t.pick(D::Opening, 0, world.spec().openings)?;
    let mut had = Vec::new();
    let mut forms: Vec<(usize, u32)> = (0..ARCHETYPES.len()).map(|k| (k, 1)).collect();
    forms.push((ARCHETYPES.len(), 2));
    let drawn = *t.pick(D::Form, here(world, 0), &forms)?;

    let archetype = ARCHETYPES.get(drawn).copied();
    let (name, mut kept) = if let Some((name, table)) = archetype {
        let mut rows: Vec<(Sec, i64)> = table.to_vec();
        // (Its length drawn from 165 to 235 s: the old app's reached 285, the
        // song law's ceiling is 245.)
        let want = bars_of(t.range(D::Length, here(world, 0), 165.0, 235.0));
        for j in 0..6 {
            if total(&rows) + 20 >= want {
                break;
            }
            let at = before_finale(&rows);
            rows.splice(at..at, more(t, world, j, &mut had)?.iter().copied());
        }
        trim(&mut rows, want + 24, 16);
        let mut kept = prune(rows);
        // Lengths: each section's bars drawn; then each section as the world
        // plays it, so what follows fits the song it is.
        vary(t, world, &mut kept, 0)?;
        (name, kept)
    } else {
        // The world's own norm, after its opening. What the song is short
        // of goes in before its finale and what leads into it, as other
        // things (now and then one more than it needs); a section that
        // would follow one of its own kind is left out.
        let mut rows = head(opening);
        rows.extend(world.spec().norm.iter().copied());
        vary(t, world, &mut rows, 0)?;

        let extra = i64::from(t.chance(D::Finale, here(world, 0), 0.3));
        let mut put = 0;
        for j in 0..8 {
            let enough = total(&rows) > bars_of(156.0);
            if enough && put >= extra {
                break;
            }
            let at = before_the_way_in(&rows);
            let before = at.checked_sub(1).and_then(|k| rows.get(k)).map(|r| r.0);
            let after = rows.get(at).map(|r| r.0);
            let mut cycle: Vec<(Sec, i64)> = more(t, world, j, &mut had)?.to_vec();
            if cycle.first().map(|r| r.0) == before {
                cycle.remove(0);
            }
            if cycle.last().map(|r| r.0) == after {
                cycle.pop();
            }
            // (A build left last would lead nowhere hard.)
            while cycle.last().is_some_and(|r| r.0 == Sec::Build) && !after.is_some_and(hard) {
                cycle.pop();
            }
            vary(t, world, &mut cycle, 64 * (j + 1))?;

            // (One that would take the song past three and three quarter
            // minutes is passed over: the next may be shorter.)
            if total(&rows) + total(&cycle) + 10 > bars_of(225.0) {
                continue;
            }
            put += i64::from(enough);
            rows.splice(at..at, cycle);
        }
        (world.spec().norm_name, rows)
    };
    let norm = archetype.is_none();
    // Cut too short, it is given more before its finale (a hard section
    // where a cycle would leave it over); too long for the song law (245
    // s), its long sections are halved.
    while total(&kept) + 1 < bars_of(152.0) {
        let at = if norm {
            before_the_way_in(&kept)
        } else {
            before_finale(&kept)
        };
        let before = at.checked_sub(1).and_then(|k| kept.get(k)).map(|r| r.0);
        let s = if before == Some(Sec::Switch) {
            Sec::Drop
        } else {
            Sec::Switch
        };
        let bars = if norm {
            8
        } else {
            *t.pick(
                D::Bars,
                here(world, 1000 + kept.len() as i64),
                &[(8i64, 1), (12, 2), (16, 1)],
            )?
        };
        kept.insert(at, (s, bars));
    }

    trim(&mut kept, bars_of(238.0) - 4, if norm { 12 } else { 16 });
    if norm {
        return Ok((name, kept, None));
    }
    // How it opens: an archetype that opens quietly opens as the world
    // does; one that opens hard is counted in by a pickup.
    match kept.first().map(|r| r.0) {
        Some(Sec::Mislead) if opening != Opening::Mislead => {
            kept.splice(0..1, head(opening));
        }
        Some(s) if hard(s) => kept.insert(0, (Sec::Pickup, 1)),
        _ => {}
    }
    let cut = ending(t, &mut kept)?;
    Ok((name, kept, cut))
}

pub(super) fn plan(t: &Draw, h: &Harmony, world: World) -> Result<Plan, Refused> {
    let (lo, hi) = world.spec().tempo;
    let bpm = (lo + (t.unit(D::Tempo, 0) * f64::from(hi - lo + 1)).floor() as u32).min(hi);
    let tease = *t.pick(D::Tease, 0, &[(Tease::Filtered, 1), (Tease::Half, 1)])?;
    let (form_name, rows, cut) = form(t, world, bpm)?;
    // (No hard section runs past 24 bars as one: a longer one is two, the
    // second a return of the first, which comes back changed.)
    let mut rows: Rows = (rows.into_iter())
        .flat_map(|(s, b)| match s.heat().is_some() && b > 24 {
            true => vec![(s, 16), (s, b - 16)],
            false => vec![(s, b)],
        })
        .collect();
    // A breath before 80 seconds: where no quiet section starts between bar
    // 16 and then, an eight-bar breakdown follows the first hard section
    // that runs past bar 16 (his songs breathe by a minute and a half; one
    // of ours ran 82 s hard).
    let by = (80.0 * f64::from(bpm) / 240.0) as i64;
    let mut at = 0;
    let mut breathes = false;
    let mut after = None;
    for (k, (s, b)) in rows.iter().enumerate() {
        if (16..by).contains(&at) && s.heat().is_none() && *s != Sec::Pickup {
            breathes = true;
        }
        if after.is_none() && s.heat().is_some() && at + b > 16 && at < by {
            after = Some(k + 1);
        }
        at += b;
    }
    if let (false, Some(k)) = (breathes, after) {
        rows.insert(k.min(rows.len()), (Sec::Breakdown, 8));
    }
    let plan: Vec<(Sec, Q)> = rows.iter().map(|(s, b)| (*s, Q::bars(*b))).collect();
    let secs = sections(&plan)?;
    let mut chords = Vec::new();
    for s in &secs {
        for i in 0..s.len()?.floor() {
            chords.push(h.chord(i));
        }
    }
    let modes = [
        (KickMode::Four, 1),
        (KickMode::Gallop, 1),
        (KickMode::Layer, 1),
    ];
    let machine = [
        (KickMode::Four, 2),
        (KickMode::Gallop, 1),
        (KickMode::Layer, 1),
    ];
    let kicks = [
        *t.pick(D::KickMode, 0, &modes)?,
        *t.pick(D::KickMode, 1, &machine)?,
        *t.pick(D::KickMode, 2, &modes)?,
        // (The finale hits hardest: never the sparse layered kick.)
        *t.pick(
            D::KickMode,
            3,
            &[(KickMode::Four, 2), (KickMode::Gallop, 1)],
        )?,
    ];
    let kick = *t.pick(D::KickSound, 0, world.spec().kicks)?;
    Ok(Plan {
        bpm,
        form: form_name,
        cut,
        key: h.key,
        tease,
        secs,
        chords,
        kick,
        kicks,
    })
}
