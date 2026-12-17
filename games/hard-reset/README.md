# HARD RESET

From the workspace root:

```sh
cargo run --release -p hard-reset
cargo run --release -p hard-reset -- --map resort
cargo test -p hard-reset
```

Choose **Esc → Maps / Travel** or launch with `--map NAME`: `block` (apartments), `foundry` (industrial district), `terminal` (airport), `resort` (mountains) or `concrete` (underground). Without `--map`, the game opens the last autosaved world, or BLOCK on first launch. The numbered stops below the five maps are local to the current environment.

You start in first person. Hold left mouse to send pulses through the roaming robots, dodge their colored motes or intercept them with a pulse. Reset several robots in quick succession to build a chain. Airborne resets score double, surf resets triple. The mint bar is sync; losing it reconnects you at your entry point. The gold bar is dash readiness. **Esc** pauses and opens the hub.

## Default controls

| Keys | Action |
| --- | --- |
| WASD · Shift · Caps Lock | Move · sprint · hold to walk |
| Mouse or arrows · left Alt · Q/R | Look · free look · lean left/right |
| Space · Ctrl · Z · F | Hold to chain jumps · crouch/slide · prone · dash |
| Left/right mouse · 1–3 or wheel | Pulse / focus · select a dock |
| E · wheel while carrying · left mouse | Interact, recover or release · change reach · throw |
| H · C/V · Backspace | Return to entry · checkpoint/restore · rewind |
| K (RESORT) · W · A/D · S · Ctrl | Toggle skis · push · carve · brake · tuck |
| T · F6 | Set start, then finish more than 3 m away · race the selected route |
| Tab · B · Esc | Inventory · workshop · hub/back |
| F1 · F2 · F3 · F10 | Bindings · character · Pulse Lab · toggle HUD |
| F5 / F9 | Save / load the manual slot |

Build speed before holding Space. In the air strafe and turn together; tap jump beside a wall to kick away. Try the **Kite** voice from the pack: pulse toward a nearby floor to lift off. In menus use arrows and Enter, or left/right click to increase/decrease. Drag a preview to turn it, wheel to zoom. Ctrl+Z/Y undoes/redoes style or workshop changes.

**Traversal:** with hands free, hold **W + Space** to vault a low rail, mantle onto a shelf or climb a reachable ledge with standing headroom. The device moves to your hip as your hands plant on the edge. Narrow ledges may support only one hand. Release either key, crouch, go prone or dash to interrupt. Jumping from a moving deck carries its velocity into the jump.

**Running vaults:** face the direction of travel and hold **W + Space** before reaching the obstacle. At 20–30 m/s, allow several metres of run-up and a clear landing beyond the rail to keep your horizontal speed. A late jump or blocked exit can prevent assistance. Vaults don’t track moving landings.

**Escalators:** at either end of CONCRETE’s mall canyon, follow the yellow chevrons. The north lane goes down and the south lane goes up. Step onto the dark plate and release movement to ride. Face against the arrows and hold **W** to go against the belt. **Space** jumps off with the belt’s motion. These continuous ramps carry players, not loose objects or robots.

**Skiing:** in RESORT, press K or toggle Skis in Play / Rules. Look down to see the skis and your stance change. Push off with W and release to coast. A/D carve without turning the camera, Ctrl tucks, S brakes and Space jumps. Turn skis off to walk. The snow doesn't deform.

**F2 → Wardrobe:** use Up/Down or scroll over the panel to reach all rows. Use Left/Right or click to cycle shirts, undershirts, sweaters, shorts, trousers, shoes, boots and belts. Set **Jacket** to **Off** to see the base layer. Choose fabrics separately from colors. The **Utility** belt adds two cosmetic pouches, not inventory space. **Lookbook → Keep look** saves the outfit with your device design.

## Sandbox

- **Esc → Play / Rules** changes mode, bot count, movement, world rate, daylight and weather (**Snow** on RESORT, **Rain** elsewhere). Sandbox has bots; Relay raises their tempo after each circuit. Load circuit cycles through scenarios and applies one immediately. Movement, Freeplay and Creative remove bots. Freeplay enables persistence; Creative marks the selected object. Each map remembers its own rules.
- **Tab:** drag items between grids, R rotates, right click selects for actions, G drops a parcel. Aim directly at it within 3.1 m and press E to recover it. Release left mouse after a throw before pulsing. Select an item with the mouse or Up/Down. Press **Enter** or **I** to inspect it, **E** to equip or use it, or **1–3** to swap a device into a dock. Keep at least one device docked. Cases hold items, not other cases.
- **F3 → Lookbook:** a look applies character and active device design. Four loadout banks instead remember device identities and designs across all three docks plus the active slot. Select **Loadout bank → Store docks**, rearrange equipment, then choose **Recall**. These are your actual items: recover missing devices and make space for displaced ones first. Recall does not replenish supplies or undo wear.
- **B:** aim with right drag over the scene. Left click selects at screen center; Shift+click places the selected pattern. Wheel turns, Shift+wheel scales. Use the panel for material, physics, position, duplicate and light edits. Assign the same nonzero group to several props and turn on Edit group to transform them together. F5 saves the whole session, not just the selected group.
- **C / V / Backspace:** checkpoint and rewind capture the world, not just position. Changes to your avatar, equipment, inventory, rules or layout clear incompatible captures and stop active runs. Browsing does not. Recover parcels first if they block an undo, architecture reset or nonpersistent save.

### Routes and replay

Open **Esc → Routes / Replay** and select one of five slots per map: Arc, Bolt, Crest, Drift or Echo. `>` marks the active slot. Choose **Race** to race its ghost or **Replay** to watch it. Switching slots stops the current attempt and clears rewind history.

Press **T** at the start, then again more than 3 m away to set the finish. This run is **practice**. Press **F6** to retry with both gates set. The first timed finish replaces practice even if slower; after that, only a faster finish replaces your personal best (PB). Pressing T after finishing starts a route in an empty slot without erasing the old one. If all slots are full, select one and confirm **Clear** twice.

| During replay | Action |
| --- | --- |
| P · Space · Esc · F6 | Pause/resume · restart playback · back · race this route |
| Left/Right or wheel · drag the timeline | Scrub · seek and pause |
| Up/Down | Change playback speed from 0.25× to 4× |
| F · right drag or A/D · Q/E · W/S | Toggle first person/orbit · turn · tilt · zoom |
| V · right drag · WASD · Q/E · Shift | Toggle free camera · look · fly · descend/ascend · fly faster |

The replay HUD shows horizontal speed, vertical velocity and sampled movement inputs. You can move the camera while paused. Older recordings without input samples still play.

### Furniture and animation

Press **E** to pick up loose furniture. Turn to rotate it, scroll to adjust reach, then press E to release or left-click to throw. Each solid part is tested separately, so a chair seat can slide between table legs. Mass affects momentum transfer, and an off-center hit can spin both objects. Props stay upright: they can turn but not tip. The solver handles up to four translation contacts per object per tick, bottom first, so dense piles can still overlap.

**Landing:** look down during a hop or drop. Your legs extend on descent, then your knees bend and the device dips a moment later. Harder landings compress farther and recover more slowly. This animation never tilts the camera or delays your next jump.

Look down while strafing on stairs: each boot samples the ground and stays planted through a turn. Clothing follows the pose, and the off hand can release the device to reach or climb. Ground contact is sampled under each boot, not along the whole ski, so tips can clip steps. Reset robots collapse from their current pose and keep reacting to moving supports until respawn. Saves and rewind retain each wreck’s pose and motion. Contacts approximate the shell and joints against up to 12 nearby solids, so small details can clip. Wrecks don’t push furniture or affect scoring.

## Inventory capacity and inspection

**Tab → Carry:** items need both free grid cells and enough volume. Pack (12 L), Pocket (4.50 L) and In Case (3.60 L) show used / total litres. Gold means full or too little space for the item being dragged. Rejected transfers leave items in place. Rotation changes fit, not volume. Stacks count every unit, even when merging. A rigid case occupies 4.20 L empty or full; inspect it to see its contents and loaded mass. Each dock holds one 1.50 L device.

Select a carried item and click **Inspect 3D** or press **Enter / I**. Drag or use A/D to turn it; scroll or use W/S to zoom. Arrow keys work too. **Esc**, Enter, Tab, right-click or **Back to bag** returns to the same selection. Recover dropped items before inspecting them.

- **Q/E** cycles the original design, installed presets, archived designs and other carried devices. **Z/X** cycles voices. You can also click either half of each row. **R** resets the preview. Designs with unavailable voices are skipped; the original can still show its fallback.
- **F** or **Favorite look** keeps the preview with your current avatar in **F3 → Lookbook → Archive NN**. Previewing and favoriting leave both stored and equipped devices untouched. Leaving discards the trial. Restoring the look applies it to your avatar and active device. Exit inspection before using F5/F9.
- **Delete a look:** favorites and saved looks share 12 slots. To free one, highlight a personal **Archive NN** row and press **Delete**, or Shift+left-click it. Check the number, then **Enter** or left-click the same row to confirm. **Esc** or selecting another row cancels. Later entries renumber; items, pack presets and loadouts are unaffected.

## Share a Workshop layout

1. Release any carried furniture. Press **B**, choose **Shared file** with the arrows or left/right click (slots 01–99), then **Export layout**. Existing files are never overwritten. Choose a free number if a slot is taken.
2. Send the resulting plain-text RON file from `workshop/<map>/layout-NN.ron` under the game data directory below. For example, `workshop/block/layout-01.ron`. The recipient can rename it to another free number in the same map folder.
3. On the matching map, select that file number and choose **Import layout**. This **replaces** the workshop layout rather than merging it. Ctrl+Z undoes the whole import; Ctrl+Y reapplies it. Save your previous work separately before leaving the map: undo history is in memory only.

The file names the map and base revision, lists removed IDs and changed or added props, and stores lighting. Unchanged objects come from the base map. Prop IDs, groups and door states survive; loose objects start at rest. No player, inventory, parked parcels, scores, rules, static architecture or mod code travels with the file. A successful import resets incompatible checkpoints and active runs, like any workshop edit.

Layouts require a matching base map. Imports reject invalid or reserved IDs, changed base identities, mismatched mechanisms or light links, blocked entry points, and collisions with the player or retained parcels. Move clear or recover the parcel before retrying. These checks do not prove every route is navigable. The combined limit is 2,048 props, 24,000 parts and 512 lights. Files are limited to 16 MB. Export publishes a completed file via a hard link, so the data filesystem must support hard links.

### Turn an export into a level variant

With the exported **Shared file** selected, choose **B → Register export**. This validates the file on disk (not unsaved edits), writes a new link pack such as `mods/level-block-01.ron` and requests a catalogue reload. It won't replace an existing file. Share **both** the pack and `workshop/block/layout-01.ron`. To use another free slot, rename the layout and update `slot` in the link pack. You can also write a link yourself:

```ron
(id: "sky-club", requires: ["block"],
 levels: [(id: "Rooftop club", map: block, slot: 1)])
```

**Esc → Modules → Level variant** cycles enabled links. **Visit base first** travels normally if necessary and returns to Modules without replacing anything. Back up the destination (F5 overwrites its manual slot, or export another layout). **Replace layout** imports the variant and opens Workshop; Ctrl+Z undoes it. This replaces the base map's layout, **not a separate save slot**. It follows normal map persistence. Disabling the pack removes its links, not already applied changes.

`map` is `block`, `foundry`, `terminal`, `resort` or `concrete` (no quotes); `slot` is 1–99. Packs cannot supply paths. Reload validates link fields, not external files. Each replacement rereads and checks the layout against the room, player and parcels. Rejected layouts leave the current layout alone; travel is independent. Reapply after editing an export; live reload only watches pack files.

## Saves and packs

Data lives in `$XDG_DATA_HOME/hard-reset` or `~/.local/share/hard-reset`. The engine's `--script 1280x720` mode isolates data; set `SCRIPT_DATA_HOME` to an absolute test directory to persist scripted sessions. The script command `quit` stops without closing the game normally; select **Save and quit** in the hub to test an exit autosave.

- Leaving a map or closing normally autosaves that world. `maps/index.ron` selects the committed slot (`maps/<name>/auto-0.ron` or `auto-1.ron`) per map. Back up the entire `maps` directory together. The old standalone `session.ron` and `block.ron` files are not read or overwritten.
- `maps/archive.lock` is a persistent lock file, not a stale-save marker. Leave it in place. Competing instances serialize autosaves; if another writer has advanced the archive, restart rather than overwrite its progress. An interrupted first autosave resumes on retry or startup when its reservation and slot agree. If the index is missing but any map has autosaves, or a staged slot is unrecognized, the game protects the archive instead of guessing. Close all copies, back up the whole `maps` directory and restore a matching backup, including its index. F5/F9 manual slots are independent of the index.
- Your settings, presets, avatar, inventory and equipped devices travel with you. Physical parcels, including their contents, stay where you dropped them. Return to that map to recover them. Props, doors, lighting, position, scores and route records are map-specific. **Keep changes** off resets architecture, lights and entry position on departure, not personal items. Switching maps clears the checkpoint, rewind and undo buffers.
- F5 writes the current map's full snapshot to `maps/<name>/manual.ron`, regardless of Keep changes. F9 restores this map's manual slot, including the player profile. Loads are rejected if they would change items parked on another map.
- Saves are validated and written via a synced temporary file and rename. **Overfull saves are rejected**, including overfilled cases in dropped or parked parcels. Nothing is automatically repacked. A rejected manual load leaves live state alone; an invalid startup session disables autosave for that run. Neither rejection rewrites the failed slot. Back up the data directory before recovery: F5 still overwrites the manual slot. If autosave fails, a normal close returns to the hub; quit again to discard unsaved changes. Lookbook import/export uses `look.ron`, not the full inventory. Files must be regular files under the data directory, not symlinks, at most 16 MB each.

## Modules

**Esc → Modules → Install example** copies the [annotated Orbit pack](src/content/orbit.ron) to `mods/10-orbit.ron` under the data directory. It won't replace an existing file. To try the whole set, cycle **Play / Rules → Load circuit** to **Orbit**. Loading a circuit changes rules immediately and resets points and carriers. Orbit also applies a character, garment, device design, movement preset and music mode. To try the pieces separately:

| Menu | Orbit example |
| --- | --- |
| F2 → Cast | Io |
| Wardrobe → Outerwear / Glove design / Coat preset | Eclipse parka / Solar mitts / Moon fleece |
| F3 → Voice / Design / Shell material | Perihelion / Sundial / Copper leaf |
| Play / Rules → Move preset | Moonwalk (uses Custom movement) |
| Modules or Settings → Theme | Afterimage |
| Settings → Cue palette | Glass tide |
| Settings → Music mix | Long eclipse / Fast orbit |
| B → Pattern | Copper sail / Moon cushion |
| B → Surface print | Taxi lights / Checkmate |

Use left/right or click to cycle. A design is a set of values, not a lock: changing its colors can change the displayed preset name. **Radiance is cosmetic.** Selecting another voice never repaints your device. Named clothing, designs and movement settings travel in the ordinary avatar, gear and map rules saves. Updating a file doesn't repaint existing objects or rewrite saved presets. Reapply a design to pick up its new values.

### Manage files

- Copy UTF-8 `.ron` files into `mods/`, then choose **Reload packs**. New files default to enabled. Select a row to see its filename, requirements and errors. **Enter** or click toggles the file; **Shift+Left/Right** or **Shift+right/left click** moves it earlier/later. **Disable all** keeps the files. Priority, disabled filenames, theme, cue palette, music mix, music volume and rate are saved immediately to `modules.ron` beside the `mods/` directory. Renaming a file makes it a new entry.
- The left number is priority, the right number is load order. [Stock](src/stock.ron) loads first. The first ready file loads next: dependencies outrank user priority, then filenames break ties. Startup, toggling and reordering skip invalid packs and their dependents. To resolve a conflict, move the desired provider earlier or disable the other file. Re-enable missing providers before their dependents can work.
- **Live reload** is opt-in per session. It checks filenames, sizes and modification times roughly once a second while Modules is open and focused. Use manual reload if your editor preserves these. A failed reload keeps the previous catalogue and checkpoints. **Staged** is a proposed load order, not an active pack; select the row to see what is actually live from that file. Fix the file and reload, or explicitly disable it. A changed catalogue clears checkpoints, rewind and active runs; scenario and workshop pattern selections follow their IDs where possible.

- In-game pack writers use `modules.lock` in the game data directory. Leave it in place. If another instance is publishing, retry. External editors do not take this lock.

### Sound and surface presets

**Simulation** is the default: listen without music. Pulse in a concrete stairwell, a furnished room and a warehouse. Nearby solid surfaces determine the direction, delay and strength of reflections. Soft finishes absorb more than metal or tile. Roof cover reduces wind and precipitation. In RESORT, **Snow** controls both the sound and the drifting flakes, whether you're walking or skiing. Exposed surfaces take on a dry dusting instead of a wet sheen. Flakes follow the replay camera and timeline, and disappear under cover and in equipment and character previews. Listen for crunch underfoot and a sustained scrape when skiing or sliding on snow.

Turn beside a lift, gondola or rail trolley and press **E** to hear its motor change under load. Machinery follows the actual moving parts, with walls muffling distant sources. CONCRETE's train is stationary: the hum comes from the carriage doors, which slide. These are local approximations, not a full acoustic simulation.

**Settings** (also **Modules → Audio / Music**) → **Audio** selects Simulation (environment and effects only), Atmosphere or Extreme. **Cue palette** changes synthesized game sounds independently of music and previews the selected cue. **Audition cue** cycles through all events and plays each, including stock sounds. **Music mix** changes the arrangement in either musical mode. **Music volume** (0–100%) and **Music rate** (75–125%) multiply the selected mix, independent of master Volume. Simulation fades music out. Audio mode is saved in the profile; the other sound choices live in `modules.ron`. Reloading a changed definition updates the mix and new sounds, not clips already playing. Missing presets revert to defaults until their IDs return or you select another preset.

**B → Surface print** cycles patterns. **Apply print** on a newly placed, single-solid Workshop form replaces its material, color and trim with an inlay on the local top face. The print adds no collision surface. Only the selected form changes, even with Edit group enabled. Base objects and parcels are protected. Undo with Ctrl+Z. Prints are ordinary parts in layouts; disabling a pack doesn't erase them. Print rows appear only when textures are installed.

```ron
(id: "brass-house", requires: ["block"],
 palettes: [(id: "Chimes", cues: [
    (cue: Bell, hz: 440.0, bend: 60.0, seconds: 0.7, grit: 0.03, overtone: 2.5, gain: 0.8)])],
 scores: [(id: "Half light", rate: 0.8, transpose: -4, organ: 0.9, drums: 0.5, echo: 1.0, gain: 0.8)],
 materials: [(id: "Brass", mat: Metal, color: 0xad8140)],
 textures: [(id: "Gilded grid", material: "Brass", pattern: Checks, cells: 6, ink: 0x133125)])
```

- **Palettes:** one to thirteen unique cues from `Pulse`, `Bot`, `Link`, `Reset`, `Drain`, `Step`, `Hop`, `Door`, `Bump`, `Dash`, `Glass`, `Bell`, `Menu`. Omitted cues use stock sounds. Pitch starts at `hz + bend` (20–4000 Hz) and approaches `hz` (30–3000 Hz). `seconds` 0.02–1, noise blend `grit` and `gain` 0–1, `overtone` frequency multiplier 1–6. Neither endpoint times the multiplier may exceed 12 kHz before gameplay pitch changes.
- **Scores:** `rate` 0.5–1.5 scales bell and drum clocks, `transpose` −12 to +12 integer semitones affects pitched voices, `organ`, `drums`, `echo` and `gain` are 0–1. Drums controls Extreme's kick, snare and hats. These are synth controls, not imported samples or songs.
- **Textures:** `material` names a loaded material. Choose `Stripes`, `Crosswalk` (perpendicular stripes) or `Checks`, 2–8 `cells` per patterned axis, and a contrasting RGB `ink`. Up to 32 non-solid accents per print count against layout limits. No image files or shaders. `Default` is reserved for these new lists and level names.

### Write a pack

`id` names the pack; `requires` lists pack IDs, not filenames. Omit unused lists. IDs are case-sensitive, 1–26 printable ASCII characters without edge spaces. Use unique IDs in each category and declare providers of referenced definitions. Example `mods/afterglow.ron`:

```ron
(
    id: "afterglow", requires: ["block"],
    chords: [(id: "Comet", rhythm: 14, force: 0.45, effect: Echo, tone: 1.1)],
    equipment: [(id: "Sunset", voice: "Comet", gear: (shape: 1, core: 2, fins: 3,
        shell: 0xab814f, accent: 0x112244, glow: 0xff805f, mat: Wood, wear: 0.1, decal: 1))],
    garments: [(id: "Dusk shell", layer: Jacket, style: 4, color: 0x883366)],
    materials: [(id: "Oak", mat: Wood, color: 0xab814f)],
    forms: [(id: "Deck", size: (3.0,0.15,2.5), pitch: 0.2, material: "Oak", loose: false)],
    movements: [(id: "Drift", gravity: 600.0, air: 160.0, jump: 320.0, friction: 2.0)],
    scenarios: [(id: "Dusk", bots: 4, goal: 8, tempo: 1.1, sun: 0.2, rain: 0.5,
        gravity: 600.0, movement: "Drift", equipment: "Sunset", garment: "Dusk shell")],
    themes: [(id: "Ember", panel: 0x231914, accent: 0xffac86, highlight: 0xaaddff, text: 0xfffafa)],
)
```

- **Voices:** `rhythm` is 3–100 ticks of 10 ms, `force` 0.05–2, `tone` 0.25–3. Effects: `Chain`, `Bloom`, `Slow`, `Lift`, `Mend`, `Echo`. To override a chord, require its current owner. The original pack ID and chord ID determine the saved `voice_id`; keep both stable. Overrides inherit the key. Colliding keys are rejected. Set `voice` on equipment rather than calculating a key. A stock voice selects its shape; a custom voice keeps the design's shape. If the pack goes offline, that shape supplies a stock fallback until the pack returns or you choose another voice. Older gear without a key uses its stock shape. Chords do not take a `radiance` field; put `glow` on gear.
- **Designs:** paste Lookbook exports into `looks`, or reuse the `avatar` part in `characters: [(id: "...", avatar: (...))]` and `gear` in `equipment`. Shape, core, fins and decal use 0–5, wear 0–1. Colors are `0xRRGGBB`. Device finishes use `Metal`, `Plastic`, `Glass`, `Wood` or `Rubber`. Duplicate preset values that would make selection ambiguous are rejected. Themes need bright inks on a dark panel.
- **Garments:** `style` defaults to 0. For `Shirt` use 0 shirt, 1 undershirt or 2 sweater; `Trousers` 0 trousers or 1 shorts; `Boots` 0 boots or 1 shoes. `Jacket` requires 1 track, 2 long coat, 3 vest or 4 hooded. `Gloves` and `Trim` accept only 0. Clothing material presets use `Fabric` (canvas), `Carpet` (wool), `Plastic` (nylon), `Leather` or `Rubber`.
- **Outfits:** inside `avatar`, optionally add `outfit: (base: Sweater, shorts: true, shoes: true, belt: Utility, top: Wool, bottom: Denim, footwear: Canvas)`. Choose `Shirt`, `Undershirt` or `Sweater` for `base` and `Standard`, `Utility` or `Bare` for `belt`. Each fabric accepts `Auto`, `Cotton`, `Canvas`, `Nylon`, `Wool`, `Denim`, `Leather` or `Rubber`. Omitted fields default to a shirt, trousers, boots, standard belt and automatic fabrics.
- **World:** forms use XYZ metres (Y up, 0.03–20 per dimension), X pitch in radians (−1.55 to 1.55), and either a named `material` or inline `mat` and `color`. Movement ranges: gravity 200–1400, air 5–1000, jump 120–650, friction 0–10. Scenario fields: bots 0–24, goal 1–999, tempo 0.3–3, sun/rain 0–1 (`rain` sets snowfall on RESORT), gravity 200–1400. Optional links: `character`, `garment`, `equipment`, `movement` (overrides gravity). Optional settings use `mode: Some(Relay)`, `speed: Some(1.0)` (0.25–2), `music: Some(1)` (0–2). See Orbit for a complete example.
- **Limits:** 32 pack files including disabled files, 512 KiB per file, 256 directory entries and 512 catalogue definitions including stock. Only regular files, no symlinks. A directory-wide failure or invalid preferences can force stock-only startup; repair `modules.ron` and restart if it's unreadable. Packs use existing meshes, material families, effects and music modes. They cannot load native code, custom shaders, external textures, audio samples or map geometry.

## Development record: BLOCK frame time

At the static spawn, median frame time went from **15.48 ms** to **18.23 ms** after lighting and physics changes, then to **6.23 ms** after visibility culling, a depth prepass and caching resting props. In that last run the 95th percentile was **7.04 ms** and median CPU time was **0.72 ms**.

Measured on `desk` (Linux, GTX 1060 6 GB), scripted at 1280×720 with 12 warm-up frames and 120 measured frames. The release build used eight codegen units with link-time optimization off. These measurements predate later audio, robot and replay edits; they aren't timings for the full release or for active gameplay.

## Limits

Map changes rebuild the renderer synchronously, not as a continuous open world. Robots steer locally rather than planning across the building. Rewind and undo are bounded, in-memory tools. Each map’s five route slots share **18,000 poses (15 minutes total at 20 Hz)**. A recording that won’t fit does not overwrite another slot. Replays show recorded poses in the current paused world, not a recording of the whole scene. Brief inputs can fall between samples. In-progress runs and temporary effects are not saved. Audio uses synthesized events, panning and a short indoor reflection. Save format and content definitions may change during development.
