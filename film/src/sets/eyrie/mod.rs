//! Two WW2 shots on eyrie's renderer (baked land, raymarched cumulus, a
//! sea of cloud, HDR with bloom and a filmic curve): the Battle of Britain
//! over the south coast, and a bomber stream over the clouds at dawn.

mod air;
mod bare;
mod gfx;
mod shots;
#[allow(dead_code)]
mod world;
mod zero;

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

/// STUNDE NULL, August 1940: a Heinkel crew's view over the Channel, the
/// white cliffs ahead; Spitfires flash through and the Heinkel beside us
/// falls away burning. About 14 s.
pub fn channel() -> Box<dyn crate::stage::Scene> {
    Box::new(shots::Show::new(zero::Channel::new()))
}

/// STUNDE NULL, July 1943: Hamburg burning, the bomber stream seen from far
/// below, lit orange from beneath, searchlights and flak among them. About 14 s.
pub fn gomorrah() -> Box<dyn crate::stage::Scene> {
    Box::new(shots::Show::new(zero::Gomorrah::new()))
}
