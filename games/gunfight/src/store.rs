//! One manifest and its checkpoint share a file and a checksum. Only the atomic
//! rename to `.current` publishes a save. `.previous` normally links the last
//! good current file. A death needs an independent, also vacant recovery copy.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use gunfight_sim::{Content, World, checkpoint};
use serde::{Deserialize, Serialize};

use crate::title::Entry;

const MAX_FILE: usize = 128 * 1024 * 1024;
const MAX_HEADER: usize = 4096;
const FORMAT: u32 = 2;

// A recovered session must not be interchangeable with one that loaded the
// same bytes as current before another writer committed a newer generation.
#[derive(Clone)]
pub struct Token {
    id: String,
    checksum: u64,
    recovered: bool,
}

type SaveResult = Result<(), String>;

/// One in-flight write, plus one bit requesting a fresh capture when it
/// finishes. A queued request owns no snapshot and cannot go stale.
#[derive(Default)]
pub(super) struct Autosave {
    job: Option<std::thread::JoinHandle<(Token, SaveResult)>>,
    requested: bool,
}

impl Autosave {
    pub fn request(&mut self) {
        self.requested = true;
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    // Called at a completed tick. Recovered saves also have to validate the
    // fallback in `latest`, which restores cache state between worlds. Keep
    // that one-off repair on the game thread.
    pub fn start(&mut self, token: &mut Token, world: &World) -> Result<bool, String> {
        if !self.requested || self.busy() {
            return Ok(false);
        }
        self.requested = false;
        if token.recovered {
            save(token, world)?;
            return Ok(true);
        }
        self.launch(token.clone(), world, Store::open)?;
        Ok(false)
    }

    fn launch(
        &mut self,
        mut token: Token,
        world: &World,
        open: impl FnOnce() -> Result<Store, String> + Send + 'static,
    ) -> SaveResult {
        let raw = checkpoint::capture(world)?;
        let tick = Tick::new(world, Body::Frozen(raw));
        self.job = Some(
            std::thread::Builder::new()
                .name("world-save".into())
                .spawn(move || {
                    let result = open().and_then(|s| s.save_tick(&mut token, tick));
                    (token, result)
                })
                .map_err(disk)?,
        );
        Ok(())
    }

    pub fn finished(&self) -> bool {
        self.job
            .as_ref()
            .is_some_and(std::thread::JoinHandle::is_finished)
    }

    pub fn join(&mut self, token: &mut Token) -> SaveResult {
        if let Some(job) = self.job.take() {
            let (updated, result) = job.join().map_err(|_| "Checkpoint worker stopped")?;
            // A late sync error can occur after the rename. Even on that
            // path the next retry must use our own new generation token.
            *token = updated;
            result?;
        }
        Ok(())
    }

    pub fn flush(&mut self, token: &mut Token, world: &World) -> SaveResult {
        self.requested = false;
        // A manual/terminal checkpoint supersedes the older request. Retry
        // failures from the current world; the same stale-token guard applies.
        if let Err(reason) = self.join(token) {
            eprintln!("autosave: {reason}");
        }
        save(token, world)
    }
}

impl Drop for Autosave {
    fn drop(&mut self) {
        // Exceptional window teardown must not detach a publisher.
        if let Some(job) = self.job.take() {
            let _ = job.join();
        }
    }
}

pub fn list(content: &Arc<Content>) -> Result<Vec<Entry>, String> {
    Store::open()?.list(content)
}

pub fn create(name: String, world: &World) -> Result<Token, String> {
    Store::open()?.create(name, world)
}

pub fn save(token: &mut Token, world: &World) -> Result<(), String> {
    Store::open()?.save(token, world)
}

pub fn load(id: &str, content: Arc<Content>) -> Result<(World, Token, Option<String>), String> {
    Store::open()?.load(id, content)
}

pub fn delete(id: &str) -> Result<(), String> {
    Store::open()?.delete(id)
}

fn disk(error: io::Error) -> String {
    format!("World storage: {error}")
}

fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn absent(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(false),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(e) => Err(disk(e)),
    }
}

fn remove(path: &Path) -> Result<(), String> {
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result.map_err(disk),
    }
}

// Reclaim partial writes promptly (in particular on a full disk). Fixed
// staging names are also reclaimed before reuse after process interruption.
struct Pending(PathBuf);

impl Drop for Pending {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[derive(Serialize, Deserialize)]
struct Header {
    format: u32,
    revision: u64,
    // Distinguish a newly published copy from an identical earlier save.
    generation: u64,
    id: String,
    name: String,
    seed: u32,
    steps: u64,
    vacant: bool,
}

impl Header {
    fn matches(&self, world: &World) -> bool {
        self.seed == world.seed
            && self.steps == world.steps
            && self.vacant == world.player.is_none()
    }
}

// FNV-1a for accidental damage, not authentication. Keep the algorithm stable
// rather than using the standard library's unspecified collection hash.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
    })
}

struct Buffer(Vec<u8>);

impl Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > MAX_FILE.saturating_sub(self.0.len()) {
            return Err(io::Error::other("World checkpoint too large"));
        }
        self.0.try_reserve(bytes.len()).map_err(io::Error::other)?;
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// One publication path for explicit saves (stream the world directly) and
// autosaves (only an owned record of the tick may leave the game thread).
struct Tick<'a> {
    seed: u32,
    steps: u64,
    vacant: bool,
    content: Arc<Content>,
    body: Body<'a>,
}

enum Body<'a> {
    Live(&'a World),
    Frozen(checkpoint::Capture),
}

impl<'a> Tick<'a> {
    fn new(world: &World, body: Body<'a>) -> Self {
        Self {
            seed: world.seed,
            steps: world.steps,
            vacant: world.player.is_none(),
            content: Arc::clone(&world.content),
            body,
        }
    }

    fn live(world: &'a World) -> Self {
        Self::new(world, Body::Live(world))
    }
}

fn encode(header: &Header, body: Body<'_>) -> Result<(Vec<u8>, usize), String> {
    let line = ron::to_string(header).map_err(|e| e.to_string())?;
    if line.len() > MAX_HEADER || line.contains('\n') {
        return Err("World label too long or invalid".into());
    }
    let mut bytes = Buffer(line.into_bytes());
    bytes.0.push(b'\n');
    let payload = bytes.0.len();
    match body {
        Body::Live(world) => checkpoint::write(world, &mut bytes)?,
        Body::Frozen(raw) => raw.compress(&mut bytes)?,
    }
    let sum = checksum(&bytes.0);
    bytes.write_all(&sum.to_le_bytes()).map_err(disk)?;
    Ok((bytes.0, payload))
}

/// One atomic journey slot, separate from the persistent worlds browser.
/// The itinerary and every visited floor belong to the same instant.
pub(super) fn save_road<'a>(header: &impl Serialize, worlds: impl Iterator<Item = &'a World>) -> Result<(), String> {
    let bytes = pack_road(header, worlds)?;
    publish_road(&Store::open()?, &bytes)
}

fn publish_road(store: &Store, bytes: &[u8]) -> Result<(), String> {
    let temp = store.root.join("road.pending");
    // The store lock excludes a live writer. An interrupted save must
    // never prevent replacing the last complete slot.
    remove(&temp)?;
    let mut file = File::create_new(&temp).map_err(disk)?;
    let pending = Pending(temp);
    file.write_all(bytes).and_then(|_| file.sync_all()).map_err(disk)?;
    drop(file);
    fs::rename(&pending.0, store.root.join("road.save")).map_err(disk)?;
    store.directory.sync_all().map_err(disk)
}

pub(super) fn load_road() -> Result<Vec<u8>, String> {
    read_road(&Store::open()?)
}

fn read_road(store: &Store) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    File::open(store.root.join("road.save")).map_err(disk)?
        .take(MAX_FILE as u64 + 1).read_to_end(&mut bytes).map_err(disk)?;
    Ok(bytes)
}

pub(super) fn pack_road<'a>(header: &impl Serialize, worlds: impl Iterator<Item = &'a World>) -> Result<Vec<u8>, String> {
    let line = ron::to_string(&(FORMAT, crate::data_revision(), header)).map_err(|e| e.to_string())?;
    let mut bytes = Buffer(line.into_bytes());
    bytes.write_all(b"\n").map_err(disk)?;
    for world in worlds {
        let offset = bytes.0.len();
        bytes.write_all(&[0; 8]).map_err(disk)?;
        checkpoint::write(world, &mut bytes)?;
        let len = (bytes.0.len() - offset - 8) as u64;
        bytes.0.get_mut(offset..offset + 8).ok_or("Missing length")?.copy_from_slice(&len.to_le_bytes());
    }
    let sum = checksum(&bytes.0);
    bytes.write_all(&sum.to_le_bytes()).map_err(disk)?;
    Ok(bytes.0)
}

pub(super) fn unpack_road<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<(T, &[u8]), String> {
    let (body, sum) = bytes.split_last_chunk::<8>().ok_or("Truncated journey")?;
    if bytes.len() > MAX_FILE || checksum(body) != u64::from_le_bytes(*sum) {
        return Err("Damaged journey".into());
    }
    let end = body.iter().position(|b| *b == b'\n').ok_or("Missing journey header")?;
    let (line, rest) = body.split_at(end);
    let (format, revision, header): (u32, u64, T) = ron::de::from_bytes(line).map_err(|e| e.to_string())?;
    if format != FORMAT || revision != crate::data_revision() {
        return Err("Journey requires another version".into());
    }
    Ok((header, rest.get(1..).ok_or("Missing journey")?))
}

pub(super) fn floor(content: &Arc<Content>, bytes: &mut &[u8]) -> Result<World, String> {
    let (size, tail) = bytes.split_first_chunk::<8>().ok_or("Missing storey")?;
    let size = usize::try_from(u64::from_le_bytes(*size)).map_err(|e| e.to_string())?;
    let (body, rest) = tail.split_at_checked(size).ok_or("Truncated storey")?;
    *bytes = rest;
    let mut world = checkpoint::read(content.clone(), body)?;
    world.metabolism = false;
    Ok(world)
}

struct Generation {
    header: Header,
    bytes: Vec<u8>,
    payload: usize,
    checksum: u64,
    file: File,
}

impl Generation {
    // None means absent or failed integrity. An I/O failure or a sound but
    // unsupported envelope must NOT silently roll the timeline back.
    fn read(path: &Path, id: &str) -> Result<Option<Self>, String> {
        let metadata = match fs::symlink_metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            result => result.map_err(disk)?,
        };
        if !metadata.is_file() {
            return Err("Not a regular world file".into());
        }
        if metadata.len() > MAX_FILE as u64 {
            return Ok(None);
        }
        let mut file = File::open(path).map_err(disk)?;
        let mut bytes = Vec::new();
        let size = metadata.len() as usize;
        bytes.try_reserve_exact(size).map_err(|e| e.to_string())?;
        bytes.resize(size, 0);
        file.read_exact(&mut bytes).map_err(disk)?;
        if file.read(&mut [0]).map_err(disk)? != 0 {
            return Err("Checkpoint changed during read".into());
        }
        let Some((body, sum)) = bytes.split_last_chunk::<8>() else {
            return Ok(None);
        };
        let expected = u64::from_le_bytes(*sum);
        if checksum(body) != expected {
            return Ok(None);
        }
        let end = body
            .iter()
            .take(MAX_HEADER + 1)
            .position(|b| *b == b'\n')
            .ok_or("Unsupported world header")?;
        let header: Header = ron::de::from_bytes(body.get(..end).ok_or("Invalid world header")?)
            .map_err(|e| format!("Unsupported world header: {e}"))?;
        if header.format != FORMAT || header.revision != crate::data_revision() {
            return Err("World requires a different game or content version".into());
        }
        if header.id != id {
            return Err("World identity mismatch".into());
        }
        Ok(Some(Self {
            header,
            bytes,
            payload: end + 1,
            checksum: expected,
            file,
        }))
    }

    fn payload(&self) -> Result<&[u8], String> {
        self.bytes
            .get(self.payload..self.bytes.len().saturating_sub(8))
            .ok_or_else(|| "Invalid world checkpoint".into())
    }

    fn decode(&self, content: Arc<Content>) -> Result<World, String> {
        let world = checkpoint::read(content, self.payload()?)?;
        if !self.header.matches(&world) {
            return Err("Checkpoint does not match world header".into());
        }
        Ok(world)
    }
}

// Disposable browser-only proof that exactly this current generation decoded
// under this build, format and content. Loading, saving and recovery never
// consult it. A missing, stale or damaged proof only costs one decode.
fn stamp(generation: &Generation) -> String {
    format!(
        "{} {FORMAT} {:016x} {:016x} {:016x} {}\n",
        env!("CARGO_PKG_VERSION"),
        u64::from_le_bytes(*checkpoint::FORMAT_ID),
        crate::data_revision(),
        generation.checksum,
        generation.bytes.len()
    )
}

struct Store {
    root: PathBuf,
    directory: File,
}

impl Store {
    fn open() -> Result<Self, String> {
        let base = window::data_dir("gunfight").ok_or("World storage unavailable")?;
        Self::at(&base)
    }

    fn at(base: &Path) -> Result<Self, String> {
        let root = base.join("worlds");
        match fs::create_dir(&root) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            result => result.map_err(disk)?,
        }
        if !fs::symlink_metadata(&root).map_err(disk)?.is_dir() {
            return Err("Invalid worlds directory".into());
        }
        let directory = File::open(&root).map_err(disk)?;
        directory.try_lock().map_err(|_| "World storage busy")?;
        File::open(base).and_then(|f| f.sync_all()).map_err(disk)?;
        Ok(Self { root, directory })
    }

    fn paths(&self, id: &str) -> Result<[PathBuf; 2], String> {
        if !valid_id(id) {
            return Err("Invalid world ID".into());
        }
        Ok(["current", "previous"].map(|suffix| self.root.join(format!("{id}.{suffix}"))))
    }

    fn latest(
        &self,
        id: &str,
        content: &Arc<Content>,
    ) -> Result<(Generation, World, bool), String> {
        let [current, previous] = self.paths(id)?;
        if let Some(generation) = Generation::read(&current, id)? {
            match generation.decode(Arc::clone(content)) {
                Ok(world) => return Ok((generation, world, false)),
                // The checkpoint codec reports version errors as strings.
                Err(e) if e == "unsupported checkpoint version" => return Err(e),
                Err(_) => {}
            }
        }
        let previous = Generation::read(&previous, id)?.ok_or("No intact world checkpoint")?;
        let world = previous.decode(Arc::clone(content))?;
        Ok((previous, world, true))
    }

    fn verified(&self, id: &str) -> PathBuf {
        self.root.join(format!("{id}.verified"))
    }

    // Best effort: a failure here must never fail a save or a listing.
    fn remember(&self, generation: &Generation) {
        let stage = Pending(self.root.join("verified.part"));
        let _ = fs::remove_file(&stage.0);
        let _ = File::create_new(&stage.0)
            .and_then(|mut file| file.write_all(stamp(generation).as_bytes()))
            .and_then(|()| fs::rename(&stage.0, self.verified(&generation.header.id)));
    }

    // The envelope, version, identity and whole checksum are still rechecked
    // by `Generation::read`. Any error or mismatch defers to `latest`.
    fn fresh(&self, id: &str) -> Option<Generation> {
        let [current, _] = self.paths(id).ok()?;
        let generation = Generation::read(&current, id).ok()??;
        let path = self.verified(id);
        if !fs::symlink_metadata(&path).ok()?.is_file() {
            return None;
        }
        let mut proof = Vec::new();
        File::open(path)
            .ok()?
            .take(256)
            .read_to_end(&mut proof)
            .ok()?;
        (proof == stamp(&generation).as_bytes()).then_some(generation)
    }

    fn list(&self, content: &Arc<Content>) -> Result<Vec<Entry>, String> {
        let mut ids = BTreeSet::new();
        for item in fs::read_dir(&self.root).map_err(disk)? {
            let name = item.map_err(disk)?.file_name();
            if let Some((id, "current" | "previous")) =
                name.to_str().and_then(|s| s.split_once('.'))
                && valid_id(id)
            {
                ids.insert(id.to_owned());
            }
        }
        let mut entries = Vec::new();
        for id in ids {
            // Continue must never pick an incompatible or broken world. One
            // bad file must not hide the other worlds in the browser either.
            let checked = match self.fresh(&id) {
                Some(generation) => Ok((generation, false)),
                None => self.latest(&id, content).map(|(generation, _, recovered)| {
                    if !recovered {
                        self.remember(&generation);
                    }
                    (generation, recovered)
                }),
            };
            let (generation, recovered) = match checked {
                Ok(valid) => valid,
                Err(reason) => {
                    let name = format!("Unavailable ..{}", id.get(24..).unwrap_or_default());
                    entries.push((
                        UNIX_EPOCH,
                        Entry {
                            id,
                            name,
                            info: reason,
                            vacant: false,
                            unavailable: true,
                        },
                    ));
                    continue;
                }
            };
            let played = generation
                .file
                .metadata()
                .and_then(|m| m.modified())
                .map_err(disk)?;
            let h = generation.header;
            let day = gunfight_sim::calendar::day(h.steps);
            let status = if h.vacant { "Vacant" } else { "Occupied" };
            let note = if recovered { " - recovery" } else { "" };
            let age = match played.elapsed().map(|d| d.as_secs()) {
                Err(_) => "clock changed".into(),
                Ok(0..60) => "just now".into(),
                Ok(s @ 60..3600) => format!("{}m ago", s / 60),
                Ok(s @ 3600..86400) => format!("{}h ago", s / 3600),
                Ok(s) => format!("{}d ago", s / 86400),
            };
            let info = format!("{age} - Day {day} - {status} - Seed {}{note}", h.seed);
            entries.push((
                played,
                Entry {
                    id,
                    name: h.name,
                    info,
                    vacant: h.vacant,
                    unavailable: false,
                },
            ));
        }
        entries.sort_by_key(|(time, _)| std::cmp::Reverse(*time));
        Ok(entries.into_iter().map(|(_, entry)| entry).collect())
    }

    fn load(
        &self,
        id: &str,
        content: Arc<Content>,
    ) -> Result<(World, Token, Option<String>), String> {
        let (generation, world, recovered) = self.latest(id, &content)?;
        let token = Token {
            id: generation.header.id,
            checksum: generation.checksum,
            recovered,
        };
        // Only a successful resume (not listing or checking a checkpoint)
        // should count as play. File time is never used to choose recovery.
        generation
            .file
            .set_modified(SystemTime::now())
            .map_err(disk)?;
        generation.file.sync_all().map_err(disk)?;
        let warning =
            recovered.then(|| "Latest save damaged. Recovered the previous checkpoint.".into());
        Ok((world, token, warning))
    }

    fn create(&self, name: String, world: &World) -> Result<Token, String> {
        if name.trim().is_empty() || name.chars().any(char::is_control) || name.len() > 512 {
            return Err("Invalid world name".into());
        }
        let mut number = web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        loop {
            let id = format!("{number:032x}");
            let [current, previous] = self.paths(&id)?;
            if absent(&current)? && absent(&previous)? {
                let mut token = Token {
                    id,
                    checksum: 0,
                    recovered: false,
                };
                self.publish(&mut token, name, Tick::live(world), None)?;
                return Ok(token);
            }
            number = number.checked_add(1).ok_or("World ID exhausted")?;
        }
    }

    fn save(&self, token: &mut Token, world: &World) -> Result<(), String> {
        self.save_tick(token, Tick::live(world))
    }

    fn save_tick(&self, token: &mut Token, tick: Tick<'_>) -> Result<(), String> {
        // A normal token names the exact generation already decoded on load
        // or validated before publication. Recheck its complete checksum under
        // the directory lock, not a second copy of the whole physics scene.
        // A recovered token still needs both generations examined: a different
        // writer may have repaired the current file since we opened it.
        let changed = "World changed since loading. Reload before playing.";
        let (old, recovery) = if token.recovered {
            let (old, base, recovered) = self.latest(&token.id, &tick.content)?;
            if !recovered {
                return Err(changed.into());
            }
            (old, Some(base))
        } else {
            let [current, _] = self.paths(&token.id)?;
            (Generation::read(&current, &token.id)?.ok_or(changed)?, None)
        };
        if token.checksum != old.checksum {
            return Err(changed.into());
        }
        if old.header.seed != tick.seed || old.header.steps > tick.steps {
            return Err("Wrong world or older checkpoint".into());
        }
        // Before replacing a living recovery point with a vacancy, ensure
        // there is a valid current even if staging the death later fails.
        if let Some(base) = recovery
            && !old.header.vacant
            && tick.vacant
        {
            self.publish(token, old.header.name.clone(), Tick::live(&base), None)?;
        }
        self.publish(token, old.header.name.clone(), tick, Some(old))
    }

    fn publish(
        &self,
        token: &mut Token,
        name: String,
        tick: Tick<'_>,
        old: Option<Generation>,
    ) -> Result<(), String> {
        let id = &token.id;
        let [current, previous] = self.paths(id)?;
        let header = Header {
            format: FORMAT,
            revision: crate::data_revision(),
            generation: RandomState::new().hash_one(id),
            id: id.to_owned(),
            name,
            seed: tick.seed,
            steps: tick.steps,
            vacant: tick.vacant,
        };
        let (bytes, payload) = encode(&header, tick.body)?;
        // Ignore the fresh generation nonce when detecting a redundant save.
        // Still retry the directory sync after a late write error.
        let rotate = old.is_some() && !token.recovered;
        if rotate
            && let Some(generation) = &old
            && bytes.get(payload..bytes.len().saturating_sub(8)) == Some(generation.payload()?)
        {
            return self.directory.sync_all().map_err(disk);
        }
        drop(old);
        let stage = Pending(self.root.join("next.part"));
        remove(&stage.0)?;
        let mut file = File::create_new(&stage.0).map_err(disk)?;
        file.write_all(&bytes)
            .and_then(|()| file.sync_all())
            .map_err(disk)?;
        let staged = Generation::read(&stage.0, id)?.ok_or("Damaged staged checkpoint")?;
        if staged.bytes != bytes {
            return Err("Checkpoint changed during write".into());
        }
        drop(bytes);
        checkpoint::verify(
            tick.content,
            staged.payload()?,
            header.seed,
            header.steps,
            header.vacant,
        )?;
        if rotate || (token.recovered && header.vacant) {
            let link = Pending(self.root.join("backup.part"));
            remove(&link.0)?;
            if header.vacant {
                // Never leave a living fallback behind a committed death.
                // A hard link to the new file would share any later damage.
                let mut backup = File::create_new(&link.0).map_err(disk)?;
                backup
                    .write_all(&staged.bytes)
                    .and_then(|()| backup.sync_all())
                    .map_err(disk)?;
            } else {
                fs::hard_link(&current, &link.0).map_err(disk)?;
            }
            fs::rename(&link.0, previous).map_err(disk)?;
            self.directory.sync_all().map_err(disk)?;
        }
        fs::rename(&stage.0, current).map_err(disk)?;
        // Rename changed the visible generation even if the final directory
        // flush fails. Retry against our own publication, never a rival's.
        token.checksum = staged.checksum;
        token.recovered = false;
        self.remember(&staged);
        self.directory.sync_all().map_err(disk)
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        let [current, previous] = self.paths(id)?;
        let _ = fs::remove_file(self.verified(id));
        remove(&previous)?;
        self.directory.sync_all().map_err(disk)?;
        remove(&current)?;
        self.directory.sync_all().map_err(disk)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Result<Self, String> {
            let time = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| e.to_string())?;
            let path = std::env::temp_dir().join(format!(
                "gunfight-{}-{}",
                std::process::id(),
                time.as_nanos()
            ));
            fs::create_dir(&path).map_err(disk)?;
            Ok(Self(path))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn world() -> Result<World, String> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/data");
        let content = Content::load(&path).map_err(|e| e.to_string())?;
        gunfight_sim::map::explore(Arc::new(content), 1)
    }

    #[test]
    fn a_torn_road_does_not_replace_or_block_the_slot() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut world = world()?;
        publish_road(&store, &pack_road(&1u8, std::iter::once(&world))?)?;
        fs::write(store.root.join("road.pending"), b"torn").map_err(disk)?;
        assert_eq!(unpack_road::<u8>(&read_road(&store)?)?.0, 1);
        world.step();
        publish_road(&store, &pack_road(&2u8, std::iter::once(&world))?)?;
        let bytes = read_road(&store)?;
        let (day, mut rest) = unpack_road::<u8>(&bytes)?;
        assert_eq!((day, floor(&world.content, &mut rest)?.steps), (2, world.steps));
        assert!(rest.is_empty() && store.list(&world.content)?.is_empty());
        Ok(())
    }

    #[test]
    fn delayed_autosave_publishes_one_earlier_tick_then_releases_the_token() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut world = world()?;
        let mut token = store.create("Evening".into(), &world)?;
        world.step();
        let captured = world.steps;
        let original = world.me().unwrap().needs.clone();
        let mut auto = Autosave::default();
        // A channel controls completion, independent of machine speed. The
        // worker cannot even open storage until the live simulation advances.
        let (allow, wait) = std::sync::mpsc::channel();
        auto.launch(token.clone(), &world, move || {
            wait.recv_timeout(std::time::Duration::from_secs(30))
                .map_err(|e| e.to_string())?;
            Ok(store)
        })?;
        world.step();
        auto.request();
        auto.request();
        auto.start(&mut token, &world)?;
        assert!(auto.requested && auto.busy() && !auto.finished());
        allow.send(()).map_err(|e| e.to_string())?;
        auto.join(&mut token)?;
        let store = Store::at(&scratch.0)?;
        let (loaded, _, warning) = store.load(&token.id, world.content.clone())?;
        assert!(warning.is_none());
        assert_eq!(loaded.steps, captured);
        assert!(loaded.steps < world.steps);
        assert_eq!(loaded.me().unwrap().needs, original);
        assert_ne!(loaded.me().unwrap().needs, world.me().unwrap().needs);
        let mut continued = loaded;
        continued.step();
        assert_eq!(continued.me().unwrap().needs, world.me().unwrap().needs);
        // An explicit newer save must descend from the worker's publication.
        store.save(&mut token, &world)?;
        assert_eq!(
            store.load(&token.id, world.content.clone())?.0.steps,
            world.steps
        );
        Ok(())
    }

    #[test]
    fn a_late_autosave_loses_to_a_newer_session_without_replacing_it() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut world = world()?;
        let mut owner = store.create("Shared".into(), &world)?;
        let mut stale = owner.clone();
        world.step();
        store.save(&mut owner, &world)?;
        let committed = world.steps;
        world.step();
        let mut auto = Autosave::default();
        auto.launch(stale.clone(), &world, move || Ok(store))?;
        assert!(auto.join(&mut stale).is_err());
        assert!(!auto.busy());
        let store = Store::at(&scratch.0)?;
        assert_eq!(store.load(&owner.id, world.content)?.0.steps, committed);
        Ok(())
    }

    #[test]
    fn labels_are_not_paths_and_unchanged_saves_do_not_reorder() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let world = world()?;
        let label = "../same";
        let mut a = store.create(label.into(), &world)?;
        let b = store.create(label.into(), &world)?;
        assert_ne!(a.id, b.id);
        assert!(store.delete(label).is_err());
        assert!(absent(&scratch.0.join("same"))?);
        let [first, _] = store.paths(&a.id)?;
        File::open(first)
            .and_then(|f| f.set_modified(UNIX_EPOCH))
            .map_err(disk)?;
        store.save(&mut a, &world)?;
        let entries = store.list(&world.content)?;
        assert_eq!(entries.len(), 2);
        assert_eq!(entries.first().map(|e| &e.id), Some(&b.id));
        assert!(entries.iter().all(|e| e.name == label));
        store.delete(&b.id)?;
        assert_eq!(store.list(&world.content)?.len(), 1);
        Ok(())
    }

    #[test]
    fn failed_publish_preserves_current_and_recovery_survives_resave() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut world = world()?;
        let content = Arc::clone(&world.content);
        let start = world.steps;
        let mut token = store.create("Street".into(), &world)?;
        let id = token.id.clone();
        world.steps += 1;
        let blocked = store.root.join("backup.part");
        fs::create_dir(&blocked).map_err(disk)?;
        assert!(store.save(&mut token, &world).is_err());
        let (saved, mut stale, warning) = store.load(&id, Arc::clone(&content))?;
        assert_eq!(saved.steps, start);
        assert!(warning.is_none());
        fs::remove_dir(blocked).map_err(disk)?;
        store.save(&mut token, &world)?;
        assert!(store.save(&mut token, &saved).is_err());
        let [current, _] = store.paths(&id)?;
        fs::write(&current, b"truncated").map_err(disk)?;
        let (recovered, mut recovery, warning) = store.load(&id, Arc::clone(&content))?;
        assert!(warning.is_some());
        assert_eq!(recovered.steps, start);
        assert!(store.save(&mut stale, &world).is_err());
        store.save(&mut recovery, &recovered)?;
        assert!(store.load(&id, content)?.2.is_none());
        assert!(store.save(&mut stale, &world).is_err());
        Ok(())
    }

    #[test]
    fn the_orchard_resumes_with_the_same_inventory_and_power_route() -> Result<(), String> {
        use gunfight_sim::utilities::{orchard, use_near};
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut street = gunfight_sim::map::neighborhood(world()?.content, 17)?;
        let player = street.player.ok_or("no arrival")?;
        // An old street with a cooperative remains loadable, but fresh
        // maps never insert one into the outbreak.
        assert!(orchard(&street).is_none());
        gunfight_sim::utilities::install(&mut street)?;
        let mut owner = store.create("Orchard".into(), &street)?;
        let before = orchard(&street).ok_or("missing cooperative")?;
        use_near(&mut street, player)?;
        let changed = orchard(&street).ok_or("lost cooperative")?;
        assert_ne!(before.mode, changed.mode);
        store.save(&mut owner, &street)?;
        let (mut loaded, _, warning) = store.load(&owner.id, street.content.clone())?;
        assert!(warning.is_none());
        assert_eq!(orchard(&loaded), Some(changed));
        for _ in 0..120 {
            street.step();
            loaded.step();
        }
        assert_eq!(orchard(&street), orchard(&loaded));
        Ok(())
    }

    #[test]
    fn a_successor_gets_a_new_identity_without_restarting_the_street() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut world = gunfight_sim::map::neighborhood(world()?.content, 14)?;
        let old = world.player.unwrap();
        let mut token = store.create("Home".into(), &world)?;
        world.people.get_mut(old).unwrap().health.hp = 0.0;
        world.step();
        assert!(matches!(
            world.run.ended,
            Some(gunfight_sim::run::Ending::Lost { .. })
        ));
        world.player = None;
        let entrance = glam::vec2(-world.settlement.arrival.x, world.settlement.arrival.y);
        gunfight_sim::needs::supplies(&mut world, entrance.extend(0.0))?;
        store.save(&mut token, &world)?;
        let (mut next, mut current, _) = store.load(&token.id, world.content.clone())?;
        gunfight_sim::map::successor(&mut next)?;
        assert!(gunfight_sim::map::successor(&mut next).is_err());
        store.save(&mut current, &next)?;
        let (mut resumed, _, _) = store.load(&token.id, world.content.clone())?;
        assert_eq!(resumed.steps, world.steps);
        assert_eq!(resumed.settlement.places, world.settlement.places);
        assert_ne!(resumed.player, Some(old));
        let road = gunfight_sim::map::travel::road(&resumed).unwrap();
        assert!(!road.near && gunfight_sim::map::travel::cross(&resumed).is_err());
        let visitor = resumed.me().unwrap();
        let at = visitor.at.truncate();
        assert!(
            at.x * world.settlement.arrival.x < 0.,
            "an open opposite entrance should get the next life"
        );
        assert!(
            at.distance(entrance) > 0.5,
            "the previous visitor's supplies still occupy this spot"
        );
        let reachable = resumed.nav.reachable(world.settlement.arrival);
        assert!(reachable[resumed.nav.index(at)]);
        assert!(
            resumed
                .nav
                .line_clear(at, at + glam::Vec2::from_angle(visitor.facing) * 2.)
        );
        assert!(resumed.people.contains(old));
        assert_eq!(resumed.settlement.lives.len(), 2);
        for (id, object) in world.items.iter() {
            assert_eq!(resumed.items.get(id).unwrap().place, object.place);
        }
        resumed.step();
        assert!(resumed.run.ended.is_none() && resumed.me().is_some());
        Ok(())
    }

    #[test]
    fn competing_life_cannot_overwrite_or_recover_over_death() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut world = world()?;
        let content = Arc::clone(&world.content);
        let mut owner = store.create("Street".into(), &world)?;
        let (mut rival, mut stale, _) = store.load(&owner.id, Arc::clone(&content))?;
        assert!(rival.player.is_some());
        world.steps += 1;
        world.player = None;
        store.save(&mut owner, &world)?;
        rival.steps = world.steps + 1;
        assert!(store.save(&mut stale, &rival).is_err());
        let (saved, _, warning) = store.load(&owner.id, Arc::clone(&content))?;
        assert!(saved.player.is_none() && warning.is_none());
        let [current, _] = store.paths(&owner.id)?;
        fs::write(current, b"damaged").map_err(disk)?;
        let (recovered, _, warning) = store.load(&owner.id, content)?;
        assert!(warning.is_some());
        assert!(recovered.player.is_none());
        assert_eq!(recovered.steps, world.steps);
        Ok(())
    }

    #[test]
    fn invalid_stream_with_valid_checksum_never_rotates_over_recovery() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut world = world()?;
        let content = Arc::clone(&world.content);
        let start = world.steps;
        let mut token = store.create("Street".into(), &world)?;
        world.steps += 1;
        store.save(&mut token, &world)?;
        let [current, _] = store.paths(&token.id)?;
        let mut bad = Generation::read(&current, &token.id)?.ok_or("Expected checkpoint")?;
        bad.bytes.truncate(bad.payload + 10);
        let sum = checksum(&bad.bytes);
        bad.bytes.extend_from_slice(&sum.to_le_bytes());
        fs::write(&current, bad.bytes).map_err(disk)?;
        let entries = store.list(&content)?;
        assert!(entries.first().is_some_and(|e| e.info.contains("recovery")));
        let (mut restored, mut recovery, warning) = store.load(&token.id, Arc::clone(&content))?;
        assert!(warning.is_some());
        assert_eq!(restored.steps, start);
        restored.steps += 2;
        store.save(&mut recovery, &restored)?;
        let (saved, _, warning) = store.load(&token.id, Arc::clone(&content))?;
        assert!(warning.is_none());
        assert_eq!(saved.steps, restored.steps);
        fs::write(current, b"damaged again").map_err(disk)?;
        assert_eq!(store.load(&token.id, content)?.0.steps, start);
        Ok(())
    }

    #[test]
    fn browser_skips_decoding_only_with_a_matching_proof() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut world = world()?;
        let content = Arc::clone(&world.content);
        let start = world.steps;
        let mut token = store.create("Street".into(), &world)?;
        world.steps += 1;
        store.save(&mut token, &world)?;
        let id = token.id.clone();
        let [current, _] = store.paths(&id)?;
        let proof = store.verified(&id);
        let recovery = |store: &Store| -> Result<bool, String> {
            let entries = store.list(&content)?;
            let entry = entries.first().ok_or("Expected world")?;
            assert!(!entry.unavailable);
            Ok(entry.info.contains("recovery"))
        };
        // Publication leaves a proof. A missing or damaged one is rebuilt by
        // a full validation, and a failed proof write does not fail a save.
        assert!(store.fresh(&id).is_some());
        for junk in [None, Some("junk")] {
            remove(&proof)?;
            if let Some(junk) = junk {
                fs::write(&proof, junk).map_err(disk)?;
            }
            assert!(store.fresh(&id).is_none());
            assert!(!recovery(&store)?);
            assert!(store.fresh(&id).is_some());
        }
        remove(&proof)?;
        fs::create_dir(&proof).map_err(disk)?;
        world.steps += 1;
        store.save(&mut token, &world)?;
        assert!(!recovery(&store)? && store.fresh(&id).is_none());
        fs::remove_dir(&proof).map_err(disk)?;
        assert!(!recovery(&store)? && store.fresh(&id).is_some());
        // A stale proof is ignored for an undecodable, checksum-valid file,
        // and a recovered listing never vouches for it.
        let mut bad = Generation::read(&current, &id)?.ok_or("Expected checkpoint")?;
        bad.bytes.truncate(bad.payload + 10);
        let sum = checksum(&bad.bytes);
        bad.bytes.extend_from_slice(&sum.to_le_bytes());
        fs::write(&current, &bad.bytes).map_err(disk)?;
        assert!(recovery(&store)? && store.fresh(&id).is_none());
        // Only a proof for exactly these bytes skips the decoder: this file
        // cannot decode, yet the browser no longer reports a recovery.
        let forged = Generation::read(&current, &id)?.ok_or("Expected checkpoint")?;
        fs::write(&proof, stamp(&forged)).map_err(disk)?;
        assert!(!recovery(&store)?);
        // Loading never trusts the proof.
        let (restored, _, warning) = store.load(&id, Arc::clone(&content))?;
        assert!(warning.is_some());
        assert_eq!(restored.steps, start + 1);
        store.delete(&id)?;
        assert!(absent(&proof)?);
        Ok(())
    }

    #[test]
    fn incompatible_content_blocks_fallback_and_publication() -> Result<(), String> {
        let scratch = Scratch::new()?;
        let store = Store::at(&scratch.0)?;
        let mut world = world()?;
        let mut token = store.create("Street".into(), &world)?;
        world.steps += 1;
        store.save(&mut token, &world)?;
        let [current, _] = store.paths(&token.id)?;
        let mut header = store.latest(&token.id, &world.content)?.0.header;
        header.revision ^= 1;
        fs::write(&current, encode(&header, Body::Live(&world))?.0).map_err(disk)?;
        assert!(store.load(&token.id, Arc::clone(&world.content)).is_err());
        assert!(store.save(&mut token, &world).is_err());
        let unavailable = store.list(&world.content)?;
        assert_eq!(unavailable.len(), 1);
        assert!(unavailable[0].unavailable);
        Ok(())
    }
}
