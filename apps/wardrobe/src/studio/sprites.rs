//! Keep enough recent pictures for one full walk cycle. Only the contact
//! sheet asks for every view. Changing the light never invalidates a pose.
use super::{Studio, room};
use crate::folk::raster::Model;
use crate::folk::{Character, Pose, SpriteSurface, ViewDir, palette};
use glam::{Mat3, Vec3};
use gpu::Rect;
use std::sync::Arc;

pub(super) struct Cached {
    who: Character,
    model: Model,
    pose: Pose,
    frame: u8,
    view: Option<ViewDir>,
    sprite: Arc<SpriteSurface>,
}

impl Studio {
    pub fn model(&self) -> Model {
        match self.style {
            super::Style::Anime | super::Style::Manga => Model::Anime,
            super::Style::Classic => Model::Classic,
        }
    }

    pub(super) fn picture(&self, view: Option<ViewDir>) -> Arc<SpriteSurface> {
        let pose = self.pose();
        // Only carried flames animate independently, with a four-tick cycle.
        let frame = if self.carried().is_some() {
            (self.time * 8.0).rem_euclid(4.0) as u8
        } else {
            0
        };
        let mut recent = self.cached.take();
        let model = self.model();
        recent.retain(|entry| entry.who == self.who && entry.model == model);
        if let Some(i) = recent
            .iter()
            .position(|entry| entry.view == view && entry.pose == pose && entry.frame == frame)
            && let Some(hit) = recent.remove(i)
        {
            let sprite = Arc::clone(&hit.sprite);
            recent.push_front(hit);
            self.cached.set(recent);
            return sprite;
        }
        recent.truncate(3);
        let draw = |dir| model.render(&self.who, dir, pose, frame);
        let sprite = Arc::new(match view {
            Some(dir) => draw(dir),
            None => sheet(draw),
        });
        recent.push_front(Cached {
            who: self.who.clone(),
            model,
            pose,
            frame,
            view,
            sprite: Arc::clone(&sprite),
        });
        self.cached.set(recent);
        sprite
    }

    /// The UI and renderer use the same pixel edges, including at a
    /// fractional scale when the sheet is larger than the window.
    pub fn sheet_layout(&self, [w, h]: [u32; 2], panel: f32) -> (Arc<SpriteSurface>, Rect) {
        let sheet = self.picture(None);
        let open = (w as f32 - panel).max(1.0);
        let scale = (open / sheet.width as f32).min((h as f32 * 0.88) / sheet.height as f32);
        let scale = if scale >= 1.0 { scale.floor() } else { scale };
        let wide = (sheet.width as f32 * scale).round();
        let high = (sheet.height as f32 * scale).round();
        let rect = Rect::new(
            panel + ((open - wide) * 0.5).floor(),
            ((h as f32 - high) * 0.5).floor(),
            wide,
            high,
        );
        (sheet, rect)
    }
}

/// Normals belong to the chosen projection, not the continuously moving
/// camera. The character faces +Z and their right hand is on -X.
pub(super) fn basis(dir: ViewDir) -> Mat3 {
    let (s, c) = f32::from(dir.degrees()).to_radians().sin_cos();
    let (rise, radius) = dir.elevation().radians().sin_cos();
    let right = Vec3::new(c, 0.0, s);
    let out = Vec3::new(-s * radius, rise, c * radius);
    Mat3::from_cols(right, out.cross(right), out)
}

fn sheet(draw: impl Fn(ViewDir) -> SpriteSurface) -> SpriteSurface {
    let tiles = ViewDir::views()
        .map(|dir| {
            let sprite = draw(dir);
            let [_, top, _, bottom] = sprite.bounds().unwrap_or_default();
            (dir, sprite, top, bottom - top)
        })
        .collect::<Vec<_>>();
    let cell = tiles
        .iter()
        .map(|(_, _, _, h)| *h)
        .max()
        .unwrap_or_default()
        .max(crate::folk::SPRITE_SIZE[1])
        + 6;
    let width = crate::folk::SPRITE_SIZE[0] * 8;
    let height = cell * 5;
    let mut atlas = SpriteSurface {
        width,
        height,
        albedo: vec![[0; 4]; (width * height) as usize],
        normal: vec![[0; 4]; (width * height) as usize],
    };
    for (i, (dir, sprite, top, h)) in tiles.into_iter().enumerate() {
        let x0 = i as u32 % 8 * sprite.width;
        // Keep the projection centre fixed instead of recentering on
        // moving hands, feet or flames. Shift only to prevent clipping.
        let inset = (top + cell / 2)
            .saturating_sub(sprite.height / 2)
            .clamp(3, cell - h - 3);
        let y0 = i as u32 / 8 * cell + inset;
        let axes = basis(dir);
        for y in 0..h {
            for x in 0..sprite.width {
                let Some((a, [nx, ny, nz, glow])) = sprite.texel(x, top + y) else {
                    continue;
                };
                let k = ((y0 + y) * width + x0 + x) as usize;
                let world = axes * Vec3::from(palette::unpack_normal([nx, ny, nz]));
                let [r, g, b] = palette::pack_normal(world.to_array());
                if let Some(dst) = atlas.albedo.get_mut(k) {
                    *dst = a;
                }
                if let Some(dst) = atlas.normal.get_mut(k) {
                    *dst = [r, g, b, glow];
                }
            }
        }
    }
    atlas
}

pub(super) fn placement([w, h]: [u32; 2], rect: Rect) -> super::Place {
    let x = |v| 2.0 * v / w.max(1) as f32 - 1.0;
    let y = |v| 1.0 - 2.0 * v / h.max(1) as f32;
    super::Place::Screen {
        rect: [x(rect.x), y(rect.bottom()), x(rect.right()), y(rect.y)],
        right: Vec3::X,
        up: Vec3::Y,
        out: Vec3::Z,
        lit_at: room::PLINTH + Vec3::Y,
    }
}
