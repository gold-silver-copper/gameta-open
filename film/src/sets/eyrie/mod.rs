//! Two WW2 shots on eyrie's renderer (baked land, raymarched cumulus, a
//! sea of cloud, HDR with bloom and a filmic curve): the Battle of Britain
//! over the south coast, and a bomber stream over the clouds at dawn.

mod air;
mod shots;

/// September 1940: Spitfires and Hurricanes through a Heinkel formation
/// among towering cumulus over the coast. About 14 s.
pub fn battle_of_britain() -> Box<dyn crate::stage::Scene> {
    Box::new(shots::Show::new(shots::Britain::new()))
}

/// 1944: boxes of Fortresses trailing contrails over a sea of cloud at
/// dawn, flak blooming among them. About 16 s.
pub fn bomber_stream() -> Box<dyn crate::stage::Scene> {
    Box::new(shots::Show::new(shots::Stream::new()))
}
