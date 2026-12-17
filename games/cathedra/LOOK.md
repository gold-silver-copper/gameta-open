# cathedra: the look

A first-person game from the middle of the 1990s that never existed: a town of cut stone in the last hour of
light, drawn in big square pixels from a small fixed palette. Every surface shows its texture's pixels; light
falls in steps, not in gradients. Everything is made by code: no photographs, no drawn files, and nothing
taken from any other game.

## The picture
- **Drawn small, shown big.** The scene is drawn into a picture about 300 rows high and each of its pixels is
  shown as a square of `k x k` screen pixels, `k` a whole number: `k = round(rows / 300)`, at least 1. Nothing
  is blended on the way up.
  - 1920x1080: `k = 4`, the picture is 480x270.
  - 3024x1964: `k = 7`, the picture is 432x281 (the last row shows 4 of its 7 screen rows).
  - 1280x720: `k = 2`, 640x360.
- **No smoothing anywhere**: no anti-aliasing, no bloom, no blur, no vignette. Edges are stairs.
- **64 colours.** Every pixel of the scene on the screen is one of the palette's 64 colours (below). The
  scene is lit as light, then each pixel is pressed to the nearest palette colour.
- **Flat, no dither.** A surface is flat palette colour with crisp texels. One colour gives way to the next at
  a line (the edge of a candle's ring, of the sky's bands), with no pattern between them: never over a wall,
  never in the air, never as a screen over the picture.
- **Nothing crawls.** Nothing in the picture is random from frame to frame. What moves, moves by rule from
  the time alone: a flame's sprite and its light in their steps (below); a flame's own body, which swells and
  sinks by 6 % in a smooth wave before it is pressed to the palette; and water, whose ripple lines slide along
  it a whole texel at a time (three in two seconds), by turns one way and the other in bands of eight rows, so
  its texels stay whole and sharp.

## Textures
- **16 texels a metre, everywhere**: walls, floors, roofs, doors, sprites (glass: 8 pieces a metre). A texel is 6.25 cm. A course
  of ashlar is 6 texels high, a brick 8x4, a sett 4x4.
- **64x64 texels a texture** (4 m x 4 m of surface), every one made by code (`render/pixel.rs`), kept in one
  texture array. Each tiles without a seam.
- **Anchored to the world**, not to the wall: where a texel falls depends only on where the surface is, so
  courses run round corners and walls of any length or angle agree.
- **Nearest filtering.** Texels are sharp squares at any closeness. Far away, where a texel is smaller than a
  pixel, a smaller copy of the texture (64, 32, 16, 8... each made by code and pressed to the same colours) is
  used whole: one copy or the next, never a blend of two.
- **A palette per material**: a texture uses 4 to 6 colours from one or two ramps (table below), never more.

## Palette
Eight ramps of eight, dark to light. Darks lean to ink (blue-violet), lights lean warm.

| ramp | for | dark to light |
|---|---|---|
| stone | cut stone in shade, slate, lead, iron | `0b0a14 1d1b2a 2f2c3f 413d55 5d5a72 848197 aba8bb d2cfe0` |
| lime | limestone, plaster, flagstones, setts | `1a1420 3a2f35 5a4b49 7a665e 998473 b7a38a d6c3a1 f4e2b8` |
| wood | timber, doors, earth, thatch | `140c10 2d1c19 452c22 5e3c2b 795037 966945 b38152 d09a60` |
| ruby | brick, roof tiles, red glass | `1c0810 420e17 67131e 8d1925 ae272d c93d36 e4543f ff6a48` |
| gold | the sun, flames, lit windows, gold glass | `2a1008 5c2e0f 8d4b16 bf691d de8933 e9ac5a f4cf81 fff2a8` |
| green | grass, moss, copper, green glass | `08140c 132d17 1e4523 295e2e 417a3b 679b4a 8ebb59 b4dc68` |
| blue | blue glass, water, the high sky | `060a24 0b1753 102482 1531b1 274bd0 4572e0 6299ef 80c0ff` |
| rose | the dusk sky, violet glass | `140824 311242 4e1d5f 6b277d 8d3f94 b365a4 d98ab4 ffb0c4` |

Light and dark are made by moving along a ramp (and, in coloured light, across to the ramp of that colour),
never by a smooth multiply that would leave the palette. The darkest colour in the picture is ink `0b0a14`,
never black; shade is kept light enough that a wall in shadow still shows its courses.

## Materials
What a face is made of (`geom::mat`) and the texture that draws it (`render/pixel.rs`, `KINDS`).

| kind | texture | what is drawn | ramps |
|---|---|---|---|
| 0 STONE | ashlar | coursed cut stone, 6 or 7 texels a course, blocks 10 to 22 long | lime, stone |
| 1 FLOOR | flagstones | square flags a metre across, two tones in a chequer | lime, stone |
| 2 ROOF | lead | sheets with standing seams (the old generator's slate too) | stone |
| 3 GLASS | (drawn by rule, below) | stained glass | ruby, gold, green, blue, rose |
| 4 PAVING | setts | small paving stones in rows | lime, stone |
| 5 GLOW | (flat) | a flame's own body: the top of gold | gold |
| 7 IRON | iron | dark plates with rivets (bronze too) | stone |
| 8 GRASS | grass | turf with blades | green |
| 9 WOOD | planks | boards with grain and nails: beams, doors, furniture | wood |
| 10 TILE | roof tiles | rows of round-footed clay tiles | ruby |
| 11 PLASTER | plaster | limewash in two tones | lime |
| 12 GOLD | gilt | leaf laid in squares, a little worn | gold |
| 13 RIB | ashlar | ribs and mouldings: cut stone | lime, stone |
| 14 WATER | water | broken ripple lines | blue |
| 15 LEAF | leaves | clumps of three greens | green |
| 16 WINDOW | dark panes, or lit panes | a window painted on a wall: leaded diamonds, lit from dusk on if marked | stone, blue; gold |
| 17 CLOTH | cloth | a pale weave that takes its colour from the tint | lime |
| 18 DIRT | earth | trodden earth | wood |
| 19 WAX | plaster | a candle's body, pale and a little lit | lime |
| 20 BRICK | brick | 8x4 bricks in bond, pale mortar | ruby, lime |
| 21 ROCK | rubble | rough stones in uneven courses: crags, cliffs, scree | lime, stone |
| 22 COBBLES | cobbles | rounded stones with dark joints: a castle's bailey | lime, stone |
| 23 SLATE | slate | thin courses of blue-grey slates: a keep's roof, a castle's towers' cones | stone |
| 24 DOOR | door | boards under iron straps, a strap every two metres: a door's leaf, a shutter | wood, stone |
| 25 TIMBER | timber | plaster in a frame of posts, rails and braces, a panel 2 m each way | lime, wood |

**A face's own colour.** A builder may give a face a colour of its own (`Vertex.tint`; white means none): the
old generator colours its buildings so. Such a face keeps its texture's light and dark (courses, joints,
grain) and takes the tint's colour in place of the texture's; what comes of it is pressed to the palette like
everything else, so a town of many house colours is still 64 colours.

## Light
This is lit pixel art, not flat: the light is worked out as light (it has colour, it is stopped by stone, it
passes glass, it bounces) and only then pressed into the palette. So a wall's colours walk along their ramps
as the light on it changes, and across to another ramp when the light is coloured.

- **Counted in steps.** The light on a face is counted in fourteen whole steps up to full, with no pattern:
  inside a step a wall is flat. A pool of candlelight is rings; a wall turning from the sun darkens in six
  steps, so an apse, a round tower, a hill and a ridge are modelled in bands.
- **Sky and ground.** The sky's own light by day is a cool fill only a little bluer than white: shade is cool
  beside the sun's warm, and limestone, timber and grass keep their own colours in it. A face that looks
  straight up gets all of it, one that looks sideways or down 72 %; and such a face, where it is open, gets
  a little of the light the ground gives back (warm, a sixth of what stone returns of the sun and the sky on
  it), so a wall's shade and the underside of an arch are warm against the cool of a roof's.
- **The sun** goes round the sky as it does at 48 degrees north in late summer: up in the east about five,
  54 degrees high in the south at noon, down in the west toward seven. A day takes a real day: the sun and the moon move at their true
  rate, from the hour on the player's own clock (`--day M`, for development only, makes a day M minutes long,
  0 stops the hour); the pause sheet sets the hour with a click, and time runs on from there. Its light is a warm white and strong when high, a golden amber as it sinks, ember and then
  red at the skyline. Lit stone climbs to the top of the lime ramp at noon and crosses into the gold ramp
  at dusk; shade stays on the stone ramp, blue-violet.
- **Shadows** are hard-edged and move with the hour (they are redrawn each time the sun has moved a tenth of
  a degree). A face is in the sun or it is not.
- **The moon** follows the sun by its age (the game begins two days before full), on its own lower path,
  with its phase drawn on its disc. Its light is blue and weak: by it, stone sits on the three darkest
  colours of the stone and blue ramps, and it throws shadows as the sun does. At night there is no other
  light but flames and lit windows. A moonless night is ink.
- **Through glass**, sun and moon throw each window's own picture on floor, piers and walls, where the
  light's angle puts it, moving as it moves. The patch is made of the glass's palette colours. (The map
  that carries it has pixels of about 11 cm, so a patch is a little coarser than the glass's own texels.)
- **Shafts in the air** are quiet: where the key light crosses the air under a roof, a faint band of the
  window's colour in three strengths with hard edges and no stipple, never brighter than one step of a
  wall's shade. A shaft never hides the stone course or the glass behind it.
- **Candles, lamps and hearths** are sprites that are real lights: warm, each lighting a pool round it in rings
  that fall off fast toward its reach, jumping between three strengths eight times a second, and each with its own shadows, so a pier
  between you and a candle is dark on your side. Many at once.
- **Light that bounces.** The sun that comes through the glass and lands on stone lights the room from
  there, in the colour it arrived in: a nave fills softly with its windows' colours, aisles are darker, a
  closed room is dim but for its candles: by day a share of the sky's light finds its way in by more bounces
  than are followed, and a last faint light (one step) stays even at night, so that shapes always read. At
  night a room is the candles' pools in that last light. The sky's own light reaches only as far as the sky is seen, up
  or sideways; through glass it takes the glass's colour and counts for two and a half times as much, so by
  day a nave is lit by its windows before its candles, cool against their warm. Flames give a little fill beyond their own rings. This soft light is
  pressed in steps like the rest: it shows as broad flat bands, never a gradient.
- **From outside at night**, a window glows with its own glass by whatever burns inside. House windows are
  lit one in three by day's end, two in three at night.
- **The eye adapts** from square to nave, in steps of an eighth over a second or two. In the street it opens
  further at night, for the moon; in a room it is already as open as it gets, so a room at night is darker
  than by day.

## Air
The air is clear near: a square, a street, a castle's ward and the country round them have no haze on
them at all, under a roof or outside. Haze is only for what is far, comes in whole steps (eighths) with no
pattern, each step one flat tone (what it goes into is chosen whole too: never a slope of colour up a wall
or down a hillside), and is never the sky's strong blue: by day a pale silver mist with a little blue and a little warm
in it, at dusk gold and rose toward the sun and a cool lavender stone away from it, at night ink and slate.

- **The land's own ground** (meadow, wood, field, water, crag, snow; below the eye as above it) is seen
  all the way across the far land, 2.3 km. Its haze is a ramp that starts at 450 m, counted in whole
  eighths: none to about 690 m, then an eighth of it gone into the haze, two from about 1175 m and three
  from about 1660 m, each step's edge a line across the country. The haze over the land is a mid sage (the
  mist at less than half its light, a little green), so a far meadow pales as a meadow and a far wood as a
  wood, on their own ramps: neither whitens nor greys. Over its last stretch (1944 to 2224 m from the eye,
  all of it by about 2206 m) it goes by eighths to exactly what is painted behind it along the same line of
  sight, in the sky's own pixels: that range's tone, its snow, the haze under the ranges or the air over
  them. So the land that is built ends in what is painted with no line between them, looking down from a
  tower or up at a snowy ridge. (The far land is built in whole blocks at least that far out every way; it
  has no edge of its own at an exact distance, and the eye never sees one.)
- **What stands on the land** is there only as far as its cell is, and keeps its own lit colours to the
  last: clear to 305 m (a tower or a spire, 10 to 26 m over the eye and more, to 330 m), then gone by
  eighths over 305 to 370 m (330 to 395 m) into what is behind it: the haze where it stands over the eye,
  against the sky, the ground's own tone where it lies under the eye against the land (a wood's green for
  what grows, a yard's pale earth for what is built), one or the other with a hard line between them 2 m
  over the eye. A cell is asked for when its middle is within 384 m of the walker's cell's, and kept while
  its middle is within 448 m or any of its ground or its lots' (a cathedral's reach out of its cell) is
  within 445 m: further than anything of it is still seen from anywhere in the walker's cell, so what is
  dropped walking away had gone from sight first. Nothing is made a dark cut-out.
- **Looking down** from a height, the haze turns from the skyline's mist to a pale sage in four whole steps
  over the first 0.06 of the way down (flat bands, like the rest).
- **The far land** is painted as the country is: a settlement's own ground pale, the fields round it in
  their strips of corn, green and plough as far as its hands reach, woods dark, and lit as the near land is
  (the sky's light and what the lit ground gives back).

## Sky
Painted in pixels on the inside of a sphere, at the size of the picture's own pixels looking level (it turns
with the head; its pixels do not swim): bands with hard edges, by day a strong blue overhead, paler down
the sky, and the pale mist in a narrow band at the skyline; at dusk rose, gold and violet, ember low under
the sun; a square-pixel sun, long flat clouds in two tones, single-pixel stars overhead. Beyond the far
land three ranges stand one behind another, each one flat tone with a hard edge, the mist's colour with
less of its light: the nearest (1.8 to 4.8 km: from short of where the far land goes, so a mountain the
far land ends on goes into its own painted crest and snow, never into the sky) a dim green of wooded country, the middle one (4.8 to 9 km)
a slate, the farthest (9 to 14 km) pale and nearly lost. They are there below the eye's own height too:
from a tower, a battlement or a hillside the low country beyond the far land is its ranges still, each
filling the picture from its crest down (the nearest hides those behind it; under level and over every
crest the land is lost in haze). They are seen from the eye's own height: looked at again in each 64 m
cell and whenever the eye has climbed or come down 4 m, so a tower's stair lowers them as it should. Each wears snow from its own snow line up: the top of
the stone ramp by day and gold under a low sun where the sun is behind the eye, a step under it (rose at
dusk) on a range seen against the sun, dim stone-blue at night.

## Glass
The only saturated thing. A window is a picture made of big flat pieces of a few strong colours with dark
leads between them, on a grid of 8 to the metre (two of the stone's texels to a piece), so it reads from
across the nave.
- Leads are one piece wide (12.5 cm), ink. Beyond 55 m a window is drawn without leads, beyond 110 m with
  pieces twice the size: it gets simpler with distance and never breaks into noise.
- The old generator's windows keep their own colours (its six: blue, ruby, green, gold, violet, white, by the
  palette number it gives each window) in these designs; its clear windows are big pale diamond quarries.
  Tracery is stone, built by the generator: the glass is drawn behind it.
- Each window has its own scheme from its seed: a ground colour, an accent and gold or white, out of ruby,
  blue, green, gold, violet and white; and one of four designs: medallions (rounds and lozenges: a ring, a
  field, an eye), standing figures on a step under a gold canopy (face, halo, robe and mantle), a lattice of
  big lozenges in two colours, pale squares with coloured bosses. A border of blocks in two colours runs up
  each side; a wide window is two lights with a lead between. A rose has a gold eye, eight petals by turns, a
  ring of eight jewelled eyes, a border.
- From inside, glass is as bright as the sky behind it, brightest toward the sun; from outside it is dark by
  day and at night glows with whatever burns within. Glass does not bloom.

## Sprites
Small things are flat pictures that turn to face the eye, upright, at the same 16 texels a metre, unlit by
anything but themselves:
- **Flames**: a candle's or lamp's flame with a small halo, four frames, eight frames a second.
- **Later, in the same way**: hanging lamps, plants in pots and on walls, birds on ridges and in the air.
  People only if asked for.

## The open country
Trees, bushes, rocks, crops, reeds and smoke are solids of a few flat faces (a trunk of four sides, a crown
of five or six, a boulder of a dozen faces), never pictures with holes in them: each face is flat palette
colour with its texture's texels and takes the light in the same steps as a wall. Their colours are faces'
own (`Vertex.tint`), chosen to press onto the palette's ramps: olive and conifer greens and a pale sage on
the green ramp, a beech's russet and a birch's gold on the gold and wood ramps, heather and blossom on the
rose ramp, straw and corn on the wood and gold ramps, a birch's bark on the lime ramp. Smoke is six pale
puffs of the stone ramp, each a step wider or narrower than the last, and still: nothing in it moves or
fades. A camp's fire is a flame like any other: its body the top of gold, its light warm rings.

## Type and menus
One pixel type, drawn on the small picture's grid (a dot of the type is `k` screen pixels or a whole multiple).
The pause menu is a small ink panel with a one-dot gold border in the middle of the stopped picture: the
name, three words to click (the one under the pointer turns gold), the keys in small type. The F3 line is
the same type in the bottom corner. While walking, one thing is written over the picture: a nameplate, one
line of the same type in the top left corner, with the name of the room the walker is in ("the great hall",
"the catacomb") or of the country's landmark whose ground they stand on ("the stone circle"). It is pale for
three seconds and dim after (a step, not a fade), gone in the open country and in the streets, and left out
whole where a screen is too narrow for it: never cut.

## Never
Smooth gradients, bloom, blur, anti-aliasing, blended texels, blended upscaling, soft shadows. Colours outside
the palette. Random noise (grain). A dither pattern, anywhere. Photographs or scanned textures; any
texture, sprite, typeface, menu or layout taken from another game. Pure black. Text objectives, scores,
flashing, screen shake.
