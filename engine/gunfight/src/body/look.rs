//! How people look in the data (`appearance.ron`), read by `draw`.

use serde::Deserialize;

/// One of a list's choices: its name and how likely it is.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Shade {
    pub name: String,
    pub likelihood: f32,
}

/// `appearance.ron` (its hair styles are not drawn yet).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Appearances {
    pub skin: Vec<Shade>,
    pub hair_colour: Vec<Shade>,
}

impl Appearances {
    /// What is wrong with it: a list empty, or its likelihoods not adding
    /// up to one.
    pub fn problem(&self) -> Option<String> {
        [("skin", &self.skin), ("hair_colour", &self.hair_colour)]
            .into_iter()
            .find_map(|(name, list)| {
                let total: f32 = list.iter().map(|s| s.likelihood).sum();
                (list.is_empty() || (total - 1.0).abs() > 1e-3)
                    .then(|| format!("{name}: likelihoods add up to {total}, not 1"))
            })
    }
}
