//! The camera on a lens's picture: one continuous zoom. The picture's scale against its place
//! on the screen, and where its middle sits; the wheel scales it about the pointer, a drag
//! moves it, and the shown camera follows the asked one smoothly. Far enough in over a part's
//! place, the picture passes into that part (its window a tenth of the picture, there); far
//! enough out of a part, back into the picture that holds it.

use gpu::Rect;

/// The share of its holder's picture a part's window takes where it is at work.
pub const WINDOW: f32 = 0.1;
/// Scaled this far in, over a part's place, the zoom passes into the part.
pub const ENTER: f32 = 2.6;
/// The most a picture is magnified when no part is under the pointer.
pub const MOST: f32 = 6.;
/// Scaled this far out at the lens itself, the zoom leaves for a coarser lens.
pub const OUT: f32 = 0.55;
/// How near the pointer a part's place must be to be zoomed into, in shares of the place's width.
pub const REACH: f32 = 0.3;
/// The least scale a camera may have: one so small it would round to none as it moves
/// toward another is no camera (far below any the app reaches, a part's window inside a part's).
pub const LEAST: f32 = 1e-6;
/// Seconds without the wheel before the picture settles.
pub const IDLE: f32 = 0.3;

/// The picture's scale against its place (1: it fits) and its middle's offset from the
/// place's middle, in shares of the place's width and height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cam {
    pub k: f32,
    pub off: [f32; 2],
}

impl Cam {
    pub const HOME: Cam = Cam {
        k: 1.,
        off: [0., 0.],
    };

    /// Where the picture is drawn for the place `r`.
    pub fn rect(&self, r: Rect) -> Rect {
        let (w, h) = (r.w * self.k, r.h * self.k);
        let c = [
            r.x + r.w * (0.5 + self.off[0]),
            r.y + r.h * (0.5 + self.off[1]),
        ];
        Rect::new(c[0] - w / 2., c[1] - h / 2., w, h)
    }

    /// Scaled by `f` about the point `p` of the screen, for the place `r`: the point of the
    /// picture under `p` stays under it.
    pub fn about(self, r: Rect, p: [f32; 2], f: f32) -> Cam {
        let q = [
            (p[0] - r.x) / r.w.max(1.) - 0.5,
            (p[1] - r.y) / r.h.max(1.) - 0.5,
        ];
        Cam {
            k: self.k * f,
            off: [
                q[0] + (self.off[0] - q[0]) * f,
                q[1] + (self.off[1] - q[1]) * f,
            ],
        }
    }

    /// Moved by `d` pixels, for the place `r`.
    pub fn moved(self, r: Rect, d: [f32; 2]) -> Cam {
        Cam {
            k: self.k,
            off: [
                self.off[0] + d[0] / r.w.max(1.),
                self.off[1] + d[1] / r.h.max(1.),
            ],
        }
    }

    /// A share `a` of the way to `to`: the scale by ratio, so a zoom feels even.
    pub fn toward(self, to: Cam, a: f32) -> Cam {
        let a = a.clamp(0., 1.);
        let k = self.k * (to.k / self.k.max(LEAST)).powf(a);
        let l = |p: f32, q: f32| p + (q - p) * a;
        Cam {
            k,
            off: [l(self.off[0], to.off[0]), l(self.off[1], to.off[1])],
        }
    }

    /// Whether it is as good as `to`.
    pub fn near(&self, to: &Cam) -> bool {
        (self.k / to.k.max(LEAST) - 1.).abs() < 2e-3
            && (self.off[0] - to.off[0]).abs() < 1e-3
            && (self.off[1] - to.off[1]).abs() < 1e-3
    }

    /// Magnified, kept covering its place and no more than [`MOST`].
    pub fn bounded(self) -> Cam {
        let k = self.k.min(MOST);
        let room = ((k - 1.) / 2.).max(0.);
        Cam {
            k,
            off: [
                self.off[0].clamp(-room, room),
                self.off[1].clamp(-room, room),
            ],
        }
    }

    /// Whether the app can be at it: a scale from [`LEAST`] up to [`MOST`], the middle no
    /// further than [`MOST`] place-widths off (more than any camera the app reaches), so the
    /// picture is finite on any screen.
    pub fn reachable(&self) -> bool {
        (LEAST..=MOST).contains(&self.k) && self.off.iter().all(|o| o.abs() <= MOST)
    }

    /// Into the part whose place `spot` (on the screen) is under this camera: the part's
    /// camera, its window a [`WINDOW`] of the picture, there.
    pub fn into_part(self, r: Rect, spot: [f32; 2]) -> Cam {
        Cam {
            k: self.k * WINDOW,
            off: [
                (spot[0] - r.x) / r.w.max(1.) - 0.5,
                (spot[1] - r.y) / r.h.max(1.) - 0.5,
            ],
        }
    }

    /// Out of a part into its holder, whose place for the part is `spot` (a share of the
    /// holder's picture, 0 to 1 each way): the holder's camera that keeps the part's window
    /// where it is.
    pub fn out_of_part(self, r: Rect, spot: [f32; 2]) -> Cam {
        let k = self.k / WINDOW;
        let win = self.rect(r);
        let mid = [win.x + win.w / 2., win.y + win.h / 2.];
        // The holder's picture, `k` times its place, with its point `spot` at `mid`.
        let (w, h) = (r.w * k, r.h * k);
        let c = [mid[0] - (spot[0] - 0.5) * w, mid[1] - (spot[1] - 0.5) * h];
        Cam {
            k,
            off: [
                (c[0] - r.x) / r.w.max(1.) - 0.5,
                (c[1] - r.y) / r.h.max(1.) - 0.5,
            ],
        }
    }

    /// Where the point `at` of the screen under `from` goes under this camera.
    pub fn follow(&self, from: &Cam, r: Rect, at: [f32; 2]) -> [f32; 2] {
        let (a, b) = (from.rect(r), self.rect(r));
        [
            b.x + (at[0] - a.x) / a.w.max(1e-3) * b.w,
            b.y + (at[1] - a.y) / a.h.max(1e-3) * b.h,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rect = Rect {
        x: 100.,
        y: 50.,
        w: 800.,
        h: 500.,
    };

    fn close(a: [f32; 2], b: [f32; 2]) -> bool {
        (a[0] - b[0]).abs() < 0.05 && (a[1] - b[1]).abs() < 0.05
    }

    /// The point under the pointer stays under it as the picture scales about it.
    #[test]
    fn a_zoom_keeps_the_point_under_the_pointer() {
        let p = [300., 420.];
        let c = Cam::HOME.about(R, p, 1.7).about(R, [700., 100.], 0.8);
        let d = c.about(R, p, 2.5);
        assert!(close(d.follow(&c, R, p), p));
        assert!((d.k / c.k - 2.5).abs() < 1e-5);
    }

    /// Into a part and back out again comes back to the same camera, and the part's window
    /// sits where its place was.
    #[test]
    fn into_a_part_and_out_again_is_the_same_view() {
        let c = Cam::HOME.about(R, [400., 300.], 2.8);
        // The part's place at a share of the picture; on the screen under `c`.
        let share = [0.3, 0.6];
        let pic = c.rect(R);
        let spot = [pic.x + share[0] * pic.w, pic.y + share[1] * pic.h];
        let part = c.into_part(R, spot);
        let win = part.rect(R);
        assert!(close([win.x + win.w / 2., win.y + win.h / 2.], spot));
        assert!((win.w - pic.w * WINDOW).abs() < 1e-3);
        let back = part.out_of_part(R, share);
        assert!((back.k - c.k).abs() < 1e-4, "{back:?} {c:?}");
        assert!(close(back.off, c.off), "{back:?} {c:?}");
    }

    /// The smooth camera reaches where it is sent and never overshoots it.
    #[test]
    fn the_camera_follows_without_overshooting() {
        let to = Cam {
            k: 3.,
            off: [0.2, -0.1],
        };
        let mut c = Cam::HOME;
        for _ in 0..200 {
            let next = c.toward(to, 0.2);
            assert!(next.k >= c.k && next.k <= to.k + 1e-5);
            c = next;
        }
        assert!(c.near(&to));
        // Bounded, a magnified picture covers its place.
        let b = Cam {
            k: 2.,
            off: [3., -3.],
        }
        .bounded();
        let r = b.rect(R);
        assert!(r.x <= R.x + 1e-3 && r.right() >= R.right() - 1e-3);
        assert!(r.y <= R.y + 1e-3 && r.bottom() >= R.bottom() - 1e-3);
    }
}
