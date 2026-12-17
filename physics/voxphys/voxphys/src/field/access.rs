//! A shape read by many pairs at once (`Physics::narrow`): only what is
//! made of it, and what it lacks told, to be made between rounds.

use super::*;

/// A shape as a pair's meeting reads it: free to make what it lacks, or
/// (pairs met at once, `Physics::narrow`) only to read what is made, then
/// stuck where it lacks anything (the meeting is done again, free to make
/// it: what is made when does not change what is met).
pub(crate) enum Access<'a> {
    Make(&'a mut Shape),
    Read(&'a Shape, Lack),
}

/// What a read lacked (`Access::Read`): the bricks whose fields, and those
/// whose samples, are not made yet; and the bricks it found to have none
/// (`Shape::may_meet`), to be kept as having none.
#[derive(Debug, Default)]
pub(crate) struct Lack {
    pub fields: Vec<IVec3>,
    pub samples: Vec<IVec3>,
    pub none: Vec<IVec3>,
}

impl Lack {
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.samples.is_empty()
    }

    /// Whether it says nothing at all.
    pub fn is_nothing(&self) -> bool {
        self.is_empty() && self.none.is_empty()
    }

    /// `other`'s lacks added to its own.
    pub fn add(&mut self, other: Lack) {
        self.fields.extend(other.fields);
        self.samples.extend(other.samples);
        self.none.extend(other.none);
    }
}

/// No samples (what a stuck read reads).
static NO_SAMPLES: std::sync::LazyLock<Samples> =
    std::sync::LazyLock::new(|| Samples::new(Box::new([])));

impl Access<'_> {
    fn shape(&self) -> &Shape {
        match self {
            Access::Make(s) => s,
            Access::Read(s, _) => s,
        }
    }

    /// Whether it lacked something to read.
    pub fn stuck(&self) -> bool {
        matches!(self, Access::Read(_, lack) if !lack.is_empty())
    }

    /// What it lacked (none if it makes what it lacks).
    pub fn lack(self) -> Lack {
        match self {
            Access::Make(_) => Lack::default(),
            Access::Read(_, lack) => lack,
        }
    }

    /// `other`'s lacks added to its own.
    pub fn add(&mut self, other: Lack) {
        if let Access::Read(_, lack) = self {
            lack.add(other);
        }
    }

    pub fn deepest(&self) -> f32 {
        self.shape().deepest()
    }

    pub fn table(&self, range: (IVec3, IVec3), table: &mut Table) {
        self.shape().table(range, table);
    }

    pub fn none_nearer(&self, table: &mut Table, range: (Vec3, Vec3), beyond: f32) -> bool {
        self.shape().none_nearer(table, range, beyond)
    }

    pub fn make(&mut self, object: &Object, keys: &[IVec3]) {
        match self {
            Access::Make(s) => s.make(object, keys),
            Access::Read(s, lack) => {
                lack.fields
                    .extend(keys.iter().filter(|k| !s.index.contains_key(k)));
            }
        }
    }

    pub fn make_samples(&mut self, object: &Object, keys: &[IVec3]) {
        match self {
            Access::Make(s) => s.make_samples(object, keys),
            Access::Read(s, lack) => {
                lack.samples
                    .extend(keys.iter().filter(|k| !s.samples.contains_key(k)));
            }
        }
    }

    pub fn has_samples(&self, key: IVec3) -> bool {
        self.shape().has_samples(key)
    }

    pub fn made(&self, key: IVec3) -> Option<&Samples> {
        self.shape().made(key)
    }

    pub fn samples(&mut self, object: &Object, key: IVec3) -> &Samples {
        match self {
            Access::Make(s) => s.samples(object, key),
            Access::Read(s, lack) => {
                let s: &Shape = s;
                s.made(key).unwrap_or_else(|| {
                    lack.samples.push(key);
                    &NO_SAMPLES
                })
            }
        }
    }

    pub fn may_meet(&mut self, object: &Object, range: (IVec3, IVec3)) -> bool {
        match self {
            Access::Make(s) => s.may_meet(object, range),
            Access::Read(s, lack) => s.meets(object, range, &mut lack.none),
        }
    }

    pub fn probe_through(
        &mut self,
        object: &Object,
        table: &mut Table,
        at: (Vec3, f32),
        make: bool,
    ) -> Option<Option<Reading>> {
        match self {
            Access::Make(s) => s.probe_through(object, table, at, make),
            Access::Read(s, lack) => {
                let read = s.probe_made(table, at);
                if read.is_none() && make {
                    lack.fields.push(locate(at.0).0);
                }
                read
            }
        }
    }
}

/// What a shape answers without making anything.
impl Shape {
    /// As `probe_through` without making anything: none if its brick's
    /// field is not made yet.
    pub(super) fn probe_made(
        &self,
        table: &mut Table,
        (p, beyond): (Vec3, f32),
    ) -> Option<Option<Reading>> {
        let (key, local, f) = locate(p);
        let slot = self.slot_made(table, key)?;
        self.read_slot(slot, (local, f), beyond)
    }

    /// The bricks of `keys` not known yet kept as having no field
    /// (`Lack::none`: found so).
    pub(crate) fn have_none(&mut self, keys: &[IVec3]) {
        for key in keys {
            self.index.entry(*key).or_insert(None);
        }
    }

    /// As `may_meet`, each brick found to have none put on `none`, not
    /// kept.
    pub(super) fn meets(
        &self,
        object: &Object,
        (lo, hi): (IVec3, IVec3),
        none: &mut Vec<IVec3>,
    ) -> bool {
        let r = bricks_met(&self.kernel);
        for key in boxed(lo, hi + IVec3::ONE) {
            match self.index.get(&key) {
                Some(Some(_)) => return true,
                Some(None) => {}
                None if matter_near(object, key, r) => return true,
                None => none.push(key),
            }
        }
        false
    }
}
