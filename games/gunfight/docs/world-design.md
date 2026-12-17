# Gunfight — one world, two ways in

**Game and technical design · proposal, not an implementation status report.** This is the target for the existing Gunfight application. [Current play](design.md), [direction](direction.md) and the [simulation contract](rewrite-contract.md) describe the starting point. Where the older roadmap assumes a different population or a single run format, this proposal gives the new direction. It does not change the rules of the shipping game today.

> Quick Play makes a small world and throws it away. New World makes a place you can come back to. Nothing inside the world knows which button you pressed.

## The promise

Pick a random map and play the short game you know. Or make a town, move into an empty house, learn which floorboards creak, meet someone who remembers its previous owner and, a winter later, return as a different person. The rain, the refrigerator, the contents of your pockets and the time it takes to get thirsty work the same way in both.

Gunfight stays real-time, top-down, single-player and playable offline. The long game is about **turning an unfamiliar place into a home and seeing what survives you**. Zombies are the common danger. Finding another living person should be unusual enough that you remember the circumstances. A quiet day should still offer worthwhile choices. Short play stays a destination in its own right, not a tutorial or a source of unlocks for the long game.

### The parity contract

| May differ | Quick Play default | Persistent world default |
|---|---|---|
| Initial conditions | A fresh character, an encounter population and a random location | A household, a background, a season and a population shaped by an outbreak |
| Extent | A bounded handful of sites | A finite connected region, eventually several settlements |
| Objectives | Today's ordered room goals and result screen | No mandatory victory; personal plans and commitments |
| Retention | Discard the world when the player leaves | Keep the world, including when its player character dies |

**That list is exhaustive.** Rules, content catalog, time scale, actions, physical laws, perception, needs, item wear, environmental changes and interface affordances are shared. Defaults select facts, not permissions. There is no Quick-only hunger multiplier, weather freeze, cheaper physics, protected inventory or automatic healing. A population can initially contain no zombies; that does not disable a species. A map can lack a lake; the rules for fishing still exist. A short session can last all night if its objective is not resolved.

**The simplest acceptance test:** give two new characters the same bottle, thirst, surroundings and elapsed time. Let one session retain its data and the other discard it. Before leaving, both characters must have the same choices, water remaining, condition and warnings. Repeat with a nearly thirsty character in a ten-second round. The warning must appear there too. Ordinary rounds rarely show it because characters start comfortable and little time passes.

## From the title screen to a second life

The title has six choices. There is no second executable, separate survival tutorial or mandatory setup wizard.

| Choice | Player experience |
|---|---|
| **Continue** | Resume the last persistent **world**. If no one is under player control, open its new-arrival screen. Disable with an explanation if no compatible save exists. A quick round never changes this destination. |
| **Quick Play** | One action starts a random encounter using the familiar defaults. An adjacent Customize option exposes seed, theme, extent, starting character, population, time and weather as those become available. Results offer retry same setup, reroll or menu. Retry creates a new instance, not a rewind of another world. |
| **New World** | Name and editable seed first. Preview terrain, settlement density, starting season, outbreak age and populations under Advanced. Show only supported choices. Confirm geography, then choose a character and a plausible arrival. Commit the first save before handing over control. |
| **Load World** | Show distinct worlds with name, last played time, in-world date, current character or vacancy, lives lived and compatibility. Resume, inspect history, rename or delete with explicit confirmation. Names are labels, never file paths. |
| **Settings** | Controls, text scale, contrast, motion, audio mix, captions and display options belong to the profile. They must not change the world seed or advance time. |
| **Quit** | Exit without changing a world. |

Pause always stops time. In a retained session, **Save and return** waits for a successful commit. If it fails, stay paused with Retry, return to play, and a clearly destructive exit option. In a temporary session, identify what will be discarded. Never overwrite a persistent world because the player selected the same name or seed. Switching sessions releases all old input, audio voices, camera targets and outstanding jobs.

**World and character are separate.** One controlled living person per world at a time in the initial design. Character creation offers name, appearance, age, former occupation, a short background, starting knowledge and a preview of belongings. Backgrounds are starting facts, not ability locks. A local postal worker might recognize streets a visitor does not. Randomize is always available. No points-buy spreadsheet is required.

Death ends that life. Record the cause, duration, places known and commitments left open. The world retains the body, possessions, dependents and consequences. Resolve any subsequent transformation by the ordinary outbreak rules, not by a special player exception. The default is permanent death with one current timeline. Recovery checkpoints are for failed writes, not a menu of earlier lives.

A new arrival is a different person at a valid location, not an instantaneous refill of the old one. Start at the current world tick by default. Any future arrival delay must actually advance the world and be disclosed. No offline progression while the app is closed. The new character inherits neither memories, social standing, map annotations nor private possessions automatically. A paper map in a drawer can be discovered, and an occupied house might now be somebody else's home. The player may remember the address; the new character doesn't receive a marker.

**Failure walkthrough:** a character dies in the pharmacy with the only marked copy of a district map. Stop at a completed tick, record death and release control, then commit before offering a successor. On a write error, retain that terminal state for retry, never offer both a new arrival and a living copy. After a successful commit, Continue points to the pharmacy's world, not its dead character. If someone later takes the map, the pharmacy no longer contains it. If an abrupt crash predates the commit, disclose recovery to the last valid checkpoint. Do not claim permanence beyond the storage guarantee.

## A day, a season, a lifetime

**Minute to minute:** observe a room, identify a useful object, understand the cost of interacting, decide what to carry, and see the result. **Day to day:** decide where to go, what to spend and where to sleep. **Season to season:** make an uncertain future easier through knowledge, relationships and work on a place. There is no mandatory final boss or global checklist.

A morning in late summer: yesterday's milk is warm. The refrigerator went quiet overnight. You can cook what remains, give it to a neighbor or spend daylight looking for a functioning kitchen. Your pack has room for groceries or the bedding you wanted. Rain arrives before the trip home. The bedding gets wet if left exposed. A fatigue warning changes the evening plan. Tomorrow, someone has crossed out the old shop on a communal map. Each change should be explainable by an object, action or event, not a scripted sequence triggered by the player.

| Season | What it changes | A decision worth making |
|---|---|---|
| Spring | Rain, muddy routes, planting windows, longer days | Spend daylight preparing a garden or exploring beyond the bridge? |
| Summer | Heat, water demand, faster spoilage, long evenings | Carry more water or reserve space for things to bring home? |
| Autumn | Harvest, wet clothing, shorter days | Preserve food, share the surplus or move before winter? |
| Winter | Short daylight, heat loss, snow and dormant crops | Maintain a familiar house or join a better supplied community? |

### Clock and needs

Keep the existing 60 simulation steps per second at normal speed. **First playtest hypothesis:** compress the calendar to a 24-minute day at 1× (86,400 ticks), 12 days per season and 48 days per year. This is a fictional calendar, not 60× faster movement. A one-second movement still takes 60 ticks. Long activities express duration in calendar units converted to ticks; brief physical actions use ticks directly. Explicitly label both in data. Revisit these numbers against actual walking distances and interruptions before extending the map. Don't make a kitchen trip take half the morning.

Use one clock. Pause adds zero ticks. Waiting, reading and sleeping request faster advancement with a visible finish time and cancel action. Initially run more ordinary steps per frame up to a work budget; lower achieved acceleration on overload, never drop scheduled outcomes. Advance only to the earliest interruption or target. Later substitute closed-form elapsed-time calculations only for systems with proven equivalence over that interval. No silent skipping of eventful time. Sensible waking stimuli, discomfort and urgent changes interrupt sleep; routine ambient noise does not wake everyone continuously.

| State | Inputs and consequences | Feedback and player control |
|---|---|---|
| Hydration | Time, activity, heat and actual fluid consumed. Low reserve slows recovery, prolonged depletion worsens condition. | Early thirst cue, available servings and source information. Drink now, refill or carry. |
| Energy and satiety | Eating relieves immediate hunger; food supplies energy over time. Long deficits reduce sustainable effort and recovery. | Distinguish an empty stomach from exhaustion. Eat a portion without destroying the rest. |
| Fatigue | Short exertion recovers with rest; sleep debt accumulates separately. Comfort and disturbance affect sleep quality. | Show what a rest can fix and what needs sleep. Choose a wake time. |
| Exposure | Weather, shelter, exertion, clothing insulation and wetness determine comfort and temperature trend. | Show the cause and direction: “Cold · coat wet · warming indoors.” Change clothes, seek shelter or dry a garment. |
| Health | Existing physical condition remains authoritative. Extend it with illness, recovery and persistent limitations, not a second health pool. | A body panel explains current limitations, likely causes and changes since rest. |
| Morale and learning | Later: social contact, safety, grief, practice, books and teaching. Avoid a mandatory daily checklist. | Character notes explain acquired knowledge. Practice improves relevant work; no global XP level. |

For an ordinary rested human at mild temperature, prototype roughly a game day of hydration reserve and several days of energy reserve, not an arbitrary death timer. Tune against trips and meals. Early versions need only bounded hunger, thirst, consumption and clear warning states; add digestion, nutrition, hygiene and psychological detail only when they change observable decisions. Use hysteresis for warnings: dismiss a warning at a healthier value than the one that raised it. Default Quick characters start fed and hydrated. Never roll a compulsory survival chore into every short round to prove the feature exists.

### Objects, tasks and autonomy

An item's **physical location**, a person's **social claim** to it and a task's **temporary reservation** are different facts. A borrowed kettle on a table has one location, an owner who may want it back, and at most one exclusive move in progress. A location is a world position, a container compartment, a worn position, a hand or a parent attachment. No cycles or multiple parents. Contained items travel with their root. A full backpack weighs the sum of its contents and itself, not a second copy of every nested object.

Use weight, usable volume, shape, access and compartment fit. Offer **Take** with automatic reasonable placement, **Put away**, **Move**, **Split**, **Inspect** and a manual grid when it matters. Preview what cannot fit and why. Keep empty containers. Pouring transfers quantity and preserves relevant properties; opening a lunchbox doesn't create food. Repeated looting never resets a shelf. A map, letter or notebook is an object carrying actual information.

Actions come from specific capabilities and relationships rather than a giant list per object. A chair can be sat on or moved. A fridge can store food whether powered or not. A working fridge changes temperature; it doesn't magically switch spoilage off. Add ordinary verbs only when their costs and consequences exist.

1. Present a feasible action with target, estimated duration, result, cost and reason if unavailable.
2. Validate reach, actor state, tools or ingredients, destination and competing claims. Resolve simultaneous requests in stable order. A failed request leaves everything untouched.
3. Reserve only necessary resources. A task records actor, targets, progress and remaining obligations. Long work can have explicit durable milestones.
4. Commit each transfer once, revalidating the destination. Cancel releases reservations, not time already spent. Undo no committed portion and charge nothing twice after a load. Show what remains if a task is interrupted.

For example, someone moves the chair while another person is walking toward it. The second person should stop or choose another seat, not sit in midair. A half-filled jug remains half-filled if interrupted. A construction job consumes materials as stages finish and leaves visible partial work. Players and NPCs use the same validation and task machinery.

### A world that changes while you live in it

- **Weather and ecology:** seed regional weather fronts, not independent rolls per room. Derive daylight from date, rain and wind from the current system, then wetness, soil moisture and indoor conditions. Puddles evaporate, snow accumulates, plants mature and yards become overgrown. Produce and wildlife come from habitat and elapsed growth, never camera distance.
- **Food and farming:** track portions, freshness and storage conditions; account for time across temperature changes. Choose between eating, sharing, cooking, preserving or saving seed. Crops need suitable seasons and water. Growth uses scheduled transitions, not per-frame plant decisions.
- **Power and water:** model sources, links, storage, demand and working endpoints. A district can lose service while a building has a local supply. A tank has finite contents. An appliance consumes power only when operating. Begin with one source and one consumer; add distribution, local heating, plumbing and communications as the network earns its cost. Communicate failure through visible and audible effects plus inspectable status.
- **Making a home:** moving furniture, decorating, gardening and restoring a room should precede building a new settlement. A logical window, door or wall owns its material changes. Damage, repair and construction update the same physical representation, paths, sound, weather exposure and saved record. Never let a rebuilt renderer restore a removed wall. Do not require an artificial home marker to use a bed.
- **Travel:** bicycles, cars, trailers and eventually boats extend range and change cargo choices. Occupants, cargo, energy, condition and ownership are persistent. A parked vehicle is still there later unless something moved it. A vehicle crossing a boundary is one transfer with occupants and possessions, not independent spawns. Ship only after pedestrian crossings work reliably.

### Population and memory

**Zombies** are former residents and travelers, not encounter tickets. Show signs of a former life through appearance, clothes, location and possessions. Use shared bodies, movement and environmental interactions where applicable. Differences in biology and decision-making belong to the creature definition, never to a session flag. Favor grounded variations in condition and movement over leveled enemy classes. Let groups form, disperse and move through connected places. A quiet street can remain quiet. No population refills just because a player leaves or reloads. A later change must have a source such as a journey, a recorded transition or a scheduled arrival.

**Humans** are rare, autonomous and not automatically hostile. A person has identity, background, relationships, habits, an idea of home, needs, possessions, knowledge and unfinished plans. A daily routine proposes activities; urgent needs and observed changes can replace a plan. Prefer a viable current plan to constant switching. Bound retries, remember an unavailable destination and record why a person is waiting. A mailbox with fresh chalk, a new garden bed or a visitor's note can introduce a neighbor before the player meets them.

Start with simple observable exchanges: greet, ask, offer, decline, leave a parcel, return something borrowed, agree to meet. Each party must actually possess what it offers. Agreements have a subject, due time and a visible outcome. Remember witnessed events with actor, time, place, confidence and source. Distinguish what someone saw from hearsay; if a person didn't see who took the kettle, they know only that it is gone. A stranger doesn't inherit the old character's guilt or trust. Later, families and communities share tasks, resources and news through actual contact. No required online service or generative dialogue model.

**Progress lives in three places:** the character's learned skills, the player's understanding of geography and the world's physical and social changes. Only the latter two can outlive a person, and a successor still needs to obtain any actual record. A wall map shared with neighbors can be more valuable than a private diary.

### Presentation is part of the rules players learn

- **Arrival:** show the player clearly, a visible onward route and a unique landmark before asking for an action. Test at the default zoom, behind a doorway and on light grass. Give foreground occlusion a readable cutaway without revealing unseen inhabitants. Camera motion should preserve orientation. Never let the initial obstacle hide the player.
- **Interaction:** highlight one sensible verb at the focused object. Hold or right-click for alternatives, cycle overlapping targets and show the selected floor. Support keyboard and mouse throughout. Keep familiar bindings; expose remapping, high contrast, readable text at small window sizes, reduced motion and captions. Don't rely on red/green alone.
- **HUD:** everyday health stays quiet. Group actionable changes by urgency, explain causes on inspection and collapse resolved messages. If a task blocks movement, show time remaining and how to interrupt. Show objective text only when there is an objective. Inventory and map normally run in place; a clearly indicated explicit pause freezes reality in either session. Never hide a warning because a menu button was labeled Quick Play.
- **Map and journal:** reveal learned locations and dated observations, not a live omniscient census. A personal mark, a copied map and a community notice have distinct audiences. Use a journal for promises, discoveries and a few consequential events, not every simulation tick.
- **Sound:** build quiet regional beds, weather on different surfaces, interior transitions, recognizable appliances and sparse music. The refrigerator falling silent should be noticeable. Separate ambience, effects, voices and music volume. Captions describe perceptible events. Audio consumes events, never drives them; device failure must not change the world. Keep mixing allocation-free. Evaluate with human ears as well as metrics.

## The geography of a place worth remembering

Start with a fictional temperate county: an old mill town at a river crossing, a newer commercial bypass, farms, woods, a lake and a few outlying settlements. The first playable piece is a residential street with a corner shop. A small map is a complete piece of geography with readable limits, not a pile of rooms floating in grass. A large map gives those places neighbors. Visiting every house should not be necessary to understand the town.

**Plan broadly, realize locally.** The blueprint describes how places fit together; it does not allocate a physics body for every kitchen chair in the county.

1. **Land and water.** Establish relief, drainage, floodplains, soil, tree cover and passable crossings. These constrain roads and land use. A river should still join across a region seam when the east bank loads first.
2. **Reasons to settle.** Allocate farms on workable land, a mill beside water, a town at a junction. Connect homes to services and jobs. Old lanes predate the bypass. Parks, vacant lots and former industrial ground provide breathing room and landmarks.
3. **Street, block, parcel.** Give each property frontage, access, setbacks, utility connections where present, elevation and neighbors. Reserve continuous streets and paths before dividing private land. A garage faces something a car can reach. New housing and old additions should not share one construction date.
4. **Building and room.** Pick a use and occupants before the footprint. Satisfy room relationships, natural light, entrances, circulation and space for furniture and opening doors. Reserve vertical links in the plan even in a single-floor release. Later add basements, stairs, upper floors and roofs as connected levels with explicit floor selection, cutaways and unambiguous interaction targets. The camera never changes which floor an object belongs to.
5. **Furnish and inhabit.** Place activity groups rather than decorative scatter: chairs facing a table, a dish rack near a sink, stock behind a counter. Verify usable sides and paths *after* furnishing. Household means, work, age, hobbies and departures explain wear and contents. A room can be empty because someone moved out.
6. **Pass time.** Generate an ordinary day, then advance a coarse history through the outbreak to the selected date. A bakery that served as a shelter should have different supplies, signs and former residents than one that closed early. Resolve scarce goods through recorded transfers, not a second random loot pass when a door opens.
7. **Select the arrival.** A scenario requests a place, not custom geometry. Choose a valid accessible entrance with at least one legible landmark and a visible way onward. Check the actual default camera. Offer a different arrival when the selected one fails; never teleport the character after play starts to hide a bad layout.

### Reuse the seven existing themes

| Current theme | Location vocabulary | Structural variation to exercise |
|---|---|---|
| Home | Cottage, duplex, rented flat, farmhouse | Shared yard vs private garden; converted garage vs extension |
| Office | Clinic administration, civic office, converted house | Courtyard, corridor or shared studio, not just desk count |
| Market | Main street, covered hall, corner store | A square or branching arcade instead of two parallel strips |
| Warehouse | Depot, cold store, workshop | Goods yard, split levels later, different loading access and aisle orientation |
| Compound | Maintenance yard, farm complex, public works | Several separate buildings around a court vs linked wings |
| CQB | Dense interiors, lodging, small institutional rooms | Shared circulation, service spaces and room uses make each wing identifiable |
| Open | Orchard, park, field, woodland clearing | Contours, water and recognizable edges instead of a blank grid beyond the grass |

A library of places serves both entry points. Quick Play keeps its current theme and seed choices while new generators earn their place. Where practical, adapt `world/terrain` for ground queries, `world/roads` for route generation, `world/plane` and `world/settle` for parcels and `world/scatter` for vegetation. These are candidates, not dependencies already integrated. Document conversion from their ground-plane coordinates to Gunfight's horizontal XY and vertical Z in one adapter. Do not build a second terrain stack before testing the existing one.

**Validation and fallback:** check footprints, floor connectivity, street access, object reachability and clearance at actual actor size. Run the same checks across borders. Retry a failing parcel with a bounded local attempt number, then use a validated simpler layout or a vacant lot. Required scenario locations must instead produce a valid substitute or fail creation clearly before publishing the world. Never reroll an entire explored neighborhood because one parcel fails. Evaluate structural variety using circulation, adjacency and footprint differences plus human gallery inspection; different colors do not count as different plans.

**Scale is earned.** Start with one resident block. Expand to a neighborhood of roughly 20–30 buildings, then a village and countryside. Treat 1, 4, 8, 16 and eventually 32 km square as experiments in extent, not selectable promises. A small world with distinctive places is preferable to a county of repeated streets. A finite boundary should read naturally as water, a closed route or a marked world edge; don't show untextured space or imply an unloaded region is the world boundary.

## Starting point and constraints

The local pre-campaign evaluation (`evaluation-report.md`, kept with the capture archive outside Git) used `46b853108` on `origin/main`. It is a baseline, not proof that a populated town will fit. All 350 simulated runs finished with finite positions; only 139 cleared, 203 lost and eight had not resolved by 180 simulated seconds. The bot is not a proxy for human enjoyment. The same opening obstacle appeared in all three interactive starts. The 12 market layouts repeatedly used the same shopping strips. The warehouse bot workload had a 17.10 ms p99 and a 36.09 ms maximum at 1280×800. These findings motivate readable arrivals, structural variety and bounded active work, not unconditional increases in world density.

The following are concrete integration points in the current Rust code. Paths are from repository root.

| Existing fact | Design consequence |
|---|---|
| `engine/gunfight/src/world.rs` owns people, items, physics, time, doors, navigation and events. The last step stage also calls `run::judge`. | Keep one owner and the fixed step. Separate observing objectives from advancing reality. |
| `engine/gunfight/src/run/mod.rs` declares success when all rooms are clear. `map::explore` in `map/mod.rs` can generate no objectives. | An empty list must mean **no objective**, not an instant win. Verify this before offering a long session. |
| `map/mod.rs` makes one static world, hangs doors, populates it and initializes a run. `loadout/mod.rs` reads `world.run.seed`; `bots::next_room` reads mission rooms. | Move the seed to world provenance; supply a destination to the scenario controller instead of teaching every inhabitant about room order. Separate location generation, population and objective selection. |
| `engine/gunfight/src/items/mod.rs` already models `Place`, including a compartment grid, a wearer, hands and parent attachments. | Extend the existing ownership model. Do not build a survival inventory beside it. |
| `games/gunfight/src/play.rs` drives a world and shows run results; `src/kept.rs` remembers a controls card and a best time. | Add a session boundary and world browser. Keep profile preferences and records separate from world saves. |
| `games/gunfight/src/report.rs` counts inactivity; `--sim` can continue after a result. | Keep the first terminal event distinct from the last sampled condition. A long pause might be purposeful rest; never infer a movement bug from inactivity alone. |

## Runtime architecture

**Make the existing world survive longer before making it larger.** Keep the existing application, Rust simulation, renderer and audio crates. Do not extract a generic engine, rewrite arenas into an entity framework, make a separate survival player or create a distributed region simulator. A second implementation is a second set of rules to debug.

```text
Title / scenario picker  ->  creation request or committed save
                                      |
Session  =  World  +  objectives  +  retention destination
               |
      inputs and inhabitant intents
               v
     fixed step -> completed tick -> objective observation -> presentation
                         |                     |
                         +---- consistent checkpoint view -----+
```

### Authority and order

| Owner | Owns | Must not own |
|---|---|---|
| Application | Menus, profile, active session, input mapping, pause, requested acceleration | A second simulation clock or duplicate inventory |
| Session | Objective evaluator, result policy, temporary or persistent destination | Alternate mechanics or per-mode system lists |
| World | Seed and revisions, tick, people, control binding, items, physical state, environment, inhabitants' plans, schedules, geographical facts | Save paths, menu provenance or a requirement that a controlled person exists |
| Presentation | Interpolation, camera, panels, sound voices, accessibility | Durable outcomes or world mutation from drawing |
| Storage | Immutable committed generations and recovery metadata | Gameplay decisions or mutable copies running beside the live world |

Keep exactly one authoritative control binding. The world can have no controlled inhabitant between lives. Camera-derived information used by current gameplay (`Play::step` supplies a shown area) must be explicit input to the relevant tick, not an accidental function of rendering frequency. Preserve the existing fairness contract, including in headless tests. A replay that omits an input is not a determinism test.

At a tick boundary, publish prepared geography in deterministic order, deliver due scheduled facts, then consume the tick's intents. Preserve the relative order of the existing physical stages. Integrate needs and ongoing tasks against the same elapsed interval; apply each effect exactly once at a documented stage. After hearing, finalize life transitions, ownership changes, world tick and a bounded set of events. Observe completed facts for objectives, then offer one consistent save view. The UI can decide to pause at a result; it cannot decide who survived. Stop an acceleration batch at that boundary, not several frames later.

A room sequence is an explicit objective, not an implicit property of all maps. Represent “none” separately from “all complete.” Event ordering must settle simultaneous outcomes: retain the current death-before-clear precedence for the same tick. Latch one result and its timestamp. A controller acting for a scenario may request a next destination; ordinary inhabitants do not require a room objective. Temporary worlds can be objective-free, and a retained world can contain finite local objectives. Completing a local goal does not delete the world.

**Time and randomness:** use integer ticks and stable tie-breaking by due tick, event class and durable identity or sequence. Keep generation draws separate from simulation decisions and cosmetic randomness. Use independently addressed generation decisions so adding decoration in a house doesn't change the next street. Store ongoing random streams or counters. Determinism means repeatable logical outcomes for matched inputs, content, build and supported environment, not guaranteed bit-identical floating-point physics across platforms or versions.

### Durable identity and saves

Use arena handles for fast access while resident. Save durable world-scoped identities instead; never serialize an arena slot as a permanent reference. Generated identities come from a stable address such as world, lot, feature and local role. For objects created during play use a separate namespace and saved monotonic allocator. Never recycle a deleted identity. Generation order, loading order and render order cannot allocate identities differently. Distinguish a **definition** (what a bottle is) from its **instance** (this bottle, its contents and location).

One current record owns each fact. A container's list of children is an index over their placements, not a second independently editable inventory. A building remains the same building after a hole is made. A changed generated object keeps an override; a removed or relocated one leaves a removal record at its origin. Without that negative fact, revisiting an empty pantry can duplicate the bottle now in your pack.

**First implementation: one complete bounded checkpoint**, not a database of deltas. Include:

- World identity, seed, generator, schema and content revisions, configuration, current tick, calendar and outstanding schedules.
- Durable IDs and allocator, control binding or vacancy, people, condition, needs, relationships, intentions, memories, possessions, quantities and reservations.
- Stateful physical objects, transformations, velocities, modified material, doors, pending interactions, progress and any simulation state necessary to resume correctly. A pause mid-task is not permission to finish or restart it.
- Population, environmental and utility state, travel, random state, objective state and terminal events already accounted for. Keep profile settings outside the world.

Rebuild derived indices, navigation and presentation caches only where reconstruction preserves behavior. Restore identities first, then references, then derived state. Validate ownership, finite values, references, bounds and schedules before accepting input. No replay of past notifications as new events. If reconstruction of active physics cannot meet the continuation tests, persist more state rather than silently settling the scene.

**Commit protocol:** capture an immutable completed tick, write a new generation to staging, validate and durably flush data and metadata, then atomically publish the manifest naming that generation. Retain the previous valid generation until the new one is known good. Serialize publishers so an older background save cannot replace a newer death record. Bound pending bytes; coalesce routine autosaves, never drop explicit quit or death commits. Trigger periodic autosaves, completed sleep, death and explicit exit. Surface pending, failed and recovered status. Test insufficient space and interruption at every transition. Open a valid prior commit on recovery with a clear notice; never create a blank world over a damaged one. Refuse unsupported versions non-destructively. No speculative legacy compatibility layer.

Only after measurements justify it, store unchanged areas as a versioned blueprint plus changes, with complete regional records where cheaper. One committed manifest still references all regional files and global state at a single logical boundary. Compact tombstones only when the new base already incorporates them. Bound routine logs, not meaningful permanent changes. Save growth should reflect actual world change, not the number of times a player crosses a street.

### Continuous geography and streaming

A region is a planning and storage address, not a level. A chunk is a smaller unit of resident geometry. A building, road, utility or journey may span several chunks but must have one logical owner. Use integer region addresses and bounded local coordinates for active physics, with one explicit transformation to world position. Specify floor division for negative coordinates and half-open intervals `[min, max)` on each axis. An exact border has one owner. Horizontal ownership and building level are separate.

**Prove two neighboring areas with both loaded first.** Today's monolithic static matter and derived navigation are integration risks. Verify continuous contacts, door state, perception, path connectivity and material modifications across the join before allowing eviction. Shared edges use a canonical address derived from both neighboring coordinates and the regional plan. Precompute major connections before local lots. A cache miss must never create a false end of a road.

1. Determine what must remain resident from active interaction range, motion, imminent arrivals and outstanding work, not just the camera. Retain a wider exit margin than entry margin to avoid thrashing.
2. Generate or read ahead into isolated buffers. Workers return versioned proposals; only the world publishes them at a consistent tick. Reject stale jobs if the world or record changed. Completion order cannot decide geography or consume simulation randomness.
3. Resolve movement in continuous coordinates with overlap sufficient for cross-border interaction. Change membership once at the boundary after movement. Move a person and their nested inventory as one root; a nearby read-only representation cannot independently advance it.
4. Release a region only after resolving cross-border work and making its durable state recoverable. If required data is late, stop advancement explicitly rather than letting an actor fall through missing geometry. Track every such stall as a defect to investigate.

**Crossing while saving:** a thirsty traveler carries the last bottle from store A into region B. An independent write of A before departure and B after arrival creates two travelers; reversing the order loses both. A valid checkpoint contains either the complete earlier tick or the complete later one. Reload yields one person, one bottle, one owner, one regional membership and exactly one interval of thirst. Repeat for a vehicle carrying that person, a jagged border, negative coordinates, an interrupted write and a rapid turn back.

### Simulation detail by relevance

| State | Work that must continue | What can be omitted |
|---|---|---|
| Active | Full local physics, intents, actions, perception and contacts at 60 Hz | Nothing required for local outcomes |
| Approaching | Trajectories, due tasks, overlapping interactions, imminent promotion | High-cost detail with no present influence |
| Distant | Named journeys, possessions, elapsed needs, schedules, resource use and commitments | Continuous local poses and unused geometry |
| Dormant | Last resolved tick, next due change, stocks and durable overrides | Per-frame processing of inactive things |
| Unvisited | Blueprint, prior history and changes caused from outside | Full materialization of every chair or room |

Relevance is not menu provenance. A busy distant event can require promotion; a motionless object in view need not run a brain. Start with full fidelity on the bounded slice. Introduce cheaper work only for measured costs and specified outcomes. Distant travel advances along a connected route, not by teleporting a fresh person into a destination. Resolve predictable consumption and spoilage at change points, including outages and weather changes. If two claims on one item conflict, resolve in stable order or promote the locality; never grant both. Do not invent detailed results for unresolved interactions.

At promotion, advance from the last resolved tick exactly once, reconcile obligations, choose a valid position on the recorded path and restore the same identity and possessions. At demotion, transfer authority, not a second copy. Keep named individuals distinct; if population aggregation becomes necessary, conserve membership, quantities and provenance. No offscreen grant of free supplies or suspended hunger. A reduced model must match specified invariants, not reproduce every unseen footstep. Compare it against small full-fidelity reference runs before expanding its use.

## Delivery plan and acceptance

### First playable target: One Street, Twelve Days

One bounded street, six homes, a corner shop, a creek, a place to sleep, a paper map and a household that left in a hurry. Twelve days is a **playtest horizon**, not a countdown or win condition. Keep the entire street resident. Begin with no crowd or complex economy. Make it worth walking back to a familiar kitchen before adding a second town.

**First end-to-end demonstration:** start a Quick round, return to the title, create a named world, collect a bottle, move a chair, mark the map, eat, sleep, leave the application and Continue. The chair, contents, time, markings and character condition remain. Play a Quick round in between; the saved world must not change. Then lose the character, return as a new person and discover evidence of the previous life without receiving its knowledge for free. Invite a player to choose what to do next. Choosing to revisit the old house is stronger evidence of attachment than checking off a tutorial task.

### Sequence of playable increments

| Stage | Ship or demonstrate | Do not expand until… |
|---|---|---|
| 1. Session boundary | Title, immediate Quick Play, retry, return and an objective-free bounded scenario in development | Existing random runs, CLI, headless simulation and ordered results still work. No-goal play remains live. Do not present a nonfunctional save menu. |
| 2. Shared day | Hunger, thirst, real consumables, clock, daylight, rest and contextual feedback | One short round stays uncluttered; equivalent thirsty starts give the same options. Test interruption and unintended drain while paused. |
| 3. Durable street | New, Load, Continue, stable IDs, complete checkpoints, nested containers and the street | Close and reopen during a task, recover from interrupted saves, and confirm no duplication or profile bleed. |
| 4. Successive lives | Terminal commit, history, replacement arrival, household clues and persistent belongings | A new character can find a changed house without inheriting the former occupant's private facts. A quiet spring is worth playing. |
| 5. Inhabitants | Former residents, then one autonomous human with a routine, needs and a promise | Observe independent lives, resource conservation and explainable waiting across multiple days. Test crowd load before raising density. |
| 6. Connected places | Two joined areas, then a neighborhood, all initially resident | Crossing and round trips preserve identity, interactions, path continuity and shared edges independent of generation order. |
| 7. Resident working set | Background preparation, eviction, regional checkpoints and justified distant simulation | Repeated long walks plateau in memory, no boundary duplicates, saves remain recoverable and approaching lives resume coherently. |
| 8. Seasons and home | Weather, exposure, food storage, garden, local utilities, building repair and long tasks | A seasonal change alters decisions; leaving and returning doesn't reset food, growth or service failures. |
| 9. A county with a past | More settlements, roads, travel, multi-level buildings, vehicles, communities and deeper outbreak history, one feature at a time | Each addition produces a visible choice, passes shared-rule checks and justifies its runtime and content cost. |

Stages define the order of risk reduction, not a demand to implement every subsystem now. Keep Quick Play playable at each step. No multiplayer, infinite terrain, mandatory online services, general-purpose engine extraction, separate AI framework, scripted campaign or catalog of hundreds of recipes on the critical path.

### Verification contract

| Law or question | Evidence required |
|---|---|
| One set of mechanics | Run matched scenarios with temporary and persistent retention, varying only persistence. Compare meaningful outcomes in the same run, including an encounter long enough to become hungry. Exercise a retained room objective and a temporary no-goal case too. |
| Time has one owner | Compare ordinary stepping, elapsed-time shortcuts and sleep to the same tick. Interrupt midway. Pause, menus that explicitly pause, load and application downtime add nothing. |
| No lost or invented objects | Generate nested placements, partial consumption, failed moves, cancellations and simultaneous claims. Check unique parents, no cycles, fit, explicit sources and sinks, and conserved quantity for transfers. |
| Durable consequences | Compare uninterrupted and save/load continuations under equal inputs. Include active tasks, doors, environment, modified materials, inventories, random decisions, death and successor control. Test malformed references and failure before and after publication. |
| Geography is stable | Generate neighbors in opposite orders and with different worker completion orders. Verify common edges, positive and negative border ownership, accessibility after furnishing and no return of moved items. |
| Only one active authority | Cross while saving, evicting and promoting. Count every named actor and carried object once. Track resource ledgers and transition timing. Compare reduced and full histories where equivalence is promised. |
| Pauses are explainable | Compare intent, requested motion, actual displacement, waiting reason and progress. Revisit `home` 1's exterior oscillation separately from `open` 10's stationary behavior. These seeds are reproductions, not frozen expected outputs. |
| The game reads well | Have unfamiliar players identify themselves and the way onward in different starts, recognize an interior, explain a needs cue and find yesterday's belongings. Inspect gameplay images and listen at fixed volume. A nonblank frame or nonzero signal is not a verdict. |

**Performance decision rules.** Use `box2` for builds and functional runs and `desk` for comparable speed measurements. Repeat the evaluation workload (1280×800 headless, 780 frames, first 180 and last frame excluded; idle and bot, two repeats per theme) at matched resolution, build profile and seeds before and after each major step. Separate idle, populated, busy and traveling cases, recording individual frame p50/p95/p99, worst, fraction above 16.7 ms, step versus draw, active population, memory, I/O backlog and save latency. The proposed 60 FPS target is p99 under 16.7 ms on the reference desktop during normal traversal, not a claim about the present game. Check visible responsiveness separately on a real display. Investigate repeated warehouse spikes around falls with per-stage frame data before assigning cause. Do not extrapolate from the median to a safe crowd size.

Compare cold and warm crossings, a day at home, a growing crowd, long accelerated sleep, repeated travel through many unique regions and repeated returns to one street. Resident memory should settle after warm-up for equivalent active loads; disk growth should track changed facts, not visits. Measure the cost of a save during a crossing. Record the first workload that misses budget and keep the smaller supported default until the cause is understood. Preserve allocation-free audio, safe Rust and panic-free production paths. Use generated invariants, same-run comparisons and round trips, never frozen procedural outputs or screenshot locks.

### What remains open

The product commitments are one game, the four allowed session differences, short random play, persistent places, zombies as the common danger and rare living people. The street size, compressed clock, season length, supply balance, human density, arrival rules, permanent-death default and eventual world sizes are **design proposals to playtest**. Tune them using evidence: can players finish a short round without chores, live through a day without constant warnings, recognize the same place in winter and care about what the next person finds? If not, fix the smallest failing experience before enlarging the world.
