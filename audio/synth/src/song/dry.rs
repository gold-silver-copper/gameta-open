//! A song made dry: what a contact sheet plays against the song as written.

use crate::song::node::{Activity, Node, Prepare, Q, Run, Shape};
use crate::song::resolved::Same;
use std::any::Any;
use std::sync::Arc;

/// The recipe of a node made dry: the recipe it was, and that recipe's `==`.
/// Two dry nodes are the same node only if their recipes are; a dry node is
/// never the node it was made from (a swap from a song to its dry self builds
/// it afresh).
pub(crate) struct DryRecipe {
    pub(crate) inner: Arc<dyn Any + Send + Sync>,
    pub(crate) same: Same,
}

/// The `==` of two dry recipes.
pub(crate) fn same_dry(a: &dyn Any, b: &dyn Any) -> bool {
    match (a.downcast_ref::<DryRecipe>(), b.downcast_ref::<DryRecipe>()) {
        (Some(a), Some(b)) => (a.same)(a.inner.as_ref(), b.inner.as_ref()),
        _ => false,
    }
}

/// An effect left out: input `i` to output `i`, late by the effect's latency
/// (so what is aligned with it stays aligned); outputs past its inputs, and
/// its modulation outputs, silent.
pub(crate) struct Through {
    /// One ring of `late + 1` frames a passed channel.
    rings: Vec<Vec<f32>>,
    at: usize,
}

impl Through {
    pub(crate) fn new(shape: Shape) -> Through {
        let passed = usize::from(shape.audio_in.min(shape.audio_out));
        let len = shape.latency as usize + 1;
        Through {
            rings: (0..passed).map(|_| vec![0.0; len]).collect(),
            at: 0,
        }
    }
}

impl Node for Through {
    fn reset(&mut self) {
        for r in &mut self.rings {
            r.fill(0.0);
        }
        self.at = 0;
    }

    fn run(&mut self, cx: &mut Run<'_>) -> Activity {
        let n = cx.frames();
        let at = self.at;
        let mut sounding = false;
        for (c, ring) in self.rings.iter_mut().enumerate() {
            let input = cx.input(c);
            let mut buf = [0.0f32; Q];
            let len = ring.len().max(1);
            for (i, (y, x)) in buf.iter_mut().zip(input).take(n).enumerate() {
                let w = (at + i) % len;
                if let Some(slot) = ring.get_mut(w) {
                    *slot = *x;
                }
                // (The oldest: what came `len - 1` frames before, this
                // frame's own when the ring is one frame long.)
                if let Some(old) = ring.get((w + 1) % len) {
                    *y = *old;
                }
                sounding |= *y != 0.0 || *x != 0.0;
            }
            let out = cx.output(c);
            for (o, y) in out.iter_mut().zip(buf) {
                *o = y;
            }
        }
        if let Some(r) = self.rings.first() {
            self.at = (at + n) % r.len().max(1);
        }
        // (Its rings are silent once a latency's worth of silence has passed
        // through; until then it advances.)
        let held = self.rings.iter().any(|r| r.iter().any(|x| *x != 0.0));
        if sounding || held {
            Activity::Advance
        } else {
            Activity::Dormant
        }
    }
}

/// The dry node for an effect: its own idea of its dry self, else a
/// [`Through`] of its shape.
pub(crate) fn dry_node(
    bypass: &(dyn Fn(Prepare) -> Option<Box<dyn Node>> + Send + Sync),
    shape: Shape,
    prep: Prepare,
) -> Box<dyn Node> {
    match bypass(prep) {
        Some(n) => n,
        None => Box::new(Through::new(shape)),
    }
}
