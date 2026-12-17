# How cathedra generates its land and what stands on it

The model behind `src/land/`. Each numbered statement in section 5 is checked over seeds by
`src/land/tests.rs`; the numbers given as measured are from ten seeds, 1510 km² (971 km² of it land), and
are in the tables beside the maps (`~/code/notes/projects/gameta/try/cathedra-land/`).

## 1. What exists, and where each fact lives

| Fact | The one place it is decided | Derived from it |
|---|---|---|
| The broad lie of the land (sea, lowland, upland, high country) | `relief::base(p)`: smooth noise, 20 km and 5 km waves, lifted up to 120 m where a mountain belt runs (an 11 km wave over the upland; none within 5 km of the middle of the world, whole from 8 km) | everything below |
| Where water runs | `hydro`: a lattice of points 256 m apart; each drains to a lower neighbour | river courses, levels, widths, lakes, valleys |
| Hills, ridges, crags | `relief::hills`: ridged noise as tall as a 7 km "ruggedness" wave says, pressed flat towards rivers and coasts; `hydro::Crag` on a 640 m lattice | slopes, cover, sites |
| Mountains | `relief::mountains`: ridged ranges on the high country (the broad land over 165 m, whole from 205 m), summits up to 460 m over it and cols between, spurs down their flanks; pressed flat towards rivers like the hills | slopes, cover, the far land, the skyline |
| Towns | `settle::town(tile)`: at most one per 3072 m tile | roads, every other site |
| Roads | `roads::between(a, b)`: the cheapest way over the land between two neighbouring towns | villages, farms, bridges, fords |
| Other sites | `settle::local(tile)`: scored places in the tile, each with its lane | pads, cover (fields, orchards) |
| The ground itself | `Land::height(x, z)` | the mesh, the walker's floor, every level |
| Cover (water, marsh, forest, field ...) | `Land::cover(p)`, from height, slope, water and the sites near | materials, what grows where (`wilds/`, section 8a) |

Order of derivation, each step reading only the ones before it:

1. **Region** (tens of km): `base`; sea where it is below 0.
2. **Water**: drainage over the lattice, rivers where five or more points drain together (more the higher
   the broad land from 160 m, none from 190 m: the high country has its peaks and no rivers among them;
   since water runs down the broad land, a river that has begun runs on), lakes in hollows.
3. **Ground before works** (`ground0`): base + hills and mountains (flattened towards water) + detail,
   banks and beds cut in.
4. **Towns**, a tile at a time, from `ground0` and the rivers.
5. **Roads** between neighbouring towns, over `ground0`; **villages, farms, bridges, fords** along each.
6. The tile's **other sites** (castle, monastery, hamlets, hermitage, quarry, gallows, mills, vineyards),
   each with its **lane** to the nearest road.
7. **The ground** = natural ground, crags lifted, sites levelled (pads), roads graded in, then water's
   banks and beds cut last (water always wins; a road is laid out under its banks so nothing is cut off it).
8. **Mesh** of a 64 m cell: the ground on a 2 m lattice, cliffs as upright walls, water sheets, bridge decks.

Scales: region (20 km waves) -> tile (3072 m: one town, its roads) -> settlement (a pad 80-600 m across with
its level, lean and slack) -> street and plot (slices 3c, 3d: section 7) -> building (`kinds::build`, flat lot).

## 2. Endless, the same in any order, bounded

Nothing is grown or simulated across the whole world. Every step is a pure function of the seed and of a
window of fixed size round what is asked for:

- A lattice point's height and its drain are pure (the drain is the lower neighbour it falls most to, swayed
  by a hash and kept out of the hills, so streams wander and meet instead of running side by side; rows are
  offset like bricks so no two drains cross). How much drains through a point is counted only up to 20
  points (`min(20, 1 + the counts draining in)`), so it is exact from the points within 20 steps: a tile
  works its water out from a window 7 km wider than itself on every side, and two tiles get the same rivers where they
  overlap. The capped count never falls downstream, so a river never thins or stops before its lake or sea.
- A river's level at a point is the broad land there less a cut that grows with the count: it falls from
  point to point by construction. There is no filling of hollows: a hollow with no lower neighbour is a lake
  and the rivers into it end there (the sea is the other end). Lakes are few (0.1 % of the land).
- A town is chosen inside its own tile, at least 736 m from the tile's edge, from that tile's ground alone.
- A road depends only on its two towns and the ground in the box round them (+600 m), which lies inside
  the tiles touching both. A lane looks at most 1.3 km for a road.
- A tile's sites are found in two passes. First each tile **places** its own (castle, monastery, hamlets,
  hermitage, quarry, gallows, mills, vineyards, each with its lane) from its own ground, its towns and the
  town roads near, clear of them and of each other. Then what is **kept** is decided in one fixed order
  over everything that might stand: the towns, then the sites along the roads (by a hash of their road,
  then along it), then the tiles' placings (by a hash of their tile, then in their own order). A site or
  placing is kept unless it clashes with one before it in that order in the 3x3 tiles round it, kept or
  not, so no two kept ever clash whichever tile keeps them; a placing whose lane ends on a dropped one's
  lane goes with it. Two clash when their footprints meet (within 2 m), a lane or road runs over a lot,
  or a spacing rule of section 5 is broken (a hermitage 800 m from settlements, monasteries and castles; a
  monastery 400 m from settlements and other monasteries; a village or hamlet 450 m from a town's edge).
- So the ground at a point needs its tile's water (one window), the roads of the 5x5 tiles round it and
  the placings of the 5x5 tiles round it. All of it is kept per tile and shared between threads; the first question in a new tile pays
  for it once (section 6), every later one is a lookup. The caches forget when full and work out the same
  again. Sites and roads are shaped into the ground in one fixed order, whichever tile lists them.

The tests ask two worlds of one seed in different orders and compare every height bit for bit.

## 3. The ground, the walker and the look

- **One height.** `Land::height(x, z)` is the mesh's own surface: the smooth ground (`Land::sample`) on a
  2 m lattice (one lattice for the whole world, so cells meet exactly) read off the triangle under the
  point. Drawing, the walker's floor, a lot's floor and how far the ground under a lot falls when it is
  chosen are that one number (tested against the mesh). Sites are placed and levelled before anything is
  built, on `ground0` (the pads are made from them), so a site's level is not read from it.
- **Walkable or cliff, nothing between.** The walker stands on faces whose normal's y is at least 0.62 and
  climbs steps up to 0.5 m. The smooth ground is gentle by construction: hills are sized under a grade of
  about 0.6, a mountain's flank leaves its crest at 0.55 and eases to its foot (a flank is where the noise
  crosses 0, shaped by how far that is, so a short mountain is as steep as a tall one and none is a wall:
  measured over ten seeds, 0.4 % of mountain ground is steeper than 0.7), banks rise at 0.35, pads' and
  roads' sides at 0.5. A cliff is not a steep slope: a crag is a
  patch of lattice squares lifted bodily, and where a lifted square meets one that is not the mesh has an
  upright wall. A wall under 0.5 m is a step, a taller one stops the walker; neither is a slope to stick on.
  Each crag has one ramp (a stair, grade 0.32) up to its top. Measured: 99.99 % of ground faces have normal
  y >= 0.8, 0.001 % lie under 0.62 without being upright, 0.01 % are upright.
- **Water.** Rivers, lakes and the sea are sheets at their own level (a river's slopes with its fall) in a
  mesh of their own, drawn and not solid. The walker **wades**: the bed is never more than 0.9 m under the
  sheet, anywhere (the sea is a shelf), so water is never a trap and needs no unseen wall. `Land::water(p)`
  gives the kind and level: the game can slow a wader by depth, the look can hide the bed.
- **Lots.** `kinds::build` wants a flat lot. A site's **pad** gives it: inside the pad the ground is held
  within `slack` of the pad's level (0.3 m for a lone building; 2-6 m for a settlement, whose pad also leans
  with its hillside at up to 0.07, for slices 3c/3d to terrace); outside it returns to the land at 0.5 at
  most. A lot in a town will be a pad of its own with no slack: its level is the street's height at the
  middle of its front; where two lots' levels differ the higher building's plinth is the retaining wall, and
  a front more than 0.5 m off its street gets steps (the join's work with the kind). `Site::frame` gives a
  lot's origin and axes as `kinds::Lot` has them.
- **Roads.** A road is a line of points 8 m apart with a level at each that never climbs faster than its
  grade; the ground is that level across the road and 1.5 m beyond, and slopes back at 0.5. Where roads run
  together or meet, the ground is one level between theirs (all roads into a town are at the town's level
  for their last 24 m). Over a river of flow 9 or more the road's level is a deck 1 m over the water: the
  land's mesh has a plain slab there (until a bridge kind stands in its place); a smaller stream is forded.
- **Cells and cost.** A 64 m cell is 32x32 lattice squares: 2048 ground triangles, with its water about 2200.
  The far land: `Land::far` (the unbuilt ground on any coarser lattice, water at its level, a metre low)
  in blocks of 384 m (six cells; squares of 16 m, four to a cell's side, so a block's pieces are whole
  cells' grounds) out to 2.3 km, drawn only where no cell of the land is drawn (each of its pieces is
  one cell's ground, left out under a cell that is there: it would show through the cell's cuts, cellars
  and crypts), each square painted as what grows or lies there (`cover::wild`: a far mountain has its woods,
  its scree and its snow; a settlement's own ground as a yard, and the fields round it, as far as its
  hands reach (`cover::worked`), in their strips of corn, green and plough), and `Land::skyline` (in each
  of 128 directions the height of the highest ridge from 1848 m — overlapping the far land's handoff — to 4.8 km, of that to 9 km and
  of that to 14 km, and where the snow begins on each of the three) for three ranges painted behind it.
- **A mountain's bands.** From its foot up: meadow and field, wood (to about 320 m), heath and scree (rock
  where the grade is over 0.38), then snow from about 420 m (rock where the grade is over 0.62); each line
  sways 15 to 20 m with a 420 m wave. The feet stand at 170 to 280 m and the summits at 400 to 750.

## 4. Scale (said honestly)

The walker walks 3.6 m/s and runs 7 m/s. A real day's walk between market towns (20-30 km) is pressed to
about 2.3 km as the crow flies, 3.4 km by road: **8 minutes at a run, 16 at a walk** from one town to the
next by road. A village or hamlet stands about every 870 m of road (2 to 4 minutes), a farm, mill, shrine,
bridge or ford every minute or so. A city's pad is 600 m across, a town's 360 m, a village's 150 m, a
hamlet's 80 m. Hills rise 20-70 m over a few hundred metres, mountains 200-460 m over a kilometre; rivers are 6-20 m wide and fall 0.3-4 m in
100 m; the sea is a third of the world, met every 10-30 km. Distances are pressed about 8:1, heights and
buildings are not, so the land is hillier per kilometre than a real one.

## 5. Where things stand, and why (each with what the tests measure)

South is +z (the sun's side). "Flow" is the capped count of lattice points draining through (5-20).
"Over the land round it" is a place's height above the mean of eight points on a ring.

| # | Rule | Why | Statement tested (and measured) |
|---|---|---|---|
| W1 | Rivers start where 5 points drain together and follow the drains to a lake or the sea | water runs downhill | no stretch ends higher than it begins, and none begins higher than the one before it ends |
| W2 | Rivers cut their valleys: hills and mountains are pressed flat within 155-500 m of a river, more for a larger one; banks rise at 0.35 at most, and the low rise a river higher than its land runs on falls away from it no more gently than the river itself falls | valleys are made by their rivers | mid-stream is under water, never deeper than 0.9 m; dry ground 4 m from the edge is not more than 0.6 m under the water |
| G1 | Ground is gentle or a cliff | the walker | >= 99 % of ground faces have normal y >= 0.8 (99.99 %) |
| T1 | A town stands a street's length back from a river of flow >= 10 (best where two meet), or on the sea or a lake, else on a rise, else on any dry gentle ground; it loses by how uneven the land 180 m round it is | trade crosses at fords and bridges, ships land, a hill is kept | towns >= 1.4 km apart (least 1.54), median to the nearest 2.0-3.2 km (2.30). Of 107 towns: 95 by such a river, 6 within 300 m of the sea, 0 by a lake, 6 elsewhere |
| T2 | About one well-placed town in six is a city; a cathedral only in a city; friaries (a monastery inside the walls), council house, guildhalls, walls, gates only in cities and towns; every village has a parish church, a hamlet a chapel | size | `Site::wants` by class |
| R1 | Roads join neighbouring towns unless a third town lies between (relative neighbours), by the cheapest way: cost rises with the square of the grade, each 32 m of river crossed costs as much as 275-650 m of road, lakes, sea, crags and ground where the mountains stand 40 m and more over the broad land are not crossed (a road goes through the mountains by their valleys and passes, or not at all; the rule is kept of the whole road and lane as laid, its ends, cut corners and segments with it, so a lane-dependent site on such ground has no way to it and does not stand) | carts want gentle grades; valleys and fords | a road's level climbs at <= 0.10, a lane's <= 0.14, a crag's stair <= 0.36 (0.32); the ground itself along a road's middle <= 0.16 over 8 m (0.13); a road is walked town to town on the mesh by the game's walker, over a bridge |
| R2 | A bridge where a road or lane meets a river of flow >= 9, a ford on a smaller one | | every point of a road over water is under a bridge or ford site (1939 of 1939) |
| R3 | Every site is on a road or has its own lane, which ends on a road or another lane; a lane goes round the lots standing | | no lane ends on nothing; every site's edge is within 45 m of a road or lane (orchards 90 m, vineyards 130 m) |
| P1 | Every lot (a site of one building, at the size its kind is built) stands on dry ground off any crag but its own, apart from every other lot and settlement's pad, and off every road and lane but its own, across tiles as within one | buildings stand whole, nothing in a river or a road | over the 3x3 tiles round the middle of five worlds: no lot with water or a crag under it, none within 1 m of another or in a pad, no road or lane over one (`every_lot_is_dry_apart_and_off_the_roads_across_tiles`); the spacing rules of V1, M1 and X1 hold across tiles (`the_spacing_rules_hold_across_tiles`) |
| V1 | A village or hamlet every 0.7-1.1 km of road, not within 450 m of a town's edge; hamlets also by streams off the road | a morning's cart from the market | along a road >= 500 m apart (least 664, median 872) |
| F1 | Farms along the roads, most near villages, on gentle ground; an orchard behind one in three; vineyards on south-facing slopes by a road near where people live | sun, drainage | >= 85 % of vineyards face within 60 degrees of south on a grade of 0.05-0.35 (167 of 167) |
| M1 | A monastery in the lowest gentle ground by water (its whole lot dry: its middle as far from the water as its lot's corner and 8 m more), away from towns, roads, settlements (400 m) and other monasteries | seclusion was the rule (Cistercians); water for mill, fish and drains | none within 1.5 km of a town's centre (least 1.60); none within 250 m of a town road (least 458 m); >= 90 % within 200 m of water (100 %) |
| C1 | A castle of wards on a bold broad height where the tile has one (gentle ground for a level court 76 m square; one tile's crag in three keeps its keep whatever heights there are), else a keep on a crag where the tile has one, else on its boldest height | defence, sight of the country; a great castle wants room for its baileys | >= 8 m over the land 150 m round it (least 8.6, median 16, and 30 of 35 on a crag, measured before castles of wards; of the castles nearest the middle of worlds 1 to 6, five stand in wards and one on a crag) |
| L1 | A watermill on the bank of a stream (flow 5-14) falling >= 0.8 %, near a settlement; a windmill on a rise by one | a wheel needs fall, sails need wind | every watermill within 25 m of such a stream (3 m); every windmill >= 3 m over the land 150 m round it (least 3.5) |
| S1 | A shrine or cross where the lane to a monastery, castle, hamlet or hermitage leaves the road, and at a road's summit | wayside crosses mark partings and passes | every such lane's end outside a settlement has one within 20 m (233 of 233) |
| X1 | Gallows on a rise by a road outside a town; a hermitage far from everyone; a quarry in a hillside near a town; a ruin where a lonely place failed (one in twelve) | seen from the road; solitude; stone is heavy | gallows 150-450 m beyond the town's edge; hermitage >= 700 m from any settlement, monastery or castle (least 800) and >= 300 m from a town road; quarry on a grade >= 0.15 (least 0.18) within 1.5 km of a town |
| K1 | The landmarks stand last in a tile, each on one level lot at the end of its own lane (so they take no ground from the rest): a lighthouse on the coast where the most sea is round it (the coast lies low: hills are pressed flat towards it), 150 m and more from where people live; a stone circle on an open height (6 m and more over the land 150 m and 300 m round it), 300 m from any settlement and 100 m from a town road; an aqueduct's ruin on low level ground within 140 m of a river or a lake; a catacomb (rare) out in the country, 80-500 m from a road | seen from far off; old stones stand where nobody ploughs | over the middles of three worlds and the nearest coast of each, all four are found; each is a lot of its kind's size with a lane from its middle and keeps P1; a lighthouse has the sea at 4 or more of 24 points within 240 m, a stone circle stands 5 m and more over the land 150 m round it, an aqueduct is within 150 m of water |

| A1 | Mountains stand on the high country: ranges of ridges with summits 200-460 m over the broad land, wooded below, heath and scree over that, snow on top; no river runs among them; none in the heart of the world (5 km round its middle) | a country has its ranges, and its towns lie below them | in worlds 1-4 a summit over 200 m within 15 km each way of the middle; the mountains' height a number, never under 0, none off the high country, no grade of 1.5 and at most 2 % of points over 0.75; the ground away from water is the far land (`relief::rough`) to 1 m; no river where the high country is whole; snow only over its line, wood and field only under the trees' line; the far land painted as the same cover, water on every square wholly under it; the skyline's three ranges numbers under 1, each with a snow line of its own, under its ridge only where the ridge stands over it; the rules above hold over the 3x3 tiles below a mountain (`the_rules_of_placement_hold_below_a_mountain`) |

Per km² of land, measured: 0.11 towns and cities, 0.55 villages and hamlets, 0.96 farms, 0.06 monasteries,
0.04 castles, 0.15 watermills, 0.24 windmills, 0.61 bridges, 0.20 fords, 0.29 shrines, 0.06 ruins.

## 6. Cost

Measured on desk (one thread, load 0.9, the optimised test build; `LAND_COSTS=1`): `Land::sample`
1.2 µs, `Land::height` 3.6 µs (three samples), a cell's mesh 1.9 ms, the first question in a new world
1.57 s (water, towns, roads, sites and lanes of the tiles round it, and the placings of the ring beyond
that the keep pass of section 2 reads; 628 ms before that pass), then about 190 ms for each tile newly
come near (59 ms before). All of it is done on workers, and a tile's plan is asked for by the far land's
blocks a kilometre and more ahead of the cells that want it; the frame asks the land nothing (tested: a
game begun, walked and begun again with NEW TOWN asks nothing on the frame's thread; where a walk starts
is found on a thread of its own).

## 7. What the later slices need from the land (not built here)

- **3c, towns that grew**: built, section 9.
- **3d, plots.** Each plot is a pad (an oriented rectangle, level, no slack) fronting a street; pads in any
  number go through the same sorting as sites do.
- **3e, underground.** `Land::height` is the roof of anything dug (keep a metre of ground over a cellar, or
  open it in a pad's floor); `Land::water` says where a tunnel would flood.
- **Kinds that do not exist yet** are named in each site's `wants` (`Want::New`): farmhouse, orchard,
  vineyard terrace, windmill, bridge, stepping stones, wayside shrine, gallows, hermitage, quarry, ruin, quay.
  A castle's lot on a crag is 31-59 m square (the crag's top), smaller than the castle kind's 60 m.

## 8. Joined to the world (`country.rs`, `world.rs`)

- **A town or a city grows on its pad** (section 9, `town.rs`). The city a walk starts in is the one
  nearest the middle of the world, and its seed is the world's, so NEW TOWN (the next seed) gives the next
  design in the ring of cathedrals.
- **A village or hamlet** sets what it wants along the roads and lanes through its pad: each lot's front
  2.5 m beside the road's edge, facing it, none on another, a road or water, the church nearest the middle.
- **A lone site** is built on its own lot (`Site::frame`, `Site::kind`): the land gives each site as
  much ground as its kind wants about the same middle (a windmill's sails want 18 by 16 m, a ruined abbey
  a parish church's lot), so what the land checks of the site's ground holds of the building: a
  farmstead, a keep and bailey on a crag castle's top, what is left of a castle that failed, a watermill
  facing its stream, a wayside shrine or a cross (tested: `a_lone_site_is_built_on_the_lot_the_land_gave_it`).
- **A castle of wards** (`compound.rs`): where the land gave a castle a broad height (a level pad 76 m
  square, slack 0.5 m, its lane held level across it and 8 m beyond its gate, then returning to its own
  levels at 0.1), the castle is laid out on it as stands of their own, its front where its lane comes in: a
  barbican before the middle of the front (the lane through its passage), the curtain (the town wall's
  stretches) from its sides to a hollow tower at each corner and round the back, all of that ring on one
  level (the highest ground under any of it), so the barbican's roof, the wall's walk and the towers' upper
  floors are one walk; behind the gate an outer bailey (a well, a stable, a smithy, the garrison's house),
  and behind that the inner ward: the great hall and the chapel facing the court, the keep in its own ring
  of walls at the back. Each building inside stands on its own level, with steps from its door where that
  is over the court. A castle on a crag, or on a height with no room, is one lot as before (a keep in its
  bailey); one that failed is a ruined castle, on a keep's lot. Tested on the land (`compound.rs`): over
  worlds 1 to 6 no two lots share ground but the curtain's where they join, every stand keeps within the
  world's reach of its cell, no ground stands over the ring's floor and no door's steps on another's lot;
  and one walker goes from before the gate through the barbican, up to its roof, along the curtain's walk
  into a corner tower and down inside it, into the hall, into the chapel, and through the keep's gate down
  to its dungeon and up to its roof. `--start castle` begins a walk before the gate of the castle nearest
  the middle of the world.
- **A crossing.** A bridge's site runs between the road's first and last points over the water; the
  bridge's lot reaches a road's step (8 m) on to each bank, a metre wider than the road each side, its deck
  on the banks' level. It stands only where the banks are within 0.6 m of each other, 0.5 m over the water,
  and the road runs on straight past both ends; elsewhere the land's own deck (which follows the road's
  levels) stays. Stepping stones lie beside a ford's road, on the lower bank's level.
- **Every lot is level.** Its floor is at the highest point of the land's lattice under it (or within 3 m
  of its edge); the plinth's walls go from the floor down to 0.3 m under the land along each side; each door
  more than 0.25 m over the land beside it has steps (0.2 m by 0.34 m) out to where the land meets them.
  The land's triangles whose middle lies on a lot (0.7 m in from its edge) are left out. A gatehouse or
  a postern stands at the highest ground over its way through and 2.5 m before its ends (so no ground
  stands over its floor where one walks in; where the road lies lower its ends have steps down to it,
  1.49 m at most over the towns of the tests), its towers cut into the ground beside the road.

## 8a. What grows and lies on the open land (`wilds/`)

Between the lots the land is dressed, a cell at a time, by pure functions of the seed and of where each
thing stands (a cell of a scatter of its own, a post of a vineyard's row, a point of a road): the same in
any order, with no seam where two cells meet, each thing in the cell its own middle is in.

- **Trees** (`trees.rs`), one to a grove cell of 6.4 m where the cover has one, each of its own kind by
  where it grows: oaks, birches and beeches in the lowland woods and meadows; tiered pines in woods from
  45 m up, nearly every tree of a wood from 145 m; willows on dry ground within 22 m of the water and in
  the marsh; cypresses in file beside vineyards, orchards, shrines and monasteries, and by the roads;
  fruit trees in the orchards' rows; and on the heath trees bent with the wind, one in four of them dead.
  Trunks are solid, crowns drawn only. Each kind has its own outline and its own two to four colours.
- **Undergrowth, rocks and reeds** (`scrub.rs`), a spot to every 4 m: bushes and ferns in the woods and
  along their edges, logs and stumps, heather and gorse on the heath and from 170 m up, boulders on the
  scree, the heath and the heights and mossy ones within 12 m of the water, reeds in the marsh and along
  the banks; in the fields a bank of standing corn along each corn strip (`land::strip`) and a rick here
  and there.
- **The worked land** (`farm.rs`): a vineyard's rows 3.2 m apart, a post every 4 m with a rail and a strip
  of vine to the next; dry-stone walls (three in five) and post-and-rail fences along one in three of the
  sides of the fields' blocks (`land::FIELD_BLOCK`), a gap every 24 m and wherever a way, a stream, a lot
  or a pad is within 6 m; by the roads a milestone about every 150 m, 2.5 m off the edge, and clumps of
  hedge where they pass fields and meadows.
- **Small places of the wild** (`sites.rs`), one spot to a cell at most, on dry gentle ground off
  everything: a cairn on a rise of the heath or a mountain's foot (1.4 m over the ground 22 m round it); a
  sheepfold 8 m square with a gap for its gate; a woodcutters' camp in a wood (a lean-to, a pile of
  firewood, a chopping block, and a fire in a ring of stones that is a real light).
- **Smoke** (`smoke.rs`): every building says where its chimneys' pots are (`kinds::Built::chimneys`);
  over one fire in two, by where it stands, six still puffs rise 6 to 10 m and lean down the wind.

Each tree and each spot of undergrowth is owned by the one cell its point, as it is in numbers, is in: a
cell asks its own scatter cells and a ring of them round it and keeps what `world::cell_of` puts in it, so
a point that rounds onto a cell's edge is neither set down twice nor left out.

Two laws hold of all of it (`wilds::Ground`), and the tests ask them of the cells of worlds 1, 2 and 4 and
of the meshes as they are built (`wilds/tests.rs`): **nothing solid stands where a walker goes or in the
water** (every trunk, boulder, stump, rick, wall, post, cairn, fold and camp has its whole foot out of the
sea, the lakes and the rivers, and is clear of every lot, flight of steps, road, lane and pad by its foot
and room to pass; a tree's reach bounds every corner of its trunk and crown, a boulder's foot its lean, a
rick's its eaves; leaves, reeds, corn, vines and smoke are drawn only; and nothing at all, from any cell,
reaches into the 7.5 m clearing round a camp's fire, so its light sees out), and **nothing floats** (every
foot is sunk 0.2 m under the lowest ground at its middle, round its rim and at its own corners, as the land
is there, and 0.3 m at least; a wall, a fold's side, a bank of corn and a woodpile are sunk further by as
much as the ground between their ends, every half metre, falls under them; where that is deeper than 0.7 m
and 1.5 times the foot's reach, at a cliff's edge, the thing is not set down; no piece of any cell's mesh
is without ground under its lowest corner or a standing piece it rests on). A fence has a post wherever
rails come to a point or leave it. Measured over 1065 cells sampled for their cover: a cell's dressing is
2800 triangles on average and 7000 at most (its ground is 2048).

## 9. How a town grows (`town.rs`)

A town is not a plan laid on its pad: it is grown on it, from the land and the town's seed alone (its own
site, the roads and water round it), in the order a real one grew. Each step reads only the ones before it.

1. **Seeds.** The market is where the roads meet (the site's middle); its square is an odd polygon 24-34 m
   across a town, 36-48 m a city, longer along the roads. The roads in are the **main streets**: they wind
   with the land already (section 5, R1), meet at the market and leave by the gates.
2. **The great church** (a city's only): its west front opens on the market across a parvis about 50 m
   deep, its axis turned to the east as far as the land and the roads allow; a cloister against its north
   flank where the land allows, else its south (a city squeezed between two rivers may have room on
   neither); a close of open ground round both. A walker starts across the market from it, 64-120 m before the
   front, with nothing built between.
3. **The wall** goes round the core on the most defensible line: at each of 64 bearings, the place
   between 60 % of the pad's radius (never closer than 14 m outside the great church's close) and 6 m
   inside its rim where the ground falls most outside it, and where a road crosses it where the road is
   flattest, smoothed so the wall turns gently; it keeps 24 m inside the first water out along its
   bearing, so a river town is walled on one bank (a town spanning its river is not grown yet). A
   **gatehouse** wherever a road or a lane of the land crosses it (the road runs through its pointed arch,
   a stair off the passage climbs to its roof, level with the wall's walk), a **postern** (a pointed arch
   through the thickened wall) where a lane of the town's own does; round towers about every 60 m, none
   standing into a gatehouse; the wall meets a gate at the middles of its sides; a gate's floor stands over the highest of the land's lattice points
   under its passage and 2.5 m before its ends, as a lot's does over those under it. Each stretch of the
   wall's walk is within a step (0.45 m) of the next and of a gate's top where it comes into one: raised
   where the ground falls faster than that, let down into the ground only beside a gate whose floor is
   lower; the battlements of two stretches meet at the corner of the line between them, so from a
   gatehouse's stair one walks out onto the walk. A street runs round just inside the wall.
4. **Streets and lanes** branch off the streets there are, every 34-60 m on alternate sides, and grow 8 m
   at a time: in the **old core** (within 42 % of the radius of the market) bending at each step and
   turning along the contour where the ground climbs more than a lane may (0.14); in a city's **planned
   quarters** (one or two sectors between main streets, outside the core) straight and square to the
   street they leave, at even spacing. A lane ends where it meets another street, a square, the street
   inside the wall or the water (a landing); one that meets none of these is not kept.
5. **Squares**: the market; a small square inside each gate where the main street meets the wall street;
   one where two main streets meet away from the market; a few odd squares where core lanes meet. Each
   has its piece, off the line of the streets: the market a fountain (else a cross or a well), a gate's
   square a well, a crossing and an odd square a cross or a well; a square with no room for one is opened
   wider where the ground round it is free and dry, and where it still has none it is no square but open
   ground where the streets cross.
6. **The riverside.** A street follows the bank about a quay's depth back from the water, outside the
   wall where the river runs along it, and quays (the water at their back) line it; a lane up from it
   about every 120 m goes through the wall by a postern (a water gate).
7. **Landmarks** by size class (`Site::wants`): a city has its cathedral, a minster, parish churches,
   friaries, a castle, a town hall, a council house, guildhalls, a market hall, a hospital, a school, a
   bathhouse and inns; a town no great church, two parish churches, a friary, a council house, a market
   hall, a guildhall, a hospital and inns. Each takes the street front that suits it best: the halls on
   the market, a church with its west door to the west where it can and a small square before it, a
   cemetery beside a parish church, friaries towards the wall, the castle on the highest ground by the
   wall, the hospital and the inns by the gates. The great ones are laid as soon as the wall street is,
   before the lanes grow round them: the minster, the castle (a keep and bailey where it has no room for
   a castle's 60 m), the parish churches, the friaries (one with no room inside the wall stands outside a
   gate on its road, as the friars' houses often did) and the grammar's great grounds (a city's bishop's
   palace, courts of houses and a garden in the rich quarters, a chapel by a gate).
8. **Plots** fill every street front and square side that is left: a lot as wide as its kind asks
   (narrower in the core), its front on the street's edge, as deep as its kind wants; where its floor
   stands over the street it is set back (keeping its back where it can), half a tread at a time, until
   the landing and steps the world builds before its door (`world::door_steps`: a row building's door
   stands 1 m before its front, anywhere along it) end before the street, on no other lot; a building
   with doors elsewhere (a hall, a town house, a court of houses, a quay) is built once to find them. A
   street that grows later keeps off those steps. A church's steps go down onto its own square.
9. **Districts**: by the great churches clerical; on and by the market the market's; within 45 m of the
   river the riverside's (warehouses, tanneries, mills); on the higher ground of the core the rich; the
   rest, the ground by the wall and the suburbs, poor. Each district has its own mix of kinds; smithies,
   stables and inns gather by the gates.
10. **Suburbs** line the roads outside the gates, 90 m out from a town's wall, 140 m from a city's.

Every lot is level on the land as section 8 says (its floor the highest ground under it, a plinth below,
steps from a door that stands over the ground).

What the tests measure (`town/tests.rs`, over the 38 towns and 8 cities of seeds 1, 2, 3, 4 and 7 in the
nine tiles round each world's middle and round its starting city; measured values in brackets):

| # | Statement |
|---|---|
| N1 | Every step of every street the town grows (lanes, the wall street, quaysides, ways in) climbs at most 0.14; a road's own grade is section 5's (steepest 0.140) |
| N2 | No dead end: each end of every street meets another street, a square, a gate or the pad's rim (where a road goes on), or the water; a quayside runs along the water to its ends (4334 ends) |
| N3 | Every plot fronts a street or a square: the point 1 m before the middle of its front, past what it is set back by for its steps, is on one (half a metre more where its street bends away) (7719 plots) |
| N4 | No building on a street: no lot reaches into a street or a square (a monument in its square, a church in its close excepted), no two lots share ground (the wall's pieces excepted where they join, but none stands in a gate's passage) |
| N5 | Every plot is reached on foot from the market along the streets and squares, walked along the street it fronts to its front (past its set-back), a square's piece from its square; a square opening off a street within a lot's kerb (0.3 m) is open to it; the walk is at most 1.6 times the straight line for 95 % of plots and 5 times for every one (p50 1.11, p95 1.54, most 3.68) |
| N6 | A square inside at least 9 in 10 of the gates on roads, and where two main streets meet away from the market (131 of 141) |
| N7 | A city's cathedral opens its west door on its parvis by the market; the start is on it 64-120 m before the front, with nothing built between |
| N8 | The wall is closed: walking it, every metre is under a wall, a tower, a gatehouse or a postern, within 9 m of the water it stops at, or within 3 m of a street passing a gate; every street that crosses it passes through a gatehouse or a postern. Every road is walked out of the start city and back in (`world.rs`), and no ground stands over a gate's floor (`nothing_floats_or_is_buried_on_sloping_lots`). From every gatehouse's stair in the start cities of seeds 1, 2 and 7 the walker climbs to its top and walks out onto the wall's walk on each side the wall comes in, along the first stretch and onto the next (`the_wall_walk_is_reached_up_a_gatehouse_stair`: 12 ways); a gatehouse's and a postern's arch rises at least 1.2 times its half width over its spring (`a_gateways_arch_is_pointed`: 1.30 and 1.28; a round arch 0.96) |
| N9 | The wall stands on a defensible line: the ground 25 m outside it is lower on average than at the wall (0.48 m lower; lower round 34 of 46 towns) |
| N10 | Old and planned: core lanes bend more than planned ones (length over the straight line, mean 1.047 against 1.007) |
| N11 | Landmarks by size: a cathedral in each city and nowhere else; no minster outside a city, one in at least 4 cities in 5 (7 of 8: the eighth lies between two rivers, with no room for a lot of 80 by 134 m); parish churches, a hospital, a market hall and a council house in every town and city |
| N12 | Districts: market plots within 90 m of the market, riverside ones within 60 m of the water (lots: 4899 poor, 542 rich, 345 riverside, 303 clerical, 317 market) |
| N13 | The same town whatever was asked before, from its own site and the land only |
| N14 | What a size promises, over every town and city: each city has its one cathedral and a castle (or a keep and bailey), each town a friary; at least 7 in 8 cathedrals have their cloister (7 of 8: the city between two rivers has room on neither flank); every market, gate, crossing and odd square has its fountain, cross or well; mills stand by the river (18); at most a tenth as much street front is left empty because no set-back keeps a lot's steps off the street as is built (3468 m against 54529 m) |
| N15 | No door's steps stand in a street or on another lot: for every house, landmark and quay, the landing and steps the world builds from each of its doors (`world::door_steps`, the building built) keep off every street and every other lot (6391 of 6693 have steps); a row building's one door is in its front, 1 m out (`a_row_buildings_one_door_is_in_its_front`) |
