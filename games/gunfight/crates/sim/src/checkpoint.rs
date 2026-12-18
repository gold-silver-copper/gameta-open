//! Whole resident checkpoints. A session publishes the completed stream, never
//! a collection of region files from different ticks. No settling step on load.
use std::{
    io::{Read, Write},
    sync::Arc,
};

use crate::{Content, World, items::Place};
use bincode::Options;
use flate2::{Compression, Decompress, FlushDecompress, Status, write::ZlibEncoder};
use std::io::{self, BufRead, BufReader, ErrorKind};

// A normal streaming reader can return EOF after delivering the record but
// before checking the zlib trailer. Here only StreamEnd is an acceptable EOF.
struct Member<R> {
    input: BufReader<R>,
    codec: Decompress,
    ended: bool,
}

impl<R: Read> Read for Member<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() || self.ended {
            return Ok(0);
        }
        loop {
            let input = self.input.fill_buf()?;
            let before = (self.codec.total_in(), self.codec.total_out());
            let status = self.codec.decompress(input, out, FlushDecompress::None)?;
            let consumed = (self.codec.total_in() - before.0) as usize;
            let produced = (self.codec.total_out() - before.1) as usize;
            self.input.consume(consumed);
            if self.codec.total_out() > MAX_EXPANDED {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "oversized checkpoint",
                ));
            }
            if status == Status::StreamEnd {
                self.ended = true;
                if !self.input.fill_buf()?.is_empty() {
                    return Err(io::Error::new(
                        ErrorKind::InvalidData,
                        "trailing checkpoint bytes",
                    ));
                }
            }
            if self.ended || produced != 0 {
                return Ok(produced);
            }
            if consumed == 0 {
                return Err(io::Error::new(
                    ErrorKind::UnexpectedEof,
                    "incomplete checkpoint",
                ));
            }
        }
    }
}

/// Bump with any incompatible record change. Browser verification stamps
/// include this identifier as well as the enclosing file format.
pub const FORMAT_ID: &[u8; 8] = b"GFWRLD06";
const MAX_EXPANDED: u64 = 512 * 1024 * 1024;

/// A completed tick with no references to the live scene. Compression can
/// run elsewhere. Never keep a queue of these: a large town can fill one.
pub struct Capture(Vec<u8>);

struct Limited(Vec<u8>);

impl Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > (MAX_EXPANDED as usize).saturating_sub(self.0.len()) {
            return Err(io::Error::other("world exceeds checkpoint limit"));
        }
        self.0.try_reserve(bytes.len()).map_err(io::Error::other)?;
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Capture {
    pub fn compress(self, writer: impl Write) -> Result<(), String> {
        encode(writer, |out| {
            out.write_all(&self.0).map_err(|e| e.to_string())
        })
    }
}

pub fn capture(world: &World) -> Result<Capture, String> {
    let mut raw = Limited(Vec::new());
    record(world, &mut raw)?;
    Ok(Capture(raw.0))
}

/// Direct streaming for synchronous saves and callers that don't need a copy.
pub fn write(world: &World, writer: impl Write) -> Result<(), String> {
    encode(writer, |out| record(world, out))
}

fn encode<W: Write>(
    mut writer: W,
    emit: impl FnOnce(&mut ZlibEncoder<W>) -> Result<(), String>,
) -> Result<(), String> {
    writer.write_all(FORMAT_ID).map_err(|e| e.to_string())?;
    let mut zipped = ZlibEncoder::new(writer, Compression::fast());
    emit(&mut zipped)?;
    zipped.try_finish().map_err(|e| e.to_string())?;
    if zipped.total_in() > MAX_EXPANDED {
        return Err("world exceeds checkpoint limit".into());
    }
    Ok(())
}

/// Only a world about to be adopted may invalidate process-wide caches.
pub fn read(content: Arc<Content>, reader: impl Read) -> Result<World, String> {
    let mut world = decode(content, reader)?;
    world.physics.after_load()?;
    validate(&world)?;
    Ok(world)
}

/// Verify the staged data and its header without installing the decoded world.
pub fn verify(
    content: Arc<Content>,
    reader: impl Read,
    seed: u32,
    steps: u64,
    vacant: bool,
) -> Result<(), String> {
    let mut world = decode(content, reader)?;
    if world.seed != seed || world.steps != steps || world.player.is_none() != vacant {
        return Err("Checkpoint does not match world header".into());
    }
    world.physics.check_checkpoint()?;
    validate(&world)
}

// Keep the write and read orders together. The exhaustive pattern makes a new
// World field a compile error until its persistence policy has been decided.
macro_rules! record {
    ($($field:ident),+ $(,)?) => {
        fn record(world: &World, writer: impl Write) -> Result<(),String> {
            validate(world)?;
            let World { content:_, events:_, stopwatch:_, metabolism:_, debris:_, seed, steps, $($field),+ } = world;
            let mut out = std::io::BufWriter::new(writer);
            let opts = bincode::DefaultOptions::new();
            opts.serialize_into(&mut out, &(seed, steps)).map_err(|e|e.to_string())?;
            $(opts.serialize_into(&mut out, $field).map_err(|e|e.to_string())?;)+
            out.flush().map_err(|e|e.to_string())
        }

        fn decode(content:Arc<Content>,mut reader:impl Read)->Result<World,String>{
            let mut magic=[0;8];
            reader.read_exact(&mut magic).map_err(|e|e.to_string())?;
            if &magic != FORMAT_ID {return Err("unsupported checkpoint version".to_owned());}
            let mut data=BufReader::new(Member{input:BufReader::new(reader),codec:Decompress::new(true),ended:false});
            let opts = bincode::DefaultOptions::new().with_limit(MAX_EXPANDED);
            let (seed, steps) = opts.deserialize_from(&mut data).map_err(|e|e.to_string())?;
            $(let $field = opts.deserialize_from(&mut data).map_err(|e|e.to_string())?;)+
            if !data.fill_buf().map_err(|e|e.to_string())?.is_empty() || !data.get_ref().ended {
                return Err("unexpected checkpoint data".to_owned());
            }
            Ok(World { content, events:Vec::new(), stopwatch:Default::default(), metabolism:true, debris:Default::default(), seed, steps, $($field),+ })
        }
    };
}

record!(
    sky,
    settlement,
    physics,
    people,
    items,
    player,
    external_motion,
    changes,
    rounds,
    strain,
    bots,
    nav,
    doors,
    lamps,
    glass_patches,
    scorch_marks,
    rubble_marks,
    smokes,
    run,
    hands,
    gear_tier
);

fn validate(world: &World) -> Result<(), String> {
    if !world.places_finite()
        || !world.gear_tier.is_finite()
        || world.steps == u64::MAX
        || world.run.began > world.steps
        || !world.settlement.arrival.is_finite()
    {
        return Err("invalid world state".into());
    }
    if world
        .player
        .into_iter()
        .chain(world.settlement.lives.iter().copied())
        .chain(
            world
                .run
                .rooms
                .iter()
                .flat_map(|r| r.hostiles.iter().copied()),
        )
        .any(|p| !world.people.contains(p))
    {
        return Err("missing inhabitant".into());
    }
    if !world.settlement.places.is_empty() {
        let Some(&last) = world.settlement.lives.last() else {
            return Err("street has no life history".into());
        };
        let vacant = matches!(world.run.ended, Some(crate::run::Ending::Lost { .. }));
        if world.player != (!vacant).then_some(last)
            || world
                .people
                .get(last)
                .is_none_or(|p| p.health.alive() == vacant)
        {
            return Err("invalid street succession".into());
        }
        if world
            .settlement
            .places
            .iter()
            .any(|(at, _)| !at.is_finite())
            || !crate::residents::valid(world)
        {
            return Err("invalid settlement records".into());
        }
    }
    if world.people.iter().any(|(_, p)| !p.needs.valid(world)) {
        return Err("invalid activity".into());
    }
    if world
        .doors
        .iter()
        .any(|door| world.physics.body(door.body).is_none() || !door.hinge.is_finite())
    {
        return Err("invalid door".into());
    }
    if world
        .lamps
        .iter()
        .any(|l| !l.at.is_finite() || !l.half_angle.is_finite() || !l.intensity.is_finite())
    {
        return Err("invalid lamp".into());
    }
    if world.glass_patches.iter().any(|p| !p.is_finite())
        || world
            .scorch_marks
            .iter()
            .any(|(p, r)| !p.is_finite() || !r.is_finite() || *r <= 0.0)
        || world
            .rubble_marks
            .iter()
            .any(|(p, k)| !p.is_finite() || *k > 3)
        || world
            .smokes
            .iter()
            .any(|s| !s.at.is_finite() || !s.radius_m.is_finite() || s.radius_m <= 0.0)
    {
        return Err("invalid surface mark".into());
    }
    for (id, item) in world.items.iter() {
        if world.content.item(item.def).is_none()
            || !item.left.is_finite()
            || !crate::atlas::valid_marks(world, id)
            || item
                .marks
                .iter()
                .any(|m| !m.at.is_finite() || m.step > world.steps)
            || world
                .def(id)
                .and_then(|d| d.provision())
                .is_some_and(|p| item.consumed > p.portions.get())
            || item.body.is_some_and(|b| world.physics.body(b).is_none())
        {
            return Err("invalid item".into());
        }
        match item.place {
            Place::Fixture { at, half }
                if !at.is_finite() || !half.is_finite() || half.min_element() < 0.0 =>
            {
                return Err("invalid fixture".into());
            }
            Place::Ground(at) if !at.is_finite() => return Err("invalid position".into()),
            Place::Hands(person) | Place::Worn { person, .. } if !world.people.contains(person) => {
                return Err("missing carrier".into());
            }
            _ => {}
        }
        let mut place = item.place;
        let mut budget = world.items.len();
        while let Some(parent) = place.within() {
            if parent == id || budget == 0 {
                return Err("circular inventory".into());
            }
            budget -= 1;
            place = world
                .items
                .get(parent)
                .ok_or_else(|| "missing container".to_owned())?
                .place;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{map, run};

    #[test]
    fn resident_world_continues_without_replaying_or_settling() {
        let content = Arc::new(
            Content::load(
                &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../assets/data"),
            )
            .unwrap(),
        );
        let mut w = map::neighborhood(content.clone(), 19).unwrap();
        let zombies = crate::residents::remaining(&w);
        let (looters, total) = crate::bots::hostiles_up(&w);
        assert!(zombies > 0 && looters > 0 && looters == total);
        assert_eq!(w.people.len(), 1 + zombies + looters);
        assert!(crate::utilities::points(&w).is_empty());
        assert!(crate::utilities::orchard(&w).is_none());
        let connected = w.nav.reachable(w.settlement.arrival);
        for (id, person) in w.people.iter() {
            if Some(id) != w.player {
                assert_eq!(person.team, crate::body::Team::Hostile);
                assert!(connected[w.nav.index(person.at.truncate())]);
            }
        }
        for name in [crate::needs::CANNED, crate::needs::WATER, "salvage.battery"] {
            assert!(
                w.items
                    .iter()
                    .any(|(id, item)| w.def(id).unwrap().id == name
                        && matches!(item.place, Place::Ground(_))
                        && item.body.is_some())
            );
        }
        let minds = std::mem::take(&mut w.bots.minds);
        assert!(write(&w, std::io::sink()).is_err());
        w.bots.minds = minds;
        let who = w.player.take();
        assert!(write(&w, std::io::sink()).is_err());
        w.player = who;
        let residents = std::mem::take(&mut w.settlement.residents);
        assert!(write(&w, std::io::sink()).is_err());
        w.settlement.residents = residents;
        let nearest = |world: &World| {
            world
                .people
                .iter()
                .filter(|(id, _)| crate::residents::former(&world.settlement.residents, *id))
                .map(|(_, p)| p.at.truncate().distance(world.settlement.arrival))
                .min_by(f32::total_cmp)
                .unwrap()
        };
        let before = nearest(&w);
        for _ in 0..80 {
            w.step();
        }
        assert!(w.run.ended.is_none());
        assert_eq!(run::line(&w).rooms, 0);
        assert!(
            nearest(&w) < before,
            "the outbreak should reach an idle player"
        );
        let mut bytes = Vec::new();
        write(&w, &mut bytes).unwrap();
        assert!(read(content.clone(), &bytes[..bytes.len() / 2]).is_err());
        assert!(read(content.clone(), &bytes[..bytes.len() - 1]).is_err());
        bytes.push(1);
        assert!(read(content.clone(), &bytes[..]).is_err());
        bytes.pop();
        let mut loaded = read(content, &bytes[..]).unwrap();
        assert_eq!(w.steps, loaded.steps);
        assert_eq!(w.player, loaded.player);
        assert_eq!(
            crate::residents::remaining(&w),
            crate::residents::remaining(&loaded)
        );
        assert_eq!(
            crate::bots::hostiles_up(&w),
            crate::bots::hostiles_up(&loaded)
        );
        assert_eq!(w.doors.len(), loaded.doors.len());
        assert!(loaded.events.is_empty());
        for a in [&mut w, &mut loaded] {
            a.people.get_mut(a.player.unwrap()).unwrap().intent.walk = glam::Vec2::X;
            for _ in 0..120 {
                a.step();
            }
        }
        assert!(loaded.run.ended.is_none());
        assert!(w.me().unwrap().at.distance(loaded.me().unwrap().at) < 0.01);
        assert_eq!(w.items.len(), loaded.items.len());
        for (id, item) in w.items.iter() {
            assert_eq!(loaded.items.get(id).unwrap().place, item.place);
        }
    }
}
