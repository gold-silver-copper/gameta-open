//! Which cells of the surface mesh can show: the layers that draw the
//! mesh (`surface`, `s2`) draw only those, not the whole world.
//!
//! - On the globe (the orbit camera or a local one), the part of the sphere
//!   the eye can see is a cap round the point under it, out to the horizon.
//! - On a map, the screen's window: the points under a grid of pixels.
//! - Mid-morph, or a map whose edge shows, every cell.
//!
//! The mesh's cells are `nx` x `ny` in its own aspect frame
//! ([`ProjView::mesh_rot`]): cell (x, y) spans longitudes `-180 + x * 360 /
//! nx` on and latitudes `-90 + y * 180 / ny` on. A range goes to the GPU in
//! the projection's uniform ([`super::GeoU`]'s `cells`) and is drawn in
//! one call of `6 * w * h` vertices, row by row, as `surface()` in
//! geo.wgsl reads them (columns wrap past the last).

use super::proj::{ProjView, Projection, geo_dir, geo_latlon};
use glam::DVec3;

/// A range of mesh cells: `w` columns from `x0` (wrapping), `h` rows from
/// `y0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cells {
    pub x0: u32,
    pub w: u32,
    pub y0: u32,
    pub h: u32,
}

/// Cells added round a range on every side (the mesh's cells are flat
/// between their corners, and a layer may be lifted a little).
const MARGIN: f64 = 2.0;

impl Cells {
    /// Every cell of an `nx` x `ny` mesh.
    pub fn all((nx, ny): (u32, u32)) -> Cells {
        Cells {
            x0: 0,
            w: nx,
            y0: 0,
            h: ny,
        }
    }

    /// As the uniform carries it.
    pub fn uniform(&self) -> [f32; 4] {
        [self.x0 as f32, self.y0 as f32, self.w as f32, self.h as f32]
    }

    /// How many cells it draws.
    pub fn count(&self) -> u32 {
        self.w * self.h
    }

    /// The cells covering mesh latitudes `lat` and longitudes `lon` (degrees,
    /// `lon.0` may be below -180 or `lon.1` above 180: they wrap; `None` for
    /// every longitude), with [`MARGIN`] round them.
    fn spanning((nx, ny): (u32, u32), lat: (f64, f64), lon: Option<(f64, f64)>) -> Cells {
        let (fx, fy) = (f64::from(nx), f64::from(ny));
        let y0 = (((lat.0 + 90.0) / 180.0 * fy).floor() - MARGIN).clamp(0.0, fy);
        let y1 = (((lat.1 + 90.0) / 180.0 * fy).ceil() + MARGIN).clamp(0.0, fy);
        let (x0, w) = match lon {
            Some((a, b)) => {
                let x0 = ((a + 180.0) / 360.0 * fx).floor() - MARGIN;
                let x1 = ((b + 180.0) / 360.0 * fx).ceil() + MARGIN;
                let w = (x1 - x0).clamp(0.0, fx);
                if w >= fx {
                    (0.0, fx)
                } else {
                    (x0.rem_euclid(fx), w)
                }
            }
            None => (0.0, fx),
        };
        Cells {
            x0: x0 as u32 % nx.max(1),
            w: w as u32,
            y0: y0 as u32,
            h: (y1 - y0) as u32,
        }
    }

    /// The cells of an `nx` x `ny` mesh that can show in `view` drawn into a
    /// `size` frame.
    pub fn visible(view: &ProjView, size: [u32; 2], mesh: (u32, u32)) -> Cells {
        if view.morphing() {
            return Cells::all(mesh);
        }
        let to_mesh = view.mesh_rot().transpose();
        if view.a.proj == Projection::Globe {
            // The eye sees the cap round the point under it, out to where its
            // sight grazes the sphere (the world of the globe is geographic
            // turned by the globe's frame, the Earth's radius 1).
            let eye = view.camera().eye;
            let d = eye.length();
            if d <= 1.0 + 1e-9 {
                return Cells::all(mesh);
            }
            let r = (1.0 / d).acos().to_degrees();
            let g = view.globe_rot() * eye;
            let (lat, lon) = geo_latlon(to_mesh * g);
            if lat.abs() + r >= 89.0 {
                return Cells::spanning(mesh, (lat - r, lat + r), None);
            }
            let dlon = (r.to_radians().sin() / lat.to_radians().cos())
                .clamp(-1.0, 1.0)
                .asin()
                .to_degrees();
            return Cells::spanning(mesh, (lat - r, lat + r), Some((lon - dlon, lon + dlon)));
        }
        // A map: the points under a grid of pixels, each found from its
        // neighbour; any pixel off the map shows its edge (every cell).
        const N: usize = 7;
        let mut seed = None;
        let mut pts = [(0.0f64, 0.0f64); N * N];
        for (k, p) in pts.iter_mut().enumerate() {
            let (i, j) = (k % N, k / N);
            let px = [
                size[0] as f32 * i as f32 / (N - 1) as f32,
                size[1] as f32 * j as f32 / (N - 1) as f32,
            ];
            let found = seed
                .and_then(|s| view.refine(size, px, s))
                .or_else(|| view.pick(size, px));
            let Some(found) = found else {
                return Cells::all(mesh);
            };
            seed = Some(found);
            *p = geo_latlon(to_mesh * DVec3::from_array(geo_dir(found.0, found.1)));
        }
        // Longitudes unwrapped round the middle's; the window between two
        // samples is covered by the largest step between neighbours.
        let mid = pts.get(N * N / 2).map_or(0.0, |p| p.1);
        let unwrap = |lon: f64| mid + ((lon - mid + 540.0).rem_euclid(360.0) - 180.0);
        let (mut lat_lo, mut lat_hi) = (90.0f64, -90.0f64);
        let (mut lon_lo, mut lon_hi) = (f64::MAX, f64::MIN);
        let (mut step_lat, mut step_lon) = (0.0f64, 0.0f64);
        for (k, &(lat, lon)) in pts.iter().enumerate() {
            let lon = unwrap(lon);
            lat_lo = lat_lo.min(lat);
            lat_hi = lat_hi.max(lat);
            lon_lo = lon_lo.min(lon);
            lon_hi = lon_hi.max(lon);
            let right = (k % N + 1 < N).then_some(k + 1);
            for q in [right, Some(k + N)]
                .into_iter()
                .flatten()
                .filter_map(|n| pts.get(n))
            {
                step_lat = step_lat.max((q.0 - lat).abs());
                step_lon = step_lon.max((unwrap(q.1) - lon).abs());
            }
        }
        let lat = (lat_lo - step_lat, lat_hi + step_lat);
        if lon_hi - lon_lo + 2.0 * step_lon >= 180.0 {
            return Cells::spanning(mesh, lat, None);
        }
        Cells::spanning(mesh, lat, Some((lon_lo - step_lon, lon_hi + step_lon)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::proj::{LocalCam, Side};

    const SIZE: [u32; 2] = [1280, 800];
    const MESH: (u32, u32) = (720, 360);

    /// The mesh cell under mesh-frame (lat, lon) degrees.
    fn cell_of(view: &ProjView, lat: f64, lon: f64) -> (u32, u32) {
        let m = view.mesh_rot().transpose() * DVec3::from_array(geo_dir(lat, lon));
        let (la, lo) = geo_latlon(m);
        (
            (((lo + 180.0) / 360.0 * f64::from(MESH.0)) as u32).min(MESH.0 - 1),
            (((la + 90.0) / 180.0 * f64::from(MESH.1)) as u32).min(MESH.1 - 1),
        )
    }

    fn holds(c: &Cells, (x, y): (u32, u32)) -> bool {
        let dx = (x + MESH.0 - c.x0) % MESH.0;
        dx < c.w && (c.y0..c.y0 + c.h).contains(&y)
    }

    /// Every point drawn on screen lies in a cell that is drawn, on the
    /// globe near and far, on every map, across the date line and in a
    /// chase view; and the cells drawn are fewer than all where they can be.
    #[test]
    fn every_cell_that_shows_is_drawn() {
        let mut views = Vec::new();
        for p in Projection::ALL {
            for (lat, lon) in [(32.72, -117.16), (0.0, 179.0), (65.0, 20.0), (-40.0, -60.0)] {
                for zoom in [0.0, 3.0, 7.0] {
                    let mut s = Side::new(p, lat, lon);
                    s.zoom = zoom;
                    views.push(ProjView::new(s));
                }
            }
        }
        let mut chase = ProjView::new(Side::new(Projection::Globe, 32.7, -117.2));
        chase.a.zoom = 9.0;
        chase.b = chase.a;
        chase.set_local(Some(LocalCam::chase(
            32.7, -117.2, 3000.0, 90.0, 170.0, 47.0,
        )));
        chase.local_mix = 1.0;
        views.push(chase);
        let mut fewer = 0;
        for v in &views {
            let c = Cells::visible(v, SIZE, MESH);
            assert!(c.w <= MESH.0 && c.y0 + c.h <= MESH.1, "{c:?}");
            if c.count() < MESH.0 * MESH.1 / 2 {
                fewer += 1;
            }
            for lat in (-89..90).step_by(1) {
                for lon in (-180..180).step_by(1) {
                    let (lat, lon) = (f64::from(lat) + 0.37, f64::from(lon) + 0.61);
                    let Some(px) = v.screen(SIZE, lat, lon, 0.0) else {
                        continue;
                    };
                    if px[0] < 0.0
                        || px[1] < 0.0
                        || px[0] > SIZE[0] as f32
                        || px[1] > SIZE[1] as f32
                    {
                        continue;
                    }
                    assert!(
                        holds(&c, cell_of(v, lat, lon)),
                        "{:?} zoom {}: ({lat}, {lon}) on screen at {px:?} but {c:?}",
                        v.a.proj,
                        v.a.zoom
                    );
                }
            }
        }
        assert!(
            fewer * 2 > views.len(),
            "{fewer} of {} views drew under half",
            views.len()
        );
    }

    /// A chase view near the ground draws a few hundred cells, not the
    /// world's quarter of a million.
    #[test]
    fn a_chase_view_draws_a_few_cells() {
        let mut v = ProjView::new(Side::new(Projection::Globe, 32.7, -117.2));
        v.a.zoom = 9.0;
        v.b = v.a;
        v.set_local(Some(LocalCam::chase(
            32.7, -117.2, 300.0, 90.0, 170.0, 47.0,
        )));
        v.local_mix = 1.0;
        let c = Cells::visible(&v, SIZE, MESH);
        assert!(c.count() < 1000, "{c:?}");
    }
}
