//! The struck, plucked and blown voice ([`voice`]) a modelled instrument
//! plays on, and the buzzing string dsp lacks ([`blocks`]). The generic
//! parts come from audio/dsp; what a conga or a saron sounds like lives in
//! `instruments`. Whoever plays a voice mixes it: there is no mix here.

pub mod blocks;
pub mod voice;

pub use voice::{Mode, NoiseLayer, Pass, Patch, StringLayer, Tone, Voice, Wave, m};
