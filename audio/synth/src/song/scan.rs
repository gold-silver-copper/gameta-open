//! Scratch: what is next to nothing in a running song, by node and name.
use super::Node;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

pub static ON: AtomicBool = AtomicBool::new(false);
/// (node, its kind, name): the most of them at once, when (s), how often seen.
pub static FOUND: Mutex<BTreeMap<(String, String, String), (usize, f64, usize)>> =
    Mutex::new(BTreeMap::new());

pub fn look(t: u64, id: impl std::fmt::Debug, dormant: bool, node: &dyn Node) {
    if dormant || !ON.load(Ordering::Relaxed) || !(t / 64).is_multiple_of(345) {
        return;
    }
    let Some(held) = node.held() else { return };
    let text = format!("{held:?}");
    let kind: String = text.chars().take_while(|c| c.is_alphanumeric()).collect();
    let mut name = "";
    let mut found: BTreeMap<&str, usize> = BTreeMap::new();
    for word in text.split(|c: char| " ,()[]{}".contains(c)) {
        if let Some(said) = word.strip_suffix(':') {
            name = said;
        } else if word.contains("e-")
            && word.parse::<f64>().is_ok_and(|x| x != 0.0 && x.abs() < f64::from(f32::MIN_POSITIVE))
        {
            *found.entry(name).or_default() += 1;
        }
    }
    let mut all = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    for (name, many) in found {
        let at = all
            .entry((format!("{id:?}"), kind.clone(), name.to_owned()))
            .or_insert((0, 0.0, 0));
        at.2 += 1;
        if many > at.0 {
            (at.0, at.1) = (many, t as f64 / 44_100.0);
        }
    }
}
