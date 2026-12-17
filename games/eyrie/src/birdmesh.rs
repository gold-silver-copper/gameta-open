//! Birds drawn from their own flight state. There are no animation clips:
//! the wing is a three-bone arm (shoulder, wrist, tip) whose planform is
//! interpolated between a spread wing and the stoop's teardrop by the flight
//! model's tuck; flapping rotates the arm and, lagging, the hand, and folds
//! the hand on the upstroke; the primaries fan apart as the lift
//! coefficient rises (slow, heavy flight) and close in a fast glide; the
//! tail spreads when braking; the feet drop when the talons open.

use crate::colour::mix;
use crate::flight::Bird;
use crate::gfx::{Shot, rgb};
use crate::raster::Eye;
use crate::sky::{Light, henyey_greenstein};
use crate::species::Tail;
use glam::{Vec3, vec3};

/// A planform point: (fraction of half-span outward, metres forward).
type Pt = (f32, f32);

fn lerp_pt(a: Pt, b: Pt, t: f32) -> Pt {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

/// The pose the renderer needs: where, which way, and the wing's state.
#[derive(Clone, Copy)]
pub struct Pose {
    pub pos: Vec3,
    pub fwd: Vec3,
    pub up: Vec3,
    pub right: Vec3,
}

struct Builder<'a> {
    eye: &'a Eye,
    light: &'a Light,
    tris: Vec<([Vec3; 3], [u32; 2], f32)>,
}

fn at(p: &Pose, x: f32, y: f32, z: f32) -> Vec3 {
    p.pos + p.right * x + p.up * y + p.fwd * z
}

impl Builder<'_> {
    /// A triangle whose winding makes its normal the dorsal side; colours
    /// are (dorsal, ventral); `thin` makes it glow when backlit.
    fn add(&mut self, a: Vec3, b: Vec3, c: Vec3, dorsal: u32, ventral: u32, thin: f32) {
        self.tris.push(([a, b, c], [dorsal, ventral], thin));
    }

    /// `halo`: a colour to draw an outline in first, every triangle grown
    /// by about a pixel and pushed back in depth, so a bird keeps its shape
    /// against any background.
    fn flush(self, shot: &mut Shot, halo: Option<u32>) {
        let eye = self.eye;
        let l = self.light;
        if let Some(col) = halo {
            let hc = rgb(col);
            for ([a, b, c], _, _) in &self.tris {
                let mid = (*a + *b + *c) * (1.0 / 3.0);
                let (_, _, z) = eye.cam_space(mid);
                if z < 0.3 {
                    continue;
                }
                // One screen pixel of outline, in metres at this depth.
                let px = z / eye.focal;
                let grow = |p: Vec3| {
                    let d = p - mid;
                    let len = d.length().max(1e-4);
                    p + d * (1.3 * px / len)
                };
                // Pushed back along the view, so the bird itself stays in front.
                let v = |p: Vec3| {
                    let q = grow(p);
                    q + (q - eye.pos).normalize_or_zero() * (z * 0.012 + 0.03)
                };
                shot.tri([v(*a), v(*b), v(*c)], [hc, hc, hc]);
            }
        }
        for (i, ([a, b, c], [dc, vc], thin)) in self.tris.iter().enumerate() {
            let n = (*b - *a).cross(*c - *a);
            let len = n.length();
            if len < 1e-9 {
                continue;
            }
            let n = n * (1.0 / len);
            let mid = (*a + *b + *c) * (1.0 / 3.0);
            let view = (eye.pos - mid).normalize_or_zero();
            let facing = n.dot(view);
            let (seen, base) = if facing >= 0.0 { (n, *dc) } else { (-n, *vc) };
            let lam = seen.dot(l.sun).max(0.0);
            // Light through thin feathers when the sun is behind them.
            let through = (-seen.dot(l.sun)).max(0.0)
                * thin
                * (henyey_greenstein(-view.dot(l.sun), 0.6) * 1.5).min(1.5);
            let rim = (1.0 - facing.abs()).powi(3) * 0.55;
            // Black plumage is glossy, not void: a floor on the albedo and
            // a sheen that does not depend on it keep corvids readable.
            let bc = rgb(base);
            let bc = (bc.0.max(38.0), bc.1.max(38.0), bc.2.max(42.0));
            let sheen = rim * 70.0 + lam * 12.0;
            let k = (
                l.ambient.0 * 1.9 + 0.12 + l.sun_color.0 * (lam * 1.25 + through * 0.6 + rim),
                l.ambient.1 * 1.9 + 0.12 + l.sun_color.1 * (lam * 1.25 + through * 0.5 + rim),
                l.ambient.2 * 2.0 + 0.14 + l.sun_color.2 * (lam * 1.2 + through * 0.35 + rim),
            );
            let col = (
                bc.0 * k.0 + 6.0 + l.sun_color.0 * sheen,
                bc.1 * k.1 + 6.0 + l.sun_color.1 * sheen,
                bc.2 * k.2 + 6.0 + l.sun_color.2 * sheen,
            );
            // A touch of gradient along the triangle so it reads as rounded.
            let dark = (col.0 * 0.82, col.1 * 0.82, col.2 * 0.85);
            match uncovered(&self.tris, i) {
                None => shot.tri([*a, *b, *c], [col, col, dark]),
                Some(pieces) => {
                    // (Each piece shaded as that place of the whole
                    // triangle is: its gradient runs on across the cut.)
                    let toward_c = |q: Vec3| {
                        (n.dot((*b - *a).cross(q - *a)) / n.dot((*b - *a).cross(*c - *a)))
                            .clamp(0.0, 1.0)
                    };
                    let at = |q: Vec3| {
                        let w = toward_c(q);
                        (
                            col.0 + (dark.0 - col.0) * w,
                            col.1 + (dark.1 - col.1) * w,
                            col.2 + (dark.2 - col.2) * w,
                        )
                    };
                    for p in pieces {
                        shot.tri(p, p.map(at));
                    }
                }
            }
        }
    }
}

/// What of a bird's triangle `i` is drawn, where a later one lies on it in
/// one plane (a covert band on the arm, a feather on the next, the hand's
/// primaries): the pieces the later ones leave uncovered, so the later lies
/// on top and none fights for depth ([`mesh::cut`]). None when no later
/// one covers any of it (a covering that leaves less than a sliver counts
/// as none): it is drawn whole.
fn uncovered(tris: &[([Vec3; 3], [u32; 2], f32)], i: usize) -> Option<Vec<[Vec3; 3]>> {
    let (t, _, _) = *tris.get(i)?;
    let mut left = vec![t.to_vec()];
    let mut cut = false;
    for &(over, _, _) in tris.iter().skip(i + 1) {
        let covers = mesh::cut::in_one_plane(t, over)
            && left
                .iter()
                .any(|p| !mesh::cut::fan(&mesh::cut::covered(p, over)).is_empty());
        if covers {
            cut = true;
            left = left
                .into_iter()
                .flat_map(|p| mesh::cut::uncovered(p, over))
                .collect();
        }
    }
    cut.then(|| left.iter().flat_map(|p| mesh::cut::fan(p)).collect())
}

/// Draws one bird. `mark` (faction colour) tints a thin rim; 0 for none.
pub fn draw_bird(
    shot: &mut Shot,
    eye: &Eye,
    light: &Light,
    bird: &Bird,
    pos: Vec3,
    mark: u32,
    carrying: bool,
) {
    let sp = bird.sp;
    let (_, _, z) = eye.cam_space(pos);
    if z < 0.2 {
        return;
    }
    let px = sp.span * eye.focal / z;
    let ink = mix(sp.dorsal, 0x000000, 0.35);
    let dist = (pos - eye.pos).length();
    let fogged = ink;
    let fwd = bird.fwd();
    let up = bird.body_up();
    let right = fwd.cross(up).normalize_or_zero();
    // Birds that matter never shrink below a readable silhouette (drawn
    // where they are; only the marks grow).
    let min_px = if mark != 0 && dist < 1100.0 {
        12.0
    } else {
        0.0
    };
    let halo = rim_for(eye, pos, fogged, mark, px);
    if px < 2.5 && min_px == 0.0 {
        // A speck: the murmuration's soft dot, a bird's span wide.
        shot.dots.push([pos.x, pos.y, pos.z, sp.span * 0.5]);
        return;
    }
    let grown = if px < min_px {
        min_px / px.max(0.5)
    } else {
        1.0
    };
    let h = sp.span * 0.5 * (1.0 - 0.6 * bird.tuck) * grown;
    let flap = bird.flap.clamp(0.0, 1.0);
    let beat = bird.flap_phase.sin() * flap;
    if px * grown < 11.0 {
        // An M: shoulder, raised wrist, swept tip.
        let segs = m_lines(
            pos,
            fwd,
            up,
            right,
            h,
            sp.span * grown,
            beat,
            bird.tuck,
            sp.tail_len,
        );
        if let Some(hc) = halo {
            for &(a, b) in &segs {
                halo_line(shot, eye, a, b, hc);
            }
        }
        for &(a, b) in &segs {
            shot.line(a, b, fogged, false);
        }
        return;
    }
    let pose = Pose {
        pos,
        fwd,
        up,
        right,
    };
    let near = px >= 32.0;
    let mut bld = Builder {
        eye,
        light,
        tris: Vec::with_capacity(64),
    };
    let span = sp.span * grown;
    let half = span * 0.5;
    // Drawn a little broader than the mean chord: the body's share of the
    // area sits at the wing root, and a thin wing seen from behind reads as a line.
    let chord = sp.area / sp.span * 1.45 * grown;
    let t = bird.tuck.clamp(0.0, 1.0);
    let cl = bird.tele.cl.clamp(0.0, 1.8);
    // Flapping: the arm swings, the hand lags and folds on the upstroke.
    let phase = bird.flap_phase;
    // A bird's wing rises from the shoulder and droops at the hand (gulls
    // and falcons) or lifts again (the soaring fingered birds): this M, not
    // a straight spar, is what says "bird" from behind.
    let glide_dihedral =
        if sp.fingers > 0 { 0.2 } else { 0.14 } + 0.03 * bird.tele.load.clamp(0.0, 4.0);
    let glide_hand = if sp.fingers > 0 { 0.1 } else { -0.32 };
    let arm = glide_dihedral * (1.0 - flap) + flap * 0.85 * phase.sin();
    let hand = arm
        + glide_hand * (1.0 - flap)
        + flap * 0.45 * (phase - 0.7).sin()
        + 0.04 * bird.tele.load.clamp(0.0, 4.0) * (1.0 - flap);
    let upstroke = flap * phase.cos().max(0.0) * 0.55;
    let hand_t = (t + upstroke).min(1.0);
    // Planforms: spread and teardrop.
    let spread = [
        (0.07, 0.5 * chord),
        (0.07, -0.85 * chord),
        (0.46, 0.52 * chord),
        (0.5, -0.6 * chord),
    ];
    let teardrop = [
        (0.09, 0.3 * chord),
        (0.09, -0.7 * chord),
        (0.24, 0.05 * chord),
        (0.16, -chord),
    ];
    let pick = |k: usize, tt: f32| {
        lerp_pt(
            *spread.get(k).unwrap_or(&(0.0, 0.0)),
            *teardrop.get(k).unwrap_or(&(0.0, 0.0)),
            tt,
        )
    };
    let (sl, st, wl, wt) = (
        pick(0, t),
        pick(1, t),
        pick(2, t),
        pick(3, hand_t * 0.7 + t * 0.3),
    );
    let tip_spread: Pt = if sp.fingers == 0 {
        (1.0, -0.28 * chord)
    } else {
        (1.0, -0.12 * chord)
    };
    let tip = lerp_pt(tip_spread, (0.17, -2.2 * chord), hand_t);
    let trail = lerp_pt((0.78, -0.72 * chord), (0.12, -1.5 * chord), hand_t);
    let dorsal = sp.dorsal;
    let ventral = sp.ventral;
    let tipc = mix(sp.dorsal, sp.accent, 0.55);
    let tipv = mix(sp.ventral, sp.accent, 0.45);
    for side in [-1.0f32, 1.0] {
        let lat = |p: Pt| p.0 * half;
        // Arm points rotate about the body axis by the arm angle.
        let armp = |p: Pt| {
            let l = lat(p);
            at(&pose, side * l * arm.cos(), l * arm.sin(), p.1)
        };
        let w_lat = lat(wl);
        let wrist_x = w_lat * arm.cos();
        let wrist_y = w_lat * arm.sin();
        let handp = |p: Pt| {
            let l = lat(p) - w_lat;
            at(
                &pose,
                side * (wrist_x + l * hand.cos()),
                wrist_y + l * hand.sin(),
                p.1,
            )
        };
        let (a_sl, a_st, a_wl, a_wt) = (armp(sl), armp(st), armp(wl), armp(wt));
        // Winding so the normal points dorsal on both sides.
        let mut add = |a: Vec3, b: Vec3, c: Vec3, d: u32, v: u32, thin: f32| {
            if side > 0.0 {
                bld.add(a, c, b, d, v, thin)
            } else {
                bld.add(a, b, c, d, v, thin)
            }
        };
        add(a_sl, a_wl, a_st, dorsal, ventral, 0.4);
        if near {
            // Close up, the secondaries are separate feathers, each a shade
            // from its neighbour, with a covert band over their roots.
            let n = 6usize;
            for k in 0..n {
                let (u0, u1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                let pt = |u: f32| lerp_pt(st, wt, u);
                let shade = mix(dorsal, 0x000000, 0.06 + 0.14 * (k % 2) as f32);
                let tip = armp(lerp_pt(pt(u1), (pt(u1).0, pt(u1).1 - chord * 0.09), 1.0));
                add(armp(pt(u0)), a_wl, tip, shade, ventral, 0.7);
                add(armp(pt(u0)), tip, armp(pt(u1)), shade, ventral, 0.7);
            }
            let covert = mix(dorsal, sp.accent, 0.3);
            let (m0, m1) = (lerp_pt(sl, st, 0.42), lerp_pt(wl, wt, 0.42));
            add(a_sl, a_wl, armp(m1), covert, ventral, 0.3);
            add(a_sl, armp(m1), armp(m0), covert, ventral, 0.3);
        } else {
            add(a_st, a_wl, a_wt, mix(dorsal, 0x000000, 0.12), ventral, 0.6);
        }
        let fingers = sp.fingers as usize;
        if fingers == 0 {
            // A pointed falcon hand, its primaries overlapping to the tip.
            let (h_tip, h_tr) = (handp(tip), handp(trail));
            if near {
                let steps = 4usize;
                for k in 0..steps {
                    let (u0, u1) = (k as f32 / steps as f32, (k + 1) as f32 / steps as f32);
                    let edge = |u: f32| lerp_pt(lerp_pt(wl, tip, u), lerp_pt(wt, tip, u), 0.5);
                    let (p, q) = (handp(lerp_pt(wl, tip, u1)), handp(edge(u0)));
                    add(
                        a_wl,
                        p,
                        q,
                        mix(tipc, 0x000000, 0.08 * (k % 2) as f32),
                        tipv,
                        0.8,
                    );
                    // (The last primary ends in the tip: its outer edge and
                    // its trailing edge meet there, and it is one triangle.)
                    if k + 1 < steps {
                        add(
                            q,
                            p,
                            handp(edge(u1)),
                            mix(tipc, 0x000000, 0.12 * (k % 2) as f32),
                            tipv,
                            0.85,
                        );
                    }
                    add(a_wt, q, handp(edge(u1)), tipc, tipv, 0.9);
                }
                add(a_wt, handp(edge_pt(wt, tip)), h_tr, tipc, tipv, 0.9);
                add(a_wt, h_tip, h_tr, tipc, tipv, 0.9);
            } else {
                add(a_wl, h_tip, a_wt, tipc, tipv, 0.8);
                add(a_wt, h_tip, h_tr, tipc, tipv, 0.9);
            }
        } else {
            // A broad hand ending in slotted primaries that fan with lift.
            let h_tr = handp(trail);
            let base_l = lerp_pt(wl, tip, 0.45);
            let hb = handp(base_l);
            add(a_wl, hb, a_wt, dorsal, ventral, 0.7);
            add(a_wt, hb, h_tr, mix(dorsal, 0x000000, 0.1), ventral, 0.8);
            let fan = (0.05 + 0.11 * (cl / 1.6)) * (1.0 - hand_t);
            for f in 0..fingers {
                let u = f as f32 / (fingers.max(2) - 1) as f32;
                let ang = (u - 0.35) * fan * fingers as f32;
                let len = (1.0 - base_l.0) * half * (0.75 + 0.25 * (1.0 - (u - 0.4).abs() * 1.5));
                let root = lerp_pt(base_l, h_trail_pt(trail, base_l), u * 0.8);
                let root_l = lat(root);
                let dirx = ang.cos();
                let dirz = -ang.sin() - 0.12;
                let tipf = (
                    root.0 + len * dirx / half,
                    root.1 + len * dirz * (1.0 - hand_t),
                );
                let w = chord * 0.16 * (1.0 - hand_t * 0.5);
                let r0 = handp((root_l / half, root.1 + w * 0.5));
                let r1 = handp((root_l / half, root.1 - w * 0.5));
                let tp = handp(tipf);
                add(r0, tp, r1, tipc, tipv, 1.0);
            }
        }
    }
    // Body: a four-sided spindle from beak to tail root.
    let body_len = span * 0.42 * if sp.fingers > 0 { 1.0 } else { 0.95 };
    let r = span * 0.065;
    let head_r = sp.head * span * 0.9;
    let stations = [
        (body_len * 0.5, 0.0, 0.0),
        (body_len * 0.36, head_r, head_r * 0.25),
        (body_len * 0.1, r * 1.05, 0.0),
        (-body_len * 0.15, r * 0.95, -r * 0.1),
        (-body_len * 0.33, r * 0.4, 0.0),
    ];
    // A wide, flattened section: a bird's body from behind is an oval, not
    // a fuselage with a fin.
    let ring = |s: (f32, f32, f32), k: usize| -> Vec3 {
        let ang = (k as f32 + 0.5) * std::f32::consts::TAU / 6.0;
        at(
            &pose,
            ang.cos() * s.1 * 1.25,
            ang.sin() * s.1 * 0.72 + s.2,
            s.0,
        )
    };
    let head_c = if sp.name.contains("EAGLE") {
        sp.accent
    } else {
        mix(sp.dorsal, sp.accent, 0.3)
    };
    for w in stations.windows(2) {
        let (Some(&s0), Some(&s1)) = (w.first(), w.get(1)) else {
            continue;
        };
        for k in 0..6 {
            let (a0, a1) = (ring(s0, k), ring(s0, (k + 1) % 6));
            let (b0, b1) = (ring(s1, k), ring(s1, (k + 1) % 6));
            let top = (0..3).contains(&k);
            let is_head = s0.0 > body_len * 0.3;
            let c = if is_head {
                head_c
            } else if top {
                dorsal
            } else {
                ventral
            };
            bld.add(a0, b0, a1, c, c, 0.0);
            bld.add(a1, b0, b1, c, c, 0.0);
        }
    }
    // Beak.
    let beak = at(&pose, 0.0, -head_r * 0.2, body_len * 0.5 + span * 0.03);
    let b0 = ring(stations[1], 0);
    let b1 = ring(stations[1], 3);
    let b2 = ring(stations[1], 4);
    bld.add(b0, beak, b1, 0x302820, 0x302820, 0.0);
    bld.add(b1, beak, b2, 0x302820, 0x302820, 0.0);
    // Tail: a fan of rectrices.
    let tail_len = sp.tail_len * span;
    let spread_ang =
        0.22 + 0.55 * bird.brake + 0.15 * (1.0 - bird.tele.airspeed / 25.0).clamp(0.0, 1.0)
            - 0.08 * t;
    let root = (-body_len * 0.3, 0.0);
    let mut prev: Option<Vec3> = None;
    let root_w = at(&pose, 0.0, 0.0, root.0);
    for k in -2i32..=2 {
        let u = k as f32 / 2.0;
        let ang = u * spread_ang;
        let lf = match sp.tail {
            Tail::Square => 1.0 / ang.cos().max(0.5),
            Tail::Wedge => 1.0 - 0.14 * u.abs() * 2.0,
            Tail::Fork => 0.72 + 0.28 * u.abs() * 1.4,
            Tail::Round => 1.0 - 0.1 * u * u * 4.0,
        };
        let p = at(
            &pose,
            ang.sin() * tail_len * lf + u * span * 0.06,
            0.0,
            root.0 - ang.cos() * tail_len * lf,
        );
        if let Some(q) = prev {
            bld.add(root_w, q, p, mix(dorsal, sp.accent, 0.15), ventral, 0.5);
        }
        prev = Some(p);
    }
    // Feet, forward and open when the talons are out (or carrying).
    let feet = if carrying { 0.6 } else { bird.talons };
    if feet > 0.05 {
        for side in [-1.0f32, 1.0] {
            let hip = at(&pose, side * r * 0.5, -r * 0.6, 0.0);
            let toe = at(
                &pose,
                side * r * 0.7,
                -r * (0.6 + 2.2 * feet),
                body_len * 0.25 * feet,
            );
            let toe2 = at(
                &pose,
                side * r * 1.3,
                -r * (0.6 + 2.0 * feet),
                body_len * 0.18 * feet,
            );
            bld.add(hip, toe, toe2, 0xD8B040, 0xD8B040, 0.0);
        }
    }
    if carrying {
        let a = at(&pose, -r * 0.3, -r * 3.0, body_len * 0.3);
        let b = at(&pose, r * 0.3, -r * 3.0, -body_len * 0.35);
        let c = at(&pose, 0.0, -r * 4.2, 0.0);
        bld.add(a, b, c, 0xB8C4CC, 0x8A9AA8, 0.2);
    }
    bld.flush(shot, halo.filter(|_| px < 150.0));
    if mark != 0 && px < 60.0 {
        // A faint faction thread under the bird, readable when small.
        let under = pos - up * (span * 0.25);
        shot.line(
            under - right * (span * 0.2),
            under + right * (span * 0.2),
            mark,
            true,
        );
    }
}

/// The midpoint of a trailing edge segment toward the wingtip.
fn edge_pt(trail_root: Pt, tip: Pt) -> Pt {
    lerp_pt(trail_root, tip, 0.5)
}

/// The M of a distant bird: shoulder, raised wrist, swept tip, and a tail.
#[allow(clippy::too_many_arguments)]
fn m_lines(
    pos: Vec3,
    fwd: Vec3,
    up: Vec3,
    right: Vec3,
    h: f32,
    span: f32,
    beat: f32,
    tuck: f32,
    tail: f32,
) -> [(Vec3, Vec3); 5] {
    let wrist_y = h * (0.12 + 0.5 * beat);
    let tip_y = h * (0.05 + 0.9 * beat);
    let l_w = pos - right * (h * 0.5) + up * wrist_y;
    let r_w = pos + right * (h * 0.5) + up * wrist_y;
    let l_t = pos - right * h - fwd * (span * 0.12 * (1.0 + tuck)) + up * tip_y;
    let r_t = pos + right * h - fwd * (span * 0.12 * (1.0 + tuck)) + up * tip_y;
    [
        (pos, l_w),
        (l_w, l_t),
        (pos, r_w),
        (r_w, r_t),
        (pos + fwd * (span * 0.2), pos - fwd * (span * (0.2 + tail))),
    ]
}

/// A one-pixel outline for a segment: the same line drawn in the four
/// directions around it, in the outline colour.
fn halo_line(shot: &mut Shot, eye: &Eye, a: Vec3, b: Vec3, color: u32) {
    let (_, _, z) = eye.cam_space((a + b) * 0.5);
    if z < 0.3 {
        return;
    }
    let u = eye.up * (z / eye.focal);
    shot.line(a + u, b + u, color, false);
}

/// How to outline a bird against what is behind it: seen against the
/// bright sky a dark rim, against the land a light one, tinted by its
/// faction; an unmarked bird, or one that fills the frame, gets none.
fn rim_for(eye: &Eye, pos: Vec3, ink: u32, mark: u32, px: f32) -> Option<u32> {
    if px > 130.0 || mark == 0 {
        return None;
    }
    let against_sky = (pos - eye.pos).normalize_or_zero().y > -0.02;
    let (r, g, b) = rgb(ink);
    let il = 0.3 * r + 0.59 * g + 0.11 * b;
    let bright = !against_sky || il > 140.0;
    let base = if bright { 0xF0E6CC } else { 0x20242C };
    Some(mix(base, mark, 0.35))
}

fn h_trail_pt(trail: Pt, base: Pt) -> Pt {
    lerp_pt(base, trail, 0.9)
}

/// A loose item in the air (fish, carrion): two lit triangles.
pub fn draw_item(shot: &mut Shot, light: &Light, pos: Vec3, vel: Vec3, fish: bool) {
    let d = if vel.length() > 0.5 {
        vel.normalize_or_zero()
    } else {
        vec3(1.0, 0.0, 0.0)
    };
    let side = d.cross(vec3(0.0, 1.0, 0.0)).normalize_or_zero();
    let len = if fish { 0.35 } else { 0.3 };
    let base = if fish { 0xC0CCD4 } else { 0x7A2A20 };
    let c = rgb(base);
    let k = 0.6 + 0.6 * light.sun.y.max(0.0);
    let col = (c.0 * k, c.1 * k, c.2 * k);
    let a = pos + d * len;
    let b = pos - d * len + side * 0.08;
    let cc = pos - d * len - side * 0.08;
    let up = pos + vec3(0.0, 0.09, 0.0);
    shot.tri([a, b, up], [col, col, col]);
    shot.tri([a, up, cc], [col, col, col]);
    shot.dots.push([pos.x, pos.y, pos.z, 0.25]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Cam;
    use crate::species::ALL;
    use seed::Rng;

    /// A bird drawn near, in any pose its flight gives it (wings spread or
    /// tucked, at any point of a beat, braking, talons out), has no
    /// triangle without area and no two faces fighting for depth: every
    /// species, over the same 40 random poses.
    #[test]
    fn a_bird_in_any_pose_draws_no_fighting_faces() -> Result<(), String> {
        use mesh::check::{self, Tally};
        let light = Light {
            sun: vec3(0.3, 0.8, 0.2).normalize(),
            sun_color: (1.0, 0.95, 0.9),
            ambient: (0.3, 0.32, 0.36),
            haze: (0.6, 0.65, 0.7),
            zenith: 0x4060a0,
            horizon: 0xa0b0c0,
            day: 1.0,
        };
        let mut rng = Rng::new(17);
        let mut made = Vec::new();
        for sp in ALL {
            let mut tally = Tally::NONE;
            for pose in 0..40 {
                let mut bird =
                    Bird::new(sp, vec3(0.0, 100.0, 0.0), rng.range(-3.0, 3.0), sp.v_best);
                bird.tuck = rng.unit();
                bird.flap = rng.unit();
                bird.flap_phase = rng.range(0.0, std::f32::consts::TAU);
                bird.brake = rng.unit();
                bird.talons = rng.unit();
                let at = vec3(rng.bipolar() * 4.0, 101.0, 6.0);
                let cam = Cam::from_axes(at, bird.pos - at, Vec3::Y, 60.0);
                let eye = Eye::new(&cam, 1280, 720);
                let mut shot = Shot::default();
                draw_bird(&mut shot, &eye, &light, &bird, bird.pos, 0, false);
                let tris: Vec<mesh::Tri> = shot
                    .tris
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| {
                        let p = t.map(|v| Vec3::from_array(v.pos));
                        let n = mesh::normal(&p);
                        p.map(|p| mesh::Corner { p, n })
                    })
                    .collect();
                assert!(!tris.is_empty(), "{} pose {pose}: nothing drawn", sp.name);
                let faults = check::surface(&tris);
                tally = tally.and(Tally::of(&faults));
            }
            made.push((sp.name.to_string(), tally));
        }
        check::known(&made, &[])
    }
}
