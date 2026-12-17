//! One resident town, with a temporary checkpoint twin for up to 60 steps.
//! cargo run --locked --release -p gunfight-sim --example season -- --help
//! Twelve days, copied binary (from repository root):
//! ASSETS="$PWD/games/gunfight/assets" ./season --ticks 1036800 --districts 4 --seed 1
//! RSS samples outside twin windows include allocator retention; HWM includes codec peaks.
use std::{
    env, fs,
    io::{Write, stdout},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

use glam::Vec2;
use gunfight_sim::{
    Content, World, bots, calendar, checkpoint,
    items::Place,
    map,
    needs::{self, Action, Needs},
    residents,
    run::Ending,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const USAGE: &str = "season [--ticks 600] [--districts 1|2|4] [--seed 1] [--every 86400]\n\
                    First checkpoint at min(75, ticks/2), then every N ticks (N >= 60).\n\
                    Also probe the last 60 ticks if no scheduled window overlaps.";

fn main() -> Result<()> {
    let (mut ticks, mut districts, mut seed, mut every) = (600_u64, 1_u32, 1_u32, 86400_u64);
    let mut args = env::args_os().skip(1);
    while let Some(key) = args.next() {
        if key == "--help" {
            writeln!(stdout(), "{USAGE}")?;
            return Ok(());
        }
        let arg = args.next().ok_or(USAGE)?;
        let value = arg.to_str().ok_or(USAGE)?;
        match key.to_str() {
            Some("--ticks") => ticks = value.parse()?,
            Some("--districts") => districts = value.parse()?,
            Some("--seed") => seed = value.parse()?,
            Some("--every") => every = value.parse()?,
            _ => return Err(USAGE.into()),
        }
    }
    if !matches!(districts, 1 | 2 | 4) || !(1..u64::MAX).contains(&ticks) || every < 60 {
        return Err(USAGE.into());
    }
    let assets = env::var_os("ASSETS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../games/gunfight/assets"),
        PathBuf::from,
    );
    writeln!(
        stdout(),
        "seed={seed} districts={districts} ticks={ticks} every={every}"
    )?;
    let start = Instant::now();
    let content = Content::load(&assets.join("data")).map_err(|e| e.to_string())?;
    let mut world = map::town(Arc::new(content), seed, districts)?;
    writeln!(stdout(), "setup={:?}", start.elapsed())?;
    probe(&mut world, ticks, every).map_err(|e| format!("tick {}: {e}", world.steps).into())
}

// Match the UI's ordinary requests. Leave time to stop and finish each meal.
// The later walks alternate along the road; never relocate a blocked visitor.
fn advance(
    w: &mut World,
    walk: Vec2,
    action: Option<Action>,
) -> Result<(Option<String>, Duration)> {
    let who = w.player.ok_or("no player")?;
    w.people.get_mut(who).ok_or("missing player")?.intent.walk = walk;
    let refusal = action.and_then(|a| needs::act(w, who, a).err());
    let start = Instant::now();
    w.step();
    let cost = start.elapsed();
    if !w.places_finite() {
        return Err("nonfinite person or body".into());
    }
    Ok((refusal, cost))
}

fn succeed(w: &mut World, check_vacancy: bool) -> Result<()> {
    let old = w.player.ok_or("no departing player")?;
    if w.me().is_none_or(|p| p.health.alive()) || w.settlement.lives.last() != Some(&old) {
        return Err(format!("invalid death {old:?}").into());
    }
    // As in play/session.rs::completed: release control only on a judged loss.
    w.player = None;
    let history = w.settlement.lives.clone();
    // Real play commits a vacant world before allowing another arrival.
    // Compare that path with uninterrupted succession even between probes.
    let vacancy = check_vacancy.then(|| restore(w)).transpose()?;
    map::successor(w)?;
    if let Some(mut resumed) = vacancy {
        map::successor(&mut resumed)?;
        let drift = compare(w, &resumed)?;
        writeln!(stdout(), "vacancy={} successor_drift_m={drift:e}", w.steps)?;
    }
    let new = w.player.ok_or("no successor")?;
    if w.settlement.lives.split_last() != Some((&new, history.as_slice()))
        || history.contains(&new)
        || !w.people.contains(old)
        || w.run.began != w.steps
    {
        return Err(format!("invalid succession {old:?} -> {new:?}").into());
    }
    Ok(())
}

// Walk bounded parent chains before trusting ownership, even between checkpoints.
fn audit(w: &World) -> Result<(usize, u64)> {
    let mut carried = 0;
    let mut portions = 0;
    for (id, item) in w.items.iter() {
        let mut place = item.place;
        let mut budget = w.items.len();
        while let Some(parent) = place.within() {
            budget = budget
                .checked_sub(1)
                .ok_or_else(|| format!("cycle from {id:?}"))?;
            place = w
                .items
                .get(parent)
                .ok_or_else(|| format!("{id:?} missing {parent:?}"))?
                .place;
        }
        if let Place::Worn { person, .. } | Place::Hands(person) = place {
            if !w.people.contains(person) {
                return Err(format!("{id:?} missing carrier {person:?}").into());
            }
            if Some(person) == w.player {
                carried += 1;
                portions += u64::from(item.portions(&w.content).unwrap_or_default());
            }
        }
    }
    Ok((carried, portions))
}

// Strip the intentionally transient notice, not the private activity or deficits.
fn saved(n: &Needs) -> Result<Needs> {
    Ok(bincode::deserialize(&bincode::serialize(n)?)?)
}

fn compare(a: &World, b: &World) -> Result<f32> {
    let binding = |w: &World| (w.seed, w.steps, w.player, w.run.began, w.run.ended);
    if binding(a) != binding(b) || a.settlement.lives != b.settlement.lives {
        return Err(format!(
            "binding/history {:?} {:?} vs {:?} {:?}",
            binding(a),
            a.settlement.lives,
            binding(b),
            b.settlement.lives
        )
        .into());
    }
    if !b.places_finite() || calendar::weather(a) != calendar::weather(b) {
        return Err("invalid restored positions or weather mismatch".into());
    }
    let mut max_m = 0.0_f32;
    for (id, x) in a.items.iter() {
        let y = b
            .items
            .get(id)
            .ok_or_else(|| format!("missing item {id:?}"))?;
        let stock =
            |i: &gunfight_sim::items::Item| (i.def, i.count, i.consumed, i.left, i.rounds.len());
        if stock(x) != stock(y) || x.rounds != y.rounds || x.marks != y.marks {
            return Err(format!(
                "item {id:?} stock/contents {:?} vs {:?}",
                stock(x),
                stock(y)
            )
            .into());
        }
        match (x.place, y.place) {
            (Place::Ground(p), Place::Ground(q)) => {
                let d = p.distance(q);
                if !d.is_finite() || d > 0.001 {
                    return Err(format!("ground item {id:?} drift={d}m {p:?} vs {q:?}").into());
                }
                max_m = max_m.max(d);
            }
            (p, q) if p != q => {
                return Err(format!("item {id:?} owner/place {p:?} vs {q:?}").into());
            }
            _ => {}
        }
    }
    for (id, x) in a.people.iter() {
        let y = b
            .people
            .get(id)
            .ok_or_else(|| format!("missing person {id:?}"))?;
        if x.condition() != y.condition() || x.health.hp != y.health.hp || x.look != y.look {
            return Err(format!(
                "person {id:?} condition/hp/look {:?} vs {:?}",
                (x.condition(), x.health.hp, x.look),
                (y.condition(), y.health.hp, y.look)
            )
            .into());
        }
        if x.needs != y.needs && saved(&x.needs)? != saved(&y.needs)? {
            return Err(format!("person {id:?} needs {:?} vs {:?}", x.needs, y.needs).into());
        }
        let d = x.at.distance(y.at);
        if !d.is_finite() || d > 0.001 {
            return Err(format!("person {id:?} drift={d}m {:?} vs {:?}", x.at, y.at).into());
        }
        max_m = max_m.max(d);
    }
    let counts = |w: &World| {
        (
            w.people.len(),
            w.items.len(),
            w.doors.len(),
            residents::remaining(w),
            bots::hostiles_up(w),
        )
    };
    if counts(a) != counts(b) {
        return Err(format!(
            "people/items/doors/zombies/looters {:?} vs {:?}",
            counts(a),
            counts(b)
        )
        .into());
    }
    audit(a)?; // Every parent edge and root above matched by generational ID.
    Ok(max_m)
}

fn restore(w: &World) -> Result<World> {
    let mut bytes = Vec::new();
    let start = Instant::now();
    let tick = checkpoint::capture(w).map_err(|e| format!("capture: {e}"))?;
    let capture = start.elapsed();
    let start = Instant::now();
    tick.compress(&mut bytes)
        .map_err(|e| format!("compress: {e}"))?;
    let compress = start.elapsed();
    let start = Instant::now();
    let twin = checkpoint::read(w.content.clone(), bytes.as_slice())
        .map_err(|e| format!("decode: {e}"))?;
    let decode = start.elapsed();
    let drift = compare(w, &twin).map_err(|e| format!("immediate: {e}"))?;
    writeln!(
        stdout(),
        "checkpoint={} bytes={} capture={capture:?} compress={compress:?} decode={decode:?} immediate_m={drift:e}",
        w.steps,
        bytes.len()
    )?;
    Ok(twin)
}

#[derive(Default)]
struct Interval {
    ticks: u64,
    stages: [Duration; gunfight_sim::Stage::ALL.len()],
}

impl Interval {
    fn record(&mut self, w: &World) {
        self.ticks += 1;
        for (sum, (_, spent)) in self.stages.iter_mut().zip(w.stopwatch.stages()) {
            *sum += spent;
        }
    }

    fn report(&mut self, w: &World) -> Result<()> {
        if self.ticks > 0 {
            let awake = w
                .physics
                .bodies()
                .filter(|(_, b)| b.kind() == voxphys::Kind::Dynamic && !b.asleep())
                .count();
            let mut retired = 0;
            let mut moving = 0;
            for (_, person) in w.people.iter() {
                if let Some(body) = &person.ragdoll {
                    retired += usize::from(body.frozen);
                    moving += body
                        .bodies
                        .iter()
                        .filter(|id| {
                            w.physics
                                .body(**id)
                                .is_some_and(|b| b.kind() == voxphys::Kind::Dynamic && !b.asleep())
                        })
                        .count();
                }
            }
            write!(
                stdout(),
                "interval={} awake_dynamic={} awake_parts={moving} frozen={retired} mean_us:",
                self.ticks,
                awake
            )?;
            for (stage, sum) in gunfight_sim::Stage::ALL.into_iter().zip(self.stages) {
                write!(
                    stdout(),
                    " {}={:.1}",
                    stage.name(),
                    sum.as_secs_f64() * 1e6 / self.ticks as f64
                )?;
            }
            writeln!(stdout())?;
            *self = Self::default();
        }
        Ok(())
    }
}

fn sample(w: &World, elapsed: Duration, path: f64) -> Result<()> {
    let (carried, portions) = audit(w)?;
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    let kib = |key| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .map_or("n/a", str::trim)
    };
    writeln!(
        stdout(),
        "tick={} {} temp_c={:.2} player={:?} at={:?} lives={} people={} items={} \
        zombies={} looters={} carried={carried} portions={portions} walked_m={path:.2} step_total={elapsed:?} rss={} peak={}",
        w.steps,
        calendar::describe(w),
        calendar::outside_c(w),
        w.player,
        w.me().map(|p| p.at),
        w.settlement.lives.len(),
        w.people.len(),
        w.items.len(),
        residents::remaining(w),
        bots::hostiles_up(w).0,
        kib("VmRSS:"),
        kib("VmHWM:")
    )?;
    Ok(())
}

fn probe(w: &mut World, ticks: u64, every: u64) -> Result<()> {
    let start = Instant::now();
    let mut elapsed = Duration::ZERO;
    let mut interval = Interval::default();
    let mut worst = Duration::ZERO;
    let mut path = 0.0;
    let mut next = (ticks / 2).min(75);
    let mut report = 14400;
    let mut inward = Vec2::X;
    let mut twin = None;
    let mut checkpoint_at = 0;
    let mut drift = 0.0_f32;
    sample(w, elapsed, path)?;
    for t in 0..ticks {
        if t == next || (ticks - t == 60 && next >= ticks && twin.is_none()) {
            twin = Some(restore(w)?);
            checkpoint_at = t;
            next = t.saturating_add(every);
            drift = 0.0;
        }
        let age = t.checked_sub(w.run.began).ok_or("invalid life clock")?;
        let phase = age % 43200;
        let action = match phase {
            120 => Some(Action::Drink),
            240 => Some(Action::Eat),
            480 => Some(Action::Rest),
            _ => None,
        };
        let walk = match phase {
            0..90 | 30000..32400 => inward,
            33600..36090 => -inward,
            _ => Vec2::ZERO,
        };
        let before = w.me().ok_or("missing player")?.at;
        let (refusal, cost) = advance(w, walk, action)?;
        interval.record(w);
        elapsed += cost;
        worst = worst.max(cost);
        path += f64::from(
            before
                .truncate()
                .distance(w.me().ok_or("lost player")?.at.truncate()),
        );
        if w.steps != t + 1 {
            return Err("clock skipped a tick".into());
        }
        if let Some(a) = action {
            writeln!(
                stdout(),
                "tick={t} {a:?}: {}",
                refusal.as_deref().unwrap_or("accepted")
            )?;
        }
        let matched = |e| format!("continuation from {checkpoint_at}: {e}");
        if let Some(b) = &mut twin {
            let (other, _) = advance(b, walk, action).map_err(matched)?;
            if refusal != other {
                return Err(format!("request {action:?}: {refusal:?} vs {other:?}").into());
            }
            drift = drift.max(compare(w, b).map_err(matched)?);
        }
        if let Some(Ending::Lost { death, .. }) = w.run.ended {
            writeln!(
                stdout(),
                "tick={} death={death:?} player={:?} age={}",
                w.steps,
                w.player,
                age + 1
            )?;
            succeed(w, true)?;
            let arrival = w.me().ok_or("no successor")?;
            inward = if arrival.at.x < 0.0 {
                Vec2::X
            } else {
                -Vec2::X
            };
            writeln!(
                stdout(),
                "successor={:?} life={}",
                w.player,
                w.settlement.lives.len()
            )?;
            if let Some(b) = &mut twin {
                succeed(b, false).map_err(matched)?;
                drift = drift.max(compare(w, b).map_err(matched)?);
            }
        }
        if twin.is_some() && (w.steps - checkpoint_at == 60 || w.steps == ticks) {
            twin = None;
            writeln!(
                stdout(),
                "matched={checkpoint_at}..{} max_drift_m={drift:e}",
                w.steps
            )?;
        }
        if twin.is_none() && (w.steps >= report || w.steps == ticks) {
            sample(w, elapsed, path)?;
            interval.report(w)?;
            report = report.saturating_add(14400);
        }
    }
    writeln!(
        stdout(),
        "done ticks={ticks} mean_us={:.2} worst={worst:?} wall={:?}",
        elapsed.as_secs_f64() * 1e6 / ticks as f64,
        start.elapsed()
    )?;
    Ok(())
}
