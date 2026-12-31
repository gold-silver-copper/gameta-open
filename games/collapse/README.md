# COLLAPSE

A grand strategy game about the end of the Late Bronze Age, 1250 to 1150 BC, and about what archaeologists make of it
3,200 years later. Ten palaces live on each other's bronze and bread; you run one of them. The verb is **promise**.

    cargo run --release -p collapse                      # play
    cargo run --release -p collapse -- --shots DIR       # pictures of a tour of it
    cargo run --release -p collapse -- --evidence        # many centuries played by bots, measured
    cargo run --release -p collapse -- --evidence --story 7   # one of them, told

## How it plays

- A year is a turn. The clock runs, stops by itself when something needs you, and stops when you press Space.
- Nobody has everything. Copper comes from Alashiya (Enkomi), tin down the road through Ashur, bread from Egypt and
  Babylon. You get what you lack by **tablets**: so much of this a year for so much of that, or a brotherhood sealed by a
  marriage.
- An agreed tablet is **wet**. Either side may change it, so may a palace it passes on the road, and in a bad year it is
  paid out of what is over. **Fired**, it is paid before your own bread, both sides work better for relying on it, and it
  cannot be taken back; break it and every court hears.
- Whoever finds no bread dies or leaves. Those who leave arrive at somebody's gate, and take what they are refused. There
  is no scripted invasion: every raider in the game came out of a palace that could not feed them.
- Each province is ten households with breaking points of their own. The loyalty you see is an average; whether one angry
  household brings the rest is something you learn by asking.
- Stone is finite. A monument can be pulled down for the wall.
- If your palace falls you lead its people on the road until they find a place.
- Then you **dig**. Soft clay is mud, unless the palace burned and baked it. Fired tablets and stone last, better under a
  ruin than under a living town. What the diggers write stands beside what happened.
- *Lived* and *Remembered* are multiplied. Neither alone is worth anything.

## What is real and what is invented

Real: the ten places, roughly what each traded, the droughts, earthquakes and epidemics of the period as kinds of event,
the firing of archives in burning palaces, brotherhood and marriage between royal houses, appeals for grain, letters that
beg for help against ships. Real numerals: the amounts on the tablets are written in base-60 wedges.

Invented: every number, every treaty and event of a campaign, the realms drawn on the map (land near each palace, no
border anybody recorded), the signs beside the numerals, and the archaeologists' readings. Why the palaces fell is
disputed; drought, earthquakes, war, epidemics, revolt and broken trade have all been argued, alone and together. The game
lets each of them happen and does not claim to settle it.

## How it is built

- `src/sim/` is the simulation: plain data, no window, the same on every machine. `World::step` takes every court's
  orders and ends the year. `World::seen_by` is what a court knows; the player's screen and the bots get nothing else.
- `src/sim/bots.rs` holds six styles of court, an idle and a random one, and a planner that tries ideas in futures of its
  own.
- `src/sim/rules.rs` holds every number that is a judgement. `--set rule=value` changes one for a measurement.
- `src/evidence.rs` measures whether skill, plans, promises and single decisions matter.
- `src/game.rs`, `src/game/screen.rs`, `src/clay.rs`, `src/dig.rs`: the game on the shared kit (`engine/board`).

The Earth, its relief and the fonts are the kit's; see THIRD_PARTY_NOTICES.md.
