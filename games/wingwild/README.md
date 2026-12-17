# Wingwild

```sh
cargo run --locked --release -p wingwild
```

**Enter** releases a golden eagle into a glide. Leave the wings still for the first few seconds. The choughs ahead are testing the same air you are. If they're gaining height without flapping, try turning along that slope instead of heading straight out into the valley.

One bird, one continuous landscape. There is no destination to unlock. Drop into a gorge, soar back up a windward wall, or flare onto the water and launch again. Leaving the game and starting another flight generates a new world. To revisit a particular landscape from the beginning, pass its seed:

```sh
cargo run --locked --release -p wingwild -- --seed 3
```

On **3**, bank left off the wooded shoulder to open up the crossing. Try **0** for a winding green fjord or **2** for a much tighter line between high snowy spires. The seed sets the rock, weather, season and light. A survey finds the opening among the ridges that actually formed. The rest is yours to fly.

## Flying

| Default | Action |
|---|---|
| **Q / E** | Bank left / right. Start with a brief press; the wings take time to level. |
| **A / D** | Yaw left / right without banking. Turn on the ground or afloat. |
| **W / S** | Dip / pull up. On a surface, move forward / back. |
| **Space** or **left mouse** | Flap or launch. Release to glide. Space also starts or resumes from pause. |
| **Left Shift** | Tuck into a steep dive. Leave plenty of height to pull out. |
| **F** | Flare to slow down for landing; walk slowly on foot. |
| **Comma**, **period** | Hop, call. |
| **Mouse**, **arrows**, **X** or **right click** | Look freely, glance temporarily, recenter. Looking doesn't steer. |
| **V**, **C** or **middle click** | Toggle eye view / chase; cycle chase, wide, profile and eye views. |
| **Wheel** or **− / +** | Adjust external camera distance. |
| **[ / ]**, **G**, **Backspace** | Trim for slower / faster glides, hold a bank, clear bank hold and return to cruise trim. |
| **Tab**, **I**, **H** | Toggle instruments, climb tone, controls. |
| **Enter**, **Esc** | Pause / continue. Esc closes help or settings, pauses in flight, quits from pause. |

**Trade height for speed.** Dip with W, then ease back with S. Pulling hard and slow can stall the wing; release the pull and let the nose fall. Short bursts of flapping are more sustainable than holding Space. A hard landing spends wing power, not your position. Rest or glide to recover.

**Read the lift.** The wind turns up a slope on the exposed side and can sink on the far side. Look for blowing seed and spindrift. Circling hawks mark warm columns that lean with the wind. **G** holds a bank demand, not a location; trim the circle with Q/E. Tucking, flaring or touching down clears the hold.

**Tab** shows airspeed, height above the surface (AGL), your vertical speed (VZ), the air's vertical speed (AIR) and remaining wing power. Rising air can be too weak to carry you. **I** sounds the change in height plus the height you could trade airspeed for. Pulling up doesn't create energy. The tone goes quiet while flapping or grounded.

**Settle and rise.** Level your wings and hold F on a shallow approach into the wind. Open water is forgiving; paddle with W/S and turn with A/D. For a branch, descend slowly across a broad, level outer limb. Not every twig will hold you. Face open space and hold Space to launch. If you catch a steep bank, turn downhill before launching.

## Save and resume

Pause with Enter, press **F5** and check for **FLIGHT SAVED** before quitting. There's no autosave. On the next opening screen, **before you start flying**, press **F9** to load your checkpoint, then Enter to continue. Loading is unavailable after launch. The world, time, bird, view, trim and instruments resume; individual animals and airborne particles are regenerated, not replayed.

There's one checkpoint across seeds, with two alternating copies in the local `wingwild` data directory (normally `~/.local/share/wingwild` on Linux). `flight-v7-a.ww` and `flight-v7-b.ww` are separate from previous versions. **V6 and earlier saves are neither loaded nor overwritten.** Use their original executable to fly those worlds. F9 can recover from one bad slot; F5 refuses to overwrite an unreadable or invalid slot. Back up both before moving a damaged file aside.

## Comfort and controls

**F2** opens settings and stops the flight clock. Click or use Tab to change pages, arrows to select and adjust, Enter to choose, and Esc to back out. Select **Comfort → Remember** to persist settings independently of flight saves. Existing `settings.txt` bindings still apply; the old strike binding is now the call. Low motion steadies the camera without changing the physics. Full renders at native resolution; Balanced and Economy cap scene detail at 1280 × 720 and 960 × 540 pixels' worth respectively. The interface stays native.

Losing focus pauses the flight. Release held controls and press Enter to resume. With the optional `--features pads` build, center both sticks after connecting. Left stick steers, right stick looks, RB flaps, LB flares, West tucks, North calls, D-pad glances or navigates, South confirms or pauses, East backs out of settings and Start opens settings. Use the keyboard for F5/F9.
