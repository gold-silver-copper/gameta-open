# LAG: a war of old news

A grand strategy game about 1899 to 1907. You run the cable room of Britain, France, Germany or Russia. You never see the
world, only reports of it, each as old as the wire or ship that brought it, and your orders leave at the same speed.

```
cargo run --release -p lag                     play
cargo run --release -p lag -- --seed 7         the same campaign again
cargo run --release -p lag -- --shots DIR      a tour, with pictures
cargo run --release -p lag -- --evidence       what thousands of headless campaigns show
```

## Playing

- **Quarrels** over ports are settled on a named day. Ships in the harbour count, and ships within eight days of it. Each
  captain decides from the page you wrote him whether to stand or give way. If one power stands and outweighs the
  townspeople, it has the port's coaling rights. If several stand, the strongest fights the rest together.
- **Standing** is the score. First after nine seasons wins; at nothing, your government falls.
- **Marks on the chart** are last reports, not ships. They fade, spread and carry question marks. Click one to read why we
  believe it, what contradicts it, and where it could be by now.
- **Telegrams** can be asked after (money, and the time a letter takes there and back), doubted or trusted. Newspapers copy
  each other: the same words mean the same story. What you believe is what your captains are told.
- **Orders** crawl along wires and, where the wire ends, go by steamer. After the last day a letter can arrive, a captain has
  only his page.
- **Lies**: plant a story, send a sham order down a wire that is listened on, or show a squadron where it will be reported.
  The other cabinets believe by the same rules as you and can be fooled.
- Space pauses; 1, 2, 3 set the pace; Enter sends; Tab turns the papers; G globe; F5 saves; H help.

## How it is built

- `sim::world` is the truth. Its fields are private. `sim::desk` is what one cable room knows, and the only thing the screen
  and the bots are ever given. `World::reveal` opens when the campaign is over.
- `sim::rules` holds the rules as plain functions. The forecast on the screen and the settlement call the same ones.
- `sim::bots` runs the rival cabinets, from a desk like yours.
- `sim::evidence` plays them against each other and prints what it finds.
- A saved campaign is its seed and your orders.

## True, simplified and invented

- **True:** the telegraph companies, who owned which line and about when it opened; the ports and who held them; the
  quarrels and their stories, each of which happened or nearly did.
- **Simplified:** many relay stations are folded into one; every office takes six hours; sea distances are rounded and good
  to about a tenth; Port Said stands for the canal, Spithead for London, Saigon for its river mouth. Four powers stand for
  more: the United States, Japan, Italy and Austria-Hungary are not played.
- **Invented:** squadron strengths and flagships' postings, the dates on which quarrels are settled, their outcomes, every
  telegram, and the season of 76 days.
- The ports were other people's homes. The people who live there have their own strength in every settlement, and the game
  does not pretend the powers had a right to be there.
