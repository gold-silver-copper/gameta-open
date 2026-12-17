# Gunfight — architecture contract

**Status:** Proposed migration for [world-design.md](world-design.md). Based on read-only inspection of the current Rust implementation. The contracts and acceptance tests below are proposed, not verified implementation results.

**Decision:** Keep one simulation, one fixed step and one application. First make an objective-free world playable. Then make that complete, bounded world recoverable across application restarts. Earn larger geography through measurements, not architectural preparation.

## 1. Make a run without objectives work

**Verified:** `engine/gunfight/src/map/mod.rs` already provides `map::explore`, which creates a populated player character without other occupants or room objectives. `run::judge` declares victory when every room is clear. That condition is true for an empty list. `run::line` can consequently describe room 1 of 0.

First patch:

- Require nonempty rooms before awarding victory.
- Preserve death evaluation even without objectives.
- Suppress the objective line in `games/gunfight/src/hud.rs` when there is no objective.
- Exercise `map::explore` through a development start option using the existing `Play` loop.
- Reject `--room` for an objective-free start.

Then make absence explicit:

```rust
enum Objective {
    None,
    Rooms(RoomRun),
}
```

`RoomRun` must contain at least one planned room. An intentionally empty scenario uses `None`; a requested room scenario that cannot produce a room fails creation rather than silently changing scenarios.

**Gate:** An explored world remains playable after thousands of steps without a victory, result page or best-time update. Existing ordered runs still finish, including death taking precedence over simultaneous completion.

## 2. Establish the smallest useful session boundary

Introduce an application-owned session, initially wrapping the existing world and run implementation.

```rust
struct Session {
    world: World,
    objective: Objective,
    retention: Retention,
}

enum Retention {
    Temporary,
    Persistent(WorldId),
}
```

Do not maintain two copies of objective state during migration.

| Owner | Responsibility |
|---|---|
| `gunfight-sim::World` | Physical and geographical facts, people, items, control binding, time, randomness and ongoing work |
| `gunfight-sim::run` | Objective planning, observation, progress and first result |
| Application `Session` | Combine world and objective; select retention and result handling |
| Application `Play` | Input, camera, inventory interface, pages and presentation |
| Application storage | World discovery, publication, validation and recovery |

Migration order:

1. Move `world.run.seed` to world provenance. Update map construction, loadout and seed displays together.
2. Split `map::generate`'s `occupied` decision into population and objective requests. Retain existing public constructors until their callers migrate, then remove obsolete paths.
3. Make `run::plan` return objective state instead of installing it into `World`.
4. Pass scenario destinations explicitly to the scenario controller. `bots::next_room` currently reads `world.run.rooms`; ordinary inhabitants must not require that field.
5. Move judgment outside `World::step`. Update `Play`, `--sim`, HUD, reporting and tests together.

Keep `World::player: Option<PersonId>` as the sole control binding. Vacancy is already representable. Do not add a separate persistent-player entity.

## 3. Completed-tick contract

**Verified:** `World::step` clears events, runs ten ordered stages, calls `run::judge` during `Hearing`, then increments `steps`.

Preserve the physical stage order and 60 Hz clock. Define one session advancement operation:

```text
Apply tick inputs and due facts
Advance World once
Finalize life transitions and completed tick
Observe objective and latch first result
Expose events and a checkpoint boundary
```

Capture the controlled person's identity before advancement so death can be observed even when control is released. Record the terminal life facts before discarding that binding.

Use `World::steps` as the completed-tick count. Existing judgment timestamps use the pre-increment value; preserve their observable timing during extraction through an explicit step index rather than accidentally adding a tick to every result.

`Play::running` currently checks only `shown`; the result page is calculated separately. Make advancement permission explicit. Preserve Quick Play's intentional result beat, then freeze its result page. Persistent death stops immediately at the completed tick, before any presentation delay.

Waiting and sleep request additional ordinary steps within a frame budget. Stop on the first interruption, target or terminal transition. Pause, saving and application downtime advance zero ticks.

## 4. Persist a complete small world

**Decision:** Save the entire resident world at a completed tick. Do not initially regenerate from a seed, replay an input history, stream regions or maintain an incremental mutation database.

Create a simulation-owned `checkpoint` module with explicit versioned records and fallible conversion:

```rust
fn capture(world: &World, objective: &Objective)
    -> Result<CheckpointV1, SaveError>;

fn restore(content: Arc<Content>, saved: CheckpointV1)
    -> Result<(World, Objective), LoadError>;
```

These are proposed interfaces, not existing APIs. Application storage owns filesystem operations; simulation code owns the meaning of saved fields.

### Record coverage

| Record | Required contents |
|---|---|
| Header | World ID, schema, generator and content revisions, seed, configuration, generation and completed tick |
| Identity | Durable IDs, allocation counters, control binding or vacancy |
| Geography | Complete current static matter, material definitions or validated references, modifications, doors and logical locations |
| People | Condition, pose, movement, current intent, knowledge, needs and life history |
| Items | Definition keys, instance state, quantities, wear, placement and physical-body relationships |
| Active work | Hands, queued actions, task progress, committed milestones, reservations and outstanding obligations |
| Simulation | Dynamic bodies, motion, constraints, sleeping/contact state where consequential, pending physical processes, accumulated material state, ordered minds and random state |
| Scenario | Objective progress, timestamps, terminal facts and already-accounted transitions |
| Future systems | Calendar origin, schedules, environment, utilities, journeys and relationships as introduced |

Every new authoritative field requires an explicit save decision in the same change that introduces it.

Do not serialize `Arc<Content>`, presentation objects, profiling timings, filesystem paths or the current notification buffer. Restore outstanding consequences, not previously displayed notifications.

### Identity and reconstruction

**Verified:** `ids.rs` uses generational arena handles. `DefId` is a content-table position. Neither is a suitable permanent external identity.

- Assign world-scoped durable IDs to people, items and persistent physical objects. Save a monotonic allocator for runtime creation; never reuse deleted identities.
- Resolve definitions through stable content keys and validate content compatibility.
- Keep `items::Place` authoritative. A bag's contents remain derived from item placements.
- Preserve consequential iteration order, including `Bots::minds`, whose order determines scheduling.

Restore in passes: allocate records, build durable-to-resident mappings, resolve references, reconstruct physics, rebuild derived indices, validate, then publish the session.

Reject duplicate identities, dangling references, containment cycles, impossible placements, invalid counters, nonfinite values, unreasonable collection sizes and incompatible revisions.

**Major implementation risk:** `World` owns `voxphys::Physics` directly. A complete physical export/import capability has not been established by this inspection. Prototype that round trip before promising persistent play. Add narrowly scoped engine-owned checkpoint access where needed rather than duplicating engine internals in the application.

`World::changes` is a bounded invalidation log, not a durable history of geography. Save actual current matter. Rebuild navigation and caches only after continuation tests establish that reconstruction preserves behavior. Never advance extra settling ticks during load.

### Encoding

`gunfight-sim` already depends on `serde` and `ron`. Start with explicit serializable records using those dependencies. Use plain arrays for vector fields where convenient.

Measure physical payload size and encoding latency early. If textual voxel data dominates, use a versioned, length-bounded binary payload for dense arrays alongside readable metadata. Do not introduce a database, compression library or general serialization framework without measured need.

## 5. Recoverable commits

Keep world storage separate from `kept.txt`, whose current best-effort error handling is appropriate for preferences, not authoritative worlds.

```text
gunfight/
  kept.txt
  worlds/<world-id>/
    generation-41/
    generation-42/
    current
```

Names and seeds are metadata, never directory identities.

Initially use a single synchronous publisher while advancement is stopped:

1. Capture one immutable completed tick.
2. Write a fresh staging generation with lengths and integrity metadata.
3. Validate its contents, flush files and durably publish the generation.
4. Atomically replace the current manifest using a same-filesystem operation.
5. Flush containing directory metadata where supported. Retain the previous valid generation.

Verify replacement and durability semantics on supported platforms. Atomic visibility alone does not establish power-loss durability.

Ignore unfinished staging data. If the current committed generation is damaged, recover a valid previous commit with an explicit notice. Refuse unsupported versions without modifying them. Never substitute a fresh world.

Commit before first control, periodically, after completed sleep, on explicit exit, on death and before successor control. A write failure retains the paused in-memory state for retry. Death cannot offer a successor until its vacant-world commit succeeds.

Only introduce asynchronous saving if measured stalls justify it. Serialize publishers, bound pending memory and prevent an older generation from superseding a terminal commit.

## 6. Application state

Replace `windowed::Game`'s unconditional `Play` ownership with explicit application states:

```rust
enum Screen {
    Title,
    Create,
    Browse,
    Playing(Play),
    Arrival(Session),
}
```

Keep pause and save-failure presentation within the active session. Route exit requests through the same retention decision as Save and return, including window-close handling where supported.

- Interactive launch opens Title; explicit development, scripted and headless launches retain direct starts.
- Quick retry constructs a fresh session from its setup. Reroll retains appropriate customization.
- Continue identifies the last persistent world, never the last temporary session. A vacant world opens Arrival.
- Switching sessions clears held and queued input, inventory gestures, camera state, audio voices and world-derived renderer caches.
- Scripted and headless operation use isolated or explicitly supplied storage, never the normal profile.

The successor receives a fresh identity and personal knowledge at the existing world tick. Previous possessions and physical consequences remain where the simulation left them.

## 7. Replay and parity

**Replay is a diagnostic, not a save format.** A seed describes creation, not subsequent history. `Play::step` supplies camera-derived `bots.shown`; `--sim` otherwise uses a different fallback. Matching seeds and raw key presses alone cannot prove equivalent execution.

For diagnostic replay, capture resolved per-tick intents, shown area, controller changes and other externally supplied simulation inputs. Match initial state, content, build and supported environment. Do not promise cross-platform floating-point identity.

Retention may affect storage only. The permitted gameplay differences are initial conditions, extent, objectives and retention. Exercise temporary and persistent sessions with identical facts, including both objective configurations.

Use the existing task and placement machinery for consumables. Add shared thirst and hunger, finite portions, warning hysteresis and calendar progression before introducing wider geography.

## 8. Acceptance gates

| Gate | Required evidence |
|---|---|
| Objective extraction | Empty scenario remains live; ordered results and first-result timestamps survive; CLI and headless paths still work |
| Shared rules | Matched temporary and persistent starts produce equivalent choices, quantities, condition and warnings, including a ten-second near-thirst case |
| Time | Ordinary stepping and accelerated rest agree at equal ticks; interruption stops correctly; pause and reload add nothing |
| Checkpoint | Compare uninterrupted and restored continuations under matched inputs, including moving bodies, changed matter, doors, nested inventory and interrupted tasks |
| Recovery | Inject interruption and insufficient space at each publication boundary; recover one coherent generation or report failure |
| Successive lives | Death commits once; repeated loads never duplicate a person or possession; successor does not inherit private knowledge |
| Application | Quick → New World → save → Quick → Continue preserves world identity and state without profile or input leakage |

Use generated invariants and same-run comparisons, not frozen procedural outputs. Keep `report.rs`'s first terminal outcome separate from final sampled condition; inactivity alone is not proof of a simulation defect.

Measure checkpoint bytes, capture time, commit latency, restore time, peak memory and frame-time tails on the bounded street. Demonstrate two adjacent areas fully resident before considering eviction or regional persistence.

**Release boundary:** One complete street that survives interrupted writes and successive lives is more valuable than a larger world that can only be reconstructed approximately. No streaming or reduced simulation until that contract holds.
