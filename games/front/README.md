# FRONT: a war you draw

Grand strategy with no provinces and no units. An army is a density that lies on real ground, supply is a flow through
real passes, and the front is the line where two powers balance. You command by drawing.

```sh
cargo run --release -p front            # the game; --seed N for another war
```

It needs no network and downloads nothing. `GAMETA_MUTE=1` silences it.

## How to play

1. Choose one of four powers and go to war. A short lesson explains each thing by having you do it.
2. **Arrow (2)**: one stroke is an offensive. Where it begins is where the troops come from, where it crosses the front
   is where they break in, where it ends is how far they go. The card says what it wants, what its tail can give, and
   what is believed to face it. `[` and `]` change its width. Enter orders it.
3. The staff can run three offensives. Whatever an arrow gathers is missing where it was taken.
4. **Hold (3)** draws a line that digs in and stays; **Give up (4)** sweeps ground whose troops go elsewhere.
5. **Supply (6)** shows how fed your troops are and the ways that feed them. An advance outruns its bread.
6. **Staff** page: pay an officer staff-hours to run the real simulation forward from your own reports. Each is wrong in
   a known way, and his record is kept.
7. **Home** page: what the factories make. They need about 45 days to come half way round.
8. **Powers** page: draw the border you would sign. What the stroke cuts off changes hands.
9. Space stops time, `+` and `-` change its pace, the wheel zooms, WASD or the right button moves the map.
10. The war ends when all have signed, or on 26 December 1938. The highest standing wins: land yours by treaty counts
    whole, land merely occupied half, and a worn-out country loses. The ending plays the war back as a film.

## What is real and what is invented

Real: coast, heights and great rivers (Natural Earth; Mapzen terrain tiles, credited in `THIRD_PARTY_NOTICES.md`), and
where the cities are. Invented: the four powers and four neutral blocs, their borders, armies, industry, railways (laid
by least effort between neighbouring cities), officers, and every number in `src/sim/rules.rs`. No historical regime
is played or meant.

## How the war works (`src/sim/`)

- `land.rs`: Europe as about 8,900 cells of some 25 km with six neighbours each. The player never sees them.
- `staff.rs`: what the army does unasked. The staff spreads it against the threats it sees (`answer`), so the enemy
  reacts to an arrow he notices, and an arrow drawn and halted is a feint.
- `fight.rs`: strength against strength on every edge an arrow points across. Losses follow the square law, crowding
  adds half, trenches, hills, rivers, winter and mud add to defence. An attack tires and burns shells.
- `supply.rs`: a tree of least-effort ways from the cities at home, each way with a capacity. What arrives at an army
  is limited by the narrowest place behind it. A body cut off from home eats what it carries, then surrenders; one with
  a choked way out walks home instead.
- `intel.rs`: what a power believes of the others: old behind their front, wrong by a share. Player, rivals and staff
  officers read only this.
- `peace.rs`: treaties as borders, how a power weighs one, and fear: whoever grows too fast is attacked by all.
- `bots.rs`: rivals with ways of war of their own, giving the same orders under the same limits.

## Evidence

```sh
front --evidence [--from 1000] [--seeds 24] [--only e1,e2,e3,e4,e6] [--rule name=value]
front --story 1        # one war told as news, with maps in letters
```

EVIDENCE
