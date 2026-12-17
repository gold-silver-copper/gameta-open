# fjell

First-person skiing and mountaineering in endless Norwegian mountains. A run starts high and skis down.

```sh
cd ~/code/gameta && cargo run --release -p fjell
```

This is the game the owner preferred after skiing both it and a rewrite (2026-11-10): its skiing model, its
world and mountains, its wooden skis, cane poles and Selbu mittens, its rendering. The rewrite's mountain,
snow model and look were dropped.

## Recovering a save

If Fjell cannot read `fjell.txt`, it leaves the file untouched. You can still play, but settings and
runs last only until you quit. Close Fjell and look in `$XDG_DATA_HOME/fjell` (normally
`~/.local/share/fjell`). Check permissions or restore a readable backup, then restart. To start fresh,
move the old file aside before restarting.

## What was added on top, without touching how it skis

- **Runs begin at a summit** (`src/route.rs`): on the shelf of the highest summit near the middle of the world
  whose line down is steepest: the highest ground within 220 m of the cairn and 120 m below it where a skier can
  stand with room to either side (many summits are knife edges). On skis, held still until the first push
  (W, a pole stroke, a jump). The line keeps to steep ground, may be as steep as 45 degrees between its
  points, and ends on the nearest gentle ground a kilometre below (700 m or 450 m where no summit has that),
  1.2 to 3.6 km away. The mountains are a fifth taller than they were.
  `fjell --trial mountain` measures summit, line and ground in five worlds.
- **A person seen from their own eyes** (`src/person.rs`): a belted loden coat dyed moss green, a hood and
  scarf, breeches, patterned stockings, leather boots, knitted mittens on cane poles, built in code with
  the gear's own surfaces and materials over a skeleton. Posed each frame from where the skiing puts the
  eyes, hands and skis: the skiing moves the body; the body never moves the skiing. The skier and what they
  carry take one answer from the shadow map (the mountain's shade where they stand): its texels are 21 cm
  and crawled over 10 cm limbs.
- **A ragdoll in a crash** (`src/body.rs`, `src/ragdoll.rs`): where the old game began a tumble, the body is
  built in the `xpbd` solver where the skier is, moving as they were, braced a little and damped. It lies on
  the ground as it is drawn (a patch of the drawn triangles' heights, each worked out when first touched:
  a step costs about a tenth of a millisecond). The view is in its head but looks no more than about 25
  degrees down and 6 up, turns from snow in front of its face and looks down a face from its brink, so ground
  and horizon stay in the frame; S held drags hands and heels to stop the slide. When it lies still (or after six seconds) the skier
  gets up through a short rise. A crash under 180 km/h costs 0.03 to 0.3 of health and never the last of it.
- **Skis on the snow, not in it; the eye above it**: each ski is seated on the drawn triangles under its
  whole length; the eye is kept at least 22 cm over the drawn ground on every screen, every frame.
- **Music from the shared crates** (`src/music.rs`): songs written and played by fjell's band through the
  audio crates' door (`door::Music`). The band combines black metal's composer, tremolo
  guitars, bass, blast drummer and lead over dungeon synth's dark pad. fjell only says how hard the run is
  going, how much danger, and how high up it is, and the door moves the music there over 16 bars. At rest (the
  title, a cairn, standing still) the guitars play alone, softly, over the pad where the song has one; the
  bass and the drums come in as the run gathers, and the lead above ordinary fast skiing. Danger (a fall through the air, an avalanche on your
  heels) is heard at once as a crash of the kit; the band then fills toward it, and danger at its worst that
  lasts to the end of the part playing takes the song to its hardest part (a moment's danger does not).
  The higher up, the more room is heard. The tempo is the song's own and never follows the run; the title
  and every new world open quiet and the music grows from there (a world's first song is heard a second or two
  after it opens: it is written and mixed first). `fjell --trial descent PATH` renders three minutes of a
  descent's music to a WAV; `fjell --trial music` prints ten songs in a row as the band writes them.
- Begin never waits in a frame for the line down to be found (the title stays up until it is).
- `fjell --script WxH`: no window and no sound; commands on stdin, frames drawn offscreen (`window::script`).
  In a scripted run only: F9 makes the skier fall, F8 circles the view round them (F7 back to the eyes),
  F6 switches the skier's shading to the old point-by-point way. `fjell --trial fall` times a fall's steps.

## Skiing: the keys, and what the snow does

On foot: W/S walk forward and back along the body, A/D turn the body (2.4 radians a second); the mouse
turns the head only. (Before 2026-11-11: W/S/A/D walked and strafed along the look, and the skis turned
toward the look.)

| key | on snow | in the air |
|---|---|---|
| mouse | turns the head only, up to 110° either side of the body (look back over a shoulder); never the skis or the body | the head only |
| A / D | turn the skis: they come round at the rate their edges allow (quick when slow, long arcs at speed) | spin the skis about the vertical |
| W / S | tuck (skate when slow) / brake | |
| Q / E | lean: more edge than A/D alone, a tighter turn | roll the body |
| up / down arrows | weight on the tips (turn in sooner, grip more, a little faster; tips dig into powder) or the tails (turn later, grip less, float in powder; unstable at speed) | pitch the body |
| Ctrl or C (or Q and E together) | crouch: the tuck's drag but still steering, less edge, legs that take harder blows; Space from a crouch pops higher | tuck: turn faster |
| Space | jump | |
| Shift | pole stroke (again as the arms swing back) | |
| G | skis off / on | |

In the air the body keeps turning once turned, until turned back. Only what the player turned is judged
at the landing: a whole flip lands clean, part of one throws you off balance, a lot of one is a fall.

- **Legs as suspension**: the legs are a damped spring (about 2.5 bounces a second) under the body: the snow
  pushing the feet up (a landing, a bump, the foot of a slope) bends them, and the view rides on them.
- **Snow kinds** (`Terrain::surface_of`): powder on faces turned from the sun, up high and of medium
  steepness (skis sink in it slow and float on it fast), crust ice on steep faces turned to the sun lower down
  (the edges skid), packed snow everywhere else, which skis exactly as before. Powder looks softer and hushes
  the skis; ice rasps.
- **Balance**: bumps that bottom out the legs, crooked landings, weight far back at speed and tips dug into
  powder throw the skier off it; time brings it back. Past one limit a stumble (the legs give, the view
  lurches, speed is lost) that can be saved; past another, a fall. The limits are constants at the top of
  `src/player.rs` with the rest of the numbers, for tuning by hand.
- **Spray and tracks**: spray comes off the edges by the force they turn with (none running straight), clouds
  of it in powder; tracks are thin lines carved, a scraped band skidded, ploughed wide in powder.
- **Techniques, with no keys of their own**: brake (S) and swing the skis across with A/D: braking, their
  edges scrape the sideways speed off, and once stopped the plough and the edges hold you there (a hockey
  stop: let go of A/D with the skis across the slope, not pointing down it); a hop with A/D pivots the skis (a jump turn); a pole planted as a turn starts is a pivot
  that sharpens it; braking at a crawl puts the skis in a wedge; crouching absorbs a roller.

## Checks

```sh
cd ~/code/gameta && cargo test -p fjell
```

Besides the game's own tests: `the_skiing_feels_as_it_did` holds the skiing to what was measured in the
preferred game (how fast the skis come round to the look at 5, 15 and 25 m/s and with the carve key; how far
a glide and a braked stop run on the flat), each within six parts in a hundred. A seated ski is never more
than two centimetres under the drawn snow at a thousand places in each of five worlds. A ragdoll thrown down
the mountain in five worlds comes to rest, gains no energy, and the view from it is always over the snow.
After dying in a fall, every way of beginning again starts a clean run on the summit. Ten ordinary crashes
in a row never kill. A run begins on its summit's shelf, held, facing the way, and a push lets go; its line
falls with no cliff. A bot skis the line to the flare in three worlds, and in all eleven in the slow set.
