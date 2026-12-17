//! One local checkpoint, two generations. V7 is little endian, with explicit
//! fields (not struct layout), and a checksum over the complete payload.
//! Change the version if field order, enum order or world identity changes.
use crate::{Bird, Flight, Kind, Range, chorus, drift, range};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{fs, io::Read, path::Path};

const MAGIC: &[u8] = b"Wingwild flight 7\n";
const LIMIT: usize = 1024;
const INVALID: &str = "INVALID FLIGHT DATA";
const READ: &str = "CANNOT READ SAVE";
type Checked<T> = Result<T, &'static str>;

// Detect torn files and accidental edits, not a signature.
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

struct Writer(Vec<u8>);
impl Writer {
    fn flag(&mut self, value: bool) {
        self.0.push(u8::from(value));
    }
    fn count(&mut self, value: u32) {
        self.0.extend(value.to_le_bytes());
    }
    fn floats(&mut self, values: impl IntoIterator<Item = f32>) {
        self.0.extend(values.into_iter().flat_map(f32::to_le_bytes));
    }
    fn bird(&mut self, b: Bird) {
        self.floats(b.pos.to_array());
        self.floats(b.v.to_array());
        self.floats([b.yaw, b.slip, b.slip_rate, b.bank, b.pitch, b.phase]);
        self.floats([b.roll_rate, b.pitch_rate]);
        self.floats(b.flex.to_array());
        self.floats(b.flex_rate.to_array());
        self.floats([b.fold, b.effort, b.brake, b.fatigue, b.regrip]);
        self.floats([b.speed, b.span_gust, b.ground]);
        self.floats([b.reach, b.settle, b.still, b.wade]);
        self.flag(b.stalled);
        self.flag(b.walking);
        self.flag(b.push.is_some());
        if let Some(push) = b.push {
            self.floats([push.progress]);
            self.flag(push.run);
            self.floats(push.pinned.to_array());
        }
        // Extend the optional grip tag in place: 0 absent, 1 held, 2 released.
        self.0.push(if b.released.is_some() {
            2
        } else {
            u8::from(b.perch.is_some())
        });
        if let Some(p) = b.released.or(b.perch) {
            self.floats(p.root.to_array());
            self.floats(p.joint.to_array());
            self.floats(p.tip.to_array());
            self.floats([p.radius]);
        }
    }
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Checked<[u8; N]> {
        let (value, rest) = self.0.split_first_chunk().ok_or(INVALID)?;
        self.0 = rest;
        Ok(*value)
    }
    fn byte(&mut self) -> Checked<u8> {
        Ok(u8::from_le_bytes(self.take()?))
    }
    fn flag(&mut self) -> Checked<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(INVALID),
        }
    }
    fn count(&mut self, max: u32) -> Checked<u32> {
        let n = u32::from_le_bytes(self.take()?);
        (n <= max).then_some(n).ok_or(INVALID)
    }
    fn number(&mut self, low: f32, high: f32) -> Checked<f32> {
        let n = f32::from_le_bytes(self.take()?);
        (low..=high).contains(&n).then_some(n).ok_or(INVALID)
    }
    fn unit(&mut self) -> Checked<f32> {
        self.number(0., 1.)
    }
    fn optional(&mut self, max: f32) -> Checked<Option<f32>> {
        self.flag()?.then(|| self.number(-max, max)).transpose()
    }
    fn pair(&mut self, max: f32) -> Checked<Vec2> {
        Ok(Vec2::new(self.number(-max, max)?, self.number(-max, max)?))
    }
    fn triple(&mut self, max: f32) -> Checked<Vec3> {
        Ok(self.pair(max)?.extend(self.number(-max, max)?))
    }
    fn bird(&mut self, land: Range) -> Checked<Bird> {
        let mut b = Bird::new(land);
        b.kind = Kind::Eagle;
        b.pos = self.triple(2e6)?;
        b.v = self.triple(180.)?;
        if !(-1000. ..=30_000.).contains(&b.pos.y) || b.v.length() > 180. {
            return Err(INVALID);
        }
        b.yaw = self.number(-1e6, 1e6)?;
        b.slip = self.number(-0.5, 0.5)?;
        b.slip_rate = self.number(-2., 2.)?;
        b.bank = self.number(-1.6, 1.6)?;
        b.pitch = self.number(-3., 3.)?;
        b.phase = self.number(0., 1e8)?;
        b.roll_rate = self.number(-8., 8.)?;
        b.pitch_rate = self.number(-8., 8.)?;
        b.flex = self.pair(1.)?;
        b.flex_rate = self.pair(30.)?;
        b.fold = self.unit()?;
        b.effort = self.unit()?;
        b.brake = self.unit()?;
        b.fatigue = self.unit()?;
        b.regrip = self.number(0., 0.6)?;
        b.speed = self.number(0., 200.)?;
        b.span_gust = self.number(-0.4, 0.4)?;
        b.ground = self.unit()?;
        b.reach = self.unit()?;
        b.settle = self.unit()?;
        b.still = self.number(0., 1e6)?;
        b.wade = self.number(0., 30_000.)?;
        b.stalled = self.flag()?;
        b.walking = self.flag()?;
        if self.flag()? {
            b.push = Some(crate::flight::Push {
                progress: self.unit()?,
                run: self.flag()?,
                pinned: self.triple(13.)?,
            });
        }
        let grip = self.byte()?;
        if grip != 0 {
            let p = range::Perch {
                root: self.triple(2e6)?,
                joint: self.triple(2e6)?,
                tip: self.triple(2e6)?,
                radius: self.number(0.001, 5.)?,
            };
            let cell = (p.root.xz() / range::TREE_CELL).floor();
            let found = (-1..=1).any(|x| {
                (-1..=1).any(|z| {
                    let at = cell + Vec2::new(x as f32, z as f32);
                    land.tree(at).and_then(|tree| tree.perch) == Some(p)
                })
            });
            if !found {
                return Err("PERCH NO LONGER VALID");
            }
            if grip == 2 && b.regrip > 0. {
                b.released = Some(p);
            } else if grip != 1
                || !b.walking
                || b.regrip != 0.
                || b.v.length() > 0.81
                || !b.fits_perch(land, p)
            {
                return Err("PERCH NO LONGER VALID");
            } else {
                b.perch = Some(p);
            }
        }
        if b.push.is_some_and(|push| !push.valid(&b)) {
            return Err(INVALID);
        }
        Ok(b)
    }
}

fn valid_support(b: Bird, land: Range) -> bool {
    let s = b.support(land);
    let gap = b.pos.y - b.kind.contact_height(&s);
    // Walking covers short hops too. Don't snap or add velocity on restore.
    s.bed.is_finite()
        && s.water_y.is_finite()
        && gap.is_finite()
        && gap >= -0.5
        && (!b.walking || b.perch.is_some() || gap <= 0.6)
}

fn encode(f: &Flight, generation: u64) -> Checked<Vec<u8>> {
    let mut w = Writer(generation.to_le_bytes().to_vec());
    w.count(f.land.seed);
    w.0.extend(f.day.turns.to_le_bytes());
    w.0.extend(f.day.year.to_le_bytes());
    w.0.extend(f.travel.to_le_bytes());
    w.floats([f.time]);
    w.bird(f.b);
    w.floats([f.trim]);
    for value in [f.bank_hold, f.climb] {
        w.flag(value.is_some());
        w.floats(value);
    }
    w.flag(f.hud);
    w.flag(f.vario);
    w.0.push(f.camera);
    for v in [f.mouse, f.look, f.chase, f.framing] {
        w.floats(v.to_array());
    }
    w.floats([f.zoom_goal, f.zoom]);
    w.floats(f.neck.offset.to_array());
    w.floats(f.neck.velocity.to_array());
    w.floats(f.neck.lag.to_array());
    w.floats([f.neck.roll]);
    let mut bytes = MAGIC.to_vec();
    bytes.extend(checksum(&w.0).to_le_bytes());
    bytes.extend(w.0);
    (bytes.len() <= LIMIT)
        .then_some(bytes)
        .ok_or("SAVE TOO LARGE")
}

fn decode(bytes: &[u8], mix: &chorus::Mix) -> Checked<(u64, Flight)> {
    if bytes.len() > LIMIT {
        return Err("SAVE TOO LARGE");
    }
    let mut r = Reader(bytes.strip_prefix(MAGIC).ok_or("UNKNOWN SAVE FORMAT")?);
    if u64::from_le_bytes(r.take()?) != checksum(r.0) {
        return Err("DAMAGED SAVE");
    }
    let generation = u64::from_le_bytes(r.take()?);
    let seed = r.count(u32::MAX)?;
    let turns = f64::from_le_bytes(r.take()?);
    let year = f64::from_le_bytes(r.take()?);
    let travel = f64::from_le_bytes(r.take()?);
    if generation == 0
        || !(0. ..1.).contains(&turns)
        || !(0. ..1.).contains(&year)
        || !(0. ..=1e9).contains(&travel)
    {
        return Err(INVALID);
    }
    let mut f = Flight::outing(seed, mix.clone());
    f.day.turns = turns;
    f.day.year = year;
    f.travel = travel;
    f.time = r.number(f32::MIN_POSITIVE, 1e6)?;
    f.land.sea_time = f.time;
    f.land.set_heat(f.day.heat());
    f.land.sky = f.day.sky();
    f.b = r.bird(f.land)?;
    f.last = f.b;
    if !valid_support(f.b, f.land) {
        return Err("INVALID BIRD SUPPORT");
    }
    f.trim = r.number(-1., 1.)?;
    f.bank_hold = r.optional(0.55)?;
    f.climb = r.optional(12.)?;
    f.hud = r.flag()?;
    f.vario = r.flag()?;
    f.camera = r.byte()?;
    if f.camera > 3 {
        return Err(INVALID);
    }
    f.mouse = Vec2::new(
        r.number(-1e6, 1e6)?,
        r.number(crate::LOOK_DOWN, crate::LOOK_UP)?,
    );
    f.look = Vec2::new(r.number(-1e6, 1e6)?, r.number(-2.05, 1.43)?);
    f.chase = Vec2::new(r.number(-1e6, 1e6)?, r.number(-3., 3.)?);
    f.framing = Vec2::new(r.unit()?, r.unit()?);
    f.zoom_goal = r.number(0.42, 2.7)?;
    f.zoom = r.number(0.419, 2.701)?;
    f.neck.offset = r.triple(0.017)?;
    f.neck.velocity = r.triple(2.)?;
    f.neck.lag = r.pair(0.22)?;
    f.neck.roll = r.number(-1.6, 1.6)?;
    if !r.0.is_empty() {
        return Err(INVALID);
    }
    f.heard_until = f.time;
    f.wild = crate::wild::Wild::new(f.b, f.land, f.time);
    f.drift = drift::Drift::new(f.land, f.b, f.time);
    Ok((generation, f))
}

type Slot<T> = Checked<Option<(u64, T)>>;
type Memo = Option<(u64, Vec<u8>)>;

enum Resume {
    Known(Vec<u8>),
    Decoded(Box<Flight>),
}

// Only a full decode can populate a memo. Compare the entire fresh read,
// including the header: neither generation nor checksum proves identity.
fn validate(bytes: Vec<u8>, mix: &chorus::Mix, memo: &mut Memo) -> Checked<(u64, Resume)> {
    if let Some((generation, known)) = memo.as_ref()
        && *known == bytes
    {
        return Ok((*generation, Resume::Known(bytes)));
    }
    let (generation, flight) = decode(&bytes, mix)?;
    *memo = Some((generation, bytes));
    Ok((generation, Resume::Decoded(Box::new(flight))))
}

fn read(path: &Path, mix: &chorus::Mix, memo: &mut Memo) -> Slot<Resume> {
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Ok(m) if m.is_file() => (),
        _ => return Err(READ),
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .map_err(|_| READ)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| READ)?;
    validate(bytes, mix, memo).map(Some)
}

fn newest<T>(a: Slot<T>, b: Slot<T>) -> Checked<(T, &'static str)> {
    let recovered = a.is_err() || b.is_err();
    let error = a
        .as_ref()
        .err()
        .or(b.as_ref().err())
        .copied()
        .unwrap_or("NO SAVED FLIGHT");
    let (_, flight) = [a, b]
        .into_iter()
        .flatten()
        .flatten()
        .max_by_key(|(n, _)| *n)
        .ok_or(error)?;
    let note = if recovered {
        "RECOVERED VALID SAVE - CHECK OTHER SLOT"
    } else {
        "FLIGHT LOADED"
    };
    Ok((flight, note))
}

#[derive(Default)]
pub struct Status {
    message: String,
    validated: [Memo; 2],
}
impl Status {
    pub fn notice(&self) -> &str {
        &self.message
    }
    pub fn clear_notice(&mut self) {
        self.message.clear();
    }
}

pub fn handle(f: &mut Flight, input: &window::Input) -> bool {
    use window::KeyCode::{Escape, F5, F9};
    if input.key_pressed(Escape) {
        return false;
    }
    let load = f.time == 0.;
    if !input.key_pressed(if load { F9 } else { F5 }) {
        return false;
    }
    f.help = false;
    let message = match checkpoint(f, load, input) {
        Ok(note) => note.to_owned(),
        Err(error) => format!("{} FAILED - {error}", if load { "LOAD" } else { "SAVE" }),
    };
    f.checkpoint.message = message;
    true
}

fn checkpoint(f: &mut Flight, load: bool, input: &window::Input) -> Checked<&'static str> {
    let dir = window::data_dir("wingwild").ok_or("SAVE FOLDER UNAVAILABLE")?;
    // Serialise generation selection as well as replacement across game windows.
    let _guard = if load {
        None
    } else {
        let file = fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("flight-v7.lock"))
            .map_err(|_| "CANNOT LOCK SAVE")?;
        file.try_lock().map_err(|_| "SAVE BUSY")?;
        Some(file)
    };
    let [a, b] = ["flight-v7-a.ww", "flight-v7-b.ww"].map(|name| dir.join(name));
    let [left_memo, right_memo] = &mut f.checkpoint.validated;
    let first = read(&a, &f.mix, left_memo);
    let second = read(&b, &f.mix, right_memo);
    if load {
        let (winner, message) = newest(first, second)?;
        let next = match winner {
            Resume::Known(bytes) => decode(&bytes, &f.mix)?.1,
            Resume::Decoded(flight) => *flight,
        };
        let validated = std::mem::take(&mut f.checkpoint.validated);
        f.replace_outing(next, input);
        f.checkpoint.validated = validated;
        return Ok(message);
    }
    // Neither unreadable nor unknown files are expendable, even when the
    // other slot is healthy. A leftover .part never competes for a slot.
    let left = first?.map_or(0, |(n, _)| n);
    let right = second?.map_or(0, |(n, _)| n);
    let generation = left.max(right).checked_add(1).ok_or("SAVE LIMIT REACHED")?;
    let bytes = encode(f, generation)?;
    let (validated_generation, _) = decode(&bytes, &f.mix)?;
    let [left_memo, right_memo] = &mut f.checkpoint.validated;
    let (path, memo) = if left <= right {
        (a, left_memo)
    } else {
        (b, right_memo)
    };
    window::data::write_whole(&path, &bytes).map_err(|_| "SAVE WRITE FAILED")?;
    #[cfg(unix)]
    fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|_| "SAVE SYNC FAILED")?;
    *memo = Some((validated_generation, bytes));
    Ok("FLIGHT SAVED")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outing() -> Flight {
        let mut f = Flight::outing(u32::MAX, chorus::Mix::default());
        f.world_tick(Default::default(), 1. / 120.);
        f
    }

    #[test]
    fn same_generation_with_recomputed_checksum_must_revalidate() -> Checked<()> {
        let mut f = outing();
        let mut memo = None;
        let bytes = encode(&f, 1)?;
        validate(bytes.clone(), &f.mix, &mut memo)?;
        assert!(matches!(
            validate(bytes, &f.mix, &mut memo)?,
            (_, Resume::Known(_))
        ));
        f.b.fatigue = 2.;
        assert!(matches!(
            validate(encode(&f, 1)?, &f.mix, &mut memo),
            Err(INVALID)
        ));
        Ok(())
    }

    #[test]
    fn resume_preserves_next_tick_and_energy() -> Checked<()> {
        let mut f = outing();
        let dt = 1. / crate::flight::HZ as f32;
        f.camera = 3;
        f.bank_hold = Some(0.21);
        f.hud = false;
        let stick = crate::Stick {
            tail: 0.4,
            roll: 0.21,
            ..Default::default()
        };
        let advance = |g: &mut Flight| {
            g.last = g.b;
            g.world_tick(stick, dt);
        };
        for _ in 0..60 {
            advance(&mut f);
        }
        let (_, mut loaded) = decode(&encode(&f, 1)?, &f.mix)?;
        assert!(loaded.paused && !loaded.hud);
        assert_eq!(loaded.bank_hold, f.bank_hold);
        assert_eq!(loaded.day.year, f.day.year);
        assert_eq!(loaded.day.turns, f.day.turns);
        assert_eq!(loaded.b.energy_height(), f.b.energy_height());
        let eye = |g: &Flight| g.camera(g.b, 1.).0;
        assert_eq!(eye(&loaded).clip, eye(&f).clip);
        advance(&mut loaded);
        advance(&mut f);
        assert_eq!(loaded.b.pos, f.b.pos);
        assert_eq!(loaded.b.v, f.b.v);
        assert_eq!(loaded.b.flex, f.b.flex);
        assert_eq!(loaded.travel, f.travel);
        assert_eq!(eye(&loaded).clip, eye(&f).clip);
        Ok(())
    }

    #[test]
    fn damaged_generation_recovers_without_trusting_invalid_fields() -> Checked<()> {
        let mut f = outing();
        let valid = encode(&f, 1)?;
        let mut interrupted = encode(&f, 2)?;
        interrupted.pop();
        let bad = decode(&interrupted, &f.mix).map(Some);
        assert!(bad.is_err());
        let (recovered, _) = newest(bad, Ok(Some(decode(&valid, &f.mix)?)))?;
        assert_eq!(recovered.land.seed, f.land.seed);
        assert_eq!(recovered.b.pos, f.b.pos);
        assert!(decode(&vec![0; LIMIT + 1], &f.mix).is_err());
        for invalid in [f32::NAN, f32::INFINITY, 2.] {
            f.b.fatigue = invalid;
            assert!(decode(&encode(&f, 3)?, &f.mix).is_err());
        }
        Ok(())
    }

    #[test]
    fn planted_stroke_resumes_once_and_cannot_bank_an_impossible_push() -> Checked<()> {
        let land = Range::new(47);
        let mut b = crate::summit::eagle(land);
        let grip = b.perch.ok_or(INVALID)?;
        let dt = 1. / crate::flight::HZ as f32;
        for i in 0..40 {
            b.tick(
                land,
                i as f32 * dt,
                crate::Stick {
                    beat: i == 0,
                    ..Default::default()
                },
                dt,
            );
            if b.push.is_some_and(|p| p.pinned.y > 0.) {
                break;
            }
        }
        let roundtrip = |bird| {
            let mut w = Writer(Vec::new());
            w.bird(bird);
            Reader(&w.0).bird(land)
        };
        let mut back = roundtrip(b)?;
        let mut bad = b;
        bad.push.as_mut().ok_or(INVALID)?.pinned = Vec3::Y * 12.;
        assert!(roundtrip(bad).is_err());
        for i in 0..40 {
            for bird in [&mut b, &mut back] {
                bird.tick(land, i as f32 * dt, crate::Stick::default(), dt);
            }
            assert_eq!((b.pos, b.v, b.walking), (back.pos, back.v, back.walking));
            if !b.walking {
                break;
            }
        }
        assert!(!back.walking && back.push.is_none() && back.released == Some(grip));
        Ok(())
    }

    #[test]
    fn grip_must_match_regenerated_wood() -> Checked<()> {
        let land = Range::new(47);
        let mut bird = crate::summit::eagle(land);
        let roundtrip = |bird| {
            let mut w = Writer(Vec::new());
            w.bird(bird);
            Reader(&w.0).bird(land)
        };
        let mut hopping = roundtrip(bird)?;
        let hop = crate::Stick {
            hop: true,
            ..Default::default()
        };
        hopping.tick(land, 0., hop, 1. / crate::flight::HZ as f32);
        let back = roundtrip(hopping)?;
        assert!(back.perch.is_none() && back.released == bird.perch && back.regrip > 0.);
        bird.perch.as_mut().ok_or("NO GRIP")?.tip.x += 1.;
        assert!(roundtrip(bird).is_err());
        Ok(())
    }
}
