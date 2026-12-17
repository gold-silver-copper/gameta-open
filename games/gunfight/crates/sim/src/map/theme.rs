//! What a map is made of (`gunfight.ron`'s `map`): the run's sites, each of
//! a theme: its generator and that generator's numbers, what its walls,
//! floors and furniture are, its cover and who stands where. The theme
//! weighs and measures; the generators (`gen`) lay it out; the materials'
//! table says what each thing stops.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{
    bots::data::PostureKind,
    content::plan::{Block, Build, Cover, DoorStyle, Span, Wall, Weighted, WindowStyle},
};

/// How a map is laid: the run's sites in a row east of the start.
#[derive(Debug, Clone, Deserialize)]
pub struct MapPlan {
    /// How many sites (rooms of the run) a map has.
    pub sites: Span,
    /// The most hostiles a whole map holds.
    pub most_hostiles: u8,
    /// The most length the row of sites may reach (m): a site past it is
    /// not laid.
    pub most_length_m: f32,
    /// The open ground between sites (m), and between the last and the
    /// bank.
    pub gap_m: f32,
    /// The ground between sites.
    pub ground: String,
    /// The full-height wall the player starts behind.
    pub blind: Block,
    pub themes: BTreeMap<String, Theme>,
}

/// A theme: how its sites are laid and who is in them.
#[derive(Debug, Clone, Deserialize)]
pub struct Theme {
    /// How likely the theme is against the others (a run draws one for
    /// each site).
    pub weight: f32,
    pub layout: Generator,
    /// The site's least and most size (m).
    pub size_m: ((f32, f32), (f32, f32)),
    pub ground: String,
    #[serde(default)]
    pub floors: Weighted<String>,
    /// A building's outer walls and its inner ones, each by weight.
    #[serde(default)]
    pub outer: Vec<Wall>,
    #[serde(default)]
    pub inner: Vec<Wall>,
    #[serde(default)]
    pub doors: Weighted<DoorStyle>,
    #[serde(default)]
    pub windows: Weighted<WindowStyle>,
    #[serde(default)]
    pub windows_per_wall: Span,
    #[serde(default = "window_m")]
    pub window_m: f32,
    #[serde(default)]
    pub cover: Weighted<Cover>,
    #[serde(default)]
    pub cover_count: Span,
    /// What each kind of room is furnished with (`gen` names the roles).
    #[serde(default)]
    pub furniture: BTreeMap<String, Vec<Furn>>,
    /// Hostiles on the site, their kinds, what they do, and the share
    /// that walks a beat.
    pub hostiles: Span,
    /// What the site's hostiles' kits draw up to, above or below their
    /// own range (`World::gear_tier`): a compound's are better armed than
    /// a house's.
    #[serde(default)]
    pub gear_tier: f32,
    pub archetypes: Weighted<String>,
    pub postures: Weighted<PostureKind>,
    pub patrols: f32,
}

fn window_m() -> f32 {
    1.6
}

/// A piece of a room's furniture: which prop, how many, and whether it
/// goes against a wall (none: out in the room).
#[derive(Debug, Clone, Deserialize)]
pub struct Furn {
    pub prop: String,
    pub count: Span,
    #[serde(default)]
    pub wall: bool,
}

/// The generator of a theme, with its numbers (lengths in metres): each
/// decoded as the struct its site is laid from (`sites`).
#[derive(Debug, Clone, Deserialize)]
pub enum Generator {
    Open(Open),
    KillHouse(KillHouse),
    Office(Office),
    Home(Home),
    Warehouse(Warehouse),
    Compound(Compound),
    Market(Market),
    Yard(Yard),
    Causeway(Causeway),
}

/// Fields: hedgerows with gaps, ditches, low walls, trees, hay, wrecks
/// and a barn.
#[derive(Debug, Clone, Deserialize)]
pub struct Open {
    pub hedges: Span,
    pub hedge: Build,
    pub hedge_thick_m: f32,
    pub ditches: Span,
    pub walls: Span,
    pub wall: Build,
    pub trees: Span,
    pub hay: Span,
    pub wrecks: Span,
    pub barns: Span,
}

/// A kill house: small rooms packed tight, a door in every wall.
#[derive(Debug, Clone, Deserialize)]
pub struct KillHouse {
    pub room_m: (f32, f32),
    pub extra_doors: f32,
}

/// An office floor: a lobby, a corridor, rooms off it behind glass or
/// drywall, an open-plan floor of cubicles.
#[derive(Debug, Clone, Deserialize)]
pub struct Office {
    pub corridor_m: f32,
    pub lobby_m: (f32, f32),
    pub room_m: (f32, f32),
    pub glass: Build,
    pub glass_share: f32,
    pub cubicle_m: (f32, f32),
    pub panel: Build,
}

/// A suburban plot or two: a fenced garden, a house of sensible rooms.
#[derive(Debug, Clone, Deserialize)]
pub struct Home {
    pub houses: Span,
    pub house_m: ((f32, f32), (f32, f32)),
    pub fence: Build,
}

/// A hall of rack aisles, loading bays, containers and a site office.
#[derive(Debug, Clone, Deserialize)]
pub struct Warehouse {
    pub aisle_m: f32,
    pub racks: Span,
    pub containers: Span,
    pub forklifts: Span,
    pub bay_m: f32,
    pub bays: Span,
    pub office_m: (f32, f32),
    pub glass: Build,
}

/// A walled yard: a thick wall with a gate, sandbagged corners, huts.
#[derive(Debug, Clone, Deserialize)]
pub struct Compound {
    pub huts: Span,
    pub hut_m: ((f32, f32), (f32, f32)),
    pub gate_m: f32,
    pub sandbag: Build,
}

/// A market street: stalls and cars down the road, shops either side,
/// alleys behind.
#[derive(Debug, Clone, Deserialize)]
pub struct Market {
    pub street_m: f32,
    pub shop_m: ((f32, f32), (f32, f32)),
    pub stalls: Span,
    pub alley_m: f32,
    pub fence: Build,
}

/// A goods yard: roads of wagons and containers with staggered gaps, open
/// lanes between them, a cabin at the far end.
#[derive(Debug, Clone, Deserialize)]
pub struct Yard {
    /// What stands on the roads, by weight.
    pub stock: Weighted<String>,
    /// Between the middles of two roads, and a gap in one (m).
    pub road_m: f32,
    pub gap_m: (f32, f32),
    pub cabin_m: (f32, f32),
}

/// A bridge or a causeway: a deck between two low parapets with breaks in
/// them, posts across it, flats either side.
#[derive(Debug, Clone, Deserialize)]
pub struct Causeway {
    pub deck_m: (f32, f32),
    pub deck: String,
    pub parapet: Build,
    pub post: Build,
    pub posts: Span,
    pub hulks: Weighted<String>,
}

impl MapPlan {
    /// What is wrong with it: a list with no weight, a span the wrong way
    /// round, a size not above 0, a theme with no way to place people.
    pub(crate) fn problem(&self) -> Option<String> {
        if self.themes.is_empty() {
            return Some("map.themes: at least one".into());
        }
        if self.sites.0 == 0 || self.sites.0 > self.sites.1 {
            return Some("map.sites: 1 or more, least not above most".into());
        }
        if !(self.most_length_m > 0.0 && self.gap_m > 0.0 && self.most_hostiles > 0) {
            return Some("map: most_length_m, gap_m, most_hostiles above 0".into());
        }
        if !self.themes.values().any(|t| t.weight > 0.0) {
            return Some("map.themes: some weight above 0".into());
        }
        self.themes
            .iter()
            .find_map(|(name, t)| t.problem().map(|p| format!("{name}: {p}")))
    }

    /// Every material name the themes use.
    pub(crate) fn materials(&self) -> Vec<&str> {
        let mut names = vec![self.ground.as_str(), material(&self.blind.build)];
        for t in self.themes.values() {
            names.push(&t.ground);
            names.extend(t.floors.iter().map(|(n, _)| n.as_str()));
            names.extend(t.outer.iter().chain(&t.inner).map(|w| material(&w.build)));
            names.extend(t.cover.iter().filter_map(|(c, _)| match c {
                Cover::Piece { build, .. } => Some(material(build)),
                Cover::Prop(_) => None,
            }));
            names.extend(t.layout.builds().into_iter().map(material));
            if let Generator::Causeway(n) = &t.layout {
                names.push(&n.deck);
            }
        }
        names
    }

    /// Every prop name the themes use.
    pub(crate) fn props(&self) -> Vec<&str> {
        let mut names = Vec::new();
        for t in self.themes.values() {
            names.extend(t.furniture.values().flatten().map(|f| f.prop.as_str()));
            names.extend(t.layout.stock().iter().map(|(p, _)| p.as_str()));
            names.extend(t.cover.iter().filter_map(|(c, _)| match c {
                Cover::Prop(p) => Some(p.as_str()),
                Cover::Piece { .. } => None,
            }));
        }
        names
    }
}

/// The material a build is of.
pub fn material(build: &Build) -> &str {
    match build {
        Build::Wall(m) | Build::Thin(m) | Build::Low(m) | Build::Panel(m, _) => m,
    }
}

impl Generator {
    /// What kind of ground it lays.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Open(_) => "open",
            Self::KillHouse(_) => "cqb",
            Self::Office(_) => "office",
            Self::Home(_) => "home",
            Self::Warehouse(_) => "warehouse",
            Self::Compound(_) => "compound",
            Self::Market(_) => "market",
            Self::Yard(_) => "yard",
            Self::Causeway(_) => "causeway",
        }
    }

    /// The props its numbers name.
    fn stock(&self) -> &[(String, f32)] {
        match self {
            Self::Yard(n) => &n.stock,
            Self::Causeway(n) => &n.hulks,
            _ => &[],
        }
    }

    /// The builds its numbers name.
    fn builds(&self) -> Vec<&Build> {
        match self {
            Self::Open(n) => vec![&n.hedge, &n.wall],
            Self::Office(n) => vec![&n.glass, &n.panel],
            Self::Home(Home { fence, .. }) | Self::Market(Market { fence, .. }) => vec![fence],
            Self::Warehouse(n) => vec![&n.glass],
            Self::Compound(n) => vec![&n.sandbag],
            Self::Causeway(n) => vec![&n.parapet, &n.post],
            Self::KillHouse(_) | Self::Yard(_) => Vec::new(),
        }
    }
}

impl Theme {
    fn problem(&self) -> Option<String> {
        let lists: [(&str, Vec<f32>, bool); 6] = [
            ("floors", self.floors.iter().map(|w| w.1).collect(), false),
            (
                "outer",
                self.outer.iter().map(|w| w.weight).collect(),
                false,
            ),
            (
                "inner",
                self.inner.iter().map(|w| w.weight).collect(),
                false,
            ),
            ("doors", self.doors.iter().map(|w| w.1).collect(), false),
            (
                "archetypes",
                self.archetypes.iter().map(|w| w.1).collect(),
                true,
            ),
            (
                "postures",
                self.postures.iter().map(|w| w.1).collect(),
                true,
            ),
        ];
        for (field, list, needed) in lists {
            if list.iter().any(|w| !(w.is_finite() && *w >= 0.0)) {
                return Some(format!("{field}: weights at least 0"));
            }
            if (needed || !list.is_empty()) && list.iter().sum::<f32>() <= 0.0 {
                return Some(format!("{field}: some weight above 0"));
            }
        }
        let (least, most) = self.size_m;
        let sizes = [least, most];
        if sizes
            .iter()
            .any(|(x, y)| !(x.is_finite() && y.is_finite() && *x > 0.0 && *y > 0.0))
            || most.0 < least.0
            || most.1 < least.1
        {
            return Some("size_m: above 0, least not above most".into());
        }
        if self.hostiles.0 > self.hostiles.1 || self.hostiles.1 == 0 {
            return Some("hostiles: least not above most, most above 0".into());
        }
        if !(0.0..=1.0).contains(&self.patrols) {
            return Some("patrols: 0 to 1".into());
        }
        None
    }
}
