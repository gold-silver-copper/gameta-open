//! One surveyed, grid-aligned stream; the lake and terrain families predate it.
use crate::range::{Range, Surface};
use glam::{Vec2, Vec2Swizzles, vec2};

const BLOCK: f32 = 256.;
const DEPTH: f32 = 0.55;
const CUT: f32 = 10.;
const FREEBOARD: f32 = 0.18;
#[cfg(test)]
const CORE: [f32; 3] = [-4., 0., 4.];
#[cfg(test)]
const BANKS: [f32; 4] = [-12., -8., 8., 12.];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub block: Vec2,
    pub source: Vec2,
    pub mouth: Vec2,
    grade: f32,
}

#[cfg(test)]
impl Reach {
    pub(crate) fn find(base: Range, launch: Vec2) -> Option<Self> {
        if !launch.is_finite() {
            return None;
        }
        let origin = (launch / BLOCK).floor() * BLOCK;
        // Exhaust the 1.5 km preference before looking farther out.
        for (radius, rings) in [(1500., 6_i32), (2560., 10)] {
            for ring in 0..=rings {
                let cells = (-ring..=ring).flat_map(|z| (-ring..=ring).map(move |x| (x, z)));
                for (x, z) in cells.filter(|&(x, z)| x.abs().max(z.abs()) == ring) {
                    let block = origin + vec2(x as f32, z as f32) * BLOCK;
                    let end = block + BLOCK;
                    let near = launch.distance(launch.clamp(block, end));
                    let far = (launch - block).abs().max((launch - end).abs()).length();
                    let shelf = Vec2::ZERO.clamp(block, end) / vec2(180., 375.);
                    // Heading isn't part of this API: reserve every launch direction.
                    if !(128. ..=radius).contains(&near)
                        || shelf.length_squared() < 1.
                        || (radius > 1500. && far <= 1500.)
                    {
                        continue;
                    }
                    if let Some(reach) = Self::shore(base, block, launch, radius) {
                        return Some(reach);
                    }
                }
            }
        }
        None
    }

    fn shore(base: Range, block: Vec2, launch: Vec2, radius: f32) -> Option<Self> {
        let mut best = None;
        let mut length = 0.;
        let first = if base.seed & 1 == 0 { Vec2::X } else { Vec2::Y };
        for axis in [first, first.yx()] {
            let side = axis.yx();
            for row in (32..=224).step_by(16) {
                let start = block + side * row as f32;
                let mut wet = base.base_bed(start + axis * 32.) <= -DEPTH;
                for col in (48..=224).step_by(16) {
                    let end = start + axis * col as f32;
                    let next = base.base_bed(end) <= -DEPTH;
                    if wet != next {
                        let dir = if next { axis } else { -axis };
                        for w in [0., -4., 4., -8., 8.] {
                            for d in [-4., 0., 4., 8., 12., 16., 20.] {
                                let mouth = end - axis * d + side * w;
                                if let Some(reach) =
                                    Self::fit(base, block, mouth, dir, launch, radius)
                                {
                                    let distance = reach.source.distance(reach.mouth);
                                    if distance > length {
                                        best = Some(reach);
                                        length = distance;
                                    }
                                    if length >= 80. {
                                        return best;
                                    }
                                }
                            }
                        }
                    }
                    wet = next;
                }
            }
        }
        best
    }

    fn fit(
        base: Range,
        block: Vec2,
        mouth: Vec2,
        dir: Vec2,
        launch: Vec2,
        radius: f32,
    ) -> Option<Self> {
        let inset = |p: Vec2| {
            let q = p - block;
            q.min_element() >= 32. && q.max_element() <= BLOCK - 32.
        };
        let side = dir.yx();
        let h = |p: Vec2, w: f32| base.base_bed(p + side * w);
        let core = |p| {
            CORE.into_iter()
                .map(|w| h(p, w))
                .fold(f32::NEG_INFINITY, f32::max)
        };
        let pair = |p, w: f32| h(p, w).min(h(p, -w));
        let dry = |p| h(p, 0.).min(pair(p, 4.)).min(pair(p, 8.));
        if !inset(mouth) || core(mouth) > CUT - DEPTH || h(mouth, 0.) > 1.5 {
            return None;
        }
        // Require an uncarved lane to widen into a lake beyond the zero-level mouth.
        for d in (4..=24).step_by(4) {
            let p = mouth + dir * d as f32;
            if core(p) > -DEPTH || (d == 24 && BANKS.into_iter().any(|w| h(p, w) > -DEPTH)) {
                return None;
            }
        }
        let (mut low, mut high) = (0.015_f32, 0.48_f32);
        let mut longest = None;
        for m in (4..=80).step_by(4) {
            let d = m as f32;
            let source = mouth - dir * d;
            let cap = source - dir * 4.;
            let back = source - dir * 8.;
            if !inset(back) {
                break;
            }
            // Intersect permitted grades one cross-section at a time. Longer
            // reaches include these same constraints; stop at the first conflict.
            let bed = core(source);
            low = low.max((bed + DEPTH - CUT) / d);
            high = high.min((pair(source, 8.) - FREEBOARD) / d);
            if low > high || pair(source, 12.) < FREEBOARD {
                break;
            }
            if m >= 24 && source.distance(launch) <= radius {
                // A dry end cap and a shallower cut ease the spring into the hillside.
                let lo = low.max((bed + DEPTH - 3.) / d);
                let hi = high.min((dry(cap) - FREEBOARD) / d);
                if lo <= hi
                    && pair(cap, 12.) >= FREEBOARD
                    && dry(back).min(pair(back, 12.)) >= FREEBOARD
                {
                    let grade = lo + (hi - lo) * 0.65;
                    longest = Some(Self {
                        block,
                        source,
                        mouth,
                        grade,
                    });
                }
            }
        }
        longest
    }
}

impl Reach {
    /// Positive inside the fixed stream mesh, negative on the outer rings.
    pub fn edge(self, p: Vec2) -> f32 {
        let q = p - self.block;
        q.min_element().min(BLOCK - q.max_element())
    }

    pub(crate) fn surface(self, land: Range, p: Vec2) -> Option<Surface> {
        let mut s = self.facet(land, p)?;
        // Blend contact and ridge wind back to the continuous hillside in
        // the uncut collar. The rendered stream retains its 4 m facets.
        let q = p - self.block;
        let edge = self.edge(p);
        if edge < 8. && (q * 0.25).fract() != Vec2::ZERO {
            let t = edge / 8.;
            let base = land.base_bed(p);
            s.bed = base + (s.bed - base) * t * t * (3. - 2. * t);
        }
        Some(s)
    }

    pub(crate) fn facet(self, land: Range, p: Vec2) -> Option<Surface> {
        let q = p - self.block;
        if q.min_element() < 0. || q.max_element() > BLOCK {
            return None;
        }
        let delta = self.mouth - self.source;
        let len = delta.abs().max_element();
        let dir = delta / len;
        let phase = land.scatter(self.block) * std::f32::consts::TAU;
        // Vertices sit on the 4 m grid, so |w| is 0, 4 or 8 across the reach.
        let vertex = |p| {
            let s: Vec2 = self.mouth - p;
            let (d, w) = (s.dot(dir), s.dot(dir.yx()));
            let water = if w.abs() <= 8. && d <= len + 4. {
                d.clamp(0., len) * self.grade
            } else {
                0.
            };
            let base = land.base_bed(p);
            // An alternating deep cut and low gravel bar widen the stream
            // on one side at a time. Keep the full 8 m lane and dry banks.
            if !(0. ..=len).contains(&d) || w.abs() > 8. {
                return vec2(base, water);
            }
            let bend = (d * 0.185 + phase).sin() * (d.min(len - d) / 4.).clamp(0., 1.);
            let outside = (bend * w.signum()).max(0.);
            let target = if w.abs() <= 4. {
                let pool = if w == 0. { 0.5 } else { 1.6 * outside };
                water - DEPTH - pool
            } else {
                // Cut a shelf into the bank, never fill a depression.
                base + (water + FREEBOARD - base).min(0.) * outside.sqrt()
            };
            let bed = base.min(target.max(base - CUT));
            vec2(bed, water)
        };
        let uv = q * 0.25;
        let cell = uv.floor();
        let f = uv - cell;
        let lo = self.block + cell * 4.;
        let a = vertex(lo);
        let h = if f == Vec2::ZERO {
            a
        } else if f.x >= f.y {
            a * (1. - f.x) + vertex(lo + 4. * Vec2::X) * (f.x - f.y) + vertex(lo + 4.) * f.y
        } else {
            a * (1. - f.y) + vertex(lo + 4.) * f.x + vertex(lo + 4. * Vec2::Y) * (f.y - f.x)
        };
        Some(Surface {
            bed: h.x,
            water_y: h.y,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3Swizzles;

    #[test]
    fn surveyed_stream_is_continuous_downhill_and_opens_into_its_lake() {
        for seed in 47..=49 {
            let base = Range::new(seed);
            let launch = crate::summit::perched(base).pos.xz();
            let land = base.survey(launch);
            assert!(land.reach.is_some(), "no viable reach for seed {seed}");
            let Some(r) = land.reach else { continue };
            assert_eq!(land.reach, base.survey(launch).reach);
            // Even between grid vertices, joining the uncut hillside must
            // not introduce a step at the edge of the surveyed block.
            for i in 0..64 {
                let t = 4. * i as f32 + 2.;
                for edge in [vec2(t, 0.), vec2(t, BLOCK), vec2(0., t), vec2(BLOCK, t)] {
                    let p = r.block + edge;
                    assert!((land.bed(p) - base.bed(p)).abs() < 0.001);
                }
            }
            let len = r.source.distance(r.mouth);
            let dir = (r.mouth - r.source) / len;
            let side = vec2(dir.y, dir.x);
            assert!(!land.surface(r.source - dir * 4.).wet());
            let mut last = f32::INFINITY;
            for step in 0..=((len + 24.) * 4.) as i32 {
                let d = step as f32 * 0.25;
                let p = r.source + dir * d;
                let level = land.surface(p).water_y;
                assert!(level <= last + 0.00001 && (level > 0.) == (d < len));
                last = level;
                for w in CORE {
                    let s = land.surface(p + side * w);
                    assert!(s.water_y - s.bed > 0.3);
                }
                if d <= len - 4. {
                    assert!(!land.surface(p + side * 8.).wet());
                    assert!(!land.surface(p - side * 8.).wet());
                }
                for q in [p, (p / 4.).floor() * 4. + 2.] {
                    let a = land.surface(q - vec2(0.0005, -0.0005));
                    let b = land.surface(q + vec2(0.0005, -0.0005));
                    assert!((a.bed - b.bed).abs() < 0.02 && (a.water_y - b.water_y).abs() < 0.002);
                }
            }
            for w in CORE {
                let p = r.mouth + dir * 4. + side * w;
                assert!(base.surface(p).wet() && land.bed(p) == base.bed(p));
            }
        }
    }
}
