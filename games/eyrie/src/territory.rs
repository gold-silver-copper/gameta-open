//! Seeded campaign turns, independent of the flight simulation.
use seed::Rng;

/// Which sites touch: the war moves along these.
const NEIGHBOURS: [&[usize]; 12] = [
    &[7, 8, 10],
    &[4, 6, 8],
    &[4, 5, 9],
    &[6, 9, 11],
    &[1, 2, 5, 6],
    &[2, 4, 9],
    &[1, 3, 4, 7],
    &[0, 6, 8],
    &[0, 1, 7, 10, 11],
    &[2, 3, 5],
    &[0, 8, 11],
    &[3, 8, 10],
];

/// A site changing hands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Change {
    pub site: usize,
    pub from: u8,
    pub to: u8,
}

/// One turn of the war, after a sortie: the result lands, then each other
/// faction moves along the map. Fixed by the seed and the turn.
pub fn war_turn(
    seed: u64,
    turn: u32,
    owners: &mut [u8; 12],
    player: usize,
    won: bool,
    site: usize,
) -> Vec<Change> {
    let mut changes = Vec::new();
    let mut rng = Rng::new(seed ^ 0x00BA_771E ^ (u64::from(turn) << 8));
    let set = |owners: &mut [u8; 12], site: usize, to: u8, changes: &mut Vec<Change>| {
        if let Some(o) = owners.get_mut(site)
            && *o != to
        {
            changes.push(Change { site, from: *o, to });
            *o = to;
        }
    };
    let me = player as u8;
    let rivals: Vec<u8> = (0..4u8).filter(|f| *f != me).collect();
    if won {
        set(owners, site, me, &mut changes);
    } else if owners.get(site).copied() == Some(me) && site >= 4 {
        let by = rivals.get(rng.below(rivals.len())).copied().unwrap_or(9);
        set(owners, site, by, &mut changes);
    }
    for f in rivals {
        if rng.unit() > 0.65 {
            continue;
        }
        // A site next to what this faction holds, that is not a home.
        let open: Vec<usize> = (4..12)
            .filter(|&i| {
                owners.get(i).copied() != Some(f)
                    && NEIGHBOURS
                        .get(i)
                        .is_some_and(|n| n.iter().any(|&m| owners.get(m).copied() == Some(f)))
            })
            .collect();
        if let Some(&i) = open.get(rng.below(open.len().max(1))) {
            set(owners, i, f, &mut changes);
        }
    }
    changes
}
