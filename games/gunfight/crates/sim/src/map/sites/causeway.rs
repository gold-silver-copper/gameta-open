//! A bridge or a causeway: a deck running east between two low parapets,
//! hulks left on it and sandbag posts across it, and the flats either side
//! a body can drop to through a break. The deck is quick and watched; the
//! flats are slow, bare and out of most of its sight.

use glam::Vec2;

use super::Plot;
use crate::{
    content::plan::Wall,
    map::{
        dice::Roll,
        layout::{Bounds, Spot},
        plot::{Fill, Gap},
        theme::Causeway,
    },
};

pub fn lay(plot: &mut Plot, n: &Causeway) -> Option<()> {
    let b = plot.bounds;
    let wide = plot.dice.between(n.deck_m.0, n.deck_m.1).min(b.size().y - 6.0);
    let middle = b.centre().y + plot.dice.between(-1.5, 1.5);
    let deck = Bounds {
        min: Vec2::new(b.min.x, middle - wide * 0.5),
        max: Vec2::new(b.max.x, middle + wide * 0.5),
    };
    plot.out.zones.push((deck, n.deck.clone()));
    plot.entry = Vec2::new(b.min.x - 1.5, middle);
    plot.add_entry(plot.entry);
    plot.add_entry(Vec2::new(b.max.x + 1.5, middle));
    plot.add_entry(Vec2::new(b.min.x - 1.5, b.min.y + 1.5));
    plot.add_entry(Vec2::new(b.min.x - 1.5, b.max.y - 1.5));
    let parapet = Wall::of(n.parapet.clone(), 0.3);
    for (y, out) in [(deck.min.y, -1.0), (deck.max.y, 1.0)] {
        // Breaks either side are never opposite one another by rule.
        let mut gaps: Vec<Gap> = Vec::new();
        let mut x = b.min.x + plot.dice.between(5.0, 13.0);
        while x < b.max.x - 4.0 {
            let w = plot.dice.between(1.6, 3.0);
            gaps.push((x, w, Fill::Open));
            // Under the break, on the flats, looking up at it.
            plot.spots.push(Spot {
                at: Vec2::new(x + 2.6, y + out * 1.2),
                looks: Vec2::new(b.min.x - 5.0, y + out * 2.0),
            });
            x += w + plot.dice.between(8.0, 15.0);
        }
        plot.wall(&parapet, Vec2::new(b.min.x, y), Vec2::new(b.max.x, y), gaps);
        let off = y + out * 2.6;
        plot.beats.push((Vec2::new(b.min.x + 3.0, off), Vec2::new(b.max.x - 3.0, off)));
    }
    let looks = Vec2::new(b.min.x - 10.0, middle);
    let posts = plot.dice.count(n.posts).max(1);
    for i in 0..posts {
        // Half across the deck, from one parapet or the other in turn.
        let t = (f32::from(i) + 0.6) / f32::from(posts);
        let x = b.min.x + b.size().x * t + plot.dice.between(-1.5, 1.5);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let long = wide * 0.42;
        let at = Vec2::new(x, middle + side * (wide * 0.5 - long * 0.5 - 0.4));
        plot.piece(&n.post, at, Vec2::new(0.6, long));
        for y in [-0.25, 0.25] {
            plot.spots.push(Spot { at: at + Vec2::new(1.0, long * y), looks });
        }
    }
    for _ in 0..posts + 1 {
        let hulks = n.hulks.iter().map(|(p, w)| (p, *w));
        let Some(kind) = plot.dice.by_weight(hulks) else {
            break;
        };
        let turn = plot.dice.count((0, 1)) * 2;
        if plot.prop_in(kind, deck.grown(0.8), 1.0, turn)
            && let Some(at) = plot.out.props.last().map(|p| p.at)
        {
            plot.spots.push(Spot { at: at + Vec2::new(2.9, 0.0), looks });
        }
    }
    // The flats: a bank or two to lie behind, and the theme's own cover.
    for _ in 0..3 {
        let size = Vec2::new(plot.dice.between(1.0, 1.4), plot.dice.between(2.4, 3.6));
        if let Some(at) = plot.free_point(b, 2.4, size, 0.8) {
            let _ = plot.mound(at, size, 0.85);
        }
    }
    let _ = plot.prop_in("barrel", deck.grown(-0.6), 0.7, 0);
    let count = plot.dice.count(plot.theme.cover_count);
    plot.scatter(b, count);
    Some(())
}
