# Gunfight — implementation plan: one world, two ways in

**Status:** Target milestones, not completion claims. See [campaign status](campaign-status.md) for live evidence and [architecture contract](architecture-contract.md) for the implementation rules. A–E below are work packages. Player releases group these as One Street (A–C + succession), The Outbreak (D), Living Town (E1–3), The County (E4), and Living World (history and long-term validation).

## What is verified today, and what is not

| Fact (read in code) | Consequence |
|---|---|
| `run::judge` ends with `rooms.iter().all(cleared)`. An empty room list is an immediate `Won`. | Blocks any objective-free session. First fix in Release A. |
| `run::judge` returns early when `world.player` is `None`. | A vacant world already skips judging, but nothing else has been checked without a player. |
| `Run.seed` lives on the run. | The seed must move to world provenance before worlds outlive runs. |
| `kept.rs` stores `seen_card` and `best_s` in `kept.txt` through `window::data::write_whole`. | The profile file exists. There is no world save, and the durability of `write_whole` is unread. |

**Taken from the design doc, not re-checked here:**
- `items::Place` covers grid, wearer, hands and attachment.
- `loadout` reads `world.run.seed`, and `bots::next_room` reads mission rooms.
- `Play::step` supplies a shown area to gameplay.
- The evaluation numbers (17.10 ms p99, 36.09 ms maximum in the warehouse workload).
- The `world/terrain`, `roads`, `plane`, `settle` and `scatter` crates are candidates only.

**Not established:**
- That physics state can be saved and resumed mid-motion.
- That static matter and navigation can be split or joined across areas.
- That a populated street fits the frame budget.
- That any of this is fun.

## Ownership

| Role | Code area | Owns |
|---|---|---|
| Sim | `engine/gunfight/src/world.rs`, `run/`, `items/`, `body` | Tick order, objectives, needs, tasks, durable IDs, control binding |
| Map | `engine/gunfight/src/map/`, `world/*` adapters | Places, validation, arrival selection, population seeding |
| App | `games/gunfight/src/play.rs`, `kept.rs`, `report.rs` | Title, session boundary, world browser, pause, acceleration requests |
| Storage | New module inside the existing game crate | Checkpoint format, commit protocol, recovery |
| Presentation | Renderer, HUD, audio crates | Cues, panels, map and journal, captions, accessibility |
| QA | Tests beside each crate, `--sim`, playtests | Law tests, performance runs, player sessions |

One rule holds across all roles: the world owns outcomes. The App and Presentation roles never mutate it by drawing or by menu choice.

## Releases

Every release keeps Quick Play playable and passes the parity check: matched scenarios that differ only in retention give the same choices, quantities and warnings.

### Release A — Two ways in (stage 1)

**Player gets:**
- A title screen with Quick Play, retry, reroll and return to menu, plus Settings and Quit.
- Continue and Load World appear disabled with an explanation, or not at all. No fake save menu.
- A development-only objective-free scenario.

**Integration order:**
1. Sim: represent "no objective" separately from "all complete". Keep death-before-clear precedence on the same tick.
2. Sim: move the seed from `Run` to world provenance and update `loadout`.
3. Sim and Map: give the scenario controller a destination instead of having `bots::next_room` read room order.
4. Map: split location generation, population and objective selection in `map/mod.rs`.
5. App: add a session (world, objectives, retention) to `play.rs`. Switching sessions releases input, voices, camera targets and jobs.
6. App: make the shown area an explicit tick input.

**Ship when:**
- Existing random runs, the CLI and headless `--sim` behave as before under same-run comparison.
- A no-goal world stays live indefinitely and never shows a result.
- The first terminal event is latched once with its tick.

**Player evidence:** an existing player starts a round from the title in one action and reports no difference in the round itself.

### Release B — A shared day (stage 2)

**Player gets:** hunger, thirst, real consumables with portions, a clock and daylight, rest and sleep with a visible finish time and cancel, and quiet contextual warnings.

**Integration order:**
1. Sim: one integer-tick calendar on the existing step (hypothesis: 86,400 ticks per day).
2. Sim: hydration and energy as bounded states with hysteresis warnings, applied once per tick at a documented stage.
3. Sim: consumables and pouring on the existing `items::Place` model.
4. Sim: the task record (actor, targets, progress, reservations) shared by player and NPCs.
5. App: acceleration as more ordinary steps per frame up to a work budget, stopping at the earliest interruption.
6. Presentation: needs cues, a body panel and captions.

**Ship when:**
- A nearly thirsty character in a ten-second Quick round gets the same warning and options as in a retained session.
- Pause and pausing menus add zero ticks.
- Stepping and sleeping to the same tick agree.
- A default short round shows no needs chore.

**Player evidence:** an unfamiliar player explains a thirst cue unprompted. Quick Play regulars do not describe the round as cluttered.

### Release C — A street you can return to (stage 3)

This is the first persistent release: One Street, Twelve Days, with six homes, a corner shop, a creek, a bed and a paper map.

**Player gets:** New World, Load World, Continue, and Save and return. The moved chair, the half-empty bottle, the map marks, the time and the character's condition all survive quitting.

**Integration order:**
1. Sim: durable identities. Generated IDs come from a stable address, play-created IDs from a saved monotonic allocator, and none are recycled. No arena slots go into saves.
2. Sim: removal and override records for generated objects, so the pantry does not refill.
3. Storage: one complete checkpoint with everything the design lists, including active tasks, doors, velocities and random streams.
4. Storage: the commit protocol. Write a new generation to staging, validate, flush, atomically publish the manifest and retain the previous generation.
5. Storage: restore in the order identities, references, derived state, then validate before accepting input.
6. Map: the street as a validated place with a legible arrival, kept entirely resident.
7. App: world browser, creation flow, and failure states (Retry, return to play, destructive exit).
8. Presentation: map marks and save status.

**Ship when:**
- An uninterrupted run and a save/load continuation agree under equal inputs in the same test run, including mid-task.
- Interruption injected at every commit transition recovers to a valid prior generation with a notice, and never to a blank world.
- Nested-container tests find no duplication, cycles or lost quantity.
- Quick rounds between sessions leave the world and `kept.txt` untouched by each other.
- Unsupported versions are refused without modification.

**Player evidence:** the full end-to-end demonstration from the design doc, run by someone outside the team, who then finds yesterday's belongings without help.

### Release D — Lives and neighbors (stages 4–5)

**Player gets:**
- Permanent death with a recorded history.
- A successor who arrives as a different person and can discover, but not inherit, what the last one left.
- Former residents as zombies with signs of a prior life.
- One autonomous human with a routine, needs and a promise.

**Integration order:**
1. Sim and Storage: a terminal commit at a completed tick before any successor is offered. Publishers are serialized so no older autosave replaces a death record.
2. Sim: a world valid with no controlled person. Character knowledge and map annotations are per-person facts or physical objects.
3. App: new-arrival screen and world history.
4. Map: a household history pass, so contents are explained by who left and when.
5. Sim: population as persistent individuals. No refill on leave or reload.
6. Sim: one human on the shared task machinery, with memory records (actor, time, place, confidence, source) and one agreement type.

**Ship when:**
- A write error at death never yields both a living copy and a successor.
- The successor starts with no markers, standing or private possessions from the prior life.
- Over several days, the human's resources are conserved and every wait has a recorded reason.
- A crowd-load run is measured before density rises.

**Player evidence:** asked what to do next, a player chooses to revisit the old house. A quiet spring day is described as worth playing.

### Release E — A place with seasons and neighbors (stages 6–9)

This is delivered as separately gated increments, each of which must produce a visible choice.

1. **Connected places (Map, Sim):** two joined areas, both resident, then a neighborhood of roughly 20–30 buildings. Gate: neighbors generated in opposite orders share edges. Round trips preserve identity, doors, perception and paths, including at negative coordinates.
2. **Resident working set (Sim, Storage):** background preparation published only at tick boundaries, eviction, regional records under one manifest, and distant simulation only where measured. Gate: memory plateaus over repeated long walks. Crossing while saving yields one person, one bottle and one interval of thirst.
3. **Seasons and home (Sim, Presentation):** weather fronts, exposure, spoilage, one garden, one power source with one consumer, furniture, and repair on the same physical representation. Gate: leaving and returning resets nothing. A season changes a decision players can name.
4. **County (Map, then all):** more settlements, travel, levels, vehicles and communities, one feature at a time. Pedestrian crossings must be reliable before vehicles.

**Player evidence:** players recognize the same street in winter and care what the next person finds.

## Design domains and where they land

| Domain | Release |
|---|---|
| Title flow, session boundary, parity contract | A |
| Objectives (none versus complete, latched result) | A |
| Clock, acceleration, sleep interruption | B |
| Hydration, energy, fatigue | B |
| Exposure, illness | E3 |
| Morale, learning | After E3, only if they change a decision |
| Items, containers, tasks, reservations | B, hardened in C |
| HUD, interaction verbs, accessibility, captions | B onward, reviewed every release |
| Durable identity, checkpoints, recovery | C |
| First place, arrival validation, map object | C |
| Death, successor, history, journal | D |
| Zombies as residents, humans, memory, agreements | D |
| Theme vocabulary and structural variety | C for the street, E1 for the rest |
| Regions, streaming, relevance tiers | E1–E2 |
| Weather, food, farming, utilities, home building | E3 |
| Sound beds, appliance cues | B (needs), C (interiors), E3 (weather) |
| Travel, vehicles, levels, communities | E4 |

## Techniques (and why)

- **One whole checkpoint per save, no delta database.** This is the simplest format that can be proven recoverable. It bounds the format work and makes "uninterrupted equals reloaded" directly testable. Regional records wait for measured save size or latency. *Risk:* restoring physics state mid-motion is unproven. If continuation tests fail, persist more state rather than settling the scene.
- **Staged write plus atomic manifest swap, keeping the previous generation.** This gives crash recovery with standard-library file operations. *Risk:* confirm what `window::data::write_whole` guarantees before reusing it, since `kept.txt` tolerates loss and a world does not.
- **Extend `items::Place` and the existing arenas.** A second inventory or an entity framework would be a second rule set and would break parity by construction.
- **Sleep as repeated ordinary steps.** It is equivalent by definition. Closed-form shortcuts are added per system only after a same-run comparison proves them.
- **Keep the whole street, then the whole neighborhood, resident.** This defers streaming, the highest technical risk, until joins are proven with both sides loaded. *Risk:* monolithic static matter and derived navigation may not split cleanly.
- **Stable-address IDs and independently addressed generation draws.** These make geography independent of load order and let decoration change without moving the next street.
- **No new dependencies assumed.** Hand-written or existing in-repo serialization is preferred. A serialization crate needs a stated reason. No snapshot crates, per project rules.
- **Reuse the `world/*` crates through one coordinate adapter** before writing any new terrain code. They are not yet integrated.

## QA for every release

- **Law tests, not frozen outputs:** conservation of items and quantities, unique parents, no cycles, finite values, zero ticks under pause, and same-run `generate(seed) == generate(seed)`. Round-trip tests use freshly generated worlds. No golden files, hashes or screenshot locks.
- **Parity suite:** matched temporary and retained scenarios, including a retained world with a room objective and a temporary world with none.
- **Failure injection (C onward):** full disk, interruption at each commit step, malformed references and stale background saves.
- **Performance:** functional runs on `box2` and comparable timings on `desk`. Repeat the evaluation workload at matched resolution and seeds before and after each release. Record p50, p95, p99, worst, step versus draw, memory and save latency. The target is p99 under 16.7 ms in normal traversal. The warehouse baseline already exceeds it, so no density increase without measurement.
- **Standing rules:** no panics in production paths, no audio-thread allocation, safe Rust. `report.rs` inactivity counts must not flag purposeful rest.
- **Human checks:** unfamiliar players identify themselves and the way onward at each arrival. Listen at fixed volume. A nonblank frame is not a verdict.

## Open risks and decisions

- The clock compression, season length, reserve sizes, permanent-death default and street size are playtest hypotheses.
- The opening obstacle and the market's structural repetition, found in the evaluation, are unresolved. They gate arrival quality in C and variety in E1.
- If Release B makes short rounds worse, fix that before starting C.
- Stop conditions: a failed continuation test, a duplicated object or an unrecoverable save blocks the release that introduced it.
