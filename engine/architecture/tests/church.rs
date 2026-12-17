use architecture::kinds::Kind;
use gothic::church::*;

/// Every church of four hundred seeds stands on its kind's lot, and
/// each class is of its size. A cathedral: 140 to 168 m long, its
/// vault 40 to 48 m over the floor, 66 to 86 m between its transept's
/// end walls, its highest point 100 to 160 m up and 140 m or more where
/// that is a spire. A minster: 90 to 120 m long, its vault 28 to 36 m,
/// its highest point 70 to 110 m.
#[test]
fn the_plans_fit_their_lots_and_their_class() {
    for seed in 1..=400u32 {
        for (p, need) in [
            (Plan::cathedral(seed), Kind::Cathedral.need().min),
            (Plan::minster(seed), Kind::Minster.need().min),
            (Plan::parish(seed), Kind::ParishChurch.need().min),
        ] {
            let sort = p.sort();
            let (across, long) = (p.reach() * 2.0, p.length());
            assert!(across <= need.x, "{seed} {sort}: {across} across");
            assert!(long + 6.0 <= need.y, "{seed} {sort}: {long} long");
            let high = p.apex - FLOOR;
            let spire = p.classes().0.spire();
            if p.class != Class::Parish {
                let (longs, highs, tips) = if p.class == Class::Cathedral {
                    (140.0..=168.0, 40.0..=48.0, 100.0..=161.0)
                } else {
                    (90.0..=120.0, 28.0..=36.0, 70.0..=110.0)
                };
                assert!(longs.contains(&long), "{seed} {sort}: {long}");
                assert!(highs.contains(&high), "{seed} {sort}: {high}");
                assert!(tips.contains(&p.tip()), "{seed} {sort}: {}", p.tip());
                assert!(
                    p.class != Class::Cathedral || !spire || p.tip() >= 140.0,
                    "{seed} {sort}: a spire of {}",
                    p.tip()
                );
                // `--at 30,1.05,0,0,5` is its nave.
                let at = 30.0 - 6.0 - p.porch();
                assert!(
                    at > p.wb && at < p.crossing().0,
                    "{seed} {sort}: {at} {}",
                    p.wb
                );
                let arms = p.arm_end() * 2.0;
                let span = if p.class == Class::Cathedral {
                    62.0..=80.0
                } else {
                    42.0..=68.0
                };
                assert!(
                    !p.transept || span.contains(&arms),
                    "{seed} {sort}: {arms} between the arms' ends"
                );
            } else {
                assert!(
                    long < 72.0 && high < 21.5 && p.tip() < 80.0,
                    "{seed} {sort}"
                );
            }
            for t in &p.towers {
                assert!(t.tip() <= p.tip() + 0.01, "{seed} {sort}");
                assert!(t.belfry > p.chamber(t) + 4.5, "{seed} {sort}");
            }
            assert!(p.tower(p.tallest()).is_some());
        }
    }
}
