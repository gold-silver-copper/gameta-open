//! The camera: straight down at the player, led toward the cursor by a
//! share of the cursor's offset from the picture's middle, eased so a fast
//! flick of the mouse swings it rather than jumps it, at a whole multiple
//! of the world's 32 pixels a metre (the renderer enlarges the world image
//! by a whole number); the wheel steps it closer and further. It never
//! shakes: a shot, a hit or a blast shows in the world and is heard. Held
//! `steady` (the profile's reduced motion) it does not lead either: it
//! stays on the player.

use glam::{Vec2, vec2};

use gunfight_draw::View;
use gunfight_sim::STEP_S;

/// The world image's own density (pixels a metre).
const WORLD_PX_PER_M: f32 = 32.0;
/// The density the game plays at, in logical pixels a metre (a 0.49 m body
/// about 20 of them): the nearest whole enlargement to it at the window's
/// scale factor.
const PLAY_PX_PER_M: f32 = 40.0;
/// The furthest-in enlargement.
const MOST: u32 = 6;
/// Keep the edge's scouting range in metres at every zoom.
const EDGE_LEAD: f32 = 0.9;
/// How fast the lead catches up with the cursor (1/s): about 0.15 s to go
/// most of the way.
const LEAD_RATE: f32 = 10.0;

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    /// How many times the world image is enlarged.
    enlarge: u32,
    /// How far the view leads the body (m), eased.
    lead: Vec2,
    /// No lead: the view moves only as the player does.
    pub steady: bool,
}

impl Camera {
    /// At play density for a window of `scale_factor` (physical pixels a
    /// logical one).
    pub fn new(scale_factor: f64, steady: bool) -> Self {
        let enlarge = (PLAY_PX_PER_M * scale_factor as f32 / WORLD_PX_PER_M).round();
        let enlarge = (enlarge as u32).clamp(1, MOST);
        Self {
            enlarge,
            lead: Vec2::ZERO,
            steady,
        }
    }

    /// `notches` of the wheel (up is closer), a step each.
    pub fn zoom(&mut self, notches: f32) {
        let step = notches.round() as i64;
        self.enlarge = (i64::from(self.enlarge) + step).clamp(1, i64::from(MOST)) as u32;
    }

    fn pixels_per_m(&self) -> f32 {
        WORLD_PX_PER_M * self.enlarge as f32
    }

    /// A step on: the lead eased toward `cursor`'s offset on the map (none:
    /// back to the body).
    pub fn step(&mut self, cursor: Option<Vec2>, size: [u32; 2]) {
        if self.steady {
            self.lead = Vec2::ZERO;
            return;
        }
        let want = cursor.map_or(Vec2::ZERO, |c| {
            let [w, h] = size;
            let half = vec2(w as f32, h as f32) * 0.5;
            let offset = (c - half).clamp(-half, half);
            let edge = (offset.abs() / half.max(Vec2::ONE)).max_element();
            // Light touch near the sights, accelerating toward any edge.
            let fine = 0.45 / self.pixels_per_m();
            let far = EDGE_LEAD / WORLD_PX_PER_M;
            vec2(offset.x, -offset.y) * (fine + (far - fine) * edge * edge)
        });
        self.lead += (want - self.lead) * (1.0 - (-LEAD_RATE * STEP_S).exp());
    }

    /// The view at `body`, its lead eased: what is drawn, and what the
    /// player's aim reads the map through.
    pub fn view(&self, body: Vec2) -> View {
        View {
            centre: body + self.lead,
            pixels_per_m: self.pixels_per_m(),
        }
    }

    /// What the camera shows now, at the wheel's zoom: its middle and half
    /// its size (m), for a picture of `size` (what the hostiles may fire
    /// from: the picture itself).
    pub fn shown(&self, body: Vec2, [w, h]: [u32; 2]) -> gunfight_sim::bots::Shown {
        let ppm = self.pixels_per_m();
        gunfight_sim::bots::Shown {
            centre: body + self.lead,
            half: vec2(w as f32, h as f32) / (2.0 * ppm),
        }
    }
}

/// The picture's pixel over map point `point` in `view` (`on_map`'s
/// inverse).
pub fn on_picture(view: &View, point: Vec2, [width, height]: [u32; 2]) -> Vec2 {
    let off = (point - view.centre) * view.pixels_per_m;
    vec2(width as f32, height as f32) / 2.0 + vec2(off.x, -off.y)
}

/// The point of the map under `pixel` (from the picture's top left) in
/// `view`, for a picture of `size`.
pub fn on_map(view: &View, pixel: Vec2, [width, height]: [u32; 2]) -> Vec2 {
    let off = pixel - vec2(width as f32, height as f32) / 2.0;
    view.centre + vec2(off.x, -off.y) / view.pixels_per_m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_pan_reaches_beyond_the_zoomed_picture_and_returns() {
        let mut camera = Camera::new(1.0, false);
        camera.zoom(MOST as f32);
        let body = Vec2::ZERO;
        let size = [1280, 720];
        for _ in 0..120 {
            camera.step(Some(vec2(1280., 360.)), size);
        }
        let shown = camera.shown(body, size);
        assert!(shown.centre.x > 4.0 * shown.half.x);
        assert_eq!(shown.centre, camera.view(body).centre);
        for _ in 0..120 {
            camera.step(Some(vec2(640., 360.)), size);
        }
        assert!(camera.view(body).centre.length() < 0.01);
    }

    #[test]
    fn a_steady_camera_stays_on_the_body_and_a_free_one_leads() {
        let (body, size) = (vec2(3.0, -2.0), [1280, 720]);
        let corner = Some(vec2(1200.0, 80.0));
        let (mut free, mut steady) = (Camera::new(1.0, false), Camera::new(1.0, true));
        for _ in 0..60 {
            free.step(corner, size);
            steady.step(corner, size);
        }
        assert_eq!(steady.view(body).centre, body);
        assert!(free.view(body).centre.distance(body) > 1.0);
        // Set steady mid-run, the lead is let go at the next step.
        free.steady = true;
        free.step(corner, size);
        assert_eq!(free.shown(body, size).centre, body);
    }
}
