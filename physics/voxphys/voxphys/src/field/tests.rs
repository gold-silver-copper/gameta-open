use super::*;
use voxphys_matter::Voxel;

fn slab(lo: IVec3, hi: IVec3) -> Object {
    let mut o = Object::new(0.03125);
    for z in lo.z..hi.z {
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
            }
        }
    }
    o
}

/// A physical fact: over a flat face the field reads the distance to
/// it, and the normal is the face's.
#[test]
fn a_flat_face_reads_its_distance() {
    let o = slab(IVec3::new(-20, -20, -16), IVec3::new(20, 20, 0));
    let mut shape = Shape::new(BODY);
    for z in [-2.0f32, -1.0, -0.3, 0.0, 0.4, 1.0, 2.0] {
        for (x, y) in [(0.3, -1.7), (7.9, 8.0), (-8.5, 0.0)] {
            let (sep, out) = shape.probe(&o, Vec3::new(x, y, z)).unwrap();
            assert!((sep - z).abs() < 1e-2, "{z}: {sep}");
            assert!(out.distance(Vec3::Z) < 1e-3, "{out}");
        }
    }
}

/// A field made a box of bricks at a time reads the same as one made a
/// brick at a time (what is made when must not change what is met): a
/// ball (its surface put back true to size) and a sheet (thin).
#[test]
fn made_together_or_alone_it_reads_the_same() {
    let mut o = slab(IVec3::new(-20, -20, -12), IVec3::new(20, 20, -11));
    for z in -9..9 {
        for y in -9..9 {
            for x in -9..9 {
                if IVec3::new(x, y, z).as_vec3().length() < 8.5 {
                    o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                }
            }
        }
    }
    for (kind, held) in [(BODY, false), (STILL, true)] {
        let (mut alone, mut together) = (shape(kind, held), shape(kind, held));
        let keys: Vec<IVec3> = boxed(IVec3::splat(-4), IVec3::splat(4)).collect();
        together.make(&o, &keys);
        // Each brick as the box's pass makes it, however far from the
        // matter (`bricks_met`).
        let kernel = Kernel {
            held,
            ..Kernel::new(kind.0, kind.1)
        };
        let all = keys.iter().map(|k| (*k, true)).collect();
        // (Each made alone on rayon's threads: they share nothing.)
        let boxed_pass = build::grids(&o, (IVec3::splat(-4), IVec3::splat(3)), &kernel, all);
        boxed_pass.into_par_iter().for_each(|(key, made)| {
            let alone = build::build(&o, &[key], &kernel)
                .into_iter()
                .next()
                .unwrap()
                .1;
            assert!(same(&made, &alone), "{key}");
        });
        for i in 0..2000 {
            let t = i as f32;
            let p = Vec3::new((t * 0.37).sin(), (t * 0.71).sin(), (t * 0.13).sin()) * 14.0;
            assert_eq!(alone.probe(&o, p), together.probe(&o, p), "{p}");
        }
    }
}

/// What is made of an object averaged `kind` round, held to its voxels
/// or not (`Shape::held`).
fn shape(kind: (f32, bool), held: bool) -> Shape {
    let shape = Shape::new(kind);
    if held { shape.held() } else { shape }
}

fn same(a: &Option<Field>, b: &Option<Field>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => {
            (a.blur == b.blur && a.thin == b.thin && a.faces == b.faces && a.fine == b.fine)
                && (a.shift == b.shift && a.raw == b.raw && a.most_shift == b.most_shift)
                && a.exact == b.exact
        }
        _ => false,
    }
}

/// The same but for a flat surface's shift (`build::layered` puts it back
/// by nothing): the box's pass reads a curvature from where the average
/// levels off, 0.029 of a voxel at most here (measured), so the two may
/// differ by 0.03.
fn alike(a: &Option<Field>, b: &Option<Field>) -> bool {
    let near = |x: &[f32], y: &[f32]| {
        x.len() == y.len() && x.iter().zip(y).all(|(x, y)| (x - y).abs() < 0.03)
    };
    match (a, b) {
        (Some(a), Some(b)) => {
            (a.blur == b.blur && a.thin == b.thin && a.faces == b.faces && a.raw == b.raw)
                && (near(&a.fine, &b.fine) && near(&a.shift, &b.shift))
                && near(&a.most_shift, &b.most_shift)
                && a.exact == b.exact
        }
        _ => same(a, b),
    }
}

/// A small body's fields made over the grids cropped to its matter
/// (`build::crop`) are those made over the whole box: the same ball
/// with two voxels at the box's far corners, out of the ball's fields'
/// reach, holds the grids whole.
#[test]
fn cropped_to_its_matter_it_reads_the_same() {
    let mut ball = Object::new(0.03125);
    for z in -9..9 {
        for y in -9..9 {
            for x in -9..9 {
                if IVec3::new(x, y, z).as_vec3().length() < 7.5 {
                    ball.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
                }
            }
        }
    }
    let mut cornered = ball.clone();
    for c in [IVec3::splat(-45), IVec3::splat(45)] {
        cornered.set(c, Some(Voxel::new(MaterialId(0), 0)));
    }
    let kernel = Kernel::new(BODY.0, BODY.1);
    let all = boxed(IVec3::splat(-4), IVec3::splat(4))
        .map(|k| (k, true))
        .collect();
    let whole = build::grids(&cornered, (IVec3::splat(-4), IVec3::splat(3)), &kernel, all);
    let near = |k: IVec3| k.cmpge(IVec3::splat(-2)).all() && k.cmple(IVec3::ONE).all();
    let mut fields = 0;
    for (key, made) in whole.into_iter().filter(|(k, _)| near(*k)) {
        let alone = build::build(&ball, &[key], &kernel)
            .into_iter()
            .next()
            .unwrap()
            .1;
        assert!(same(&made, &alone), "{key}");
        fields += usize::from(made.is_some());
    }
    assert!(fields > 8, "{fields}");
}

/// A field laid in layers (`build::layered`, the ground's) is the one
/// the box's pass makes (`alike`): the still matter's, of bricks matter
/// throughout, about its top, its bottom and its edge.
#[test]
fn a_field_laid_in_layers_is_the_box_s() {
    let mut o = Object::new(0.03125);
    for z in -2..0 {
        for y in -8..8 {
            for x in -8..8 {
                o.fill(IVec3::new(x, y, z), Voxel::new(MaterialId(0), 0));
            }
        }
    }
    // Its underside as laid, and as the ground's: none.
    for bottomless in [false, true] {
        let mut kernel = Kernel::new(STILL.0, STILL.1);
        (kernel.bottomless, kernel.held) = (bottomless, true);
        let (lo, hi) = (IVec3::new(-8, -2, -4), IVec3::new(-2, 1, 2));
        let wanted = boxed(lo, hi + IVec3::ONE).map(|k| (k, true)).collect();
        let boxed_pass = build::grids(&o, (lo, hi), &kernel, wanted);
        let (mut laid, mut kept) = (0, 0usize);
        for (key, made) in boxed_pass {
            let alone = build::build(&o, &[key], &kernel)
                .into_iter()
                .next()
                .unwrap()
                .1;
            laid += usize::from(build::layered(&o, key, &kernel).is_some());
            assert!(alike(&made, &alone), "{key}");
            kept += 1;
        }
        assert!(
            laid > 20 && kept == 7 * 4 * 7,
            "{laid} laid in layers, {kept} alike"
        );
    }
}

/// A physical fact: a sheet one voxel thick has an inside, its faces
/// where the voxels' faces are, either side.
#[test]
fn a_sheet_one_voxel_thick_has_an_inside() {
    let o = slab(IVec3::new(-20, -20, 0), IVec3::new(20, 20, 1));
    let mut shape = Shape::new(BODY);
    for (z, want) in [(2.0f32, 1.0f32), (1.5, 0.5), (1.0, 0.0), (0.75, -0.25)] {
        let (sep, out) = shape.probe(&o, Vec3::new(0.5, 0.5, z)).unwrap();
        assert!((sep - want).abs() < 0.05, "{z}: {sep}");
        assert!(out.distance(Vec3::Z) < 1e-3, "{out}");
        let (sep, out) = shape.probe(&o, Vec3::new(0.5, 0.5, 1.0 - z)).unwrap();
        assert!((sep - want).abs() < 0.05, "{z} below: {sep}");
        assert!(out.distance(Vec3::NEG_Z) < 1e-3, "{out}");
    }
}

/// A physical fact: the ground goes on under where it was laid. A
/// slab of it half a metre deep at 1/16 m (8 voxels) reads
/// each point's depth under its top, out to as deep as the field
/// reads, and the way out is always up: nothing sunk into it is pushed
/// down through it.
#[test]
fn the_ground_has_no_underside() {
    let mut o = Object::new(0.0625);
    for z in -8..0 {
        for y in -40..40 {
            for x in -40..40 {
                o.set(IVec3::new(x, y, z), Some(Voxel::new(MaterialId(0), 0)));
            }
        }
    }
    // Over the slab (laid in layers) and by its edge (the box's pass).
    let mut shape = Shape::new(STILL).bottomless().held();
    for (x, y) in [(0.3, 0.2), (-37.5, 5.0)] {
        for i in 0..36 {
            let z = 1.0 - i as f32 * 0.5;
            let Some((sep, out)) = shape.probe(&o, Vec3::new(x, y, z)) else {
                continue;
            };
            if x > -30.0 {
                assert!(
                    (sep - z.max(-shape.deepest())).abs() < 0.05,
                    "at {z}: {sep}"
                );
                assert!(out.distance(Vec3::Z) < 1e-3, "at {z}: out {out}");
            }
            assert!(out.z > -1e-3, "at {x}, {z}: out {out}");
        }
    }
}

/// A field kept through edits reads as one made anew: only what is near
/// the changed voxels is forgotten (`stale`, not all its average reads),
/// and what is kept reads within a hundredth of a voxel of the new. A
/// box's face crushed in a layer at a time, a dent along its side, matter
/// folded out by it, and a sheet standing near (thin), each averaging;
/// told the changes (`forget`) or following its log (`follow`).
///
/// (The bricks the points read are made at once by the box's pass, the
/// new shape's afresh each time and the two kept ones' as they lack them,
/// each as made alone: `made_together_or_alone_it_reads_the_same`. Made
/// a brick at a time as each was first probed, each passing over the
/// margin round it alone, the test took 34 s; so, 1 s.)
#[test]
fn an_edited_field_reads_as_one_made_anew() {
    let rock = Some(Voxel::new(MaterialId(0), 0));
    for (kind, held) in [(BODY, false), (STILL, true)] {
        let mut o = slab(IVec3::ZERO, IVec3::new(48, 32, 24));
        for c in boxed(IVec3::new(52, 0, 0), IVec3::new(53, 32, 24)) {
            o.set(c, rock);
        }
        // (Probed about the crushed end, all its fields made first.)
        let points: Vec<Vec3> = (0..40000)
            .map(|i| {
                let t = i as f32;
                let wave = Vec3::new((t * 0.37).sin(), (t * 0.71).sin(), (t * 0.13).sin());
                wave * Vec3::new(16.0, 20.0, 16.0) + Vec3::new(40.0, 16.0, 12.0)
            })
            .collect();
        let mut keys: Vec<IVec3> = points.iter().map(|p| locate(*p).0).collect();
        keys.sort_by_key(|k| k.to_array());
        keys.dedup();
        // (One shape told the changes, one following the object's log.)
        let (mut kept, mut followed) = (shape(kind, held), shape(kind, held));
        followed.sync(&o);
        o.log_from_now();
        kept.make(&o, &keys);
        followed.make(&o, &keys);
        let mut worst = 0.0f32;
        for k in 0..8 {
            let face = boxed(IVec3::new(47 - k, 6, 4), IVec3::new(48 - k, 26, 20));
            let dent = boxed(
                IVec3::new(20 + 2 * k, 31, 8),
                IVec3::new(22 + 2 * k, 32, 16),
            );
            let mut changes: Vec<IVec3> = face.chain(dent).collect();
            for c in &changes {
                o.set(*c, None);
            }
            let folded: Vec<IVec3> =
                boxed(IVec3::new(48, 4 + k, 6), IVec3::new(49, 5 + k, 18)).collect();
            for c in &folded {
                o.set(*c, rock);
            }
            changes.extend(folded);
            kept.forget(&o, &changes, &changes);
            followed.follow(&o);
            o.log_from_now();
            kept.make(&o, &keys);
            followed.make(&o, &keys);
            // (Made anew by the box's pass itself: not a body's fields
            // kept by its form, `formed`.)
            let mut fresh = shape(kind, held);
            for (key, made) in build::build(&o, &keys, &fresh.kernel) {
                fresh.keep(key, made);
            }
            for shape in [&mut kept, &mut followed] {
                for p in &points {
                    match (shape.probe(&o, *p), fresh.probe(&o, *p)) {
                        (Some((a, _)), Some((b, _))) if a.abs().min(b.abs()) < 3.0 => {
                            worst = worst.max((a - b).abs());
                        }
                        (Some((s, _)), None) | (None, Some((s, _))) if s.abs() < 3.0 => {
                            worst = f32::INFINITY;
                        }
                        _ => {}
                    }
                }
            }
        }
        assert!(worst < 0.01, "{kind:?}, held {held}: {worst} voxels apart");
    }
}

/// Nothing passes into anything: a static body's field reads its faces
/// where its voxels are, however coarse and thick. Blocks of 1 m voxels
/// 8 or more voxels deep and high (a building), and a wall 5 voxels thick
/// (at the shooter's 1/16 m, 30 cm of concrete), each probed in front of
/// its face, by its middle and near its edges, from its bottom row to its
/// top: each point a quarter voxel behind the face reads inside, and each
/// a quarter in front within a tenth of a voxel of where it is, its normal
/// the face's (but within half a voxel of an edge, where it turns round
/// it). Averaged 3.5 voxels round and not put back to size (as static
/// bodies and the still matter once were), a point a quarter voxel inside
/// its bottom row read two voxels out, and a block 8 voxels deep and high
/// had no inside at all at a car's nose height, and the wall read its face
/// 0.7 voxels in (`voxphys#12`).
#[test]
fn a_thick_static_block_reads_its_faces_where_its_voxels_are() {
    let blocks = [
        (8, 40, 8),
        (16, 16, 8),
        (16, 16, 16),
        (34, 34, 60),
        (5, 64, 19),
    ];
    for n in blocks.map(|(x, y, z)| IVec3::new(x, y, z)) {
        let mut o = Object::new(1.0);
        for c in boxed(IVec3::ZERO, n) {
            o.set(c, Some(Voxel::new(MaterialId(0), 0)));
        }
        let mut shape = shape(STILL, true);
        let (mut out_by, mut in_by, mut turned) = (0.0f32, f32::MIN, 0.0f32);
        let heights = (0..n.z)
            .map(|z| z as f32 + 0.5)
            .chain([0.25, n.z as f32 - 0.25]);
        for z in heights {
            for y in [0.5 * n.y as f32, 1.5, n.y as f32 - 1.5] {
                let (out, inside) = (Vec3::new(-0.25, y, z), Vec3::new(0.25, y, z));
                let (Some((o_sep, o_n)), Some((i_sep, _))) =
                    (shape.probe(&o, out), shape.probe(&o, inside))
                else {
                    panic!("{n}: nothing read at {y}, {z}");
                };
                out_by = out_by.max((o_sep - 0.25).abs());
                in_by = in_by.max(i_sep);
                // (Within half a voxel of an edge, its normal turns round it.)
                if (1.0..=n.z as f32 - 1.0).contains(&z) {
                    turned = turned.max(o_n.distance(Vec3::NEG_X));
                }
            }
        }
        eprintln!(
            "{n}: a quarter out reads {out_by:.3} off, a quarter in {in_by:.3}, normal {turned:.3} off"
        );
        assert!(in_by < 0.0, "{n}: a quarter voxel in reads {in_by} out");
        assert!(out_by < 0.1, "{n}: a quarter voxel out reads {out_by} off");
        assert!(turned < 0.1, "{n}: the normal {turned} off");
    }
}

/// A static staircase is still read as the slope it samples, held to its
/// voxels: steps a voxel high and 3 or 8 long on a thick base, probed a
/// voxel over the slope along it, read that voxel to within 0.07 of a
/// voxel, its bumps under 0.06 (by the 8-voxel tread's nose the faces
/// bound it 0.05 nearer), the still matter's as a static body's.
#[test]
fn a_static_staircase_reads_as_its_slope() {
    for tread in [3, 8] {
        let mut o = Object::new(1.0);
        for c in boxed(IVec3::new(0, 0, -16), IVec3::new(12 * tread, 24, 14)) {
            if c.z <= c.x / tread {
                o.set(c, Some(Voxel::new(MaterialId(0), 0)));
            }
        }
        let slope = 1.0 / tread as f32;
        let up = Vec3::new(-slope, 0.0, 1.0).normalize();
        for (name, mut shape) in [
            ("still", shape(STILL, true).bottomless()),
            ("static", shape(STILL, true)),
        ] {
            let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
            for i in 0..(4 * 4 * tread) {
                let x = 4.0 * tread as f32 + i as f32 * 0.25;
                // (The slope through the middle of each riser.)
                let on = Vec3::new(x, 12.0, x * slope + 0.5);
                let (sep, _) = shape.probe(&o, on + up).unwrap();
                (lo, hi) = (lo.min(sep), hi.max(sep));
            }
            eprintln!("tread {tread}, {name}: a voxel over the slope reads {lo:.3} to {hi:.3}");
            assert!(
                hi - lo < 0.06,
                "tread {tread}, {name}: bumps of {} voxels",
                hi - lo
            );
            assert!(
                (lo - 1.0).abs() < 0.07 && (hi - 1.0).abs() < 0.07,
                "tread {tread}, {name}"
            );
        }
    }
}
