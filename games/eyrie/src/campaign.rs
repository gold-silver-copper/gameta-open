//! Factions, the territory, and the sorties: a season-by-season war over the
//! valley's nests, food and lift. The alliances are fiction; every tactic
//! they use has a real precedent (see the report): corvids mobbing raptors,
//! skuas robbing gulls until they drop the catch, peregrines stooping on
//! prey, owls hunting at dusk and being mobbed by day.

use crate::flight::Bird;
use crate::flock::Flock;
use crate::scene::Ring;
use crate::sortie::{ENEMY_TEAM, Goal, NEUTRAL_TEAM, PLAYER_TEAM, PREY_TEAM, Role, Sortie};
use crate::species::{self, Species};
use crate::world::{G, RHO, Thermal, World};
use glam::{Vec3, vec3};
use seed::Rng;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Faction {
    Eyries,
    Parliament,
    Salt,
    Dusk,
}

pub const FACTIONS: [Faction; 4] = [
    Faction::Eyries,
    Faction::Parliament,
    Faction::Salt,
    Faction::Dusk,
];

impl Faction {
    pub fn from_index(i: usize) -> Faction {
        FACTIONS.get(i).copied().unwrap_or(Faction::Eyries)
    }

    pub fn name(self) -> &'static str {
        match self {
            Faction::Eyries => "THE HIGH EYRIES",
            Faction::Parliament => "THE BLACK PARLIAMENT",
            Faction::Salt => "THE SALT ACCORD",
            Faction::Dusk => "THE DUSK COURTS",
        }
    }

    pub fn creed(self) -> &'static str {
        match self {
            Faction::Eyries => "Height is everything. Stoop, strike, climb again.",
            Faction::Parliament => "No crow fights alone. Call, pass, and pass again.",
            Faction::Salt => "Every fish in the air is ours. Chase until they drop it.",
            Faction::Dusk => "Silent wings. Strike at dusk; hide from the day.",
        }
    }

    pub fn weakness(self) -> &'static str {
        match self {
            Faction::Eyries => "A missed pass costs height. Eagles are slow to accelerate.",
            Faction::Parliament => "Weak alone and head-on. Calls give you away.",
            Faction::Salt => "Exposed when the chase pulls you inland.",
            Faction::Dusk => "Daylight brings the mob. Open chases are costly.",
        }
    }

    pub fn birds(self) -> &'static [Species] {
        match self {
            Faction::Eyries => &[species::PEREGRINE, species::GOLDEN_EAGLE],
            Faction::Parliament => &[species::CROW, species::RAVEN],
            Faction::Salt => &[species::SKUA],
            Faction::Dusk => &[species::TAWNY_OWL, species::BARN_OWL],
        }
    }

    pub fn colour(self) -> u32 {
        match self {
            Faction::Eyries => 0xE8B04A,
            Faction::Parliament => 0x8A9AD8,
            Faction::Salt => 0x5AD0C8,
            Faction::Dusk => 0xD878C8,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Site {
    pub name: &'static str,
    pub pos: Vec3,
}

/// The twelve places worth fighting over, found in this world.
pub fn sites(world: &World) -> [Site; 12] {
    let wood = |x0: f32, z0: f32| -> Vec3 {
        let mut best = (vec3(x0, 0.0, z0), -1.0f32);
        for i in 0..21 {
            for j in 0..21 {
                let (x, z) = (x0 + (i as f32 - 10.0) * 40.0, z0 + (j as f32 - 10.0) * 40.0);
                let w = world.woodland(x, z) - ((x - x0).abs() + (z - z0).abs()) * 0.0002;
                if w > best.1 {
                    best = (vec3(x, world.height(x, z), z), w);
                }
            }
        }
        best.0
    };
    let at = |x: f32, z: f32| vec3(x, world.surface(x, z), z);
    let mouth = world.mouth();
    let cliff_x = mouth.x + 1300.0;
    let cliff_z = world.coast(cliff_x) - 30.0;
    let west_x = mouth.x - 1500.0;
    let gap_z = world.ridge_line(world.river(world.ridge_z_hint()));
    [
        ("THE EYRIE", world.crag(mouth.x + 700.0)),
        ("BLACK ROOKERY", wood(mouth.x + 150.0, mouth.z - 900.0)),
        ("SKUA LEDGE", at(cliff_x, cliff_z)),
        ("OWL HOLLOW", wood(west_x + 300.0, mouth.z - 700.0)),
        ("RIVER MOUTH", at(mouth.x, mouth.z - 60.0)),
        ("FISHING LANES", world.sea_point(300.0, 600.0)),
        ("LONG MEADOW", at(mouth.x - 700.0, mouth.z - 450.0)),
        ("SUNWARD SLOPE", world.ridge_face(mouth.x - 900.0)),
        ("RIDGE GAP", at(world.river(gap_z), gap_z)),
        ("SEA CLIFFS", at(west_x, world.coast(west_x) - 30.0)),
        ("HIGH MOOR", at(mouth.x + 300.0, gap_z - 900.0)),
        ("NORTH PASS", at(mouth.x - 600.0, gap_z - 1500.0)),
    ]
    .map(|(name, pos)| Site { name, pos })
}

impl World {
    /// A z near the ridge, for finding where the river cuts it.
    pub fn ridge_z_hint(&self) -> f32 {
        self.ridge_line(self.river(self.mouth().z - 1800.0))
    }
}

/// How each sortie is won.
#[derive(Clone, Copy, Debug)]
pub enum Aim {
    Hunt(u32),
    DriveOff,
    Pirate(u32),
    Deliver,
    Escape,
    /// Keep raiders off the nest at the site for this many seconds.
    Defend(f32),
}

#[derive(Clone, Copy, Debug)]
pub enum Start {
    /// High above, with height to spend.
    High,
    /// Low over the site.
    Low,
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub title: &'static str,
    pub season: usize,
    pub brief: &'static str,
    pub aim: Aim,
    pub site: usize,
    /// Where an escape or delivery ends.
    pub to: usize,
    pub foes: Vec<(Species, Role, u8)>,
    pub wingmates: u8,
    pub start: Start,
    pub dusk: f32,
    pub limit: f32,
    pub flock: bool,
}

fn spec(
    title: &'static str,
    season: usize,
    brief: &'static str,
    aim: Aim,
    site: usize,
    foes: Vec<(Species, Role, u8)>,
) -> Spec {
    Spec {
        title,
        season,
        brief,
        aim,
        site,
        to: site,
        foes,
        wingmates: 0,
        start: Start::High,
        dusk: 0.0,
        limit: 300.0,
        flock: false,
    }
}

use species::{
    BARN_OWL, CROW, GOLDEN_EAGLE, GULL, OSPREY, PEREGRINE, PIGEON, RAVEN, RED_KITE, SKUA, TAWNY_OWL,
};

/// How many sorties each faction's war has.
pub const SORTIES: usize = 8;

/// Eight sorties a faction, spring to winter.
pub fn sorties(f: Faction) -> Vec<Spec> {
    match f {
        Faction::Eyries => vec![
            Spec {
                flock: true,
                ..spec(
                    "FIRST STOOP",
                    0,
                    "Pigeons are feeding over the river mouth. You have height. Tuck, stoop, and take two before they reach cover.",
                    Aim::Hunt(2),
                    4,
                    vec![(PIGEON, Role::Prey, 5)],
                )
            },
            spec(
                "RAVENS AT THE EYRIE",
                0,
                "Two ravens are after the eggs on your ledge. Every second one sits over the nest it raids it: keep them off for a hundred seconds, or break them. Strikes and close passes wear down their nerve.",
                Aim::Defend(100.0),
                0,
                vec![(RAVEN, Role::Raider, 2)],
            ),
            spec(
                "THE THERMAL GATE",
                1,
                "A rival falcon is working the thermal over the Sunward Slope. Climb above it and drive it out of the lift.",
                Aim::DriveOff,
                7,
                vec![(PEREGRINE, Role::Rival, 1)],
            ),
            Spec {
                to: 0,
                start: Start::Low,
                ..spec(
                    "CARRY HOME",
                    1,
                    "You have a kill. Bring it to the eyrie. The Parliament's crows will try to make you drop it: keep moving, keep height.",
                    Aim::Deliver,
                    6,
                    vec![(CROW, Role::Mobber, 3)],
                )
            },
            Spec {
                to: 0,
                start: Start::Low,
                ..spec(
                    "THE MOB",
                    2,
                    "Five crows have found you far from home. You cannot fight them all. Reach the eyrie.",
                    Aim::Escape,
                    1,
                    vec![(CROW, Role::Mobber, 5)],
                )
            },
            spec(
                "TALONS LOCKED",
                2,
                "A rival golden eagle has crossed the High Moor. Drive it off. An eagle can meet it feet to feet (F, at a low closing speed) and hold on as you fall together: the first to let go has blinked.",
                Aim::DriveOff,
                10,
                vec![(GOLDEN_EAGLE, Role::Rival, 1)],
            ),
            Spec {
                flock: true,
                ..spec(
                    "THE WINTER LARDER",
                    3,
                    "The cliffs are thin of food. Pigeons are crossing the sea cliffs. Take two before the light goes.",
                    Aim::Hunt(2),
                    9,
                    vec![(PIGEON, Role::Prey, 5)],
                )
            },
            spec(
                "HOLD THE RIDGE",
                3,
                "Winter. A golden eagle of the Parliament's pact and two ravens are taking the ridge. Hold it.",
                Aim::DriveOff,
                8,
                vec![(GOLDEN_EAGLE, Role::Rival, 1), (RAVEN, Role::Mobber, 2)],
            ),
        ],
        Faction::Parliament => vec![
            Spec {
                wingmates: 2,
                ..spec(
                    "RAISE THE ALARM",
                    0,
                    "A red kite is circling the rookery. Call your wingmates (C) and drive it off together: one pass at a time, from behind and above.",
                    Aim::DriveOff,
                    1,
                    vec![(RED_KITE, Role::Rival, 1)],
                )
            },
            Spec {
                to: 1,
                start: Start::Low,
                ..spec(
                    "THE CACHE",
                    0,
                    "You have carrion from the meadow. Bring it to the rookery. Kites rob carriers.",
                    Aim::Deliver,
                    6,
                    vec![(RED_KITE, Role::Rival, 2)],
                )
            },
            Spec {
                to: 1,
                start: Start::Low,
                limit: 120.0,
                ..spec(
                    "PEREGRINE WEATHER",
                    1,
                    "A falcon has seen you over open ground. Get back to the rookery woods. Turn hard when it commits: it cannot follow a crow's turn at its speed.",
                    Aim::Escape,
                    6,
                    vec![(PEREGRINE, Role::Rival, 1)],
                )
            },
            Spec {
                wingmates: 3,
                start: Start::Low,
                ..spec(
                    "OWL IN THE ASH",
                    1,
                    "An owl is roosting near the rookery in daylight. Mob it out.",
                    Aim::DriveOff,
                    3,
                    vec![(BARN_OWL, Role::Rival, 1)],
                )
            },
            spec(
                "ROBBING THE OSPREY",
                2,
                "An osprey is carrying a fish to its nest. Press it until it lets go, then take the fish before it hits the water.",
                Aim::Pirate(1),
                5,
                vec![(OSPREY, Role::Carrier, 1)],
            ),
            Spec {
                to: 1,
                start: Start::Low,
                ..spec(
                    "SKUA ON THE CARRION",
                    2,
                    "Autumn carrion on the meadow, and a skua who wants it. Carry it to the rookery.",
                    Aim::Deliver,
                    6,
                    vec![(SKUA, Role::Rival, 1)],
                )
            },
            Spec {
                to: 1,
                dusk: 0.75,
                start: Start::Low,
                limit: 180.0,
                ..spec(
                    "NIGHT ROOST",
                    3,
                    "Late home in the dusk, and an owl waits low in the ash woods for a bird that shows it its back. You will not hear it. Reach the rookery.",
                    Aim::Escape,
                    3,
                    vec![(TAWNY_OWL, Role::Ambusher, 1)],
                )
            },
            Spec {
                wingmates: 4,
                ..spec(
                    "PARLIAMENT",
                    3,
                    "The High Eyries' eagle has come for the rookery. Call everyone. Drive it off.",
                    Aim::DriveOff,
                    1,
                    vec![(GOLDEN_EAGLE, Role::Rival, 1)],
                )
            },
        ],
        Faction::Salt => vec![
            spec(
                "FIRST THEFT",
                0,
                "A gull is carrying a fish from the lanes. Chase it. Press close until it drops the catch, then take the fish in the air.",
                Aim::Pirate(1),
                5,
                vec![(GULL, Role::Carrier, 1)],
            ),
            Spec {
                to: 2,
                ..spec(
                    "TWO CARRIERS",
                    1,
                    "Two gulls with fish. Take one, leave it at the ledge, and come back for the other.",
                    Aim::Pirate(2),
                    5,
                    vec![(GULL, Role::Carrier, 2)],
                )
            },
            spec(
                "COLONY LEDGE",
                1,
                "A raven is raiding the ledge. Drive it off.",
                Aim::DriveOff,
                2,
                vec![(RAVEN, Role::Mobber, 1)],
            ),
            spec(
                "THE OSPREY",
                2,
                "An osprey carries a heavy fish. It is stronger than a gull. Make it drop.",
                Aim::Pirate(1),
                5,
                vec![(OSPREY, Role::Carrier, 1)],
            ),
            Spec {
                to: 2,
                start: Start::Low,
                ..spec(
                    "THE STORM LANES",
                    2,
                    "Bring your catch to the ledge past a rival skua.",
                    Aim::Deliver,
                    5,
                    vec![(SKUA, Role::Rival, 1)],
                )
            },
            Spec {
                to: 2,
                start: Start::Low,
                limit: 180.0,
                ..spec(
                    "THE RIDGE GAP",
                    3,
                    "The storm has blown you inland, and two ravens have noticed. Back through the gap to the ledge.",
                    Aim::Escape,
                    8,
                    vec![(RAVEN, Role::Mobber, 2)],
                )
            },
            Spec {
                to: 2,
                ..spec(
                    "THREE GULLS",
                    3,
                    "A last run of fish before the winter closes the lanes. Three gulls. Bank what you take at the ledge.",
                    Aim::Pirate(3),
                    5,
                    vec![(GULL, Role::Carrier, 3)],
                )
            },
            spec(
                "SALT WAR",
                3,
                "A peregrine of the Eyries is hunting the colony. Drive it away from the ledge.",
                Aim::DriveOff,
                2,
                vec![(PEREGRINE, Role::Rival, 1)],
            ),
        ],
        Faction::Dusk => vec![
            Spec {
                dusk: 0.8,
                start: Start::Low,
                ..spec(
                    "WOODLAND SILENCE",
                    0,
                    "Dusk over the meadow. Pigeons are going to roost. Glide low and take two.",
                    Aim::Hunt(2),
                    6,
                    vec![(PIGEON, Role::Prey, 4)],
                )
            },
            Spec {
                to: 3,
                start: Start::Low,
                limit: 150.0,
                ..spec(
                    "MOBBED AT DAWN",
                    0,
                    "The sun is up and the crows have found you. Reach the hollow.",
                    Aim::Escape,
                    4,
                    vec![(CROW, Role::Mobber, 4)],
                )
            },
            Spec {
                to: 3,
                dusk: 0.7,
                start: Start::Low,
                ..spec(
                    "THE NEST HOLE",
                    1,
                    "Bring prey to the hollow. A kite is about.",
                    Aim::Deliver,
                    6,
                    vec![(RED_KITE, Role::Rival, 1)],
                )
            },
            Spec {
                dusk: 0.6,
                ..spec(
                    "THE KITE",
                    1,
                    "A red kite is quartering your woods. Drive it off.",
                    Aim::DriveOff,
                    3,
                    vec![(RED_KITE, Role::Rival, 1)],
                )
            },
            Spec {
                dusk: 0.85,
                start: Start::Low,
                ..spec(
                    "DUSK RAID",
                    2,
                    "Last light at the river mouth. Take three.",
                    Aim::Hunt(3),
                    4,
                    vec![(PIGEON, Role::Prey, 6)],
                )
            },
            Spec {
                dusk: 0.75,
                ..spec(
                    "THE ASH ROOST",
                    2,
                    "A rival owl has moved into the hollow's ash trees. No one else will drive it out for you.",
                    Aim::DriveOff,
                    3,
                    vec![(BARN_OWL, Role::Rival, 1)],
                )
            },
            Spec {
                dusk: 0.85,
                start: Start::Low,
                ..spec(
                    "FIRST FROST",
                    3,
                    "The meadow is white and the pigeons are hungry. Take four.",
                    Aim::Hunt(4),
                    6,
                    vec![(PIGEON, Role::Prey, 8)],
                )
            },
            Spec {
                dusk: 0.9,
                ..spec(
                    "THE LONG NIGHT",
                    3,
                    "Ravens have come to the hollow at night for the owlets. Keep them off the nest until the light goes, or drive them off.",
                    Aim::Defend(110.0),
                    3,
                    vec![(RAVEN, Role::Raider, 2)],
                )
            },
        ],
    }
}

const ACES: [&str; 12] = [
    "KESTRA",
    "AQUILON",
    "OLD CORBIE",
    "SABLE",
    "BONXIE",
    "HUSH",
    "TALLOW",
    "GRIMWING",
    "SLATE",
    "MARROW",
    "KITTOCK",
    "UMBER",
];

/// A rival's name, fixed by the world's seed.
pub fn ace_name(seed: u64, k: usize) -> &'static str {
    let mut r = Rng::new(seed ^ (k as u64 * 31));
    ACES.get(r.below(ACES.len())).copied().unwrap_or("RIVAL")
}

/// The speed a species reaches in a full tuck, falling straight down.
pub fn terminal(sp: &Species) -> f32 {
    let (area, ..) = crate::flight::wing_shape(sp, 1.0, 0.0);
    let cda = sp.body_cda + sp.polar().cd_wing * area;
    (2.0 * sp.weight() / (RHO * cda)).sqrt()
}

fn place(world: &World, at: Vec3, agl: f32) -> Vec3 {
    vec3(at.x, world.surface(at.x, at.z) + agl, at.z)
}

/// The soaring lesson's start: inside the column where it stands at this
/// height, flying round it, not at the hill, with the lower ground ahead.
fn thermal_start(world: &World, t: &Thermal) -> (Vec3, f32) {
    let (mut at, mut height) = (vec3(t.x, 0.0, t.z), 0.0);
    // The column leans with height, and the height depends on where it is.
    for _ in 0..4 {
        height = world.surface(at.x, at.z) + 180.0;
        let (cx, cz) = t.centre_at(height, world.wind);
        at = vec3(cx + t.radius * 0.3, 0.0, cz);
    }
    let start = vec3(at.x, height, at.z);
    let ground_ahead = |sign: f32| {
        (1..=8)
            .map(|k| world.surface(at.x, at.z + sign * k as f32 * 40.0))
            .fold(f32::MIN, f32::max)
    };
    let north = ground_ahead(-1.0) <= ground_ahead(1.0);
    (start, if north { 0.0 } else { std::f32::consts::PI })
}

fn heading_to(from: Vec3, to: Vec3) -> f32 {
    let d = to - from;
    d.x.atan2(-d.z)
}

/// What the war gives or costs a sortie: the map has teeth.
#[derive(Clone, Copy, Debug, Default)]
pub struct Support {
    pub wingmates: u8,
    /// Extra starting height from holding the lift sites.
    pub height: f32,
    /// One more defender when another faction holds the site.
    pub reinforced: bool,
}

/// Sites that matter for lift: Sunward Slope, Ridge Gap, High Moor.
const LIFT_SITES: [usize; 3] = [7, 8, 10];

/// Who stands where as this sortie begins.
pub fn support(owners: &[u8; 12], faction: usize, spec: &Spec) -> Support {
    let me = faction as u8;
    let holds = |i: usize| owners.get(i).copied() == Some(me);
    let lift = LIFT_SITES.iter().filter(|i| holds(**i)).count();
    let roost_kin = spec.wingmates > 0 && holds(1) && holds(6);
    let owner = owners.get(spec.site).copied().unwrap_or(9);
    Support {
        wingmates: u8::from(roost_kin),
        height: lift as f32 * 30.0,
        reinforced: owner < 4 && owner != me,
    }
}

pub use crate::territory::{Change, war_turn};

/// Builds a sortie of the campaign in this world.
pub fn build(spec: &Spec, world: World, sp: Species, seed: u64, help: Support) -> Sortie {
    let all = sites(&world);
    let site = all
        .get(spec.site)
        .map(|s| s.pos)
        .unwrap_or(vec3(0.0, 0.0, 0.0));
    let to = all.get(spec.to).map(|s| s.pos).unwrap_or(site);
    let mut rng = Rng::new(seed ^ 0x50_47);
    // The bird comes in from a side that puts the valley behind the site,
    // so the sortie opens on land and not on an empty sea: of eight
    // bearings round from a random one, the one with the highest ground
    // 900 m past the site.
    let a0 = rng.range(0.0, std::f32::consts::TAU);
    let bearing = |k: usize| {
        let a = a0 + k as f32 * std::f32::consts::FRAC_PI_4;
        vec3(a.cos(), 0.0, a.sin())
    };
    let past = |k: usize| {
        let p = site - bearing(k) * 900.0;
        world.height(p.x, p.z)
    };
    let back = bearing(
        (0..8)
            .max_by(|&a, &b| past(a).total_cmp(&past(b)))
            .unwrap_or(0),
    );
    let (start, agl) = match spec.start {
        Start::High => (
            site + back * 320.0,
            if sp.mass < 1.0 && sp.fingers == 0 {
                420.0
            } else {
                260.0
            },
        ),
        Start::Low => (site + back * 120.0, 60.0),
    };
    let agl = agl + help.height;
    let start = place(&world, start, agl);
    let mut player = Bird::new(sp, start, heading_to(start, site), sp.v_best * 1.2);
    if matches!(spec.aim, Aim::Deliver) {
        player.cargo = 0.25;
    }
    let goal = match spec.aim {
        Aim::Hunt(n) => Goal::Hunt(n),
        Aim::DriveOff => Goal::DriveOff,
        Aim::Pirate(n) => Goal::Pirate(n, place(&world, to, 6.0)),
        Aim::Deliver => Goal::Deliver(place(&world, to, 6.0)),
        Aim::Escape => Goal::Escape(place(&world, to, 10.0)),
        Aim::Defend(hold) => Goal::Defend {
            nest: place(&world, site, 6.0),
            hold,
        },
    };
    let centre = place(&world, site, 120.0);
    let mut s = Sortie::new(world, player, goal, centre);
    s.limit = (!matches!(spec.aim, Aim::Defend(_))).then_some(spec.limit);
    s.dusk = spec.dusk;
    if matches!(spec.aim, Aim::Deliver) {
        let catch = s.new_catch(false);
        if let Some(p) = s.actors.get_mut(0) {
            p.carrying = Some(catch);
        }
    }
    if matches!(spec.aim, Aim::Escape | Aim::Deliver) {
        s.arena = (to - site).length() + 900.0;
    }
    for k in 0..spec.wingmates + help.wingmates {
        let off = vec3(
            rng.range(-40.0, 40.0),
            rng.range(-10.0, 10.0),
            rng.range(-40.0, 40.0),
        );
        let h = heading_to(start, site);
        s.add(
            sp,
            Role::Wingmate,
            PLAYER_TEAM,
            ["ARDEN", "CAWLEY", "MOTE", "BRACK"]
                .get(k as usize)
                .copied()
                .unwrap_or("KIN"),
            start + off,
            h,
        );
    }
    let mut named = 0;
    for (n, &(fsp, role, count)) in spec.foes.iter().enumerate() {
        let hostile = !matches!(role, Role::Prey | Role::Carrier);
        let count = count + u8::from(help.reinforced && n == 0 && hostile);
        for c in 0..count {
            let ang = rng.range(0.0, std::f32::consts::TAU);
            let r = match role {
                Role::Prey => rng.range(40.0, 140.0),
                Role::Carrier => rng.range(60.0, 160.0),
                // Raiders come from far off, one after another.
                Role::Raider => 350.0 + 180.0 * f32::from(c) + rng.range(0.0, 60.0),
                _ => rng.range(160.0, 320.0),
            };
            let at = site + vec3(ang.cos() * r, 0.0, ang.sin() * r);
            let height = match role {
                Role::Prey => 85.0,
                Role::Carrier => 130.0,
                _ => rng.range(80.0, 200.0),
            };
            let pos = place(&s.world, at, height);
            let (team, name) = match role {
                Role::Prey => (PREY_TEAM, fsp.name),
                Role::Carrier => (NEUTRAL_TEAM, fsp.name),
                Role::Rival => {
                    named += 1;
                    (ENEMY_TEAM, ace_name(seed, named))
                }
                _ => (ENEMY_TEAM, fsp.name),
            };
            let i = s.add(fsp, role, team, name, pos, ang + 1.6);
            if let Some(a) = s.actors.get_mut(i) {
                a.home = match role {
                    Role::Carrier => {
                        let away = vec3(ang.cos(), 0.0, ang.sin());
                        place(&s.world, site + away * 1600.0, 60.0)
                    }
                    Role::Prey => place(&s.world, site, 0.0),
                    _ => place(&s.world, site, 140.0),
                };
            }
        }
    }
    if spec.flock {
        let mouth = s.world.mouth();
        let home = place(&s.world, vec3(mouth.x, 0.0, mouth.z - 80.0), 70.0);
        s.flock = Some(Flock::new(seed, 900, home));
    }
    s
}

/// The eagle's lesson: flown with an eagle whatever bird was chosen.
pub const GRAPPLE_LESSON: usize = 8;

/// The tutorial: one lesson per technique, each won by doing it.
pub const LESSONS: [(&str, &str); 9] = [
    (
        "GLIDE AND FLAP",
        "Fly through the five rings. Gliding loses height; SPACE flaps, and costs power. Hold SPACE a while for a burst.",
    ),
    (
        "THERMAL",
        "Fly under a cumulus and feel for rising air (AIR + on the panel, gold when it lifts). You start in rising air. Hold A or D until the bird banks about 30 degrees, let go, and repeat, keeping the circle wide: a steep bank sinks. Let go and the bird settles to its best glide. The coach shows where the lift was strongest. Climb 100 m flapping less than a tenth of the time.",
    ),
    (
        "RIDGE LIFT",
        "The wind blows up the ridge's face. Fly along the slope, not over it, close enough to feel it. Follow the coach, and climb 50 m without flapping.",
    ),
    (
        "STOOP",
        "Tuck your wings (hold SHIFT) and dive. Reach the stoop speed, then let go of SHIFT and pull out (S) before the ground does it for you. A tucked wing cannot make the lift for a hard pull-out.",
    ),
    (
        "WINGOVER",
        "Climb steeply with your speed, bank hard over the top, let the nose fall the other way, and dive out: a 180 degree reversal that trades speed for height and back.",
    ),
    (
        "INTERCEPT",
        "A slow lure is flying below you. Do not chase where it is: put your nose on the gold diamond, which is where it will be. Open your talons (F) inside two seconds. After a pass you are told how you missed. Catch it.",
    ),
    (
        "STRIKE",
        "A pigeon is feeding below. Get above it, stoop, and open your talons (F or right mouse) just before contact.",
    ),
    (
        "BREAK",
        "An instructor falcon will attack. When its feet come down it has committed: turn hard across its path, and it cannot match your turn at its speed. Make two of its passes miss, with at least one hard break.",
    ),
    (
        "GRAPPLE",
        "An eagle's trick. Fly up behind the instructor from above, matching its speed (under 7 m/s closing), and hold right mouse or F to lock feet. You will fall and spin together: hold it until you have dropped 30 m and turned once, then let go and pull out before the ground arrives.",
    ),
];

pub fn lesson(k: usize, mut world: World, sp: Species) -> Sortie {
    let mouth = world.mouth();
    let base = vec3(mouth.x - 300.0, 0.0, mouth.z - 500.0);
    match k {
        0 => {
            let start = place(&world, base, 120.0);
            let dir = vec3(0.3, 0.0, -1.0).normalize_or_zero();
            let rings: Vec<Ring> = (0..5)
                .map(|i| {
                    let p = base + dir * (180.0 + i as f32 * 170.0);
                    let h = world.surface(p.x, p.z).max(0.0) + 110.0 - i as f32 * 4.0
                        + if i == 4 { 30.0 } else { 0.0 };
                    Ring {
                        pos: vec3(p.x, h, p.z),
                        normal: dir,
                        radius: 14.0,
                        color: 0xFFD070,
                    }
                })
                .collect();
            let b = Bird::new(sp, start, dir.x.atan2(-dir.z), sp.v_best * 1.2);
            Sortie::new(world, b, Goal::Rings(rings), start)
        }
        1 => {
            // A learner's thermal: the day's best, broad and in its prime.
            let best = world
                .thermals
                .iter_mut()
                .filter(|t| t.vigour() > 0.6)
                .max_by(|a, b| a.strength().total_cmp(&b.strength()));
            let best = best.map(|t| {
                t.radius = t.radius.max(110.0);
                t.peak = t.peak.max(5.0);
                t.age = t.life * 0.25;
                *t
            });
            let (start, heading) = match &best {
                Some(t) => thermal_start(&world, t),
                None => (place(&world, base, 180.0), 0.0),
            };
            let mut b = Bird::new(sp, start, heading, sp.v_best);
            b.vel += world.air(start);
            Sortie::new(world, b, Goal::Soar { gain: 100.0 }, start)
        }
        2 => {
            let face = world.ridge_face(mouth.x - 900.0);
            let start = vec3(face.x - 200.0, face.y + 10.0, face.z);
            let start = vec3(
                start.x,
                start.y.max(world.surface(start.x, start.z) + 40.0),
                start.z,
            );
            let b = Bird::new(sp, start, std::f32::consts::FRAC_PI_2, sp.v_best * 1.1);
            Sortie::new(world, b, Goal::Soar { gain: 50.0 }, start)
        }
        3 => {
            let start = place(&world, base, 650.0);
            let b = Bird::new(sp, start, 0.3, sp.v_best);
            let speed = (terminal(&sp) * 0.62).min(55.0);
            Sortie::new(world, b, Goal::Stoop { speed }, start)
        }
        4 => {
            let start = place(&world, base, 180.0);
            let b = Bird::new(sp, start, 0.3, sp.v_best * 2.2);
            Sortie::new(world, b, Goal::Wingover, start)
        }
        5 => {
            let at = place(&world, base, 90.0);
            let start = place(&world, base + vec3(-90.0, 0.0, 120.0), 170.0);
            let b = Bird::new(sp, start, heading_to(start, at), sp.v_best * 1.2);
            let mut s = Sortie::new(world, b, Goal::Hunt(1), at);
            s.add(PIGEON, Role::Lure, PREY_TEAM, "LURE", at, 1.0);
            s
        }
        6 => {
            let at = place(&world, base, 85.0);
            let start = place(&world, base + vec3(-120.0, 0.0, 160.0), 280.0);
            let b = Bird::new(sp, start, heading_to(start, at), sp.v_best * 1.1);
            let mut s = Sortie::new(world, b, Goal::Hunt(1), at);
            let i = s.add(PIGEON, Role::Prey, PREY_TEAM, "ROCK DOVE", at, 1.0);
            if let Some(a) = s.actors.get_mut(i) {
                a.home = vec3(at.x, 0.0, at.z);
            }
            s
        }
        GRAPPLE_LESSON => {
            let at = place(&world, base, 320.0);
            let heading = 0.3f32;
            let along = vec3(heading.sin(), 0.0, -heading.cos());
            let start = at - along * 45.0 + vec3(0.0, 7.0, 0.0);
            let b = Bird::new(sp, start, heading, sp.v_best * 1.05);
            let mut s = Sortie::new(
                world,
                b,
                Goal::Grapple {
                    fall: 30.0,
                    turns: 1.0,
                },
                at,
            );
            s.limit = Some(180.0);
            s.add(
                GOLDEN_EAGLE,
                Role::Lure,
                PREY_TEAM,
                "INSTRUCTOR",
                at,
                heading,
            );
            s
        }
        _ => {
            let start = place(&world, base, 150.0);
            let b = Bird::new(sp, start, 0.3, sp.v_best * 1.3);
            let mut s = Sortie::new(world, b, Goal::Evade(2), start);
            s.limit = Some(120.0);
            let foe = place(&s.world, base + vec3(200.0, 0.0, -100.0), 330.0);
            s.add(PEREGRINE, Role::Rival, ENEMY_TEAM, "INSTRUCTOR", foe, 0.0);
            s
        }
    }
}

/// Free flight: the valley, its weather, and the birds that live there.
pub fn free_flight(world: World, sp: Species, seed: u64) -> Sortie {
    let mouth = world.mouth();
    let start = place(&world, vec3(mouth.x - 100.0, 0.0, mouth.z - 300.0), 160.0);
    let b = Bird::new(sp, start, 0.0, sp.v_best * 1.2);
    let mut s = Sortie::new(world, b, Goal::Free, start);
    s.arena = 3500.0;
    let mut rng = Rng::new(seed ^ 0xF4EE);
    for k in 0..3 {
        let at = place(
            &s.world,
            start + vec3(rng.range(-900.0, 900.0), 0.0, rng.range(-1200.0, 200.0)),
            200.0,
        );
        s.add(
            RED_KITE,
            Role::Soarer,
            NEUTRAL_TEAM,
            "RED KITE",
            at,
            k as f32,
        );
    }
    for k in 0..2 {
        let at = place(
            &s.world,
            mouth + vec3(rng.range(-300.0, 300.0), 0.0, rng.range(100.0, 500.0)),
            40.0,
        );
        s.add(
            GULL,
            Role::Soarer,
            NEUTRAL_TEAM,
            "HERRING GULL",
            at,
            k as f32,
        );
    }
    for _ in 0..4 {
        let at = place(
            &s.world,
            start + vec3(rng.range(-300.0, 300.0), 0.0, rng.range(-300.0, 300.0)),
            80.0,
        );
        let i = s.add(PIGEON, Role::Prey, PREY_TEAM, "ROCK DOVE", at, 0.0);
        if let Some(a) = s.actors.get_mut(i) {
            a.home = vec3(at.x, 0.0, at.z);
        }
    }
    let home = place(&s.world, vec3(mouth.x, 0.0, mouth.z - 80.0), 70.0);
    s.flock = Some(Flock::new(seed, 1400, home));
    s
}

/// A quick dogfight: you against a named rival over the ridge, until one of
/// you breaks off.
pub fn dogfight(world: World, sp: Species, foe: Species, seed: u64) -> Sortie {
    let face = world.ridge_face(world.mouth().x - 400.0);
    // Both birds start clear of whatever is under their own spot.
    let clear = |w: &World, p: Vec3| {
        let floor = w.surface(p.x, p.z) + w.woodland(p.x, p.z) * 16.0 + 80.0;
        vec3(p.x, p.y.max(floor), p.z)
    };
    let start = clear(&world, vec3(face.x, face.y + 140.0, face.z + 150.0));
    let b = Bird::new(sp, start, 0.0, sp.v_best * 1.3);
    let mut s = Sortie::new(world, b, Goal::DriveOff, start);
    let at = clear(&s.world, start + vec3(260.0, 60.0, -260.0));
    let role = if foe.fingers == 0 || foe.mass > 2.0 {
        Role::Rival
    } else {
        Role::Mobber
    };
    s.add(foe, role, ENEMY_TEAM, ace_name(seed, 1), at, 3.6);
    s.limit = Some(300.0);
    s
}

/// The pull-out radius at the bottom of a dive: R = v^2 / (g (n - 1)).
pub fn pullout_radius(v: f32, n: f32) -> f32 {
    v * v / (G * (n - 1.0).max(0.1))
}
