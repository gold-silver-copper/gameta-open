//! A map laid from a seed: a row of sites east of where the player starts
//! (behind a wall), each of a theme, drawn by the seed or forced
//! (`gunfight --theme NAME`), each laid by its theme's generator (`gen`)
//! on a `Plot` (`plot`). Every piece is axis-aligned, so what stands where
//! is boxes; a layout whose places a body cannot reach is laid again.

use glam::Vec2;

use super::{
    dice::{Rng, Roll},
    plot::{Plot, Side},
    sites,
    theme::{MapPlan, material},
};
use crate::content::Fixtures;

/// A box on the ground (m).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Bounds {
    pub min: Vec2,
    pub max: Vec2,
}

impl Bounds {
    pub fn around(at: Vec2, size: Vec2) -> Self {
        Self {
            min: at - size * 0.5,
            max: at + size * 0.5,
        }
    }

    pub fn grown(self, by: f32) -> Self {
        Self {
            min: self.min - by,
            max: self.max + by,
        }
    }

    pub fn size(self) -> Vec2 {
        self.max - self.min
    }

    pub fn centre(self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn contains(self, p: Vec2) -> bool {
        p.cmpge(self.min).all() && p.cmple(self.max).all()
    }

    pub fn overlaps(self, o: Self) -> bool {
        self.min.cmplt(o.max).all() && o.min.cmplt(self.max).all()
    }

    /// A point inside it, `margin` (m) in from its sides.
    pub fn point(self, margin: f32, dice: &mut Rng) -> Vec2 {
        let inner = self.grown(-margin);
        Vec2::new(
            dice.between(inner.min.x, inner.max.x),
            dice.between(inner.min.y, inner.max.y),
        )
    }
}

/// How a piece's matter stands on its footprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// A box, from its low height to its high.
    Solid,
    /// A bank across its short side: each column as tall as the mound
    /// over its middle.
    Mound,
}

/// A built piece: its footprint, from how high to how high (m), of what.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub bounds: Bounds,
    pub z: (f32, f32),
    pub material: String,
    pub form: Form,
}

/// A prop standing on the map: what it is, where, and how many quarter
/// turns (anticlockwise) it stands at.
#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub kind: String,
    pub at: Vec2,
    pub turn: u8,
}

/// Where a hostile may stand: the place, and the point it looks to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub at: Vec2,
    pub looks: Vec2,
}

/// A site of the run as laid: its box, where its primary way in is, all
/// outer entry/breach points, its theme, the places to stand and the beats
/// to walk.
#[derive(Debug, Clone)]
pub struct Site {
    pub bounds: Bounds,
    pub entry: Vec2,
    pub entries: Vec<Vec2>,
    pub theme: String,
    pub spots: Vec<Spot>,
    pub beats: Vec<(Vec2, Vec2)>,
}

/// A map as laid: the field's half size, the player's start, the pieces,
/// the props, the grounds over the field's (the first that holds a point
/// wins), the sites of the run in order, the doorways.
#[derive(Debug, Clone, Default)]
pub struct Laid {
    pub half: Vec2,
    pub start: Vec2,
    pub pieces: Vec<Piece>,
    pub props: Vec<Prop>,
    pub zones: Vec<(Bounds, String)>,
    pub sites: Vec<Site>,
    pub doorways: Vec<crate::doors::Doorway>,
}

/// How far the start stands from the field's west edge, and how much room
/// the start's side has before the first site (m).
const START_M: f32 = 3.0;
const START_ZONE_M: f32 = 10.0;
/// The room kept above and below the tallest site (m), plus extra lane room
/// for staggered dogleg approaches between sites.
const SIDE_M: f32 = 3.5;
const STAGGER_M: f32 = 4.5;

/// How a ground's sites stand to one another, laid from west to east (a
/// `Frame` turns the whole).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Shape {
    /// One after another, left at the far end.
    #[default]
    Row,
    /// The last one turned off beside the one before it, left on that side.
    Elbow,
    /// Side by side, with open ground before and behind: crossed through
    /// any of them or between them.
    Abreast,
}

impl Shape {
    /// Which way this ground is left, coming in to the east.
    pub fn leaves(self) -> Side {
        match self {
            Self::Elbow => Side::North,
            Self::Row | Self::Abreast => Side::East,
        }
    }
}

/// The theme of each site, drawn or forced; none if the theme is unknown.
fn themes<'a>(plan: &'a MapPlan, forced: Option<&str>, dice: &mut Rng) -> Option<Vec<&'a str>> {
    let names: Vec<&str> = plan.themes.keys().map(String::as_str).collect();
    let count = usize::from(dice.count(plan.sites));
    let mut drawn: Vec<&str> = Vec::new();
    for _ in 0..count {
        let pick = match forced {
            Some(f) => names.iter().copied().find(|n| *n == f)?,
            None => {
                let weighed = plan.themes.iter().map(|(n, t)| {
                    let repeat = drawn.last().is_some_and(|l| l == n);
                    (n.as_str(), if repeat { 0.0 } else { t.weight })
                });
                dice.by_weight(weighed)?
            }
        };
        drawn.push(pick);
    }
    Some(drawn)
}

/// The map for `dice`'s seed; the theme forced if named (every site of
/// it). A layout whose places a body cannot reach is laid again, the rolls
/// going on.
pub fn lay(
    plan: &MapPlan,
    fixtures: &Fixtures,
    dice: &mut Rng,
    forced: Option<&str>,
) -> Option<Laid> {
    (0..12).find_map(|_| lay_once(plan, fixtures, dice, forced))
}

/// Exactly these themes in this shape (the campaign names each day's
/// ground); a site the map has no room for is left out.
pub fn lay_named(
    plan: &MapPlan,
    fixtures: &Fixtures,
    dice: &mut Rng,
    (names, shape): (&[&str], Shape),
) -> Option<Laid> {
    (0..12).find_map(|_| lay_sites(plan, fixtures, dice, (names.to_vec(), shape)))
}

fn lay_once(
    plan: &MapPlan,
    fixtures: &Fixtures,
    dice: &mut Rng,
    forced: Option<&str>,
) -> Option<Laid> {
    let names = themes(plan, forced, dice)?;
    lay_sites(plan, fixtures, dice, (names, Shape::Row))
}

/// Where sites that do not stand in a row stand, the first one's west side
/// `first` in, and the field's half size: the least that holds them all
/// with a row's margins.
fn stand(shape: Shape, gap: f32, sizes: &[Vec2], dice: &mut Rng) -> (Vec<Bounds>, Vec2) {
    let side = SIDE_M + STAGGER_M;
    let first = START_ZONE_M + gap;
    let mut sites: Vec<Bounds> = Vec::new();
    for (i, size) in sizes.iter().enumerate() {
        let shift = dice.between(0.0, 5.0);
        let min = match (shape, sites.last()) {
            (_, None) => Vec2::new(first, 0.0),
            (Shape::Abreast, Some(last)) => Vec2::new(first + shift, last.max.y + gap),
            (_, Some(last)) if i + 1 == sizes.len() => {
                // Over its far end: the corner is between them.
                let along = last.size().x * dice.between(0.45, 0.8);
                Vec2::new(last.min.x + along, last.max.y + gap)
            }
            (_, Some(last)) => Vec2::new(last.max.x + gap, last.min.y + shift - 2.5),
        };
        sites.push(Bounds { min, max: min + *size });
    }
    let low = sites.iter().fold(Vec2::ZERO, |p, b| p.min(b.min)) - Vec2::new(0.0, side);
    let high = sites.iter().fold(Vec2::ZERO, |p, b| p.max(b.max)) + Vec2::new(gap, side);
    let middle = (low + high) * 0.5;
    let centred = sites.into_iter().map(|b| Bounds { min: b.min - middle, max: b.max - middle });
    (centred.collect(), (high - low) * 0.5)
}

/// A row's sites, each drawn its place as it is come to.
struct InRow {
    half: Vec2,
    gap: f32,
    x: f32,
    prev_y: f32,
    count: usize,
}

impl InRow {
    fn next(&mut self, size: Vec2, dice: &mut Rng) -> Bounds {
        let room = (self.half.y - SIDE_M - size.y * 0.5).max(0.0);
        // Alternate north/south stagger so multi-site runs flow with dogleg
        // approaches rather than a straight conveyor belt.
        let y = if room > 1.5 {
            let sign = if self.count.is_multiple_of(2) { self.prev_y } else { -self.prev_y };
            let low = (room * 0.25).min(room);
            sign * dice.between(low, room)
        } else {
            dice.between(-room, room)
        };
        if self.count == 0 {
            self.prev_y = if y >= 0.0 { 1.0 } else { -1.0 };
        }
        self.count += 1;
        let bounds = Bounds::around(Vec2::new(self.x + size.x * 0.5, y), size);
        self.x += size.x + self.gap;
        bounds
    }
}

fn lay_sites(
    plan: &MapPlan,
    fixtures: &Fixtures,
    dice: &mut Rng,
    (names, shape): (Vec<&str>, Shape),
) -> Option<Laid> {
    // Each site's size, as many as the row's length allows.
    let mut sized: Vec<(&str, Vec2)> = Vec::new();
    let mut length = START_ZONE_M + plan.gap_m;
    for name in names {
        let t = plan.themes.get(name)?;
        let (least, most) = (Vec2::from(t.size_m.0), Vec2::from(t.size_m.1));
        let size = Vec2::new(dice.between(least.x, most.x), dice.between(least.y, most.y));
        if length + size.x + plan.gap_m > plan.most_length_m && !sized.is_empty() {
            break;
        }
        length += size.x + plan.gap_m;
        sized.push((name, size));
    }
    let (places, half) = if shape == Shape::Row {
        let high = sized.iter().map(|(_, s)| s.y).fold(0.0, f32::max);
        (Vec::new(), Vec2::new(length * 0.5, high * 0.5 + SIDE_M + STAGGER_M))
    } else {
        let sizes: Vec<Vec2> = sized.iter().map(|(_, s)| *s).collect();
        stand(shape, plan.gap_m, &sizes, dice)
    };
    let mut laid = Laid {
        half,
        start: Vec2::ZERO,
        ..Laid::default()
    };
    let mut solid: Vec<Bounds> = Vec::new();
    let mut row = InRow {
        half,
        gap: plan.gap_m,
        x: -half.x + START_ZONE_M + plan.gap_m,
        prev_y: 0.0,
        count: 0,
    };
    if shape == Shape::Row {
        row.prev_y = if dice.chance(0.5) { 1.0 } else { -1.0 };
    }
    for (idx, (name, size)) in sized.into_iter().enumerate() {
        let theme = plan.themes.get(name)?;
        let bounds = match places.get(idx) {
            Some(place) => *place,
            None => row.next(size, dice),
        };
        let (site, kept, out) = (0..10).find_map(|_| {
            let mut plot = Plot::new(theme, fixtures, bounds, dice);
            sites::lay(&mut plot)?;
            let site = plot.reached(name)?;
            Some((site, plot.solid, plot.out))
        })?;
        solid.extend(kept);
        laid.zones.push((bounds, theme.ground.clone()));
        laid.zones.extend(out.zones);
        laid.pieces.extend(out.pieces);
        laid.props.extend(out.props);
        laid.doorways.extend(out.doorways);
        laid.sites.push(site);
    }
    // Place the player's start offset vertically from the first site's entry
    // so the opening approach offers flanking lanes instead of a bare straight
    // tube, while staying within the middle band away from the perimeter berms.
    let first_y = laid.sites.first().map_or(0.0, |s| s.entry.y);
    let start_shift = if first_y >= 0.0 { -1.0 } else { 1.0 } * dice.between(3.0, 6.0);
    let band = (half.y * 0.45).max(1.0);
    let start_y = (first_y + start_shift).clamp(-band, band);
    let start = Vec2::new(-half.x + START_M, start_y);
    laid.start = start;
    let blind = Bounds::around(start + Vec2::new(1.5, 0.0), Vec2::from(plan.blind.size));
    solid.push(blind);
    // Build connected approaches from start to Site 0 and between consecutive
    // sites (roads/tracks + roadside cover + flanking berms/vehicles).
    connect_approaches(&mut laid, &mut solid, fixtures, dice);
    // Every primary and secondary entry reached from the start, walking round the blind.
    let ways: Vec<Vec2> = laid
        .sites
        .iter()
        .flat_map(|s| {
            if s.entries.is_empty() {
                vec![s.entry]
            } else {
                s.entries.clone()
            }
        })
        .collect();
    if !super::plot::all_reached(&solid, half, start, &ways) {
        return None;
    }
    let (at, size) = (blind.centre(), blind.size());
    let z = (0.0, fixtures.heights.wall_m);
    laid.pieces.push(Piece {
        bounds: Bounds::around(at, size),
        z,
        material: material(&plan.blind.build).to_owned(),
        form: Form::Solid,
    });
    berm(&mut laid, fixtures, half);
    Some(laid)
}

/// Connects `start` to the first site and each site to the next with a gravel
/// or asphalt track plus roadside cover (barriers, berms, crates, vehicles,
/// trees) so approaches offer multiple covered lanes instead of empty gaps.
fn connect_approaches(
    laid: &mut Laid,
    solid: &mut Vec<Bounds>,
    fixtures: &Fixtures,
    dice: &mut Rng,
) {
    let field = Bounds {
        min: -laid.half + Vec2::splat(1.4),
        max: laid.half - Vec2::splat(1.4),
    };
    let mut keep: Vec<Bounds> = vec![Bounds::around(laid.start, Vec2::splat(4.5))];
    for s in &laid.sites {
        keep.push(s.bounds.grown(0.8));
        keep.push(Bounds::around(s.entry, Vec2::splat(3.2)));
        for &e in &s.entries {
            keep.push(Bounds::around(e, Vec2::splat(2.8)));
        }
    }
    let mut legs: Vec<(Vec2, Vec2)> = Vec::new();
    if let Some(first) = laid.sites.first() {
        legs.push((laid.start + Vec2::new(2.6, 0.0), first.entry));
    }
    for pair in laid.sites.windows(2) {
        if let [a, b] = pair {
            // Beside one another, both are come to over the open ground
            // before them; in a row, from behind the one before.
            let from = if b.bounds.min.x < a.bounds.centre().x {
                a.entry
            } else if b.bounds.min.x < a.bounds.max.x {
                Vec2::new(a.bounds.centre().x, a.bounds.max.y + 1.4)
            } else {
                Vec2::new(a.bounds.max.x + 1.4, a.bounds.centre().y)
            };
            legs.push((from, b.entry));
        }
    }
    let road_mat = if dice.chance(0.45) {
        "asphalt"
    } else {
        "gravel"
    };
    let cover_props = ["barrier", "crate", "barrel", "car", "wreck", "tree"];
    for (leg_i, (from, to)) in legs.into_iter().enumerate() {
        // L-shaped dogleg track between `from` and `to`.
        let mid_x = (from.x + to.x) * 0.5;
        let seg_a = Bounds {
            min: Vec2::new(from.x.min(mid_x) - 1.4, from.y - 1.6),
            max: Vec2::new(from.x.max(mid_x) + 1.4, from.y + 1.6),
        };
        let seg_b = Bounds {
            min: Vec2::new(mid_x - 1.6, from.y.min(to.y) - 1.4),
            max: Vec2::new(mid_x + 1.6, from.y.max(to.y) + 1.4),
        };
        let seg_c = Bounds {
            min: Vec2::new(mid_x.min(to.x) - 1.4, to.y - 1.6),
            max: Vec2::new(mid_x.max(to.x) + 1.4, to.y + 1.6),
        };
        for seg in [seg_a, seg_b, seg_c] {
            laid.zones.push((seg, road_mat.to_owned()));
        }
        // Populate 4-6 cover elements flanking the approach band (guaranteeing
        // low crouch cover & solid cover across the gap without blocking movement).
        let band = Bounds {
            min: Vec2::new(from.x.min(to.x) - 1.0, from.y.min(to.y) - 6.0).max(field.min),
            max: Vec2::new(from.x.max(to.x) + 1.0, from.y.max(to.y) + 6.0).min(field.max),
        };
        if band.size().x < 2.0 || band.size().y < 2.0 {
            continue;
        }
        // Always try 1-2 low roadside earth berms (crouch-height hard cover).
        for _ in 0..2 {
            let upright = dice.chance(0.6);
            let bsize = if upright {
                Vec2::new(1.0, dice.between(2.6, 4.2))
            } else {
                Vec2::new(dice.between(2.6, 4.2), 1.0)
            };
            if let Some(at) = free_approach_point(band, bsize, 1.5, solid, &keep, dice) {
                let bb = Bounds::around(at, bsize);
                solid.push(bb);
                laid.pieces.push(Piece {
                    bounds: bb,
                    z: (0.0, 0.85),
                    material: fixtures.berm.material.clone(),
                    form: Form::Mound,
                });
            }
        }
        // Plus roadside props (Jersey barriers, cars/wrecks, crates, trees).
        let want = if leg_i == 0 { 5 } else { 4 };
        for _ in 0..want {
            let Some(&kind) = dice.pick(&cover_props) else {
                continue;
            };
            let turn = dice.count((0, 3));
            let Some(def) = fixtures.props.get(kind) else {
                continue;
            };
            let raw = def
                .solid_m
                .map_or_else(|| Vec2::from(def.shape.size_m()), Vec2::from);
            let psize = super::plot::turned(raw, turn);
            if let Some(at) = free_approach_point(band, psize, 1.4, solid, &keep, dice) {
                solid.push(Bounds::around(at, psize));
                laid.props.push(Prop {
                    kind: kind.to_owned(),
                    at,
                    turn,
                });
            }
        }
    }
}

fn free_approach_point(
    band: Bounds,
    size: Vec2,
    clear: f32,
    solid: &[Bounds],
    keep: &[Bounds],
    dice: &mut Rng,
) -> Option<Vec2> {
    let margin = size.max_element() * 0.5 + 0.4;
    if band.size().x <= margin * 2.0 || band.size().y <= margin * 2.0 {
        return None;
    }
    for _ in 0..20 {
        let at = band.point(margin, dice);
        let test = Bounds::around(at, size).grown(clear);
        if solid.iter().all(|s| !s.overlaps(test)) && keep.iter().all(|k| !k.overlaps(test)) {
            return Some(at);
        }
    }
    None
}

/// Scores a cheap 2D candidate layout before voxelization on tactical
/// richness: multi-entry flanking loops, destructible barriers, cover-height
/// contrast, and interior zone variety.
pub fn score_layout(laid: &Laid) -> f32 {
    if laid.sites.is_empty() {
        return -1000.0;
    }
    let mut score = 0.0f32;
    for site in &laid.sites {
        // Reward multiple outer entry/breach points (tactical loops).
        score += (site.entries.len().min(5) as f32) * 3.5;
        // Reward spatial spread of defender spots across the site.
        if site.spots.len() >= 2 {
            let mut lo = Vec2::splat(f32::INFINITY);
            let mut hi = Vec2::splat(f32::NEG_INFINITY);
            for s in &site.spots {
                lo = lo.min(s.at);
                hi = hi.max(s.at);
            }
            let span = (hi - lo).length();
            let diag = site.bounds.size().length().max(1.0);
            score += (span / diag).clamp(0.0, 1.0) * 6.0;
        }
        score += (site.beats.len().min(6) as f32) * 0.8;
    }
    let mut low_cover = 0u32;
    let mut tall_walls = 0u32;
    let mut destructible = 0u32;
    for p in &laid.pieces {
        // A gable may have dozens of timber courses, none usable as cover.
        if p.form == Form::Mound || p.z.0 >= 2.0 {
            continue;
        }
        let h = p.z.1 - p.z.0;
        if (0.35..=1.35).contains(&p.z.1) && h >= 0.3 {
            low_cover += 1;
        } else if p.z.1 >= 2.0 {
            tall_walls += 1;
        }
        if matches!(
            p.material.as_str(),
            "glass" | "drywall" | "wood" | "plaster" | "plywood" | "cardboard"
        ) {
            destructible += 1;
        }
    }
    // Reward a healthy balance of low cover and tall walls (cover rhythm).
    let rhythm = (low_cover.min(18) as f32) * 0.65 + (tall_walls.min(28) as f32) * 0.25;
    let low_ratio = if tall_walls > 0 {
        (low_cover as f32 / tall_walls as f32).clamp(0.0, 1.5)
    } else {
        0.0
    };
    score += rhythm + low_ratio * 4.0;
    // Reward destructible glazing/partitions and interactive doorways.
    score += (destructible.min(20) as f32) * 0.9;
    score += (laid.doorways.len().min(12) as f32) * 1.4;
    // Reward distinct interior zones and prop density up to a clean ceiling.
    score += (laid.zones.len().min(16) as f32) * 0.8;
    score += (laid.props.len().min(36) as f32) * 0.2;
    score
}

/// The earth bank round the field, `thick` across and `bank_m` tall.
pub(super) fn berm(laid: &mut Laid, fixtures: &Fixtures, half: Vec2) {
    let (t, h) = (fixtures.berm.thick_m, fixtures.heights.bank_m);
    let sides = [
        (
            Vec2::new(0.0, half.y + t * 0.5),
            Vec2::new(2.0 * (half.x + t), t),
        ),
        (
            Vec2::new(0.0, -half.y - t * 0.5),
            Vec2::new(2.0 * (half.x + t), t),
        ),
        (Vec2::new(half.x + t * 0.5, 0.0), Vec2::new(t, 2.0 * half.y)),
        (
            Vec2::new(-half.x - t * 0.5, 0.0),
            Vec2::new(t, 2.0 * half.y),
        ),
    ];
    for (at, size) in sides {
        laid.pieces.push(Piece {
            bounds: Bounds::around(at, size),
            z: (0.0, h),
            material: fixtures.berm.material.clone(),
            form: Form::Mound,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;

    #[test]
    fn every_theme_generates_multi_entry_sites_and_same_run_determinism() {
        let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/data");
        let content = Content::load(&data).unwrap();
        let plan = &content.plan.map;
        let fixtures = &content.fixtures;
        for name in plan.themes.keys() {
            for seed in 1..=3u64 {
                let mut d1 = Rng::new(seed * 7919 + 17);
                let mut d2 = Rng::new(seed * 7919 + 17);
                let a = lay(plan, fixtures, &mut d1, Some(name))
                    .unwrap_or_else(|| panic!("theme {name} seed {seed} failed to lay"));
                let b = lay(plan, fixtures, &mut d2, Some(name)).unwrap();
                assert!(!a.sites.is_empty(), "{name}: no sites");
                for site in &a.sites {
                    assert!(
                        site.entries.len() >= 2,
                        "{name} seed {seed}: expected >= 2 outer entries, got {}",
                        site.entries.len()
                    );
                }
                // Same-run determinism (no golden hashes, pure law check).
                assert_eq!(a.start, b.start);
                assert_eq!(a.half, b.half);
                assert_eq!(a.pieces.len(), b.pieces.len());
                assert_eq!(a.props.len(), b.props.len());
                assert_eq!(a.sites.len(), b.sites.len());
            }
        }
    }

    #[test]
    fn score_layout_prefers_flanking_destructible_cover_over_bare_box() {
        let bare = Laid {
            sites: vec![Site {
                bounds: Bounds::around(Vec2::ZERO, Vec2::splat(12.0)),
                entry: Vec2::new(-6.0, 0.0),
                entries: vec![Vec2::new(-6.0, 0.0)],
                theme: "open".into(),
                spots: vec![Spot { at: Vec2::ZERO, looks: Vec2::NEG_X }],
                beats: Vec::new(),
            }],
            ..Laid::default()
        };
        let rich = Laid {
            pieces: vec![
                Piece {
                    bounds: Bounds::around(Vec2::new(0.0, 2.0), Vec2::new(4.0, 0.2)),
                    z: (0.0, 2.4),
                    material: "drywall".into(),
                    form: Form::Solid,
                },
                Piece {
                    bounds: Bounds::around(Vec2::new(1.0, -1.0), Vec2::new(2.0, 0.2)),
                    z: (1.0, 2.0),
                    material: "glass".into(),
                    form: Form::Solid,
                },
                Piece {
                    bounds: Bounds::around(Vec2::new(-2.0, 0.0), Vec2::new(1.2, 0.6)),
                    z: (0.0, 1.0),
                    material: "wood".into(),
                    form: Form::Solid,
                },
            ],
            sites: vec![Site {
                bounds: Bounds::around(Vec2::ZERO, Vec2::splat(12.0)),
                entry: Vec2::new(-6.0, 0.0),
                entries: vec![Vec2::new(-6.0, 0.0), Vec2::new(0.0, 6.0), Vec2::new(6.0, 0.0)],
                theme: "office".into(),
                spots: vec![
                    Spot { at: Vec2::new(-3.0, -3.0), looks: Vec2::X },
                    Spot { at: Vec2::new(3.0, 3.0), looks: Vec2::NEG_X },
                ],
                beats: vec![(Vec2::new(-2.0, 0.0), Vec2::new(2.0, 0.0))],
            }],
            ..Laid::default()
        };
        assert!(score_layout(&rich) > score_layout(&bare));
        let mut trimmed = rich.clone();
        trimmed.pieces.push(Piece {
            bounds: Bounds::around(Vec2::ZERO, Vec2::new(4.0, 0.3)),
            z: (2.4, 2.6),
            material: "wood".into(),
            form: Form::Solid,
        });
        assert_eq!(score_layout(&rich), score_layout(&trimmed));
    }
}
