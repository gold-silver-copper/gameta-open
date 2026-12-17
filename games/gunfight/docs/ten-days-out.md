# Ten days out

The default game. One survivor, ten maps, one life, one sitting, and a different road every time. Each day is drawn from a pool of scenarios that is that day's alone; day 10 is the way out the journey has been for since its first card (a boat, a train, a convoy or a plane). Die and the journey is over; `R` on the death page puts you back at its first day at once.

## Play

`cargo run --locked --release -p gunfight` opens day 1 of a new journey. `--seed N` plays journey N again: the same scenarios, grounds, people and way out. The title (kept worlds, quick play, settings) is `M` from a day card, the pause page, the death page or the end card, or `--world` at launch. Where a day begins in a room (most openings do), everyone on the map walks to it six seconds in. `--theme NAME` and `--room N` still start a quick fight. `--column` begins on the emptier road (below). `--day N` practises that one day alone with the day-one kit: nobody follows you into it and no pass is counted; its head says PRACTICE, ONE DAY, it ends with the day, and R or N begin the same day again; and `--map FILE --day N [--storey K]` writes that ground from above as a PNG.

Each day opens on a card: the day, the place, what is asked, what yesterday changed, how you stand (and what the night took). It may say one thing back about your own journey and one about the state you are in, each only if it was counted (the cold box and the days it leaves you, where the pass is, a day crossed without putting anyone down, the tally at half way and before the last day, the hit points you woke on if under 40, an empty gun or truly empty hands). Its two round counts are different things and say so: "loaded in hand" is what the gun in your hands holds now; "rounds carried in all" is every round anywhere on you, in any gun, magazine or heap, whether or not the gun in your hands can be fed with it. Beside it, where there is room, a picture read from the journey: the way (ten days, each marked by its country, a red mark under a past day for each left standing there) and today's ground as it is laid, each site cut as its kind (a house on its lot, an office's windows, a block's partitions, stalls, hedged fields, a shed's roof, a compound's wall, a goods yard's roads, a bridge's deck), with where you arrive, the way on, the broad search area for a recovery, and how many are coming after you; a building is drawn in section, up or down as it is gone through. The order names the side the ground is left by: the next day is come to from there. `Enter` goes. `F1` shows the journey's own keys, as bound. `H` appears when you are hurt and a medkit has packing left.

| | |
|---|---|
| Move, run, creep | W A S D, Shift, Ctrl |
| Aim, fire, reload, chamber | mouse, left button, R, X |
| Take what is under your hand, use a way out or stairs | F |
| Kit and search (cupboards, bodies, packs, what you wear) | Tab. Right-click to take, or drag between grids. A sling named "held" is the place of the gun in your hands: it looks empty and is kept for it. |
| Dress a wound | hold the quick-slot key (4 to 0) of a dressing |
| Pause | Esc |

The top-left line is the order. Only a way out or stairs get a bearing. The top-right line is the day, the storey and the journey's clock. On the ground: `WAY OUT`, `UP`, `DOWN`. No map dots or bearings for people or supplies. Look for a thin red edge on the named person, only where you see them. Recovery briefings and exported `--map` pictures mark a whole site or storey in gold, not a point. Look there for a gold hard case with pale straps.

Bring the cursor close to your character to draw a short weapon in or let a long one rest across the body. Move it away to extend the pose again. Clicking uses the current pointer, not the previous resting animation. The cursor follows the perspective of the figure on screen rather than treating every pixel as floor. It doesn't follow a moving character after a click or cancel spread.

## Two roads

The first briefing offers a choice, once, with `C`: **Ten days out** as it is, or **After the Column**. After the Column is the same journey — the same seed gives the same places, grounds, objectives and order, the same kit, damage, opponents and permadeath — on a road most of the garrison has already left. One rule and no other: every count of people the journey puts on a ground is halved, rounded up (each site's own number, a map's most, those who come after you, the block's answer, what a pass takes off the last picket), and no ground has fewer than two. It is named on every card, in play (`COLUMN` beside the day), on the death page and at the end, and `R` plays the same road again. The road cannot be changed once the first step is taken; the title always begins the journey as it is. Nothing else is easier: no gear, no help, no skipped day.

## Rules

Four objectives, nothing else: **clear** the map, **eliminate** a named person, **recover** an item, **reach** a place. The way out opens the moment the objective is met. The transit pass is paper: with no room in the kit and no free hand it goes inside your jacket (it cannot then be put down). What day 3 asks for is a thing with a size and needs a cell of room or a free hand; the prompt says so and names the kit key. One press of F leaves, whoever is still standing. The prompt says how many. If something lies under your hand there, F takes that first.

### The road

`campaign/scenarios.rs` is the whole of it: ten pools, an entry a scenario (place, the ground it stands on, what it may ask, the line said before it). Adding a scenario is adding an entry.

| Day | Pool | What it is |
|---|---|---|
| 1 | 8 | Where you are when it starts: the house on Alder Row, a shelter, police cells, a hospital ward, a night shift, a stopped bus, a bakery, a farmhouse |
| 2 | 8 | Out of the district: the Ferrier blocks, a bridge, a checkpoint, arcades, sidings, ruins, a precinct, a canal |
| 3 | 9 | What the road cannot be walked without: insulin, antibiotics, a water filter or a radio, from Carver Block or eight other places |
| 4, 5 | 7, 7 | The city, then its edge |
| 6, 7 | 7, 7 | Open country, then the far country |
| 8 | 7 | Into the works |
| 9 | 13 | The last of the works, on the road to this journey's own way out (five or so can be drawn) |
| 10 | 9 | The way out: three for the boat, two each for the train, the convoy and the plane. Tannery reach is one of the boat's |

The way out is drawn first, then the way the journey heads, then the days, by these laws: every journey has a map to clear, a person to eliminate, a thing to recover and a place to reach; from day 4 to 9 no job comes twice running; at most one transit pass and two buildings of storeys; never the same ground two days running. The search tries every scenario before it gives a road up, so no seed is without one.

A ground's sites each draw one of a few kinds, and stand in a row, round a corner, or side by side; the whole is mirrored or not and turned to the way the journey is heading. A ground that turns is left by that side and the next day is come to from it. A journey may go across its bearing and never back along it.

How many hold a ground and how well they are armed follow the day alone, whatever was drawn: 4 on day 1, 13 at the end (`campaign::strength`). In a building the number is a storey's.

- **A building** (seven of them, two or three storeys, up or down). Carver Block is the first: a closed brick block, a corridor of flats on each of two storeys and the clinic the block made of its top one. A stairwell at each end. Nobody is posted in the corridor: they hold the rooms and come out to noise, and what was dragged into the corridor is cover for whoever reaches it first. No furniture stands in a doorway: every way through a wall keeps its own width and a threshold either side clear, with a body's room to spare. What is wanted is at the far end of the last storey. The stairs alternate ends, so you cross every storey going in and again coming out, and each storey is exactly as you left it: the dead, the holes, the open doors, whoever you slipped past. The building answers once, at the street door, when what was wanted first reaches the street's own storey: half of those still standing in it (rounded up) plus whoever was still coming after you from the day before, three at most. In a building nobody catches up on their own: they are part of this one answer. While you carry it inside the top line says how many will be at the street door, by the same rule; everyone you put down on the way lowers it.
- **The transit pass.** Still with you on day 10, it takes up to four off those who hold it (two on the emptier road).

What carries over is everything: hit points, wounds, every item with its rounds and its wear. Nothing is refilled between days.

- **The night.** A wound left open closes by morning and costs 4 hp (never your last). Dress it before you leave and it costs nothing. The way out says what the night will take before you press F, and the next card says what it took.
- **Rest.** `H` on a day card spends 40% of a medkit's packing for 30 hp, never above a whole body's. The same packing stops bleeding in a fight, so it is one or the other.
- **Pursuit.** Leave people standing and a third of them (three at most) come after you. They catch up forty seconds into the next day, once you are thirty metres from where it began. Leave nobody and nobody follows.
- **The hour.** Each day is shown under its own light, named on its card: dawn on day 1, a grey noon or late afternoon in the city, a clear morning or autumn haze in the country, overcast cold or a low sun among the works, dusk at the end; in a building its own low light on the way and a cold white one on the last storey. It is how the day looks only: nobody sees farther or worse by it, and rain or snow fall as the world's weather has them (never indoors).
- **The wheel.** Zooming in is for looking. Hostiles fire at whatever the opening view would show, however far in you turn it.
- **Kit.** You start with a sidearm or a shotgun and ordinary clothes. Loose kit lies on each map in strapped field bags or red first-aid pouches: something to wear or carry, something medical. Later days leave heavier armour and bigger packs. Weight slows you (the sim's own rule). Everything a body carried can be taken from it.
- **Search.** Stand beside a slatted crate, locker, wardrobe or medical cabinet and open `Tab`. Its shelves appear above the floor in the right pane. A wardrobe holds clothes and bags, a locker work gear, a crate supplies, a cabinet dressings. Contents are picked from the journey seed when a storey is made. Put something back, leave it, return by the stairs: the same inventory is still there. Walls and closed doors block reach.

There are no errands, no shops, no hunger (nor thirst nor sleep: their keys do nothing here), no experience and nothing to tidy up after the objective is met.

## For scripts and tests

`gunfight --seed N --script 960x540` plays from commands on stdin. `status` answers one read-only line: `days seed= day= floor= goal= title= place= order= out= leaves= card= met= left= clock= end= page= hp= open= rests= rounds= at= held= ready= gun= mag= busy= lead= way= way_px= door=`. `title`, `place`, `order`, `out` (the way out) and `leaves` (the side the ground is left by) are the card's own words, spaces as underscores. Add `--blind` to run the same commands and steps with no picture and no GPU (`shot` then answers an error). `lead` is a door or `none`, `way` the next corner of the walkable route to that door. Neither shows a person or an item. Asking changes nothing.

The rules live in `engine/gunfight/src/campaign/` (`journey`, `stage::build`, `Stage::met`, `stage::arrive`, `stage::night`, `stage::rest`, `stage::respond`), with their laws as tests beside them: every scenario and ask is on some road and can be finished on foot from where it begins, a ground turned any of eight ways is solid where it is drawn, each day is come to from where the last was left, each objective opens the way by its own event, a building keeps each storey and never doubles the kit, rest and night trade and never give. `cargo run -p gunfight-sim --example roads -- [FIRST] [COUNT]` prints the roads of many seeds. The screen's part is `games/gunfight/src/play/days.rs`.

A journey is not saved: it is one sitting. The kept worlds of the outbreak game are untouched, but two new items and a kit change the content revision, so a world saved by an earlier build is refused rather than misread.
