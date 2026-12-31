//! The real Earth, from the kit's embedded maps, as the simulation asks for it.

use crate::sim::{Ground, Land};
use board::earth;
use std::sync::{Arc, OnceLock};

struct Europe;

/// The rivers wide enough to stop an army, as Natural Earth names them.
const GREAT_RIVERS: [&str; 22] = [
    "Rhine", "Danube", "Elbe", "Oder", "Vistula", "Dnieper", "Dniester", "Don", "Volga", "Loire", "Rhône", "Seine", "Garonne",
    "Po", "Ebro", "Tagus", "Daugava", "Neman", "Tisza", "Sava", "Meuse", "Prut",
];

impl Ground for Europe {
    fn height(&self, lat: f32, lon: f32) -> f32 {
        earth::elevation(f64::from(lat), f64::from(lon)) as f32
    }

    fn dry(&self, lat: f32, lon: f32) -> bool {
        earth::is_land(f64::from(lat), f64::from(lon))
    }

    fn rivers(&self) -> Vec<Vec<(f32, f32)>> {
        great_rivers().map(|r| r.path.points().map(|(a, b)| (a as f32, b as f32)).collect()).collect()
    }
}

/// The rivers that count, for the map to draw.
pub fn great_rivers() -> impl Iterator<Item = &'static earth::River> {
    earth::earth().rivers.iter().filter(|r| {
        GREAT_RIVERS.iter().any(|g| r.name.eq_ignore_ascii_case(g))
            && r.path.points().next().is_some_and(|(lat, lon)| (33.0..64.0).contains(&lat) && (-13.0..50.0).contains(&lon))
    })
}

/// The one land of the game, made once.
pub fn land() -> Result<Arc<Land>, String> {
    static MADE: OnceLock<Result<Arc<Land>, String>> = OnceLock::new();
    MADE.get_or_init(|| Land::build(&Europe).map(Arc::new)).clone()
}
