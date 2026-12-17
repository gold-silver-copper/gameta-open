//! Cosmetic only. Simulate the bow of the line, not forty little bodies:
//! one damped transverse mode, pinned at both ends even across a hitch.
use crate::{body::metres, chunkpass::Sight, game::Run, hook::Hook};
use glam::{Vec2, Vec3};
use gpu::{Color, Paint, rgb};
use std::f32::consts::TAU;

/// Project the fall of the throw indicated by the zoom ring. It starts
/// on the view axis, so gravity changes only the vertical screen position.
pub fn drop_on_screen(s: &Sight, distance: f32, height: f32) -> Option<f32> {
    use crate::hook::{SPEED, arc};
    let at = s.eye + metres(arc(Vec3::ZERO, s.fwd * SPEED, distance / SPEED));
    let (uv, _) = s.screen(at)?;
    Some(-uv.y * 0.5 * height)
}

#[derive(Default)]
pub struct Tether {
    last: f32,
    bow: Vec3,
    drift: Vec3,
    spin: f32,
    contact: Option<(Vec3, f32)>,
}

impl Tether {
    fn advance(&mut self, now: f32, hook: Hook, span: Vec3, velocity: Vec3) {
        let dt = (now - self.last).clamp(0.0, 0.1);
        self.last = now;
        let axis = span.normalize_or_zero();
        let cross = |v: Vec3| v - axis * axis.dot(v);
        let (target, spring, drag) = match hook {
            Hook::Stowed => {
                *self = Self::default();
                return;
            }
            Hook::Flying { t, .. } => {
                if self.contact.take().is_some() || t <= dt {
                    self.bow = Vec3::ZERO;
                    self.drift = Vec3::ZERO;
                }
                self.spin = t * 5.0;
                // Paying out: the line trails the moving hand.
                let sag = Vec3::NEG_Y * (span.length() * 0.028);
                (
                    cross(sag - velocity * 0.045).clamp_length_max(6.0),
                    170.0,
                    18.0,
                )
            }
            Hook::Bitten { anchor, .. } => {
                if self.contact.map(|(a, _)| a) != Some(anchor) {
                    self.contact = Some((anchor, now));
                }
                // Snap taut, overshoot and ring down.
                (Vec3::ZERO, 810.0, 21.0)
            }
        };
        let steps = (dt * 120.0).ceil().max(1.0) as u32;
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.drift += ((target - self.bow) * spring - self.drift * drag) * h;
            self.bow += self.drift * h;
        }
        self.bow = cross(self.bow).clamp_length_max((span.length() * 0.08).min(6.0));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        p: &mut Paint,
        run: &Run,
        s: &Sight,
        (w, h): (f32, f32),
        blend: f32,
        now: f32,
        dye: Color,
    ) {
        let Some(end) = run.hook.claw() else {
            *self = Self::default();
            return;
        };
        let claw = metres(run.claw_prev.map_or(end, |a| a.lerp(end, blend)));
        let hand = s.eye + s.right * 0.32 - s.up * 0.3 + s.fwd * 0.55;
        self.advance(now, run.hook, claw - hand, run.vel());
        let project = |q| {
            s.screen(q)
                .map(|(v, z)| (Vec2::new((1.0 + v.x) * w, (1.0 - v.y) * h) * 0.5, z))
        };
        let focal = 0.5 * w / s.tan;
        let scale = (h / 900.0).clamp(0.8, 2.5);
        let ink = rgb(0x141326);
        let pearl = rgb(0xfff7e8);
        let age = self.contact.map(|(_, start)| (now - start).max(0.0));
        // Spend more joints near the hand. The two plies exchange sides;
        // the light striking the claw runs back down the twist.
        let mut prev = project(hand);
        let mut offset = Vec2::ZERO;
        for k in 1..=40 {
            let u = k as f32 / 40.0;
            let t = u * u;
            let here = project(hand.lerp(claw, t) + self.bow * (4.0 * t * (1.0 - t)));
            if let (Some((a, za)), Some((b, zb))) = (prev, here) {
                let width = (0.034 * focal / za.min(zb)).clamp(1.6 * scale, 7.0 * scale);
                let normal = (b - a).normalize_or_zero().perp();
                let twist = normal * (0.32 * width * (u * TAU * 6.0 - self.spin).sin());
                let flash = age.is_some_and(|sec| (1.0 - u - sec * 3.0).abs() < 0.075);
                p.line(
                    a.into(),
                    b.into(),
                    width + 1.7 * scale,
                    ink.with_alpha(0.82),
                );
                p.line((a + offset).into(), (b + twist).into(), width * 0.76, dye);
                p.line(
                    (a - offset).into(),
                    (b - twist).into(),
                    if flash {
                        width * 1.45
                    } else {
                        (width * 0.45).max(1.0)
                    },
                    pearl,
                );
                offset = twist;
            }
            prev = here;
        }
        let Some((hub, z)) = project(claw) else {
            return;
        };
        let r = (0.38 * focal / z).clamp(9.0 * scale, 54.0 * scale);
        if age.is_none() {
            // A lit core in flight; on contact it opens into three arcs.
            p.disc(hub.into(), 5.5 * scale, ink);
            p.disc(hub.into(), 4.0 * scale, pearl);
        }
        // The white ferrule stays at the bite after the sparks die out.
        // Open arcs leave the contact itself visible against either palette.
        if age.is_some() {
            let rim = r + 5.0 * scale;
            for i in 0..3 {
                let a = self.spin + i as f32 * TAU / 3.0;
                p.arc(
                    hub.into(),
                    rim - 2.0 * scale,
                    rim + 2.0 * scale,
                    a,
                    a + 1.3,
                    ink,
                );
                p.arc(hub.into(), rim - scale, rim + scale, a, a + 1.3, pearl);
            }
        }
        if let Some(sec) = age.filter(|&t| t < 0.36) {
            let life = sec / 0.36;
            let heat = rgb(0xffb847);
            p.disc(
                hub.into(),
                r * (1.1 + life),
                heat.with_alpha(0.42 * (1.0 - life).powi(5)),
            );
            for k in 0..14 {
                let ray = Vec2::from_angle(self.spin + k as f32 * 2.4);
                let reach = 2.0 + (k * 7 % 11) as f32 * 0.32;
                let at = |t: f32| hub + r * (ray * (0.55 + reach * t) + Vec2::Y * (1.8 * t * t));
                let tip = at(life);
                p.line(
                    at((life - 0.15).max(0.0)).into(),
                    tip.into(),
                    1.7 * scale,
                    heat.with_alpha(1.0 - life),
                );
                p.disc(tip.into(), 1.4 * scale * (1.0 - life), pearl);
            }
        }
        // Three swept arms unfold into fans of three hooked teeth each.
        // Keep the last flight bearing rather than windmilling in the rock.
        let open = age.map_or(0.0, |t| 1.0 - (-17.0 * t).exp() * (37.0 * t).cos());
        let gauge = (r * 0.14).max(1.25 * scale);
        for i in 0..3 {
            let out = Vec2::from_angle(self.spin + i as f32 * TAU / 3.0 + 0.38 * open);
            let side = out.perp();
            let wrist = hub + r * (out * (0.36 + 0.37 * open) - side * 0.19);
            p.line(hub.into(), wrist.into(), gauge * 2.4, ink);
            p.line(hub.into(), wrist.into(), gauge * 1.35, dye);
            for tooth in -1..=1 {
                if tooth != 0 && r < 12.0 * scale {
                    continue;
                }
                let d = tooth as f32;
                let elbow = wrist
                    + r * (out * (0.24 - 0.09 * d.abs())
                        + side * (0.19 + d * (0.11 + 0.12 * open)));
                let tip = elbow + r * (side * 0.16 - out * 0.12);
                let path = [wrist.into(), elbow.into(), tip.into()];
                p.polyline(&path, gauge * 1.45, ink);
                p.polyline(&path, gauge * 0.78, if tooth == 0 { pearl } else { dye });
            }
            p.disc(wrist.into(), gauge * 0.65, pearl);
        }
        p.disc(hub.into(), r * 0.30, ink);
        p.disc(hub.into(), r * 0.21, dye);
        p.disc(hub.into(), r * 0.11, pearl);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_mark_follows_the_flying_claw_at_each_pitch() {
        use crate::hook::{LIFE, SPEED};
        for pitch in [-1.0_f32, 0., 0.7, 1.15] {
            let (sin, cos) = pitch.sin_cos();
            let s = Sight {
                eye: Vec3::new(5., -12., 9.),
                fwd: Vec3::new(0., sin, -cos),
                up: Vec3::new(0., cos, sin),
                right: Vec3::X,
                tan: 0.36,
                aspect: 16. / 9.,
                sun: Vec3::Y,
            };
            let mut last = 0.;
            for t in [0.2, 0.8, 1.4, LIFE] {
                let claw = Hook::Flying {
                    from: crate::body::units(s.eye),
                    vel: s.fwd * SPEED,
                    t,
                }
                .claw()
                .unwrap();
                let (uv, _) = s.screen(metres(claw)).unwrap();
                let drop = drop_on_screen(&s, t * SPEED, 720.).unwrap();
                assert!(drop > last && (drop + uv.y * 360.).abs() < 0.01);
                last = drop;
            }
        }
    }

    #[test]
    fn bow_stays_transverse_and_bounded_then_rings_down() {
        let mut rope = Tether::default();
        for (k, length) in [0.0, 0.001, 3.0, 275.0].into_iter().enumerate() {
            let span = Vec3::X * length;
            let t = k as f32 * 0.5;
            rope.advance(
                t,
                Hook::Flying {
                    from: Vec3::ZERO,
                    vel: Vec3::X,
                    t,
                },
                span,
                Vec3::splat(90.0),
            );
            assert!(rope.bow.length() <= length * 0.081 && rope.bow.x.abs() < 1e-5);
        }
        assert!(rope.bow.y < 0.0);
        let anchor = Vec3::X * 275.0;
        let mut overshot = false;
        for i in 0..120 {
            rope.advance(
                2.0 + i as f32 / 60.0,
                Hook::Bitten {
                    anchor,
                    length: None,
                },
                anchor,
                Vec3::ZERO,
            );
            overshot |= rope.bow.y > 0.0;
        }
        assert!(overshot && rope.bow.length() < 0.001);
        assert!(
            rope.contact
                .is_some_and(|(_, start)| rope.last - start > 1.0)
        );
        rope.advance(4.0, Hook::Stowed, Vec3::ZERO, Vec3::ZERO);
        assert!(rope.contact.is_none());
    }
}
