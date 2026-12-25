//! The headless frames' times (`scripts/frame-time.sh`): each frame's wall
//! time, its step's and its draw's (the draw waited for on the GPU), the
//! GPU's own time where the adapter has timestamps, and each stage of the
//! step, written as JSON: the median, 95th and 99th percentile and the
//! worst of each, in milliseconds.
//!
//! ```json
//! {"frames": 300, "size": [1280, 800],
//!  "frame_ms": {"median": 3.1, "p95": 4.2, "p99": 4.6, "max": 9.0},
//!  "step_ms": {...}, "draw_ms": {...}, "gpu_ms": {...},
//!  "stages_ms": {"think": {...}, "hands": {...}, ...}}
//! ```

use std::{fmt::Write, path::Path};
use web_time::Instant;

use gunfight_sim::{Stage, world::Stopwatch};

#[derive(Debug, Default)]
pub struct Times {
    frame: Vec<f64>,
    step: Vec<f64>,
    draw: Vec<f64>,
    gpu: Vec<f64>,
    stages: [Vec<f64>; Stage::ALL.len()],
}

impl Times {
    /// A frame begun at `began`, its step done at `stepped`, its draw at
    /// `drawn`; the step's stages as `stopwatch` timed them.
    pub fn add(&mut self, began: Instant, stepped: Instant, drawn: Instant, stopwatch: &Stopwatch) {
        let ms = |a: Instant, b: Instant| b.saturating_duration_since(a).as_secs_f64() * 1e3;
        self.frame.push(ms(began, drawn));
        self.step.push(ms(began, stepped));
        self.draw.push(ms(stepped, drawn));
        for (times, (_, spent)) in self.stages.iter_mut().zip(stopwatch.stages()) {
            times.push(spent.as_secs_f64() * 1e3);
        }
    }

    /// The frame's GPU time, if the adapter gave one.
    pub fn gpu(&mut self, ms: Option<f32>) {
        self.gpu.extend(ms.map(f64::from));
    }

    pub fn write(mut self, path: &Path, [width, height]: [u32; 2]) -> Result<(), String> {
        let mut json = format!(
            "{{\"frames\": {}, \"size\": [{width}, {height}]",
            self.frame.len()
        );
        for (name, times) in [
            ("frame", &mut self.frame),
            ("step", &mut self.step),
            ("draw", &mut self.draw),
            ("gpu", &mut self.gpu),
        ] {
            let _ = write!(json, ", \"{name}_ms\": {}", spread(times));
        }
        json.push_str(", \"stages_ms\": {");
        for (i, (stage, times)) in Stage::ALL.iter().zip(&mut self.stages).enumerate() {
            let comma = if i == 0 { "" } else { ", " };
            let _ = write!(json, "{comma}\"{}\": {}", stage.name(), spread(times));
        }
        json.push_str("}}\n");
        std::fs::write(path, json).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// The median, 95th and 99th percentile and the worst of `times`, as a
/// JSON object (nulls when there are none).
fn spread(times: &mut [f64]) -> String {
    times.sort_by(f64::total_cmp);
    let at = |q: f64| {
        let i = ((times.len().saturating_sub(1)) as f64 * q).round() as usize;
        times
            .get(i)
            .map_or_else(|| "null".to_owned(), |t| format!("{t:.3}"))
    };
    format!(
        "{{\"median\": {}, \"p95\": {}, \"p99\": {}, \"max\": {}}}",
        at(0.5),
        at(0.95),
        at(0.99),
        at(1.0)
    )
}
