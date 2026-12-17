//! A small neural network that really learns: gradient descent for copying
//! examples (the rivals' read of how you fly), mutation and crossover for
//! evolving a population (the aces). Small enough to run dozens per frame,
//! and saved as plain text so the game remembers.

use seed::Rng;

#[derive(Clone)]
struct Layer {
    inputs: usize,
    /// One row per output neuron: `inputs` weights, then a bias.
    weights: Vec<f32>,
}

impl Layer {
    fn row_len(&self) -> usize {
        self.inputs + 1
    }

    fn forward(&self, input: &[f32]) -> Vec<f32> {
        let mut out = Vec::new();
        self.forward_into(input, &mut out);
        out
    }

    /// Writes the outputs into `out`, reusing its memory.
    fn forward_into(&self, input: &[f32], out: &mut Vec<f32>) {
        out.clear();
        out.extend(self.weights.chunks_exact(self.row_len()).map(|row| {
            // Missing inputs count as 0, so a short `input` simply stops early.
            let sum: f32 = row
                .iter()
                .take(self.inputs)
                .zip(input)
                .map(|(w, x)| w * x)
                .sum();
            let bias = row.last().copied().unwrap_or(0.0);
            (sum + bias).tanh()
        }));
    }
}

/// Reusable memory for [`Brain::think_into`], so thinking every frame does
/// not allocate. Keep one per caller.
#[derive(Clone, Default)]
pub struct Scratch {
    a: Vec<f32>,
    b: Vec<f32>,
}

/// A fully connected network with tanh activations: outputs are in -1.0..1.0.
#[derive(Clone)]
pub struct Brain {
    layers: Vec<Layer>,
}

impl Brain {
    /// `layout` lists the layer sizes, inputs first: `&[6, 12, 2]`. Each
    /// layer's weights start uniform in `-scale..scale`. With hundreds of
    /// inputs, -1..1 saturates tanh and the network cannot learn; a scale
    /// near `1.0 / (inputs as f32).sqrt()` keeps it responsive.
    pub fn scaled(layout: &[usize], seed: u64, scale: f32) -> Brain {
        let mut rng = Rng::new(seed);
        let layers = layout
            .windows(2)
            .filter_map(|pair| match pair {
                [inputs, outputs] => Some(Layer {
                    inputs: *inputs,
                    weights: (0..(inputs + 1) * outputs)
                        .map(|_| rng.range(-scale, scale))
                        .collect(),
                }),
                _ => None,
            })
            .collect();
        Brain { layers }
    }

    /// Runs the network. Missing inputs count as 0.
    pub fn think(&self, input: &[f32]) -> Vec<f32> {
        let mut values = input.to_vec();
        for layer in &self.layers {
            values = layer.forward(&values);
        }
        values
    }

    /// The same as [`Brain::think`], without allocating once `scratch` has
    /// grown to fit. The result borrows `scratch`.
    pub fn think_into<'a>(&self, input: &[f32], scratch: &'a mut Scratch) -> &'a [f32] {
        let Scratch { a, b } = scratch;
        a.clear();
        a.extend_from_slice(input);
        for layer in &self.layers {
            layer.forward_into(a, b);
            std::mem::swap(a, b);
        }
        a
    }

    /// Every layer's values for `input`: the inputs first (padded or cut to
    /// the layout), then each layer's outputs, so the last entry is what
    /// `think` returns. For drawing what a network is thinking.
    pub fn activations(&self, input: &[f32]) -> Vec<Vec<f32>> {
        let mut first = input.to_vec();
        first.resize(self.layers.first().map_or(input.len(), |l| l.inputs), 0.0);
        let mut all = vec![first];
        for layer in &self.layers {
            let next = all
                .last()
                .map(|values| layer.forward(values))
                .unwrap_or_default();
            all.push(next);
        }
        all
    }

    /// The layer sizes, inputs first, as given to [`Brain::scaled`].
    pub fn layout(&self) -> Vec<usize> {
        let outputs = self.layers.iter().map(|l| l.weights.len() / l.row_len());
        self.layers
            .first()
            .map(|l| l.inputs)
            .into_iter()
            .chain(outputs)
            .collect()
    }

    /// One step of gradient descent toward `target`, for learning from
    /// examples, such as by watching the player. A `rate` near 0.05 is sensible.
    pub fn learn(&mut self, input: &[f32], target: &[f32], rate: f32) {
        let activations = self.activations(input);
        let values = activations.last().cloned().unwrap_or_default();
        // The error at the outputs, walked backwards through the layers.
        let mut error: Vec<f32> = values
            .iter()
            .zip(target)
            .map(|(out, want)| (want - out) * (1.0 - out * out))
            .collect();
        for (i, layer) in self.layers.iter_mut().enumerate().rev() {
            let mut before = activations.get(i).cloned().unwrap_or_default();
            before.resize(layer.inputs, 0.0);
            let mut back = vec![0.0; layer.inputs];
            let row_len = layer.row_len();
            for (row, e) in layer.weights.chunks_exact_mut(row_len).zip(&error) {
                for (b, (w, x)) in back.iter_mut().zip(row.iter_mut().zip(&before)) {
                    *b += *e * *w;
                    *w += rate * *e * *x;
                }
                if let Some(bias) = row.last_mut() {
                    *bias += rate * *e;
                }
            }
            error = back
                .iter()
                .zip(&before)
                .map(|(b, x)| b * (1.0 - x * x))
                .collect();
        }
    }

    /// Random changes, for evolution. `amount` near 0.1 is sensible.
    pub fn mutate(&mut self, rng: &mut Rng, amount: f32) {
        for w in self.layers.iter_mut().flat_map(|l| l.weights.iter_mut()) {
            if rng.unit() < 0.3 {
                *w += rng.range(-amount, amount) * 3.0;
            }
        }
    }

    /// A child with weights taken from either parent. Same layout required.
    pub fn crossover(&self, other: &Brain, rng: &mut Rng) -> Brain {
        let mut child = self.clone();
        let theirs = other.layers.iter().flat_map(|l| l.weights.iter());
        for (w, o) in child
            .layers
            .iter_mut()
            .flat_map(|l| l.weights.iter_mut())
            .zip(theirs)
        {
            if rng.unit() < 0.5 {
                *w = *o;
            }
        }
        child
    }

    /// Saves as one line of text per layer.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        for layer in &self.layers {
            text.push_str(&layer.inputs.to_string());
            for w in &layer.weights {
                text.push(' ');
                text.push_str(&w.to_string());
            }
            text.push('\n');
        }
        text
    }

    /// Loads what `to_text` wrote. None if it is damaged.
    pub fn from_text(text: &str) -> Option<Brain> {
        let mut layers = Vec::new();
        for line in text.lines() {
            let mut fields = line.split_whitespace();
            let inputs: usize = fields.next()?.parse().ok()?;
            // A saved network with NaN or infinite weights would think nothing but NaN.
            let weights: Vec<f32> = fields
                .map(|f| f.parse::<f32>().ok().filter(|w| w.is_finite()))
                .collect::<Option<_>>()?;
            let row_len = inputs.checked_add(1)?;
            if weights.is_empty() || !weights.len().is_multiple_of(row_len) {
                return None;
            }
            layers.push(Layer { inputs, weights });
        }
        // Each layer must read exactly what the one before it writes.
        let joined = layers.windows(2).all(|w| match w {
            [a, b] => a.weights.len() / a.row_len() == b.inputs,
            _ => false,
        });
        (joined && !layers.is_empty()).then_some(Brain { layers })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XOR: [([f32; 2], f32); 4] = [
        ([-1.0, -1.0], -1.0),
        ([-1.0, 1.0], 1.0),
        ([1.0, -1.0], 1.0),
        ([1.0, 1.0], -1.0),
    ];

    fn xor_error(brain: &Brain) -> f32 {
        XOR.iter()
            .map(|(input, want)| (brain.think(input).first().copied().unwrap_or(0.0) - want).abs())
            .sum()
    }

    #[test]
    fn a_saved_brain_with_non_finite_weights_is_refused() {
        assert!(Brain::from_text("2 0.5 -0.25 0.1").is_some());
        for bad in ["NaN", "inf", "-inf"] {
            assert!(
                Brain::from_text(&format!("2 0.5 {bad} 0.1")).is_none(),
                "{bad}"
            );
        }
    }

    #[test]
    fn gradient_descent_learns_xor() {
        let mut brain = Brain::scaled(&[2, 6, 1], 3, 1.0);
        let before = xor_error(&brain);
        for _ in 0..4000 {
            for (input, want) in XOR {
                brain.learn(&input, &[want], 0.05);
            }
        }
        let after = xor_error(&brain);
        assert!(
            after < 0.4 && after < before,
            "error went from {before} to {after}"
        );
    }

    #[test]
    fn activations_match_think_and_weights() {
        let brain = Brain::scaled(&[3, 5, 2], 9, 1.0);
        let input = [0.5, -0.25];
        let layers = brain.activations(&input);
        assert_eq!(
            layers.iter().map(Vec::len).collect::<Vec<_>>(),
            brain.layout()
        );
        assert_eq!(layers.last(), Some(&brain.think(&input)));
        let mut scratch = Scratch::default();
        assert_eq!(
            brain.think_into(&input, &mut scratch),
            brain.think(&input).as_slice()
        );
        // Hidden neuron 0 by hand, from the first layer's weights (one row
        // per output neuron: a weight per input, then the bias).
        let w = brain
            .layers
            .first()
            .map_or(&[][..], |l| l.weights.as_slice());
        let sum: f32 = w
            .iter()
            .zip([0.5, -0.25, 0.0, 1.0])
            .map(|(w, x)| w * x)
            .sum();
        let hidden = layers
            .get(1)
            .and_then(|h| h.first())
            .copied()
            .unwrap_or(9.0);
        assert!((sum.tanh() - hidden).abs() < 1e-6);
    }

    #[test]
    fn evolution_improves_and_text_round_trips() {
        let mut rng = Rng::new(11);
        let mut best = Brain::scaled(&[2, 6, 1], 5, 1.0);
        let start = xor_error(&best);
        for _ in 0..3000 {
            let mut child = best.clone();
            child.mutate(&mut rng, 0.1);
            if xor_error(&child) <= xor_error(&best) {
                best = child;
            }
        }
        assert!(xor_error(&best) < start * 0.5);
        let loaded = Brain::from_text(&best.to_text());
        assert!(loaded.is_some_and(|b| (xor_error(&b) - xor_error(&best)).abs() < 0.001));
    }

    /// Small starting weights keep a wide layer off tanh's flat ends: with
    /// 400 inputs all at 1, no hidden neuron saturates.
    #[test]
    fn a_wide_layer_started_small_does_not_saturate() {
        let brain = Brain::scaled(&[400, 16, 2], 7, 0.05);
        let all = brain.activations(&[1.0; 400]);
        let hidden = all.get(1).map_or(&[][..], Vec::as_slice);
        assert_eq!(hidden.len(), 16);
        assert!(hidden.iter().all(|h| h.abs() < 0.99), "{hidden:?}");
    }
}
