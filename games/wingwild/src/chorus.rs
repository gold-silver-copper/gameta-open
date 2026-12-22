use crate::flight::{Bird, Kind};
use crate::range::{Range, Surface, TREE_CELL, WIND, point};
use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use synth::play::{Knob, Out, Sound, Source};
use std::f32::consts::TAU;

#[path = "aero.rs"]
mod aero;
#[path = "voices.rs"]
mod voices;
pub use voices::Cue;

const SPRAY: usize = 6;
const CRANE: usize = 7;

#[derive(Clone, Default)]
pub struct Mix {
    // Main-thread input only. The synth still reads smoothed gains, not dates.
    pub day: crate::day::Day,
    wind: Knob,
    feathers: [Knob; 2],
    body_pan: [Knob; 3], // wing pan offsets from chase, then wind pan
    flutter: Knob,
    size: Knob,
    call: Knob,
    paused: Knob,
    vario: Knob,
    ocean: Knob,
    water: [[Knob; 3]; 5],    // spatially interleaved breakers
    scene: [[Knob; 3]; 6],    // gain, rightward pan, Hz
    regional: [[Knob; 3]; 7], // surf, skim, rookery, wing tips, crane duet
    prey: [[Knob; 3]; 2],     // gain, rightward pan, brightness
    rain: [Knob; 4],          // hiss gain, rightward pan, surface wash, drop probability
    rain_surface: Knob,       // -1 rock, 0 foliage/earth, +1 water
    walls: [[Knob; 3]; 5],    // delay, gain, pan: banks, vertical return, open flanks
    reply: Knob,
    aero: aero::Bus,
    field: voices::Field,
}
impl Mix {
    // Report the simulation contact, not the next audio frame: on a
    // branch velocity will already be zero, and wade follows a tick later.
    pub fn landing(&self, land: Range, before: Bird, after: Bird) {
        self.aero.landing(before, after, after.support(land).wet());
    }
    pub fn start(&self) -> (Sound, Out) {
        let out = Out::start();
        let sound = out.add(Air::new(self.clone()));
        (sound, out)
    }
    pub fn set(&self, b: Bird, call: bool, running: bool) {
        // Keep some headroom for the falcon's long dive instead of
        // reaching full wind noise before the wings finish tucking.
        let speed = if b.kind == Kind::Falcon {
            (b.speed / 85.).clamp(0., 1.).sqrt()
        } else {
            (b.speed / 38.).clamp(0., 1.)
        };
        self.size.set(1. / b.kind.span().sqrt());
        if running && !b.walking {
            let ratio = b.speed / b.kind.trim();
            let open = 1. - b.fold;
            let flow = (ratio / 0.45).clamp(0., 1.) * open;
            let stroke = b.effort * (-b.phase.cos()).max(0.).powi(2);
            // Read the rig's load, not climb rate: a pull-out can load a wing
            // just as a gust can. Negative twist lifts the right wing.
            let [left, right] = &self.feathers;
            let rustle = |bend: f32| {
                (0.10 + 0.20 * speed + 1.30 * bend).max(0.) * flow * b.kind.quiet() + 0.24 * stroke
            };
            left.set(rustle(b.flex.x + b.flex.y));
            right.set(rustle(b.flex.x - b.flex.y));
            // Before confirmed separation, only a loaded wing at low speed
            // gets rougher. Speed alone is not a stall signal.
            let margin = ((1.10 - ratio) / 0.45).clamp(0., 1.);
            let load = (b.flex.x / 0.12).clamp(0., 1.);
            let strain = 0.68 * margin * load * (1. - b.effort);
            self.flutter.set(flow * if b.stalled { 1. } else { strain });
            self.wind.set(speed);
        } else {
            self.wind.set(0.);
            self.flutter.set(0.);
            for wing in &self.feathers {
                wing.set(0.);
            }
        }
        self.aero.set(b, running);
        if call {
            self.call.raise(if b.kind == Kind::Owl { 0.5 } else { 1. });
        }
    }

    /// Set body pans after `set`. `None` restores chase stereo; `wind` is world-space air velocity.
    pub fn orient(&self, b: Bird, head: Option<crate::motion::Head>, wind: Vec3) {
        self.aero.air(wind);
        let [left, right, hiss] = &self.body_pan;
        if let Some(head) = head {
            let ear_right = head.skull * Vec3::X;
            // Approximate each wing's rustling feathers with a body-fixed source.
            let half = b.pose() * Vec3::X * (0.4 * b.kind.span());
            let from_head = b.pos - head.center;
            let pan = |d: Vec3| d.normalize_or_zero().dot(ear_right).clamp(-1., 1.);
            left.set(1. + pan(from_head - half));
            right.set(pan(from_head + half) - 1.);
            // The hiss comes from upstream in the bird's frame, not downwind.
            hiss.set(pan(b.v - wind));
        } else {
            for pan in &self.body_pan {
                pan.set(0.);
            }
        }
    }

    /// Submit once per frame (including empty frames). WingRush and Insects
    /// are levels; submit all other cues only on the actual event edge.
    pub fn wildlife(
        &self,
        ear: Vec3,
        right: Vec3,
        cues: impl IntoIterator<Item = (Cue, Vec3, f32)>,
    ) {
        self.field.submit(ear, right, cues);
    }

    /// Target two moving sources using the listener's world-space right axis.
    pub fn prey(&self, ear: Vec3, right: Vec3, cues: [Option<(Vec3, f32)>; 2], owl: bool) {
        for ([gain, pan, tone], cue) in self.prey.iter().zip(cues) {
            if let Some((pos, strength)) = cue {
                let d = pos - ear;
                let dir = d / d.length().max(0.25);
                let level = if owl { 0.19 } else { 0.14 };
                let bright = if owl { 0.38 } else { 0.26 };
                pan.set(dir.dot(right).clamp(-1., 1.));
                tone.set(bright + 0.12 * dir.y - 0.005 * d.length());
                gain.set(level * strength.min(1.));
            } else {
                gain.set(0.);
            }
        }
    }

    pub fn water(&self, land: Range, ear: Vec3, right: Vec3) {
        let mut field = [Wash {
            ear,
            right,
            ..Wash::default()
        }; 5];
        // Breaking wavelets have a fixed place in the world. A low pass
        // first hears the near side of a bay, then the exposed points.
        if ear.y < 135. {
            let center = (ear.xz() / 32.).round();
            for x in -4..=4 {
                for z in -4..=4 {
                    let cell = center + vec2(x as f32, z as f32);
                    let at = cell * 32.;
                    if at.distance_squared(ear.xz()) > 135. * 135. {
                        continue;
                    }
                    let bed = land.bed(at);
                    if !(-20. ..=0.).contains(&bed) {
                        continue;
                    }
                    let lee = land.bed(at + WIND.normalize() * 34.);
                    if lee <= 0. {
                        continue;
                    }
                    let level = 0.11 * land.scatter(cell + 61.) + 0.055;
                    let slot = (land.scatter(cell + 12.) * 5.) as usize;
                    if let Some(wash) = field.get_mut(slot) {
                        wash.hear(land, point(at, 0.), 135., level);
                    }
                }
            }
        }
        let [spring, _, _, winter] = self.day.seasons();
        let runoff = 0.84 + 0.16 * spring - 0.27 * winter;
        for ([gain, pan, air], wash) in self.water.iter().zip(field) {
            let weight = wash.power.max(1e-10);
            pan.set(wash.side / weight);
            air.set(wash.clear / weight);
            gain.set(wash.power.sqrt().min(0.4) * runoff);
        }
    }

    /// Target the optional variometer with filtered energy rate in m/s.
    pub fn vario(&self, climb: Option<f32>) {
        let rate = climb.filter(|x| x.is_finite() && !(-2. ..=0.3).contains(x));
        self.vario.set(rate.unwrap_or(0.).clamp(-6., 5.));
    }

    // Probe valley/gorge walls and reflective surfaces around the listener.
    // Uses tributary meander geometry inside a gorge, and bounded lateral relief
    // probes in open mountain valleys so cliffs and bowls return sound naturally.
    fn gorge(&self, land: Range, ear: Vec3, right: Vec2, roof: Option<f32>) {
        if land.ocean {
            for [_, gain, _] in &self.walls {
                gain.set(0.);
            }
            return;
        }
        let [west, east, [delay, gain, roof_pan], left, right_bank] = &self.walls;
        let p = ear.xz();
        let weight = land.vale.map_or(0., |v| v.gorge_strength(p));
        // Separate taps crossfade returns, not distances (which would bend pitch).
        if let Some(height) = roof {
            delay.set(echo_delay(height.max(1.)));
            roof_pan.set(0.);
            gain.set(0.38 / (1. + height / 60.));
        } else if weight >= 1. {
            gain.set(0.);
        }
        if weight < 1. {
            let mut flank_gain = 0_f32;
            let above = ear.y + 4.;
            for ([d_knob, g_knob, p_knob], dir, side) in
                [(left, -right, -0.85), (right_bank, right, 0.85)]
            {
                let mut top = above;
                let bed = |d: f32| land.bed(p + d * dir);
                let (mut lo, mut hit) = (0., 0.);
                for dist in [18., 38., 72., 120., 175.] {
                    let h = bed(dist);
                    top = top.max(h);
                    if hit == 0. {
                        if h > above {
                            hit = dist;
                        } else {
                            lo = dist;
                        }
                    }
                }
                let face = ((top - above) / 54.).clamp(0., 1.);
                if hit > 0. {
                    for _ in 0..7 {
                        let mid = (lo + hit) * 0.5;
                        if bed(mid) > above {
                            hit = mid;
                        } else {
                            lo = mid;
                        }
                    }
                    let g = 0.30 * face / (1. + hit / 62.);
                    d_knob.set(echo_delay(hit));
                    p_knob.set(side);
                    g_knob.set((1. - weight) * g);
                    flank_gain += g;
                } else {
                    g_knob.set(0.);
                }
            }
            if roof.is_none() {
                let surface = land.surface(p);
                let gap = (ear.y - surface.bed.max(surface.water_y)).max(0.);
                let near = ((gap - 9.) / 6.).clamp(0., 1.);
                let refl = if surface.wet() {
                    0.14
                } else {
                    0.09 * (flank_gain / 0.08).min(1.)
                };
                delay.set(echo_delay(gap.min(165.)));
                roof_pan.set(0.);
                gain.set((1. - weight) * near * refl * (1. - gap / 165.).max(0.));
            }
        } else {
            for [_, g, _] in [left, right_bank] {
                g.set(0.);
            }
        }
        let Some(v) = land.vale.filter(|_| weight > 0.) else {
            for [_, g, _] in [west, east] {
                g.set(0.);
            }
            return;
        };
        let slope = (v.gorge_axis(p.y - 8.) - v.gorge_axis(p.y + 8.)) / 16.;
        let across = vec2(1., slope).normalize();
        for ([delay, gain, pan], dir) in [(west, -across), (east, across)] {
            let above = ear.y + 5.;
            let bed = |d: f32| land.bed((p + d * dir).round());
            let mut top = above;
            let (mut lo, mut hi) = (0., 0.);
            for d in [10., 32., 56., 80., 108., 144., 190.] {
                let h = bed(d);
                top = top.max(h);
                if hi == 0. {
                    if h > above {
                        hi = d;
                    } else {
                        lo = d;
                    }
                }
                if top > above + 54. {
                    break;
                }
            }
            if hi > 0. {
                for _ in 0..4 {
                    let mid = (lo + hi) * 0.5;
                    if bed(mid) > above {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                delay.set(echo_delay(hi));
                pan.set(dir.dot(right));
            }
            let face = ((top - above) / 54.).min(1.);
            gain.set(weight * 0.46 * face / (1. + hi / 52.));
        }
    }

    /// Update the soundscape on the main thread, even when paused.
    pub fn habitat(
        &self,
        land: Range,
        b: Bird,
        time: f32,
        look: f32,
        nearest: Option<(Vec3, f32)>,
        running: bool,
    ) {
        self.paused.set(if running { 0. } else { 1. });
        self.ocean.set(f32::from(land.ocean));
        if !running {
            for [gain, ..] in &self.water {
                gain.set(0.);
            }
            return;
        }
        // Body yaw turns right from -Z; mouse yaw turns left.
        let (s, c) = (b.yaw - look).sin_cos();
        let right = vec2(c, s);
        let roof = crate::arch::hit(land, b.pos, b.pos + Vec3::Y * 200., 0.).map(|(t, _)| 200. * t);
        let [hiss, side, wash, drops] = &self.rain;
        if land.weather_line(b.pos.xz(), time).is_some() {
            let along = point(land.prevailing().normalize_or_zero(), 0.);
            // Rain outside a stone span is still audible, but the
            // sheltered feathers and water beneath it stay quiet.
            let here = if roof.is_some() {
                0.
            } else {
                land.rain(b.pos, time)
            };
            // Sample across the rain line, not around the head: the wetter side can
            // be audible before the first local impacts (and recede behind us).
            let up = land.rain(b.pos - 96. * along, time);
            let down = land.rain(b.pos + 96. * along, time);
            let wettest = up.max(down).max(here);
            let audible = here + 0.4 * (wettest - here);
            hiss.set(0.18 * audible);
            side.set(0.9 * (down - up) / (0.08 + wettest) * along.xz().dot(right));
            wash.set(if here > 0. {
                let surface = land.surface(b.pos.xz());
                let height = (b.pos.y - surface.bed.max(surface.water_y)).max(0.);
                let near = (1. - height / 28.).max(0.).powi(2);
                self.rain_surface.set(if surface.wet() {
                    1.0
                } else if b.pos.y > 290. && surface.bed > 220. {
                    -0.8
                } else {
                    0.0
                });
                near * here / audible * if surface.wet() { 1.1 } else { 0.68 }
            } else {
                self.rain_surface.set(0.);
                0.
            });
            let heavy = ((here - 0.55) / 0.45).max(0.).powi(2);
            drops.set(heavy * (1. - 0.65 * b.fold) * (29. / synth::play::SR));
        } else {
            for control in &self.rain {
                control.set(0.);
            }
            self.rain_surface.set(0.);
        }
        let pan = |d: Vec3| d.xz().dot(right) / d.length().max(1.);
        let spatial =
            |[gain, side, pitch]: &[Knob; 3], d: Vec3, radius: f32, level: f32, hz: f32| {
                let r2 = d.length_squared() / (radius * radius);
                gain.set(level * (1. - r2).max(0.).powi(2) / (1. + 5. * r2));
                side.set(pan(d));
                pitch.set(hz);
            };
        let [pine, stream, chough, song_a, song_b, _] = &self.scene;
        let [surf, skim, colony, left_tip, right_tip, ..] = &self.regional;
        let marine = land.marine(b.pos.xz());
        if marine == 0. || land.ocean {
            for [gain, ..] in [surf, skim, colony, left_tip, right_tip] {
                gain.set(0.);
            }
        }
        if !land.ocean && land.canyon {
            for [_, gain, _] in self.walls.iter().skip(2) {
                gain.set(0.);
            }
            [pine, chough, song_a, song_b]
                .into_iter()
                .for_each(|[gain, _, _]| gain.set(0.));
            let p = b.pos.xz();
            let center = |z| crate::canyon::center(land, z);
            let axis = vec2(center(p.y), p.y);
            let across = vec2(1., (center(p.y - 8.) - center(p.y + 8.)) / 16.).normalize();
            let (mut rush, mut side) = (0., 0.);
            for t in [0., 0.33, 0.67, 1.] {
                let q = p.lerp(axis, t);
                let d = point(q, 0.) - b.pos;
                let depth = (-crate::canyon::bed(land, q) / 2.).clamp(0., 1.);
                let r2 = d.length_squared() / (48. * 48.);
                let gain = 0.26 * depth * (1. - r2).max(0.).powi(2) / (1. + 4. * r2);
                if gain > rush {
                    (rush, side) = (gain, pan(d));
                }
            }
            let [gain, pan, _] = stream;
            gain.set(rush);
            pan.set(side);
            let valley = crate::canyon::bed(land, axis);
            // Bracket rock above the listener, not the bank immediately under the wings.
            for ([delay, gain, pan], dir) in self.walls.iter().zip([-across, across]) {
                let height = |d| crate::canyon::bed(land, p + dir * d);
                let above = b.pos.y + 6.;
                let rim = height(208.);
                let shelter = ((rim - above) / 44.).clamp(0., 1.)
                    * ((rim - valley - 32.) / 75.).clamp(0., 1.);
                let (mut lo, mut hi) = (0., 208.);
                if shelter > 0. {
                    for d in [8., 16., 32., 64., 96., 144.] {
                        if height(d) > above {
                            hi = d;
                            break;
                        }
                        lo = d;
                    }
                    for _ in 0..4 {
                        let d = (lo + hi) * 0.5;
                        if height(d) > above {
                            hi = d;
                        } else {
                            lo = d;
                        }
                    }
                    delay.set(echo_delay(hi));
                    pan.set(dir.dot(right));
                }
                gain.set(0.46 * shelter / (1. + hi / 52.));
            }
            self.reply.set(f32::from(
                land.scatter(vec2((p.y / 160.).floor(), (time / 5.).floor())) < 0.34,
            ));
            return;
        }
        self.gorge(land, b.pos, right, roof);
        self.reply.set(0.);
        if marine > 0. {
            // The Vale keeps its forest slots: no waveform switch halfway across the coast.
            let [surf, skim, birds, left_tip, right_tip] = if land.ocean {
                [pine, stream, chough, song_a, song_b]
            } else {
                [surf, skim, colony, left_tip, right_tip]
            };
            let p = b.pos.xz();
            let here = land.surface(p);
            let sea = |s: &Surface| ((s.water_y - s.bed) / 1.2).clamp(0., 1.);
            let near = |gap: f32, reach: f32| (1. - gap.max(0.) / reach).max(0.).powi(2);
            let wash = |s: &Surface| {
                let push = (0.5 + 0.23 * s.water_y).clamp(0., 1.);
                sea(s) * near(b.pos.y - s.water_y, 64.) * (0.24 + 0.90 * push * push)
            };
            // Weight two patches in world space; the louder crest pulls the wash towards it.
            let along = WIND.normalize();
            let [up, down] = [-18., 18.].map(|d| wash(&land.surface(p + d * along)));
            let side = (down - up) / (0.12 + up + down) * along.dot(right);
            let [gain, pan, tone] = surf;
            gain.set(marine * (0.16 * wash(&here) + 0.09 * (up + down)));
            pan.set(side);
            tone.set(0.);

            // Ground-relative speed sweeps spray past the bird; air-relative wind is separate.
            let fast = if b.walking {
                0.
            } else {
                ((b.v.xz().length() - 5.) / 18.).clamp(0., 1.)
            };
            let [gain, pan, _] = skim;
            gain.set(marine * 0.26 * fast * sea(&here) * near(b.pos.y - here.water_y, 6.));
            pan.set(side);
            let open = 1. - b.fold;
            let pose = (fast * open > 0.).then(|| crate::motion::Pose::new(b, time));
            for ([gain, pan, _], sign) in [left_tip, right_tip].into_iter().zip([-1., 1.]) {
                let Some(pose) = &pose else {
                    gain.set(0.);
                    continue;
                };
                let tip = pose.tip(b, sign);
                let s = land.surface(tip.xz());
                gain.set(marine * 0.20 * fast * open * sea(&s) * near(tip.y - s.water_y, 2.7));
                pan.set(0.95 * (tip - b.pos).normalize_or_zero().xz().dot(right));
            }

            let source = if let Some(v) = land.vale {
                let anchor = v.rookery_anchor();
                (p.distance_squared(anchor) < 290. * 290.)
                    .then(|| point(anchor, land.bed(anchor) + 0.8))
            } else {
                Some(crate::coast::rookery(land) + Vec3::Y * 9.)
            };
            if let Some(at) = source {
                let (env, hz) = phrase(land, vec2(137., 61.), time * 0.55, true);
                spatial(birds, at - b.pos, 290., 0.15 * env, hz * 1.29);
            } else {
                let [gain, ..] = birds;
                gain.set(0.);
            }
            if land.ocean {
                return;
            }
        }
        let mut crowns = [None::<(Vec2, Vec3, f32)>; 2];
        if b.pos.y < 298. {
            // Canopy top plus hearing range; two seeded addresses per 24 m plot.
            let plot = (b.pos.xz() / (4. * TREE_CELL)).floor();
            for z in -1_i32..=1 {
                for x in -1_i32..=1 {
                    let q = plot + vec2(x as f32, z as f32);
                    let cell = |salt| {
                        let jitter = vec2(land.scatter(3. * q + salt), land.scatter(3. * q - salt));
                        4. * q + (4. * jitter).floor().min(Vec2::splat(3.))
                    };
                    let trees = [cell(vec2(19., -71.)), cell(vec2(-87., 13.))];
                    let tree = trees
                        .into_iter()
                        .find_map(|addr| land.tree(addr).map(|t| (addr, t)));
                    if let Some((addr, tree)) = tree {
                        let crown = tree.base + Vec3::Y * (0.77 * tree.height);
                        let d2 = crown.distance_squared(b.pos);
                        let [even, odd] = &mut crowns;
                        let slot = if (q.x as i32 ^ q.y as i32) & 1 == 0 {
                            even
                        } else {
                            odd
                        };
                        if d2 < 42. * 42. && slot.is_none_or(|(_, _, prev)| d2 < prev) {
                            *slot = Some((addr, crown, d2));
                        }
                    }
                }
            }
        }
        let crown = crowns
            .into_iter()
            .flatten()
            .min_by(|a, c| a.2.total_cmp(&c.2));
        let wind = land.wind(crown.map_or(b.pos, |(_, p, _)| p), time).xz();
        let canopy = crown.map_or(0., |(_, _, d2)| (1. - d2 / (42. * 42.)).powi(2));
        let upwind = -wind.normalize_or_zero();
        let [gain, side, ridge_tone] = pine;
        let [spring, summer, autumn, winter] = self.day.seasons();
        let daylight = (0.55 + 2. * self.day.daylight()).clamp(0., 1.);
        let song = daylight * (spring + 0.74 * summer + 0.35 * autumn + 0.08 * winter);
        let slope = land.slope(b.pos.xz()).length().clamp(0., 1.2);
        let exposed = ((b.pos.y - 210.) / 240.).clamp(0., 1.) * (1. - canopy);
        let ridge_wind = (exposed * (0.45 + 0.55 * slope) * (1. - marine)).clamp(0., 1.);
        let trees = 0.25 * (1. - marine) + (0.75 - 0.26 * winter) * canopy + 0.32 * ridge_wind;
        gain.set(trees * (0.035 + 0.033 * wind.length().min(4.5)));
        let rustle = crown.map_or(0., |(_, p, _)| 0.7 * canopy * pan(p - b.pos));
        side.set(upwind.dot(right) * (0.55 - 0.3 * canopy) + rustle);
        ridge_tone.set(ridge_wind);
        let water = land.reach.and_then(|r| {
            let axis = r.mouth - r.source;
            let along = (b.pos.xz() - r.source).dot(axis) / axis.length_squared();
            let p = r.source + axis * along.clamp(0., 1.);
            (p.distance_squared(b.pos.xz()) < 45. * 45.).then(|| point(p, land.surface(p).water_y))
        });
        let emit = |layer: &[Knob; 3], source: Option<(Vec3, f32, f32)>, radius| {
            let [level, _, _] = layer;
            if let Some((p, gain, hz)) = source {
                spatial(layer, p - b.pos, radius, gain, hz);
            } else {
                level.set(0.);
            }
        };
        let rush = 0.14 + 0.03 * spring - 0.05 * winter;
        emit(stream, water.map(|p| (p, rush, 0.)), 45.);
        let voice = nearest.map(|(p, effort)| {
            let (env, hz) = phrase(land, vec2(131., -47.), time, true);
            (p, 0.09 * env * (0.65 + 0.35 * effort.clamp(0., 1.)), hz)
        });
        emit(chough, voice, 245.);
        for (layer, source) in [song_a, song_b].into_iter().zip(crowns) {
            let voice = source.map(|(addr, p, _)| {
                let (env, hz) = phrase(land, addr, time, false);
                (p, 0.055 * env * song, hz)
            });
            emit(layer, voice, 42.);
        }
    }
}

// Only the first two departures of a flush sing. Keep their original flock
// slots through the answer; a closer bird cannot steal a moving note.
#[derive(Default)]
pub struct Duet {
    airborne: u32,
    voices: [Option<(usize, f32, f32)>; 2], // slot, onset, register
    notes: [Option<(Vec3, f32, f32)>; 2],
    quiet_until: f32,
}
impl Duet {
    pub fn step(&mut self, colony: &crate::waders::Colony, land: Range, time: f32) {
        let flock = colony.observe();
        let mut airborne = 0_u32;
        for (i, (_, flight)) in flock.iter().enumerate() {
            if flight.is_none() {
                continue;
            }
            let bit = 1_u32.rotate_left(i as u32);
            airborne |= bit;
            if self.airborne & bit != 0 {
                continue;
            }
            let [lead, answer] = &mut self.voices;
            let n = land.scatter(vec2(741. + i as f32, 10.));
            if time >= self.quiet_until {
                *lead = Some((i, time + 0.05 + 0.13 * n, 357. + 45. * n));
                *answer = None;
                self.quiet_until = time + 5.;
            } else if answer.is_none()
                && let Some((_, start, _)) = *lead
                && time < start + 1.4
            {
                *answer = Some((i, time.max(start + 0.39) + 0.18 * n, 461. + 42. * n));
            }
        }
        self.airborne = airborne;
        self.notes = self.voices.map(|voice| {
            let (i, start, hz) = voice?;
            let &(pos, Some(v)) = flock.get(i)? else {
                return None;
            };
            // A short catch, then a falling, quavering trumpet.
            let t = time - start;
            let u = if t < 0.18 {
                t / 0.14
            } else {
                (t - 0.18) / 0.46
            };
            if !(0. ..1.).contains(&u) {
                return None;
            }
            let level = (u * 7.).min(1.) * (1. - u * u);
            let pitch = hz * (1.13 - 0.21 * u + 0.024 * (t * 83.).sin());
            Some((pos, level * (0.85 + 0.04 * v.y), pitch))
        });
    }

    pub fn listen(&self, mix: &Mix, ear: Vec3, right: Vec3) {
        let [.., lead, answer] = &mix.regional;
        for ([gain, pan, pitch], note) in [lead, answer].into_iter().zip(self.notes) {
            if let Some((pos, level, hz)) = note {
                let d = pos - ear;
                let r2 = d.length_squared() / (265. * 265.);
                pan.set(d.dot(right) / d.length().max(1.));
                pitch.set(hz);
                gain.set(0.043 * level * (1. - r2).max(0.).powi(2) / (1. + 8. * r2));
            } else {
                gain.set(0.);
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Wash {
    ear: Vec3,
    right: Vec3,
    power: f32,
    side: f32,
    clear: f32,
}
impl Wash {
    fn hear(&mut self, land: Range, source: Vec3, reach: f32, level: f32) {
        let d = source - self.ear;
        let r2 = d.length_squared() / (reach * reach);
        if r2 >= 1. {
            return;
        }
        // Terrain takes the spray off first. Leave diffracted bass around a spur.
        let mut cover = 0_f32;
        for t in [0.12, 0.32, 0.57, 0.82] {
            let p = self.ear + t * d;
            cover = cover.max(land.surface(p.xz()).bed - p.y);
        }
        let open = 1. / (1. + 0.14 * cover);
        let power = (level * (1. - r2) * (0.45 + 0.55 * open)).powi(2) / (1. + 44. * r2);
        self.power += power;
        self.side += power * d.dot(self.right) / (d.length_squared() + 100.).sqrt();
        self.clear += power * open / (1. + d.length_squared() / (105. * 105.));
    }
}

fn phrase(land: Range, addr: Vec2, time: f32, chough: bool) -> (f32, f32) {
    let period = if chough { 4.2 } else { 3.7 };
    let time = time + period * land.scatter(addr + vec2(59., 127.));
    let epoch = (time / period).floor();
    let roll = land.scatter(addr + vec2(epoch, -7. * epoch));
    let beat = if chough { 0.24 } else { 0.15 };
    let note = (time - period * epoch - 0.12 - 1.7 * roll) / beat;
    let u = note.fract().clamp(0., 1.);
    let shape = (u * 9.).min(1.) * (1. - u).powi(2);
    let active = roll < 0.87 && (0. ..(2. + (2.8 * roll).floor())).contains(&note);
    let hz = if chough {
        830. + 240. * roll + 310. * (1. - u)
    } else {
        2160. + 630. * land.scatter(addr * 7.) + 180. * note.floor().rem_euclid(3.) + 520. * u
    };
    (if active { shape } else { 0. }, hz)
}

#[derive(Default)]
struct Layer {
    ctrl: [f32; 3],
    phase: f32,
    low: f32,
    ears: Ears,
}
impl Layer {
    fn sample(&mut self, target: [f32; 3], noise: f32, kind: usize) -> (f32, f32) {
        let [previous, ..] = self.ctrl;
        if previous < 0.00001 {
            let [gain, pan, hz] = target;
            if gain < 0.00001 {
                return (0., 0.);
            }
            // Start in register rather than sweeping up from zero on the first syllable.
            self.ctrl = [previous, pan, hz];
        }
        for (v, t) in self.ctrl.iter_mut().zip(target) {
            *v += 0.003 * (t - *v);
        }
        let [gain, pan, hz] = self.ctrl;
        if gain < 0.00001 {
            return (0., 0.);
        }
        let rate = match kind {
            0 => 0.016 + 0.048 * hz.clamp(0., 1.),
            1 => 0.095,
            SPRAY => 0.32, // brighter than the broad wash
            _ => 0.016,
        };
        self.low += rate * (noise - self.low);
        let wave = match kind {
            0 => {
                let ridge = hz.clamp(0., 1.);
                2.2 * self.low + (0.075 + 0.16 * ridge) * (noise - 0.5 * ridge * self.low)
            }
            1 => 1.6 * self.low + 0.19 * noise,
            SPRAY => 0.9 * self.low + 0.10 * (noise - self.low),
            _ => {
                self.phase += TAU * hz / synth::play::SR;
                if self.phase >= TAU {
                    self.phase -= TAU;
                }
                if kind == 2 {
                    (self.phase.sin() + 0.33 * (3. * self.phase).sin()) * (0.76 + 0.24 * noise)
                } else if kind == CRANE {
                    let p = self.phase;
                    (0.42 * p.sin() + 0.38 * (2. * p).sin() + 0.23 * (4. * p).sin())
                        * (0.94 + 0.06 * noise)
                } else {
                    self.phase.sin()
                }
            }
        };
        self.ears.sample(gain * wave, pan)
    }
}

#[derive(Default)]
struct Ears {
    shade: f32,
    delay: [f32; 32],
    head: usize,
}
impl Ears {
    fn sample(&mut self, x: f32, pan: f32) -> (f32, f32) {
        if let Some(slot) = self.delay.get_mut(self.head) {
            *slot = x;
        }
        // Fractional far-ear delay and a soft high-frequency head shadow.
        let far = pan.abs().min(1.);
        let delay = (synth::play::SR * 0.00053 * far).min(30.);
        let i = delay as usize;
        let tap = |n: usize| {
            self.delay
                .get((self.head + 32 - n) & 31)
                .copied()
                .unwrap_or(0.)
        };
        let a = tap(i);
        let y = a + (tap(i + 1) - a) * delay.fract();
        self.head = (self.head + 1) & 31;
        self.shade += 0.15 * (y - self.shade);
        let y = (y + 0.7 * far * (self.shade - y)) * (1. - 0.42 * far);
        if pan < 0. { (x, y) } else { (y, x) }
    }
}

#[derive(Default)]
struct Torrent {
    ctrl: [f32; 3],
    ears: Ears,
    deep: f32,
    bottom: f32,
    body: f32,
    foam: f32,
    swell: f32,
    surge: f32,
    splash: f32,
    bubble: f32,
    velocity: f32,
    pitch: f32,
}
impl Torrent {
    fn sample(&mut self, target: [f32; 3], x: f32, depth: f32) -> (f32, f32) {
        let [level, ..] = target;
        let [previous, ..] = self.ctrl;
        if previous.max(level) < 0.00001 {
            if previous > 0. {
                *self = Self::default();
            }
            return (0., 0.);
        }
        for (v, t) in self.ctrl.iter_mut().zip(target) {
            *v += 0.001 * (t - *v);
        }
        let [gain, pan, clear] = self.ctrl;
        // Slow irregular surges over a deep, band-limited impact roar.
        self.swell += 0.0002 * (x - self.swell);
        self.surge += 0.0001 * (self.swell - self.surge);
        self.foam += 0.44 * (x - self.foam);
        self.body += 0.13 * (self.foam - self.body);
        self.deep += 0.024 * (self.body - self.deep);
        self.bottom += 0.004 * (self.deep - self.bottom);
        let rumble = (self.deep - self.bottom) * depth * (1. + 34. * self.surge.clamp(-0.01, 0.01));

        // Fleeting, differently sized air pockets ring upward as they collapse.
        self.splash *= 0.9987;
        if x.abs() > 1. - 23. / synth::play::SR {
            self.splash = 1.;
            self.pitch = 0.08 + 0.24 * self.foam.abs();
            self.velocity += 0.11 * x;
        }
        let rate = self.pitch * (1. - 0.24 * self.splash);
        self.velocity += -rate * self.bubble - 0.009 * self.velocity;
        self.bubble += rate * self.velocity;
        let fizz = (self.foam - self.body) * (0.19 + 0.15 * self.splash) + self.bubble;
        let wash = (self.body - self.deep) * (0.10 + 0.48 * clear);
        self.ears.sample(gain * (rumble + wash + clear * fizz), pan)
    }
}

#[derive(Default)]
struct Rustle {
    ctrl: [f32; 3],
    burst: f32,
    envelope: f32,
    low: f32,
    ears: Ears,
}
impl Rustle {
    fn sample(&mut self, target: [f32; 3], noise: f32) -> (f32, f32) {
        let [level, ..] = target;
        let [previous, ..] = self.ctrl;
        if level + previous < 0.00001 {
            if previous > 0. {
                *self = Self::default();
            }
            return (0., 0.);
        }
        for (v, t) in self.ctrl.iter_mut().zip(target) {
            *v += 0.003 * (t - *v);
        }
        let [gain, pan, tone] = self.ctrl;
        // Sporadic leaf ticks with a short rise and a longer, noisy decay.
        self.burst *= 1. - 34. / synth::play::SR;
        if level > 0. && noise > 1. - 18. / synth::play::SR {
            self.burst = 1.;
        }
        self.envelope += (310. / synth::play::SR) * (self.burst - self.envelope);
        self.low += tone * (noise - self.low);
        let wave = 0.85 * self.low + 0.12 * (noise - self.low);
        self.ears.sample(gain * self.envelope * wave, pan)
    }
}

#[derive(Default)]
struct Rain {
    ctrl: [f32; 4],
    surface: f32,
    broad_l: f32,
    low_l: f32,
    broad_r: f32,
    low_r: f32,
    taps: [[f32; 2]; 2],
    ping: [[f32; 2]; 2], // displacement and quadrature per ear
    rotation: (f32, f32),
}
impl Rain {
    fn sample(&mut self, target: [f32; 4], surface: f32, x: f32, wings: [f32; 2]) -> (f32, f32) {
        for (v, t) in self.ctrl.iter_mut().zip(target) {
            *v += 0.002 * (t - *v);
        }
        self.surface += 0.001 * (surface - self.surface);
        let [gain, pan, wash, drops] = self.ctrl;
        let [a_noise, b_noise] = wings;

        // Decorrelated stereo rain curtain for left and right ears.
        self.broad_l += 0.34 * (x - self.broad_l);
        self.low_l += 0.068 * (self.broad_l - self.low_l);
        self.broad_r += 0.34 * (b_noise - self.broad_r);
        self.low_r += 0.068 * (self.broad_r - self.low_r);
        let hiss_l = self.broad_l - self.low_l;
        let hiss_r = self.broad_r - self.low_r;

        // Surface-aware wash: water sparkles with micro-pings, stone splatters crisper,
        // foliage/earth stays a warm papery patter.
        let water = self.surface.max(0.);
        let stone = (-self.surface).max(0.);
        // Excite only the velocity: even overlapping drops leave displacement continuous.
        if water > 0.2 && wash > 0.02 && x.abs() > 1. - 36. / synth::play::SR {
            self.rotation = (TAU * (1350. + 1250. * b_noise.abs()) / synth::play::SR).sin_cos();
            let [[_, vl], [_, vr]] = &mut self.ping;
            *vl += 0.22 * x * (0.85 - 0.35 * a_noise);
            *vr += 0.22 * x * (0.85 + 0.35 * a_noise);
        }
        let [[ping_l, _], [ping_r, _]] = self.ping;
        let (s, c) = self.rotation;
        for state in &mut self.ping {
            let [p, v] = *state;
            *state = if p.abs() + v.abs() < 1e-7 {
                [0.; 2]
            } else {
                [0.994 * (c * p + s * v), 0.994 * (c * v - s * p)]
            };
        }
        let ground_l = wash
            * (self.low_l * (1. - 0.18 * stone)
                + (0.14 * water + 0.22 * stone) * hiss_l
                + water * ping_l);
        let ground_r = wash
            * (self.low_r * (1. - 0.18 * stone)
                + (0.14 * water + 0.22 * stone) * hiss_r
                + water * ping_r);

        // Rare signed impulses softened by plumage, heard mostly on the struck wing.
        for ([ring, felt], noise) in self.taps.iter_mut().zip([a_noise, b_noise]) {
            let hit = if noise.abs() > 1. - drops { noise } else { 0. };
            *ring = 0.962 * *ring + hit;
            *felt += 0.22 * (*ring - *felt);
        }
        let [[_, a], [_, b]] = self.taps;
        (
            gain * (hiss_l * (0.68 - 0.55 * pan) + ground_l + 0.10 * (a + 0.25 * b)),
            gain * (hiss_r * (0.68 + 0.55 * pan) + ground_r + 0.10 * (b + 0.25 * a)),
        )
    }
}

#[derive(Default)]
struct Vario {
    beat: f32,
    phase: f32,
    hz: f32,
    gain: f32,
}
impl Vario {
    fn add(&mut self, out: &mut [f32], rate: f32) {
        let (hz, level, duty, step) = if rate > 0. {
            let t = (rate - 0.3) / 4.7;
            let period = 0.78 - 0.56 * t;
            let level = 0.038 * (8. * t).min(0.65 + 0.35 * t);
            (
                680. + 580. * t,
                level,
                (0.155 - 0.09 * t) / period,
                1. / (period * synth::play::SR),
            )
        } else if rate < 0. {
            (190., 0.022 * (-rate - 2.) / 4., 1., 0.)
        } else {
            (self.hz, 0., 1., 0.)
        };
        if self.hz == 0. {
            self.hz = hz;
        }
        for [l, r] in out.as_chunks_mut::<2>().0 {
            let target = if self.beat < duty { level } else { 0. };
            self.beat = (self.beat + step).fract();
            // Slew both pulse edges and control changes; keep carrier phase continuous.
            self.gain += (target - self.gain).clamp(-4. / synth::play::SR, 4. / synth::play::SR);
            if self.gain == 0. && rate == 0. {
                *self = Self::default();
                break;
            }
            if self.gain > 0. {
                self.hz += 0.002 * (hz - self.hz);
                self.phase = (self.phase + self.hz / synth::play::SR).fract();
                let x = self.gain * (TAU * self.phase).sin();
                *l += x;
                *r += x;
            }
        }
    }
}

fn echo_delay(metres: f32) -> f32 {
    2. * metres / 343. * synth::play::SR
}

const TAIL_LEN: usize = 4096;
const TAIL_TAP: usize = 2753;

#[derive(Default)]
struct Echo {
    line: Vec<f32>,
    head: usize,
    age: usize,
    taps: [[f32; 6]; 5], // delay, gain, pan, low pass, old delay, old mix
    tail_l: Vec<f32>,
    tail_r: Vec<f32>,
    tail_head: usize,
    tail_age: usize,
    tail_lp: [f32; 2],
    reply: f32,
    reply_left_bank: bool,
}
impl Echo {
    fn new() -> Self {
        let len = (echo_delay(208.) as usize + 2).next_power_of_two();
        Self {
            line: vec![0.; len],
            tail_l: vec![0.; TAIL_LEN],
            tail_r: vec![0.; TAIL_LEN],
            ..Self::default()
        }
    }
    fn sample(&mut self, send: f32, walls: [[f32; 3]; 5], live: bool) -> (f32, f32) {
        if !live
            || self
                .taps
                .iter()
                .zip(walls)
                .all(|([_, wet, ..], [_, gain, _])| *wet + gain < 0.00001)
        {
            self.age = 0; // Invalidate history without clearing the heap buffer on the callback.
            self.tail_age = 0;
            self.tail_lp = [0.; 2];
            (self.taps, self.reply) = ([[0.; 6]; 5], 0.);
            return (0., 0.);
        }
        let mask = self.line.len() - 1;
        if let Some(slot) = self.line.get_mut(self.head) {
            *slot = send;
        }
        let read = |n| {
            if n > self.age {
                return 0.;
            }
            self.line
                .get(self.head.wrapping_sub(n) & mask)
                .copied()
                .unwrap_or(0.)
        };
        self.reply = (self.reply - 1. / synth::play::SR).max(0.);
        let note = 10. * (self.reply - 2.);
        let u = 1. - note.fract();
        let answer = if (0. ..2.).contains(&note) {
            0.5 * u * (1. - u) * (TAU * u * (130. - 35. * u)).sin()
        } else {
            0.
        };
        let voices = if self.reply_left_bank {
            [answer, 0., 0., 0., 0.]
        } else {
            [0., answer, 0., 0., 0.]
        };
        let (mut l, mut r) = (0., 0.);
        let mut total_wet = 0_f32;
        for (([lag, wet, side, low, old, fade], [d, g, pan]), reply) in
            self.taps.iter_mut().zip(walls).zip(voices)
        {
            // Limited delay slew avoids clicks; a newly audible wall starts at its own range.
            let d = d.clamp(1., (mask - 1) as f32);
            if *wet < 0.00001 {
                *lag = d;
                *fade = 0.;
                *low = 0.;
                if g < 0.00001 {
                    continue;
                }
            }
            // A head turn can reveal a different cliff. Dissolve between read
            // positions over 10 ms instead of sweeping through empty space.
            if *fade == 0. && (d - *lag).abs() > echo_delay(3.) {
                *old = *lag;
                *lag = d;
                *fade = 1.;
            }
            *lag += ((d - *lag) * 0.003).clamp(-0.18, 0.18);
            *wet += 0.001 * (g - *wet);
            *side += 0.002 * (pan - *side);
            let tap = |delay: f32| {
                let n = delay as usize;
                let a = read(n);
                a + (read(n + 1) - a) * delay.fract()
            };
            let mut x = tap(*lag);
            if *fade > 0. {
                x += *fade * (tap(*old) - x);
                *fade = (*fade - 100. / synth::play::SR).max(0.);
            }
            *low += (0.33 / (1. + 2.4 * *lag / synth::play::SR)) * (x - *low);
            let wet_out = *wet * (*low + reply);
            total_wet += *wet;
            l += wet_out * (0.67 - 0.33 * *side);
            r += wet_out * (0.67 + 0.33 * *side);
        }

        // Cross-swapped, air-damped valley diffusion tail (arrives after direct wall taps).
        let tail_mask = TAIL_LEN - 1;
        let (tl_raw, tr_raw) = if self.tail_age >= TAIL_TAP {
            let idx = self.tail_head.wrapping_sub(TAIL_TAP) & tail_mask;
            (
                self.tail_l.get(idx).copied().unwrap_or(0.),
                self.tail_r.get(idx).copied().unwrap_or(0.),
            )
        } else {
            (0., 0.)
        };
        let [lp_l, lp_r] = &mut self.tail_lp;
        *lp_l += 0.14 * (tl_raw - *lp_l);
        *lp_r += 0.14 * (tr_raw - *lp_r);
        let fb = (0.16 * (total_wet * 2.5).min(1.)).min(0.16);
        if let Some(slot) = self.tail_l.get_mut(self.tail_head) {
            *slot = r + fb * *lp_r;
        }
        if let Some(slot) = self.tail_r.get_mut(self.tail_head) {
            *slot = l + fb * *lp_l;
        }
        self.tail_head = (self.tail_head + 1) & tail_mask;
        self.tail_age = (self.tail_age + 1).min(tail_mask);

        self.head = (self.head + 1) & mask;
        self.age = (self.age + 1).min(mask);
        (l + 0.24 * *lp_l, r + 0.24 * *lp_r)
    }
}

fn body_stereo(x: f32, pan: f32, mean_power: f32, swing: f32) -> (f32, f32) {
    // Trade power between ears without changing their combined power.
    let side = swing * pan;
    (
        x * (mean_power - side).sqrt(),
        x * (mean_power + side).sqrt(),
    )
}

// Unity through ordinary peaks, then a smooth shoulder. Leave space for the
// independent variometer even when a close wall returns a loud wing stroke.
fn soften(x: f32, knee: f32, room: f32) -> f32 {
    let over = x.abs() - knee;
    if over <= 0. {
        x
    } else {
        (knee + room * over / (room + over)).copysign(x)
    }
}

struct Air {
    mix: Mix,
    noise: u32,
    body_pan: [f32; 3],
    aero: aero::Synth,
    scene: [Layer; 6],
    regional: [Layer; 7],
    prey: [Rustle; 2],
    animals: voices::Bank,
    rain: Rain,
    torrents: [Torrent; 5],
    water_noise: seed::Rng,
    mute: f32,
    vario: Vario,
    echo: Echo,
}
impl Air {
    fn new(mix: Mix) -> Self {
        Self {
            mix,
            noise: 3,
            body_pan: [-1., 1., 0.],
            aero: aero::Synth::default(),
            scene: Default::default(),
            regional: Default::default(),
            prey: Default::default(),
            animals: Default::default(),
            rain: Rain::default(),
            torrents: Default::default(),
            water_noise: seed::Rng::new(797),
            mute: 0.,
            vario: Vario::default(),
            echo: Echo::new(),
        }
    }
    fn noise(&mut self) -> f32 {
        self.noise = self.noise.wrapping_mul(1664525).wrapping_add(1013904223);
        self.noise as i32 as f32 / i32::MAX as f32
    }
}
impl Source for Air {
    fn add(&mut self, out: &mut [f32]) {
        let speed = self.mix.wind.get();
        let [left, right] = self.mix.feathers.each_ref().map(Knob::get);
        let [left_turn, right_turn, wind_pan] = self.mix.body_pan.each_ref().map(Knob::get);
        let body_pan = [left_turn - 1., right_turn + 1., wind_pan];
        let flutter = self.mix.flutter.get();
        let size = self.mix.size.get().clamp(0.72, 1.5);
        let pause = self.mix.paused.get();
        let animals = self.animals.listen(&self.mix.field, pause > 0.);
        let vario = if pause == 0. {
            self.mix.vario.get()
        } else {
            0.
        };
        let ocean = self.mix.ocean.get() > 0.5;
        let mut scene = self
            .mix
            .scene
            .each_ref()
            .map(|layer| layer.each_ref().map(Knob::get));
        let (kinds, prey) = if ocean {
            // No forest contact note or prey rustle, regardless of update order.
            let [.., [gain, _, _]] = &mut scene;
            *gain = 0.;
            ([0, 1, 2, SPRAY, SPRAY, 5], [[0.; 3]; 2])
        } else {
            let prey = self
                .mix
                .prey
                .each_ref()
                .map(|voice| voice.each_ref().map(Knob::get));
            ([0, 1, 2, 3, 4, 5], prey)
        };
        let regional = self
            .mix
            .regional
            .each_ref()
            .map(|voice| voice.each_ref().map(Knob::get));
        let audible = self
            .regional
            .iter()
            .zip(regional)
            .any(|(layer, [gain, ..])| {
                let [previous, ..] = layer.ctrl;
                gain.max(previous) >= 0.00001
            });
        let water = self
            .mix
            .water
            .each_ref()
            .map(|voice| voice.each_ref().map(Knob::get));
        let flowing = self.torrents.iter().zip(water).any(|(voice, [gain, ..])| {
            let [previous, ..] = voice.ctrl;
            gain.max(previous) > 0.
        });
        let rain = self.mix.rain.each_ref().map(Knob::get);
        let rain_surface = self.mix.rain_surface.get();
        let [target, ..] = rain;
        let [wet, ..] = self.rain.ctrl;
        let rain_live = target.max(wet) > 0.00001;
        let walls = self
            .mix
            .walls
            .each_ref()
            .map(|wall| wall.each_ref().map(Knob::get));
        let echo = self.echo.age != 0 || walls.iter().any(|[_, gain, _]| *gain > 0.);
        let call = self.mix.call.take();
        self.aero
            .begin_buffer(&self.mix.aero, call, size, pause > 0.);
        if call > 0. && pause == 0. {
            let [[_, left, _], [_, right, _], ..] = walls;
            if left.max(right) > 0.08 && self.echo.reply == 0. && self.mix.reply.get() > 0. {
                // Stay on one bank throughout the phrase, even as the listener turns.
                self.echo.reply_left_bank = left > right;
                self.echo.reply = 3.35;
            }
        }
        for [l, r] in out.as_chunks_mut::<2>().0 {
            let x = self.noise();
            let a_noise = self.noise();
            let b_noise = self.noise();
            for (pan, target) in self.body_pan.iter_mut().zip(body_pan) {
                *pan += 0.003 * (target - *pan);
            }
            let [a_pan, b_pan, w_pan] = self.body_pan;
            let body = self.aero.sample(
                [x, a_noise, b_noise],
                [speed, left, right, flutter],
                size,
                w_pan,
            );
            // At the chase endpoints each wing keeps its original 1 : 0.25 gains.
            let (al, ar) = body_stereo(body.left_wing, a_pan, 17. / 32., 15. / 32.);
            let (bl, br) = body_stereo(body.right_wing, b_pan, 17. / 32., 15. / 32.);
            let (wl, wr) = body.wind;
            let (tl, tr) = body.touch;
            self.mute += (pause - self.mute).clamp(-24. / synth::play::SR, 24. / synth::play::SR);
            let mut habitat = (0_f32, 0_f32);
            let mut wild_echo = 0_f32;
            if self.mute < 1. {
                let noise = [x, b_noise, a_noise, b_noise, a_noise, x];
                let layers = self.scene.iter_mut().zip(scene).zip(noise);
                for (((layer, target), noise), kind) in layers.zip(kinds) {
                    let (l, r) = layer.sample(target, noise, kind);
                    habitat.0 += l;
                    habitat.1 += r;
                }
                for ((voice, target), noise) in
                    self.prey.iter_mut().zip(prey).zip([a_noise, b_noise])
                {
                    let (l, r) = voice.sample(target, noise);
                    habitat.0 += l;
                    habitat.1 += r;
                }
                if audible {
                    let kinds = [0, 1, 2, SPRAY, SPRAY, CRANE, CRANE];
                    let noise = [x, b_noise, a_noise, b_noise, a_noise, a_noise, b_noise];
                    let layers = self.regional.iter_mut().zip(regional).zip(noise);
                    for (((layer, target), noise), kind) in layers.zip(kinds) {
                        let (l, r) = layer.sample(target, noise, kind);
                        habitat.0 += l;
                        habitat.1 += r;
                    }
                }
                if flowing {
                    let voices = self.torrents.iter_mut().zip(water);
                    for ((voice, target), depth) in voices.zip([2.5, 2.5, 1.35, 0.85, 0.85]) {
                        let noise = self.water_noise.bipolar();
                        let (l, r) = voice.sample(target, noise, depth);
                        habitat.0 += l;
                        habitat.1 += r;
                    }
                }
                if animals {
                    let (l, r) = self.animals.sample(a_noise, b_noise);
                    habitat.0 += l;
                    habitat.1 += r;
                    wild_echo = 0.26 * (l + r);
                }
                if rain_live {
                    let (l, r) = self.rain.sample(rain, rain_surface, x, [a_noise, b_noise]);
                    habitat.0 += l;
                    habitat.1 += r;
                }
            }
            let duck = 1. - 1.8 * self.aero.voice_env();
            let (el, er) = if echo {
                self.echo
                    .sample(body.echo_send + wild_echo, walls, self.mute < 1.)
            } else {
                (0., 0.)
            };
            let channel = |direct, bed| {
                let sum = direct + duck * soften(bed, 0.17, 0.05);
                soften(sum, 0.78, 0.16) * (1. - self.mute)
            };
            *l += channel(wl + body.call + al + bl + tl + el, habitat.0);
            *r += channel(wr + body.call + br + ar + tr + er, habitat.1);
        }
        if animals && self.mute >= 1. {
            self.animals.silence();
        }
        if audible && self.mute >= 1. {
            self.regional = Default::default();
        }
        if flowing && self.mute >= 1. {
            self.torrents = Default::default();
        }
        if vario != 0. || self.vario.hz != 0. {
            self.vario.add(out, vario);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::range::Range;

    #[test]
    fn the_rising_wing_dominates_its_ear() {
        let mut bird = Bird::new(Range::new(47));
        bird.flex.x = 0.;
        for twist in [-0.1, 0.1] {
            bird.flex.y = twist;
            let mix = Mix::default();
            mix.set(bird, false, true);
            let mut synth = Air::new(mix);
            let mut out = [0.; 8192];
            synth.add(&mut out);
            let [left, right] = out
                .as_chunks::<2>()
                .0
                .iter()
                .fold([0., 0.], |[left, right], &[l, r]| {
                    [left + l * l, right + r * r]
                });
            assert!((left - right) * twist > 0.);
        }
    }

    #[test]
    fn looking_aft_reverses_body_stereo_without_changing_source_power() {
        let bird = Bird::new(Range::new(47));
        let neck = crate::motion::Neck::default();
        let front = neck.head(bird, Vec2::ZERO, 0.);
        let aft = neck.head(bird, vec2(TAU * 0.5, 0.), 0.);
        let wind = bird.v - 10. * Vec3::X; // Incoming air is on the body right.
        let energy = |head, wind_only| {
            let mix = Mix::default();
            if wind_only {
                mix.wind.set(0.4);
            } else {
                let [_, right] = &mix.feathers;
                right.set(0.4);
            }
            mix.orient(bird, head, wind);
            let mut out = [0.; 8192];
            Air::new(mix).add(&mut out);
            out.as_chunks::<2>()
                .0
                .iter()
                .fold([0., 0.], |[a, b], &[l, r]| [a + l * l, b + r * r])
        };
        for wind_only in [false, true] {
            let [fl, fr] = energy(Some(front), wind_only);
            let [al, ar] = energy(Some(aft), wind_only);
            let [cl, cr] = energy(None, wind_only);
            assert!(fr > fl && al > ar);
            assert!((fl + fr - al - ar).abs() < 0.01 * (fl + fr));
            if wind_only {
                assert!((cl - cr).abs() < 0.01 * (cl + cr));
            } else {
                assert!(cr > cl);
            }
        }
    }

    #[test]
    fn habitat_tracks_the_head_and_pause_reaches_silence() {
        let land = Range::new(47);
        let mut bird = Bird::new(land);
        bird.walking = true;
        bird.yaw = 0.;
        let nearest = Some((bird.pos + Vec3::NEG_Z * 20., 0.5));
        let mix = Mix::default();
        for look in [-0.7, 0.7] {
            mix.habitat(land, bird, 2., look, nearest, true);
            let [_, _, [_, pan, _], ..] = &mix.scene;
            assert!(pan.get() * look > 0.);
        }
        let mut synth = Air::new(mix.clone());
        let mut out = [0.; 8192];
        synth.add(&mut out);
        let energy = |samples: &[f32]| samples.iter().map(|x| x * x).sum::<f32>();
        assert!(energy(&out) > 0.);
        mix.habitat(land, bird, 2., 0., nearest, false);
        out.fill(0.);
        synth.add(&mut out);
        assert!(energy(&out) > 0., "pause should fade rather than cut");
        out.fill(0.);
        synth.add(&mut out);
        assert!(energy(&out) < f32::EPSILON);
    }

    #[test]
    fn turning_across_a_breaker_swaps_ears() {
        let land = Range::generated(47);
        let source = point(Vec2::ZERO, land.floor(Vec2::ZERO));
        for right in [Vec3::X, Vec3::NEG_X] {
            let mut wash = Wash {
                ear: source + Vec3::X * 40. + Vec3::Y * 9.,
                right,
                ..Default::default()
            };
            wash.hear(land, source, 135., 0.16);
            assert!(wash.side * right.x < 0. && wash.power > 0.);
        }
    }

    #[test]
    fn ocean_spray_tracks_clearance_speed_and_the_head() {
        let land = Range::ocean(47);
        let mut bird = Bird::new(land);
        bird.kind = Kind::Albatross;
        bird.pos = point(Vec2::ZERO, land.surface(Vec2::ZERO).water_y + 1.);
        bird.v = 24. * Vec3::NEG_Z;
        bird.yaw = 0.;
        bird.bank = 0.65;
        bird.pitch = 0.;
        bird.fold = 0.;
        bird.walking = false;
        let mix = Mix::default();
        let [
            [surf, _, _],
            [skim, _, _],
            _,
            [left, _, _],
            [right, pan, _],
            _,
        ] = &mix.scene;
        mix.habitat(land, bird, 0., 0., None, true);
        assert!(surf.get() > 0. && skim.get() > 0. && right.get() > left.get() && pan.get() > 0.);
        mix.habitat(land, bird, 0., TAU * 0.5, None, true);
        assert!(right.get() > left.get() && pan.get() < 0.);
        let mut high = bird;
        high.pos.y += 8.;
        let mut slow = bird;
        slow.v = Vec3::ZERO;
        for bird in [high, slow] {
            mix.habitat(land, bird, 0., 0., None, true);
            assert!(surf.get() > 0. && skim.get() == 0. && right.get() == 0. && left.get() == 0.);
        }
    }

    #[test]
    fn prey_follows_the_listener_and_still_prey_is_silent() {
        let energy = |right, owl, distance, strength| {
            let mix = Mix::default();
            mix.prey(
                Vec3::ZERO,
                right,
                [Some((Vec3::X * distance, strength)), None],
                owl,
            );
            let mut synth = Air::new(mix);
            let mut out = [0.; 8192];
            let mut energy = [0., 0.];
            for _ in 0..16 {
                out.fill(0.);
                synth.add(&mut out);
                for &[l, r] in out.as_chunks::<2>().0 {
                    let [left, right] = &mut energy;
                    *left += l * l;
                    *right += r * r;
                }
            }
            energy
        };
        let [far, near] = energy(Vec3::X, false, 2., 1.);
        let [turned_near, turned_far] = energy(Vec3::NEG_X, false, 2., 1.);
        assert!(near > 2. * far && far > 0.);
        assert!(turned_near > 2. * turned_far && turned_far > 0.);
        let [owl_far, owl_near] = energy(Vec3::X, true, 12., 1.);
        assert!(owl_near > owl_far && owl_far > 0.);
        let silent = |[l, r]: [f32; 2]| l + r < f32::EPSILON;
        assert!(silent(energy(Vec3::X, true, 2., 0.)));
    }

    #[test]
    fn mirrored_drop_positions_favor_opposite_ears() {
        for side in [-0.8, 0.8] {
            let ctrl = [1., 0., 1., 0.];
            let mut rain = Rain {
                ctrl,
                surface: 1.,
                ..Rain::default()
            };
            rain.sample(ctrl, 1., 1., [side, 0.]);
            let [[left, _], [right, _]] = rain.ping;
            assert!((right.abs() - left.abs()) * side > 0.);
        }
    }

    #[test]
    fn rain_favors_the_wet_side_and_fades_out() {
        for side in [-0.8, 0.8] {
            let mix = Mix::default();
            let [hiss, pan, _, _] = &mix.rain;
            hiss.set(0.12);
            pan.set(side);
            let mut synth = Air::new(mix.clone());
            let mut out = [0.; 8192];
            synth.add(&mut out);
            let [left, right] = out
                .as_chunks::<2>()
                .0
                .iter()
                .fold([0., 0.], |[a, b], &[l, r]| [a + l * l, b + r * r]);
            let (near, far) = if side < 0. {
                (left, right)
            } else {
                (right, left)
            };
            assert!(near > 2. * far && far > 0.);
            hiss.set(0.);
            for _ in 0..3 {
                out.fill(0.);
                synth.add(&mut out);
            }
            assert!(out.iter().all(|x| x.abs() < 0.00001));
        }
    }

    #[test]
    fn wall_returns_arrive_in_distance_order_and_favor_the_near_ear() {
        let mut echo = Echo::new();
        let walls = [
            [echo_delay(17.), 0.25, -1.],
            [echo_delay(34.), 0.12, 1.],
            [0.; 3],
            [0.; 3],
            [0.; 3],
        ];
        let (mut before, mut near, mut far) = (0., [0.; 2], [0.; 2]);
        for i in 0..(0.27 * synth::play::SR) as usize {
            let (l, r) = echo.sample(f32::from(i == 0), walls, true);
            let t = i as f32 / synth::play::SR;
            if t < 0.095 {
                before += l * l + r * r;
            }
            let band = if (0.095..0.11).contains(&t) {
                &mut near
            } else if (0.19..0.22).contains(&t) {
                &mut far
            } else {
                continue;
            };
            let [left, right] = band;
            *left += l * l;
            *right += r * r;
        }
        let ([nl, nr], [fl, fr]) = (near, far);
        assert!(before < f32::EPSILON && nl > 2. * nr && nr > 0. && fr > 2. * fl && fl > 0.);
    }

    #[test]
    fn cranes_wait_for_liftoff_then_answer_from_their_moving_slots() {
        let (land, mut birds) = crate::waders::estuary();
        let [(bank, _), ..] = birds.observe();
        let mut player = Bird::new(land);
        player.pos = bank + Vec3::Y * 10.;
        player.walking = false;
        let mix = Mix::default();
        let [.., lead, answer] = &mix.regional;
        let mut duet = Duet::default();
        let mut heard = [false; 2];
        let dt = 1. / crate::flight::HZ as f32;
        for tick in 0..(3 * crate::flight::HZ) {
            let t = tick as f32 * dt;
            birds.step(land, player, t, dt, crate::day::Day::default());
            duet.step(&birds, land, t);
            let ear = player.pos - Vec3::X * 30.;
            duet.listen(&mix, ear, Vec3::X);
            let voices = [lead, answer];
            let [first, second] = voices.map(|[gain, ..]| gain.get() > 0.);
            let [called, replied] = &mut heard;
            if second {
                assert!(*called);
            }
            *called |= first;
            *replied |= second;
            for ([gain, pan, _], voice) in voices.into_iter().zip(duet.voices) {
                if gain.get() > 0. {
                    let (i, ..) = voice.unwrap();
                    let (pos, flight) = birds.observe()[i];
                    assert!(flight.is_some());
                    assert!((pan.get() - (pos - ear).normalize().x).abs() < 0.001);
                }
            }
        }
        assert!(heard.into_iter().all(|x| x));
    }

    #[test]
    fn slow_air_alone_is_not_a_warning() {
        let mut bird = Bird::new(Range::new(47));
        bird.speed = 0.8 * bird.kind.trim();
        bird.flex.x = 0.;
        let mix = Mix::default();
        mix.set(bird, false, true);
        assert!(mix.flutter.get().abs() < f32::EPSILON);
        bird.flex.x = 0.08;
        mix.set(bird, false, true);
        let strain = mix.flutter.get();
        bird.stalled = true;
        mix.set(bird, false, true);
        assert!(strain > 0. && mix.flutter.get() > strain);
        bird.walking = true;
        mix.set(bird, false, true);
        assert!(mix.flutter.get().abs() < f32::EPSILON);
    }

    #[test]
    fn spanwise_gust_excites_the_struck_wing_and_stays_bounded() {
        let mut bird = Bird::new(Range::new(47));
        bird.flex = Vec2::ZERO;
        bird.speed = bird.kind.trim();
        for gust in [-0.35, 0.35] {
            bird.span_gust = gust;
            bird.flex_rate = vec2(0., -gust * 2.5);
            let mix = Mix::default();
            mix.set(bird, false, true);
            let mut out = [0.; 8192];
            Air::new(mix).add(&mut out);
            assert!(out.iter().all(|x| x.is_finite() && x.abs() < 1.));
            let [left, right] = out
                .as_chunks::<2>()
                .0
                .iter()
                .fold([0., 0.], |[l, r], &[a, b]| [l + a * a, r + b * b]);
            // Positive span_gust strikes the right wing; negative strikes the left.
            assert!((right - left) * gust > 0.);
        }
    }

    #[test]
    fn owl_is_darker_and_quieter_than_falcon_and_stoop_brightens_dive() {
        let measure = |kind: Kind, speed_ratio: f32, fold: f32| {
            let mut bird = Bird::new(Range::new(47));
            bird.kind = kind;
            bird.speed = kind.trim() * speed_ratio;
            bird.fold = fold;
            bird.flex = vec2(0.08, 0.);
            let mix = Mix::default();
            mix.set(bird, false, true);
            let mut out = [0.; 8192];
            Air::new(mix).add(&mut out);
            assert!(out.iter().all(|x| x.is_finite() && x.abs() < 1.));
            let (mut power, mut diff, mut prev) = (0_f32, 0_f32, 0_f32);
            for &[l, r] in out.as_chunks::<2>().0 {
                let m = 0.5 * (l + r);
                power += m * m;
                diff += (m - prev) * (m - prev);
                prev = m;
            }
            (power, diff / power.max(1e-12))
        };
        let (owl_p, owl_hf) = measure(Kind::Owl, 1.0, 0.);
        let (falc_p, falc_hf) = measure(Kind::Falcon, 1.0, 0.);
        let (stoop_p, stoop_hf) = measure(Kind::Falcon, 2.8, crate::flight::TUCK);
        assert!(owl_p < falc_p && owl_hf < falc_hf);
        assert!(stoop_p > falc_p && stoop_hf > falc_hf);
    }

    #[test]
    fn brake_and_valley_reflections_obey_laws_and_same_run_determinism() {
        let land = Range::highlands(47);
        let mut bird = Bird::new(land);
        bird.speed = bird.kind.trim();
        bird.flex = vec2(0.05, 0.);
        let render = |b: Bird, call: bool| {
            let mix = Mix::default();
            mix.set(b, call, true);
            let mut out = [0.; 8192];
            Air::new(mix).add(&mut out);
            assert!(out.iter().all(|x| x.is_finite() && x.abs() < 1.));
            out
        };
        let glide = render(bird, false);
        let glide_again = render(bird, false);
        assert_eq!(glide, glide_again);
        let mut flaring = bird;
        flaring.brake = 0.9;
        let flare = render(flaring, false);
        let energy = |s: &[f32]| s.iter().map(|x| x * x).sum::<f32>();
        assert!(energy(&flare) > energy(&glide) * 1.15);

        // Open ocean clears valley walls cleanly.
        let ocean = Range::ocean(47);
        let mix = Mix::default();
        mix.habitat(ocean, bird, 0., 0., None, true);
        assert!(mix.walls.iter().all(|[_, g, _]| g.get() == 0.));
    }
}
