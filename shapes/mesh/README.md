# mesh

Geometry every generator shares, whatever its vertex looks like: one
indexed `Mesh<V>` for any vertex that says where it is and which way it
faces (`Vertex`), shapes as
wound faces with normals (`cuboid`, `aabb`, `cylinder`, `disc`, `ring`,
`flat`), `lift` for whatever sits on a surface, `cut` for a face where
another covers it (so surfaces that meet never fight for depth), a view's `Frustum`, and
`check`: what is wrong with a mesh, for tests.

```rust
use mesh::check::{self, Fault};

// In a generator's test, over everything it makes:
let tris: Vec<mesh::Tri> = made.corners(); // each triangle's corners: position and normal
assert_eq!(check::surface(&tris), vec![]);                  // nothing fights for depth
for way in check::AROUND {
    assert_eq!(check::backs(&tris, way), vec![]);           // no back shows from that side
}
assert_eq!(check::closed(&one_solid), vec![]);              // a solid has no hole
```

## Guarantees

What a caller may rely on. Each is held by a test in `tests/indexed.rs`,
`tests/shapes.rs` or `tests/check.rs`.

**The mesh**

- `tri` and `quad` add what they are given; `facing` adds a triangle or a
  quad given round either way, wound to face its corners' normals, leaving
  out a corner at the place of the one before it (and what is then less
  than a triangle).
- `join_moved` moves places and turns facings, keeping each facing unit
  and everything else a vertex carries.

**Shapes**

- Every shape is wound counter-clockwise seen from the side its normals
  face, in any frame. `cuboid`, `aabb`, and `cylinder` closed with its
  `disc`s are closed solids wound outward.
- A `disc`'s rim meets the `cylinder` of the same axis and sides corner
  for corner, exactly.
- A point `lift`ed off a surface is far enough off it that the two do not
  fight for depth, near the origin and kilometres from it.

**The checks: none samples, casts a ray or guesses**

- Corners within a tenth of a millimetre of one another (`check::WELD`) are
  one corner. Welded corners are kept as whole numbers of a much finer
  step, and whether a point is inside a solid is counted in whole numbers:
  it has no rounding, and no direction is special (a point straight under
  an edge or a corner is counted once).
- A *solid* is a set of triangles in which every edge is run as often one
  way as the other. A sheet, a box with a face missing and a roof with open
  ends are none, whatever lies round them. One opening is allowed: level
  edges a solid's faces rise from (a box on the ground with no bottom, a
  turret on a roof); the level polygon they go round closes it. A sheet
  sharing an edge with a solid does not stop it being one.

`check::surface(tris)` (and `surface_with`, which leaves out pairs drawn alike):

- reports every pair of triangles that lie in one plane (within
  `check::PLANE`, a millimetre), face the same way and overlap, when over a
  square centimetre (`check::OVERLAP`) of the overlap can be seen. The
  overlap is the polygon the two share, cut and measured, not points tried
  in it; the area reported is right to that square centimetre;
- never reports the part of an overlap whose front is inside a solid:
  under a box standing on it, or deep inside one. The overlap is cut along
  every line where a solid's face crosses the plane in front of it, and
  each piece is counted in or out;
- reports nothing for faces that only touch: a face against another's
  back, a shared edge, faces that meet along a line, a wall's two sides, a
  face `lift`ed off another;
- reports each triangle that is not finite (or over `check::FAR`, 100 km,
  from the origin), has no area, or is wound against the normals its
  corners carry.

`check::backs(tris, toward)`:

- reports every triangle whose back a viewer far off, looking along
  `toward`, would see: the triangle less everything nearer the viewer,
  as polygons, when over a square centimetre of the view is left. A face
  wound the wrong way, a sheet drawn from one side only and a roof wound
  downward are all found this way; a sheet with its other side in its own
  plane shows none, and backs in one place all show (one does not hide
  another).

`check::closed(tris)`:

- reports every edge that is not shared by exactly two triangles running
  it opposite ways (a hole, or a triangle wound against its neighbours),
  and, when there is none, every piece whose volume is not positive (wound
  inward, or holding nothing). The volume is summed in whole numbers, so
  its sign is exact.

All three return the same faults in the same order every run, never panic,
take a face of any size (each is kept in a grid whose cells are wider than
it, at most two cells along each axis, so a face kilometres wide costs what
a small one does and memory grows with the count of faces alone), and are
fast enough to run over every building a generator makes in its
tests (the largest of twelve cathedrals, 573,000 triangles: about 3 s for
`surface_with` leaving out pairs drawn alike, about 3 s a side for `backs`,
on one core of the measuring machine, 2026-11-14).

**What they do not promise**

- A solid thinner than 2 mm on a fighting pair does not hide it: what
  counts as in front of a plane starts 2 mm off it.
- A sheet whose every edge is also an edge of a solid joins that solid and
  the whole counts as none, so an overlap it hides is reported.
- `closed` reports a hollow inside a solid (a piece wound inward): check
  such shells apart.
- `backs` looks from far off along one direction. A back that can be seen
  only from close by, or only looking up, needs that direction asked for.
