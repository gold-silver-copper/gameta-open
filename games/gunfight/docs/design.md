# What the player does

The one page every PR answers to. If a change does not make this game
better to play, or keep the way to the long-term game open, it waits.

## The game now: a room-clearing run

You fight through a short run of **3 to 5 small rooms**, one after the
other, with the kit you started with and whatever you take from the dead.
It grows out of "Clear the pen", the one fight the game has today, and is
played in the full `app`.

**The gunfight** (`gunfight`) is the same fight on a map of its own, made
from a seed each start: a row of sites east of the start, each of a theme
(open fields, a kill house, an office, a home, a warehouse, a walled
compound, a market street: `assets/data/gunfight.ron`'s `map.themes`, or
one forced with `--theme NAME`), each site and its people a room, nearest
first; every person's loadout drawn from the item data by id. The seed is
on the HUD; the end of a fight offers it again or a new one.

- **An attempt takes about 2 minutes:** 20 to 40 seconds a room, plus the
  walk to the next door. A 20-minute session is about 10 attempts.
- **A room** is a place in the world with a door, a few armed people (at
  most 8 to a room, counting you) and one thing about its matter that
  decides how it plays: a drywall room where rounds go through walls, a
  heavy door to breach, a long hall where range matters. Its people are
  awake from the start.
- **You clear a room** when every armed hostile in it is dead, or down and
  unable to get up (the rule Clear the pen already uses). The next door
  then opens.
- **You win** when the last room is clear. The time is your run time.
- **You lose** when you die. There is no retry of one room: the attempt
  ends, and the next one starts from room 1.
- **Within an attempt everything carries,** because it is the same body
  and the same items, not a copy: rounds spent, magazines half empty, a
  plate cracked, a wound still bleeding, the gun you picked up in room 2.
  Patching yourself between rooms with the dressing and tourniquet you
  carry is part of the game.
- **Sides are told by what they wear:** an armband round an upper arm
  (`assets/data/items/armbands.ron`), one colour a side by the seed; some
  hostiles wear none. It is an item like any worn thing: taken off, put
  on, looted off a body (the inventory's worn names take a drop to put it
  on). Bots still know their own: a stolen band fools nobody.
- **Between attempts nothing carries** but your best times, per room and
  per run. Each attempt starts with the same starter kit.
- **Difficulty** comes from the room's layout and how many people are in
  it, never from bots aiming better than their bodies and guns allow.
- **The opening is fair:** you start behind cover, and no one is already
  aiming at the door you come through. Dying before your first shot
  should happen in fewer than 1 attempt in 10.

## The starter kit

A kit is a list of ids into the one item data (`assets/data/items/`),
written as an entry in `assets/data/kits.ron`. The kit names items; it
never repeats their numbers. The run's kit is today's `kit.operator`
(the one `facility.ron` gives the player as `operator_kit`) with light
armour added:

| where | ids |
|---|---|
| primary | `weapon.maple_m4` with `attach.standard_barrel_556`, `attach.bcg_556`, `attach.handguard_556_rail`; fed by `mag.maple_30` loaded with `ammo.556_fmj` |
| holster | `weapon.vireo9`, fed by `mag.vireo_15` loaded with `ammo.9x19_fmj` |
| spare feed | 2 × `mag.maple_30` (`ammo.556_fmj`), 1 × `mag.vireo_15` (`ammo.9x19_fmj`), 30 × `ammo.556_fmj` loose in the pack |
| armour (new) | `carrier.light` with `insert.polymer_c2` front and back; `helmet.light` |
| medical | `med.bandage` (key 4), `med.tourniquet` (key 5) |
| carrying | `rig.light`, `pack.small` |
| clothing | as `kit.operator` today (`clothing.*`, drawn from its `OneOf` lists) |

Later (feature 5) you choose before a run, still from ids: a primary out
of `weapon.maple_m4`, `weapon.grouse_pump`, `weapon.skylark9` and
`weapon.heron_dmr`, and armour out of `carrier.light` + `insert.polymer_c2`
or `carrier.heavy` + `insert.ceramic_c3`. Everything else stays in the data,
not offered.

## The next 5 features, in order

1. **A fair opening in the pen.** The guards stop facing the gate, you
   start behind the pen's wall, and bots take a human's half second or so
   to react (`notice_s` in `minds.ron`, now 0.25 s). Layout and data
   first; bot code only if play still says unfair.
2. **The run.** `Mode::ClearPen` becomes a run: a list of rooms in the
   facility data, each with its door and its people, woken when you enter.
   The player's body and kit go on from room to room. The HUD shows the
   room number and the run time; the title keeps best times per room and
   per run. The starter kit above becomes the run's kit.
3. **Three rooms, then five.** Built from pieces that exist: the drywall
   room, the heavy door, the long hall; then two more. The bot mix varies
   by room.
4. **Knowing what happened.** A controls card (move, aim, fire, reload,
   lean, use; the rest under "advanced"), and after a death a short
   summary of the room: who shot you, with what, from where.
5. **Choosing your kit.** Before a run, pick a primary and an armour
   level from the lists above.

Each is one PR, something a player can see, and the owner plays it when
they want.

## Where it is going

The long-term game is an **open-world military survival game**: a large
place to cross, people to fight or avoid, and what you carry is what keeps
you alive. Its heart is **guns built from parts** (barrels, bolts,
handguards, stocks, sights, muzzles, each on a socket a gun offers) and
**many kinds of gun**, every one behaving as its parts and its rounds
make it. The run is the first, small piece of that game, not a separate
game.

The rules that keep the way there open:

- **One source of truth for every item.** Each item, weapon or part is
  one entry in `assets/data/items/`, found by its id. Kits, bot types,
  loot, rooms and any future shop or crafting refer to it by id. No item's
  numbers are written anywhere else, in data or code.
- **Content is data, not code.** A new gun, part, round, room or bot type
  is a data entry, checked when it loads. Code adds a new kind of thing
  (a new action, a new socket rule), never one particular thing.
- **A gun is its parts.** What a gun does (its spread, its weight, how it
  handles) comes from the parts on its sockets and the round it fires,
  so modification needs no special cases.
- **Nothing only the run can use.** Rooms are places in a world; the kit
  is the player's real items; the rules for wounds, armour and rounds are
  the same in every mode. Run-only item types or run-only numbers are not
  allowed.
- **The matter decides.** What a wall stops, what a plate holds and what
  a wound does come from the materials (`docs/direction.md`), so new
  places and new guns work without new rules.
- **Nothing on screen the person could not see or feel.** The screen
  never shakes, freezes on a kill, reddens at its edges or points where a
  hit came from (owner, 2026-11-08). A hit taken shows on your body (the
  flinch, blood, the HUD's health figure) and is heard.
