//! Where people and industry are. Places are real; the points (industry and
//! people, on one scale) are set for balance, and the powers are invented.

use super::{ANATOLIA, DANUBE, EAST, HANSA, IBERIA, ISLES, NORDEN, WEST};

/// name, latitude, longitude, points, first owner
pub type Seat = (&'static str, f32, f32, f32, u8);

pub const CITIES: &[Seat] = &[
    // The Atlantic Republic
    ("Paris", 48.86, 2.35, 6.0, WEST),
    ("Lyon", 45.76, 4.84, 3.0, WEST),
    ("Marseille", 43.35, 5.45, 2.0, WEST),
    ("Bordeaux", 44.84, -0.45, 2.0, WEST),
    ("Toulouse", 43.60, 1.44, 1.0, WEST),
    ("Nantes", 47.22, -1.45, 1.0, WEST),
    ("Rennes", 48.11, -1.68, 1.0, WEST),
    ("Lille", 50.63, 3.06, 3.0, WEST),
    ("Brussels", 50.85, 4.35, 2.0, WEST),
    ("Rotterdam", 51.95, 4.75, 2.0, WEST),
    ("Strasbourg", 48.57, 7.65, 2.0, WEST),
    ("Dijon", 47.32, 5.04, 1.0, WEST),
    ("Zurich", 47.37, 8.54, 1.0, WEST),
    ("Rouen", 49.40, 1.10, 1.0, WEST),
    // The Hanseatic Compact
    ("Hamburg", 53.55, 10.10, 4.0, HANSA),
    ("Berlin", 52.52, 13.40, 5.0, HANSA),
    ("Essen", 51.45, 7.20, 5.0, HANSA),
    ("Frankfurt", 50.11, 8.68, 2.0, HANSA),
    ("Leipzig", 51.34, 12.37, 2.0, HANSA),
    ("Hanover", 52.37, 9.73, 1.0, HANSA),
    ("Stettin", 53.40, 14.55, 1.0, HANSA),
    ("Danzig", 54.30, 18.55, 1.0, HANSA),
    ("Königsberg", 54.70, 20.60, 1.0, HANSA),
    ("Breslau", 51.11, 17.03, 2.0, HANSA),
    ("Posen", 52.41, 16.93, 1.0, HANSA),
    ("Aarhus", 56.15, 9.90, 1.0, HANSA),
    ("Copenhagen", 55.65, 12.30, 2.0, HANSA),
    // The Danubian Crown
    ("Vienna", 48.21, 16.37, 4.0, DANUBE),
    ("Budapest", 47.50, 19.04, 3.0, DANUBE),
    ("Prague", 50.08, 14.44, 2.0, DANUBE),
    ("Munich", 48.14, 11.58, 2.0, DANUBE),
    ("Milan", 45.46, 9.19, 4.0, DANUBE),
    ("Venice", 45.55, 12.10, 1.0, DANUBE),
    ("Florence", 43.77, 11.26, 1.0, DANUBE),
    ("Rome", 41.95, 12.60, 2.0, DANUBE),
    ("Naples", 40.90, 14.40, 1.0, DANUBE),
    ("Bari", 41.00, 16.75, 1.0, DANUBE),
    ("Zagreb", 45.81, 15.98, 1.0, DANUBE),
    ("Belgrade", 44.79, 20.45, 1.0, DANUBE),
    ("Bucharest", 44.43, 26.10, 2.0, DANUBE),
    ("Sofia", 42.70, 23.32, 1.0, DANUBE),
    ("Salonica", 40.75, 22.95, 1.0, DANUBE),
    ("Athens", 38.10, 23.75, 1.0, DANUBE),
    ("Cluj", 46.77, 23.60, 1.0, DANUBE),
    // The Dnieper Directorate
    ("Kiev", 50.45, 30.52, 4.0, EAST),
    ("Moscow", 55.75, 37.62, 5.0, EAST),
    ("Leningrad", 59.80, 30.50, 3.0, EAST),
    ("Kharkov", 49.99, 36.23, 3.0, EAST),
    ("Donbas", 48.10, 38.20, 3.0, EAST),
    ("Odessa", 46.60, 30.60, 1.0, EAST),
    ("Rostov", 47.30, 39.70, 1.0, EAST),
    ("Dnieper Works", 48.45, 35.05, 2.0, EAST),
    ("Minsk", 53.90, 27.57, 1.0, EAST),
    ("Smolensk", 54.78, 32.05, 1.0, EAST),
    ("Warsaw", 52.23, 21.01, 2.0, EAST),
    ("Lvov", 49.84, 24.03, 1.0, EAST),
    ("Vilna", 54.69, 25.28, 1.0, EAST),
    ("Riga", 56.85, 24.30, 1.0, EAST),
    ("Voronezh", 51.67, 39.20, 1.0, EAST),
    ("Nizhny", 56.20, 43.80, 1.0, EAST),
    ("Simferopol", 45.10, 34.10, 1.0, EAST),
    // The small, armed and neutral
    ("London", 51.55, -0.20, 5.0, ISLES),
    ("Birmingham", 52.48, -1.89, 2.0, ISLES),
    ("Manchester", 53.48, -2.24, 2.0, ISLES),
    ("Glasgow", 55.80, -4.10, 1.0, ISLES),
    ("Madrid", 40.42, -3.70, 2.0, IBERIA),
    ("Barcelona", 41.50, 2.05, 2.0, IBERIA),
    ("Lisbon", 38.90, -9.05, 1.0, IBERIA),
    ("Seville", 37.39, -5.90, 1.0, IBERIA),
    ("Bilbao", 43.15, -2.90, 1.0, IBERIA),
    ("Valencia", 39.47, -0.50, 1.0, IBERIA),
    ("Stockholm", 59.33, 17.90, 2.0, NORDEN),
    ("Gothenburg", 57.70, 12.20, 1.0, NORDEN),
    ("Malmo", 55.75, 13.40, 1.0, NORDEN),
    ("Oslo", 59.95, 10.80, 1.0, NORDEN),
    ("Helsinki", 60.35, 24.90, 1.0, NORDEN),
    ("Istanbul", 41.10, 28.70, 2.0, ANATOLIA),
    ("Ankara", 39.93, 32.85, 1.0, ANATOLIA),
    ("Smyrna", 38.45, 27.35, 1.0, ANATOLIA),
    ("Adana", 37.10, 35.30, 1.0, ANATOLIA),
];

/// Each great power's capital, then each neutral's.
pub const CAPITALS: [&str; 8] =
    ["Paris", "Hamburg", "Vienna", "Kiev", "London", "Madrid", "Stockholm", "Ankara"];

/// Armies and barracks beside the common measure: what evens out a bad
/// place on the map.
pub const MIGHT: [f32; 8] = [0.96, 1.0, 1.12, 1.04, 1.0, 1.0, 1.0, 1.0];

/// Latitude and longitude.
type Place = (f32, f32);

/// Waters narrow enough to ferry an army and its bread across.
pub const STRAITS: &[(Place, Place)] = &[
    ((51.10, 1.10), (50.80, 1.80)),   // Dover
    ((55.65, 12.40), (55.65, 13.20)), // the Sound
    ((55.45, 9.60), (55.50, 11.90)),  // the Belts
    ((41.10, 28.90), (41.00, 29.40)), // the Bosporus
    ((40.20, 26.30), (39.90, 26.70)), // the Dardanelles
];
