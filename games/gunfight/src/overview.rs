//! `gunfight --map FILE [--seed N] [--theme NAME]`: the whole map from
//! above as a picture, no GPU: each column's top voxel in its tone, the
//! doors' leaves as they hang, only the player marked. The
//! layout at a glance, for looking at what the generator made.

use std::path::Path;

use glam::{IVec2, Vec2};
use gunfight_sim::{World, map::layout::Bounds};

/// The picture's density (pixels a metre).
const PX_PER_M: f32 = 12.0;

struct Canvas {
    size: IVec2,
    origin: Vec2,
    rgba: Vec<u8>,
}

impl Canvas {
    fn pixel(&mut self, p: IVec2, colour: [u8; 3]) {
        if p.x >= 0 && p.y >= 0 && p.x < self.size.x && p.y < self.size.y {
            let i = (p.y * self.size.x + p.x) as usize * 4;
            if let Some(slot) = self.rgba.get_mut(i..i + 3) {
                slot.copy_from_slice(&colour);
            }
        }
    }

    fn at(&self, m: Vec2) -> IVec2 {
        let d = (m - self.origin) * PX_PER_M;
        IVec2::new(d.x as i32, self.size.y - 1 - d.y as i32)
    }

    fn dot(&mut self, m: Vec2, radius: i32, colour: [u8; 3]) {
        let c = self.at(m);
        for y in -radius..=radius {
            for x in -radius..=radius {
                if x * x + y * y <= radius * radius {
                    self.pixel(c + IVec2::new(x, y), colour);
                }
            }
        }
    }

    fn line(&mut self, a: Vec2, b: Vec2, colour: [u8; 3]) {
        let steps = (a.distance(b) * PX_PER_M).ceil().max(1.0) as i32;
        for i in 0..=steps {
            let p = self.at(a.lerp(b, i as f32 / steps as f32));
            self.pixel(p, colour);
        }
    }
}

/// `world`'s map written to `path` as a PNG.
pub fn write(world: &World, search: Option<Bounds>, path: &Path) -> Result<(), String> {
    let still = world
        .physics
        .object(gunfight_sim::Owner::Still)
        .ok_or("no still matter")?;
    let (lo, hi) = still.bounds().ok_or("no matter")?;
    let origin = Vec2::new(lo.x as f32, lo.y as f32) * gunfight_sim::map::VOXEL_M;
    let size =
        ((hi - lo).truncate().as_vec2() * gunfight_sim::map::VOXEL_M * PX_PER_M).as_ivec2() + 1;
    let mut canvas = Canvas {
        size,
        origin,
        rgba: vec![255; (size.x * size.y) as usize * 4],
    };
    let materials = world.physics.materials();
    for py in 0..size.y {
        for px in 0..size.x {
            let m = origin + (Vec2::new(px as f32, (size.y - 1 - py) as f32) + 0.5) / PX_PER_M;
            let v = (m / gunfight_sim::map::VOXEL_M).floor().as_ivec2();
            let Some((z, voxel)) = still.column(v.x, v.y).last() else {
                continue;
            };
            let colour = world
                .content
                .material(materials, voxel.material)
                .and_then(|g| g.look.tones.get(usize::from(voxel.tone)).copied())
                .unwrap_or([255, 0, 255]);
            // The higher it stands, the lighter: walls read at a glance.
            let lift = (z as f32 * gunfight_sim::map::VOXEL_M * 22.0).clamp(0.0, 60.0);
            let colour = colour.map(|c| (f32::from(c) + lift).min(255.0) as u8);
            // A gold wash over the entire recovery site. Keep the walls,
            // furniture and their contrast legible under the tint.
            let colour = if search.is_some_and(|area| area.contains(m)) {
                let [r, g, b] = colour.map(|v| (f32::from(v) * 0.7) as u8);
                [r + 74, g + 60, b + 19]
            } else {
                colour
            };
            canvas.pixel(IVec2::new(px, py), colour);
        }
    }
    for door in &world.doors {
        canvas.line(
            door.hinge,
            door.hinge + door.shut * door.length,
            [120, 70, 30],
        );
    }
    if let Some(person) = world.me() {
        let at = person.at.truncate();
        canvas.dot(at, 5, [255, 255, 255]);
        canvas.dot(at, 4, [40, 200, 255]);
    }
    let [w, h] = [size.x as u32, size.y as u32];
    gunfight_draw::write_png(path, [w, h], &canvas.rgba).map_err(|e| e.to_string())
}
