//! The churches: each a handful of log frames (*zruby*) of squared spruce,
//! notched at the corners without a nail, each under its own stepped
//! pyramid of shingle (*gont*) roofs and a small cupola (*makivka*) with a
//! sun-cross. Three regional plans of the Carpathians:
//!
//! - **Boyko** (Uzhok, Matkiv): three frames in a row, west to east the
//!   narthex (*babynets*), the nave (*nava*) and the sanctuary (*vivtar*),
//!   each under a tiered pyramid of three to five steps (*zalomy*), the
//!   nave's the tallest: a symmetric mountain of roofs.
//! - **Lemko** (Kwiaton, Powroznik): the same three frames, but the roofs
//!   climb from the sanctuary to a tall bell tower over the narthex, each
//!   crowned with a baroque bulb.
//! - **Hutsul** (Yasinia): a cross of five frames round a central one,
//!   whose octagonal drum carries a dome.
//!
//! The frames are the one source of the geometry: the shader raymarches
//! exactly what [`Church::uniform`] says, and the tests read the same
//! numbers.

/// The height of one log course, metres (hewn spruce, about a foot).
pub const LOG: f32 = 0.3;
/// Frames the shader can take.
pub const MAX_FRAMES: usize = 5;

/// A regional style.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Lemko,
    Boyko,
    Hutsul,
}

impl Region {
    pub const ALL: [Region; 3] = [Region::Lemko, Region::Boyko, Region::Hutsul];

    pub fn name(self) -> &'static str {
        match self {
            Region::Lemko => "LEMKO",
            Region::Boyko => "BOYKO",
            Region::Hutsul => "HUTSUL",
        }
    }

    /// What marks the style out, for the HUD.
    pub fn note(self) -> &'static str {
        match self {
            Region::Lemko => "TALL WEST TOWER, ROOFS STEPPING DOWN TO THE EAST",
            Region::Boyko => "THREE STEPPED PYRAMIDS, THE NAVE THE HIGHEST",
            Region::Hutsul => "A CROSS OF FIVE FRAMES UNDER A CENTRAL DOME",
        }
    }

    /// The index the shader knows the style by.
    pub fn index(self) -> f32 {
        match self {
            Region::Lemko => 0.0,
            Region::Boyko => 1.0,
            Region::Hutsul => 2.0,
        }
    }
}

/// One log frame and the roofs over it, in metres: x runs west to east
/// along the church's axis, z north to south, y up from the sill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The frame's centre (x, z).
    pub centre: [f32; 2],
    /// Its half-size (x, z), to the logs' middle.
    pub half: [f32; 2],
    /// The height of its log walls.
    pub wall: f32,
    /// How many stepped tiers (*zalomy*) its roof has.
    pub tiers: u32,
    /// The roof from the wall plate to the top of the cross.
    pub roof: f32,
    /// The cupola's radius (0: a plain spire).
    pub dome: f32,
}

impl Frame {
    const fn new(centre: [f32; 2], half: [f32; 2], wall: f32, tiers: u32, roof: f32, dome: f32) -> Frame {
        Frame { centre, half, wall, tiers, roof, dome }
    }

    /// The top of its cross above the sill.
    pub fn top(&self) -> f32 {
        self.wall + self.roof
    }

    /// Its footprint, square metres.
    pub fn area(&self) -> f32 {
        4.0 * self.half[0] * self.half[1]
    }

    /// The log courses in its walls.
    pub fn courses(&self) -> u32 {
        (self.wall / LOG).round() as u32
    }
}

/// A church: its style and its frames, west to east (the Hutsul cross:
/// the centre first, then west, east, north and south).
#[derive(Clone, Debug, PartialEq)]
pub struct Church {
    pub region: Region,
    pub frames: Vec<Frame>,
    /// The height of the skirt roof (*opasannia*) round the walls.
    pub gallery: f32,
}

impl Church {
    pub fn of(region: Region) -> Church {
        let frames = match region {
            Region::Boyko => vec![
                Frame::new([-6.0, 0.0], [2.4, 2.5], 4.8, 3, 9.6, 0.5),
                Frame::new([0.0, 0.0], [3.6, 3.6], 6.0, 4, 13.8, 0.7),
                Frame::new([6.1, 0.0], [2.5, 2.5], 4.8, 3, 9.6, 0.5),
            ],
            Region::Lemko => vec![
                Frame::new([-6.7, 0.0], [2.3, 2.3], 11.1, 1, 8.4, 0.95),
                Frame::new([-0.9, 0.0], [3.5, 3.1], 5.4, 2, 8.7, 0.7),
                Frame::new([5.0, 0.0], [2.4, 2.2], 4.5, 2, 6.0, 0.5),
            ],
            Region::Hutsul => vec![
                Frame::new([0.0, 0.0], [3.1, 3.1], 6.6, 2, 11.4, 1.35),
                Frame::new([-5.6, 0.0], [2.5, 2.4], 5.1, 1, 5.1, 0.0),
                Frame::new([5.6, 0.0], [2.5, 2.4], 5.1, 1, 5.1, 0.0),
                Frame::new([0.0, -5.6], [2.4, 2.5], 5.1, 1, 5.1, 0.0),
                Frame::new([0.0, 5.6], [2.4, 2.5], 5.1, 1, 5.1, 0.0),
            ],
        };
        Church {
            region,
            frames,
            gallery: 2.1,
        }
    }

    /// The nave: the largest frame, and its index.
    pub fn nave_index(&self) -> usize {
        self.frames
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.area().total_cmp(&b.1.area()))
            .map_or(0, |(i, _)| i)
    }

    pub fn nave(&self) -> Option<&Frame> {
        self.frames.get(self.nave_index())
    }

    /// The highest cross.
    pub fn height(&self) -> f32 {
        self.frames.iter().map(Frame::top).fold(0.0, f32::max)
    }

    /// All the log courses of its walls.
    pub fn courses(&self) -> u32 {
        self.frames.iter().map(Frame::courses).sum()
    }

    /// The frames as the shader reads them (`Params.frames` and
    /// `Params.church` in common.wgsl): two vec4 a frame, (centre x, z,
    /// half x, z) and (wall, tiers, roof, dome); and (count, style,
    /// gallery height, the nave's index).
    pub fn uniform(&self) -> ([[f32; 4]; 2 * MAX_FRAMES], [f32; 4]) {
        let mut out = [[0.0; 4]; 2 * MAX_FRAMES];
        for (i, f) in self.frames.iter().take(MAX_FRAMES).enumerate() {
            if let Some(a) = out.get_mut(2 * i) {
                *a = [f.centre[0], f.centre[1], f.half[0], f.half[1]];
            }
            if let Some(b) = out.get_mut(2 * i + 1) {
                *b = [f.wall, f.tiers as f32, f.roof, f.dome];
            }
        }
        let n = self.frames.len().min(MAX_FRAMES) as f32;
        (out, [n, self.region.index(), self.gallery, self.nave_index() as f32])
    }
}

/// The belfry (*dzvinytsia*) beside the church: a log base, an open
/// arcade where the bells hang, a pyramid roof. Its centre (x, z) and
/// the bells' axle height (kept in step with world.wgsl).
pub const BELFRY: [f32; 3] = [-15.0, 11.0, 6.6];

#[cfg(test)]
mod tests {
    use super::*;

    fn tops(c: &Church) -> Vec<f32> {
        c.frames.iter().map(Frame::top).collect()
    }

    /// Every plan fits the shader, with sane timber.
    #[test]
    fn frames_are_buildable() {
        for r in Region::ALL {
            let c = Church::of(r);
            assert!(!c.frames.is_empty() && c.frames.len() <= MAX_FRAMES, "{r:?}");
            for f in &c.frames {
                assert!(f.half[0] > 1.5 && f.half[1] > 1.5, "{r:?} {f:?}");
                assert!((1..=5).contains(&f.tiers), "{r:?} {f:?}");
                assert!(f.wall >= 3.0 * LOG && f.roof > 0.0 && f.dome >= 0.0);
                // Whole courses of logs.
                assert!((f.wall / LOG - f.courses() as f32).abs() < 1e-3, "{r:?} {f:?}");
                // The cupola fits its roof.
                assert!(f.dome < f.half[0].min(f.half[1]) * 0.5);
            }
            let (frames, head) = c.uniform();
            assert_eq!(head[0] as usize, c.frames.len());
            assert!(frames.iter().flatten().all(|v| v.is_finite()));
            assert!(c.gallery < c.frames.iter().map(|f| f.wall).fold(f32::MAX, f32::min));
        }
    }

    /// Tripartite: narthex, nave, sanctuary west to east, touching, the
    /// nave the largest.
    #[test]
    fn lemko_and_boyko_are_tripartite() {
        for r in [Region::Lemko, Region::Boyko] {
            let c = Church::of(r);
            assert_eq!(c.frames.len(), 3, "{r:?}");
            let nave = c.frames.get(1).copied();
            assert_eq!(c.nave().copied(), nave, "{r:?}: the middle frame is the nave");
            for w in c.frames.windows(2) {
                let [a, b] = [w[0], w[1]];
                assert!(a.centre[0] < b.centre[0], "{r:?}: west to east");
                let gap = (b.centre[0] - b.half[0]) - (a.centre[0] + a.half[0]);
                assert!(gap.abs() < 0.35, "{r:?}: frames meet ({gap})");
                assert_eq!(a.centre[1], 0.0);
            }
        }
    }

    /// Boyko: a symmetric pyramid of roofs, the nave the highest, its
    /// flanks alike and lower; more tiers over the nave.
    #[test]
    fn boyko_is_a_symmetric_mountain() {
        let c = Church::of(Region::Boyko);
        let t = tops(&c);
        let [w, n, e] = [t[0], t[1], t[2]];
        assert!(n > w * 1.2 && n > e * 1.2, "{t:?}");
        assert!((w - e).abs() / n < 0.1, "flanks alike: {t:?}");
        assert!(c.frames[1].tiers > c.frames[0].tiers);
        // The roofs tower over the walls, as in every Boyko church.
        for f in &c.frames {
            assert!(f.roof > 1.8 * f.wall, "{f:?}");
        }
    }

    /// Lemko: the silhouette climbs from the sanctuary to the west tower,
    /// the tower's walls the tallest.
    #[test]
    fn lemko_climbs_to_the_west() {
        let c = Church::of(Region::Lemko);
        let t = tops(&c);
        assert!(t.windows(2).all(|w| w[0] > w[1] * 1.1), "{t:?}");
        let walls: Vec<f32> = c.frames.iter().map(|f| f.wall).collect();
        assert!(walls[0] > 1.8 * walls[1], "the tower: {walls:?}");
        assert!(c.frames[0].dome >= c.frames[1].dome);
    }

    /// Hutsul: a cross of equal arms round a central frame, the centre
    /// the highest under the largest dome.
    #[test]
    fn hutsul_is_a_cross() {
        let c = Church::of(Region::Hutsul);
        assert_eq!(c.frames.len(), 5);
        let centre = c.frames[0];
        assert_eq!(centre.centre, [0.0, 0.0]);
        let arms = &c.frames[1..];
        let reach: Vec<f32> = arms
            .iter()
            .map(|f| (f.centre[0].powi(2) + f.centre[1].powi(2)).sqrt())
            .collect();
        assert!(reach.iter().all(|r| (r - reach[0]).abs() < 1e-4), "equal arms: {reach:?}");
        let sum = arms.iter().fold([0.0f32; 2], |s, f| [s[0] + f.centre[0], s[1] + f.centre[1]]);
        assert!(sum[0].abs() < 1e-4 && sum[1].abs() < 1e-4, "balanced: {sum:?}");
        assert!(arms.iter().all(|f| f.top() < centre.top() * 0.75));
        assert!(arms.iter().all(|f| f.dome < centre.dome));
        assert_eq!(c.height(), centre.top());
    }

    /// The plans differ where they should: Lemko's tower, Hutsul's dome,
    /// Boyko's tiers.
    #[test]
    fn the_styles_are_distinct() {
        let [l, b, h] = Region::ALL.map(Church::of);
        let most_tiers = |c: &Church| c.frames.iter().map(|f| f.tiers).max().unwrap_or(0);
        assert!(most_tiers(&b) > most_tiers(&l) && most_tiers(&b) > most_tiers(&h));
        let widest_dome = |c: &Church| c.frames.iter().map(|f| f.dome).fold(0.0, f32::max);
        assert!(widest_dome(&h) > widest_dome(&l) && widest_dome(&h) > widest_dome(&b));
        let tallest_wall = |c: &Church| c.frames.iter().map(|f| f.wall).fold(0.0, f32::max);
        assert!(tallest_wall(&l) > tallest_wall(&b) && tallest_wall(&l) > tallest_wall(&h));
    }
}
