//! Open country: long sightlines broken by hedgerows with gaps, ditches
//! between low banks, dry-stone walls, trees, hay, wrecks and a barn; a
//! way round every line of cover, so flanking matters.

use glam::Vec2;

use super::{Plot, outbuilding};
use crate::{
    content::plan::{Build, Wall},
    map::{
        dice::Roll,
        layout::{Bounds, Form, Spot},
        plot::{Fill, Gap},
        theme::Open,
    },
};

/// How far a hedge's gap reaches either way, and the tries for the things
/// put about the field (m).
const GAP_M: (f32, f32) = (2.2, 3.6);

pub fn lay(plot: &mut Plot, n: Open) -> Option<()> {
    let Open {
        hedges,
        hedge,
        hedge_thick_m,
        ditches,
        walls,
        wall,
        trees,
        hay,
        wrecks,
        barns,
    } = n;
    let b = plot.bounds;
    plot.entry = Vec2::new(b.min.x - 1.5, b.centre().y);
    plot.add_entry(plot.entry);
    plot.add_entry(Vec2::new(b.min.x - 1.5, b.min.y + b.size().y * 0.22));
    plot.add_entry(Vec2::new(b.min.x - 1.5, b.max.y - b.size().y * 0.22));
    plot.keep.push(Bounds::around(
        Vec2::new(b.min.x + 2.0, b.centre().y),
        Vec2::new(4.0, 6.0),
    ));
    // Tactically placed crouch-height earth ridgeline near the west approach
    // so both attacker and defenders get early flanking cover.
    let ridge_x = b.min.x + plot.dice.between(5.0, 8.5);
    let ridge_y = b.centre().y + if plot.dice.chance(0.5) { 4.0 } else { -4.0 };
    let _ = plot.mound(Vec2::new(ridge_x, ridge_y), Vec2::new(1.2, 5.5), 0.85);
    let hedge = Wall::of(hedge, hedge_thick_m);
    for _ in 0..plot.dice.count(hedges) {
        hedgerow(plot, &hedge);
    }
    for _ in 0..plot.dice.count(barns) {
        barn(plot);
    }
    for _ in 0..plot.dice.count(ditches) {
        ditch(plot);
    }
    for _ in 0..plot.dice.count(walls) {
        stone_wall(plot, &wall);
    }
    let kinds = [("tree", trees), ("hay_bale", hay), ("wreck", wrecks)];
    for (kind, span) in kinds {
        for _ in 0..plot.dice.count(span) {
            clump(plot, kind);
        }
    }
    plot.scatter(b, plot.theme.cover_count.0);
    Some(())
}

/// A hedge across the field with gaps, a spot and a beat behind it.
fn hedgerow(plot: &mut Plot, hedge: &Wall) {
    let b = plot.bounds;
    let upright = plot.dice.chance(0.65);
    let along = if upright {
        (b.min.y, b.max.y)
    } else {
        (b.min.x, b.max.x)
    };
    // Not on top of the way in, nor at the very edge.
    let across = if upright {
        plot.dice.between(b.min.x + 8.0, b.max.x - 4.0)
    } else {
        plot.dice.between(b.min.y + 4.0, b.max.y - 4.0)
    };
    let (from, to) = (along.0 + 1.0, along.1 - 1.0);
    let point = |t: f32| {
        if upright {
            Vec2::new(across, t)
        } else {
            Vec2::new(t, across)
        }
    };
    let mut gaps: Vec<Gap> = Vec::new();
    let mut t = from + plot.dice.between(3.0, 7.0);
    while t < to - 3.0 && gaps.len() < 3 {
        let w = plot.dice.between(GAP_M.0, GAP_M.1);
        gaps.push((t, w, Fill::Open));
        t += w + plot.dice.between(5.0, 12.0);
    }
    let behind = if upright {
        Vec2::new(1.2, 0.0)
    } else {
        Vec2::new(0.0, 1.2)
    };
    let foe = Vec2::new(b.min.x - 5.0, b.centre().y);
    for &(g, ..) in &gaps {
        let at = point(g) + behind + if upright { Vec2::Y } else { Vec2::X } * 2.2;
        plot.spots.push(Spot { at, looks: foe });
    }
    plot.beats
        .push((point(from + 1.0) + behind, point(to - 1.0) + behind));
    plot.wall(hedge, point(from), point(to), gaps);
}

/// A drainage ditch: a strip of mud between two low banks of earth.
fn ditch(plot: &mut Plot) {
    let b = plot.bounds;
    let length = plot.dice.between(10.0, 22.0);
    let upright = plot.dice.chance(0.5);
    let size = if upright {
        Vec2::new(4.0, length)
    } else {
        Vec2::new(length, 4.0)
    };
    let Some(at) = plot.free_point(b, size.max_element() * 0.5 + 1.0, size, 0.5) else {
        return;
    };
    let z = (0.0, 0.7);
    let earth = plot.fixtures.berm.material.clone();
    let (bank, step) = if upright {
        (Vec2::new(1.0, length), Vec2::X * 1.5)
    } else {
        (Vec2::new(length, 1.0), Vec2::Y * 1.5)
    };
    for s in [-1.0, 1.0] {
        let bounds = Bounds::around(at + step * s, bank);
        plot.put(bounds, z, &earth, Form::Mound);
    }
    let mid = Bounds::around(at, size);
    plot.out.zones.push((mid, "mud".to_owned()));
    plot.keep.push(mid);
    let looks = Vec2::new(b.min.x - 5.0, at.y);
    plot.spots.push(Spot { at, looks });
    let run = if upright { Vec2::Y } else { Vec2::X } * (length * 0.5 - 1.0);
    plot.beats.push((at - run, at + run));
}

/// A dry-stone wall of a few metres, a spot behind it.
fn stone_wall(plot: &mut Plot, wall: &Build) {
    let b = plot.bounds;
    let (length, thick) = (plot.dice.between(5.0, 12.0), 0.5);
    let upright = plot.dice.chance(0.6);
    let size = if upright {
        Vec2::new(thick, length)
    } else {
        Vec2::new(length, thick)
    };
    let Some(at) = plot.free_point(b, size.max_element() * 0.5 + 1.0, size, 0.8) else {
        return;
    };
    plot.piece(wall, at, size);
    let looks = Vec2::new(b.min.x - 5.0, at.y);
    plot.spots.push(Spot {
        at: at + Vec2::new(size.x * 0.5 + 0.7, 0.0),
        looks,
    });
}

/// A clump of props of a kind in one patch of the field.
fn clump(plot: &mut Plot, kind: &str) {
    let b = plot.bounds;
    let centre = b.point(4.0, plot.dice);
    let count = plot.dice.count((1, 3));
    let patch = Bounds::around(centre, Vec2::new(8.0, 8.0));
    for _ in 0..count {
        let turn = plot.dice.count((0, 3));
        if plot.prop_in(kind, patch, 0.5, turn)
            && let Some(p) = plot.out.props.last().map(|p| p.at)
        {
            let looks = Vec2::new(b.min.x - 5.0, p.y);
            plot.spots.push(Spot {
                at: p + Vec2::new(1.4, 0.3),
                looks,
            });
        }
    }
}

/// A barn in the east of the field: walls, big doors, windows, hay and a
/// partition; its rooms spots too.
fn barn(plot: &mut Plot) -> Option<()> {
    let b = plot.bounds;
    let size = Vec2::new(plot.dice.between(9.0, 13.0), plot.dice.between(6.5, 9.0));
    let east = Bounds {
        min: Vec2::new(b.centre().x, b.min.y),
        max: b.max,
    };
    outbuilding(plot, east, size, (3.0, 8.0), "barn")
}
