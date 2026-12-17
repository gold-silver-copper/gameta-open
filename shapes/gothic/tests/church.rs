//! What the churches promise of their roofs, over many plans of every class.

use gothic::church::{self, East, Plan, West};
use gothic::stone::{Builder, mat};

/// No roof face lies in a wall's or a gable's face: a roof ends at its
/// gables' inner faces and on its walls, at the east as at the west. Over
/// seeds 1 to 12 of every class, hall churches and aisled ones, halls with
/// two west towers (a roof between them up to the hall's gable), flat east
/// ends and apses all among them.
#[test]
fn no_roof_lies_in_a_gable_or_a_wall() {
    let (mut halls, mut aisled, mut flat, mut apses, mut twin_halls) = (0, 0, 0, 0, 0);
    for seed in 1..=12u32 {
        for p in [
            Plan::cathedral(seed),
            Plan::minster(seed),
            Plan::parish(seed),
        ] {
            if p.hall {
                halls += 1;
                twin_halls += usize::from(p.west != West::Single);
            } else {
                aisled += 1;
            }
            if p.east == East::Flat {
                flat += 1;
            } else {
                apses += 1;
            }
            let mut b = Builder::default();
            church::build(&mut b, &p);
            let kinds: Vec<u8> = b.stone.faces().map(|[v, ..]| v.mat[0]).collect();
            let roof = |k: usize| {
                kinds
                    .get(k)
                    .is_some_and(|m| matches!(*m, mat::ROOF | mat::TILE))
            };
            let wall = |k: usize| {
                kinds
                    .get(k)
                    .is_some_and(|m| matches!(*m, mat::STONE | mat::BRICK))
            };
            // Only a roof against a wall is asked about.
            let other = |x: usize, y: usize| !((roof(x) && wall(y)) || (roof(y) && wall(x)));
            let found = mesh::check::surface_with(&b.stone.corners(), other);
            let fights: Vec<_> = found
                .iter()
                .filter(|f| matches!(f, mesh::check::Fault::Overlap { .. }))
                .collect();
            assert!(
                fights.is_empty(),
                "seed {seed} {}: {} roof faces in walls' faces, the first {}",
                p.sort(),
                fights.len(),
                fights.first().map(|f| f.to_string()).unwrap_or_default()
            );
        }
    }
    assert!(
        halls > 0 && aisled > 0 && flat > 0 && apses > 0 && twin_halls > 0,
        "{halls} {aisled} {flat} {apses} {twin_halls}"
    );
}
