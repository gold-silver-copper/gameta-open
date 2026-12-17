# cathedra

A walk on foot through a great gothic church, the city round it and the country beyond, through the day and the night, drawn as lit pixel art. There is no
goal: the place is the game. Every run is another world (or `--seed N` for the world of that number), and the walk
begins before the cathedral of its city nearest the middle of the world. The sun
and the moon cross the sky, a day in a real day, beginning at the hour on your own clock (`--hour H` starts at another hour, and the
pause sheet sets it; `--day M`, for development, makes a day M minutes long, 0 stops the hour).

```sh
cd ~/code/gameta && cargo run --release -p cathedra
```

W A S D or the arrows walk, the mouse looks, Shift runs, Space jumps, Esc opens the pause sheet (its buttons
are clicked: walk on, a new town, quit; and a row of 24 cells, one for each hour: click one to set the hour). The game begins on that
sheet, which shows the keys (with `--at` or `--script` it begins walking). F3 shows frame times.

How it should look is written down in `LOOK.md`.

## The church (`src/church.rs`)

One seed gives one `Plan`: every measure of the church (bay, nave, aisles, heights of arcade, clerestory and
vault, towers, how many bays). `build` raises it piece by piece, as it stands: piers carry pointed arcades,
the arcades carry the high wall with a blind arcade and the clerestory windows, ribs carry four-part vaults
over nave, aisles, crossing, transept and ambulatory, buttress piers with flyers lean on the high walls, the
apse closes the east end in five sides with an ambulatory round it, and two towers with spires stand at the
west with a rose between them. Each tower has a round stair turret with a real winding stair from the church
floor to the belfry.

Everything is emitted as closed pieces of flat-faced stone (`src/geom.rs`: a slab with a hole cut through
it, a prism, a bar bent along a curve, a vault's web). There is one curve for every vault, stretched to each
web's own size, so webs that share a rib meet along it, and a window under a vault takes its head from that
same curve, so no window is cut by a vault.

## What is solid is what is drawn (`src/solid.rs`, `src/walk.rs`)

The walker collides with the same triangles that are drawn, sorted into a grid of 2 m cells. The body is
three balls carried a step's height above the feet; the feet are kept on the ground found under them, so
stairs are climbed because the ground rises, walls stop the balls, and a roof too steep to stand on is slid
down. 120 steps a second, drawn between steps.

## The look and the light (`src/render/`, `src/sky.rs`)

Every texture is made by code as pixel art (`pixel.rs`): 64x64 texels at 16 texels a metre, a few colours each
from one palette of 64, in one texture array, drawn with nearest filtering and anchored to the world. The
scene is drawn into a picture about 300 rows high, lit as light, then each pixel is pressed to the nearest
palette colour, with no dither, and shown as a square of whole
screen pixels (`post.rs`).

`sky.rs` holds the hour and gives the sun's and the moon's directions and colours. The lighting (`light.rs`)
follows the walker: the game tells it the box 448 m square round the walker's cell and the flames in it
whenever the walker comes into another cell or parts in the box come or go, and it keeps:
- the key light's maps (the sun by day, the moon by night): how far its light gets, and the colours of the
  glass it passes, drawn again whenever it has moved a tenth of a degree or the region changed, so shadows
  and the coloured patches under the windows travel with the hour. The same maps are marched for the shafts;
- a slot with six small shadow maps for each of the 255 flames nearest the walker (those further off in the
  box are left out until the walker comes nearer). A flame keeps its slot while it is in the box; its maps
  are drawn when it comes and again when a part within its reach comes or goes, four flames a frame, and it
  gives no light until they are. Each flame is drawn as a sprite;
- a grid of probes 256 m square round the walker (`probe.rs`), each of which looks round itself once with rays
  on the CPU (`trace.rs`), on a thread of its own, from the same triangles that are drawn: how much sky it
  sees (48 ways) and through what glass, which flames, and sixteen places on the stone round it. What they saw goes to
  the GPU a sheet a frame. When the key light moves, one small pass asks those places whether the light
  reaches them now: that is the light that bounces. Beyond the grid everything is lit as open ground. No
  ray-tracing hardware is used.

Stained glass is drawn by rule in `glass.wgsl`, and the same function colours the light a window throws, so
the patch on the floor is the window's own picture.

## The towns (`src/town.rs`)

A town or a city is grown on its site from the land round it and its seed (GENERATION.md section 9 says
how and what is measured): the roads in are its main streets and meet at an odd-shaped market; a city's
cathedral opens its west front on the market across a parvis, a cloister against its north side where
the land lets it, and a walker starts across the market from it; the wall goes round on the most
defensible line and keeps inside the rivers, with a gatehouse wherever a road crosses it (the road runs
through its pointed arch; a stair off its passage climbs to its roof and out onto the wall's walk), a
postern where a lane of its own does, round towers between and a street just inside;
streets and lanes branch off the streets there are and grow 8 m at a time, bending in the old core and
along the contours (no step climbs more than 0.14), straight in a city's planned quarters, until they meet
another street, a square or the water; small squares open inside the gates, where main streets cross and
here and there in the core, each with a fountain, a cross or a well; quays line the rivers outside the
wall, with ways in through water gates; the minster and the parish churches take street fronts with a
small square before their west doors and a churchyard round them, the halls the market's sides, the
friaries the ground by the wall (or outside a gate), the castle the highest ground by the wall, the
hospital and the inns the gates; plots fill every street front that is left, set back where the steps
from their doors need it, by district (clerical by the great churches, market, riverside, rich on the higher ground of
the core, poor by the wall and in the suburbs), and suburbs line the roads out of the gates.
`--at` is in the world's own metres (x east, z south, y up: the status line gives where the walker is).

## The land and what stands on it (`src/land/`, `src/country.rs`)

The world is an endless country (`GENERATION.md` says how it is made and why things stand where they do):
hills, crags, mountain ranges with snow on their summits, rivers to wade and lakes and the sea, roads between towns a day's walk apart (pressed), and
the places along and off them. `Land::height` is the one height: the cells' ground is its mesh, the walker
stands on those triangles, and every lot's level is read from it.

`country.rs` turns the land's sites into buildings (`Stand`: a kind on a lot, turned and set in the world),
a tile (3 km) at a time:

| Site | What stands there | Stood in or left out (WANTED KINDS) |
|---|---|---|
| city | grown on its pad (above): cathedral, minster, parish churches, friaries, castle, halls, wall and gates, quays, plots, suburbs | the minster where a city squeezed between rivers has no room for its 80 by 134 m lot |
| town | grown the same, without great churches | |
| village | parish church, tavern, smithy, well, cottages, barns, graveyard, along the roads through it | |
| hamlet | cottages, a barn, a well (the chapel when its lot fits) along its lane | a small chapel (the grammar's wants a 60 m lot) |
| farm | a farmstead round its yard (house, barn, byre, wall or fence and gate) | |
| monastery | the monastery (cloister, ranges, chapter house) | |
| castle | the castle kind where its lot is 60 m or more; else a keep and bailey in a curtain wall (crag tops 31-59 m, heights 48 m) | |
| watermill, windmill | a watermill with its wheel in a leat on the stream; a post or tower mill (its lot widened to its sails' 18 by 16 m) | |
| bridge | a stone bridge, with a gate tower within 900 m of a city, where the road runs straight on to it between banks level within 0.6 m and 0.5 m over the water; elsewhere the land's own plain deck | bridges that climb or bend with the road; a bridge with houses (wants a lot 22 m wide) |
| ford | stepping stones beside the road (the carts wade the road), on the lower bank's level | |
| shrine, gallows, hermitage, quarry | a wayside shrine or a cross; gallows on a mound; a hermit's cell and chapel; a quarry face with its crane and hut | |
| lighthouse, aqueduct, stone circle, catacomb | the country's landmarks (`kinds/landmarks.rs`), each on one lot at the end of its lane: a round beacon tower climbed inside its wall to the fire on its roof; two tiers of round arches, one end fallen, walked under; a ring of standing stones and trilithons round an altar stone; a house of the dead in a walled graveyard over a vaulted nave of burial alcoves | |
| ruin | a ruined abbey where a monastery failed (its lot widened to a parish church's), a burnt row where a hamlet did | ruined castle, mill or hermitage (nothing stands there) |
| orchard, vineyard | fruit trees in rows, in blossom or fruit (orchards); rows of posts and vines with aisles between, cypresses beside them (vineyards: `wilds/farm.rs`) | vineyard terraces |

Between the lots the open land is dressed (`src/wilds/`, GENERATION.md section 8a): trees of nine kinds by
where they grow (oak, birch and beech, pine on the uplands, willow by the water, cypress by vineyards and
roads, fruit trees, and the heath's bent and dead ones), bushes, ferns, heather, logs, stumps, boulders and
reeds, standing corn, ricks, dry-stone walls and fences in the fields, milestones and hedges by the roads,
and here and there a cairn, a sheepfold or a woodcutters' camp whose fire is a light. Smoke stands over the
chimneys of the fires lit. Nothing solid of it stands in a walker's way, and all of it is rooted in the
ground.

A lot is kept in a town only where it is wholly inside the pad, on dry ground, off the roads (they run in
to the middle as its main streets) and where the ground under it falls 3 m at most (9 m for a landmark; the
cathedral always). Every lot is level: its floor is at the highest land under it, a plinth of stone stands
from the land up to it on every side, and each door above the land has steps down to it (0.2 m a step).
The land under a lot is left out (its floor is the ground there; cellars and crypts go down through it).
Trees stand where the cover is wood (thick), orchard (in rows), and now and then meadow or heath; their
trunks are solid, their crowns are only drawn.

## The world round the walker (`src/world.rs`)

Only what is near is there: the land and every building whose lot's middle is in a cell of 64 m (those
within 384 m: what stands on the land goes into what is behind it from 305 to 370 m off, what stands tall
from 330 to 395 m, and a cell is kept until none of it is that near), and beyond them,
out to 2.3 km, the far land in blocks of 384 m, coarse and unbuilt, drawn only, painted as what grows there
and as the fields and yards of who lives there (all of it seen to its end, valley and mountain alike, paling
by three whole steps of haze on the way); beyond that the ranges out to 14 km stand on the sky in three
tones of haze, each with its own snow (`Land::skyline`). A part is raised whole on a
worker thread, nearest first: its triangles cut into pieces for drawing, the same triangles sorted for the
walker, its lights and rooms. The frame only takes what is finished, sends it to the GPU a megabyte a frame
(what the walker needs to step first, then the nearest), and drops what is 64 m further off than it was asked
for at. The walker steps only while the nine cells round them, and any cell near enough for a lot of it to
reach them (a cathedral's reaches 107 m from its middle), are there and drawn whole; until then (the first
moments of a walk) they stand where they are, so no one walks on ground that is missing or meets a wall not
yet seen, and a walk does not depend on which worker finished first. The water is drawn and not solid: the
walker wades (it is never deeper than 0.9 m).

A building comes in two parts: its shell (all that is seen or touched from the street) is there with its
cell; its inside (upper floors, stairs, furniture, the lights indoors) is a part of its own, there only for
the cells round the walker (their middles within 185 m, or a lot of theirs within 160 m), and the walker is
held as above until the insides they could touch are there. So an inside is asked for a cell's width (nine
seconds at a run) before its door can be reached.

## Kinds of building (`src/kinds/`)

Everything that stands in the town is a `Kind` built on a `Lot` (its front on the street, a size, a seed, a
district): `kinds::build(kind, &lot)` gives the meshes, lights, doors and rooms in the lot's own frame, and
the world turns and moves them into place. `Kind::ALL` are the kinds that are whole (every piece closed,
nothing floating, inside the lot, every room walked into by the real walker in the tests):

- the cathedral and the parish church of `src/church.rs`, the cloister, the town wall, its towers and
  gates, the cross, a well, a fountain, a walled graveyard;
- the town's own buildings, raised by one builder (`kinds/secular.rs`) from what each kind is: house,
  cottage, merchant's house, shop, inn, tavern, guildhall, council house, warehouse, granary, smithy,
  bakery, tannery, workshop, mill, market hall, hospital, almshouse, school, bathhouse, stable, barn,
  charnel house, monastic range. Timber, stone or brick by district; one to four storeys with a real stair
  between each; a cellar under some; a door, shop counters, a cart gate or an arcade to the street; in
  every room the things that say what it is (`kinds/fittings.rs`: hearth, oven, forge and anvil, counter,
  barrels, beds, looms, vats, stalls, millstones, an altar, shelves of skulls).

`Kind::GOTHIC` are the old game's buildings, derived by the `gothic` grammar (`shapes/gothic`) and
converted (`kinds/old.rs`): chapels, monasteries, palaces, castles, squares,
blocks of houses, gardens, bell towers, town halls, town houses. They are whole as every other kind is
(nothing floats, no window is built over, every door, room, tower stair, belfry and crypt is walked by
the real walker over seeds) and the towns place them: friaries by the wall, a city's castle on its
highest ground by the wall, its bishop's palace by the cathedral, its town hall on the market and a bell
tower over it, houses round a court and a garden in the rich quarters, a chapel by a gate, town houses
in the rows. The grammar's furniture, tower steps, hung lights and fine work (tracery's bars, relief,
vault ribs: its tracery is geometry) are a building's inside, there only near the walker.

Every great church, cathedral or minster, the first included, comes from one generator (`church.rs`). A seed above its two lowest
bits deals one of twelve designs (what stands at the west: two towers, a spire beside a stump, one tower,
a screen, a double choir; the body: cross, long basilica or hall; soaring, middle or broad), its two lowest
bits name its stone (the same over a region), and the rest is drawn: period, caps, east end, roofs, measures.
Measured from the built triangles over 50 seeds (`the_churches_sizes_over_fifty_seeds`): a cathedral's
vault is 41 to 48 m, it is 146 to 172 m long, 70 to 90 m across a transept, and its highest point 108 to
160 m (a spire 140 m or more); a minster's vault is 28 to 36 m, 94 to 117 m long, its highest point 78 to
110 m. (Cologne: a vault of 43 m, 144 m long, 86 m across its transept, spires of 157 m.)
A town's first church takes the design its seed names, so NEW TOWN (the next seed) walks round all twelve,
and each differs from the one before in its west end and its plan.

Variants per kind (a variant is what tells two buildings apart at a glance: for the town's buildings
fabric, front, roof, storeys, cellar, jetty, window shape and bays; for the others height, rooms and number
of windows, which is coarse: a well's or a graveyard's differences do not show in it):

| kind | variants | kind | variants | kind | variants |
|---|---|---|---|---|---|
| house | 44 | cottage | 26 | merchant's house | 40 |
| shop | 39 | inn | 43 | tavern | 35 |
| guildhall | 43 | council house | 19 | warehouse | 45 |
| granary | 37 | smithy | 30 | bakery | 30 |
| tannery | 40 | workshop | 43 | mill | 29 |
| market hall | 39 | hospital | 27 | almshouse | 15 |
| school | 37 | bathhouse | 26 | stable | 28 |
| barn | 35 | charnel house | 6 | monastic range | 28 |
| cathedral | 17 | parish church | 7 | cloister, wall, tower, gate, cross, well, fountain, cemetery | 1 each |
| chapel | 14 | monastery | 22 | | |
| castle | 17 | piazza | 22 | town block | 22 |
| bell tower | 12 | town hall | 12 | town house | 5 |
| palace | 1 | garden | 2 | | |
| chapel | 14 | monastery | 16 | | |
| palace | 1 | castle | 18 | piazza | 30 |
| town block | 18 | garden | 2 | bell tower | 14 |
| town hall | 12 | town house | 8 | | |

## The music (`src/music.rs`)

The game picks a dungeon synth band and tells `door::Music` where the walker stands. The band writes
and plays the music. In the town it is dungeon synth's own band. Through a church's door the song crosses, on the
next bar line, into one of the church's band: the same composer held to its slow tempi (60 to 72), the organ's
pedal under a pad and a lead, with the harpsichord and the drums never coming in; walking out crosses back.
The room is as large as the space the walker stands in (a street, the square, an aisle, the nave's vault),
and the band thins in a small space and up the tower, layer by layer: the open square has the whole town
band, a close street neither drums nor horn; the nave has pedal, pad and horn, an aisle no horn, and the
tower stair and the belfry the pad alone. A song of the other band is made ahead and kept, so the door has
its song at once either way. A footstep is the kick of the band's kit, whether or not the song playing has
drums, in the music's room, duller on the streets' setts than on a flagged floor. Songs follow one another by themselves.

`cathedra --music-wav PATH` writes three minutes of a walk (the square, the nave, up the tower and down, a
street) with no window and no sound card; `--music-seconds 60` only its first minute (into the nave at 40 s).

## Tests

Over twelve seeds: every piece of stone is closed and right side out; no window is built over (the way out
of each is clear for 3 m); a walker gets through each church from before its steps, down the nave, round the
ambulatory and back up the north aisle; a walker gets from the square out to the west gate, back, round the
ring street and across the parish church's square in through its door; the same seed builds the same town.
Over fewer seeds (they take longer): nothing floats (every triangle is joined through others to the ground);
all four towers can be climbed from the nave to the belfry floor. The shaders are valid.

On the land (`world.rs`, over seeds): a kilometre of road out of the first city is run with every part up to
five seconds late, never held, on ground at every step, wading at most 0.9 m deep, within the bounds of
what is there at once; a whole road from one town to the next is walked on the drawn land, one of them over
a bridge; every door of a sample of buildings (city, town, village, hamlet, farm, monastery, castle,
watermill, hermitage) is reached on foot from a few metres out, up its steps and in; on sloping lots the
land is nowhere over a floor and the plinth stands wherever the floor is over the land; the walk is the same
whatever order and however late the parts come, and never steps among parts not yet drawn; what is left
behind comes back the same. The land's own tests (`land/tests.rs`) measure the rules of `GENERATION.md`.

## Not there yet

The kinds listed as wanted above, wading slowed by the water's depth, music of its own for the
country (it plays the town's), galleries and roof walks, a way along the wall's walk past its towers
(a walk from a gatehouse onto it ends at the first tower), doors that open.
