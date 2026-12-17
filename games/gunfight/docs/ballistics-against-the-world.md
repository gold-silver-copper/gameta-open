# Ballistics against the world

The model's numbers at the muzzle, from the shipped content
(`assets/data/ballistics.ron`, `items/ammunition.ron`) and the relations in
`last-bevy:crates/core/src/model/ballistics.rs`, and the published figures they are
calibrated to. `last-bevy:crates/core/src/model/consistency.rs` checks the figures
below the table on every test run.

A round flies with drag in the air (sea-level density, each shape's drag
coefficient) and loses energy through anything it crosses to that layer's
drag (its density, the shape's drag coefficient in matter) and strength (a
constant force over the round's face, widened as the round deforms or
yaws): dE/dx = -(strength * A + density * C * A * E / m). Tissue is drag
alone. A round with less than `rounds.spent_j` (2 J) is spent.

## At the muzzle

Depth in tissue is to the spent energy; each material column is the
thickness it just passes, square on.

| round | from | m/s | J | tissue cm | drywall cm | wood cm | brick cm | concrete cm | sand cm | mild steel mm | armour steel mm | aramid mm | polyethylene mm | ceramic mm |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 9x19_fmj | vireo9 | 369 | 544 | 62 | 13.1 | 19.0 | 6.0 | 1.6 | 6.0 | 4 | 1.0 | 3.7 | 1.4 | 0.7 |
| 9x19_jhp | vireo9 | 369 | 544 | 32 | 6.1 | 8.8 | 2.8 | 0.7 | 2.8 | 2 | 1.0 | 1.7 | 0.7 | 0.3 |
| 9x19_subsonic | vireo9 | 312 | 462 | 49 | 8.2 | 11.9 | 3.8 | 0.9 | 3.8 | 2 | 1.0 | 2.1 | 0.8 | 0.4 |
| 357_fmj | magpie357 | 378 | 729 | 80 | 16.9 | 24.5 | 7.7 | 2.1 | 7.7 | 5 | 1.0 | 4.9 | 1.9 | 0.9 |
| 357_jhp | magpie357 | 378 | 729 | 40 | 7.8 | 11.3 | 3.5 | 1.0 | 3.6 | 2 | 1.0 | 2.2 | 0.9 | 0.4 |
| 556_fmj | maple_m4 | 922 | 1701 | 44 | 23.2 | 33.1 | 9.5 | 4.2 | 10.4 | 11 | 5.0 | 17.8 | 7.8 | 3.8 |
| 556_ap | maple_m4 | 922 | 1701 | 72 | 41.3 | 58.8 | 16.9 | 7.5 | 18.5 | 19 | 9.0 | 31.7 | 13.9 | 6.7 |
| 762x39_fmj | kestrel_ak | 715 | 2020 | 59 | 26.3 | 37.6 | 11.0 | 4.5 | 11.8 | 11 | 4.0 | 15.9 | 6.6 | 3.2 |
| 762x39_hp | kestrel_ak | 715 | 2020 | 31 | 12.6 | 18.1 | 5.3 | 2.1 | 5.7 | 5 | 2.0 | 7.6 | 3.2 | 1.5 |
| 762x51_fmj | heron_dmr | 849 | 3424 | 61 | 27.8 | 39.6 | 11.4 | 5.0 | 12.4 | 13 | 5.0 | 19.7 | 8.5 | 4.1 |
| 762x51_ap | heron_dmr | 849 | 3424 | 100 | 49.4 | 70.4 | 20.3 | 8.8 | 22.1 | 22 | 10.0 | 35.1 | 15.1 | 7.3 |
| 12ga_buck | grouse_pump | 390 | 266 | 36 | 6.9 | 10.0 | 3.2 | 0.8 | 3.2 | 2 | 1.0 | 1.8 | 0.7 | 0.3 |
| 12ga_slug | grouse_pump | 460 | 2996 | 37 | 8.0 | 11.5 | 3.5 | 1.0 | 3.6 | 2 | 1.0 | 2.6 | 1.0 | 0.5 |

Buckshot is per pellet (nine to a shell). The inserts are 10 mm aramid
(and 14 mm for the soft insert), 12 mm polyethylene, 6 mm armour steel and
8 mm ceramic.

## The published figures

- **Muzzle velocities** (Wikipedia's cartridge pages, from the makers' and
  NATO's data): 9x19 124 gr about 355 m/s from a 4 in barrel; .357 Magnum
  158 gr 378 m/s from 4 in; 5.56x45 M855 948 m/s from 20 in; 7.62x39 PS
  715 to 730 m/s; 7.62x51 M80 853 m/s; a 1 oz 12 gauge slug about
  475 m/s; 00 buckshot, nine 8.4 mm pellets, about 400 m/s.
- **Gelatin** (10 %, the FBI's protocol, 12 to 18 in wanted of a service
  round): 9 mm ball 24 to 28 in, hollow points 12 to 18 in, 00 buckshot
  14 to 18 in, a slug 12 to 18 in; 5.56 M855 38 to 51 cm (Wikipedia,
  5.56x45mm NATO); 7.62x39 yaws only after 26 cm (Wikipedia, 7.62x39mm).
- **Walls** (US Army FM 3-06.11, chapter 7): a 7.62 mm ball round at 25 m
  goes 13 in into pine, 5 in into dry loose sand, 8 in into cinder block
  and 2 in into concrete; under 50 m, a 5.56 round is stopped by one
  thickness of sandbags, 2 in of concrete and a brick veneer, and passes a
  3/8 in mild steel door. The Swedish m/39B 9 mm (600 J) goes through 7 cm
  of brick and 25 cm of wood (Wikipedia, 9x19mm Parabellum).
- **Steel**: M855 through 3 mm of steel at 600 m; M995 armour-piercing
  through 12 mm of armour steel at 100 m (Wikipedia, 5.56x45mm NATO).
- **Armour** (NIJ levels as sold): soft aramid (IIIA) stops pistol rounds
  and buckshot, not rifle rounds; polyethylene and 1/4 in armour steel
  (III) stop rifle ball, not armour-piercing rounds; ceramic (IV) stops
  armour-piercing rounds.
