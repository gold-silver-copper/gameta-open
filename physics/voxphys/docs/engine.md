# The engine

How voxphys works, and why. The code cites this document by section
number (`docs/engine.md` §7), so the sections keep their numbers.

It began as section 2 of the top-down shooter's architecture document
(`docs/one-truth.md` there), the plan for a physics of its own to replace
avian. What is here is the part about the engine; the game's own parts
(what it deleted, its stages and gates, its frame budget) stayed behind.

## 1. In one page

Everything is voxel matter. There is no collider, no shape kept beside the
voxels, and no second copy of the world for the physics: a body is a
`voxphys_matter::Object` placed by a pose, the same object rays walk and
damage edits. Each step the engine:

- moves the bodies, each an object of voxels;
- finds where two objects' voxels touch: one object's surface voxels, as
  sample points, read against a smoothed "inside-ness" field of the
  other, so the normal comes from the field's slope, a voxel ball rolls
  and a stepped ramp acts as a slope (§3);
- reduces each touching patch to a few contact points (§3);
- solves contacts and joints together with Box2D v3's soft step: twelve
  substeps, warm started, with relax passes; joints sprung back together
  in the velocity solve, overlap pushed out as a pseudo-velocity that
  moves positions and is never motion, carried by the joints to what they
  join (§4, §5);
- caps each contact's push at what the weaker matter where it meets can
  take; pushed past it, the contact gives, and the voxels that gave are
  reported and knocked out (§7);
- puts still islands to sleep, and wakes them on a touch, a write, or an
  edit to their matter (§6);
- runs the matter stage (heat, air, liquids, fire and load, joining it
  system by system: the `voxphys-systems` crate), after the bodies are
  placed: with nothing hot, wet, burning or loaded it is a check of its
  counters, and its work (`matter_work()`) is all zero;
- answers rays, overlaps and sweeps over the same scene (§9).

Mass, middle and inertia always come from the voxels (§8).

**The invariant the engine owns: what meets is kept apart.** Two bodies
meet unless the user said they don't (§10), and matter that meets never
sinks into each other.

## 2. The shape

Three crates, plain Rust, no engine or ECS in their types (`glam` for the
vectors):

- **`voxphys-matter`**: materials (one table, a row each, of only what
  the engine reads: density, fill, stiffness, hysteresis, crush, knock and
  bending strength, brittleness, perfusion; what else a user knows of a
  material, how it is drawn or what a round does to it, is the user's own
  table, keyed by `MaterialId` or name), objects (a voxel
  model in its own frame, stored as sparse 8³ bricks, placed by a pose of
  a place and a full 3D rotation), the ray walk through an object and
  through a scene of objects, damage as editing, what still holds, and
  coats (matter thinner than a voxel lying on one).
  A row may also say how it takes heat (`thermal`: conductivity and
  specific heat against temperature, emissivity), how it burns (`burns`),
  that it is a liquid (`flows`, with `Material::liquid`), when it melts or
  falls out (`gives`), what it carries and how it weakens hot
  (`shear_mpa`, `weakens`: the Eurocodes' tables as constants), what it
  soaks up (`soaks`) and its voxel's own section (`section`); each is
  nothing by default, and the constants (`Thermal::STEEL`,
  `Flows::KEROSENE`, `Weakens::STEEL`, …) are published values a user may
  copy. A row that burns brings its burn rows to its table when it is
  added (a burning voxel steps down through them as its fuel goes,
  `Materials::burnt`), and a table without room for them takes none.
  Per-voxel state lives beside the matter in the object's layers
  (`layer`: temperature, burning, soaked liquid, the films on its floors,
  its cracked faces), sparse 8³ bricks read in sorted order; a voxel
  knocked out takes its entries into `Object::take_dropped`, and one moved
  (`Object::move_voxel`) or split off carries them. How a smeared voxel's
  matter lies in it, a block, a panel or a bar (`Object::occupant`), is
  read from its neighbours of its own row. Coats are kept by brick, as the
  layers are (`Object::brick_coats`).
- **`voxphys`**: `Physics<K>`, which owns the scene: the still matter (the
  ground, one object in the world's frame) and every body's object, each
  known by the user's own key `K` (a game's entity, say). It holds:
  - the bodies, a dense list in creation order, each with its pose and
    velocities, its mass properties, whether it is static, kinematic or
    dynamic, and its sleep;
  - the joints, a dense list in creation order (§5);
  - per pair, the contacts kept from the last step, for warm starting.

  What rides on it is told of what its flows do through `Hooks`: each
  flow that changes bodies or voxels (`step`, `add_as`, `remove`, `edit`,
  `release`, `knock`, ...) has a form that takes a host (`step_in`, ...)
  and calls its hooks at fixed points (a body come or gone, voxels
  changed, a big body stopped, the bodies placed). The physics alone is
  its own host, every hook nothing.
- **`voxphys-systems`** (`systems/`): the matter stage, §13 and §14. Its
  `Physics<K>` is a voxphys physics (all its methods) with the stage's
  state beside it: the air (`air/`, `Air`), how often each system ticks
  (`Rates`, beside voxphys's own), the heat's tick and books (`heat/`),
  the liquids, the fire and the load; it hosts the physics's flows, so
  each system is told at the same points of every step and edit.

**One step:**

1. **Pairs.** Box against box on the scene's coarse grid (2 m cells),
   each box widened by the body's motion this step; pairs in sorted
   order.
2. **Contacts.** Each pair is tested in parallel (§3) and reduced to
   patches and points.
3. **Islands.** Bodies touching or joined make an island (§6).
4. **Solve.** Twelve substeps (§4): integrate velocities, warm start,
   solve joints then contacts, integrate positions, relax; then
   restitution once.
5. **Yield.** Samples pushed past their strength give way (§7).
6. **Sleep.** Island timers advance; still islands sleep.
7. **Report.** Each contact's normal, force, area and the work it did
   giving (`Physics::reports`), and the voxels that gave
   (`Physics::yields`).

Collision runs once a step and the solver twelve times. Within the
substeps a point's separation is moved by the bodies' relative motion:
Box2D v3's split, the reason contact cost does not grow with the
substeps.

**Determinism.** The same inputs on the same binary give the same bits.
Bodies, joints, pairs, islands and points go in creation or sorted order;
nothing iterates a hash map to choose an order; results computed in
parallel go into slots per pair; f32 throughout, with no fused
multiply-adds unless asked. Determinism across machines is not promised.

## 3. Contacts between voxel models

**Samples.** Each voxel with a bare face is a sample, moved onto the
smoothed surface (a thin part's, one on each side). Of a pair, the finer
object's samples are read against the other's field (of two alike, the
smaller's), never the still matter's. Samples are made brick by brick,
lazily, and kept while the brick's voxels are the same.

**The field.** Each voxel's occupancy averaged over its neighbours by a
Gaussian kernel, read between voxel middles by trilinear interpolation:
½ on the surface, its slope the inward normal, its value read back as the
distance it means across a flat face. It is built per brick, lazily, only
for bricks a contact or query asks about, and remade per brick on edit:
an edit made in place (`Physics::object_mut`) is followed at the next
step from the object's log of changed voxels (`Object::since`), so only
the bricks near it are remade, as for `Physics::edit` (before, a wall
shot that way was made again whole). A field reads where there is
matter, not what it is: a voxel made another (a torn tissue) forgets
only the samples on it (each tear of a lying body remade 40 to 200
bricks within the step, 4 to 11 ms). An edit that only takes voxels away
(a wound, a crushed voxel, a chip shot off a wall) leaves its stale
fields and samples read for one more step while the new ones are made
off the step, on threads of their own (half the cores, at the lowest
priority: they run only where the step leaves a core), from a copy of
the part of the object they read (`Object::crop`); they are kept as the
step after begins (a step later for each 32 bricks: a blast's hundred
are not waited for at once), waited for if need be, so what is met is the same
however long they took (`Shape::forget_later`). A stale field reads
matter where it was taken away, never none where there is matter: the
hole is felt a step late, and nothing sinks. Made at once, as contacts
asked them, a rifle round through a lying body remade 40 to 140 bricks
within the step (3 to 10 ms). And the still matter's bricks each awake
pushed body may reach in the next three steps are made ahead (those with
no matter in reach kept as having none at once), on a
thread of their own, 32 at a step, and kept as a step begins once made
(`Physics::still_ahead`, `Shape::make_ahead`): a field is what its voxels
make it, so one made ahead is the one made when asked, and what is not
made yet is made when asked, as ever (a chip or a magazine sliding over
the floor made 1 to 30 bricks of it at each step, each some 0.3 ms). The
bricks asked at once are made
in passes over boxes gathered so that the margin each reads round it is
shared where that passes over fewer voxels; only the bricks asked are
kept.

- Averaging rounds a staircase into the slope it samples, a voxel ball
  into a ball, and a sharp edge a little. A body's field is averaged 2
  voxels round and put back to size. The still matter's and a static
  body's are averaged 3.5, since every slope laid on the world's grid is
  a staircase, put back to size, and **held to their voxels**: each keeps
  its voxels' signed distance to their own faces, and its surface lies
  inside them only by a staircase's nose (an edge one of whose faces runs
  on for less than three voxels), by as far as the nose stands out of its
  slope (half a voxel, less and less over four voxels from it), and
  outside them only by a staircase's inner corner (a nose of what is
  empty), as far. Everywhere else the faces are read where they are, from
  outside and from inside alike, as deep as that distance is kept (three
  voxels and a half: deeper, as the ground's lowest layer goes on down,
  the average is read). Bounded from one side only, a pocket's corner
  filled in: a timber post stood on a pocket's floor a voxel off its wall
  read the floor tilted 33° away from the wall and tipped 0.10 to 0.22 rad; bounded
  out of the voxels alone, what rests in the slop just under the floor
  still read the tilt, and one start in four tipped 0.11 rad. Averaged 3.5 voxels
  round, a block's edge rounds in by a voxel or more, and a slab five
  voxels thick reads its face most of a voxel in: at metre voxels a car
  went metres into a building (`voxphys#12`); left so on the still
  matter, a wall a few voxels high was a ramp a ball rolled over, and a
  slab's rim pushed off what rested within a few voxels of it. Within a
  thin part's reach the thin part is read, as before.
- **Thin parts.** Averaging would lose a part thinner than two or three
  voxels (a sheet, a board, a wire): its average never reaches ½. The
  field also keeps each voxel's distance to the nearest thin voxel, and a
  point's separation is the nearer of the two.
- **The ground has no bottom.** The still matter's lowest layer is read
  as going on down, so what sinks into a shallow slab is pushed up, not
  out through its underside.

This is the point-samples-against-a-distance-field method of Guendelman,
Bridson and Fedkiw (2003) and McNeely's voxel sampling (1999), applied to
both sides because both sides are voxels.

**Seams.** All still matter is one object, so abutting pieces of ground
and wall make one surface with no seam to catch on (Catto's ghost
collisions). Two objects laid flush (the ground and a static plate, two
plates of a deck) are each read with an edge where they meet, rounded by
the averaging, and what rests on them sits in the slop (§4) a little
below the face it slides onto: read off the face one of them meets the
other with, a sled sliding at 2 m/s from the ground onto the plate was
tilted back against the plate's end and stopped dead. So a face is
covered where another object's matter (of those near either of the pair
that is pushed) is within the slop past it, at its point nearest the
sample: across a wider gap it is a face (a probe a quarter voxel out
bridged a 0.1 m gap at metre voxels, and one taken across the face from
the sample found a neighbour's matter that was not where the sample was:
a small crate beside a taller one lost its ground and sank). A touch is
taken to the voxel its sample is over (on from the voxel it was read off
through their own matter: the averaging's tilt reaches a voxel or two in
from an edge), and if it leans on a covered face of that voxel, or is
past one, it is read again: past one it is dropped, as what covers the
face meets the sample there; else it is read off that voxel's bare faces
that are not covered, and never off a face run on as a plane past its
voxel (Bullet's internal edges, Box2D's ghost vertices,
`contact::uncover`). A seam between two moving objects
apart is a real edge.

**Reducing a patch.** A pair's touches are clustered by normal (normals
within about 25° are one patch; at most six patches a pair; groups whose
ways have come to agree are joined, whatever order their samples were
met in, so a flat face is never two patches of which only one bears), and each
patch is reduced to a few points, with its sample count, the area its
samples stand for, and the samples that bear. A curved patch is reduced
to the point between its samples where it bears. A patch of a few samples
(nine at most within half a voxel of its nearest: a part's end two or
three voxels across, rounded at its rim by the smoothing; counted within
a voxel, a sole's side ring made a narrow pillar's face many on a thick
plinth and few on a thin one, and it rocked on the one for seconds)
takes its nearest sample left out of those as well: tipped, it bears on
the sample next to the one it bore on, before its rim, and that one left
out sinks in unheld (a limp body's feet, stood on their soles' ends,
rocked without end on what they sank).
Contacts are matched to last step's for warm starting.

**Fast things.** A sample within the step's closing distance gets a
contact before it touches (speculative contacts: Catto 2013, Box2D v3).
For a pair moving faster than the field reaches in a step, the leading
samples are walked along the motion through the other's voxels (the
Amanatides–Woo walk), and the first voxel met gives the contact: the voxel
form of time of impact. Only fast pairs pay for it.

**Which pairs are met.** The broad phase sweeps each body's exact voxel
box (kept through edits), turned into the world and widened by its motion
over the step and two voxels; a body is paired with the still matter only
where that box meets a brick of it that holds anything. Before a pair is
met, its two voxel boxes, each turned with its body, are tested along their
fifteen separating axes (Gottschalk, Lin and Manocha 1996): apart by more
than the pair may close in the step and a voxel, no sample of either can
come within the margin, and the pair is not met. A pair whose filters
part it (§10) is never boxed against each other. What each step did is counted
in `Physics::work`: the pairs, those the pre-test parted, those met (each
once) and touching, the meetings run, and each stage's time.

## 4. The solver: soft step

The solver is Box2D v3's soft step: substeps, soft constraints, warm
starting, and a relax pass.

- **Why not XPBD.** Catto's Solver2D compared eight solvers on the same
  stacks, ragdolls and chains and chose the soft step; XPBD had trouble
  with friction, left objects floating, and lost precision far from the
  origin. In the shooter, joints solved after the contacts (avian's XPBD)
  left 0 of 8 ragdolls asleep; joints solved soft, in one loop with the
  contacts, put 8 of 8 to sleep.
- **Soft constraints are implicit springs**, stable at any stiffness, with
  parameters in physical units (§5).
- **Substeps.** Twelve a step (Macklin et al. 2019, "Small Steps": n
  substeps of one iteration beat one step of n iterations).
- **At most a quarter turn a substep** (Box2D v3's `B2_MAX_ROTATION`):
  a body's angular velocity is clamped there before its pose moves.
  Turned further, a substep's straight move is no turn at all: a
  ragdoll's 0.24 kg hand struck at 86 m/s spun about its wrist at
  2000 rad/s, was thrown 1.5 m off its joint in a step, and the joint's
  spring back flung it at kilometres a second.
- **Contact stiffness.** A point is a spring of its samples' stiffness:
  the two voxels that meet pressed end to end, E*·s²/h (Winkler's
  foundation). It is capped at a quarter of the substep rate, Box2D v3's
  cap; stiff matter (stone, metal, wood, bone) is past the cap, soft
  matter (flesh, rubber, earth) is its own.
- **Overlap: split impulse.** Of a point's soft impulse, the part that
  stops the two closing is real: it is warm started and holds a load. The
  part that would push them apart past that is a pseudo-velocity (Bullet's
  split impulse): it moves the bodies out of the overlap
  within the substep and is thrown away, so it never becomes motion, nor
  reaches what is jointed to them as speed. Box2D v3 relaxes it away
  instead, after the joints have handed it on (a limp body's feet pushed
  out of the ground gave its legs 29 J in a step). The two together still
  rest a soft point pressed in by its load over its spring, a stiff one
  by its load over the capped spring; Box2D's 5 mm slop is left alone, and
  is no crushed matter: depth into what a contact meets is measured past
  it (§7), and a stiff point's samples press wherever their matter holds,
  at most what it holds. A
  deep overlap is pushed out at once, with no speed cap: nothing flings.
- **Pushed out and carried, swept until they agree.** The
  pseudo-velocity is solved on its own after the biased pass: the joints'
  rigid carries (§5) and the contacts' pushes in turn, each less what it
  has moved already (a contact's push and a limit's kept, never pulling
  back), the contacts last, so nothing is left in anything; swept again
  until a sweep moves nothing more than 0.1 mm, eight sweeps at most; not
  swept at all when no contact pushes. Between sweeps only the
  pseudo-velocities move, so a point's mass along its normal and how far
  it may close are read once a substep (the biased pass's, its first
  sweep's), not each sweep. Every contact
  point takes part, one with nothing of its own to push out too: none
  lets the pseudo-velocity close it past its gap (a point still apart,
  speculative, may close as far as its gap less what the two close at in
  their velocities, as its velocity row lets it; one touching, not at
  all), else a light body pushed out of the
  ground is driven into what rests on it (a 1 kg block of bone under a
  2,100 kg one of steel, squeezed out sideways). It has no warm
  start: a heavy body joined to a light one pushed out takes only a
  share of the push each sweep.
- **Relax passes.** One in an island without joints (Box2D v3's); four
  in one with joints, each taking back more of the speed the joints'
  springs back gave (§5).
- **Friction, restitution, rolling resistance.** Per point, from the two
  materials that meet: the pair's measured surface where it is listed
  (`Surfaces::pairs`: all three are properties of the pair, a ball lively
  off another ball and dead on the cloth), else friction the geometric
  mean of the two rows' and restitution and rolling resistance the
  greater (`Physics::surface_between`). Rolling resistance is solved in
  the contact, as Box2D v3.1 does.
- **Locked axes.** A body may have axes locked (`Physics::lock`, the
  world's: Box2D's fixed rotation, and a plane lock): its inverse mass
  along a locked axis and its inverse inertia about one are nought, so
  no contact, joint, push or gravity moves it there, and nothing has to
  be written back after the step (which would wake it). A side-view game
  locks the lane's axis and the two turns out of its plane; a character
  that stays upright locks its turns. A locked part's tree is solved row
  by row (its mass there has no inverse), and a joint's point, or a
  contact's rolling resistance, is inverted over the axes that move.
- **Mass ratios.** With substeps and warm starting, a light body under a
  heavy one converges within a step (Solver2D's large-mass-ratio test).
  Chains of light parts under a heavy load are where every iterative
  solver is weakest, so joined parts are solved as trees (§5): a contact
  on a part of a tree meets the whole tree's mass behind it.
- **Parallel work.** Contact generation, the expensive part, runs per pair
  in parallel; islands are solved at once.

## 5. Joints and muscles

Joints are solved soft with the contacts in every substep, before them
(Box2D v3's soft step): warm started, solved with a bias that springs
what came apart back (a joint's points, a limit pressed past its end, a
hinge's axes, a universal's angle between its axes, a fixed joint's
turn), then relaxed without it. Each row is a spring of a contact's
stiffest hertz, damped twenty times critically: under a load it rests
stretched by the load over its stiffness (an ankle bearing 800 N, some
0.5 mm), still. Its impulses are real and warm started, solved with
friction: a planted foot is held by friction, and moves only as its
velocity carries it.

- **No damper without its spring.** A soft row's impulse scale drops a
  share of the impulse it carries each biased pass; Box2D balances that
  with its position term. Without the term (the joints' gaps closed as a
  pseudo-velocity instead) a joint under a load opened at a steady
  0.11·K·F·h (a standing body's ankle, 4.5 cm/s after its row), and the
  gap closed by moving the light foot across the ground, where friction
  does not reach: a standing body's feet glided and it never slept.
- **In the pseudo-velocity pass a joint is a rigid carry**: its two parts'
  pseudo-velocities at it kept together, so a part pushed out of the
  ground brings its neighbours along in place, never in motion. It closes
  no gap of its own.
- **Trees, solved exactly.** Solved row by row, a joint between a heavy
  part and a light one converges at the light one's pace: a 0.15 kg foot
  under 82 kg slid 1.5 m in 2 s pushed at 60 N against 480 N of friction,
  and a limb just stopped by the ground under a trunk handed the trunk its
  warm-started stopping impulse, up to 2.5 J a step from nowhere. So each
  tree of parts and joints has its equality rows (points, a hinge's axes,
  a universal's angle between its axes, a fixed joint's turn) solved at
  once, exactly, in time linear in its parts (Baraff 1996, "Linear-Time
  Dynamics using Lagrange Multipliers"), factored each substep; and each
  contact impulse on one of its parts is taken by the whole tree, its
  joints holding (its response along the normal and the tangents, once a
  step). In the soft pass the joints hold as softly as that pass solves
  them: each row's softness enters the tree's factoring as a compliance,
  its own inverse mass times its impulse scale over its mass scale (Box2D
  v3's soft constraint, `b2MakeSoft`, written as what it gives way per
  unit of impulse), so a contact meets a soft joint's mass, never far
  more; the relax and the push out, which carry the joints rigidly, take
  the rigid response. Taken rigid in the soft pass too, a contact on a
  narrow plank hinged into a wall, near the hinge's plane, met a mass a
  hundred thousand times the plank's, pushed to match, and warm started
  at a point a little off it the next step flung the plank at millions of
  m/s. Limits, muscles, dampers and drives stay in the passes around it;
  a joint closing a loop, a second hold of a tree on what does not move, a
  held joint (it slips) and a fixed joint once it gives are solved row by
  row. Two parts a tree holds rigidly together along a direction (fixed
  joints between them, or each fixed to what does not move) have a
  response there that is the factoring's rounding, not motion: a contact
  between them takes no impulse along it (the joints keep them apart).
  Read as a mass, that rounding was billions of kilograms, and a pair of
  bolted blocks that also met was flung at kilometres a second. What a
  joint bears for such a contact is the contact's, kept apart from the
  joint's own impulses (`Row::borne`): the contact is warm started
  through the tree, which hands the joints their share again, so a joint
  warm starts, keeps for the next step and lets go softly (its soft
  row's decay) of its own alone; it still reports, and gives way under,
  both. Warm started onto its part alone, against the joint's own share
  let go at the joint's softness, the two came out as motion: a 1.47 kg
  plank hinged by its end, started 1 cm into a wall, met the wall at
  250 to 1,200 kg through its hinge, and the hundreds of N·s the contact
  and the hinge pushed against each other left it spinning at 122 rad/s.

| Joint | What it holds |
|---|---|
| **Fixed** | Joined, up to a most force along its axis and across it and a most torque; pushed past any, it gives way and is gone (a nail drawn, a bolt torn out) |
| **Ball** | Its points together; a swing cone and a twist range |
| **Hinge** | Its points together, one axis, an angle range measured about the range's middle, so it never wraps to the other end; a range wider than a whole turn (an axle's: (−1e4, 1e4)) has no end, turning without end |
| **Universal** | Two hinges with a bone between them, each within its range |
| **Held** | Its points together no harder than a most force, turning freely; pulled harder, they slip apart (a grip on what is dragged) |
| **Drive** | A body pulled onto a target on another part (the still matter or a body) by springs of its muscle's hertz: its point no harder than its push across the target's z and its bear along it, its tilt and its turn about that z no harder than its muscle's two mosts (Box2D v3's motor joint) |

- **Which way round.** A joint's first part is the body `Physics::join`
  is given first, its second the owner given second (the still matter or
  a body), each frame on its own. A joint's turn is its second frame
  against its first (`Physics::turn_of`), and a hinge's angle, its range
  and a muscle's target are all in that sense: a body hinged to the
  still matter as the first part, turned by θ in the world, reads −θ (a
  flipper swinging up by θ has its range from −θ to 0 and is aimed up by
  −θ). `Physics::aim(id, part, turn)` gives the target that stands
  either part at a turn in the world, so a trunk is held upright, or a
  head aimed where it looks, without composing the frames by hand.
  `Physics::joint_force` is the step's mean force and torque on the
  second part, the world's axes: the force at the joint's point, the
  torque the joint's own turning (its muscle, limits, a hinge's hold on
  its axis, a fixed joint's on its turn), apart from the force's moment.
- **Limits** are one-sided rows: speculative short of their end; past it
  they stop the joint going further, and the biased pass springs it
  back.
- **A muscle** is a force-limited motor: a spring of a frequency (hertz)
  and a damping ratio toward a target turn and speed, on the effective
  inertia of the two parts it joins (Box2D v3's joint springs), its
  impulse clamped per substep at its most torque. It is an implicit
  spring (Catto 2011, "Soft Constraints"), stable at any hertz. Its
  strength is its most, not its hertz: the hertz is on the two parts it
  joins alone, not on the load the chain beyond them carries, so a
  muscle meant to hold a load is stiff (15 to 30 Hz) and as strong as
  its most. Its bias is a torque fed forward (what holds up the load
  beyond the joint), equal and opposite on its two parts and summed with
  the spring's inside the same most: fed its load, the spring holds its
  target without sagging; with no hertz the muscle is its bias alone.
  With no target it is a motor: a rigid row turning the second part
  against the first at its speed, its impulse clamped at its most each
  substep, with no spring and no error (an engine's torque on a wheel at
  a speed; a brake, at speed nought). A drive's point has no such motor
  yet: it is pulled toward its target by the spring, so a body walked at
  a speed needs a target moved on ahead each step. A muscle switched off
  has no row and nothing to warm start.
- **A drive** follows a target that moves: `Physics::reframe` moves its
  target each step, with the target's speed fed forward, and may move it
  onto another part (a body walked from the ground onto a crate); moved
  onto another, nothing it pushed the last one with is warm started.
  Its reaction is on the part its target is on. With push and bear
  nought it only turns its body (a trunk held upright, the ground
  bearing it); with no muscle it does nothing. `Physics::set_joining`
  changes its strengths as what drives it changes.
- **Damping** is the joint's tissue: equal and opposite turns on its two
  parts, so angular momentum is kept.
- Each joint reports its impulse summed over the step over dt
  (`Physics::joint_force`), and how long it has been held at its most:
  in every substep of every step since (`Physics::at_most`). At its
  most is a fixed joint's holds (through a whole step, it gives way), a
  held joint's most, a drive's push or bear, or a muscle's most.
  Whether to let go of what has pulled at it too long is the user's.
- **Two bodies joined meet** unless their joint says not
  (`Physics::set_collide`, Box2D's `collideConnected`): a drive or a grip
  never lets its two pass into each other. Turned off, the two never
  meet (two parts of a limb at the joint between them); any other two
  meet as their filters say (§10).
- What a body stands on and how hard is in its contacts' reports
  (`Physics::reports_of`): each contact's normal, its force over the
  step (its impulse is the force times the step) and its points, and
  whether it began this step (`Report::began`: the two press now and
  pressed nowhere the last step, a contact kept within the speculative
  margin without pressing not counting), so a blow landing or a ball striking a
  bumper is told from a lean or a rest without a threshold or a
  cooldown of the user's own.
- A force on a body through the next step (`Physics::push`: a force
  through its middle and a torque; `Physics::push_at`: a force at a
  point, its torque from the arm) is added to what else pushes it this
  step, as gravity is, and cleared by the step: a wheel's four forces, a
  thruster's and the wind's sum, none overwriting the last.

## 6. Islands and sleeping

After Catto's "Simulation Islands" (2023). Islands are found each step
from the step's contacts and joints, in body order; static bodies never
link islands.

- An island sleeps when all its bodies have stayed slow (under 0.05 m/s
  at the middle and at the farthest matter, Box2D v3's threshold), in
  their velocities and in how far they moved over the step (a push out
  is no rest), for 0.5 s. Asleep, its velocities are nought, it is not integrated, and its
  pairs with still matter and with other sleepers are not tested.
- It wakes when, and only when: an awake body meets it; a joint links it
  to an awake one or to a moving kinematic one; it is written to (an
  impulse, a velocity, a pose, a kind); or its matter, or matter it
  rests on, is edited. A crate on a floor wakes when voxels are knocked
  out from under it.

## 7. Destruction inside the contacts

**One mechanism.** Every sample stands for its voxel's face of the matter
that meets. Its push is capped at the weaker material's crush strength
over that area; a point's cap is the sum over the samples it stands for.
A curved patch borne at its vertex (§3) stands for all its samples. Soft,
they are springs pressing from touching, and as the vertex presses in it
flattens the patch they stand for: once it reaches its matter, its cap
is at least what they hold pressed in until the first of them is at its
strength, borne across the patch's width, not only what those the
substep's way reaches hold. A curved soft surface resting on its vertex
was held by its nearest sample alone (a limp body's 43 kg trunk on
flesh that crushes at 0.5 MPa held 90 to 290 N of its weight), gave at
every substep, and hung the rest on its limbs.

**When the cap binds, the contact gives.** The two bodies go on into each
other, slowed by the capped force. Each sample's column of both objects'
voxels along its normal gives, the weaker first, a voxel at a time, each
until it has taken its knock energy (one with no `knock_j`, the work of
crushing it through its depth: knocked out by no work, it held over no
way at all, and a heavy body fell through the ground behind it). The work is reported against the
voxels that gave (`Physics::yields`), for whoever keeps their taken
energy to knock them out (`Physics::knock`); the field remakes the edited
bricks. `Physics::knock_yields`, called once a step, is that whole
protocol: it keeps each voxel's take across steps, knocks out a voxel
crushed through its depth (`Yield::through`, gone whatever its take) or
one whose take has reached its knock energy, and folds a sheet's voxel
that folds. A user with other rules (rubble kept, a wall that heals)
reads `yields` and keeps its own ledger instead.

A column starts from as deep as its sample is: what was crushed has been
knocked out, so what is still there holds, however far in a piece has been
pressed. A game that leaves bodies' voxels in them says so
(`Rates::bodies_crush`): their matter then does not give at all. A voxel
that gives is reckoned gone, and past it the contact holds nothing.

**What a point holds, nearest first.** A point's samples are kept in the
order they reach: nearest first. As it closes, the solver reads them
only as far as one reaches its matter within the substep (past it none
does, and none holds anything, but where neither side gives, which holds
without bound wherever it is). In the struck reference tower, five
seconds after the strike, over half the samples of the contacts were clear
of what they met.

**Thin sheets.** A sheet one voxel deep is smeared over its voxel by the
share of its depth it fills. A real sheet met edge-on folds, progressively,
at the thin-walled mean crushing stress (Wierzbicki & Abramowicz 1983);
met face-on it bends over its span and hands the load to the walls it is
joined to. Its orientation and its panel's width are read from its
voxels; nothing is kept beside them but those reads, from step to step,
each with the stamp of its object's voxels it was read at. An edit
carries a read on to the new stamp unless it changed a voxel on one of
the lines the read walks (its row's runs through it and the voxels beside
it, along each axis, and the voxels round it); a read whose object was
changed any other way is read again. Before, every edit of the still
matter read every sheet again: in an airliner's strike on the reference
tower, where the still matter is edited every step, 80 to 95 % of the
reads were made again each step, walking runs a hundred voxels long.

**Pieces cut free become bodies.** After the knocks, the pieces no longer
joined to what holds them up are released as bodies (`Physics::release`),
their mass from their voxels. Two voxels join when they share a face, the
face is not cracked (`Object::crack`), and neither is a liquid: a liquid
carries no tension, so a tank cut round its skin comes apart where only
its fuel fills the gap, each half keeping the fuel nearest it. What holds
an owner up has one definition, `Physics::held`: the still matter (and a
static body) is held below its lowest layer of bricks, a moving body by
nothing. The walk (`Object::loose`) goes from the voxels beside what
changed, lowest first; past `WALK_VOXELS` it goes on a brick at a time, so
the upper part of a tower is let go in one walk, and a piece is split off
(`Object::split_off`) by whole bricks where it holds them, carrying its
coats, every layer and its own cracks. A body's pieces get its velocity at
their middles; its largest piece stays that body.

**Structures.** What the still matter and the static bodies carry is
solved once the user stands them (`Physics::stand`, §14): each joint of a
floor and a column is checked against the matter's strength at its
temperature, and what is over gives through `Physics::give_way` (its
faces cracked or, where a column crushes or buckles, a gap knocked out of
it; what is no longer held released). Hot matter also crushes weaker in
the contacts: the stress a voxel gives at is its row's `k_y,θ` times its
cold one (`hot_factor`). A moving structure that
bends or breaks as a whole is still made of parts joined by fixed joints
that give at their published strengths: planks nailed to rails, a door on
hinges that tear out.

## 8. Mass, middle and inertia from the voxels

A body's mass properties are its object's (`Object::mass`): each voxel a
cube of its material, at its density times its fill, with a parallel-axis
shift. They are taken again whenever its voxels change, so a piece shot
off a crate makes it lighter. A sheet thinner than its voxel is a row of
its own with a fill below one, so a 0.8 mm skin in a 31 mm voxel weighs
its steel's share, not a solid block's.

## 9. Queries over the one scene

Every query asks the matter:

- `ray`: the walk through the scene's objects (`Scene::walk`), the face
  met, the material, the run crossed and the owner; `ray_among`: the
  first voxel met of the owners asked for, the rest not walked (a ray
  cast from a body's own matter takes all but it);
- `overlaps`: the contact test with no margin (is there room here?);
- `sweep`: the contact test along a motion;
- `closest`: the nearest surface sample of an owner to a point;
- `normal_at`: the field's normal there.

## 10. What passes what

Three things the user sets let matter pass other matter; nothing else
does.

- **Filters** (`Physics::set_filter`, Box2D's `b2Filter`): each body is
  on layers (`category`) and meets layers (`mask`); two meet if each is
  on a layer the other meets. Two of one group (`group`, not nought) are
  decided by it alone: above nought they always meet, below never (the
  parts of one person, which its own pose keeps apart). The still matter
  is `Filter::DEFAULT`: the first layer, meeting all. A pair its filters
  part is never paired (§3) and never wakes the other.
- **Joints** (`Physics::set_collide`, §5): the two parts of a joint turned
  off never meet.
- **Tones through the still matter** (`Physics::pass_still`): a body's
  voxels of a named tone pass through the still matter or a static body:
  their samples meet none of it, and everything else as any matter does.
  It exists for a wheel whose tyre is modelled by the user (a brush tyre
  on a suspension probe that walks the voxels): the tyre model *is* the
  contact law of rubber on that ground. A wall it is driven into, or
  ground it lies on fallen, it meets.

Queries (§9) take the owners to meet as the user's own `among`; they
read no filter.

## 11. Tests

- No test compares the engine with another engine or with a recorded
  run. Every test states a physical fact or a published number: a cube
  weighs its volume times its density; a limit pressed past its end gains
  no energy; a damper keeps angular momentum; sleep wakes on an edit
  under it; two bodies joined meet unless their joint says not; a
  drive pushes no harder than its strengths.
- The simulation is chaotic: an outcome is tested over several nearby
  starts ("15 of 16 come to rest"), never one exact run.
- No pixel-exact or simulation-parity tests.

## 12. Prior work, and where this is hard

- **Teardown** (Gustafsson): collision directly on voxel volumes was
  "much easier than I thought"; one giant island is its bottleneck; it
  has no structural integrity; its contact method is unpublished.
- **Box3D** (Catto, 2026) builds collision meshes from voxels at runtime
  instead of colliding voxels directly: the alternative this design
  rejects, since it is a second shape.
- **Others** turn voxels into something else: Roblox collides against a
  mesh of its terrain; PhysX collides triangles against a signed distance
  field and loses shapes thinner than two cells (the sheets case, why
  sheets get the thin-part distance and the sweep).
- **Directly relevant:** Guendelman et al. (2003) and McNeely (1999).

**Where it is hard:** stair normals and ghost catches; contact counts
exploding; thin parts and tunnelling; big piles and islands; determinism.

## 13. Heat, air, liquids and fire

The matter stage (the `voxphys-systems` crate; its files below are under
`systems/src/`) keeps what the matter does beyond moving: the heat, the
liquids, the hot layer of air and the fire here, and what the matter
carries (the load) in §14. Each runs only while it has work: with
nothing hot, wet, burning or stood the stage is a check of its counters,
and `matter_work()` (`MatterWork`: each system's time, items and calls)
is all zero.

**Heat** (`heat/`). A voxel of a row with `thermal` holds one temperature,
kept in its object's heat layer (`Layers::heat`) as the kelvin over the
air's ambient (`Air::ambient_c`) and only where it differs: hot bricks. A
cold voxel and an absent brick are both exactly nought, so a cold world
cannot drift, and a brick whose voxels are all within 0.5 K of ambient,
cooling, is let go (its little heat booked as settled).

The heat ticks every `Rates::heat_every` steps (12 at 120 Hz: 10 Hz), its
work cut into as many slices of its hot bricks, one a step, in owner then
brick order; at the tick's end every voxel's gain is taken into its
temperature through its row's enthalpy (the specific heat's table
integrated exactly, so a row's latent peak, steel's at 735 °C, keeps
energy). In each slice, from the temperatures at the tick's start:

- each face between two voxels with `thermal` conducts `G ΔT Δt` once,
  into both gains with both signs: `G` two half voxels in series, each
  `2 k A / ℓ` with `A` and `ℓ` the area and path its matter has
  (`Occupant`: a smeared plate is its whole face and its fill of the path
  through it, a bar its fill of the face). A face is its brick's, or the
  lower brick's where both are listed;
- each bare face (no matter of its object beside it) meets the gas
  (`Surroundings::gas`, or the ambient air: convection 4 W/m²·K and
  radiation at the row's emissivity), linearised by the exact secant of
  the T⁴ difference, all of a voxel's bare faces relaxed together
  exactly toward their mean target (`ΔE = C (T* − T)(1 − e^(−HΔt/C))`):
  stable for any capacity, and a thin sheet cannot overshoot its gas. A
  solid voxel's (fill 1) face reaches its middle over the half-path
  `ℓ/(2k)`, `ℓ` its volume over its bare area, as the faces between
  voxels do; while it heats, only over the depth its heat has reached,
  the semi-infinite solid's `√(π t/(kρc))` read from what it holds:
  `(ℓ/2k) min(1, π θ/θ*)`, `θ` its rise and `θ*` its target's. So a wall
  of 25 cm voxels warms at its surface as a thick wall does, and is not a
  sink as cold as its middle. A smeared voxel (plates or members thin
  beside it) heats through, as EN 1993-1-2's lumped section;
- an insulating coat (a coat of a row with `thermal`) adds `d / k` to each
  of its voxel's bare faces, `d` its kilograms over its density and the
  bare area. It is stripped (`Gave`, `How::Stripped`) when a contact
  pressed on its voxel past its row's `crush_mpa` (the more of the
  report's peak and its force over its samples' faces) or the voxel
  yielded.

At a tick's start the contacts, those asleep as they were last reported, conduct across their points (2000 W/m²·K
over the report's area, in series with the two half voxels), and a tick
runs whole, in substeps, in its first step where the last tick met a row
that one would make unstable (ΣG/C Δt over 0.9). Heat handed in (0.9 of
each yield's work to a voxel with `thermal`, Taylor & Quinney;
`Physics::heat`) is taken into the gains at the next step's start.
`set_temperature` holds a voxel at a temperature, written at each tick's
end. While a user's `Surroundings` is set every brick with a voxel of a
row with `thermal` takes part, hot or not.

A row that gives into nothing with no latent heat (`Gives`, `into` none:
glass out of its frame) falls out past its `at_c`: due at the tick's end,
told in `gave()` as `FellOut`, knocked out by `give_way` (released round
it). Melting into a liquid row, and a latent heat taken first, are not
done yet.

Edits during a tick keep the books: a voxel knocked out takes its heat
and gain (gone); one made another row keeps its temperature, the change
in what it holds gone with it; a piece split off carries its heat; a body
taken out takes its heat away, one brought in brings its own (added).
`Physics::ledger` sums it all in doubles: `released + crush + added =
Δstored + air + gone + settled + boiled`.

**Liquids** (`liquid/`). A liquid is a row with `flows`
(`Material::liquid`: its crush 1 kPa, its modulus its bulk modulus). It is
in one of four places, and its volume is kept in doubles across them all
(`Physics::liquid_ledger`: `held + voxels + flying + soaked + vapour +
burned + boiled + off_world = poured`, to rounding).

- *Films* on the still matter, on static bodies and on moving bodies told
  `set_keeps_films`, each tilted under 15° (a moving one past that sheds them as drops; a
  body told nothing lets what lands on it run off): a
  volume of up to two liquids (the denser below) and one temperature on
  the top face of a voxel with room above it (`Layers::films`), its room
  up to the next matter. They flow by virtual pipes every
  `Rates::films_every` steps, in as many substeps as the fastest wave
  needs to cross half a cell: each cell has a pipe to every cell of each
  side column whose room overlaps its own (four a side at most), the flux
  accelerated by the head over the sill (`g (η_a − max(η_b, sill))`, and
  gravity along a tilted floor) on the depth above the sill, slowed by
  Manning's friction and the laminar `3νu/h²` (the liquid's `viscosity`,
  which brings a thin film to rest), never taking the bottom `film_m` of a cell, never
  more than is there, and none into a full cell. A step down past two
  voxels is a weir (`Q = ⅔ C_d W √(2g) h^{3/2}`), past 2 m a fall whose
  outflow leaves as drops. Heat goes with the volume, mixed by heat
  capacity. A cell sleeps when its outflows and the heads beside it are
  nought; pouring, a drop, an edit of its column or a neighbour's, and a
  higher neighbour wake it. Porous floors (`soaks`) soak it in at up to
  1 mm/s. `Physics::pour` lays liquid on a floor; `films` reads them.
- *Liquid voxels* of a moving body (a tank). They weigh with the body.
  Each region of them joined through liquid pours out of its open faces
  (on empty space a straight way along the face's normal leads out of the
  body by) that look down or sideways, at `C_d s² √(2 g h)` a face, `h`
  from the region's top along the world's up; each voxel's worth that has
  poured takes the region's highest voxel out (the tank does not slosh)
  and makes a drop at the face, at `√(2 g h)` out of it. A liquid voxel is
  matter to every contact, crushed at 1 kPa through its depth
  (`knock_j` 0); the edit hub makes any liquid voxel knocked out of
  a body a drop of its volume with the body's velocity there, and lays a
  still owner's liquid voxels as films where they are. A liquid joins
  nothing (`loose`), so a tank cut round its skin comes apart.
- *Drops* (`Physics::drops`, in the order made, at most 8192: past it a
  new one joins the newest near it): gravity and the drag of the cloud a
  spray stands for (a sphere of its volume over `cloud_fraction`, a parcel
  too small for a cloud falling as its drops do), walked
  through the scene each step; laid as film in front of the face they meet
  on a still owner, run off a moving one (skipping it 0.1 s), off the
  world below its floor.
- *Soaked* into a porous voxel (`Layers::wet`, one liquid a voxel: pores
  full of one take no other); a voxel knocked out lets its film and what
  it soaked go as drops.
- `Physics::spray` sends liquid off as a drop at a velocity and
  temperature of its own: a hose, a nozzle. `Physics::take_film` takes it
  away again: a pump, a drain.

An edit of matter reaches the films (`Physics::edit`, every voxel changed):
the cells of its column and the four beside are read again and woken. A
cell left with no room gives its liquid to the nearest wet cell with room
on its level, across the covered cells about it, within 8 voxels (a wall
laid on wet ground, a hole plugged), and if there is none it lies on top of
what covered it. No film holds at the lip of a step down: a cell drains
past `film_m` through a pipe into a lower cell, so a thin front falls in.

A dynamic body awake whose bare faces are under a film's surface takes
the film's pressure on each (`ρ g (η − z)` over the face, inward) and drag
from the film's flow (`½ρ C_d A |v_n| v_n`, `C_d` 1, and skin friction
0.004): so a hull floats by its outside faces only (Archimedes), and a
current carries a raft. It is one way: a floating body does not push the
film aside. Only faces that may be under a film are looked up: each
holder's film cells bound a box (their columns, and the highest surface
over them), and a body, or a brick of its matter, wholly outside every
holder's box is passed over (in a collapse with its fuel lying about, a
2.4 kt block's 143 k bare faces were looked up and found again at every
crush; now its bottom bricks', 50 → 4 ms a step, the same forces).

Each heat tick a film conducts to the floor voxel under it, `G = s² /
(d/(2 k_liq) + s/(2 k_floor fill))` (half its depth and half the voxel in
series), and meets the gas above it as a bare face does (`Surroundings`,
or still ambient air with a liquid's emissivity 0.95), both in one exact
relaxation; its floor's share goes straight into the floor voxel's gain.
Past its upper liquid's boiling point the heat beyond boils that liquid at
its latent heat: water is booked `boiled`, a fuel `vapour`, and the heat
they took `boiled` in the energy books. A film's and a drop's heat over
ambient count in `stored`, so the books still balance; what soaks in takes
its heat into the floor voxel. A film's weight loads the stack under its
floor (§14), read again at most each heat tick while the films change.

**Barriers.** A body told `set_barrier` is laid on the still matter's grid
(`barrier.rs`: read again when it moves or changes; what it breaks into
stays one), and the layer's runs and openings, what shades the point sources,
and the films' rooms and sills read its voxels as still matter: a door that
swings, a roof on a static hut, sandbags that a flood slides. A body asleep
blocks the film cells it fills without being told (`liquid/block.rs`), but
only asleep. Off by default: a hull would push away the water it floats on.

**Air** (`air/`). The hot layer is CFAST's two zones laid out under the
still matter's ceilings: a *layer column* is a block of `n×n` voxel
columns (`n = round(Air::cell_m / s)`), its open runs the stretches where
at least half the block is empty; the top run, with no matter over it, is
outside, and each run under matter is a storey, cut from its ceiling down
into stacked cells at most `Air::stack_m` tall (a shaft). A cell (keyed by
its column and ceiling) exists only while it holds gas: a mass, a heat
over ambient, soot and fuel vapour; its temperature from `H/m = ∫ c_p dT`,
`c_p` growing from 1,000 J/kg·K by 0.25 for each kelvin of rise (combustion
gases, dissociation in them: the 3.0 MJ a kilogram of air burns with reaches
about 2,300 K, a flame's temperature, with nothing lost), density `353/T_u`, depth `m/(ρ_u A)` up to its height. Every
`Rates::air_every` steps:

- *plumes*: each fire (a `Burner`, and the burning solids' fires) puts its convective
  part `(1 − χ_r) Q` and the air it entrains (Heskestad: `0.071 Q_c^{1/3}
  z^{5/3} + 0.0018 Q_c` kg/s above the flame, `0.0056 Q_c z/L_f` in it, `z`
  to the interface) into the cells over its base (each whose middle is
  within its radius, by its share; a pool burning over 100 m² is not put
  into one cell), in a tall run the lowest whose cells above are full;
  a plume under a deep layer has still drawn through its flame what holds
  its gas to 900 K over the air about it (McCaffrey's continuous flame);
  a compartment's plumes draw in at most the air its vents let in
  (Kawagoe's `0.5 Σ A √H` kg/s) and what it still holds of its own, and
  every fire at least the air its heat burned (Huggett). What they entrain
  past it is the layer's own gas going round: that share of their heat
  goes into the compartment's gas, by what each cell holds, not the cells
  over the fire. With only burners in it, what it holds of its own is its
  air no layer holds yet; the fuel a compartment's air cannot burn rises with the
  plume at ambient heat into the layer (its vapour, `c_p` 2,500 J/kg·K)
  and is heated there till it leaves at the vents, where it burns; the
  layer takes `ε_L = 1 − e^{−δ}` of its radiant
  part, the rest radiates as a point source at `L_f/3` over its middle; a flame
  that reaches its ceiling gives that ceiling 60 kW/m²;
- *spread*: the film step flipped. Each cell has a pipe to every cell
  beside it whose span overlaps its own, through the voxel faces open
  across the boundary, and one up into the stacked cell over it. The
  flow is driven by `g' = g (T_u − T_0)/T_u` across the interfaces' heights
  on the depth under the opening's soffit, slowed by a little friction,
  in as many substeps as the front `√(g' δ)` needs, never more out than
  in, none into a full cell; a stacked cell spills up by the weir law
  until the one over it is full, so a shaft fills from the top. Two cells
  side by side at different temperatures also swap equal volumes over the
  depth both fill under their opening, the lock exchange (Benjamin 1968:
  `¼ W h √(g' h)` each way, `g' = g Δρ/ρ̄`, at most a fifth of a cell a
  substep): what mixes a storey the layer fills to the floor, where no
  interface drives the spread;
- *vents*: a pipe to the outside lets out `⅔ C_d W √(2g') h^{3/2}` of the
  layer's gas (Emmons, `C_d` 0.7), reported by `plumes()`; the layer
  radiates out through the open face under its soffit, `ε_L σ (T_u⁴ −
  T_0⁴)` to the cold outside (at most half a cell's heat a tick);
- cells grown under 1 cm deep and 5 K warm, or all but empty, are let go.

The engine's air is the heat's `Surroundings` while no user's is set: a
face within a layer meets its gas at 25 W/m²·K; under it facing up, the
ambient air; both see radiation through the layer from it and the room
beyond, `T⁴ = ε_L T_u⁴ + (1 − ε_L) T_0⁴` at the face's own emissivity (a
thin layer's face still exchanges with the room); else the ambient air; plus the point sources' `χ_r Q cos θ/(4π r²)` on faces
facing them within `Air::radiant_reach_m` whose brick a ray from the
source reaches (read again after an edit), the strongest
`Air::radiant_sources`, at most 200 kW/m² (what is measured on things in
large pool fires: a point source close to is no more than its flame). A
face standing in a pool's or a burner's flame, one at least as tall as it
is wide, takes 150 kW/m² whichever way it looks (a solid's fire is its
surface's). The layer's share of each face's exchange (its
convection and `ε ε_L σ (T_u⁴ − T_s⁴)`) is taken from the cell it met, so
the layer cools on its walls; the bricks about a warm
cell, and each brick of a body a source sees or that lies in or under one,
are listed for the heat's tick: a body takes the fire's heat as the still
matter does (what a body's bricks see is read again while it moves).
`smoke()` gives each cell as the box
its layer fills; `gas(face)` what a face meets.

**Fire: solids** (`fire/`). A row with `burns` and `thermal` is a fuel;
`Materials::add` made its burn rows with it (its fills stepped down to its
char), and they conduct across their whole voxel as their solid does
(what burns off is mass, not the section). Its state is in the object's
burn layer (`Layers::burn`: none, heating, burning, out; the flux-time
product; the fuel left, kg) and runs at each heat swap, on what that
tick's slices read of each fuel voxel:

- *lighting*: while the flux its most exposed bare face would take at
  ambient is over its `critical_kw_m2`, the flux-time product grows by
  `q''² Δt` (else it halves every 60 s); at `(π/4) kρc (T_ig − T_0)²`
  (`Burns::ignition_inertia`, the apparent `kρc` of ignition tests: the
  thermally thick ignition time summed over a varying flux) it lights. A voxel at its ignition temperature beside a
  burning voxel, or beside hot char of a fuel, lights too (the char front
  moving in). `ignite(owner, voxel)` lights one (raised to its ignition
  temperature, booked added), or the film on it at or over its flash
  point; `ignite_at(point)` the nearest; a burner within 15 cm over a film
  at or over its flash point lights it;
- *burning*: a bare face nets `α (T_g − T_ig) + ε σ (T_r⁴ − T_ig⁴) +
  extra` from its gas held at its ignition temperature, plus its own
  flame's `flame_kw_m2`; while that is over nought the face burns at
  Tewarson's `m'' = q''/L_g` and takes no part in the voxel's relaxation
  (the gas's share booked from the air, the flames' as released, all of it
  as gasified, the ledger's `boiled`). Its faces onto its own char take its
  flame's flux into the voxel; heat that takes the voxel past its ignition
  temperature gasifies it too. Under that temperature 0.3 of what its
  burning faces take goes on into it (the share of `L_g` that raises the
  solid), so a board warms through as it burns and a thick post stays
  cool under its char. (`Burns::FURNISHINGS`, a room's mixed contents, is a thinner fuel with a
  stronger flame: one lit voxel of it grows a room fire by itself, which wood
  does not.) `flame_kw_m2` is wood's one fitted value:
  5 kW/m² chars a slab in the ISO gas at EN 1995-1-2's 0.65 mm/min (T21);
- *going*: the fuel falls by what was gasified over `L_g`; its heat
  release `m ΔH_c` is handed to the air as a fire per brick and storey (its power,
  its burning faces' area as its diameter, `χ_r`), which the plumes take
  as they take a burner. The burn row a voxel's fuel has fallen to is due,
  told in `gave()` as `Charred` (or `BurntOut` with no char), and
  `give_way` steps it down (or knocks it out and releases round it). Its
  char carries nothing (`shear_mpa` nought: EN 1995-1-2's reduced
  cross-section), weight only to the load. It
  goes out with no fuel left, or under its ignition temperature with
  nothing netting heat and its flux under the critical: wood's own flame
  is less than what a surface at 350 °C loses to still air, so a block lit
  alone goes out, and burns on in a hot layer or beside other flames (a
  burning face with flames facing it is kept at 10 kW/m² at least, just past
  that loss);
- *flames about it*: each burning bare face gives its flame's flux (times
  their emissivity) to the next voxels' same faces along the surface and
  to the faces looking into the empty voxel before it, over the next tick.
  `fire_books()` gives the fuel burned and the heat released. In a wind
  (`Air::wind`, `Physics::set_wind`; nought, the default, costs nothing) a
  bare top's flame leans over the surface along the wind for its height
  (Byram's, from its brick's power a metre wide) times the wind in m/s,
  its flux falling to nought, and onto the first thing standing in the
  way; what lies against the wind takes `1/(1 + U)` of it.

**Fire: pools, sprays, the air's limit and the flames** (`fire/pool.rs`,
`spray.rs`, `flame.rs`).

- *Pools*: a film whose top liquid has `pool` is lit by a flame touching
  it (a burning voxel under it or about the space over it, a lit cell
  beside it once the flame has crossed it at 1.5 m/s, a lit drop landing
  in it, `ignite`) or by matter beside it over the liquid's
  `hot_surface_c`, always only at or over its `flash_c`. Each heat tick
  the lit cells are joined into burning areas (across floor sides, a step
  of a voxel up or down included); each lit cell burns at Babrauskas'
  `m''∞ (1 − e^(−kβ D)) w(h)` on its area's `D = √(4A/π)`, `w(h) = 0.25 +
  0.75 min(1, h/10 mm)` the thin spill's share, held at its boiling point:
  what the gas gives it beyond what it loses to its floor (and any heat it
  held past boiling) gasifies more at the liquid's `L_v`; a net loss the
  flame makes up (booked released). The point sources and the ceiling's
  flame do not fall on a lit film (its own flame's feedback is in
  Babrauskas' rate). Its fuel leaves its books as `burned`, the heat it
  held as `boiled`; its fire, per burning area, goes to the air as the
  solids' do. The wet cells beside a lit one take 25 kW/m² (estimated),
  which warms them to their flash point. A fuel voxel under a lit film
  takes the same by the flux-time product and, soaked with what burns at or
  over its flash point, lights at once, at its ignition temperature; the
  film's flame goes on feeding it while it burns.
- *Water on fire* (`liquid/quench.rs`; any liquid with a latent heat that
  does not burn). A film on a floor over its boiling point boils at up to
  1 MW/m² (the critical heat flux), taking what the floor holds over that
  point; a film's two liquids boil the lower boiling point first. A drop
  that strikes matter boils a share (0.3 of its whole boiling heat) on what
  is hot within 3 voxels on the struck side, what burns first; the rest
  runs off as film. On a burning voxel the heat comes from it down to the
  boiling point, then from its fire (booked released), and adds to
  `Burn::doused_j`, which the heat its faces gasify with takes down again:
  so what puts a fire out is a rate, the water outrunning the fire
  (Tewarson's critical application rate), not a dose. Past the heat of a
  skin 2 cm deep over a face, half way from its ignition temperature to
  boiling, the voxel is out (`FireBooks::put_out` counts them;
  `Physics::burning` lists what still burns), and it must dry before
  it lights again: the flux on it, or a flame's beside it, takes
  `doused_j` to nought. A film touching a burning side face counts by the
  film's depth. A lit film under something that does not burn is out, and a
  slick under 1 mm on a liquid that does not burn neither burns nor lights
  (in-situ burning's limit). Drops in a layer hotter than they are take
  its heat through their surface at 300 W/m²·K, heating and boiling; a
  film of such a liquid meets the layer and the point sources as a bare
  face does, read once a layer column and floor.
- *Sprays*: a drop of a liquid that burns is lit after its
  `ignition_delay_s` within 1 m of a flame (a burner, a solid's or pool's
  fire), within twice a lit drop's cloud diameter, or within 1 m of a
  spark (a voxel knocked out more than 200 K over ambient with the heat
  handed it that step and not yet taken in, the work of its crushing,
  there for that step, read against the liquid's `hot_surface_c`). A lit drop burns by
  the d² law on its own diameter, `d² = d₀² − K t`; its fires, gathered by
  metre cube, go to the air. A lit drop that lands lights the film it
  joins.
- *The ventilation limit*: each air tick the fuels' fires (not the user's
  burners, whose power is fixed) are grouped by compartment (a fire whose
  place lies in the matter under its flame, a pool's weighed over floors
  a voxel apart, within two voxels of the gas over it, burns in that
  gas); they burn the air its vents let in and what it still holds of the
  air it held (its volume at ambient, kept by its seed cell, filled again
  by its vents to that): a closed storey's fire burns the storey's air, then what leaks in, its
  own air going at what it still holds over 20 s (estimated: the time its
  gas takes to go round through its fires; a flashover takes a room's air
  in tens of seconds, not at once). Where they would release more than that air burns
  at 3.0 MJ/kg (`1.5 Σ A √H` MW once their own is gone), each releases
  its share inside and the rest burns as vent flames at the
  compartment's openings by their `A √H` (its heat to the air outside).
  The fuel goes on gasifying at the rate its fluxes drive. Soot (the
  row's or the liquid's `soot` per kg burned) goes into the layer cell a
  fire's plume feeds, held to the limit too.
- *Drawing*: `flames()` gives each fire as drawn at the last air tick:
  `Surface(owner, voxel)` per burning brick of a solid (its first burning
  voxel), `Pool(owner, cell)` per burning area, `Spray(i)` per metre cube
  of lit drops (`i` its first drop), and `Vent` per opening, each with its
  power inside, Heskestad's height `0.235 Q^{2/5} − 1.02 D`, its width and
  its soot.
- *The plume's air*: a fire's plume entrains at least `Q / 3.0 MJ/kg`
  (the air its heat burned, Huggett), and a compartment's plumes no more
  fresh air than its vents let in (Kawagoe). What holds a layer past flashover near 1,000 °C, not the ~2,300 °C of its air burnt with nothing lost, is the heat it loses: to walls whose surface warms as a thick
  wall's does, out at the vents, and to the unburnt fuel it heats (a
  ventilated room's test: 800–1,300 °C from 4 to 8 minutes). An edit that only makes a voxel another row (a burn
  row stepping down) leaves the layer's runs and compartments, the point
  sources' sight and the flames about burning faces as they were.

**What a game calls.** Rows say how a material takes heat, burns, flows
and bears (`Material::thermal`, `burns`, `flows`, `gives`, `weakens`, `shear_mpa`, `soaks`);
then:

| To | Call |
|---|---|
| heat or cool matter | `heat(owner, voxel, J)`, `set_temperature`, `temperature`, `hot(owner)` |
| set the gas the matter meets | `set_air(Air)` (ambient), `set_surroundings(Some(..))` (a user's own gas; none: the engine's layer) |
| add a fire not of matter | `add_burner(Burner)`, `set_burner(i, None)` |
| light matter | `ignite(owner, voxel)`, `ignite_at(point)` |
| blow | `set_wind(Vec2)`, or `Air::wind` |
| pour a liquid | `pour(owner, at, material, m³)`; tanks are liquid voxels in a body |
| draw | `flames()`, `smoke()`, `plumes()`, `films(owner)`, `drops()`, `gas(face)` |
| bear load | `stand()` once the structure is built; then `sags()`, `strain`, `carries`, `gave()` (what gave, how) |
| read the books | `ledger()` (heat), `liquid_ledger(material)`, `fire_books()`, `ventilation_limit(at)` |
| tune the rates | `set_system_rates(Rates { heat_every, air_every, films_every, load_work, bear_cells, gap_layers })` |
| see the cost | `matter_work()` (`MatterWork`: each system's time, items, calls) |

## 14. What the matter carries

The load (`load/`) solves, per component, one scalar linear problem whose
answer is exact for vertical equilibrium, and reads the bending moments
from it by Marcus's analogy for plates (Timoshenko & Woinowsky-Krieger:
for a simply supported plate the moment sum `𝓜 = (M_x + M_y)/(1 + ν)`
satisfies `∇²𝓜 = −q`, nought on the supports). It runs over the still
matter and the static bodies upright within 15°, once `stand()` is
called; moving bodies are rigid and their contacts crush them, with two
exceptions. A body of at least `Rates::landing_kg` (0, the default: none)
stopped hard is read for as long as its stop lasts: what it landed on holds
it, its weight is `1 + v²/(2·0.5 m)/g` for the speed `v` it lost, and what is
over its strength goes at once, ductile links too (`load/landing.rs`: a rigid
contact stops a body in a step, which says nothing of the force, so the stop
is taken to be half a metre of columns yielding). And a moving body told
`set_bears_load` is read as a static body once it stands upright (under
0.05 m/s, within 15°), what it rests on holding it, until it tips.

- **Cells** are `bear_cells³` voxels (`Rates::bear_cells`; 0: the fewest
  making 0.5 m). A cell is structural if a voxel of it is
  (`shear_mpa > 0`). A cell that is not is weight only: its weight goes to
  the structural cell under it in its column (or the ground).
- A **stack** is a vertical run of structural cells joined by uncracked
  structural faces: one unknown `φ`, rigid along its height. It is
  **grounded** (`φ = 0`) when the run of matter under its bottom, through
  matter that carries nothing, reaches what `Physics::held` holds (a
  structural voxel under it is another stack's, which it rests on, and
  does not ground it). What is held is the ground, in no stack.
- A **link** joins two stacks side by side over the cells they share: its
  fibres are the structural voxel pairs across uncracked faces, each
  carrying what the weaker of the two carries, mode by mode (read through
  the slenderer voxel's section, each force the lesser of the two
  voxels': a slender steel strut into a slab is the steel's area at the
  steel's strength, or the slab's force if that is less, never the
  strut's area at the slab's strength), its own plastic moment `f Z_own`
  the lesser of the two voxels' (whichever comes first), its `E A` and own
  `E I_own` the two half voxels in series; its conductance `c = Σ E k_E (I_own + A d²) / s_c³`
  about the fibres' centroid, `A = f s²` and `I_own = section · A s² (2 −
  f)/12` (a smeared voxel read as a thin square tube, a solid at `f = 1`).
- A **component** is a connected set of ungrounded stacks; it is solved
  alone, `Σ c_ij (φ_i − φ_j) = W_i`, by conjugate gradients with a Jacobi
  preconditioner, warm started, to a residual of 1e-3 of its load (400
  iterations at most), as far as `Rates::load_work` cell updates go each
  step, shared: in rounds, every component not converged the same
  iterations, what one converging early leaves going to the others (when
  the work does not buy them one each, one each in order). Taken in order
  as before, the first component took all the work, reserved whether it
  used it or not, and the merged upper tower of a strike went unsolved
  for seconds; shared, the struck tower's first second matches a run whose
  every component converges each step (1,138 voxels buckled against 1,120,
  67.3 kt standing against 67.7). One with nothing grounded beside it is let go (`give_way` releases from it, a walk from one of its voxels at a voxel a cell), parted first from what would hang it by matter that carries nothing: the weight-only matter riding on it comes down with it, cut from what does not ride on it (a mine's roof slab under till). The walk
  joins two voxels of a kind (both structural, or both weight only) across
  any uncracked face, but a structural voxel and a weight-only one only
  down: the weight-only voxel rests on the structural one under it, and
  holds a structural one over it up only where its run under that one
  reaches the ground, as a stack is grounded through it (voxphys's
  `give.rs` `rests`). So no partition, pane or furniture holds a storey up
  sideways, nor hangs one storey from another: what the load says
  carries nothing holds nothing up.

From `φ`: the shear in a link `V = c (φ_i − φ_j)`; the moment along the
load's path, stacks taken in rising `φ`, `M_i = Σ_down (V/V_out)(M_j c/c_j + V s_c)`, `c_j` the stiffest link of `j`
(nought at the ground: exactly `s_c c φ` where `c` is uniform, so a simply
supported span gets `wL²/8`, and a cantilever's root moment is read at its
tip; told `Rates::plates_share`, what bends beside a stiffer beam at its own
height shares its curvature, not its moment, so a plate along a girder is read
its own span's. That is off by default: without it a floor beside a stiff frame
is over-read, which is what brings a burning tower down in time, and a tower
reading it stands much longer); the axial force down each stack from its top, its
cells' weight and what its links bring in. Capacities are the row's
strengths times `k_y,θ` (moduli `k_E,θ`) at each voxel's temperature:
crushed and pulled over a cell's weakest slice; a link sheared (`Σ τ A`)
and bent (the plastic moment about the axis where crushed above balances
pulled below, plus each fibre's `f Z_own`, `Z_own = section · A s (0.25 +
0.125 (1 − f))`; an all-brittle one by the elastic `bend · s t²/6` per
strip). A stack in compression also buckles, segment by segment between
restraints (a cell with a link of `c > 0`; the stack's ends are pins),
by EN 1993-1-2 §4.2.3.2: `λ̄_θ = √(N_pl,θ / N_cr,θ)` with `N_pl,θ` the
weakest slice's squash load and `N_cr,θ = π² E I / L²` from its least
stiff slice about its weaker axis (`k_E,θ E`, the fibres' own `I` and
their parallel-axis terms), `L` from pin to pin (a restraint's middle);
`φ = ½(1 + α λ̄_θ + λ̄_θ²)`, `χ = 1/(φ + √(φ² − λ̄_θ²))`, `α = 0.65
√(235/f_y)` (0.49 all brittle), and `χ = 1` for `λ̄_θ ≤ 0.2` (EN 1993-1-1
§6.3.1.2(4)). When a floor falls away, its restraint goes and `L` grows.
A section wider than a cell buckles cell by cell (each stack alone).
`strain` and `carries` read a cell's utilisation and forces. A grounded
stack with no component beside it is checked alone (a column under a
weight).

At each check the links and sections over 1 within 10 % of the component's worst give together (past a worst of 2, within `0.9 · 2 / worst`: far past its strength nothing waits its turn), but of links on one path of the load only
the one furthest along it: a cantilever crumbles from its tip, a strip a
solve; and of a stack in compression only its worst cell. A link sheared,
or bent and all brittle, is cracked; a stack pulled apart is cracked
across; a stack crushed has a gap knocked out of it at the failed cell
(`Rates::gap_layers` cells), and one buckled the middle third of its
segment (at least `gap_layers`): a crack would leave the block above
sitting on the stub, carrying compression through the contact. `give_way` cracks and knocks them out (each knocked voxel told in `gave`, `How::Crushed` or `Buckled`) and releases what is no longer held. Where those are the last of what holds a structure up and its weight's middle lies outside them, their gaps are cracks: it stands on the stubs as it leaves, and a rigid block tips about them by its contacts. A tower cut down one side goes over that side, as far as its cut lets it lean. A component is
solved again only when an edit, a crack, a release or a load touches it:
a cold structure is never solved again.

**Sagging.** A ductile link bent past its plastic moment does not break.
At a grounded stack it is the pin the solve takes it for; between two
stacks not grounded it is a span's hinge (the one bent most, one per
component), and the span hangs as a cable of sag `δ = L/16` (estimated:
NIST NCSTAR 1 reports about 1 m over 18 m), carrying its load as before
with a pull `T = M/δ` per strip, `2wL` for a uniform strip. `L` is the
span's length along the load's path, down `φ` from each end of the
hinge to a support. The span is every stack reached from the hinge
without passing a support: a grounded stack, or one whose links are on
the mean 4× stiffer than the link it is reached by (a beam under a slab).
A hinge makes the span a mechanism only where it is on a yield line: the
span cut into parts by every link bent past its plastic moment, the
hinge's two ends in different parts (yield-line theory). A slab bent over
at one place and whole round it (a struck column hanging from its floors,
a hole's edge) carries by bending round the hinge and does not sag. A
group of parts that no support holds and that meets at most one part a
support holds is a flap (a cantilever bent through at its root): it does
not hang, it drops, its yield line cracked (`How::Bent`). Otherwise the
span hangs between its supports as a cable.
`T` pulls each support where the span hangs from it: each segment beside
that link takes `M = T ℓ/4` (a point load at mid-height of its length `ℓ`
between pins), and its buckling utilisation becomes `N/N_b + M/M_p`
(EN 1993-1-1 §6.3.3, linear; `M_p` the least plastic moment of its cells'
slices bent along the pull), so a column beside a sagging floor bows in
and buckles. If `T` is over what the hinge takes pulled or a support's
link takes sheared, the span is let go, at the hinge's own strip: its
pull is taken by its anchors, the links where the hinge's path down the
load (from each end, by least `φ`) reaches a support. A cable pulled past
what its hinge takes tears there (`How::Torn`); one whose anchors shear
lets go of them (`Sheared`); the rest of the span keeps its other
supports, so a hinge over a strike does not crack every support of every
floor its span reaches. Only a flap drops whole: its yield line cracked,
it parts from the weight-only matter (which carries no tension) under it
and from what is not its own round the weight-only matter it carries
(walls, glass, contents up to the next floor), and pulls nothing. `sags()` lists every span
sagging in the last check (its stacks, `δ`, `T`), one let go included.

**Contacts.** What other owners press on a stood owner is a load: each
report's push along gravity, shared over its points, onto the stack
that bears each one's matter (the voxel half a voxel on along the push:
its stack, or the first stack under it through the matter it rests on,
weight-only; none if that matter ends over air: a push in a storey's air
or over a hole loads no floor below), as the stack's floor answers it:
an oscillator of a floor's first period (0.2 s, damping 5 %, both
estimated) driven by the push, integrated exactly over each step. So a
blow of impulse `I` over a step loads the floor `I ω` (`ω = 2π / 0.2 s`),
not `I / dt`; a load put on at once, twice its weight at first, settling
to its weight; a load put on slowly, its weight. That answer is held at
its peak for 0.5 s (estimated) so a blow lasting two steps is not missed
by a solve taking twenty. A component whose load changes so by over 5 %, or one of its
stacks' by over 25 % (both estimated), is checked at once on its last
answer scaled to the new load (`φ` times `W_now / W_solved`: exact when
the blow is spread like the dead load, by the solve's linearity) and
solved again; a grounded stack so pressed is checked again alone. Loads
that move slowly and spread out (the films' weight, read each heat tick,
and a cell reweighed: a contents voxel stepping down its burn rows) move
only their component's load, through the 5 % trigger; the 25 % on one
stack is for blows. Scaled by `k ≥ 1`, what each stack not pressed and
each link carries is at most `k` times what it did (weights stay, what the
links bring scales), so a settled component whose worst at its last check
times `k` is under 1 has only its pressed stacks checked, alone; one that
is mid-solve is checked whole. Its span sagging scales too (every
moment `k` times: the same hinge, span and length, a pull `k` times, and
no link newly bent over), so one that sags is checked so only if its sag's
utilisation times `k` is under 1, its pull scaled.

An edit makes its cell columns again in place: a stack with the extent it
had (where it starts, how many cells, grounded or not) keeps its id, its
component, its held contact and its films' weight, its cells written over;
a link joining the same stacks over the same cells is written over. A
column is read again only from the bottom of the highest stack starting
under the cells edited to under the first stack starting over them (lower
while what is read starts with weight-only cells, which weigh on the stack
under; higher while the stack over it is grounded otherwise now), and a
link read again only where it spans cells edited, or joins a stack made
anew: a link reads only its own cells' voxels either side of its face.
What a component carries depends only on its loads and its links'
stiffness, so it is found again only where a stack of it, or a link
between two of its stacks, came or went: by one search from each place it
changed, taken a stack at a time in turn, those that meet joined, until
at most one search per component has not run out (each piece of it holds
a place it changed), so the pieces cost about all but the largest, and
are the components a walk of the whole finds, numbered alike; solved again where a link to the ground came,
went or stiffened (grounded stacks join no component, so a column cut or
crushed leaves the floors it holds the same components); and otherwise
scored again on its last answer where a capacity moved, its weight told to
the triggers. A grounded stack beside a component is checked alone once a
step after the components it meets were (a column meets every floor). The
contacts crush matter where two meet (engine §7): a floor falling on an
equal floor crushes into it rather than pressing it whole, so its push on
the one below is small, and in some starts the floors below catch it
(T17, open: stopping a storey's fall within the ~5 cm a floor's
connections give takes ~80× its weight, so the floors below are meant to
give in turn).

**Heat.** After each heat swap, a brick whose hottest voxel moved 1 K
since its cells were last read has the capacities of its cells whose own
hottest structural voxel moved 1 K read again in place (and the links of
their stacks there); those stacks are scored again on their last answer
(what they carry has not moved), and their component checked whole only
where one is now over 1, or the span it sags by may not hang as it did:
its hinge bent over less than it was, a warmed link bent over as much as
it, or its pull now over what its hinge or its supports' links take
(else only the span's utilisation is read again: the hinge, the span,
its length and its pull are as they were, and a storey's floor, ~0.1 s
to judge whole, warms every heat tick). A brick whose hottest crossed a
50 K band since it was last solved also has its links' stiffness read
again, and its components are solved again at the next tenth heat swap
(at most once a second: the stiffness only shares the load out). So a column heated through `k_y,θ = μ` gives
within a kelvin of it. In the contacts, the stress a voxel gives at
(`Column::gives`) is times `hot_factor`, its row's `k_y,θ` at its
temperature: a falling floor meets hot column stubs at their hot
strength.

