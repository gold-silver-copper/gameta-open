//! A spacetime diagram the relativity lenses draw on: place across (metres), time up (as the
//! distance light goes in it, ct), the Earth's axes square, a moving frame's axes leaning in
//! by its speed (its time axis the ship's own path x = βct, its place axis the line of its
//! "now", ct = βx). Every mark is placed from the model's numbers.

use crate::kit;
use crate::phys::constants::LIGHT;
use crate::units::*;
use crate::{Anchor, Stage, ink};

/// The diagram's corner (the event x = 0, t = 0) on the stage, and its size: `reach` metres
/// of place across and of ct up fill `size` stage units.
#[derive(Clone, Copy)]
pub struct Diagram {
    pub origin: [f32; 2],
    pub size: f32,
    pub reach: Q<Metre>,
}

impl Diagram {
    /// Where the event at place `x` and time `t` stands on the stage.
    pub fn at(&self, x: Q<Metre>, t: Q<Second>) -> [f32; 2] {
        let ct = (LIGHT * t).to::<Metre>();
        let k = self.size / self.reach.value() as f32;
        [
            self.origin[0] + k * x.value() as f32,
            self.origin[1] - k * ct.value() as f32,
        ]
    }
    /// The Earth's axes, with a tick every `tick` of place and of ct, and light's path from
    /// the corner (at 45°).
    pub fn axes(&self, stage: &mut Stage, tick: Q<Metre>) {
        let o = self.origin;
        let s = self.size;
        stage.arrow(o, [o[0] + s, o[1]], kit::pen::LINE, ink::COOL, 0.9, 0.);
        stage.arrow(o, [o[0], o[1] - s], kit::pen::LINE, ink::COOL, 0.9, 0.);
        stage.tag(
            [o[0] + s + 0.02, o[1] + 0.01],
            "x",
            ink::COOL,
            Anchor::Start,
        );
        stage.tag([o[0] - 0.01, o[1] - s - 0.02], "ct", ink::COOL, Anchor::End);
        let n = (self.reach.value() / tick.value()).floor() as usize;
        let k = s / self.reach.value() as f32;
        for i in 1..=n.min(20) {
            let d = k * (i as f64 * tick.value()) as f32;
            stage.line(
                [o[0] + d, o[1] - 0.008],
                [o[0] + d, o[1] + 0.008],
                kit::pen::HAIR,
                ink::COOL,
                0.8,
                0.,
            );
            stage.line(
                [o[0] - 0.008, o[1] - d],
                [o[0] + 0.008, o[1] - d],
                kit::pen::HAIR,
                ink::COOL,
                0.8,
                0.,
            );
        }
        stage.line(o, [o[0] + s, o[1] - s], kit::pen::HAIR, ink::GOLD, 0.5, 0.);
    }
    /// A frame moving at `beta` (a share of light's): its time axis along x = β·ct, its place
    /// axis along ct = β·x, each as far as the diagram reaches.
    pub fn moving_axes(&self, stage: &mut Stage, beta: f64, color: crate::Rgb) {
        let o = self.origin;
        let s = self.size;
        let b = beta as f32;
        let time_end = [o[0] + s * b, o[1] - s];
        let place_end = [o[0] + s, o[1] - s * b];
        stage.arrow(o, time_end, kit::pen::LINE, color, 0.9, 0.);
        stage.arrow(o, place_end, kit::pen::LINE, color, 0.9, 0.);
        stage.tag(
            [time_end[0] + 0.01, time_end[1] - 0.01],
            "ct′",
            color,
            Anchor::Start,
        );
        stage.tag(
            [place_end[0] + 0.02, place_end[1]],
            "x′",
            color,
            Anchor::Start,
        );
    }
}
