//! The struck, plucked and blown voice ([`voice`]) a modelled instrument
//! plays on. The generic parts come from audio/dsp; what a conga or a saron sounds like lives in
//! `instruments`. Whoever plays a voice mixes it: there is no mix here.

pub mod voice;

pub use voice::{Mode, NoiseLayer, Pass, Patch, Tone, Voice, Wave, m};
