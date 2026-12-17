# References

Research and reference material for the game's simulation, gathered for
the architecture pass (`last-bevy:docs/history/architecture-pass-prompt.md`). The documents
themselves are kept here locally and not committed (most are under their
publishers' copyright): `scripts/fetch-references.sh` fetches them again.
Each entry says where it is from and what in this codebase it bears on.

## Rigid bodies, constraints and the solver (avian's ground)

Avian 0.7 is an impulse solver with soft constraints and substepping (the
"TGS Soft" / "soft step" family Box2D v3 uses), XPBD's descendant.

- **catto-2006-sequential-impulses.pdf**: Catto, *Fast and Simple Physics
  using Sequential Impulses* (GDC 2006). Accumulated impulses, warm
  starting, clamping, Baumgarte. Why a body teleported by writing its
  `Position` loses its warm start and contacts, and why impulses are
  accumulated per contact.
  <https://box2d.org/files/ErinCatto_SequentialImpulses_GDC2006.pdf>
- **catto-2009-modeling-solving-constraints.pdf**: Catto, *Modeling and
  Solving Constraints* (GDC 2009). Jacobians, effective mass, how a joint
  is a constraint and what mass ratios do to convergence (the ragdoll
  joints, the seat's fixed joint, the wrist's revolute joint to a gun).
  <https://box2d.org/files/ErinCatto_ModelingAndSolvingConstraints_GDC2009.pdf>
- **catto-2011-soft-constraints.pdf**: Catto, *Soft Constraints* (GDC
  2011). Constraints as springs with a frequency and a damping ratio,
  independent of the step: the right way to write a joint's compliance,
  a motor's stiffness (`AngularMotor` spring-damper), a suspension.
  <https://box2d.org/files/ErinCatto_SoftConstraints_GDC2011.pdf>
- **catto-2013-continuous-collision.pdf**: Catto, *Continuous Collision*
  (GDC 2013). Time of impact, conservative advancement, speculative
  contacts. Read with `SweptCcd`'s rewind of both bodies to the meeting
  (vehicles fuzz 4c) and with thin walls tunnelled through.
  <https://box2d.org/files/ErinCatto_ContinuousCollision_GDC2013.pdf>
- **catto-2014-understanding-constraints.pdf**: Catto, *Understanding
  Constraints* (GDC 2014). Joint frames, limits, motors, what goes wrong
  with large mass ratios and long chains.
  <https://box2d.org/files/ErinCatto_UnderstandingConstraints_GDC2014.pdf>
- **catto-2024-solver2d.html**: Catto, *Solver2D* (2024). Eight solvers
  compared on the same stacks, ragdolls and chains; why soft step with
  relaxation was chosen. The behaviour to expect of avian under heavy
  mass ratios (a 2 t vehicle on a 1.5 kg forearm).
  <https://box2d.org/posts/2024/02/solver2d/>
- **macklin-2016-xpbd.pdf**: Macklin, Müller, Chentanez, *XPBD:
  Position-Based Simulation of Compliant Constrained Dynamics* (MIG
  2016). Compliance in physical units independent of the step and the
  iteration count.
  <https://matthias-research.github.io/pages/publications/XPBD.pdf>
- **macklin-2019-small-steps.pdf**: Macklin, Storey et al., *Small Steps
  in Physics Simulation* (SCA 2019). Many substeps of one iteration beat
  few steps of many: the reasoning behind `SubstepCount(12)` and its cost.
  <https://mmacklin.com/smallsteps.pdf>
- **muller-2020-detailed-rigid-body-xpbd.pdf**: Müller et al., *Detailed
  Rigid Body Simulation with Extended Position Based Dynamics* (SCA 2020).
  Rigid bodies, joints with limits and motors, contacts with friction in
  XPBD; joint limits on swing and twist as the ragdolls use them.
  <https://matthias-research.github.io/pages/publications/PBDBodies.pdf>
- **baraff-1997-rigid-body-dynamics-1.pdf**, **-2.pdf**: Baraff, *An
  Introduction to Physically Based Modeling: Rigid Body Simulation I and
  II* (SIGGRAPH 1997 course). State, inertia tensors in world and body
  frames, quaternion integration, contact forces: the vehicle's
  `build::mass` inertia, the rider's balance torques.
  <https://www.cs.cmu.edu/~baraff/sigcourse/>
- **witkin-1997-constrained-dynamics.pdf**: Witkin, *Constrained
  Dynamics* (same course). Constraint forces from the Jacobian; why a
  hand-written "pull it back" is a bad constraint.

## Vehicles: tyres, longitudinal dynamics, single-track vehicles

- **jacobson-chalmers-vehicle-dynamics-compendium.pdf**: Jacobson et al.,
  *Vehicle Dynamics Compendium* (Chalmers, MMF062). A whole course:
  tyre forces (slip, brush model, combined slip and the friction
  ellipse), rolling resistance, powertrain (clutch, gears, engine
  torque maps, engine braking), braking, the bicycle (single-track)
  model of a car's handling, load transfer. The reference for
  `vehicle::drive`.
  <https://publications.lib.chalmers.se/records/fulltext/244369/244369.pdf>
- **liu-tsfs02-longitudinal-dynamics.pdf**: Linköping, *Vehicle Dynamics
  and Control, Lecture 2*: longitudinal forces (traction, rolling,
  aerodynamic, grade) as a short summary.
  <https://fs.isy.liu.se/courses/TSFS02/Lectures/Lecture2.pdf>
- **chalmers-519652-tyre-models.pdf**: Romano, Bruzelius, Jacobson,
  *Unsteady-state brush theory* (Vehicle System Dynamics 59, 2021). The
  brush model and its transient (relaxation length) form: tyre forces
  that build up over a distance rolled, not at once, which is what keeps
  a slip model stable at low speed (the `max(2.0)` floors in the rider's
  model and slip at a standstill).
  <https://research.chalmers.se/publication/519652/file/519652_Fulltext.pdf>
- **meijaard-2007-bicycle-benchmark.pdf**: Meijaard, Papadopoulos, Ruina,
  Schwab, *Linearized dynamics equations for the balance and steer of a
  bicycle: a benchmark and review* (Proc. R. Soc. A 463, 2007). The
  Whipple model's equations of motion with benchmark numbers: weave and
  capsize modes, the self-stable speed range. The model the motorcycle's
  hand-written balance (`ridden`, `self_stable`, `most_lean`) stands in
  for, and a benchmark a correct one can be tested against.
  doi:10.1098/rspa.2007.1857
- **kooijman-2011-bicycle-self-stable.pdf**: Kooijman et al., *A Bicycle
  Can Be Self-Stable Without Gyroscopic or Caster Effects* (Science 332,
  2011). What makes a single-track vehicle self-stable (mass
  distribution, steer geometry), not one cause.
- **limebeer-sharp-2006-bicycles-motorcycles-models.pdf**: Limebeer,
  Sharp, *Bicycles, Motorcycles, and Models* (IEEE Control Systems 26,
  2006). Motorcycle models with tyre relaxation and frame flexibility,
  rider steering control (countersteering), wobble and weave: how a
  rider's steering torque, not a target lean, drives a motorcycle.
  <https://spiral.imperial.ac.uk/handle/10044/1/4326>

Cited for `vehicle::drive` and `fixtures.grip`, not fetched (books):

- Wong, *Theory of Ground Vehicles* (4th ed., Wiley 2008), table 1.4:
  each road's peak and sliding coefficients of adhesion (`fixtures.grip`:
  a tyre's force peaks a little slip in and falls to the sliding one
  locked), and passenger tyres' rolling resistance.
- Heywood, *Internal Combustion Engine Fundamentals* (McGraw-Hill 1988),
  ch. 13: a four-stroke engine's total friction mean effective pressure
  against its speed (`drive::friction_nm`: the engine braking with its
  throttle shut).
- Gillespie, *Fundamentals of Vehicle Dynamics* (SAE 1992): light trucks'
  ride frequencies and damping ratios; with Jacobson's compendium (its
  typical car: tyres 250 kN/m, dampers 0.4 to 0.6 of critical; the ideal
  clutch, eq. 3.4; powershift transmissions, 3.2.1.3).
- Cossalter, *Motorcycle Dynamics* (2nd ed., 2006): a motorcycle tyre's
  radial stiffness.
- Wang, *Effect of polymer-filler and filler-filler interactions on
  dynamic properties of filled vulcanizates* (Rubber Chem. Technol. 71,
  1998): a tread compound's loss factor (tan δ) at its running heat, 0.1
  to 0.2: the tread's damping at rest (`drive::tread`).

## Bodies that balance (the boundaries pass, `last-bevy:docs/history/boundaries.md`)

Whether a 3D jointed body can stand and walk by its own muscles (the
gate before a one-body rewrite goes past a locked torso).

- **yin-2007-simbicon.pdf**: Yin, Loken, van de Panne, *SIMBICON: Simple
  Biped Locomotion Control* (SIGGRAPH 2007). A walking ragdoll from a
  state machine of joint targets, PD torques and a balance feedback on
  the swing hip: the smallest controller known to walk and take shoves
  in 3D, and the size class of the controller option A would need.
  <https://www.cs.ubc.ca/~van/papers/2007-siggraph-simbicon.pdf>
- **coros-2010-generalized-biped-walking.pdf**: Coros, Beaudoin, van de
  Panne, *Generalized Biped Walking Control* (SIGGRAPH 2010). Walking,
  turning and stopping across speeds and body proportions, with an
  inverted-pendulum foot placement and virtual forces on the stance leg
  (the same virtual model control `body::rise` uses).
  <https://www.cs.ubc.ca/~van/papers/2010-TOG-gbwc/index.html>
- **tan-2011-stable-pd.pdf**: Tan, Liu, Turk, *Stable Proportional-
  Derivative Controllers* (IEEE CG&A 31, 2011). A PD muscle computed
  against the next step's state, stable at stiff gains and large steps:
  the answer to `arch/stand`'s "muscles soft under load" when torques
  are applied once a step outside the solver.
  <https://www.cc.gatech.edu/~turk/my_papers/stable_pd.pdf>
- Pratt, Chew, Torres, Dilworth, Pratt, *Virtual Model Control: An
  Intuitive Approach for Bipedal Locomotion* (IJRR 20, 2001): the
  getting-up controller's model (`body/rise.rs`). Not fetched.
- Harbo, Brincks, Andersen, *Maximal isokinetic and isometric muscle
  strength of major muscle groups related to age, body mass, height,
  and sex in 178 healthy subjects* (Eur. J. Appl. Physiol. 112, 267,
  2012): isometric flexion and extension norms at the shoulder, elbow
  and wrist (Biodex System 3). The arms' hold (`body.ron`'s `hold`:
  `shoulder_nm`, `elbow_nm`, `wrist_nm`): the wrist's muscle is all that
  turns a gun held in one hand against its forearm (the hand's joint to
  the gun holds only its place), so a support arm driven into that gun
  wins against it. Not fetched.

## Solvers and engines compared (the boundaries pass)

- **avian-440-replace-xpbd-joints.html**: avian issue #440, *Replace
  XPBD joint solver*. Upstream's plan to solve joints with the contacts
  (soft step) instead of XPBD after them: the cause of the loaded-loop
  creep (stage 7, seed 6203) and of `death::settle`.
  <https://github.com/avianphysics/avian/issues/440>
- **avian-1078-fix-joint-damping.html**: avian PR #1078, *Fix
  joint_damping* (open). Joint damping as a couple through each body's
  inverse inertia, so angular momentum holds: what `death::tissue`
  stands in for. To be cherry-picked into the fork. Related, read with
  `gh`: #986 (angle limits ignored for low-inertia bodies), #989 and
  #1076 (the island panic), #1037 (solver bodies moved to a resource,
  which breaks `physics::turned_inertia`), #1079.
  <https://github.com/avianphysics/avian/pull/1078>
- **box2d-v3.1-release.html**: Box2D v3.1 release notes. Rolling
  resistance and tangent speed solved inside the contact solver (an
  angular friction bounded by the normal impulse times the radius): the
  model for moving `physics::Rolling` into the fork.
  <https://github.com/erincatto/box2d/releases/tag/v3.1.0>
- **rapier-joints.html**: Rapier's joints guide. Impulse joints solved
  with the contacts, and multibody (reduced-coordinate) joints with
  motors on every axis: what a switch from avian would buy for bodies.
  <https://rapier.rs/docs/user_guides/rust/joints/>
- **physx-5-advanced-collision.html**: PhysX 5, *Advanced Collision
  Detection*, contact modification (`PxContactSet::setMaxImpulse`). The
  one engine with a per-contact impulse cap: the precedent for a crash
  as a contact that yields at the matter's strength.
  <https://nvidia-omniverse.github.io/PhysX/physx/5.4.1/docs/AdvancedCollisionDetection.html>

Read in source, not fetched: parry 0.27's voxel shape and its contacts
(`parry3d-0.27.0/src/shape/voxels/`,
`query/contact_manifolds/contact_manifolds_voxels_*.rs`; why a voxel
shape cannot meet a half-space, and its internal-edge handling), and
avian 0.7's `AnyCollider` (`avian3d-0.7.0/src/collision/collider/mod.rs`;
why a custom collider over the matter meets no other collider type).

## Collisions with people, wounds, bodies

- **batista-2008-pedestrian-throw-model.pdf**: Batista, *A Simple Throw
  Model for Frontal Vehicle-Pedestrian Collisions* (2008). Throw distance
  against impact speed, with Searle's, Wood's and others' models compared:
  what `vehicle::crash::strike` and the struck tests should reproduce.
  <https://arxiv.org/abs/0803.2402>
- **de-leva-1996-segment-inertia.pdf**: de Leva, *Adjustments to
  Zatsiorsky-Seluyanov's Segment Inertia Parameters* (J. Biomech. 29,
  1996). Each body segment's mass share, centre of mass and radii of
  gyration: the ragdoll's masses and inertias (`death::kg`,
  `MassPropertiesBundle::from_shape` on the segments' shapes) should
  agree with these, and the thin limbs' axial inertia (vehicles fuzz 3:
  a forearm spun at 500 rad/s) is one of them.
- **carr-2018-gelatine-wound-ballistics.html**: Carr et al., *The use of
  gelatine in wound ballistics research* (Int. J. Legal Med., 2018).
  Depth of penetration and temporary cavity in tissue simulants: the
  ground for the wound model's tissue resistance. 10 % gelatine at 4 °C
  gives depths within 3 % of living swine tissue's for the bullets
  compared, so the tissue row is fitted to the published 10 % depths
  of the game's rounds (`consistency.rs`). The 4.5 mm calibration BB
  is not met: the row's strength (0.1 MPa, a drag-dominated fit) takes
  it 21 cm where 10 % gelatine stops it in some 8.5; a strength that
  stops it there (1.7 MPa) wants the shapes' drag in tissue fitted
  apart from their drag in walls (architecture-pass status, stage 4).
  <https://pmc.ncbi.nlm.nih.gov/articles/PMC6208714/>

## Ballistics and blasts

- **US Army FM 3-06.11**, *Combined Arms Operations in Urban Terrain* (2002),
  chapter 7, Table 7-2 (5.56 mm, 25 to 100 m, bursts in a U: 8 in reinforced
  concrete, a first hole after 35 rounds, a loophole after 250; 9 in double
  brick, 70 and 120) and Table 7-5 (7.62 mm: 8 in reinforced concrete, a 7 in
  hole after 100; 9 in double brick through after 45): concrete's and
  brick's `knock_j` are fitted to them (`materials.ron`).
  <https://www.theblackvault.com/documents/fm/fm30611/ch7.pdf>
- **ryan-2023-v50-database.csv**: Ryan, Sushma, Kumar et al., *Ballistic
  limit (V50) database* (Mendeley Data, 2023, CC BY 4.0;
  doi:10.17632/4f92y6jzzh.2). 1,084 measured ballistic limits from the
  armour literature (ARL reports, ISB papers), with the obliquity of
  each. Eight aluminium armours shot with .30 APM2 at 0° and 30° give
  V50(30°) / V50(0°) of 1.07 to 1.16, within a few per cent of what the
  path through the plate (t / cos θ) alone predicts: the slant counted
  once (`ballistics::path`, `consistency.rs`'s slanted plate).
  <https://data.mendeley.com/datasets/4f92y6jzzh/2>
- **Forrestal, Børvik, Warren, Chen 2014**, *Perforation of 6082-T651
  Aluminum Plates with 7.62 mm APM2 Bullets at Normal and Oblique
  Impacts* (Experimental Mechanics 54, 471-481; in the database above):
  V50 of 501, 516, 580 and 718 m/s at 0°, 15°, 30° and 45° into 20 mm.
  The path alone gives 30° within its spread and 45° some 10 % low.

- **Kinney, Graham 1985**, *Explosive Shocks in Air* (2nd ed., Springer).
  A TNT charge's side-on overpressure and impulse in free air by
  Hopkinson-Cranz scaled distance Z = R / W^⅓: the blast's push
  (`BlastRelation::impulse`). Its impulse fit agrees with the
  Kingery-Bulmash curves of UFC 3-340-02 to the factor a surface burst's
  doubled charge makes (the curves' coefficients as Shin et al., KNS
  2026, list them).
  <https://www.kns.org/files/pre_paper/55/26S-347-신영훈.pdf>
- **Axelsson, Yelverton 1996**, *Chest wall velocity as a predictor of
  nonauditory blast injury in a complex wave environment* (J. Trauma
  40, 31S-37S). The chest wall as a mass of about 2 kg over 0.082 m²
  driven by the blast; injury by its speed (none under 3.6 m/s, severe
  past 7.5 to 16.9): the blast drives the wall over the area the chest
  presents to it, at its impulse over that area on the wall's mass and a
  plate's over it (`BlastRelation::chest_wall_speed`); past 3.6 m/s, the
  wall's kinetic energy past that speed's tears the lung nearest the
  blast, as much as the lung's matter holds (`rounds::blast`). The
  effective mass as
  Courtney and Courtney (2011, arXiv:1102.1508) restate it.
  <https://arxiv.org/abs/1102.1508>

## Voxels and rays

- **amanatides-woo-1987-voxel-traversal.pdf**: Amanatides, Woo, *A Fast
  Voxel Traversal Algorithm for Ray Tracing* (Eurographics 1987). The
  exact grid walk (tMax, tDelta) every voxel ray here is a version of
  (`voxels::ray`'s quarters walk, the GPU's sight rays): a reference to
  test the walks against, cell for cell.
  <http://www.cse.yorku.ca/~amana/research/grid.pdf>

## Numbers, time, determinism

- **goldberg-1991-floating-point.html**: Goldberg, *What Every Computer
  Scientist Should Know About Floating-Point Arithmetic* (ACM Computing
  Surveys 23, 1991). Cancellation, epsilons that mean something, why f32
  at x = -200 m has 15 µm steps (fine) and why `1e-3` guards are not.
  <https://docs.oracle.com/cd/E19957-01/806-3568/ncg_goldberg.html>
- **fiedler-2004-fix-your-timestep.html**: Fiedler, *Fix Your Timestep!*
  The fixed step, the accumulator and interpolation: the 120 Hz step and
  `TransformInterpolation`.
  <https://gafferongames.com/post/fix_your_timestep/>
- **fiedler-floating-point-determinism.html**: Fiedler, *Floating Point
  Determinism*. What it takes for a run to replay the same: one build,
  one architecture, no unordered iteration feeding results (the fuzz
  harness's seeds rely on it).
  <https://gafferongames.com/post/floating_point_determinism/>

## Types and testing

- **kennedy-1996-units-of-measure-thesis.pdf**: Kennedy, *Programming
  Languages and Dimensions* (Cambridge TR-391, 1996). Units of measure as
  types, checked and inferred: the theory behind giving metres, seconds,
  radians, newtons and joules their own types (in Rust, newtypes or the
  `uom` crate) so a velocity is never added to a position.
  <https://www.cl.cam.ac.uk/techreports/UCAM-CL-TR-391.pdf>
- **claessen-hughes-2000-quickcheck.pdf**: Claessen, Hughes, *QuickCheck:
  A Lightweight Tool for Random Testing of Haskell Programs* (ICFP 2000).
  Properties, generators, shrinking: what the vehicles' fuzz harness is
  a hand-made case of, and what `proptest` gives the rest of the code.
  <https://www.cs.tufts.edu/~nr/cs257/archive/john-hughes/quick.pdf>
- **chen-2018-metamorphic-testing.pdf**: Chen et al., *Metamorphic
  Testing: A Review of Challenges and Opportunities* (ACM Computing
  Surveys 51, 2018). Testing what has no exact expected output (a
  simulation) by relations between runs: mirrored worlds give mirrored
  results, a scene translated runs the same, twice the mass needs twice
  the force.
  <https://homes.cs.washington.edu/~rjust/courses/CSE503/2021_02_12-reading2.pdf>

## Voxel contacts and the engine of our own (`last-bevy:docs/one-truth.md` §2)

Voxagon's blog refuses plain `curl` (HTTP 466); the fetch script's browser user agent gets it.

- **guendelman-2003-nonconvex-rigid-bodies.pdf**: Guendelman, Bridson, Fedkiw, *Nonconvex Rigid Bodies with Stacking* (SIGGRAPH 2003). One body's sample points against the other's signed distance grid, normal = ∇φ, shock propagation for stacks. The method of 2.3, both ways. <https://www.cs.ubc.ca/~rbridson/docs/rigid_bodies.pdf>
- **mcneely-1999-voxel-sampling.html**: McNeely, Puterbaugh, Troy, *Six Degree-of-Freedom Haptic Rendering Using Voxel Sampling* (SIGGRAPH 1999). A point shell against a voxel map at 1 kHz; normals from tangent planes, not voxel faces. Smoothed normals (2.3). <https://history.siggraph.org/?p=116409>
- **macklin-2020-sdf-collision.html**: Macklin, Erleben, Müller et al., *Local Optimization for Robust Signed Distance Field Collision* (2020). What point sampling misses (edges, corners) and a local fix. Risk R1. <https://di.ku.dk/english/research/groups/simulation/research-results/local-optimization-for-robust-signed-distance-field-collision/>
- **harada-2007-gpu-rigid-bodies.html**: Harada, *Real-Time Rigid Body Simulation on GPUs* (GPU Gems 3, ch. 29). Bodies as voxelised spheres, penalty contacts. Why sphere-against-sphere is bumpy, and why 2.3 samples a field instead. <https://developer.nvidia.com/gpugems/GPUGems3/gpugems3_ch29.html>
- **catto-2023-simulation-islands.html**: Catto, *Simulation Islands*. Persistent islands, merge now and split late, deterministic sleep (2.6). <https://box2d.org/posts/2023/10/simulation-islands/>
- **catto-2024-determinism.html**: Catto, *Determinism*. What exact replay needs (2.4). <https://box2d.org/posts/2024/08/determinism/>
- **catto-2024-box2d-3.0.html**: Catto, *Releasing Box2D 3.0*. Speculative contacts plus time of impact; graph colouring (2.3, 2.4). <https://box2d.org/posts/2024/08/releasing-box2d-3.0/>
- **catto-2020-ghost-collisions.html**: Catto, *Ghost Collisions*. Internal edges catching sliding shapes: the seams of 2.3. <https://box2d.org/posts/2020/06/ghost-collisions/>
- **catto-2026-box3d.html**: Catto, *Announcing Box3D* (2026). Voxels handled by building meshes at runtime. The alternative, and its costs. <https://box2d.org/posts/2026/06/announcing-box3d/>
- **catto-2026-replay.html**: Catto, *Replay* (2026). A snapshot plus calls plus a per-step hash: the fuzz harness's replay check. <https://box2d.org/posts/2026/06/replay/>
- **jolt-architecture.md**: Rouwe, *Jolt Physics Architecture*. Determinism rules, contact point pruning to four (2.3), internal edge removal, sleeping. <https://raw.githubusercontent.com/jrouwe/JoltPhysics/master/Docs/Architecture.md>
- **gustafsson-2024-sed-teardown.txt**: *Software Engineering Daily 1772: Teardown* (transcript, Dec 2024). Voxel collision easier than expected; no structural integrity (2.7). <https://softwareengineeringdaily.com/wp-content/uploads/2024/12/SED1772-Teardown.txt>
- **gustafsson-2024-year-summary.html**: Voxagon, *Year summary* (2024). The new engine: substepping instead of iterations, a parallel solver for piles. <https://blog.voxagon.se/2024/12/29/year-summary.html>
- **gustafsson-2026-teardown-multiplayer.html**: Voxagon, *The unlikely story of Teardown Multiplayer* (2026). The engine is not deterministic; destruction is in fixed point. <https://blog.voxagon.se/2026/03/13/teardown-multiplayer.html>
- **roblox-2018-voxel-terrain-physics.html**: Roblox, *Voxel Terrain: Physics* (2018). 8³ chunks, one-bit masks for the broad phase, a mesh for the narrow phase. <https://about.roblox.com/newsroom/2018/01/voxel-terrain-physics>
- **physx-sdf-collision-guide.html**: NVIDIA, *Omni Physics collision guide* (SDF section). SDF contacts; thin shapes under two cells are lost (2.3, sheets). <https://docs.omniverse.nvidia.com/kit/docs/omni_physics/108.0/dev_guide/guides/collision_guide.html>

### The engine's constants (`crates/physics`) and its test surfaces

- **box2d-v3-constants.h**: Catto, Box2D v3 `src/constants.h` and
  `include/box2d/types.h` (`b2DefaultWorldDef`). The engine's solver
  constants: the linear slop (`B2_LINEAR_SLOP`, 0.005 m: overlap left
  alone, not pushed out), the sleep threshold (`sleepThreshold`, 0.05 m/s
  of a body's fastest point) and time to sleep (`B2_TIME_TO_SLEEP`, 0.5 s),
  the contact stiffness capped at a quarter of the substep rate
  (`contactHertz = min(contactHertz, 0.25 * substepRate)`) with damping
  ratio 10, the restitution threshold (1 m/s), and the materials' mixing
  (friction the geometric mean; restitution and rolling resistance the
  greater). <https://github.com/erincatto/box2d/blob/main/src/constants.h>
- **The averaging's spreads** are measured properties of the content: the
  still matter's (3.5 voxels) from the ramps' treads (3 to 8 voxels,
  `facility.ron`, `small.ron`), the bodies' (2 voxels) from a 30 cm voxel
  ball's roundness (G1, `last-bevy:docs/history/one-truth-status.md`).
- **engineering-toolbox-friction.html**: *Friction and Friction
  Coefficients* (The Engineering ToolBox): the materials' friction
  (below, "The materials' friction").
  <https://www.engineeringtoolbox.com/friction-coefficients-d_778.html>
- **engineering-toolbox-rolling.html**: *Rolling Resistance* (The
  Engineering ToolBox). Rubber tyres on concrete 0.01 to 0.015: the test
  concrete's rolling resistance (0.015).
  <https://www.engineeringtoolbox.com/rolling-friction-resistance-d_1303.html>
- **The joints' softness**: Box2D v3's (`b2DefaultWorldDef`:
  `jointHertz` twice the contact's, `jointDampingRatio` 2), in the same
  `box2d-v3-constants.h`.
- **wood-handbook-2021-ch7.pdf**: USDA Forest Products Laboratory, *Wood
  Handbook: Wood as an Engineering Material* (FPL-GTR-282, 2021), ch. 7,
  "Fasteners": a smooth nail's withdrawal, p = 54.12 G^(5/2) D L (N; D and
  L in mm), and its lateral load at the proportional limit, p = K D^(3/2)
  (K 66.38 for softwoods of specific gravity 0.48 to 0.52): the board
  wall's nails in the destruction gate (`crates/sim/tests/all/engine/
  destruction.rs`, two 8d common nails a plank end).
  <https://www.fpl.fs.usda.gov/documnts/fplgtr/fplgtr282/chapter_07_fpl_gtr282.pdf>

### The materials' friction (`materials.ron`'s `friction` and `pairs`)

A friction coefficient is measured of a pair of materials, not of one:
where the pair met is listed (`pairs`, by the two solids) the contact
takes it; elsewhere the geometric mean of the two rows' own (`friction`,
the row against itself where that is measured; Box2D's mixing,
`box2d-v3-constants.h`). The engine has one coefficient a contact, for
sticking and sliding: each value is its source's static one, clean and
dry, a range's middle.

- **engineering-toolbox-friction.html** (above), static, clean and dry.
  Rows' own: wood on wood 0.25 to 0.5 (0.38), steel on steel 0.5 to 0.8
  (0.65: mild, armour, parkerized and blued steel), glass on glass 0.9 to
  1.0 (0.95), cast iron on cast iron 1.1, aluminium on aluminium 1.05 to
  1.35 (1.2), rubber on rubber 1.16, nylon on nylon 0.15 to 0.25 (0.2:
  glass-filled nylon, nylon fabric and webbing), polyethylene on
  polyethylene 0.2, cotton on cotton 0.3 (gauze), masonry on brick 0.6 to
  0.7 (brick, 0.65). Pairs: wood on concrete 0.62, wood on brick 0.6, wood
  on clean metal 0.2 to 0.6 (0.4), rubber on dry concrete 0.6 to 0.85
  (0.72), rubber on dry asphalt 0.9, brass on steel 0.51, brass on cast
  iron 0.3, copper on steel 0.53 (gilding metal), glass on metal 0.5 to
  0.7 (0.6), aluminium on mild steel 0.61, nylon on steel 0.4,
  polyethylene on steel 0.2, skin on metals 0.8 to 1.0 (0.9).
- **ACI 318-19** §22.9.4.2 (shear friction's μ): concrete cast against
  hardened concrete not roughened 0.6 (concrete's own), against as-rolled
  structural steel 0.7 (the pair mild steel on concrete).
- **Scott and Bush 2023**: J. Scott and T. R. Bush, "Determining frictional
  properties of pants and cushion cover materials using human soft tissue
  and a rigid sled and how they affect seated shear forces", *Journal of
  Biomechanics* 147, 111450, table 2 (sled, static): denim on a vinyl
  cushion cover 0.61, sweatpants 0.58; on a one-layer nylon cover 0.55
  and 0.52; human participants within 10 % of the sled. The pair skin on
  tyre rubber (0.6): a clothed body on a vehicle's seat, whose tyre
  rubber stands for its foam and cover; it holds a seated rider across
  (`vehicle::seat::grip`, the seat joint's `Holds::grip`).
  <https://doi.org/10.1016/j.jbiomech.2023.111450>
- Not measured [U]: the grounds (asphalt, gravel, earth, turf, mud), sand,
  drywall, ceramic, aramid and the body's tissues against themselves:
  0.6, as most of the dry pairs measured are; brass and gilding metal
  against themselves 0.25, a fired case's on the floor (`ballistics.ron`).
  A liquid none; tyre rubber none (a tyre meets the ground by the tyre
  model, `last-bevy:docs/one-truth.md` §2.10).

### The materials' stiffness (`materials.ron`'s `modulus_mpa` and `poisson`)

A contact is a spring of the two voxels that meet, pressed end to end
(`crates/physics`, `Physics::spring`): k = E*·s²/h, each sample its own
spring (Winkler's foundation), 1/E* = Σ (1 − ν²)/E (Hertz's combined
modulus), h the two voxels' depth; its hertz √(k/m)/2π, never past Box2D's
cap (above). Pressed in, not stretched: a soft tissue's modulus in tension
is 10 to 1,000 times its modulus indented (McKee et al. 2011), and only the
indented one is a contact's. [U] marks a figure recalled from a handbook or
a datasheet not read at its source, or chosen within a wide range.

- **Johnson 1985**, *Contact Mechanics* (Cambridge), ch. 4–5: Hertz's
  combined modulus, and the elastic (Winkler) foundation, p = (E*/h)·δ, a
  thin layer's pressure for its compression [U: its section number].
- **ACI 318-19** §19.2.2.1: concrete's E = 4700√f'c (MPa): 25,700 MPa for
  the row's 30 MPa, 26,000 here; ν 0.2 (uncracked, EN 1992-1-1 §3.1.3).
  Asphalt: a dense mix's resilient modulus 1 to 10 GPa with its
  temperature, 3,000 MPa here [U].
- **TMS 402** (Building Code for Masonry Structures): clay masonry's
  E = 700 f'm: 10,500 MPa for the row's 15 MPa, 10,000 here; ν 0.2 [U].
- **Drywall**: Rigips' declaration of performance for Rigidur H (gypsum
  fibreboard), through the board some 300 MPa (in its plane 1.2 to 3.6
  GPa) [U: plain plasterboard not found]; ν 0.2 [U].
  <https://www.rigips.de/en/documents/leistungserklarung/rigidur-h-15-le-2504-en.pdf>
- **Wood Handbook** (FPL-GTR-282, 2021), ch. 5, table 5-1: softwoods' E
  along the grain 9 to 14 GPa, across it E_R/E_L about 0.07 and E_T/E_L
  0.05: 0.45 to 1 GPa. A board is met on its face, across its grain:
  700 MPa here [U: chosen within the range]; ν 0.3 (ν_LR).
  <https://www.fpl.fs.usda.gov/documnts/fplgtr/fplgtr282/chapter_05_fpl_gtr282.pdf>
- **EN 1993-1-1** §3.2.6: steel's E 210,000 MPa, ν 0.3 (mild and armour
  steel; hardening barely moves it). AISI 4140 (parkerized and blued
  parts), 205,000 MPa and ν 0.29; aluminium 7075-T6 71,700 MPa and 0.33;
  cartridge brass C26000 110,000 and 0.375; gilding metal C22000 115,000
  and 0.307; grey cast iron 100 to 130 GPa (115,000 here) and 0.26;
  glass-filled nylon PA66-GF30 about 9,000 MPa dry and 0.35 (MatWeb's
  datasheets) [U: not fetched].
- **EN 572-1**: soda-lime glass, E 70,000 MPa, ν 0.2 (0.22 here).
- **Gent 1958**, *On the relation between indentation hardness and
  Young's modulus* (Trans. IRI 34, 46-57): a Shore A 60 to 70 tyre
  rubber 3.6 to 5.5 MPa (4.5 here); natural rubber 1 to 5 MPa (3 here);
  ν 0.49 (nearly incompressible) [U: hardness of the game's rubbers].
- **Bowles 1996**, *Foundation Analysis and Design* (5th ed.), table 2-8,
  soils' E: loose sand 10 to 25 MPa (the sandbags' sand, 18 here),
  dense sand 50 to 80, sand and gravel 100 to 200 (gravel, 150), soft
  clay 5 to 25 (mud, 5), the earth road's 50, turf's topsoil as loose
  sand (18); ν 0.3 to 0.35 [U: the table read as geotechdata.info
  reproduces it]. <https://www.geotechdata.info/parameter/soil-elastic-young-modulus>
- **Ceramic armour**: alumina 99.5 % some 370 GPa, silicon carbide 410 to
  450, boron carbide 450 (makers' datasheets): 400,000 MPa here, ν 0.2
  [U]. **UHMWPE** laminate (a rifle plate) through its thickness a few
  GPa (3,000 MPa here); **aramid** and **nylon** fabric and webbing as a
  pack, through it, compacting at some MPa (5 here); **gauze** packed,
  far softer (0.5 here) [U: all four estimates; their fibres are 70 to
  120 GPa along, which a contact does not meet].
- **Fluids** (water, diesel, petrol, air) have no Young's modulus: what
  stands is their bulk modulus, what each resists confined (water 2,200
  MPa; diesel some 1,500 and petrol 1,300 [U]; air's adiabatic 0.142 MPa,
  1.4 × 101 kPa), with ν nought so that E/(1 − ν²) is it.
- **Soft tissue as a body bears on it**: Zheng and Mak 1999, *Effective
  elastic properties for lower limb soft tissues from manual indentation
  experiment* (IEEE Trans. Rehabil. Eng. 7, 257-267): skin, fat and
  muscle together in vivo 10 to 90 kPa, with ν 0.45. The `tissue` row
  (flesh as one: the gelatin block, a test's body) 40 kPa [U: chosen
  within the range, as the pressures under a lying body come out at the
  measured spine-board ones, 11 and 20 to 31 kPa: Keller et al. 2005,
  Main and Lovell 1996, `last-bevy:docs/history/one-truth-status.md`]; 10 % gelatin's
  instantaneous stiffness 20 to 29 kPa is near it.
  <https://research.polyu.edu.hk/en/publications/effective-elastic-properties-for-lower-limb-soft-tissues-from-man/>
- **Isogai et al. 2022**, in-vivo indentation of the buttock: subcutaneous
  fat 26 ± 19 kPa at 1 N (the `fat` row), gluteal muscle 62 kPa at 5 N
  (`muscle`), both stiffening tenfold and more by 30 N.
  <https://pmc.ncbi.nlm.nih.gov/articles/PMC9711973>
- **McKee et al. 2011**, *Indentation versus tensile measurements of
  Young's modulus for soft biological tissues* (Tissue Eng. B 17,
  155-164), table 2's indentation means: skin about 85 kPa (`skin`, the
  scalp's), spinal cord and grey matter about 3 kPa (`spinal cord`).
  <https://pmc.ncbi.nlm.nih.gov/articles/PMC3099446>
- **Budday et al. 2015**, *Mechanical properties of gray and white matter
  brain tissue by indentation* (J. Mech. Behav. Biomed. Mater. 46,
  318-330): grey 1.39, white 1.90 kPa (`brain`, 1.6, their mean).
- **Liver**: transient elastography (FibroScan, E = 3ρv²) in livers
  without known disease, 4.8 ± 1.3 kPa (`liver`; *Transient elastographic
  evaluation of subjects without known hepatic pathology*, J. Gastrointest.
  Liver Dis. 2009).
  <https://www.jgld.ro/jgld/index.php/jgld/article/view/2009.1.9>
- **Lung**: parenchyma by micro-indentation 1.4 ± 0.4 kPa (`lung`).
  <https://pmc.ncbi.nlm.nih.gov/articles/PMC6192579>
- **Heart**: human myocardium biopsies, across the fibre 26 ± 12 kPa
  (`heart`; along it 52), as the review *Passive myocardial mechanical
  properties: meaning, measurement, models* (2021) gives them.
  <https://www.ncbi.nlm.nih.gov/pmc/articles/PMC8555034/>
- **Intestine**: the small intestine's incremental modulus 17 to 24 kPa
  round it, 23 to 32 along (rat) [U: an animal's]; `intestine` 20.
- **Reilly and Burstein 1975**, *The elastic and ultimate properties of
  compact bone tissue* (J. Biomech. 8, 393-405): human femoral cortex
  17.9 GPa along, 10.1 across (`bone`, 10,100 MPa: met across); ν 0.3
  [U: their ratios span 0.3 to 0.6].
  <https://doi.org/10.1016/0021-9290(75)90075-5>

### The flesh's hysteresis (`materials.ron`'s `hysteresis`; rolling on soft matter)

What a soft contact loses pressed in and let go: each sample's spring
gives back all but a share α of the work pressing it in. Rolled, the
matter ahead is pressed in and that behind springs back short, so the
pressure leans ahead and holds the roll back (`solver::Constraint::
hysteresis`). A row with no figure is elastic (α nought): only the body's
outer tissues, what a body lies on, carry one.

- **Greenwood, Minshall and Tabor 1961**, *Hysteresis losses in rolling
  and sliding friction* (Proc. R. Soc. A 259, 480-507), after **Tabor
  1955**, *The mechanism of rolling friction* (Proc. R. Soc. A 229,
  198-220): rolling friction as a share α of the elastic work put in
  while loading, lost. Worked here for the engine's Winkler foundation
  (stiffness κ a square metre, Johnson 1985 above): a cylinder of radius
  R pressed d in bears over ±a (a² = 2Rd) a load (4/3)κad a length;
  rolled a length, each piece of the foundation is pressed to d and let
  go, ½κd² put in, α of it lost, so the force holding it back is
  (3/16)·α·(a/R) of the load, a torque of (3/16)·α·a a newton about its
  middle (for Hertz's half-space instead, Greenwood and Tabor's (2/3π)·α·
  (a/R)). Persson 2010, *Rolling friction for hard cylinder and sphere on
  viscoelastic solid* (Eur. Phys. J. E 33, 327), sets the model out and
  checks it against a viscoelastic solution. [U: the 1961 paper not read
  at its source; its account as Persson and Johnson give it.]
  <https://arxiv.org/abs/1008.4493>
- **Hsu et al. 2007**, *Altered energy dissipation ratio of the plantar
  soft tissues under the metatarsal heads in patients with type 2
  diabetes mellitus* (Clin. Biomech. 22, 67-73): loading and unloading
  in vivo at about 5 cm/s, the energy dissipation ratio (the loop's area
  over the work loading) of healthy soft tissue about 28 %, diabetic
  36 %. `skin`, `fat`, `muscle`, `tissue` and the scalp 0.28 [U: the
  figures as a secondary account reports them, and a pad of the sole's,
  not a limb's: limb tissue's own ratio not found. Aerts et al. 1995
  (J. Biomech. 28, 1299-1308) measure the isolated heel pad's at 46 to
  65 %; Vannah and Childress 1996 (J. Rehabil. Res. Dev. 33, 239-252) find
  the calf's under 7 N always hysteretic, its loop within 10 % of the
  most force].
  <https://doi.org/10.1016/j.clinbiomech.2006.06.009>

### Thin sheets crushed (`crates/physics/src/sheet.rs`; the user's decision of 2026-10-11)

Paywalled: not fetched. The research behind the decision is
`last-bevy:docs/history/one-truth-status.md`, "Stage P3b" and "Stage P3c".

- **Wierzbicki and Abramowicz 1983**, *On the crushing mechanics of
  thin-walled structures*, Journal of Applied Mechanics 50(4a), 727–734
  (doi:10.1115/1.3167137). The superfolding element: a square tube of wall
  t and side C folds progressively at a mean force Pm = 9.56 σ0 t^(5/3)
  C^(1/3), each fold H = 0.99 t^(1/3) C^(2/3) long. Used also for where a
  crushed sheet's matter goes (`physics::fold_to`): its lobes stand out of
  and into its wall by about H, 2.5 cm for the pickup's 1.6 mm panels 0.1 m
  wide, a voxel at 1/32 m; so a fold's matter is moved to the voxel next
  along the push or one beside it, and the stack is closed up once those
  are full.
- **Abramowicz and Jones 1984**, *Dynamic axial crushing of square tubes*,
  International Journal of Impact Engineering 2(2), 179–208
  (doi:10.1016/0734-743X(84)90005-8). With the effective crushing distance
  (a fold flattens to about 0.73 of its length, the folded metal stacked):
  Pm = 13.06 σ0 t^(5/3) C^(1/3), the form compared with tests. Shared over
  the tube's perimeter 4C, a sheet in its plane folds at
  13.06/4 · σ0 t^(5/3) C^(−2/3) a metre of its edge: over a voxel's face,
  its smeared strength (σ0 · t/s) times 13.06/4 · (t/C)^(2/3), at most 1.
  For a rectangular tube C is the mean of its sides (common practice); the
  engine gives each wall its own width (`sheet.rs`'s test: a 3 × 7 voxel
  rail of 4 mm steel within 7 % of the mean-side Pm).
- **Jones 1989**, *Structural Impact* (Cambridge University Press), ch. 2:
  a fully clamped beam's static plastic collapse under a uniform pressure,
  p = 16 M0/L² over its span L, M0 = σ0 t²/4 a metre: a sheet's panel
  pushed square on, its edges joined to the walls about it.
- **NHTSA NCAP full-frontal tests** (rigid barrier, 56 km/h) of five
  2.06–2.85 t pickups (2022 Nissan Frontier, 2022 Toyota Tundra, 2023
  Hyundai Santa Cruz, 2024 Toyota Tacoma, 2025 Nissan Frontier): static
  crush 0.43–0.69 m (the mean of C1–C6), mean forces 370–680 kN: gate G3's
  0.4–0.7 m for the pickup at 50 km/h.

### Plates under a patch (`crates/physics/src/sheet.rs`; the orchestrator's decision of 2026-10-12)

A sheet or plate met square on carries the load on the patch it is met
over as a whole plate, not voxel by voxel. Paywalled or out of print:
not fetched; the forms below are the textbooks' standard results.

- **Johansen 1962**, *Yield-line Theory* (Cement and Concrete
  Association, London; Danish 1943): a concentrated load on a plate
  continuous past it collapses it by a fan of yield lines at P = 2π(m +
  m′) (m′ = m clamped: 4πm), at a free edge half that, π(m + m′);
  orthotropic, by the affinity theorem, m = √(m_along m_across). A load
  over a central patch of radius a in a clamped disc of radius R: P =
  2π(m + m′)/(1 − 2a/3R) (Jones 1989, ch. 2, the circular plate under a
  central patch; at a = R it is the uniform pressure's 12 m/R²).
- **Jones 1989**, *Structural Impact*, ch. 2 (a clamped beam's collapse
  under a load over its middle, 8 Mp/(L − a)), ch. 7 (plates past a
  deflection of their thickness carry the load as a membrane at N0 = σ0
  t; the load found from an assumed shape by its work: a frustum bent W
  under a patch, P = π N0 W (r + a)/(r − a)) and ch. 11 (a blunt load
  perforates a thin plate by plugging, the shear round it at its shear
  strength, σ0/√3 by von Mises).
- **Hillerborg 1975**, *Strip Method of Design* (Viewpoint): a load on all
  of a plate shared between strips each way, each at its capacity, is
  held (the lower-bound theorem).
- **Wood Handbook** (FPL-GTR-282, 2021), ch. 5, table 5-3a: Douglas-fir
  (coast) at 12 % moisture, tension across the grain 2.3 MPa: wood's
  `bend_across_mpa` [U: recalled from the table, its fetch failed].
- **EN 1996-1-1** table 3.6: brick masonry's flexural strength along its
  courses (the plane of failure across the bed joints, fxk2) 0.4 MPa:
  brick's `bend_mpa`, along a wall's longer span; across its bed joints
  (fxk1) 0.1: its `bend_across_mpa` [U: recalled].

### Chain link (`fixtures.ron`'s fence)

- **ASTM A392**, *Zinc-Coated Steel Chain-Link Fence Fabric*: 9 gauge
  (0.148 in, 3.76 mm) wire in a 2 in (50.8 mm) mesh among its standard
  fabrics: two wires to each mesh's width, 2/0.0508 = 39.4 m of wire a
  square metre, 437 cm³ of steel (3.4 kg) [U: the gauge and mesh as the
  standard lists them, recalled, not fetched]. Laid as a row of voxels one
  in three up the fence, each row 1.31 mm deep holds as much steel a
  square metre.

### Walls in bending (`materials.ron`'s `bend_mpa`; `crates/physics/src/sheet.rs`'s plates)

A plate or sheet met square on breaks in bending at its modulus of rupture
(the face stress at the breaking load by the elastic formula 6M/t²), as a
strip clamped at both edges under a uniform pressure (Roark, above in
`sheet.rs`: 12 Mb/L²). [U] as above.

- **Ventsel and Krauthammer 2001**, *Thin Plates and Shells: Theory,
  Analysis, and Applications* (CRC Press), §1.1: plates by their least
  span to thickness b/h, thick under about 10, thin from 10 to about 100,
  membranes past: a plate is read as bending from b/h ≥ 10 (as
  Frontiers in Built Environment 2022, doi:10.3389/fbuil.2022.991061,
  restates it).
- **ACI 318-19** §19.2.3.1: concrete's modulus of rupture
  fr = 0.62 λ √f'c: 3.4 MPa for the row's 30 MPa.
- **EN 1996-1-1** (Eurocode 6) table 3.6: masonry's characteristic
  flexural strength, clay units in general-purpose mortar, the plane of
  failure parallel to the bed joints (a wall bent over its height) fxk1
  0.1 MPa (perpendicular, fxk2, 0.4) [U: recalled, not fetched].
- **EN 520** (gypsum plasterboards), the least breaking loads of a 12.5 mm
  board over a 350 mm span, 300 mm wide: 550 N along its paper's run, 210 N
  across: 3PL/(2bt²) gives 6.2 and 2.35 MPa; the weaker, 2.4 MPa, as a
  panel bent both ways cracks along it [U: the test's geometry recalled].
- **Wood Handbook** (FPL-GTR-282, 2021), ch. 5, table 5-3a: Douglas-fir
  (coast) at 12 % moisture, modulus of rupture 85 MPa along the grain,
  compression across it 5.5 MPa (the row's crush 5) [U: recalled from the
  table, its fetch failed]. A board is sawn along its grain: a wall of
  boards bends along it.
- **EN 572-1**: soda-lime float glass's characteristic bending strength,
  45 MPa (tempered, EN 12150, 120: the row keeps the annealed figure).
- **ASTM A48** class 35 grey cast iron: tensile strength 250 MPa (its
  modulus of rupture is higher; the tensile figure taken) [U].

## Bodies, tissues and wounds as matter (`last-bevy:docs/one-truth.md` §3)

- **itis-tissue-properties-v4.1**: Hasgall et al., *IT'IS Database for
  thermal and electromagnetic parameters of biological tissues*, v4.1
  (IT'IS Foundation, 2022). Density and blood perfusion for each tissue
  (muscle about 1,090 kg/m³, fat 911, cortical bone 1,908, lung inflated
  394, brain about 1,045, blood 1,050; to be read from the table when the
  rows go in): the body's tissue rows and the torn tissue's bleed.
  <https://itis.swiss/virtual-population/tissue-properties/database/>
- **Reilly and Burstein 1975**, *The elastic and ultimate properties of
  compact bone tissue* (J. Biomech. 8, 393-405, doi:10.1016/0021-9290(75)90075-5):
  human femoral cortical bone's ultimate compressive strength, 193 MPa
  along the bone and 133 MPa across it: the bone row's `crush_mpa` (across,
  the weaker).
- **yeadon-1990-inertia-model.pdf**: Yeadon, *The simulation of aerial
  movement, II: a mathematical inertia model of the human body* (J.
  Biomech. 23, 67-74, 1990). Forty solids from 95 measurements, with
  densities, give segment inertias and the whole body's mass within 2 to
  3 %: the precedent for masses from geometry and density, and the M2
  gate's margin.
  <https://dspace.lboro.ac.uk/dspace-jspui/bitstream/2134/5299/3/yeadon1990b%5B1%5D.pdf>
- **Dempster 1955**, *Space requirements of the seated operator* (WADC
  TR 55-159), its segment densities as Winter (2009, table 4.1) gives them:
  the densities in section 2.3's measurement.
- **ANSUR II**: Gordon et al., *2012 Anthropometric Survey of U.S. Army
  Personnel* (NSRDEC TR-15/007, 2014). Breadths, depths and circumferences
  at levels of the trunk and limbs: the body's cross-sections (`body.ron`
  already cites its means). <https://www.openlab.psu.edu/ansur2/>
- **ICRP Publication 110** (2009), *Adult Reference Computational Phantoms*,
  and **ICRP Publication 89** (2002), *Basic anatomical and physiological
  data*. Voxel humans of segmented tissues (voxels of a few millimetres)
  whose organ masses were adjusted to reference values: the precedent for
  the body as tissue voxels; organ masses and blood volume for the M2 and
  M4 checks. <https://www.icrp.org/publication.asp?id=ICRP%20Publication%20110>
- **patrick-1989-fbi-handgun-wounding.html**: Patrick, *Handgun Wounding
  Factors and Effectiveness* (FBI Academy Firearms Training Unit, 1989).
  Only the brain or upper spinal cord stops at once; 10 to 15 s of action
  after the heart is destroyed; temporary cavities damage only inelastic
  organs (liver, brain): the consciousness rules and the tissue
  thresholds.
  <https://archive.org/details/fbi-handgun-wounding-factors-and-effectiveness>
- **Fackler, Malinowski 1985**, *The wound profile: a visual method for
  quantifying gunshot wound components* (J. Trauma 25, 522-529).
  The permanent and temporary cavity along each round's depth: the tissue
  rows' `knock_j` (140 J a 1/32 m voxel) is fitted to it. A 9 mm FMJ's
  permanent cavity is its own width all the way (no voxel of it crushed
  whole; it loses at most 125 J in a voxel); a 5.56 M193's is up to 7 cm
  across (whole voxels; it loses 716 to 156 J in its first four): between
  the two, their middle. Its profiles' numbers as **Hollerman, Fackler et
  al. 1990**, *Gunshot wounds: 1. Bullets, ballistics, and mechanisms of
  injury* (AJR 155, 685-690), and **Fackler 1989**, *Wounding patterns of
  military rifle bullets* (International Defense Review 1/1989), give them:
  the M193 at 943 m/s point forward some 12 cm, its cavities from 11 to
  30 cm; the 7.62x51 point forward 16 cm. (The tissue's drag here has no
  yaw: a rifle's cavity opens at the entry, not where it yaws.)
  <https://doi.org/10.1097/00005373-198506000-00009>
  <https://wrrb.ca/sites/default/files/Hollermann%201990.pdf>
- **Kneubuehl (ed.) 2011**, *Wound Ballistics: Basics and Applications*
  (Springer). Thresholds for skin and bone (a compact bone's penetration
  needs some 60 m/s): the bone row's strength.
  <https://doi.org/10.1007/978-3-642-20356-5>
- **Williams, Leggett 1989**, *Reference values for resting blood flow to
  organs of man* (Clin. Phys. Physiol. Meas. 10, 187-217), as **ICRP 89**'s
  Table 2.39 gives them for the reference male (shares of the cardiac
  output: brain 12 %, heart 4 %, liver 6.5 % arterial and 19 % portal, gut
  15 %, skeletal muscle 17 %, skin 5 %, adipose 5 %, skeleton 5 %, kidneys
  19 %): `physiology.ron`'s `beds`. Each bed's share flows through all its
  tissue in the built body alike, so the tissues' flows add up to what the
  heart sends (`physiology::perfuse`); the great vessels carry the flows of
  the segments they feed.
  <https://doi.org/10.1088/0143-0815/10/3/001>
- **Guyton and Hall**, *Textbook of Medical Physiology* (13th ed., 2016),
  ch. 20 and 21: a resting cardiac output of some 5 l/min, muscle blood
  flow from 3 to 4 ml/min/100 g at rest to 50 to 80 in strenuous exercise
  (some 15 times): `physiology.ron`'s `cardiac_output_ml_min` and
  `work.most`.
- **ACSM's Guidelines for Exercise Testing and Prescription** (10th ed.,
  2017), the metabolic equations: oxygen uptake 3.5 ml/kg/min at rest, plus
  0.1 for each m/min walked, 0.2 run; a fit young man's most some 45: how
  hard a body works at its pace (`physiology.ron`'s `work`).
- **de Leva 1996** (above, **de-leva-1996-segment-inertia.pdf**): the men's
  segment masses as shares of the body's (head 6.94 %, trunk 43.46 %, upper
  arm 2.71 %, forearm 1.62 %, hand 0.61 %, thigh 14.16 %, shank 4.33 %,
  foot 1.37 %): `body.ron`'s segments' `share`, each segment built until
  its voxels weigh it, the whole 78 kg (`body_kg`).
- **ATLS** (American College of Surgeons, 10th ed., 2018), hypovolaemic
  shock classes (I under 15 % lost, II 15-30, III 30-40, IV over 40), with
  **Mutschler et al. 2013**, *Renaissance of base deficit for the initial
  assessment of trauma patients* (Crit. Care 17, R42), which shows the
  classes' signs track poorly in real patients: the 40 % line for losing
  consciousness, and the caveat on it.
  <https://pmc.ncbi.nlm.nih.gov/articles/PMC3672495/>
- **NIJ Standard 0101.06** (2008), *Ballistic Resistance of Body Armor*.
  Backface signature at most 44 mm in clay, and the shot pattern of its
  tests: the plates' M4 gates, and what rigid voxel plates lose.
  <https://www.ojp.gov/pdffiles1/nij/223054.pdf>

- **IT'IS perfusion** (the database above, v4.1, DOI
  10.13099/VIP21000-04-1; its download Database-V4-1.zip, the
  "Heat Transfer Rate (ml/min/kg)" column's means): skin 106.4,
  subcutaneous fat 32.7, muscle 36.7, cortical bone 10, brain 558.6,
  spinal cord 160.3, heart muscle 1,026.1, lung (inflated) 400.9, liver
  860.5, small intestine 1,026.25: `materials.ron`'s
  `perfusion_ml_min_kg`: which tissue is alive, and which hole gauze packs
  first. (What a wound bleeds is the beds' flows above: these rates, times
  the built body's tissue masses, add up to some 12 l/min, over twice a
  resting heart's output. v5.0 gives the lung 5,688, its pulmonary
  circulation counted; the rows keep v4.1's, the version cited.)
  <https://itis.swiss/assets/Downloads/TissueDb/Database-V4-1.zip>
- **ATLS** (above): an adult's blood some 70 ml/kg, 5.46 l for 78 kg:
  `physiology.ron`'s `blood_ml` (ICRP 89's reference male, 73 kg, has
  5.3 l).
- **Johnson and Holmquist 1994**, *An improved computational constitutive
  model for brittle materials* (AIP Conf. Proc. 309, 981-984): the JH-2
  model's AD-995 alumina, intact strength A 0.93 and fractured B 0.31
  (normalised): a cracked ceramic keeps a third of its strength, the
  ceramic row's `broken`.
- **Florence 1969**, *Interaction of projectiles and composite armor,
  part II* (AMMRC CR 69-15): the conoid a round crushes in a ceramic tile,
  its base the round's radius and twice the tile's thickness: what a stop
  cracks about it (`rounds/resolve.rs`), and the cone a round through it pushes its crushed
  matter out in, its half-angle atan 2 (`rounds/spall.rs`).
- **Recht and Ipson 1963**, *Ballistic perforation dynamics* (J. Appl.
  Mech. 30, 384-390): a plate perforated by plugging, the plug and the
  round leave at one speed, the round's momentum shared, m v / (m + M):
  the spall a round through a worn piece throws (`rounds/spall.rs`).
  <https://doi.org/10.1115/1.3636566>
- **Badurowicz et al. 2022**, *Experimental and numerical analysis of
  a 9x19 mm short-recoil pistol* (Defence Science Journal 72(3), tables
  1 and 2): on a rigid mount, the slide at 6.44 m/s at its peak and 2.99
  m/s at its rear stop (its stroke takes 1 − (2.99/6.44)², 0.784, of its
  peak energy), the barrel's locked travel 8 mm: a pistol's slide strokes
  on what the hand holding its frame took of its recoil by the unlock,
  that share squared of a rigid hold's energy (`weapon::strokes`).
  <http://web.archive.org/web/20220803010923id_/https://publications.drdo.gov.in/ojs/index.php/dsj/article/download/17040/7762/>
- **MIL-C-70599** (1987), *Carbine, 5.56 mm, M4*, §4.7.8.4.1: endurance
  strings fired from the hands, recoil unrestrained, to the same
  malfunction limits: a gas-operated gun cycles however it is held (only
  a short-recoil handgun's hold is read). <https://archive.org/details/mil-c-70599>
- **Teland and van Doormaal 2012**, *Blast wave injury prediction models
  for complex scenarios* (TNO), table 2: Axelsson and Yelverton's chest
  wall speeds as injury levels (none under 3.6 m/s; trace to slight 3.6
  to 7.5; slight to moderate 4.3 to 9.8; moderate to extensive 7.5 to
  16.9; half die past 12.8), restated: `ballistics.ron`'s
  `chest_wall_safe_mps`. The chest wall the blast drives is the torso's
  matter over the lungs' height as it presents itself to the blast
  (`rounds::blast::chest`): a standing body square on, 0.078 m², the
  paper's 0.082 within 5 %.
  <https://publications.tno.nl/publication/100441/4bnxxP/teland-2012-blast-076.pdf>

- **warnock-1985-cbd239-sound-transmission.html**: Warnock 1985, *Factors Affecting Sound Transmission Loss* (NRC
  Canadian Building Digest 239). The mass law (TL = 20 log₁₀(m f) − 48 dB,
  6 dB a doubling of mass) and a double wall's mass-air-mass resonance:
  sound through matter from its areal mass, and why a hollow thing is two
  skins without a guess.
  <https://web.mit.edu/parmstr/Public/NRCan/CanBldgDigests/cbd239_e.html>

Of these, `fetch-references.sh` can fetch the Yeadon, Patrick, Warnock,
Mutschler and NIJ files directly; the IT'IS table, ANSUR II and the ICRP
reports are web pages or data sets, and Dempster, Fackler, Kneubuehl,
ATLS and Williams and Leggett are under copyright (cite, don't fetch).

## Materials per voxel (`last-bevy:docs/one-truth.md` §3.4, stage M1)

- **Long 2006**: Long, *Architectural Acoustics* (Elsevier, 2006), ch. 9.
  The mass law for a single leaf in a diffuse field, TL = 20 log10(m f)
  − 47 dB (m its mass per area, kg/m², f the frequency, Hz), and that a
  wall's single-number rating sits about its 500 Hz loss: `materials.rs`'s
  `mass_law_db`, `senses.ron`'s `mass_law_hz`.
- **Warnock**, NRC Canada's measurements of gypsum board walls (*Sound
  transmission loss measurements through 190 mm and 140 mm blocks* and the
  IR-series on gypsum board partitions, 1980s): a single 12.7 mm gypsum
  board rates about STC 28, the M1 gate's figure for 12.5 mm drywall.
- **EN 590** (automotive diesel: 820 to 845 kg/m³ at 15 °C) and **EN 228**
  (petrol: 720 to 775 kg/m³): the `diesel` and `petrol` rows' densities,
  what fills a drum and the vehicles' tanks.

## Masses from matter (`last-bevy:docs/one-truth.md` §2.8, stage P0)

What each moving thing's voxels are checked against
(`crates/sim/tests/all/masses.rs`, and items' and vehicles' at load):

- **New Jersey barrier**: precast 32 in tall, 24 in across its foot and
  6 in across its top, some 4,000 lb for a 10 ft section (400 lb a foot,
  some 595 kg/m), as precast makers list it (e.g. Westcon Precast's New
  Jersey barrier; 48 Barriers' 10 ft section). The `Block` prop's model
  (its stepped profile) and its 1,190 kg for 2 m.
- **208 l (55 US gal) steel drums**: 18 to 22 kg empty for a 1.2 mm body
  (UN 1A1/1A2 drums as makers list them); the `Drum` and `Barrel` props.
- **Kerb weights**: Toyota's Hilux AN120 double cab 2.8 4x4 (some
  2,100 kg) and Kawasaki's KLR650 2022 (209 kg, its tank full), as in
  `vehicles.ron`: what each vehicle's voxels weigh within 5 %. A solid
  part's fill is its component's mass (the content's figure, e.g. the
  engine's some 230 kg with its accessories) over its box's solid.
- **Items**: each item's `mass_kg` is its maker's figure (the content's,
  as it has been); its model's `fill` is that over what its outline would
  weigh solid, and the load refuses an item whose matter is more than 5 %
  off it. A gun's figure is the gun as its maker weighs it, with the parts
  its sockets are issued with (a rifle with its barrel, bolt carrier and
  handguard, each its own item): its own model's fill is its figure less
  those parts' (the Maple M4's 3.3 kg less 1.28 kg: a whole M4 carbine
  weighs some 2.9 kg empty and 3.4 kg with 30 rounds, as its makers and
  the Army list it, so its receiver alone could never weigh 3.3).

- **Brass and gilding metal** (stage G): cartridge brass C26000 (70/30),
  8.53 g/cm³, yield some 360 MPa half hard; gilding metal C22000 (90/10),
  8.80 g/cm³, yield some 345 MPa half hard (MatWeb, Copper Development
  Association data sheets): a round's case and its bullet's jacket in an
  ammunition item's model (`items::shape`), their strengths the mild
  steel row's scaled by the yield, as the other item rows'.

## The picture, the air and causes (`last-bevy:docs/one-truth.md` §4)

- **wittens-2020-teardown-frame-teardown.html**: Wittens, *Teardown
  Frame Teardown* (2020). Per-object voxel volumes drawn in their own
  frames, with a world-aligned volume derived from them for lighting: the
  precedent for the one-way GPU map (`last-bevy:docs/one-truth.md` §4.3.3), and the
  fallback if drawing per-object matter costs too much.
  <https://acko.net/blog/teardown-frame-teardown/>
- **Mott 1947**, *Fragmentation of shell cases* (Proc. R. Soc. A 189).
  How a casing breaks into fragments, and their size statistics: the
  frag's fragments as pieces of its casing (§4.3.7).
  <https://doi.org/10.1098/rspa.1947.0042>
- **gurney-equations.html**: Gurney's equations (BRL Report 405, 1943),
  as summarised. A fragment's speed from the charge-to-casing mass ratio
  (§4.3.7). <https://en.wikipedia.org/wiki/Gurney_equations>
- **Cooper 1996**, *Explosives Engineering* (Wiley-VCH). Gurney
  velocities √(2E) by explosive (Composition B 2.70 km/s, TNT 2.44 km/s),
  the table the Gurney page above reproduces: the frag's fill
  (`items/grenades.ron`).
- **Mazonka 2012**, *Cumulative Probability of Blast Fragmentation
  Effect* (arXiv:1304.2285). Mott's distribution as used in practice:
  N(>m) = N exp(−√(m/μ)), N = M / 2μ, √μ = B t^⅚ d^⅓ (1 + t/d); with
  the Mott constant B of an explosive on mild steel (Composition B
  0.0554 lb^½ in^−7/6, 2.71 kg^½ m^−7/6, the JMEM figure): the frag's
  fragments' sizes (`rounds::blast::fragments`).
  <https://arxiv.org/abs/1304.2285>
- **PEO Soldier media roundtable on the Individual Carbine (2013)**, as
  reported by Soldier Systems Daily. The M4's 1,691 mean rounds between
  class I and II stoppages in the M855A1 qualification (fielded to a
  requirement of 600; the Improved Carbine's requirement 3,592): the one
  sound gun's remaining stoppage roll (`weapons.ron`'s
  `rounds_between_stoppages`). <https://soldiersystems.net/2013/06/14/breaking-peo-soldier-media-roundtable-individual-carbine-competition/>
- **Pandolf, Givoni, Goldman 1977**, *Predicting energy expenditure with
  loads while standing or walking very slowly* (J. Appl. Physiol. 43).
  The cost of carried mass: encumbrance by mass, not points (§4.3.7).
  <https://doi.org/10.1152/jappl.1977.43.4.577>
- **Middlebrooks, Green 1991**, *Sound localization by human listeners*
  (Annu. Rev. Psychol. 42). How far off a heard sound's direction is: a
  bot's error in placing what it hears (§4.3.5).
  <https://doi.org/10.1146/annurev.ps.42.020191.001031>
- **Makous, Middlebrooks 1990**, *Two-dimensional sound localization by
  human listeners* (J. Acoust. Soc. Am. 87, 2188–2200). Brief broadband
  sounds placed by turning to face them: the mean horizontal error about
  2° in front, growing to about 20° at the periphery; front-back
  confusions 2–10 %. The ends of a bot's error across the ground
  (`minds.ron`'s `heard_error_rad`; the confusions are left out).
  <https://doi.org/10.1121/1.399112>
- **stam-1999-stable-fluids.pdf**: Stam, *Stable Fluids* (SIGGRAPH 1999).
  A stable diffusion and advection step for the air field that carries
  smoke and hot gas (§4.3.4). The air (`sim::air`) has no wind yet, and its
  mixing at its step is far inside the explicit step's bound, so it steps
  in flux form (which keeps the mass exactly); Stam's scheme is for when a
  wind (stage I's hot gas) moves it.
  <https://www.dgp.toronto.edu/public_user/stam/reality/Research/pdf/ns.pdf>

## The air (`assets/data/air.ron`, `crates/sim/src/air.rs`)

- **Stull 1988**, *An Introduction to Boundary Layer Meteorology*
  (Kluwer), surface-layer similarity: the eddy diffusivity near the
  ground K = κ u* z (κ = 0.4, von Kármán's). With a light wind's friction
  velocity u* = 0.25 m/s at a body's height z = 1 m, K = 0.1 m²/s: how
  fast the air mixes what it carries (`mixing_m2_s`).
- **Stokes' law**: a small sphere settles at ρ g d² / 18 μ in air of
  viscosity μ (1.81 × 10⁻⁵ Pa·s at 15 °C): smoke at 0.8 µm some
  3 × 10⁻⁵ m/s, dust at 10 µm some 8 × 10⁻³ m/s.
- **van de Hulst 1957**, *Light Scattering by Small Particles* (Wiley):
  the extinction efficiency of particles as wide as light's wavelength
  and wider tends to 2 (the extinction paradox), so a kilogram of
  particles of diameter d and density ρ spread through the air takes
  3Q / (2 ρ d) m² of light (`AirDef::extinction_m2_kg`): smoke some
  2.7 m²/g, mineral dust at 10 µm some 0.12 m²/g.
- **National Research Council 1997**, *Toxicity of Military Smokes and
  Obscurants*, vol. 1 (National Academies Press). Field measurements of
  military smokes' particles: mass-median diameters 0.77 to 1.05 µm (the
  smoke's 0.8 µm). <https://nap.nationalacademies.org/read/5582/chapter/7>
- **The M18 coloured smoke grenade** (FAS Military Analysis Network;
  globalsecurity.org): 11.5 oz (0.326 kg) of smoke mixture, burning 50 to
  90 s; the coloured mixtures some 40 to 50 % dye, what goes up as smoke
  (`items/grenades.ron`: 0.15 kg over 70 s).
  <https://man.fas.org/dod-101/sys/land/m18.htm>
- **DOE-HDBK-3010-94**, *Airborne Release Fractions/Rates and Respirable
  Fractions for Nonreactor Nuclear Facilities* (US DOE, 1994), §4.3.3.2.2:
  the share of a brittle solid broken fine enough to hang in the air
  (≤ 10 µm) is A times the energy density handed it, A = 2 × 10⁻¹¹ cm³
  per g·cm²/s² (2 × 10⁻¹⁰ m³/J): the dust a strike knocks out of brittle
  matter (`dust_share_m3_j`, `AirDef::dust_kg`).
- **Koschmieder's relation**: a thing is lost to the eye at the
  visibility V = 3.912 / σ: the faintest the air keeps, 10⁻⁴ per m, is a
  visibility of 39 km (`faint_per_m`).

## Loose matter, coats and hot gas (`last-bevy:docs/one-truth.md` §4.3.1, §4.3.4, stage I)

- **Drag of what flies loose** (`world::loose`): a voxel knocked out
  tumbles, its mean presented area a quarter of its surface (Cauchy's
  surface-area formula for a convex body), at the fragment's drag
  coefficient (`ballistics.ron`); a drop is a sphere (the ball's). It
  rests where the face slopes less than its friction holds (tan θ ≤ μ, the
  angle of friction).
- **Wonder 2001**, *Blood Dynamics* (Academic Press): a passive drop of
  blood, about 0.05 ml (`wounds::blood::DROP_ML`).
- **Comiskey, Yarin and Attinger 2017**, *High-speed video analysis of
  forward and backward spattered blood droplets* (Forensic Sci. Int. 276,
  134-141) [U]: forward spatter's drops at up to some 10 m/s
  (`SPATTER_MPS`).
- **Winkler's foundation** (Johnson 1985, §4.4, above): a foot presses a
  layer of the ground h deep p h / E (`wounds::blood::press`): millimetres
  into mud (5 MPa), under one into turf (18 MPa), none to see into asphalt.
- **TNT equivalence**: a kilogram of TNT's equivalent is 4.184 MJ by
  convention (`air::hot::TNT_J_KG`).
- **Cooper 1996**, *Explosives Engineering* (Wiley-VCH) [U]: the gas
  volumes of detonation products at 0 °C and 1 atm, RDX 908 l/kg and TNT
  740 l/kg; Composition B's 60/40 some 0.84 m³/kg (`GAS_M3_KG`). With the
  heat left once the casing took its Gurney share, the products' volume at
  the air's pressure and their temperature follow (some 0.7 m across and
  2,800 K for the frag's fill).
- **Kistiakowsky-Wilson rules** (as Cooper gives them): an oxygen-short
  explosive's oxygen goes to CO, then H2O, the rest of its carbon left
  solid: TNT 18.5 % carbon, Composition B (40 % TNT) 7.4 % (`SOOT_SHARE`).
- **Kuhl, Forbes, Chandler, Oppenheim and Spektor 1998**, *Confined
  combustion of TNT explosion products in air* (Lawrence Livermore,
  UCRL-JC-131748) [U]: an oxygen-short charge's carbon and CO burn in the
  air its fireball mixes with (afterburning): no soot is left in the open
  air, only on what the fireball reached.
- **ASTM D1765**: carbon black, the particles of soot, some 1,800 kg/m³
  (`materials.ron`'s soot).
- **ISO 2533** (the International Standard Atmosphere): sea-level air at
  288.15 K and 101,325 Pa; dry air's gas constant 287.05 J/kg·K and its
  specific heat at constant pressure 1,005 J/kg·K: a cell's heat over the
  air's own and its temperature (`air::temperature`).
- **Draper 1847**, *On the production of light by heat* (Phil. Mag. 30,
  345-360): solids begin to glow visibly at 798 K, the Draper point
  (`air::GLOWS_K`).
- **Turner 1973**, *Buoyancy Effects in Fluids* (Cambridge), ch. 6: a
  thermal of size h and buoyancy g ΔT/T₀ rises at the scale √(g h ΔT/T₀)
  (`air::rise_share`).
