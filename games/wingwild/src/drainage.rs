//! The Stair: x measures distance downstream. A cross section owns the
//! level of both forks; the gravel divide never needs its own water table.
use crate::range::{Range, Surface};
use glam::{FloatExt, Vec2, vec2};
use std::cell::Cell;

#[path = "caldera.rs"]
pub mod caldera;
#[path = "incision.rs"]
pub(crate) mod incision;
#[path = "lakes.rs"]
pub mod lakes;
use incision::{Catchment, beds};

/// A sealed survey. Its height field is identified by just the seed and
/// the authored/generated choice. Expose the geography for reading without
/// letting a copied Vale acquire different terrain under that same key.
#[derive(Clone, Copy)]
pub struct Vale(Survey);

impl std::ops::Deref for Vale {
    type Target = Survey;
    fn deref(&self) -> &Survey {
        &self.0
    }
}

#[derive(Clone, Copy)]
pub struct Survey {
    pub(crate) generated: Option<crate::world::Profile>,
    pub(crate) crust: crate::crust::Crust,
    // The northern current needs the same warp noise as the bed.
    seed: u32,
    phase: f32,
    shift: f32,
    bend: f32,
    head: f32,
    ridges: Ridges,
    headwater_offset: f32,
    lake_shapes: Vec2,
    bar_span: f32,
    gorge_turns: Vec2,
    /// World xz of the sea gate, looking downstream along +X.
    pub gate: Vec2,
    fan: f32,
    /// The volcano beyond the gate and the hollow in the south-west.
    pub fire: caldera::Fire,
}

#[derive(Clone, Copy)]
enum Formation {
    Cirque,
    Needles,
    Fault,
}

#[derive(Clone, Copy)]
struct Ridges {
    form: Formation,
    bearing: f32,
    gap: f32,
    dominant: f32,
    depth: f32,
    dip: f32,
    frequency: f32,
    shoulder: f32,
}

// The launch stroke starts in sheltered air. Allow for the crosswind
// encountered over the lip before the eagle reaches cruise airspeed.
#[cfg(test)]
pub const YAW: f32 = -0.085;
const LIP: f32 = -448.;
const TOE: f32 = -432.;
// Even the southernmost glacier lies beyond this gap between the
// Mirror chain and the drowned trough. No hollow or lake overlay here.
const FAR_NORTH: f32 = -15000.;

fn hill(t: f32) -> f32 {
    (1. - t * t).max(0.).powi(2)
}

// One direct-mapped lattice per worker, bounded to 65,536 entries (~1.5 MiB).
// The main thread reuses corners under moving wings and wildlife; the
// terrain worker also reuses the overlap between successive 32 m snaps.
const BITS: u32 = 16;
#[derive(Clone, Copy)]
struct Sample {
    seed: u32,
    generated: bool,
    key: [u32; 2],
    heights: Vec2,
}
struct Lattice(Vec<Cell<Option<Sample>>>);
thread_local! {
    static LATTICE: Lattice = Lattice(vec![Cell::new(None); 1 << BITS]);
}
impl Lattice {
    fn sample(&self, seed: u32, generated: bool, p: Vec2, read: impl FnOnce(Vec2) -> Vec2) -> Vec2 {
        // Use high bits so the coarse power-of-two rings spread out too.
        // Only the full key can match. Even a collision costs just a miss.
        let hash = (p.x as i32 as u32).wrapping_mul(0x9e37_79b9)
            ^ (p.y as i32 as u32).wrapping_mul(0x517c_c1b7);
        let Some(slot) = self.0.get((hash >> (32 - BITS)) as usize) else {
            return read(p);
        };
        let key = p.to_array().map(f32::to_bits);
        if let Some(entry) = slot.get()
            && entry.key == key
            && entry.seed == seed
            && entry.generated == generated
        {
            return entry.heights;
        }
        let heights = read(p);
        slot.set(Some(Sample {
            seed,
            generated,
            key,
            heights,
        }));
        heights
    }
}

/// The metre mesh's diagonal is shared by feet, wood, wind and water.
fn interpolate(p: Vec2, sample: impl Fn(Vec2) -> Vec2) -> Surface {
    let q = p.floor();
    let f = p - q;
    let s = if f == Vec2::ZERO {
        sample(q)
    } else {
        let side = if f.x >= f.y { Vec2::X } else { Vec2::Y };
        sample(q) * (1. - f.max_element())
            + sample(q + side) * (f.x - f.y).abs()
            + sample(q + 1.) * f.min_element()
    };
    Surface {
        bed: s.x,
        water_y: s.y,
    }
}

impl Vale {
    #[cfg(test)]
    pub fn new(r: Range) -> Self {
        Self::survey(r.seed, false)
    }

    pub fn generated(seed: u32) -> Self {
        Self::survey(seed, true)
    }

    fn survey(seed: u32, generated: bool) -> Self {
        let r = Range::new(seed);
        let n = |k| r.scatter(vec2(441., k));
        let gate = vec2(3320. + 260. * n(5.), -1190. + 510. * n(6.));
        Self(Survey {
            seed,
            generated: generated.then(|| crate::world::Profile::new(r)),
            crust: crate::crust::Crust::new(r),
            phase: n(1.) * std::f32::consts::TAU,
            shift: 80. * n(2.) - 40.,
            bend: 68. + 57. * n(3.),
            head: 208. + 23. * n(4.),
            ridges: {
                let style = n(71.);
                Ridges {
                    form: if style < 0.33 {
                        Formation::Cirque
                    } else if style < 0.67 {
                        Formation::Needles
                    } else {
                        Formation::Fault
                    },
                    bearing: 0.78 * n(72.) - 0.39,
                    gap: 95. + 185. * n(73.),
                    dominant: if n(74.) < 0.5 { -1. } else { 1. },
                    depth: 1460. + 470. * n(75.),
                    dip: 0.94 * n(76.) - 0.47,
                    frequency: (195. + 230. * n(77.)).recip(),
                    shoulder: 160. + 235. * n(78.),
                }
            },
            headwater_offset: 25. + 340. * n(8.),
            lake_shapes: vec2(n(9.), n(10.)),
            bar_span: 74. + 78. * n(11.),
            gorge_turns: vec2(340. * n(12.) - 170., 250. * n(13.) - 125.),
            gate,
            fan: 0.8 + 0.4 * n(7.),
            fire: caldera::Fire::new(r, gate),
        })
    }

    /// World xz of the main thread. The first dogleg turns around the
    /// cedar moraine; the second doubles back behind the cathedral wall.
    pub fn river(self, x: f32) -> Vec2 {
        self.outlet(x)
    }

    fn upper(self, x: f32) -> Vec2 {
        // Finish the headwater swing before the shader's white combs.
        // The two signed turns below the groves can form an S or a bow;
        // both die out before the red tributary's narrow lake entrance.
        let z = -642. + self.shift - self.headwater_offset * (1. - x.smoothstep(-906., -465.))
            + 92. * hill((x + 137.) / 247.)
            - 93. * x.smoothstep(80., 390.)
            - 190. * x.smoothstep(420., 1040.)
            + self.gorge_turns.x * hill((x - 650.) / 275.)
            + self.gorge_turns.y * hill((x - 995.) / 260.)
            + 26. * (0.018 * x + self.phase).sin()
            + 81. * (x * 0.006).sin() * x.smoothstep(1030., 1350.);
        vec2(x, z)
    }

    /// The secondary thread rejoins the trunk above and below each bar.
    pub fn fork(self, x: f32) -> Vec2 {
        self.river(x) + Vec2::Y * self.split(x)
    }

    fn split(self, x: f32) -> f32 {
        // Widen away from the cedars. The second bar carries the grove at 258.
        self.bar_span * hill((x + 65.) / 251.) + 74. * hill((x - 213.) / 111.)
    }

    /// Two lobes of the old stand, then the outlying grove at the narrows.
    pub fn stands(self) -> [Vec2; 3] {
        let a = self.river(-98.) - Vec2::Y * 195.;
        [a, a + vec2(-104., -63.), self.fork(258.) + Vec2::Y * 73.]
    }

    pub fn stand(self, p: Vec2) -> f32 {
        if self.generated.is_some() {
            return 0.;
        }
        if p.x.abs() > 418. || !(-1100. ..-260.).contains(&p.y) {
            return 0.;
        }
        let [a, b, c] = self.stands();
        let lobe = |q: Vec2, r: Vec2| 1. - ((p - q) / r).length_squared().smoothstep(0.17, 1.);
        lobe(a, vec2(151., 124.))
            .max(lobe(b, vec2(111., 90.)))
            .max(lobe(c, vec2(112., 79.)))
    }

    pub fn lookout(self) -> Vec2 {
        self.river(-250.) - vec2(0., 164.)
    }

    /// A remnant of the high shelf behind the Falls. The breach, the two
    /// abutments and the freestanding roof in arch.rs use one local frame.
    pub(crate) fn window(self) -> Vec2 {
        vec2(-506., -1136. + self.shift)
    }

    pub fn bare(self, p: Vec2) -> bool {
        if (p - self.window()).abs().cmple(vec2(139., 91.)).all() {
            return true;
        }
        // No boughs across the rock or the narrow return lane, nor on
        // the lava and tide of the volcano.
        if self.gorge_strength(p) > 0.5 || self.fire.site(p).is_some_and(caldera::Site::barren) {
            return true;
        }
        if p.x > 1650. {
            // Bare rock on the exposed prows and stacks; keep the inland
            // shoulders wooded without doing a second terrain query.
            let q = p - self.gate;
            return ((q - vec2(153., -51.)) / vec2(646., 487.)).length_squared() < 1.;
        }
        let q = p - self.lookout();
        (q / vec2(39., 29.)).length_squared() < 1.
            || ((p.x + 439.).abs() < 24. && (p.y - self.river(p.x).y).abs() < 170.)
            || ((355. ..1100.).contains(&p.x) && (p.y - self.river(p.x).y).abs() < 155.)
    }

    // A resistant bed runs back into the cedar moraine. Its exposed end
    // breaks across the grain, then steepens below the weathered rim.
    // Let the existing hillside bury the rock where they meet, rather
    // than cutting a level clearing into a mound.
    fn caprock(self, p: Vec2, bed: f32, cut: f32, sand: f32) -> f32 {
        let center = self.lookout();
        let q = p - center;
        if q.length_squared() >= 110. * 110. {
            return bed;
        }
        // Retain the low bank through the shoreline triangles. Only the
        // dry upland changes from the gravel foot to exposed rock.
        let dry = cut.smoothstep(12., 38.);
        let gravel = 61. * hill(q.length() / 81.) * (1. - dry);
        let axis = (self.river(-395.) - center).normalize();
        let out = q.dot(axis);
        let side = q.perp_dot(axis);
        let back = (-out - 8.).max(0.);
        let flank = ((side + 0.23 * back).abs() - 9.).max(0.);
        let face = (out + 0.012 * side * side - 8.).max(0.);
        let drop = face * (1.1 + 1.9 * face.smoothstep(1., 13.))
            + 0.032 * back * back
            + 0.071 * flank * flank;
        let rock = 194. - drop + 4. * sand * drop.smoothstep(3., 32.);
        bed + gravel + dry * (rock - bed).max(0.)
    }

    // The river once flowed through the joint behind the Falls. Its old
    // gravel bed runs between two fins; they are offset along the fault,
    // not a pair of matching piers. Talus fans bury the feet of the fins.
    fn breach(self, p: Vec2, bed: f32, cut: f32, rough: f32, veins: f32) -> f32 {
        let q = p - self.window();
        let a = q.abs();
        if a.x >= 282. || a.y >= 274. || cut <= 42. {
            return bed;
        }
        let w = (1. - a.x.smoothstep(131., 282.))
            * (1. - a.y.smoothstep(87., 274.))
            * cut.smoothstep(42., 113.);
        let joint = 18. * (rough - 0.5) + 7. * (veins - 0.5);
        let flank = (q.x + 0.15 * q.y + joint).abs();
        let spur = (q.y - 0.33 * q.x + joint).abs();
        let foot = 0.56 * (flank - 19.).max(0.) + 0.19 * (-q.y).max(0.);
        let blade = flank.smoothstep(43., 85.) * (1. - spur.smoothstep(36., 182.));
        let height = 157. + 0.52 * q.x + 55. * rough + 22. * veins;
        let mut h = 203. + foot + 0.48 * joint + blade * height;
        h += blade * 0.85 * beds(h, q.x * 0.38 + joint, 32.);
        // Even the far corners of the tilted roof disappear into rock.
        let root =
            383. - 2.7 * (a.x - crate::arch::HALF_WIDTH).abs() - 1.7 * (a.y - 62.).max(0.) + joint;
        bed.lerp(h.max(root), w)
    }

    // Level shelves for both lakes and the plunge pool. Two low riffles
    // punctuate the longer reaches. Keep the high sill on 16 m ring lines.
    fn level(self, x: f32) -> f32 {
        78. + (self.head - 78.) * (1. - ((x - LIP) / (TOE - LIP)).clamp(0., 1.))
            - 19. * x.smoothstep(-330., 440.)
            - 7. * x.smoothstep(120., 182.)
            - 29. * x.smoothstep(350., 1150.)
            - 5. * x.smoothstep(881., 950.)
            - 18. * x.smoothstep(1690., 2010.)
    }

    /// The outer chutes hang on the sill longer than the main tongue.
    /// Warp only inside the drop; both ends and the far abutments stay put.
    fn chute(self, x: f32, across: f32) -> f32 {
        let t = ((x - LIP) / (TOE - LIP)).clamp(0., 1.);
        let fold = (across * 0.107 + self.phase).sin();
        (self.head - 78.)
            * t
            * (1. - t)
            * (0.39 + 0.27 * fold)
            * (1. - across.abs().smoothstep(66., 98.))
    }

    // Signed distance to the nearest flume. Broad noses emerge above the
    // lip, then taper at different rates; the third rib drowns halfway down.
    fn ribs(self, r: Range, p: Vec2, across: f32, depth: f32) -> f32 {
        let t = (p.x - LIP) / (TOE - LIP);
        let upper = p.x.smoothstep(LIP - 35., LIP - 3.);
        let lower = 1. - p.x.smoothstep(TOE - 2., TOE + 19.);
        let v = t.clamp(0., 1.);
        let fissure = r.noise(p * vec2(0.31, 0.17)) - 0.5;
        let bend = (self.phase + 3.9 * v).sin();
        let z = across + 3.2 * fissure + 2.7 * bend;
        let main = (z - 4. + 5. * v).abs() - (15. + 6. * v + 2. * bend);
        let far = (z + 48. - 9. * v).abs() - (6. + 5. * v);
        let near = (z - 51. - 6. * v).abs() - (10. - 5. * v + 2. * bend);
        let seam = (z + 24. + 3. * bend).abs() - (4.8 - 8. * v);
        let gap = main.min(far).min(near).min(seam);
        let crag = (gap * 1.35 + 2.5 * fissure).min(13. + 6. * bend + 4. * fissure);
        let shoulder = 1. - across.abs().smoothstep(76., 105.);
        (depth + crag).max(0.) * shoulder * upper * lower
    }

    /// Cache only the two static heights, before triangle interpolation.
    /// All moving water (tide, waves) is added later by `Range::surface`.
    pub fn surface(self, r: Range, p: Vec2) -> Surface {
        let sample = |v| {
            let s = self.vertex(r, v);
            vec2(s.bed, s.water_y)
        };
        let generated = self.generated.is_some();
        // A standalone survey can pass a plain Range to its Vale. Only
        // canonical worlds have all terrain inputs fixed by seed and mode.
        if self.seed == r.seed
            && !r.canyon
            && !r.ocean
            && r.vale
                .is_some_and(|v| v.seed == r.seed && v.generated.is_some() == generated)
            && let Ok(value) = LATTICE
                .try_with(|grid| interpolate(p, |v| grid.sample(r.seed, generated, v, sample)))
        {
            return value;
        }
        interpolate(p, sample)
    }

    fn vertex(self, r: Range, p: Vec2) -> Surface {
        if let Some(world) = self.generated {
            return world.surface(r, p);
        }
        self.crust.shape(r, p, self.drainage(r, p))
    }

    fn drainage(self, r: Range, p: Vec2) -> Surface {
        if p.x < -38000. {
            return crate::west::surface(r, p, || self.valley(r, p));
        }
        let weight = self.gorge_strength(p);
        let local = if weight > 0. {
            self.tributary(r, p, weight)
        } else {
            self.trunk(r, p)
        };
        crate::provinces::shape(r, p, local)
    }

    fn trunk(self, r: Range, p: Vec2) -> Surface {
        if p.x <= 1650. {
            return self.valley(r, p);
        }
        // Finish transferring the channel while both beds still use the
        // same centre and stage. Give the outer mountains a longer apron.
        let apron = (p.y + 980.).abs().smoothstep(240., 1220.);
        let weight = p.x.smoothstep(1650., 1810. + 580. * apron);
        let lower = self.estuary(r, p);
        if weight >= 1. {
            return lower;
        }
        let upper = self.valley(r, p);
        Surface {
            bed: upper.bed + weight * (lower.bed - upper.bed),
            water_y: upper.water_y + weight * (lower.water_y - upper.water_y),
        }
    }

    /// The red beds drain towards -Z. Keep the last reach straight into
    /// the lake and turn out into a wider amphitheatre above the high arch.
    pub fn gorge_axis(self, z: f32) -> f32 {
        let bend = 36. * (z * 0.0047 + self.phase).sin() + 12. * (z * 0.011 - self.phase).sin();
        1442. + bend * z.smoothstep(-490., -210.) * (1. - z.smoothstep(470., 780.))
    }

    pub fn gorge_stage(self, z: f32) -> f32 {
        self.level(1442.) + 0.01 * (z + 510.).clamp(0., 1240.)
    }

    /// Spatial weight shared with habitat. The inner 140 m includes
    /// the entire 108 m rock half-span, lateral drift across its thickness
    /// (< 8 m) and a buffer beyond maximum bough reach on both sides.
    pub fn gorge_strength(self, p: Vec2) -> f32 {
        if self.generated.is_some() {
            return 0.;
        }
        if (p.x - 1442.).abs() >= 350. || !(-870. ..1300.).contains(&p.y) {
            return 0.;
        }
        let z = p.y;
        let w = (p.x - self.gorge_axis(z)).abs();
        // A narrow tongue overlaps deep water well inside the lake.
        // Only flare into full walls clear of the old shoreline.
        let open = z.smoothstep(-565., -340.);
        let near = 27. + 113. * open;
        let far = 53. + 247. * open;
        if w >= far {
            return 0.;
        }
        let mouth = if z < -550. {
            (z - self.river(1442.).y).smoothstep(88., 142.)
        } else {
            1.
        };
        mouth * (1. - w.smoothstep(near, far)) * (1. - z.smoothstep(1040., 1300.))
    }

    // Cut the terraces directly into the Vale lattice. No second terrain
    // mesh or sea-level plane; all depths including the confluence are
    // interpolated on the same metre triangles as the other lakes.
    fn tributary(self, r: Range, p: Vec2, weight: f32) -> Surface {
        let z = p.y;
        let w = p.x - self.gorge_axis(z);
        let a = w.abs();
        let stage = self.gorge_stage(z);
        let fold = r.noise(p * vec2(0.012, 0.007)) - 0.5;
        let grain = r.noise(p * 0.049) - 0.5;
        let pool = hill((z - 873.) / 154.);
        let nose = (z - 893.).max(0.);
        let d = vec2(w, nose).length();
        let shore = d - (19. + 6. * fold + 46. * pool + 1.8 * grain);
        let gravel = (0.32 * shore).clamp(-5., 6.) + grain + fold;
        // A worn stair: broad tread on one side of the bend, a succession
        // of close risers on the other. Leave both abutments buried.
        let open = z.smoothstep(-550., -345.);
        let bend = (w / 20.).clamp(-1., 1.) * (z * 0.016 + self.phase).sin();
        let face = d - 52. * pool + 13. * fold + 3. * grain + 5. * bend;
        let foot = 33. * face.smoothstep(35., 45.);
        let middle = 46. * face.smoothstep(55., 63.) + 49. * face.smoothstep(69., 76.);
        let rim = (45. + 30. * fold) * face.smoothstep(81., 90.);
        let mesa = (fold + 0.15).smoothstep(0.18, 0.48) * a.smoothstep(105., 165.);
        let wall = foot + middle + rim + (74. + 9. * grain) * mesa;
        let bed = stage + gravel + open * wall;
        let water_y = stage * (1. - shore.smoothstep(5., 20.));
        if weight >= 1. && open >= 1. {
            return Surface { bed, water_y };
        }
        let old = self.trunk(r, p);
        // In the lake only excavate, never fill. Hold the lake stage
        // wherever either bed is wet; bury it before the dry feather.
        let bed = bed.min(old.bed).lerp(bed, open);
        let water_y = water_y.max(old.water_y).lerp(water_y, open);
        Surface {
            bed: old.bed.lerp(bed, weight),
            water_y: old.water_y.lerp(water_y, weight),
        }
    }

    fn valley(self, r: Range, p: Vec2) -> Surface {
        let border = ((p - vec2(330., -582.)) / vec2(2250., 1800.))
            .abs()
            .max_element();
        if border >= 1.25 {
            if p.y < FAR_NORTH && r.vale.is_some() {
                return r.divide_surface(p);
            }
            let dry = Surface {
                bed: self.fire.hollow(p, r.base_bed(p)),
                water_y: 0.,
            };
            return lakes::surface(r, p, dry);
        }
        let x = p.x;
        let across = p.y - self.river(x).y;
        let d = across.abs();
        // Trade length for breadth independently on the two shelves.
        // The longest upper basin ends at -497, clear of the lip ribs.
        // Even the slender lower basin covers the 142 m mouth blend
        // on axis (23 + 145 m), and fades before the estuary handoff.
        let high = self.lake_shapes.x;
        let low = self.lake_shapes.y;
        let plunge = hill((x + 395.) / 126.);
        let gorge = x.smoothstep(270., 484.) * (1. - x.smoothstep(945., 1235.));
        let twist = (x * 0.031 + self.phase).sin();
        let breadth = 27.
            + 4. * twist
            + (82. + 156. * high) * hill((x + 829.) / 332. * (1. + 0.4 * high))
            + (145. + 72. * low) * hill((x - 1442.) / 335. * (1. + 0.4 * low))
            + 49. * plunge
            + 24. * hill((x + 467.) / 90.)
            - 11. * gorge;
        let delta = across - self.split(x);
        let bank = (d - breadth).min(delta.abs() - 17. - 3. * twist);
        let cut = (bank + 62. * (1. - x.smoothstep(-1370., -1180.))).max(-93.);
        let mut level = self.level(x);
        if (LIP..TOE).contains(&x) && d < 98. {
            level += self.chute(x, across);
        }
        // The lip stops at the two abutments. Spread its drop laterally
        // into talus rather than extruding a straight wall to the horizon.
        let shelf = 78. + (self.head - 78.) * (1. - x.smoothstep(-733., -325.));
        let blend = cut.smoothstep(5., 123.) * (1. - (x + 437.).abs().smoothstep(298., 420.));
        let terrace = level + (shelf - level) * blend;
        // A hanging valley high above the lower lake carries on north
        // through the saddle. Only erode well outside the wetted reaches.
        let pass = (1. - (x + 204.).abs().smoothstep(195., 424.))
            * (1. - p.y.smoothstep(-1280., -900.))
            * cut.smoothstep(150., 310.);
        let bench = terrace - (terrace - 62.).max(0.) * pass;
        let rough = r.noise(p * 0.009 + 8.2);
        let veins = r.noise(vec2(p.x + 0.41 * p.y, p.y - 0.41 * p.x) * 0.026);
        let sand = (rough - 0.5) * 2.7 + (veins - 0.5) * 1.4;
        let dry = cut.smoothstep(0., 69.);
        let mut bed = bench + 0.235 * cut.min(65.) + sand + dry * (18. * rough + 6. * veins);
        if cut > 0. {
            bed += dry * self.relief(r, p, cut, gorge, rough, veins);
        }
        if (LIP - 35. ..TOE + 19.).contains(&x) && d < 105. {
            bed += self.ribs(r, p, across, level - bed);
        }
        if (-800. ..-220.).contains(&x) && p.y < -810. {
            bed = self.breach(p, bed, cut, rough, veins);
        }
        if (x + 250.).abs() < 110. {
            bed = self.caprock(p, bed, cut, sand);
        }
        // Keep the nine footing vertices on the gentle crown. The aspect
        // here is also the first downhill bearing surveyed by the eagle.
        if p.length_squared() < 189. * 189. {
            let n = |k| r.scatter(vec2(442., k));
            let skew = 0.74 * n(1.) - 0.54;
            let out = -p.y + skew * p.x;
            let wing = p.x + skew * p.y;
            let run = (out - 1. - skew.abs()).max(0.);
            let pad = vec2(wing, out * 0.92).length();
            // One resistant rib runs out beside the drop. Vary which
            // side survives, from a narrow blade to a broad shoulder.
            let side = if n(2.) < 0.5 { -1. } else { 1. };
            let rib = hill((wing * side - 7. - 0.46 * run + sand) / (6. + 0.24 * run));
            let grade = (0.68 + 0.69 * n(3.)).lerp(0.22, rib * run.smoothstep(3., 21.));
            let lip = 318. + 92. * n(4.)
                - 0.24 * out
                - grade * run
                - (0.003 + 0.009 * n(5.)) * wing * wing
                + sand * pad.smoothstep(4., 19.);
            bed += (lip - bed) * (1. - pad.smoothstep(31., 173.));
        }
        let edge = border.smoothstep(1., 1.25);
        if edge > 0. {
            bed += (r.base_bed(p) - bed) * edge;
        }
        // Beyond the banks the water table is buried, not a floating
        // extension of either lake under the surrounding mountain chain.
        let water_y = level * (1. - cut.smoothstep(8., 53.)) * (1. - edge);
        lakes::surface(r, p, Surface { bed, water_y })
    }

    /// Follow +X from the lower lake to open water; the last bend aims
    /// through the breach. Hold the same bearing beyond the outer skerries.
    pub fn outlet(self, x: f32) -> Vec2 {
        if x <= 1810. {
            return self.upper(x);
        }
        let estuary = -998. + self.shift + (134. + self.bend) * x.smoothstep(1940., 2380.)
            - 172. * self.fan * x.smoothstep(2380., 2760.);
        let z = estuary + (self.gate.y - estuary) * x.smoothstep(2660., self.gate.x - 90.);
        if x < 1990. {
            let old = self.upper(x).y;
            return vec2(x, old + (z - old) * x.smoothstep(1810., 1990.));
        }
        vec2(x, z)
    }

    /// Marine fetch, independent of instantaneous wetness. The narrow
    /// opening admits swell farther inland than the lee of either cape.
    pub fn sea_exposure(self, p: Vec2) -> f32 {
        if self.generated.is_some() {
            return 0.;
        }
        let q = p - self.gate;
        let lee = q.y.abs().smoothstep(45., 285.);
        (q.x - 215. * lee).smoothstep(-165., 590.)
    }

    // Distance to the nearest channel, and to the outside of the floodplain.
    // Only the latter can raise hills: the trapped strips stay low and flat.
    fn channels(self, x: f32, z: f32, drift: f32) -> (f32, f32) {
        let fan = self.fan;
        let [north, south, inner] = self.arms(x);
        let lagoon = x.smoothstep(2650., 2930.) * (1. - x.smoothstep(2960., self.gate.x - 56.));
        let width = 32. + 22. * x.smoothstep(1950., 2830.) + 217. * fan * lagoon;
        let trunk = z.abs() - width;
        let cut = trunk
            .min((z + north).abs() - 26.)
            .min((z - south).abs() - 23.)
            .min((z - inner).abs() - 16.);
        let outer = trunk.min((-z - north - 26.).max(z - south - 23.));
        (cut + drift, outer + drift)
    }

    fn estuary(self, r: Range, p: Vec2) -> Surface {
        let q = p - self.gate;
        let fetch = self.sea_exposure(p);
        let floor = -14. - 38. * fetch;
        // Beyond the continental shelf, drowned ridges occasionally crest
        // the surface. Quiet open sea usually needs just one noise sample.
        if q.x > 950. {
            return Surface {
                bed: self.fire.volcano(p, floor, || self.islands(r, p, floor)),
                water_y: 0.,
            };
        }
        let z = p.y - self.outlet(p.x).y;
        let fold = r.noise(p * 0.0031 + 4.7);
        let grit = r.noise(vec2(p.x + 0.37 * p.y, p.y - 0.37 * p.x) * 0.031) - 0.5;
        let bar = r.noise(p * vec2(0.009, 0.016)) - 0.5;
        let drift = 19. * bar + 7. * grit;
        let (cut, outer) = self.channels(p.x, z, drift);
        let level = self.level(p.x);
        // Ripple the margins, not the thalwegs. Even the smallest side
        // thread has three metres to spare after the maximum bank warp.
        let texture = (2.8 * bar + 1.3 * grit) * cut.smoothstep(-8., 9.);
        let flats = (0.174 * cut).clamp(-12., 3.7) + texture;
        let inland = -q.x + 61. * (fold - 0.5) + drift;
        let coast = if q.x > -850. {
            let bays = r.noise(p * vec2(0.00054, 0.0013) + 13.);
            inland + q.y.abs().smoothstep(164., 840.) * (1350. * (bays - 0.5) + 132. * bar)
        } else {
            inland
        };
        let land = coast.smoothstep(-55., 12.);
        let hills = (outer + 67. * (fold - 0.5)).smoothstep(29., 536.)
            * (65. + 266. * fold + 44. * bar + 14. * grit)
            * (1. - 0.78 * p.x.smoothstep(1920., 2870.));
        let mut bed = level + flats + hills;
        if q.x > -850. {
            // A tilted resistant band across the mouth. Two unequally
            // eroded prows stand above a lower saddle behind the sea face.
            let back = coast + 0.16 * q.y.clamp(-360., 360.);
            let ridge = hill((back - 82.) / 319.);
            let tooth = hill((q.y + 212.) / 166.) * hill((back - 77.) / 138.);
            let horn = hill((q.y - 159.) / 125.) * hill((back - 127.) / 181.);
            let cap = ridge * (119. + 112. * fold) + 187. * tooth + 113. * horn;
            let flutes = 0.86 + 0.21 * (1. - (bar * 2.).abs()) + 0.13 * grit;
            bed += cap * flutes * cut.smoothstep(2., 67.) * q.x.smoothstep(-850., -445.);
            bed = floor + land * (bed - floor);
            bed = bed.max(self.stacks(q, drift, grit));
            if q.x > 490. {
                bed = bed.max(self.islands(r, p, floor));
            }
        }
        Surface {
            bed,
            water_y: level * (1. - cut.smoothstep(8., 53.)),
        }
    }

    // Wave-cut remnants: skewed facets, a steep waist and a sloping crown.
    // Keep clear slots between the detached fin, its splinter and the keep.
    fn stacks(self, q: Vec2, drift: f32, grit: f32) -> f32 {
        if !(64. ..750.).contains(&q.x) || q.y.abs() > 640. {
            return -60.;
        }
        let rock = |at: Vec2, axes: Vec2, height: f32| {
            let w = q - at + vec2(drift, -0.6 * drift);
            let u = vec2(w.x + 0.32 * w.y, w.y) / axes;
            let d = u.abs().max_element().max(0.77 * u.abs().element_sum());
            let crown = height * (0.97 - 0.23 * d - 0.14 * u.y + 0.08 * grit);
            (crown - (height + 88.) * d.smoothstep(0.39, 1.)).max(-60.)
        };
        // The north head of the outer stack and its detached twin bury
        // both ends of the bridge, even at full drift across the grain.
        let foot = Vec2::X * crate::arch::HALF_WIDTH;
        let arch = crate::arch::SEA;
        let fin = vec2(198., -133. * self.fan);
        rock(fin, vec2(72., 52.), 188.)
            .max(rock(fin + vec2(104., -63.), vec2(38., 32.), 87.))
            .max(rock(vec2(417., 262.), vec2(113., 157.), 233.))
            .max(rock(vec2(536., 122.), vec2(42., 55.), 134.))
            .max(rock(vec2(561., -392.), vec2(127., 104.), 109.))
            .max(rock(arch - foot, vec2(74., 78.), 211.))
            .max(rock(arch + foot, vec2(74., 78.), 190.))
    }

    /// Landing on the low crown. From the gate follow +X to its abeam
    /// point, then turn +Z across the shelf towards the split basalt sail.
    pub fn rookery_anchor(self) -> Vec2 {
        self.gate + vec2(2650. + 4. * self.shift, 550. + 3. * (self.bend - 96.))
    }

    fn rookery(self, r: Range, p: Vec2, d: Vec2, floor: f32) -> f32 {
        let radius = d.length();
        if radius >= 230. {
            return floor;
        }
        // The tilted crown stays above the summed swell and below the
        // tree line's lower limit. Even shuffling toes share this plane.
        let crown = 4.2 + 0.011 * d.y - 0.006 * d.x;
        if radius <= 32. {
            return crown;
        }
        let seam = r.noise(p * vec2(0.043, 0.019)) - 0.5;
        let fold = r.noise(p * 0.014) - 0.5;
        let notch = 17. * fold + 5. * seam;
        let beach = vec2(d.x + 0.28 * d.y, d.y * 0.78).length() + notch;
        let shingle = 2.9 + 1.2 * seam - 0.09 * (beach - 54.).max(0.);
        let shelf =
            crown.lerp(shingle, radius.smoothstep(32., 54.)) - 54. * beach.smoothstep(89., 141.);

        // Staggered blades above a common foot. Erosion cuts across
        // the dip; the shorter outlier breaks away at the waterline.
        let blade = |at: Vec2, axes: Vec2, height: f32| {
            let w = d - at;
            let u = vec2(w.x + 0.32 * w.y + notch, w.y - notch) / axes;
            let edge = u.abs().max_element().max(0.76 * u.abs().element_sum());
            let top = height * (0.89 + 0.27 * u.y.min(1.) + 0.19 * seam);
            top.lerp(floor, edge.smoothstep(0.36, 1.))
        };
        let sail = blade(vec2(104., 41.), vec2(51., 83.), 163. * self.fan)
            .max(blade(vec2(68., 124.), vec2(39., 57.), 108.))
            .max(blade(vec2(-71., 131.), vec2(26., 37.), 54.));
        shelf.max(sail).lerp(floor, radius.smoothstep(194., 230.))
    }

    fn islands(self, r: Range, p: Vec2, floor: f32) -> f32 {
        let q = p - self.gate;
        // Drown the old ridges under the entire apron and a spur back
        // to the open lane. Blend only outside the deep-water margin.
        let mut ridges = 1.;
        if (2100. ..3200.).contains(&q.x) && (-180. ..1030.).contains(&q.y) {
            let d = p - self.rookery_anchor();
            let dist = d.length_squared();
            if dist < 282. * 282. {
                return self.rookery(r, p, d, floor);
            }
            let spur = vec2(d.x, d.y.max(0.) + q.y.min(0.)).length();
            ridges = dist.sqrt().smoothstep(282., 380.) * spur.smoothstep(83., 172.);
        }
        // A broken hogback stands broadside beyond the stacks. Its high
        // end beckons through the gap; the lower end trails into reefs.
        let spine = q - vec2(1490., -730. * self.fan);
        let t = (spine.y / 565.).clamp(-1., 1.);
        let ridge = r.noise(p * vec2(0.00093, 0.00137));
        let back = hill((spine.x + 190. * t + 240. * (ridge - 0.5)) / 412.) * hill(t);
        if ridge <= 0.52 && back <= 0. {
            return floor;
        }
        let broken = r.noise(p * 0.0046) + 0.28 * r.noise(p * 0.018);
        let twin = 230. * hill((t + 0.31) / 0.37) + 161. * hill((t - 0.22) / 0.23);
        let island = back * (176. + twin) * (0.71 + 0.52 * broken);
        let relief = (ridge - 0.52).max(0.) * (232. + 421. * broken);
        let lane = q.y.abs().smoothstep(74., 428.);
        floor + island.max(relief) * lane * q.x.smoothstep(490., 1250.) * ridges
    }

    /// Two offset combs. The shorter one climbs back through the gaps
    /// in the first. Fold about the nearest tooth even at negative stations.
    fn arete(station: f32, back: f32, rock: f32) -> f32 {
        let tooth = |t: f32, d: f32| {
            let notch = (t - t.round()).abs();
            let crest = 1. - 1.38 * notch - 0.0024 * d.abs();
            crest.max(0.).powi(2)
        };
        let front = tooth(station, back + 130. * rock);
        let rear = tooth(0.73 * station + 0.46, back - 410.);
        (295. + 545. * front.max(0.79 * rear)) * (0.74 + 0.44 * rock)
    }

    /// A short riser under the main face; a long dip slope runs away
    /// behind it. The two beds break through at different angles.
    fn scarp(back: f32, tilt: f32) -> f32 {
        let foot = (back + 0.37 * tilt).smoothstep(-340., -245.);
        let face = back.smoothstep(-135., -24.);
        let crown = (580. + 0.51 * tilt - 0.66 * back.max(0.)).clamp(0., 785.);
        (154. * foot + crown * face) * (1. - back.smoothstep(405., 980.))
    }

    fn relief(&self, r: Range, p: Vec2, cut: f32, gorge: f32, rough: f32, veins: f32) -> f32 {
        let (x, z) = (p.x, p.y);
        let rock = r.noise(p * 0.0037 + 3.1);
        let spine = 1. - (2. * rock - 1.).abs();
        let warp = 71. * (rock - 0.5) + 22. * (rough - 0.5) + 8. * (veins - 0.5);
        let texture = 0.65 + 0.3 * spine + 0.19 * rough + 0.095 * veins;
        let m = self.ridges;
        // Use bank distance only at the toes. Letting the whole skyline
        // track the river would copy every dogleg into the high country.
        let toe = cut.smoothstep(106., 385.);
        let mut upland = 0.;
        if toe > 0. && z < -1000. {
            let depth = -z + 0.6 * warp;
            let side = x + 128. - m.bearing * (depth - 830.) + warp;
            let width = side.abs();
            let mass = 0.53 + 0.47 * (side * m.dominant).smoothstep(-290., 290.);
            let back = depth - m.depth - x * m.dip;
            let station = (x + warp + 0.32 * back) * m.frequency;
            let rise = match m.form {
                Formation::Cirque => {
                    // An ice scoop flaring out under an arcuate rim. Leave
                    // the breach broad even where the rim turns across it.
                    let rim = depth - m.depth - 315. + 0.00046 * side * side;
                    let bowl = rim.smoothstep(-530., 40.);
                    let breach = width.smoothstep(m.gap + 160., m.gap + 810.);
                    breach * bowl * (220. + 192. * rock + 132. * hill(rim / 470.))
                }
                Formation::Needles => {
                    width.smoothstep(m.gap, m.gap + 198.) * Self::arete(station, back, rock)
                }
                Formation::Fault => {
                    let tilt = x * m.dip + 86. * spine;
                    // Cuts transverse to the fault pull the cliff back into
                    // scalloped bays. Leave blades of rock between them.
                    let strike = side + 0.23 * back + 0.4 * warp;
                    let fault = r.noise(vec2(strike * 0.0027, 19. + self.phase));
                    let chute = (2. * fault - 1.).abs();
                    let ledge = back + 250. * (chute - 0.48) + 43. * (rough - 0.5);
                    let notch = 1. - chute.smoothstep(0.03, 0.36);
                    width.smoothstep(m.gap, m.gap + 245.)
                        * Self::scarp(ledge, tilt)
                        * (1. - 0.34 * notch)
                }
            };
            let apron = 36. + width.smoothstep(m.gap, m.gap + 570.) * (37. + 74. * rock);
            upland = (-z).smoothstep(1000., 1360.) * (apron + mass * rise);
        } else if toe > 0. && z > -530. {
            // Back ridge fans into two offset shoulders. Keep the west
            // spur clear of the sightline to the lip, the east of the fork.
            let flank = x + warp - m.dip * z;
            let run = z - m.shoulder + m.bearing * x;
            let trail = (x + 0.085 * z).abs();
            let lane = trail.smoothstep(68., 184. + (-z).max(0.) * 0.42);
            let west = (x - 0.78 * z).smoothstep(-310., -85.);
            let clear = lane * (1. - west).max(x.smoothstep(44., 181.));
            let wing = clear.lerp(1., z.smoothstep(0., 247.));
            let rim = flank.abs() - m.shoulder - 0.23 * run;
            let crest = match m.form {
                Formation::Cirque => 290. * hill(rim / 490.) * hill(run / 830.),
                Formation::Needles => 0.72 * Self::arete(run * m.frequency, rim, rock),
                Formation::Fault => 0.69 * Self::scarp(rim, m.dip * run),
            };
            let mass = 0.55 + 0.45 * (m.dominant * flank).smoothstep(-210., 210.);
            upland = z.smoothstep(-530., -240.) * wing * (98. + 121. * spine + mass * crest);
        }
        // The cut bank exposes the same leaning beds as the headwall.
        // Erode back into the outside turns, following the joints rather
        // than offsetting two copies of the watercourse. Leave the old
        // bottom intact through both forks and the landing beaches.
        let mut wall = 0.;
        if gorge > 0. && cut < 465. {
            let old = (cut + 0.44 * warp).smoothstep(4., 129.)
                * (1. - cut.smoothstep(229., 465.))
                * (210. + 128. * rock);
            let bed = x - m.dip * z + 0.53 * warp;
            let side = Catchment::new(bed / 224., cut / 291.);
            let slot = side.cut * cut.smoothstep(33., 115.);
            let fin = (1. - (cut - 177. - 0.5 * warp).abs() / 133.).max(0.);
            let spur = old * (1. - 0.66 * slot) + fin * (149. * side.side + 14. * veins);
            let layer = beds(spur, 0.29 * x - 0.19 * z + 0.27 * warp, 36.);
            wall = gorge * (spur + 0.71 * layer * spur.smoothstep(37., 118.));
        }
        // Split remnants of the cap on the far side of the plunge. The
        // resistant flow recedes by blocks, with a gentler apron of broken
        // material downslope. Don't continue the vertical sill across the
        // viewer's line to the crest or into the approach over the pool.
        if (-708. ..-378.).contains(&x) && (18. ..290.).contains(&cut) {
            let back = -x + LIP + 0.41 * warp;
            let joint = z + 0.34 * x + 0.23 * warp;
            let crack = (joint / 63. - (joint / 63.).round()).abs();
            let face = back - 25. * (1. - crack.smoothstep(0., 0.29));
            let span = (-x).smoothstep(378., 439.) * x.smoothstep(-708., -542.);
            let col = cut.smoothstep(18., 78.) * (1. - cut.smoothstep(170., 290.));
            let rib = 53. * face.smoothstep(-42., -26.) + 47. * face.smoothstep(-15., 8.);
            let ledge = (rib + 25. * crack + 9. * veins - 0.44 * back.max(0.)).max(0.);
            let far = (-z - 642. + self.shift).smoothstep(28., 86.);
            wall += far * span * col * ledge;
        }
        let moraine = 64. * hill((z + 779. - warp) / 201.) * hill((x + 95.) / 292.);
        // The valley predates the last uplift. Ice breaching the tilted
        // block left cirques high on the wall. Modern streams incise well
        // below their lips and cut through the scree to the river terrace.
        if z < -1080. && toe > 0. {
            let up = -z - 910. - m.dip * x;
            let strike = x - m.bearing * up + 0.48 * warp;
            let joint = r.noise(vec2(strike * 0.00182, up * 0.00066) + 18.4);
            let interval = 486. + m.gap;
            let channel = Catchment::new((strike + 211. * joint) / interval, up / interval);
            let head = (m.depth - 900. + 276. * joint) / interval;
            let bowl = channel.scoop(up / interval, head);
            let exposed = (-z).smoothstep(1080., 1460.);
            let high = upland.smoothstep(238., 495.);
            let divide = (channel.side * 2.).powi(2);
            let lip = (up / interval - head + 0.28).smoothstep(-0.32, -0.06);
            let ice = bowl * (0.24 + 0.43 * lip);
            let torrent = channel.cut * (0.69 - 0.29 * lip);
            let rock_face = upland * (1. - ice.max(torrent));
            // A later fault splays at the crest, bringing isolated horns
            // to the skyline. The dip side survives as broad triangular
            // slabs; narrow chutes along the joints cut the other face.
            let run = up - m.depth + 896. - 258. * joint;
            let fin = (1. - (run / 484.).max(-run / 267.)).max(0.);
            let fault = (fin + 0.4 * spine) * (118. + 492. * divide);
            let splinter = (veins * 2. - 1.).abs() * 19. + 53. * spine;
            let mut face = rock_face + high * (fault + splinter) * (1. - 0.75 * bowl);
            face += high * beds(face, 0.26 * x - 0.17 * z + 0.34 * warp, 53.) * 0.73;
            let talus = (0.61 * (cut - 90.)).clamp(0., 214.) * (1. - channel.cut);
            let apron = talus.min(upland * 0.96);
            upland = upland.lerp(face.max(apron), exposed);
        }
        texture * (wall + moraine) + toe * upland
    }
}

impl Vale {
    // Same offsets for cutting the delta and carrying water through it.
    fn arms(self, x: f32) -> [f32; 3] {
        let north = (142. + self.bend) * hill((x - 2360.) / 409.);
        let south = self.fan * (174. * hill((x - 2180.) / 301.) + 218. * hill((x - 2600.) / 337.));
        [north, south, 106. * hill((x - 2590.) / 226.)]
    }

    // A metre either side, just like the trunk. Follow the axis rather
    // than the stage gradient: cross sections are level even on a bend.
    fn north_flow(z: f32, depth: f32, speed: f32, axis: impl Fn(f32) -> f32) -> Vec2 {
        let tangent = vec2(axis(z - 1.) - axis(z + 1.), -2.);
        tangent.normalize_or_zero() * (speed * depth.smoothstep(0.32, 2.4))
    }

    /// Horizontal m/s for floating bodies and material 7. Use local signed
    /// depth on the caller's triangles; neither shores nor stage move.
    pub fn current(self, p: Vec2, depth: f32) -> Vec2 {
        if self.generated.is_some() {
            return Vec2::ZERO;
        }
        if depth <= 0.32 {
            return Vec2::ZERO;
        }
        if p.x < -38000. && crate::west::weight(p) > 0. {
            return crate::west::Basin::at(Range::new(self.seed), p).current(p, depth)
                * crate::west::weight(p);
        }
        if p.y < FAR_NORTH {
            return Range::new(self.seed).melt_current(p, depth);
        }
        if p.y < -2650. {
            return lakes::current(self.seed, p, depth);
        }
        let x = p.x;
        let z = p.y;
        if (x - 1442.).abs() < 75. && (-510. ..730.).contains(&z) {
            let core = hill((x - self.gorge_axis(z)) / 25.);
            if core == 0. {
                return Vec2::ZERO;
            }
            // Ease out of the amphitheatre and into the lower lake only
            // on the falling reach (grade 1%, same drag law as below).
            let run = z.smoothstep(-510., -445.) * (1. - z.smoothstep(675., 730.));
            return Self::north_flow(z, depth, 0.59 * run * core, |z| self.gorge_axis(z));
        }
        // Storage shelves (including the plunge pool) are still. The
        // unsupported vertical sheet has its own ballistic animation.
        let river = x.smoothstep(-330., -260.) * (1. - x.smoothstep(1060., 1150.));
        let outlet = x.smoothstep(1690., 1770.) * (1. - x.smoothstep(2650., 2930.));
        if river + outlet == 0. {
            return Vec2::ZERO;
        }
        let z = p.y - self.river(x).y;
        let tangent = self.river(x + 1.) - self.river(x - 1.);
        // Blend local tangents only where the flow cores overlap. Suppress
        // dormant arms as they merge, so they don't bias the trunk.
        let width = if outlet > 0. {
            32. + 22. * x.smoothstep(1950., 2830.)
        } else {
            let gorge = x.smoothstep(270., 484.) * (1. - x.smoothstep(945., 1235.));
            27. + 4. * (x * 0.031 + self.phase).sin() - 11. * gorge
        };
        let mut weight = hill(z / (width + 8.));
        let mut drift = tangent.normalize_or_zero() * weight;
        let mut add = |offset: f32, delta: f32, radius: f32| {
            let w = hill((z - offset) / (radius + 8.)) * offset.abs().smoothstep(0., radius);
            drift += (tangent + Vec2::Y * delta).normalize_or_zero() * w;
            weight += w;
        };
        if outlet > 0. {
            let [n, s, i] = self.arms(x);
            let [a, b, c] = self.arms(x - 1.);
            let [d, e, f] = self.arms(x + 1.);
            add(-n, a - d, 26.);
            add(s, e - b, 23.);
            add(i, f - c, 16.);
        } else {
            add(self.split(x), self.split(x + 1.) - self.split(x - 1.), 17.);
        }
        // Drag-limited speed scales with sqrt(head loss per metre).
        // Residual discharge persists on the flat delta until it fans out.
        let grade = (self.level(x - 2.) - self.level(x + 2.)).max(0.) * 0.25;
        let speed = (river * 0.28 + outlet * 0.44 + 3.1 * grade.sqrt()).min(1.65);
        let wet = depth.smoothstep(0.32, 2.4);
        drift / weight.max(0.38) * (wet * speed * (river + outlet))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warm_triangle_reuses_its_corners_not_the_interpolated_height() {
        let lattice = Lattice(vec![Cell::new(None); 1 << BITS]);
        let reads = Cell::new(0);
        let sample = |p: Vec2| {
            lattice.sample(7, false, p, |q| {
                reads.set(reads.get() + 1);
                vec2(q.x + 2. * q.y, q.y - q.x)
            })
        };
        for p in [vec2(0.6, 0.1), vec2(0.8, 0.4), vec2(0.9, 0.7)] {
            let s = interpolate(p, sample);
            assert!((s.bed - p.x - 2. * p.y).abs() < 1e-5);
            assert!((s.water_y - p.y + p.x).abs() < 1e-5);
        }
        assert_eq!(reads.get(), 3);
    }

    #[test]
    fn still_lattice_is_exact_across_world_changes_and_weather() {
        for p in [
            Vec2::ZERO,
            vec2(-439.5, -642.2),
            vec2(6825.7, -1168.9),
            vec2(-42012.1, 313.6),
            vec2(-1., -1.),
            vec2(1., 1.),
        ] {
            for seed in [0, 47, u32::MAX, 0] {
                for mut r in [Range::generated(seed), Range::highlands(seed)] {
                    let v = r.vale.unwrap();
                    let direct = interpolate(p, |q| {
                        let s = v.vertex(r, q);
                        vec2(s.bed, s.water_y)
                    });
                    for t in [0., 45.] {
                        r.sea_time = t;
                        r.weather(true, t);
                        r.set_heat(0.2);
                        let cached = v.surface(r, p);
                        assert!(cached.bed.is_finite() && cached.water_y.is_finite());
                        assert_eq!((cached.bed, cached.water_y), (direct.bed, direct.water_y));
                    }
                }
            }
        }
    }

    #[test]
    fn detached_survey_neither_reads_nor_poisons_a_world_entry() {
        let world = Range::highlands(47);
        let v = world.vale.unwrap();
        let p = v.gate.round() - Vec2::X * 100.;
        let mut mixed = world;
        mixed.seed = 48;
        for r in [world, mixed, Range::new(47), Range::generated(47), world] {
            let direct = v.vertex(r, p);
            let sample = v.surface(r, p);
            assert_eq!((sample.bed, sample.water_y), (direct.bed, direct.water_y));
        }
    }

    #[test]
    fn launch_skyline_opens_and_changes_dominant_side() {
        // Same world-space fan for every seed. Count bearings with rock
        // well above the launch horizon, not differences in individual samples.
        let (mut open, mut left, mut right) = (false, false, false);
        for seed in 0..64 {
            let r = Range::highlands(seed);
            let blocked = |side: f32| {
                (1..=12)
                    .filter(|&i| {
                        (12..=23).any(|j| {
                            let depth = j as f32 * 100.;
                            r.bed(vec2(side * i as f32 * 0.05 * depth, -depth)) > 450.
                        })
                    })
                    .count()
            };
            let (a, b) = (blocked(-1.), blocked(1.));
            open |= a + b <= 6;
            left |= a >= b + 5;
            right |= b >= a + 5;
            if open && left && right {
                break;
            }
        }
        assert!(
            open && left && right,
            "open={open} left={left} right={right}"
        );
    }

    #[test]
    fn seeds_change_lake_breadth_bar_span_and_gorge_bearing() {
        let mut min = glam::Vec3::splat(f32::INFINITY);
        let mut max = -min;
        for seed in 0..32 {
            let r = Range::new(seed);
            let v = Vale::new(r);
            let lake = v.river(-829.);
            let wet = (-36..=36)
                .filter(|&i| v.surface(r, lake + Vec2::Y * (i as f32 * 8.)).wet())
                .count();
            // Relative distances reject a mere translation of the whole map.
            let bar = v.fork(-65.).y - v.river(-65.).y;
            let turn = v.river(650.).y - v.river(375.).y;
            let shape = glam::vec3(wet as f32 * 8., bar, turn);
            min = min.min(shape);
            max = max.max(shape);
        }
        let span = max - min;
        assert!(span.x > 160. && span.y > 45. && span.z > 200., "{span:?}");
    }

    #[test]
    fn red_channel_runs_downhill_into_the_live_lake() {
        for seed in [0, 33, 47, u32::MAX] {
            let r = Range::highlands(seed);
            let v = r.vale.unwrap();
            let lake = v.river(1442.);
            // The cut must stop short of even the adjacent outlet cells.
            for x in 1092..=1792 {
                let q = v.outlet(x as f32).floor();
                for offset in [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE] {
                    assert_eq!(v.gorge_strength(q + offset), 0.);
                }
            }
            let mut prev = f32::INFINITY;
            let mut z = 893.;
            loop {
                let p = vec2(v.gorge_axis(z), z);
                let s = r.surface(p);
                assert!(s.wet() && s.water_y <= prev + 0.0001, "{seed} at {p:?}");
                assert!((s.water_y - v.gorge_stage(z)).abs() < 0.0001);
                // Depth is affine on each triangle: a wet strip of lattice
                // vertices also covers diagonal crossings between probes.
                if z.fract() == 0. {
                    for dx in -3..=3 {
                        let q = p.floor() + vec2(dx as f32, 0.);
                        let shore = r.surface(q);
                        assert!(shore.water_y - shore.bed > 1., "{seed} at {q:?}");
                    }
                }
                if z <= lake.y {
                    let old = v.trunk(r, lake.floor());
                    assert!(old.wet() && (old.water_y - s.water_y).abs() < 0.0001);
                    break;
                }
                prev = s.water_y;
                z = (z - 0.25).max(lake.y);
            }
        }
    }

    #[test]
    fn current_follows_each_thread_and_dies_in_storage() {
        for seed in 0..6 {
            let r = Range::highlands(seed);
            let v = Vale::new(r);
            let flow = |p| {
                let s = r.surface(p);
                v.current(p, s.water_y - s.bed)
            };
            for x in [-829., -395., 1442., 2930., v.gate.x] {
                assert_eq!(flow(v.river(x)), Vec2::ZERO);
            }
            for x in [-164., 240., 2270., 2480.] {
                let arm = |x| {
                    let [north, ..] = v.arms(x);
                    v.fork(x) - Vec2::Y * north
                };
                for (p, tangent) in [
                    (arm(x), arm(x + 2.) - arm(x - 2.)),
                    (v.river(x), v.river(x + 2.) - v.river(x - 2.)),
                ] {
                    let u = flow(p);
                    assert!(u.x > 0. && u.length() <= 1.66);
                    assert!(u.normalize().dot(tangent.normalize()) > 0.99);
                    assert_eq!(v.current(p, 0.), Vec2::ZERO);
                }
            }
        }
    }

    #[test]
    fn open_throat_between_exposed_ribs() {
        for seed in 0..12 {
            let r = Range::highlands(seed);
            let v = Vale::new(r);
            let mut prev = f32::INFINITY;
            for i in 0..=64 {
                let p = v.river(LIP + i as f32 * 0.25);
                let s = v.surface(r, p);
                assert!(s.wet() && s.water_y <= prev + 0.0001);
                prev = s.water_y;
                let wet = |z| v.surface(r, p + vec2(0., z)).wet();
                assert!((22..44).any(|j| !wet(j as f32)));
                assert!((44..68).any(|j| wet(j as f32)));
            }
        }
    }

    #[test]
    fn outlet_stays_open_from_lake_through_the_sea_gate() {
        for seed in [0, 1, 2, 3, 7, 31, 101, u32::MAX] {
            let r = Range::highlands(seed);
            let v = Vale::new(r);
            let mut prev = v.outlet(1442.);
            let mut level = v.surface(r, prev).water_y;
            let amplitude: f32 = crate::ocean::waves(r, r.sea_time)
                .into_iter()
                .map(|[_, _, amp, _]| amp.abs())
                .sum();
            for i in 1443..=5400 {
                let p = v.outlet(i as f32);
                let s = v.surface(r, p);
                assert!(
                    p.distance(prev) < 2. && s.wet() && s.water_y <= level + 0.0001,
                    "outlet interrupted at {p:?} for seed {seed}"
                );
                for time in [0., 120., 360.] {
                    let mut sea = r;
                    sea.sea_time = time;
                    let live = sea.surface(p);
                    let tide = if time == 0. { 0. } else { crate::ocean::TIDE };
                    let bound = v.sea_exposure(p) * (amplitude + tide);
                    assert!(
                        live.wet() && (live.water_y - s.water_y).abs() <= bound,
                        "invalid live outlet at {p:?} for seed {seed} at {time}s"
                    );
                }
                prev = p;
                level = s.water_y;
            }
            assert!(level.abs() < 0.0001 && v.sea_exposure(prev) > 0.99);
            // At least one transect must cross two exposed bars, not just
            // a single, wide and monotonically wet cut to the sea.
            assert!((2150..2650).step_by(25).any(|x| {
                let center = v.outlet(x as f32);
                let mut wet = false;
                let mut channels = 0;
                for dz in (-320..=320).step_by(4) {
                    let next = v.surface(r, center + vec2(0., dz as f32)).wet();
                    if next && !wet {
                        channels += 1;
                    }
                    wet = next;
                }
                channels >= 3
            }));
        }
    }

    #[test]
    fn both_threads_have_a_wet_monotone_path() {
        for seed in 0..6 {
            let r = Range::highlands(seed);
            let v = Vale::new(r);
            let mut prev = f32::INFINITY;
            for i in -287..=500 {
                let x = i as f32 * 4.;
                let p = v.river(x);
                let s = r.surface(p);
                assert!(s.wet() && s.water_y <= prev + 0.0001);
                prev = s.water_y;
                let fork = r.surface(v.fork(x));
                assert!(fork.wet() && (fork.water_y - s.water_y).abs() < 0.0001);
            }
        }
    }
}
