//! A shape's surface samples (`super::Samples`), made brick by brick from
//! its fields: many bricks at once, each reading only the fields made
//! already, what they lacked made between.

use super::*;

impl Shape {
    /// The samples of brick `key`: each face of its voxels with nothing
    /// beyond, moved onto the smoothed surface.
    pub fn samples(&mut self, object: &Object, key: IVec3) -> &Samples {
        self.make_samples(object, &[key]);
        self.samples
            .entry(key)
            .or_insert_with(|| Samples::new(Box::new([])))
    }

    /// The samples of each of `keys` made, the bricks at once: each made
    /// reading only the fields made already, those they lacked made (the
    /// shape's at once, `make`), and those that lacked any made again.
    /// (The same samples as made one by one: what is made when does not
    /// change what is met.)
    pub fn make_samples(&mut self, object: &Object, keys: &[IVec3]) {
        let mut keys: Vec<IVec3> = keys
            .iter()
            .copied()
            .filter(|k| !self.samples.contains_key(k))
            .collect();
        keys.sort_unstable_by_key(|k| k.to_array());
        keys.dedup();
        while !keys.is_empty() {
            let this = &*self;
            let tried: Vec<_> = keys
                .par_iter()
                .map(|key| {
                    let mut lacks = Vec::new();
                    (this.sampled(object, *key, &mut lacks), lacks)
                })
                .collect();
            let (mut again, mut lacking) = (Vec::new(), Vec::new());
            for (key, (made, lacks)) in keys.into_iter().zip(tried) {
                match made {
                    Some(made) => {
                        self.samples.insert(key, Samples::new(made));
                        self.made.samples += 1;
                    }
                    None => {
                        again.push(key);
                        lacking.extend(lacks.into_iter().filter(|k| !self.index.contains_key(k)));
                    }
                }
            }
            // (Each time round at least one field more is made.)
            if lacking.is_empty() {
                break;
            }
            self.make(object, &lacking);
            keys = again;
        }
    }

    /// As `probe`, reading only the fields made already; none if its
    /// brick's is not made yet, put on `lacks`.
    fn probe_made_only(&self, p: Vec3, lacks: &mut Vec<IVec3>) -> Option<Option<(f32, Vec3)>> {
        let (key, local, f) = locate(p);
        let Some(slot) = self.index.get(&key) else {
            lacks.push(key);
            return None;
        };
        let field = slot.and_then(|i| self.fields.get(i as usize));
        let read = field.and_then(|field| read(field, &self.kernel, local, f, f32::INFINITY));
        Some(read.and_then(|(sep, out, _)| (out != Vec3::ZERO).then_some((sep, out))))
    }

    /// Brick `key`'s samples, reading only the fields made already: none if
    /// it lacked any, put on `lacks`.
    fn sampled(
        &self,
        object: &Object,
        key: IVec3,
        lacks: &mut Vec<IVec3>,
    ) -> Option<Box<[Sample]>> {
        let Some(slot) = self.index.get(&key) else {
            lacks.push(key);
            return None;
        };
        let faces = slot
            .and_then(|i| self.fields.get(i as usize))
            .map_or(&[][..], |f| &f.faces);
        let s = object.voxel_m();
        let mut out = Vec::new();
        // A voxel's bare faces (consecutive) make one sample, along their
        // normals' sum; a thin part's, bare both sides, one each.
        for group in faces.chunk_by(|a, b| a.0 == b.0) {
            let Some(&(cell, _)) = group.first() else {
                continue;
            };
            let voxel = key * BRICK + cell;
            let Some(voxphys_matter::Voxel { material, tone }) = object.get(voxel) else {
                continue;
            };
            let sum: IVec3 = group.iter().map(|(_, n)| *n).sum();
            let opposed = group
                .iter()
                .any(|(_, n)| group.iter().any(|(_, m)| *m == -*n));
            let ways: Vec<Vec3> = if opposed {
                group.iter().map(|(_, n)| n.as_vec3()).collect()
            } else {
                vec![sum.as_vec3().normalize_or_zero()]
            };
            for n in ways {
                let start = (key * BRICK + cell).as_vec3() + Vec3::splat(0.5) + n * 0.5;
                let (at, own) = self.onto_surface(start, n, lacks)?;
                let middle = (key * BRICK).as_vec3() + Vec3::splat(0.5 * BRICK as f32);
                let off = at.distance(middle) * s;
                out.push(Sample {
                    at: at * s,
                    out: own,
                    voxel,
                    material,
                    tone,
                    off,
                });
            }
        }
        Some(out.into_boxed_slice())
    }

    /// `start` (voxels) moved onto the smoothed surface, and the outward
    /// normal there (`face`'s if the field says nothing); none if it lacked
    /// a field, put on `lacks`.
    fn onto_surface(
        &self,
        start: Vec3,
        face: Vec3,
        lacks: &mut Vec<IVec3>,
    ) -> Option<(Vec3, Vec3)> {
        let mut p = start;
        for _ in 0..2 {
            let Some((sep, out)) = self.probe_made_only(p, lacks)? else {
                break;
            };
            p -= out * sep.clamp(-1.0, 1.0);
        }
        if p.distance(start) > 1.5 {
            p = start;
        }
        let out = self.probe_made_only(p, lacks)?.map_or(face, |(_, out)| out);
        Some((p, out))
    }
}
