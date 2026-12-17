# Antarctica · 1964

Fly, drive, walk or ski in first person. This fictional 1964 field season uses modern geographical data, not an archival reconstruction. The land is REMA's measured heights (32 m at the McMurdo Dry Valleys and
Ross Island, the Vinson Massif, the Beardmore and Byrd glaciers, Queen Maud Land's spires, the Lemaire
Channel and Pine Island Glacier to its front; 500 m everywhere else), the bare rock is SCAR's
outcrop map, the names are the SCAR gazetteer's, and the sun, moon and aurora are where they truly are for the
place and moment, on a clock that runs at real time.

```sh
cd ~/code/gameta && cargo run --release -p antarctica          # on foot at Hook Anchorage
cargo run --release -p antarctica -- --place "Taylor Valley"   # start at a gazetteer name
cargo run --release -p antarctica -- --spires --offline        # ski out with the survey camera
cargo run --release -p antarctica -- --spot -71.86,8.33        # any point (latitude, longitude)
cargo run --release -p antarctica -- --at 1964-07-08T18:00Z    # another moment (UTC)
```

**Hook Anchorage · 6 October 1964, 08:35 UTC.** The shift starts before sunrise by Talbot Glacier on the Antarctic Peninsula. Walk between the radio hut and stores, past the old tyre marks and down the timber pier. The field station, derrick and moored tender are fictional. The shore and the mountains across the water are from the bundled 32 m tile. You don't need a download.

**Get moving.** Mouse to look, **WASD** to walk, **Shift** to run. From the opening view:

- Near left: four-wheel drive. Near right: snowcat. The ski plane is beyond the truck; the helicopter is beyond the cat.
- Walk up to a cab. When **E Board** appears, press **E**. Once stopped on land, **Enter** steps out beside the machine. **Enter while moving or airborne jumps out.** Leave room at a door. The cat also accepts **E** to leave. In the aircraft **E** is a pedal.
- Walk or ski away, take another vehicle, or return to the same door and board again. Nothing follows you. On foot the range and turn point to the nearest machine. If two doors are within reach, face the one you want.
- **M** or **Esc** opens the map. **M** resumes. Step out before making a transfer. A map click, a named place or **R** (return to Hook Anchorage) moves you on foot, never the fleet. Other stations don't issue vehicles. The fieldbook and Kestrel expeditions have their own departure points and equipment.
- **N** on the map starts a **new expedition** at dawn with the four vehicles back at port. This also works if you're stranded. The contact sheet lasts until quit. Vehicle positions aren't saved across sessions.

**First-person field kit.** Look down to see your boots, mittens and parka. In a vehicle the mouse turns your head independently; **R** looks forward again. There is no chase or free-flight camera. The dials and controls move with the vehicle. **F1** hides the field readouts for an unobstructed view; press again to see the controls. The map and physical gauges still work with readouts hidden.

**Reading the snow.** Turn around after a short walk to see the tread of your boots. Skis leave paired grooves that break at a jump. The truck's rear tyres cut fresh tread across earlier supply runs. The game keeps recent impressions for this outing; bare rock and blue ice do not take prints. A new set-down clears them.

**Polar night.** On foot or skis, press **L** to switch your headlamp on or off. At twilight the panel lights come on and the driving or landing lights follow the vehicle, not your head. Look for warm windows at the stations. Try `cargo run --release -p antarctica -- --at 1964-06-04T04:00Z` at the port.

**Finding camp.** The compass card turns under the fixed index. Red north is grid north (up the map), not magnetic north. In the truck and aircraft the amber needle points back to the last place you set down from the map. It withdraws within 10 m of camp, including when flying overhead. The snowcat has a compass and its own survey guidance.

**On the ground.** **W/S** drive and reverse, **A/D** steer, **Space** brakes. The truck needs motion to turn and steers the other way in reverse. On blue ice, brake early. The cat turns on its tracks even at rest; use Space and a steering key to pivot. Watch for the grade brake and reverse away from the water's edge.

**Aircraft.** The ski plane faces west down the marked snow strip. Bring the power up with **W** and let it gather speed. Use light pedal corrections to hold the line and climb out over the coast. The helicopter rises on collective; hold **Space** to counter drift while you work the collective. Keep clear of masts, roofs and other machines when landing. The cockpit view and stick move independently.

| Keys | Ski plane | Helicopter |
|---|---|---|
| W / S | increase / decrease throttle | raise / lower collective |
| ↑ / ↓ | stick forward / back | cyclic forward / back |
| ← / → | bank | cyclic left / right |
| Q / E | rudder pedals | yaw pedals |
| [ / ] | nose-down / nose-up trim | fore / aft trim |
| Space | brake on the ground | brake on ground / arrest drift in air |

Power and trim hold until you change them or park. The status strip shows airspeed and ground speed in knots, vertical speed in m/s and clearance above terrain. Hover depends on air density, wind and ground effect. These are simplified game flight models.

**Crashes and jumping out.** A hard impact can disable a machine, injure you or end the expedition. There is no automatic return to the runway. A broken aircraft can still fall or slide before it comes to rest. If you survive, press **Enter** to get out and continue on foot. Wrecks are not driveable.

Jumping out gives you the vehicle's momentum. You can look around but not steer through the air, board another vehicle or bring up the map until you land and finish sliding. The empty machine keeps moving. Hard falls cost health, including on foot and skis. A landing in open water ends the expedition. Your health carries over on the map. After death the view stays at the scene: **N** starts a new expedition with a fresh fleet, **Esc** quits.

See the [vehicle notes](VEHICLES.md) for the models, handling and instruments.

The game uses installed terrain by default, including previously baked tiles. For additional 32 m
downloads on foot, launch with `--stream` and enable the map setting. `--offline` overrides this.
After the first boarding the terrain stays fixed for the expedition, including after you park, so a later download can't move the ground under a vehicle.

**Field camera · your own prints.** On foot or skis, press **F** to frame a picture.
You can do this during an expedition too; step out of the cab and put the survey
instrument away first. The camera holds your position. Mouse to aim; **1**, **2**,
**3** select wide, normal or long. **J** / **K** step the clock five minutes back
or forward. **E** exposes; **F** lowers the camera.

- On the proof, **E** keeps it, **Q** retakes with the same lens, **F** discards it.
  When all three personal mounts are full, compare the proof with the current prints.
  Click one or press its number to replace it, or **Q** to go back without a change.
- Press **F** on the map or in the fieldbook for the contact sheet. The surveys are
  above, your prints below. Click to enlarge or use **Q/W/E** for the surveys and
  **1/2/3** for your prints. **E** closes. **F** returns to the field, **M** to the map.
- The view through the glass determines the print, even in a whiteout. The inks record
  the light, ice, water, buildings and blowing snow, never the instrument tape. Only
  the three survey prints and three pictures you choose stay in the sheet, until quit.

**Fieldbook · three photographic journeys.** Press **B** on the map, then **1**, **2** or
**3** (or click a card). Each departure begins a new outing at the indicated time on the
installed 32 m terrain. The camera takes an angular measurement, not a waypoint check.
Stop, **E** plant, mouse aim, **E** expose when green. **Q** packs the tripod to try
another position. If snow closes in, **R** restores the departure clock, not your position.

1. **Twin Spires** — take the wide lens to Kestrel. Ski the arc and return with the
   plate as below. The original **P** route also files its print in the book.
2. **Ice Organ** — two ribs of snow in the Sentinel Range. Strafe right **D** from
   the drop-off, **Shift** to run. Watch the lower pipe move faster than the higher
   one. Reverse if the needle flips. Stack both on the centre wire, 7–15° apart in height.
3. **Sun Bridge** — dawn in the Palmer Archipelago. Follow the needle towards shore.
   When the line 4° below the horizon meets water, stop on the snow and plant the camera.
   Use **J** / **K** on the tripod to step five minutes earlier / later. Bring the sun
   over the rock tooth with 1.3–4° of sky between them. Include the reflection below.

The last two outings develop in the field. **E** closes the print for another try.
Open **M**, **B** and click a developed print or use **Q**, **W**, **E** from left to
right. **M** backs out. The latest print per study stays until you quit; an abandoned
retake never replaces it. The departure times are UTC. The titles are field sketches,
not official feature names.

**Twin Spires · the survey camera.** Press **P** on the map or at Kestrel's radio before
packing the wind kit. Or launch `--spires --offline`. Leave the snowcat behind. Find a view
where the two rock crowns stand **66° apart**. Many places work; your choice changes the print.

1. Walk down the ramp and press **G** on the snow. **W** skates, the mouse steers.
   For a short climb pass left of the cat and ski northwest. For a longer sweep
   keep going straight north past its right track. The amber needle points along
   the slope of the *angle*, not to a fixed station. It disappears within 2° of the
   opening and reverses if you overshoot.
2. **S** brakes. When nearly still, press **E** to plant the tripod. Pan and tilt
   with the mouse to put the two crowns on the wires. **E** exposes when the rim
   goes green. A failed attempt costs no plate. Press **Q** to lower the camera
   and change station. If drifting snow hides the peaks, wait or open **M**, click
   **1964** to restore summer evening, then **M** to resume. **T** spends your tea.
3. Follow the needle home. **G** off skis near the ramp, then **E** at the radio
   develops your observation. **E** closes the folio; turn around to see it above
   the bunks. **E** at the radio reopens it. **M**, then **P** starts a new outing.

The plate is an illustration, not a screenshot. The survey projects the terrain and
rock from the exposure's position, grid bearing and tilt. The two sight marks, angle,
coordinates and UTC refer to that exposure. Moving the clock afterwards won't change it.

**Kestrel · Ulvetanna wind survey.** Press **X** on the map or launch with
`--traverse --offline`. The hut, recorders and expedition are fictional. Both lines use
the included 32 m REMA tile. The default evening is 1964-12-09 18:00 UTC.

At the radio, **Q** switches lines until **E** packs the kit. Turn around to see the
selected terrain profile above the bunks (height exaggerated). Compare distance and
drop with the forecast at the mast three game minutes ahead. Crosswind is the part
of the wind blowing across the route. In blowing snow the mast may disappear before
you reach it: watch the range and the amber pointer. The return estimate uses the
first steep pitch on the plotted section (at least 50 m parking allowance) and the
forecast cold and wind. It assumes a continuous run from the mast back to the cat,
not the outward leg, stops or tea.

- **North Apron** (default): about 930 m. A short drive, then a steep ski descent
  and an exposed climb back to the cat. Follow the steps below.
- **East Flats**: about 1.9 km. More time navigating, less time in the wind.
  After boarding, pivot right with **Space+D** until the needle points ahead.
  Drive east with **W**. There is no steep grade to stop you: brake with **Space**
  at 50 m, then **E** to leave and **G** to walk. Make the same wind run on foot,
  return to the cat and follow the needle west to Kestrel.

Try `--traverse --offline --at 1964-06-02T18:00Z` for a winter return. Look for the
steady amber light above a row of warm windows. The striped windsock points downwind;
two low lamps mark the foot of the ramp. In a whiteout even the tower disappears.
Follow the compass and range until you can see the hut again.

1. At the radio bench **E** packs the yellow indicator and a flask of hot tea. Walk straight
   out the north door and down the ramp. Within 4.5 m of the snowcat, press **E** to board.
2. Drive north with **W**. **A/D** turn the tracks even at rest, **S** reverses, **Space**
   brakes. The amber pointer and turn instructions are relative to the hull, not the camera.
   Blue ice gives longer stops and wider skids. The loaded cat brakes for grades over 18%.
3. When stopped at the break of slope, **E** to step out on skis. Follow the orange
   pennant downhill. **S** ploughs; **G** steps off the skis. Walk within 6 m of the
   striped mast. Stop and press **E** to take an eight-second wind run. Look at the
   dial, then up at the cups. Moving interrupts the count; stop and press **E** again.
4. When the pennant goes green, turn toward the flashing cat. **Shift+W** to run uphill,
   **E** to board. Hold **Space** and **A** or **D** to pivot until the needle points
   home. Drive back to the red hut. Start braking when the guide calls for it.
5. **E** to leave, **G** to walk. Follow the ramp up to the radio and **E** to transmit.
   Your chart stays on the bench until the next outing.

Warmth falls faster in a gale or standing still. **T** outdoors spends the one flask for
up to 40 points; the cab and hut restore warmth over time. Run out and the party is
recovered without a report. This is a game reserve, not a medical simulation. **M** or
**Esc** opens and closes the map. **X** on the map restarts; a new set-down abandons
the expedition. Outings are not saved between sessions.

The map: click anywhere on the continent, or a named place; the clock buttons move the date and hour or run
time faster. Walking: WASD, Shift to run, Space to jump, the mouse to look, M or Esc for the map.

### Skiing

Try the descent above Talbot Glacier: `cargo run --release -p antarctica -- --offline --spot -65.203554,-63.270669 --at 1964-12-01T05:30Z`. Press **G** on the snow. Look slightly down. Let the slope start the glide, then link short **A/D** turns. **S** ploughs; turn across the slope while braking for a skidding stop. Slow below 2 m/s before stepping out with **G**. The speed shown is horizontal km/h.

- **W** alternates pole strokes on gentle ground, then tucks at speed. Hold **left mouse** to plant both poles. Each push has a recovery; the poles can't accelerate you once you outrun them.
- **Z/X** lean left/right. Lean into a turn to tighten it, or against it to ease off. **Up/Down arrows** shift weight onto tips/tails. Loading the tips sharpens the turn but buries them more in blown snow. Blue ice offers less edge grip. The wind acts on your speed relative to the air.
- The mouse looks independently while moving; **R** centres the view on the skis. At rest turn with the mouse. **Shift** crouches, reducing drag and edge authority. **Space** jumps; compress first for more lift. Cresting a roll can also put you in the air. Turning in flight changes how you land, not where you travel. Absorb a drop with bent knees: a hard or sideways landing can put you into a recovery slide.

The research stations and field camps of the SCAR gazetteer stand where it puts them, in generic forms (a few
modules, a mast, fuel tanks); their walls stop you.

Outside the survey there is no objective. There is no score: the weather (katabatic wind, storms, drifting snow and whiteout), the light and the music
follow where you are and when.

What you hear: the wind by its speed and the ground it crosses (whistling over rock, hushed down in
shelter, hissing with blown snow); your steps by what they break (cold snow squeaks, warmer snow crunches,
the wind-packed crust of the high ice cracks, blue ice where the map has it ticks and scrapes, rock is gravel); and the music,
written and played through `door::Music`.
In calm weather it is dungeon synth at its slowest (60 to 72 beats a minute), with no drums: standing, a pad
and a horn's call; walking brings the organ's pedal in. When a storm rises (a wind over 15 m/s, or as much
drift) the music crosses into a black metal song (guitars, bass and drums over the same pad and horn), the
drums coming in when you walk in it, and walking in a full storm takes the song to its hardest part; when
the storm falls away the music crosses back. The light is heard too: in the dark the song is played up to a
sixth slower and the horn is held back, and both come forward with the sun. The more open the land, the more
room is heard. (The first song is heard a second or two after the walk begins: it is written and mixed
first.)

- `--script WxH [--place NAME | --spot LAT,LON | --traverse | --spires] [--at T] [--settle]`: no window, commands on stdin (engine/window `script`);
  `status` gives the place, sun, wind, drift, sight and temperature, plus `mode` (cat/truck/plane/heli/walk/ski/none),
  horizontal `speed` (m/s) and `yaw` (degrees clockwise from map north), `life` (active, falling, sliding,
  wrecked or dead), `hp`, last injury `cause` and `wrecks`. Free travel on foot adds
  `nearest`, `range` (m), `turn` (degrees, positive right) and `board` (whether E will board).
  The script clock advances with the input frames, not the time spent drawing or waiting on terrain.
  The traverse adds
  `line` (north/east), `leg` (kit/outbound/survey/count/return/home/complete or rescue), `range` to the current
  target and `cat_range` (m), `turn` (degrees, positive right), `inside`, `warmth`, `tea`,
  `run` (seconds), `gust` (m/s) and the vehicle's `limit` (clear/grade/sea/station).
  Twin Spires reports `line twin`, `leg spires`, `photo` (ski/finder/plate/album/filed),
  live `span`, `pan`, `tilt` and `pitch` in degrees, `visibility` and `ready`. On the
  outward ski `range` is distance from the cat's starting point, not a solution.
  The fieldbook adds `screen book` / `screen print` and `prints` (number filed this
  session). Remote cameras use `line field`; `study`, horizontal `span` and vertical
  `rise` describe the live observation. The field camera adds `personal` (number kept)
  and screens `camera`, `proof`, `contacts`, `replace` and `enlarged`. After the shutter
  frame the next frame displays the proof.
- `--wav PATH SECS --place NAME [--at T]`: a walk's sound (music, wind, steps) to a file.
- The data: `data/` (read `DATA.md` and `data/LICENSES.md`), found through `ANTARCTICA_DATA`, else a
  `games/antarctica/data` in or above the program's folder or the current folder.
- The look: `LOOK.md`.
